//! ARTEX as a process Phantom started: only that one is ever stopped by Phantom.

use deck_core::process;
use std::process::Child;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static RUNNING: Mutex<Option<Child>> = Mutex::new(None);

fn slot() -> std::sync::MutexGuard<'static, Option<Child>> {
    RUNNING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the ARTEX that Phantom started is still running.
pub fn running() -> bool {
    let mut slot = slot();
    match slot.as_mut().map(|c| c.try_wait()) {
        Some(Ok(None)) => true,
        Some(_) => {
            if let Some(c) = slot.take() {
                process::unregister(c.id() as i32);
            }
            false
        }
        None => false,
    }
}

pub(super) fn adopt(child: Child) {
    *slot() = Some(child);
}

/// Stop the ARTEX that Phantom started: SIGTERM to its process group, so
/// `artex.sh` stops its database on the way out, then SIGKILL after 10 s.
/// Returns whether there was one to stop. An ARTEX started elsewhere is not touched.
pub fn stop() -> bool {
    let Some(mut child) = slot().take() else { return false };
    let group = child.id() as i32;
    if !matches!(child.try_wait(), Ok(None)) {
        process::unregister(group);
        return false;
    }
    // SAFETY: a negative id names the process group of a child this program started.
    unsafe { libc::kill(-group, libc::SIGTERM) };
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if !matches!(child.try_wait(), Ok(None)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // SAFETY: as above; whatever is left of the group goes.
    unsafe { libc::kill(-group, libc::SIGKILL) };
    let _ = child.wait();
    process::unregister(group);
    true
}

/// ARTEX's web interface, as `scripts/artex.sh` starts it.
pub const PORT: u16 = 8787;

pub fn status() -> serde_json::Value {
    serde_json::json!({
        "running": running(),
        "portOpen": deck_core::listeners::loopback_port_open(PORT),
        "url": format!("http://127.0.0.1:{PORT}"),
    })
}
