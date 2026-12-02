//! The desktop window. Actions go to `deck-service` here, or to a paired host.

use base64::Engine;
use deck_core::deck::Paths;
use deck_core::{kits, process};
use deck_service::remote::{self, Host, Listener, PORT, Settings};
use deck_service::{MAX_UPLOAD, Service, auth};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager, State};

mod browser;
#[cfg(target_os = "linux")]
mod edges;
mod voice;
#[cfg(target_os = "linux")]
mod esc;

struct App {
    service: Arc<Service>,
    settings: Mutex<Settings>,
    /// Set while other machines may connect.
    sharing: Mutex<Option<Listener>>,
    /// Address of the host being used; `None` means this computer.
    host: Mutex<Option<String>>,
}

type Reply<T> = Result<T, String>;

fn text(e: impl std::fmt::Display) -> String {
    deck_core::runner::clean(&e.to_string())
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the app lock is closed. The voice uses it too.
fn locked(app: &AppHandle) -> bool {
    app.try_state::<App>().is_none_or(|a| a.service.is_locked())
}

impl App {
    /// Refuses while the app is locked. Every window command that does not go through `call` starts with it.
    fn guard(&self) -> Reply<()> {
        if self.service.is_locked() { Err(auth::LOCKED.into()) } else { Ok(()) }
    }

    fn current(&self) -> Option<Host> {
        let address = lock(&self.host).clone()?;
        lock(&self.settings).hosts.iter().find(|h| h.address == address).cloned()
    }

    fn start_sharing(&self) -> Reply<()> {
        let mut sharing = lock(&self.sharing);
        if sharing.is_some() {
            return Ok(());
        }
        let address = SocketAddr::new(remote::own_address().map_err(text)?.into(), PORT);
        let code = lock(&self.settings).code.clone();
        self.service.remote_terminal.store(lock(&self.settings).terminal, Ordering::SeqCst);
        *sharing = Some(remote::serve(self.service.clone(), address, code).map_err(text)?);
        Ok(())
    }

    fn save(&self) -> Reply<()> {
        lock(&self.settings).save(&self.service.data_folder()).map_err(text)
    }

    /// State of the connection menu.
    fn remote_state(&self) -> Value {
        let settings = lock(&self.settings).clone();
        let sharing = lock(&self.sharing).as_ref().map(|l| l.address.ip().to_string());
        json!({
            "current": *lock(&self.host),
            "hosts": settings.hosts.iter()
                .map(|h| json!({"name": h.name, "address": h.address}))
                .collect::<Vec<_>>(),
            "sharing": sharing.is_some(),
            "wanted": settings.share,
            "address": sharing,
            "code": if sharing.is_some() { settings.code } else { String::new() },
            "terminal": settings.terminal,
        })
    }
}

/// An action of the app, run here or on the host in use.
#[tauri::command(async)]
fn call(window: AppHandle, app: State<App>, command: String, mut args: Value) -> Reply<Value> {
    let emit = |event: &str, payload: Value| {
        if matches!(event, "reply" | "challenge" | "output" | "agent") {
            let _ = window.emit(event, payload);
        }
    };
    // The lock is this computer's own, even while a paired host is in use.
    let host = app.current().filter(|_| !auth::is_auth_command(&command));
    let Some(host) = host else {
        return app.service.call(&command, &args, true, &emit).map_err(text);
    };
    app.guard()?;
    let mut command = command;
    if command == "add_file" {
        // The file is on this machine, so send its contents.
        let path = args["path"].as_str().ok_or("no file chosen")?.to_string();
        let meta = std::fs::metadata(&path).map_err(text)?;
        if !meta.is_file() || meta.len() > MAX_UPLOAD as u64 {
            return Err("send an ordinary file of at most 64 MB".into());
        }
        let data = base64::engine::general_purpose::STANDARD.encode(std::fs::read(&path).map_err(text)?);
        let name = Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned());
        args = json!({"id": args["id"], "name": name, "data": data});
        command = "upload_file".into();
    }
    remote::call(&host.address, PORT, &host.code, &command, &args, &emit).map_err(text)
}

#[tauri::command(async)]
fn remote_state(app: State<App>) -> Reply<Value> {
    app.guard()?;
    Ok(app.remote_state())
}

/// Online machines in the tailnet, for the drop-down.
#[tauri::command(async)]
fn peers(app: State<App>) -> Reply<Value> {
    app.guard()?;
    Ok(remote::peers()
        .map_err(text)?
        .into_iter()
        .map(|(name, address)| json!({"name": name, "address": address}))
        .collect())
}

#[tauri::command(async)]
fn set_sharing(app: State<App>, on: bool) -> Reply<Value> {
    app.guard()?;
    if on {
        {
            let mut settings = lock(&app.settings);
            if settings.code.is_empty() {
                settings.code = remote::new_code().map_err(text)?;
            }
        }
        app.start_sharing()?;
    } else {
        *lock(&app.sharing) = None;
        // A new code next time, so old pairings stop working.
        lock(&app.settings).code = String::new();
    }
    lock(&app.settings).share = on;
    app.save()?;
    Ok(app.remote_state())
}

#[tauri::command(async)]
fn set_remote_terminal(app: State<App>, on: bool) -> Reply<Value> {
    app.guard()?;
    lock(&app.settings).terminal = on;
    app.service.remote_terminal.store(on, Ordering::SeqCst);
    app.save()?;
    Ok(app.remote_state())
}

