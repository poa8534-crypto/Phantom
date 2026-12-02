//! Esc closes the floating orb, whichever window has the focus. The orb cannot take the focus itself (it floats
//! click-through over your work), so the key is grabbed on the display while the orb is on screen, and given back the
//! moment it hides. Only Linux (X11); elsewhere the orb is closed from the Phantom window.

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager};

static WANT: AtomicBool = AtomicBool::new(false);

/// Grab Esc while the orb shows, release it when it does not.
pub fn want(on: bool) {
    WANT.store(on, Ordering::SeqCst);
}

pub fn start(app: AppHandle) {
    std::thread::Builder::new().name("orb-esc".into()).spawn(move || run(app)).ok();
}

fn run(app: AppHandle) {
    use x11_dl::xlib;
    let Ok(x) = xlib::Xlib::open() else { return };
    // SAFETY: this thread owns its own connection to the display and uses nothing else.
    unsafe {
        let display = (x.XOpenDisplay)(std::ptr::null());
        if display.is_null() {
            return;
        }
        let root = (x.XDefaultRootWindow)(display);
        let key = (x.XKeysymToKeycode)(display, (x.XStringToKeysym)(c"Escape".as_ptr()) as _) as i32;
        let (mut grabbed, mut event) = (false, std::mem::zeroed::<xlib::XEvent>());
        loop {
            let want = WANT.load(Ordering::SeqCst);
            if want && !grabbed {
                (x.XGrabKey)(display, key, xlib::AnyModifier, root, 0, xlib::GrabModeAsync, xlib::GrabModeAsync);
                (x.XFlush)(display);
                grabbed = true;
            } else if !want && grabbed {
                (x.XUngrabKey)(display, key, xlib::AnyModifier, root);
                (x.XFlush)(display);
                grabbed = false;
            }
            while (x.XPending)(display) > 0 {
                (x.XNextEvent)(display, &mut event);
                if grabbed && event.get_type() == xlib::KeyPress {
                    WANT.store(false, Ordering::SeqCst);
                    if let Some(overlay) = app.get_webview_window("overlay") {
                        let _ = overlay.hide();
                    }
                    // The Phantom window ends the conversation (stops the voice, back to the wake phrase).
                    let _ = app.emit("overlay-esc", ());
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}
