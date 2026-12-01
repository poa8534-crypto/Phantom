//! Runs a tool off the UI thread and streams its output back.

use crate::process;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug)]
pub enum Event {
    Output(String),
    /// Exit code, or `None` if a signal ended the process.
    Finished(Option<i32>),
}

pub struct Job {
    pub events: Receiver<Event>,
    stop: Arc<AtomicBool>,
    /// The process group, while its leader has not been reaped.
    group: Arc<Mutex<Option<i32>>>,
}

/// How long output may stay silent after the tool exited, when something it
/// left behind still holds the pipe open.
const GRACE: Duration = Duration::from_secs(1);

/// Progress of the two threads that read the tool's output.
#[derive(Default)]
struct Readers {
    chunks: AtomicUsize,
    sending: AtomicUsize,
}

impl Job {
    /// Start `program` with no shell in between, so arguments are never re-interpreted.
    /// `wake` is called whenever there is something new to read.
    pub fn spawn(
        program: &str,
        args: &[String],
        wake: impl Fn() + Send + Clone + 'static,
    ) -> std::io::Result<Self> {
        Self::spawn_in(None, program, args, wake)
    }

    /// Like `spawn`, with `folder` as the working folder.
    pub fn spawn_in(
        folder: Option<&std::path::Path>,
        program: &str,
        args: &[String],
        wake: impl Fn() + Send + Clone + 'static,
    ) -> std::io::Result<Self> {
        let mut command = Command::new(program);
        if let Some(folder) = folder {
            command.current_dir(folder);
        }
        command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = process::spawn_detached(&mut command)?;
        // Bounded, so a very noisy tool waits instead of filling memory.
        let (tx, events) = sync_channel(256);
        let progress = Arc::new(Readers::default());
        let readers = [
            pump(child.stdout.take().expect("piped"), tx.clone(), wake.clone(), progress.clone()),
            pump(child.stderr.take().expect("piped"), tx.clone(), wake.clone(), progress.clone()),
        ];
        let id = child.id() as i32;
        let stop = Arc::new(AtomicBool::new(false));
        let group = Arc::new(Mutex::new(Some(id)));
        let (flag, running) = (stop.clone(), group.clone());
        std::thread::spawn(move || {
            let mut status = None;
            let mut quiet_since = Instant::now();
            let mut chunks = 0;
            loop {
                {
                    let mut group = running.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(id) = *group {
                        if flag.load(Ordering::Relaxed) {
                            kill_group(id);
                        }
                        if let Ok(Some(exit)) = child.try_wait() {
                            status = Some(exit);
                            *group = None;
                            quiet_since = Instant::now();
                        }
                    }
                }
                if status.is_some() {
                    if readers.iter().all(|r| r.is_finished()) {
                        break;
                    }
                    let now = progress.chunks.load(Ordering::SeqCst);
                    if now != chunks || progress.sending.load(Ordering::SeqCst) > 0 {
                        chunks = now;
                        quiet_since = Instant::now();
                    }
                    if quiet_since.elapsed() > GRACE {
                        // End whatever the tool left running in its group.
                        kill_group(id);
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            process::unregister(id);
            let _ = tx.send(Event::Finished(status.and_then(|s| s.code())));
            wake();
        });
        Ok(Self { events, stop, group })
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn kill_group(id: i32) {
    // SAFETY: `kill` has no memory effects; a negative id names a process group.
    unsafe { libc::kill(-id, libc::SIGKILL) };
}

impl Drop for Job {
    /// Kills at once: the program may be about to exit.
    fn drop(&mut self) {
        self.stop();
        if let Some(id) = *self.group.lock().unwrap_or_else(|e| e.into_inner()) {
            kill_group(id);
        }
    }
}

fn pump(
    mut source: impl Read + Send + 'static,
    tx: SyncSender<Event>,
    wake: impl Fn() + Send + 'static,
    progress: Arc<Readers>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut buffer = [0u8; 4096];
        let mut cleaner = Cleaner::default();
        while let Ok(n) = source.read(&mut buffer) {
            let text = if n == 0 { cleaner.finish() } else { cleaner.push(&buffer[..n]) };
            if !text.is_empty() {
                progress.sending.fetch_add(1, Ordering::SeqCst);
                let sent = tx.send(Event::Output(text));
                progress.chunks.fetch_add(1, Ordering::SeqCst);
                progress.sending.fetch_sub(1, Ordering::SeqCst);
                if sent.is_err() {
                    break;
                }
                wake();
            }
            if n == 0 {
                break;
            }
        }
    })
}

/// Removes colour codes and control characters from a byte stream. It keeps
/// state, because a character or escape code can be split between two reads.
#[derive(Default)]
pub struct Cleaner {
    partial: Vec<u8>,
    escape: Escape,
}

#[derive(Default, Clone, Copy)]
enum Escape {
    #[default]
    No,
    Started,
    Sequence,
    /// An operating system command, such as a hyperlink or window title.
    Command,
}

impl Cleaner {
    pub fn push(&mut self, bytes: &[u8]) -> String {
        self.partial.extend_from_slice(bytes);
        let data = std::mem::take(&mut self.partial);
        let mut text = String::with_capacity(data.len());
        let mut rest = &data[..];
        loop {
            match std::str::from_utf8(rest) {
                Ok(s) => {
                    text.push_str(s);
                    break;
                }
                Err(e) => {
                    let (good, bad) = rest.split_at(e.valid_up_to());
                    text.push_str(&String::from_utf8_lossy(good));
                    let Some(len) = e.error_len() else {
                        self.partial = bad.to_vec();
                        break;
                    };
                    text.push('\u{fffd}');
                    rest = &bad[len..];
                }
            }
        }
        self.strip(&text)
    }

    pub fn finish(&mut self) -> String {
        let rest = std::mem::take(&mut self.partial);
        let text = String::from_utf8_lossy(&rest).into_owned();
        self.strip(&text)
    }

    fn strip(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            match self.escape {
                Escape::Started => {
                    self.escape = match c {
                        '[' => Escape::Sequence,
                        ']' => Escape::Command,
                        _ => Escape::No,
                    };
                }
                Escape::Command => match c {
                    '\x07' => self.escape = Escape::No,
                    '\x1b' => self.escape = Escape::Started,
                    // An unfinished one must not swallow the following lines.
                    '\n' => {
                        self.escape = Escape::No;
                        out.push(c);
                    }
                    _ => {}
                },
                Escape::Sequence => {
                    if ('@'..='~').contains(&c) {
                        self.escape = Escape::No;
                    }
                }
                Escape::No if c == '\x1b' => self.escape = Escape::Started,
                Escape::No if c == '\n' || c == '\t' || !c.is_control() => out.push(c),
                Escape::No => {}
            }
        }
        out
    }
}

/// Clean a complete piece of text.
pub fn clean(text: &str) -> String {
    Cleaner::default().push(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect(job: &Job) -> (String, Option<i32>) {
        let mut text = String::new();
        loop {
            match job.events.recv_timeout(Duration::from_secs(5)).expect("job hung") {
                Event::Output(s) => text.push_str(&s),
                Event::Finished(code) => return (text, code),
            }
        }
    }

    #[test]
    fn streams_output_without_a_shell() {
        let job = Job::spawn("echo", &["$HOME; id".into()], || {}).unwrap();
        assert_eq!(collect(&job), ("$HOME; id\n".into(), Some(0)));
    }

    #[test]
    fn stop_kills_a_running_tool() {
        let job = Job::spawn("sleep", &["60".into()], || {}).unwrap();
        job.stop();
        assert_eq!(collect(&job).1, None);
    }

    #[test]
    fn does_not_hang_on_leftover_children_or_password_prompts() {
        let started = Instant::now();
        let job = Job::spawn("sh", &["-c".into(), "setsid sleep 30 & echo hi".into()], || {}).unwrap();
        assert_eq!(collect(&job), ("hi\n".into(), Some(0)));
        let job = Job::spawn("sh", &["-c".into(), "read x </dev/tty".into()], || {}).unwrap();
        assert_ne!(collect(&job).1, Some(0));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn keeps_all_output_of_a_slow_reader() {
        let job = Job::spawn("seq", &["200000".into()], || {}).unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        assert!(collect(&job).0.ends_with("199999\n200000\n"));
    }

    #[test]
    fn handles_splits_between_reads() {
        let mut c = Cleaner::default();
        let bytes = "a\x1b[31mé".as_bytes();
        let text: String = bytes.iter().map(|b| c.push(&[*b])).collect();
        assert_eq!(text, "aé");
    }

    #[test]
    fn strips_colour_codes() {
        assert_eq!(clean("\x1b[31mred\x1b[0m\r\n"), "red\n");
    }
}
