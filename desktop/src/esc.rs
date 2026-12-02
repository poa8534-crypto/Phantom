//! Esc closes the floating orb, whichever window has the focus. The orb cannot take the focus itself (it floats
//! click-through over your work), so the key is grabbed on the display while the orb is on screen, and given back the
//! moment it hides. Only Linux (X11); elsewhere the orb is closed from the Phantom window.

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager};

static WANT: AtomicBool = AtomicBool::new(false);

/// Plain Esc, and Esc with Caps Lock and/or Num Lock on. Not "any modifier": one combination that another program
/// already holds (Ctrl+Esc belongs to the task manager here) makes the whole request fail, and Xlib's default answer
/// to such an error is to end the whole program.
const MODIFIERS: [u32; 4] = [0, 2, 16, 18];

unsafe extern "C" fn ignore(_: *mut x11_dl::xlib::Display, _: *mut x11_dl::xlib::XErrorEvent) -> std::os::raw::c_int {
    0
}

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
                // A refused grab is an answer, not a reason to exit. The handler is swapped in only around the grab.
                let previous = (x.XSetErrorHandler)(Some(ignore));
                for modifier in MODIFIERS {
                    (x.XGrabKey)(display, key, modifier, root, 0, xlib::GrabModeAsync, xlib::GrabModeAsync);
                }
                (x.XSync)(display, 0);
                (x.XSetErrorHandler)(previous);
                grabbed = true;
            } else if !want && grabbed {
                for modifier in MODIFIERS {
                    (x.XUngrabKey)(display, key, modifier, root);
                }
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
