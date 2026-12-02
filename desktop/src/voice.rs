//! The voice worker: the microphone and the speaker.
//!
//! Listening, speech-to-text and text-to-speech run in their own process, `voice/worker.py`,
//! inside a private Python environment (see `voice/install.sh`). Everything stays on this
//! computer. This file starts that process when the user turns voice on, passes the
//! interface's commands to it, and passes what it reports (levels, speech detected, the
//! transcript) to the window as `voice` events. It decides nothing about the conversation.

use serde_json::{Value, json};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State};

type Reply<T> = Result<T, String>;

/// Counts shows and hides, so a delayed hide does not hide an orb that was shown again meanwhile.
static OVERLAY_TURN: AtomicU64 = AtomicU64::new(0);

/// What the window may tell the worker. Anything else is refused.
const COMMANDS: [&str; 17] = [
    "warm", "start", "stop", "arm", "rearm", "disarm", "finish", "discard", "speak", "speak_end", "stop_speaking", "barge_in", "echo_cancel", "quit", "mute", "unmute", "mics",
];
/// What the window may still send while the app is locked: the wake-word wait may go on, nothing is
/// recorded for a question and nothing is spoken.
const WHILE_LOCKED: [&str; 9] = ["warm", "arm", "rearm", "disarm", "stop", "discard", "stop_speaking", "quit", "mute"];
/// The longest text sent to be spoken in one command.
const MAX_SPEECH: usize = 1_500;

struct Worker {
    child: Child,
    stdin: ChildStdin,
}

#[derive(Default)]
pub struct Voice {
    worker: Arc<Mutex<Option<Worker>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

/// The Python of the private voice environment.
fn python() -> PathBuf {
    std::env::var_os("CTFDECK_VOICE_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/opt/ctfdeck-voice/bin/python"))
}

/// Where the speech models are kept.
fn data() -> PathBuf {
    std::env::var_os("CTFDECK_VOICE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/share/ctfdeck/voice"))
}

/// `voice/worker.py` next to a development build, in the installed project, or in the package.
fn worker_script() -> Option<PathBuf> {
    let mut places: Vec<PathBuf> = Vec::new();
    if let Some(p) = std::env::var_os("CTFDECK_VOICE_WORKER") {
        places.push(p.into());
    }
    if let Ok(exe) = std::env::current_exe() {
        // desktop/target/release/ctfdeck -> the project folder.
        places.push(exe.ancestors().nth(4).unwrap_or(Path::new("/")).join("voice/worker.py"));
    }
    places.push(home().join("ctfdeck/voice/worker.py"));
    places.push("/usr/share/ctfdeck/voice/worker.py".into());
    places.into_iter().find(|p| p.is_file())
}

fn ready_reason() -> Option<String> {
    if !python().is_file() {
        return Some("the speech tools are not installed: run voice/install.sh".into());
    }
    if worker_script().is_none() {
        return Some("voice/worker.py was not found".into());
    }
    let models = data();
    if !models.join("whisper").is_dir() || !models.join("piper").is_dir() {
        return Some("the speech models are not downloaded: run voice/install.sh".into());
    }
    None
}

/// The worker's log. Appended to, so a restart does not erase the evidence; started afresh only when it grows large.
fn log_file() -> Option<File> {
    let path = data().parent()?.join("voice-worker.log");
    let big = std::fs::metadata(&path).map(|m| m.len() > 256 * 1024).unwrap_or(false);
    OpenOptions::new().create(true).append(true).truncate(false).open(&path).ok().inspect(|_| {
        if big {
            let _ = std::fs::write(&path, "");
        }
    })
}

/// One line in the worker's log, from this side.
fn note(message: &str) {
    if let Some(mut file) = log_file() {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() % 86_400).unwrap_or(0);
        let _ = writeln!(file, "{:02}:{:02}:{:02}Z app: {message}", secs / 3600, secs % 3600 / 60, secs % 60);
    }
}

