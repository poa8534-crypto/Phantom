//! The browser in the right panel: a real webview beside the app's own, so every site renders (an iframe
//! is refused by many). It is Tauri's child webview, placed over a box the interface measures.
//!
//! The pages in it are untrusted. They run without cookies or storage kept on disk, can reach none of the
//! app's commands (see `LABEL` in `main`, and `capabilities/default.json`), and are not granted any
//! permission, download or non-web address.

use crate::App;
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::webview::{NewWindowResponse, WebviewBuilder};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, Url, Webview, WebviewUrl};

/// The webview's label. Nothing it sends is answered.
pub const LABEL: &str = "browser";

type Reply<T> = Result<T, String>;

/// One creation at a time: two quick calls must not both create it.
#[derive(Default)]
pub struct Browser(Mutex<()>);

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Whether a page may be at this address.
fn allowed(url: &Url) -> bool {
    match url.scheme() {
        // The app's own origins on these schemes are never a page's to visit.
        "http" | "https" => url
            .host_str()
            .is_some_and(|h| !matches!(h.trim_end_matches('.'), "tauri.localhost" | "ipc.localhost")),
        "about" | "data" | "blob" => true,
        _ => false,
    }
}

/// What was typed in the address bar, as a web address. A bare name gets `https://`, or `http://` for this
/// computer and plain addresses, which is what a lab usually serves.
fn address(typed: &str) -> Reply<Url> {
    let typed = typed.trim();
    if typed.is_empty() || typed.chars().any(char::is_whitespace) {
        return Err("type a web address".into());
    }
    let full = if typed.contains("://") || typed == "about:blank" {
        typed.to_string()
    } else {
        let host = typed.split(['/', ':', '?', '#']).next().unwrap_or("");
        let plain = host == "localhost" || host.parse::<std::net::Ipv4Addr>().is_ok() || typed.starts_with('[');
        format!("{}://{typed}", if plain { "http" } else { "https" })
    };
    let url = Url::parse(&full).map_err(|_| "that is not a web address".to_string())?;
    if url.as_str() == "about:blank" || (matches!(url.scheme(), "http" | "https") && allowed(&url)) {
        Ok(url)
    } else {
        Err("only http:// and https:// addresses can be opened".into())
    }
}

fn existing(app: &AppHandle) -> Option<Webview> {
    app.get_webview(LABEL)
}

fn notice(app: &AppHandle, message: &str) {
    let _ = app.emit_to("main", "browser-notice", message);
}

#[cfg(target_os = "linux")]
fn watch(app: &AppHandle, webview: &Webview) -> Reply<()> {
    use webkit2gtk::{PermissionRequestExt, WebViewExt};
    let app = app.clone();
    webview
        .with_webview(move |platform| {
            let view = platform.inner();
            let report = {
                let app = app.clone();
                move |view: &webkit2gtk::WebView| {
                    let _ = app.emit_to("main", "browser", state_of(view));
                }
            };
            let r = report.clone();
            view.connect_uri_notify(move |v| r(v));
            let r = report.clone();
            view.connect_title_notify(move |v| r(v));
            let r = report.clone();
            view.connect_is_loading_notify(move |v| r(v));
            // Camera, microphone, location, notifications: a target page gets none of them.
            view.connect_permission_request(|_, request| {
                request.deny();
                true
            });
            crate::edges::attach(&view);
            input(&app, &view);
            report(&view);
        })
        .map_err(text)
}

