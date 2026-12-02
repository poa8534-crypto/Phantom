//! Resizing the borderless window by its edges.
//!
//! Tauri adds this itself to an ordinary window, but not once its webviews are children (the `unstable`
//! feature, needed for the browser panel). So each webview gets it here.

use gtk::gdk::{Cursor, CursorType, WindowEdge};
use gtk::glib::Propagation;
use gtk::prelude::*;

/// How close to the window's edge, in pixels, a press starts a resize.
const INSET: f64 = 5.0;

/// The edge at this point of a window `width` by `height`, if the point is on one.
fn edge_at(x: f64, y: f64, width: f64, height: f64) -> Option<(WindowEdge, CursorType)> {
    let (left, right, top, bottom) = (x < INSET, x >= width - INSET, y < INSET, y >= height - INSET);
    Some(match (left, right, top, bottom) {
        (true, _, true, _) => (WindowEdge::NorthWest, CursorType::TopLeftCorner),
        (_, true, true, _) => (WindowEdge::NorthEast, CursorType::TopRightCorner),
        (true, _, _, true) => (WindowEdge::SouthWest, CursorType::BottomLeftCorner),
        (_, true, _, true) => (WindowEdge::SouthEast, CursorType::BottomRightCorner),
        (true, ..) => (WindowEdge::West, CursorType::LeftSide),
        (_, true, ..) => (WindowEdge::East, CursorType::RightSide),
        (_, _, true, _) => (WindowEdge::North, CursorType::TopSide),
        (_, _, _, true) => (WindowEdge::South, CursorType::BottomSide),
        _ => return None,
    })
}

/// The top-level window, if it can be resized by hand, and the edge under this screen position.
fn under(view: &webkit2gtk::WebView, root: (f64, f64)) -> Option<(gtk::Window, WindowEdge, CursorType)> {
    let window = view.toplevel()?.downcast::<gtk::Window>().ok()?;
    if window.is_decorated() || !window.is_resizable() || window.is_maximized() {
        return None;
    }
    let surface = window.window()?;
    let (_, left, top) = surface.origin();
    let (edge, cursor) = edge_at(
        root.0 - f64::from(left),
        root.1 - f64::from(top),
        f64::from(surface.width()),
        f64::from(surface.height()),
    )?;
    Some((window, edge, cursor))
}

pub fn attach(view: &webkit2gtk::WebView) {
    view.add_events(gtk::gdk::EventMask::POINTER_MOTION_MASK | gtk::gdk::EventMask::BUTTON_PRESS_MASK);
    view.connect_motion_notify_event(|view, event| {
        let Some((_, _, cursor)) = under(view, event.root()) else { return Propagation::Proceed };
        if let Some(surface) = view.window() {
            surface.set_cursor(Cursor::for_display(&surface.display(), cursor).as_ref());
        }
        Propagation::Stop
    });
    view.connect_button_press_event(|view, event| {
        let root = event.root();
        match under(view, root) {
            Some((window, edge, _)) if event.button() == 1 => {
                window.begin_resize_drag(edge, 1, root.0 as i32, root.1 as i32, event.time());
                Propagation::Stop
            }
            _ => Propagation::Proceed,
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_rim_resizes() {
        let at = |x, y| edge_at(x, y, 100.0, 80.0).map(|e| e.0);
        assert_eq!(at(50.0, 40.0), None);
        assert_eq!(at(1.0, 40.0), Some(WindowEdge::West));
        assert_eq!(at(99.0, 40.0), Some(WindowEdge::East));
        assert_eq!(at(50.0, 0.0), Some(WindowEdge::North));
        assert_eq!(at(50.0, 79.0), Some(WindowEdge::South));
        assert_eq!(at(1.0, 1.0), Some(WindowEdge::NorthWest));
        assert_eq!(at(98.0, 78.0), Some(WindowEdge::SouthEast));
    }
}