/// Pair with a host. It is only remembered if the code is accepted.
#[tauri::command(async)]
fn add_host(app: State<App>, name: String, address: String, code: String) -> Reply<Value> {
    app.guard()?;
    let (address, code) = (address.trim().to_string(), code.trim().to_lowercase());
    remote::call(&address, PORT, &code, "doctor", &json!({}), &|_, _| {}).map_err(text)?;
    {
        let mut settings = lock(&app.settings);
        settings.hosts.retain(|h| h.address != address);
        settings.hosts.push(Host { name, address: address.clone(), code });
    }
    app.save()?;
    *lock(&app.host) = Some(address);
    Ok(app.remote_state())
}

#[tauri::command(async)]
fn use_host(app: State<App>, address: Option<String>) -> Reply<Value> {
    app.guard()?;
    if let Some(a) = &address
        && !lock(&app.settings).hosts.iter().any(|h| &h.address == a)
    {
        return Err("pair with that machine first".into());
    }
    *lock(&app.host) = address;
    Ok(app.remote_state())
}

#[tauri::command(async)]
fn forget_host(app: State<App>, address: String) -> Reply<Value> {
    app.guard()?;
    lock(&app.settings).hosts.retain(|h| h.address != address);
    if lock(&app.host).as_deref() == Some(address.as_str()) {
        *lock(&app.host) = None;
    }
    app.save()?;
    Ok(app.remote_state())
}

/// Windows of the machine you are sitting at, never the host's.
#[tauri::command(async)]
fn windows(app: State<App>) -> Reply<Value> {
    app.guard()?;
    let list = Paths::system().map_err(text)?.screen().windows().map_err(text)?;
    Ok(list
        .into_iter()
        .map(|w| json!({"id": w.id, "title": w.title, "application": w.application}))
        .collect())
}

#[tauri::command(async)]
fn capture(app: State<App>, window: u32) -> Reply<String> {
    app.guard()?;
    let jpeg = Paths::system().map_err(text)?.screen().capture(window).map_err(text)?;
    Ok(base64::engine::general_purpose::STANDARD.encode(jpeg))
}

/// Open the plain tool window, optionally on one tool with arguments filled in.
#[tauri::command(async)]
fn open_bench(app: State<App>, program: Option<String>, args: Option<String>) -> Reply<()> {
    app.guard()?;
    let paths = Paths::system().map_err(text)?;
    let bench = kits::which("ctfdeck-bench")
        .or_else(|| Some(paths.project.join("target/release/ctfdeck")).filter(|p| p.is_file()))
        .ok_or("the tool bench is not installed")?;
    let mut command = std::process::Command::new(bench);
    if let Some(p) = program {
        command.arg("--tool").arg(p);
    }
    if let Some(a) = args {
        command.arg("--args").arg(a);
    }
    let mut child = command.spawn().map_err(text)?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

fn main() {
    process::stop_children_on_signals();
    let service = Arc::new(
        Paths::system().and_then(Service::open).expect("cannot open the CTFDeck database"),
    );
    // Intrusion detection: scans every minute; responses are deterministic only.
    if let Ok(paths) = Paths::system() {
        deck_service::guard::set_auth(service.auth());
        deck_service::guard::start(&paths);
    }
    let settings = Settings::load(&service.data_folder());
    let share = settings.share;
    let app = App {
        service,
        settings: Mutex::new(settings),
        sharing: Mutex::new(None),
        host: Mutex::new(None),
    };
    // Sharing stays on across restarts until switched off.
    if share && let Err(e) = app.start_sharing() {
        eprintln!("remote access is off: {e}");
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|_app| {
            #[cfg(target_os = "linux")]
            if let Some(main) = _app.get_webview("main") {
                main.with_webview(|platform| edges::attach(&platform.inner()))?;
            }
            // Esc closes the floating orb from any window.
            #[cfg(target_os = "linux")]
            esc::start(_app.handle().clone());
            Ok(())
        })
        .manage(app)
        .manage(voice::Voice::default())
        .manage(browser::Browser::default())
        .invoke_handler({
            let commands: fn(tauri::ipc::Invoke) -> bool = tauri::generate_handler![
                call, remote_state, peers, set_sharing, set_remote_terminal, add_host, use_host, forget_host, windows,
                capture, open_bench, voice::voice_status, voice::voice_send, voice::overlay_show, voice::overlay_hide,
                browser::browser_show, browser::browser_hide, browser::browser_close, browser::browser_go,
                browser::browser_nav, browser::browser_state, browser::open_external
            ];
            move |invoke: tauri::ipc::Invoke| {
                // The pages in the browser panel are untrusted: nothing they ask is answered.
                if invoke.message.webview_ref().label() == browser::LABEL {
                    invoke.resolver.reject("not available to web pages");
                    return true;
                }
                commands(invoke)
            }
        })
        .build(tauri::generate_context!())
        .expect("cannot start the window")
        .run(|app, event| {
            // The hidden overlay window must not keep the program alive after the main window is closed.
            if let tauri::RunEvent::WindowEvent { label, event: tauri::WindowEvent::CloseRequested { .. }, .. } = &event
                && label == "main"
            {
                app.exit(0);
            }
            if let tauri::RunEvent::Exit = event {
                // Stops the voice worker, a loaded model and anything else still running.
                app.state::<voice::Voice>().shutdown();
                process::kill_all();
            }
        });
}