/// What you do inside a page happens outside the app's own scripts, so it is noticed here: it keeps the
/// idle lock away, and Ctrl+Shift+L still locks. These are the system's events; a page cannot fake them.
#[cfg(target_os = "linux")]
fn input(app: &AppHandle, view: &webkit2gtk::WebView) {
    use gtk::gdk::ModifierType;
    use gtk::glib::Propagation;
    use gtk::prelude::WidgetExt;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    let last = Rc::new(Cell::new(None::<Instant>));
    let active = {
        let app = app.clone();
        move || {
            if last.get().is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
                last.set(Some(Instant::now()));
                app.state::<App>().service.auth().activity();
            }
        }
    };
    let seen = active.clone();
    view.connect_button_press_event(move |_, _| {
        seen();
        Propagation::Proceed
    });
    let seen = active.clone();
    view.connect_scroll_event(move |_, _| {
        seen();
        Propagation::Proceed
    });
    let app = app.clone();
    view.connect_key_press_event(move |_, event| {
        let held = ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK;
        if event.state().contains(held) && event.keyval().to_lower() == gtk::gdk::keys::constants::l {
            app.state::<App>().service.auth().lock_now("locked by you");
            if let Some(view) = existing(&app) {
                std::thread::spawn(move || view.hide());
            }
            return Propagation::Stop;
        }
        active();
        Propagation::Proceed
    });
}

/// The page is drawn over the lock screen, so it is hidden from here the moment the app locks, however it
/// locked, without waiting for the interface to notice.
fn hide_when_locked(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        while let Some(view) = existing(&app) {
            if app.state::<App>().service.is_locked() {
                let _ = view.hide();
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
    });
}

#[cfg(target_os = "linux")]
fn state_of(view: &webkit2gtk::WebView) -> Value {
    use webkit2gtk::WebViewExt;
    json!({
        "url": view.uri().map(|u| u.to_string()).unwrap_or_default(),
        "title": view.title().map(|t| t.to_string()).unwrap_or_default(),
        "loading": view.is_loading(),
        "back": view.can_go_back(),
        "forward": view.can_go_forward(),
    })
}

#[cfg(not(target_os = "linux"))]
fn watch(_: &AppHandle, _: &Webview) -> Reply<()> {
    Ok(())
}

fn create(app: &AppHandle, url: Url, position: LogicalPosition<f64>, size: LogicalSize<f64>) -> Reply<Webview> {
    let window = app.get_window("main").ok_or("there is no main window")?;
    let popup = app.clone();
    let download = app.clone();
    // Starts empty, so the signals are connected before the first real page.
    let blank = Url::parse("about:blank").map_err(text)?;
    let builder = WebviewBuilder::new(LABEL, WebviewUrl::External(blank))
        .incognito(true)
        .disable_drag_drop_handler()
        .on_navigation(allowed)
        // A link that wants a new window opens here instead.
        .on_new_window(move |url, _| {
            if allowed(&url) {
                let app = popup.clone();
                std::thread::spawn(move || {
                    if let Some(view) = existing(&app) {
                        let _ = view.navigate(url);
                    }
                });
            }
            NewWindowResponse::Deny
        })
        .on_download(move |_, event| {
            if matches!(event, tauri::webview::DownloadEvent::Requested { .. }) {
                notice(&download, "Downloads are off here. Use \"open outside\" to download in your own browser.");
            }
            false
        });
    let webview = window.add_child(builder, position, size).map_err(text)?;
    watch(app, &webview)?;
    hide_when_locked(app);
    webview.navigate(url).map_err(text)?;
    Ok(webview)
}

/// Show the browser over the box at this place (CSS pixels of the app's window), creating it on first use.
/// With `url` it also goes there.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn browser_show(
    app: AppHandle,
    deck: State<App>,
    browser: State<Browser>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    url: Option<String>,
) -> Reply<()> {
    deck.guard()?;
    if ![x, y, width, height].iter().all(|n| n.is_finite()) || width < 1.0 || height < 1.0 {
        return Err("the browser has no room".into());
    }
    let position = LogicalPosition::new(x.max(0.0), y.max(0.0));
    let size = LogicalSize::new(width, height);
    let url = url.as_deref().map(address).transpose()?;
    let _one = browser.0.lock().unwrap_or_else(|e| e.into_inner());
    match existing(&app) {
        None => {
            create(&app, url.map_or_else(|| address("about:blank"), Ok)?, position, size)?;
        }
        Some(view) => {
            view.set_position(position).map_err(text)?;
            view.set_size(size).map_err(text)?;
            if let Some(url) = url {
                view.navigate(url).map_err(text)?;
            }
            view.show().map_err(text)?;
        }
    }
    Ok(())
}

