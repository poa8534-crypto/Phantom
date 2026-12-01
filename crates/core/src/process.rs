//! Makes sure nothing this program started outlives it, and runs commands in a terminal.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};

/// Process groups that are running. Fixed size, so a signal handler can read it.
static GROUPS: [AtomicI32; 64] = [const { AtomicI32::new(0) }; 64];

pub fn register(group: i32) {
    for slot in &GROUPS {
        if slot.compare_exchange(0, group, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
            return;
        }
    }
}

pub fn unregister(group: i32) {
    for slot in &GROUPS {
        let _ = slot.compare_exchange(group, 0, Ordering::SeqCst, Ordering::SeqCst);
    }
}

/// Kill every registered group. Only uses calls that are safe in a signal handler.
pub fn kill_all() {
    for slot in &GROUPS {
        let group = slot.load(Ordering::SeqCst);
        if group > 0 {
            // SAFETY: `kill` has no memory effects; a negative id names a process group.
            unsafe { libc::kill(-group, libc::SIGKILL) };
        }
    }
}

extern "C" fn on_signal(signal: libc::c_int) {
    kill_all();
    // SAFETY: `_exit` is async-signal-safe.
    unsafe { libc::_exit(128 + signal) };
}

/// On Ctrl+C, termination or a closed terminal: stop every child, then exit.
pub fn stop_children_on_signals() {
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // SAFETY: the handler only performs async-signal-safe operations.
        unsafe { libc::signal(signal, on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t) };
    }
}

/// Start a child in a new session. It gets its own process group, and no
/// controlling terminal, so a password prompt fails instead of freezing.
pub fn spawn_detached(command: &mut Command) -> std::io::Result<Child> {
    // SAFETY: `setsid` is async-signal-safe and allocates nothing.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = command.spawn()?;
    register(child.id() as i32);
    Ok(child)
}

/// Throw away anything typed before a question was shown.
pub fn discard_typed_input() {
    // SAFETY: flushing the input queue of standard input; fails harmlessly on a pipe.
    unsafe { libc::tcflush(0, libc::TCIFLUSH) };
}

/// A shell script that runs exactly these words, then leaves a shell open.
fn script(words: &[&str]) -> String {
    format!("rm -f -- \"$0\"\n{}\nexec bash\n", shell_words::join(words))
}

/// Run a command in the system terminal. The words go through a private script,
/// because some terminals expand `$NAME` in the arguments given to them.
pub fn open_terminal(folder: &Path, words: &[&str]) -> std::io::Result<()> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    std::fs::create_dir_all(folder)?;
    let file = folder.join(format!(
        "terminal-{}-{}.sh",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&file)?
        .write_all(script(words).as_bytes())?;
    let mut child = Command::new("x-terminal-emulator").args(["-e", "bash"]).arg(&file).spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_script_keeps_words_literal() {
        let words = ["printf", "%s|", "$HOME", "a'b", "$(id)", "x y"];
        let text = script(&words).replace("exec bash\n", "").replace("rm -f -- \"$0\"\n", "");
        let out = Command::new("bash").args(["-c", &text]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "$HOME|a'b|$(id)|x y|");
    }
}