impl Voice {
    /// Stops the worker. Called when the window closes.
    pub fn shutdown(&self) {
        let Some(Worker { mut child, mut stdin }) = lock(&self.worker).take() else { return };
        let _ = writeln!(stdin, r#"{{"cmd":"quit"}}"#);
        drop(stdin);
        // Give it a moment to put a Bluetooth headset back to music mode before it is stopped.
        for _ in 0..40 {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = child.kill();
        let _ = child.wait();
    }

    /// Starts the worker into `slot`. The caller holds the lock, so two commands cannot start two workers.
    fn spawn(&self, window: &AppHandle, slot: &mut Option<Worker>) -> Reply<()> {
        if let Some(why) = ready_reason() {
            return Err(why);
        }
        let script = worker_script().ok_or("voice/worker.py was not found")?;
        let mut child = Command::new(python())
            .arg(&script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(log_file().map(Stdio::from).unwrap_or_else(Stdio::null))
            .spawn()
            .map_err(|e| format!("cannot start the voice worker: {e}"))?;
        let stdin = child.stdin.take().ok_or("no input to the voice worker")?;
        let stdout = child.stdout.take().ok_or("no output from the voice worker")?;
        let pid = child.id();
        *slot = Some(Worker { child, stdin });

        let window = window.clone();
        let slot = Arc::clone(&self.worker);
        std::thread::spawn(move || {
            let mut was_locked = false;
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                // Locked meanwhile (idle, the guard, another window): stop at once from here, without waiting
                // for the window's scripts, which run late in a minimised window. The microphone mode is the
                // window's to set back (it knows whether always-on is wanted).
                let locked = crate::locked(&window);
                if locked && !was_locked {
                    if let Some(w) = lock(&slot).as_mut() {
                        let _ = writeln!(w.stdin, r#"{{"cmd":"stop_speaking"}}"#)
                            .and_then(|()| writeln!(w.stdin, r#"{{"cmd":"discard"}}"#))
                            .and_then(|()| w.stdin.flush());
                    }
                    OVERLAY_TURN.fetch_add(1, Ordering::SeqCst);
                    if let Some(overlay) = window.get_webview_window("overlay") {
                        let _ = overlay.hide();
                    }
                    note("locked: speech stopped, overlay hidden");
                }
                was_locked = locked;
                if let Ok(event) = serde_json::from_str::<Value>(&line) {
                    // The phrase was heard: bring the orb up now, from here, without waiting for the window's own
                    // scripts (a window that is minimised or behind others runs them late, which lost the orb).
                    let heard = event["event"] == "wake";
                    // Locked: the phrase starts nothing, and nothing heard reaches the window or the overlay.
                    if locked {
                        if heard {
                            note("wake while locked: ignored, back to waiting for the phrase");
                            if let Some(w) = lock(&slot).as_mut() {
                                let _ = writeln!(w.stdin, r#"{{"cmd":"rearm"}}"#).and_then(|()| w.stdin.flush());
                            }
                        }
                        if matches!(event["event"].as_str(), Some("wake" | "transcript" | "interrupted")) {
                            continue;
                        }
                    }
                    let _ = window.emit("voice", event);
                    if heard {
                        // In front means: focused, shown and not minimised. A window can keep "focus" while hidden behind
                        // others or on another desktop; then the floating orb is what is wanted.
                        // The window, not `get_webview_window`: with the browser panel it holds two webviews.
                        let focused = window
                            .get_window("main")
                            .map(|w| w.is_focused().unwrap_or(false) && w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
                            .unwrap_or(false);
                        if focused {
                            note("wake: the main window is in front, so the in-app screen is used, not the overlay");
                        } else {
                            match overlay_show(window.clone()) {
                                Ok(()) => {
                                    let _ = window.emit("overlay-state", json!({"state": "listening", "caption": "Listening…", "visible": true}));
                                    note("wake: overlay shown");
                                }
                                Err(e) => note(&format!("wake: the overlay could not be shown: {e}")),
                            }
                        }
                    }
                }
            }
            // The worker ended: collect it, so no zombie is left, and say so, unless a newer one has taken its place.
            let mut guard = lock(&slot);
            if guard.as_ref().is_some_and(|w| w.child.id() == pid) {
                if let Some(mut w) = guard.take() {
                    let _ = w.child.wait();
                }
                let _ = window.emit("voice", json!({"event": "exited"}));
            }
        });
        Ok(())
    }
}

/// Whether voice can be used here, and if not, why not.
#[tauri::command(async)]
pub fn voice_status(voice: State<Voice>) -> Value {
    let reason = ready_reason();
    json!({
        "available": reason.is_none(),
        "reason": reason,
        "running": lock(&voice.worker).is_some(),
    })
}

/// Pass one command to the worker, starting it first if it is not running.
#[tauri::command(async)]
pub fn voice_send(window: AppHandle, voice: State<Voice>, command: Value) -> Reply<()> {
    let name = command["cmd"].as_str().ok_or("no command")?;
    if !COMMANDS.contains(&name) {
        return Err(format!("unknown voice command: {name}"));
    }
    if !WHILE_LOCKED.contains(&name) && crate::locked(&window) {
        return Err(deck_service::auth::LOCKED.into());
    }
    if name == "speak" && command["text"].as_str().is_some_and(|t| t.len() > MAX_SPEECH) {
        return Err("too much text to speak at once".into());
    }
    if name == "quit" {
        voice.shutdown();
        return Ok(());
    }
    // One lock from the check to the write: no second worker, and the command reaches the one that is running.
    let mut guard = lock(&voice.worker);
    if name == "warm" {
        // Load the speech models now, so that pressing the microphone later is heard at once. Nothing listens yet.
        if guard.is_none() {
            voice.spawn(&window, &mut guard)?;
        }
        return Ok(());
    }
    if guard.is_none() {
        // Only turning voice on starts the worker; anything else has nothing to talk to.
        if !matches!(name, "start" | "speak" | "arm" | "rearm") {
            return Ok(());
        }
        voice.spawn(&window, &mut guard)?;
    }
    let worker = guard.as_mut().ok_or("the voice worker stopped")?;
    writeln!(worker.stdin, "{command}").map_err(|e| format!("the voice worker stopped: {e}"))?;
    worker.stdin.flush().map_err(|e| e.to_string())
}

/// Show the floating orb window at the bottom middle of the screen, above whatever else is open.
/// It does not take focus and clicks go through it. The orb inside animates itself into view.
#[tauri::command]
pub fn overlay_show(app: AppHandle) -> Reply<()> {
    if crate::locked(&app) {
        return Err(deck_service::auth::LOCKED.into());
    }
    OVERLAY_TURN.fetch_add(1, Ordering::SeqCst);
    let win = app.get_webview_window("overlay").ok_or("there is no overlay window")?;
    // Show first: a window that is not on screen yet has no size, which centred it by its left edge.
    win.show().map_err(|e| e.to_string())?;
    if let (Ok(Some(monitor)), Ok(size)) = (win.primary_monitor(), win.outer_size()) {
        let screen = monitor.size();
        let at = monitor.position();
        let margin = (36.0 * monitor.scale_factor()) as i32;
        let x = at.x + (screen.width as i32 - size.width as i32) / 2;
        let y = at.y + screen.height as i32 - size.height as i32 - margin;
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }
    // Clicks go through it: also only once it is on screen.
    let _ = win.set_ignore_cursor_events(true);
    #[cfg(target_os = "linux")]
    crate::esc::want(true);
    // The window manager may move a window that was hidden and shown again; put it back once it has mapped it.
    let again = win.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(150));
        if let (Ok(Some(monitor)), Ok(size)) = (again.primary_monitor(), again.outer_size()) {
            let (screen, at) = (monitor.size(), monitor.position());
            let margin = (36.0 * monitor.scale_factor()) as i32;
            let _ = again.set_position(PhysicalPosition::new(at.x + (screen.width as i32 - size.width as i32) / 2, at.y + screen.height as i32 - size.height as i32 - margin));
        }
    });
    Ok(())
}

/// Hide the floating window after `delay_ms`, which lets the orb finish fading away.
/// If it is shown again before then, it stays.
#[tauri::command]
pub fn overlay_hide(app: AppHandle, delay_ms: Option<u64>) -> Reply<()> {
    let turn = OVERLAY_TURN.fetch_add(1, Ordering::SeqCst) + 1;
    let delay = std::time::Duration::from_millis(delay_ms.unwrap_or(0));
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        if OVERLAY_TURN.load(Ordering::SeqCst) == turn
            && let Some(win) = app.get_webview_window("overlay")
        {
            let _ = win.hide();
            #[cfg(target_os = "linux")]
            crate::esc::want(false);
        }
    });
    Ok(())
}
