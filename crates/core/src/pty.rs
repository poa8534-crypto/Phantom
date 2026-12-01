//! A real terminal: a shell on a pseudo-terminal, so `nc`, `gdb` and pipes work.

use crate::Result;
use crate::process;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Output not yet collected. Older output is dropped beyond this.
const BUFFER: usize = 1024 * 1024;

#[derive(Default)]
struct Pending {
    bytes: VecDeque<u8>,
    closed: bool,
}

pub struct Terminal {
    master: File,
    child: Mutex<Child>,
    pending: Arc<(Mutex<Pending>, Condvar)>,
}

impl Terminal {
    /// Start `program` (usually a shell) in `folder`.
    pub fn open(program: &str, args: &[String], folder: &Path, columns: u16, rows: u16) -> Result<Self> {
        let size = libc::winsize { ws_row: rows, ws_col: columns, ws_xpixel: 0, ws_ypixel: 0 };
        let (mut master, mut slave) = (0, 0);
        // SAFETY: the two descriptors are written on success; the other pointers may be null.
        if unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null(), &size) } != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        // SAFETY: both were just created and are owned only here.
        let (master, slave) = unsafe { (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) };
        // Nothing else this program starts may inherit either side. (The copies
        // given to the shell below lose the flag when they become 0, 1 and 2.)
        for fd in [&master, &slave] {
            // SAFETY: setting a flag on a descriptor we own.
            unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
        }

        let mut command = Command::new(program);
        command
            .args(args)
            .current_dir(folder)
            .env("TERM", "xterm-256color")
            .stdin(Stdio::from(slave.try_clone()?))
            .stdout(Stdio::from(slave.try_clone()?))
            .stderr(Stdio::from(slave));
        // SAFETY: only async-signal-safe calls between fork and exec.
        unsafe {
            command.pre_exec(|| {
                // A new session whose controlling terminal is the pseudo-terminal.
                if libc::setsid() == -1 || libc::ioctl(0, libc::TIOCSCTTY, 0) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn()?;
        drop(command);
        process::register(child.id() as i32);

        let master = File::from(master);
        let mut reader = master.try_clone()?;
        let pending: Arc<(Mutex<Pending>, Condvar)> = Arc::default();
        let shared = pending.clone();
        std::thread::spawn(move || {
            let mut buffer = [0u8; 8192];
            loop {
                let n = reader.read(&mut buffer).unwrap_or(0);
                let mut p = shared.0.lock().unwrap_or_else(|e| e.into_inner());
                if n == 0 {
                    p.closed = true;
                    shared.1.notify_all();
                    break;
                }
                p.bytes.extend(&buffer[..n]);
                let extra = p.bytes.len().saturating_sub(BUFFER);
                p.bytes.drain(..extra);
                shared.1.notify_all();
            }
        });
        Ok(Self { master, child: Mutex::new(child), pending })
    }

    pub fn write(&self, bytes: &[u8]) -> Result<()> {
        (&self.master).write_all(bytes)?;
        Ok(())
    }

    /// Wait up to `wait` for output. Returns it and whether the program has ended.
    pub fn read(&self, wait: Duration) -> (Vec<u8>, bool) {
        let guard = self.pending.0.lock().unwrap_or_else(|e| e.into_inner());
        let (mut p, _) = self
            .pending
            .1
            .wait_timeout_while(guard, wait, |p| p.bytes.is_empty() && !p.closed)
            .unwrap_or_else(|e| e.into_inner());
        let out: Vec<u8> = p.bytes.drain(..).collect();
        // A background program can keep the terminal open after the shell left.
        let ended = p.closed
            || (out.is_empty()
                && matches!(self.child.lock().unwrap_or_else(|e| e.into_inner()).try_wait(), Ok(Some(_))));
        (out, ended)
    }

    pub fn resize(&self, columns: u16, rows: u16) {
        let size = libc::winsize { ws_row: rows, ws_col: columns, ws_xpixel: 0, ws_ypixel: 0 };
        // SAFETY: the descriptor is open and `size` outlives the call.
        unsafe { libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ, &size) };
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let mut child = self.child.lock().unwrap_or_else(|e| e.into_inner());
        let id = child.id() as i32;
        if let Ok(None) = child.try_wait() {
            // Hang up as a closed terminal window would, then make sure.
            // SAFETY: the child is not reaped, so its group id is still its own.
            unsafe { libc::kill(-id, libc::SIGHUP) };
            std::thread::sleep(Duration::from_millis(100));
            // SAFETY: as above.
            unsafe { libc::kill(-id, libc::SIGKILL) };
            let _ = child.wait();
        }
        process::unregister(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn until(t: &Terminal, what: &str) -> String {
        let mut all = String::new();
        for _ in 0..100 {
            let (bytes, closed) = t.read(Duration::from_millis(100));
            all += &String::from_utf8_lossy(&bytes);
            if all.contains(what) || closed {
                break;
            }
        }
        all
    }

    #[test]
    fn shell_with_pipes_resize_and_interrupt() {
        let t = Terminal::open("bash", &["--norc".into(), "--noprofile".into()], Path::new("/tmp"), 80, 24).unwrap();
        t.write(b"tty >/dev/null && echo is-a-tt''y; printf 'a\\nb\\n' | wc -l\n").unwrap();
        let out = until(&t, "is-a-tty\r\n2");
        assert!(out.contains("is-a-tty\r\n2"), "{out}");
        t.resize(101, 30);
        t.write(b"stty size\n").unwrap();
        assert!(until(&t, "30 101").contains("30 101"));
        t.write(b"sleep 30\n").unwrap();
        std::thread::sleep(Duration::from_millis(300));
        t.write(b"\x03echo after-int''errupt\n").unwrap();
        assert!(until(&t, "after-interrupt").contains("after-interrupt"));
        t.write(b"exit\n").unwrap();
        until(&t, "never");
        assert!(t.read(Duration::from_millis(100)).1);
    }
}