/// Out of the way, keeping its page. Always allowed, so that locking can hide it.
#[tauri::command(async)]
pub fn browser_hide(app: AppHandle) -> Reply<()> {
    match existing(&app) {
        Some(view) => view.hide().map_err(text),
        None => Ok(()),
    }
}

#[tauri::command(async)]
pub fn browser_close(app: AppHandle, browser: State<Browser>) -> Reply<()> {
    let _one = browser.0.lock().unwrap_or_else(|e| e.into_inner());
    match existing(&app) {
        Some(view) => view.close().map_err(text),
        None => Ok(()),
    }
}

#[tauri::command(async)]
pub fn browser_go(app: AppHandle, deck: State<App>, url: String) -> Reply<()> {
    deck.guard()?;
    let url = address(&url)?;
    existing(&app).ok_or("the browser is not open")?.navigate(url).map_err(text)
}

/// `back`, `forward`, `reload` or `stop`.
#[tauri::command(async)]
pub fn browser_nav(app: AppHandle, deck: State<App>, action: String) -> Reply<()> {
    deck.guard()?;
    if !matches!(action.as_str(), "back" | "forward" | "reload" | "stop") {
        return Err("that action is not available".into());
    }
    let view = existing(&app).ok_or("the browser is not open")?;
    #[cfg(target_os = "linux")]
    {
        view.with_webview(move |platform| {
            use webkit2gtk::WebViewExt;
            let v = platform.inner();
            match action.as_str() {
                "back" => v.go_back(),
                "forward" => v.go_forward(),
                "reload" => v.reload(),
                _ => v.stop_loading(),
            }
        })
        .map_err(text)
    }
    #[cfg(not(target_os = "linux"))]
    view.reload().map_err(text)
}

/// Where the browser is now, for an interface that has just been opened again.
#[tauri::command(async)]
pub fn browser_state(app: AppHandle, deck: State<App>) -> Reply<Value> {
    deck.guard()?;
    let Some(view) = existing(&app) else { return Ok(Value::Null) };
    #[cfg(target_os = "linux")]
    {
        let (send, receive) = std::sync::mpsc::channel();
        view.with_webview(move |platform| {
            let _ = send.send(state_of(&platform.inner()));
        })
        .map_err(text)?;
        receive.recv_timeout(std::time::Duration::from_secs(2)).map_err(text)
    }
    #[cfg(not(target_os = "linux"))]
    Ok(json!({"url": view.url().map_err(text)?.to_string(), "title": "", "loading": false, "back": true, "forward": true}))
}

/// Open the page in your own browser.
#[tauri::command(async)]
pub fn open_external(deck: State<App>, url: String) -> Reply<()> {
    deck.guard()?;
    let url = address(&url)?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("only web pages can be opened outside".into());
    }
    let mut child = std::process::Command::new("xdg-open")
        .arg(url.as_str())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot open your browser: {e}"))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_addresses_become_web_addresses_only() {
        let ok = |t: &str| address(t).map(|u| u.to_string()).unwrap();
        assert_eq!(ok("example.com"), "https://example.com/");
        assert_eq!(ok("localhost:3000/a"), "http://localhost:3000/a");
        assert_eq!(ok("10.10.1.2/x?y=1"), "http://10.10.1.2/x?y=1");
        assert_eq!(ok("  HTTP://t.test/  "), "http://t.test/");
        for bad in ["", "two words", "file:///etc/passwd", "tauri://localhost/", "javascript://x",
            "http://tauri.localhost/", "http://ipc.localhost./x", "ftp://h/"] {
            assert!(address(bad).is_err(), "{bad:?}");
        }
        assert!(!allowed(&Url::parse("file:///etc/passwd").unwrap()));
        assert!(allowed(&Url::parse("about:blank").unwrap()));
    }
}
