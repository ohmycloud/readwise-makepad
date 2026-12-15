//! macOS reader window constraints.
//!
//! Makepad 2.0 does not yet expose `NSWindow.contentMinSize`. Applying the
//! constraint through AppKit lets the native edge-resize gesture stop at the
//! boundary instead of racing an application-driven resize on every geometry
//! event.
//!
//! Under `makepad-hal`, `App::handle_event` runs on the `makepad-app` thread
//! rather than the AppKit main thread, so all AppKit calls are dispatched to
//! `NSOperationQueue.mainQueue`.

use makepad_apple_sys::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static READER_MINIMUM_CONFIGURED: AtomicBool = AtomicBool::new(false);
static READER_WINDOW_DELEGATE: OnceLock<usize> = OnceLock::new();

#[link(name = "objc")]
extern "C" {
    fn object_getClass(object: ObjcId) -> *const Class;
}

/// `NSEvent.clickCount` is only valid for mouse down/up/drag `NSEventType`
/// values (AppKit raises `NSInternalInconsistencyException` if sent to other
/// event types such as Force Touch `NSEventTypePressure` = 34).
fn is_mouse_click_event_type(event_type: u64) -> bool {
    matches!(event_type, 1 | 2 | 3 | 4 | 6 | 7 | 25 | 26 | 27)
}

extern "C" fn reader_window_should_zoom(
    _delegate: &Object,
    _selector: Sel,
    window: ObjcId,
    _new_frame: NSRect,
) -> BOOL {
    unsafe {
        // Rapid separate clicks can reach AppKit's zoom path with a mouse
        // click count of one. Reject any mouse-initiated zoom from the reader
        // toolbar buttons; the green zoom button remains outside these areas.
        let event: ObjcId = msg_send![window, currentEvent];
        if event == nil {
            return YES;
        }
        let event_type: u64 = msg_send![event, type];
        if !is_mouse_click_event_type(event_type) {
            return YES;
        }
        let click_count: isize = msg_send![event, clickCount];
        if click_count < 1 {
            return YES;
        }
        let point: NSPoint = msg_send![event, locationInWindow];
        let content_view: ObjcId = msg_send![window, contentView];
        if content_view == nil {
            return YES;
        }
        let bounds: NSRect = msg_send![content_view, bounds];
        let top = bounds.size.height - point.y;
        // Match the 28-point caption buttons and their spacing in app.rs.
        let left_buttons = (92.0..=216.0).contains(&point.x);
        let right_buttons =
            (bounds.size.width - 110.0..=bounds.size.width - 18.0).contains(&point.x);
        if (0.0..=32.0).contains(&top) && (left_buttons || right_buttons) {
            return NO;
        }
    }
    YES
}

unsafe fn install_reader_window_delegate(window: ObjcId) {
    let delegate: ObjcId = msg_send![window, delegate];
    if delegate == nil {
        return;
    }
    let current_class = object_getClass(delegate);
    if current_class.is_null() {
        return;
    }
    let subclass = *READER_WINDOW_DELEGATE.get_or_init(|| {
        let mut declaration = ClassDecl::new("ReadWiseHalWindowDelegate", &*current_class)
            .expect("ReadWise window delegate should be registered once");
        declaration.add_method(
            sel!(windowShouldZoom:toFrame:),
            reader_window_should_zoom as extern "C" fn(&Object, Sel, ObjcId, NSRect) -> BOOL,
        );
        declaration.register() as *const Class as usize
    }) as *const Class;
    if current_class != subclass {
        object_setClass(delegate, subclass as ObjcId);
    }
}

fn is_reader_window_title(title: &str) -> bool {
    title == "ReadWise"
}

unsafe fn configure_reader_window_on_main_thread(minimum_width: f64) {
    if READER_MINIMUM_CONFIGURED.load(Ordering::Acquire) {
        return;
    }
    let application: ObjcId = msg_send![class!(NSApplication), sharedApplication];
    if application == nil {
        return;
    }
    let windows: ObjcId = msg_send![application, windows];
    if windows == nil {
        return;
    }
    let count: usize = msg_send![windows, count];
    for index in 0..count {
        let window: ObjcId = msg_send![windows, objectAtIndex: index];
        if window == nil {
            continue;
        }
        let title: ObjcId = msg_send![window, title];
        if title == nil || !is_reader_window_title(&nsstring_to_string(title)) {
            continue;
        }

        let current_minimum: NSSize = msg_send![window, contentMinSize];
        let minimum = NSSize {
            width: current_minimum.width.max(minimum_width),
            height: current_minimum.height.max(0.0),
        };
        let _: () = msg_send![window, setContentMinSize: minimum];
        install_reader_window_delegate(window);
        let applied: NSSize = msg_send![window, contentMinSize];
        debug_assert!(applied.width + 0.5 >= minimum_width);
        READER_MINIMUM_CONFIGURED.store(true, Ordering::Release);
        log::info!("Configured macOS reader minimum content width: {minimum_width}px");
        return;
    }
}

/// Schedules a native minimum content width on the main reader window on the
/// AppKit main queue.
///
/// Returns `true` once the constraint has been applied; callers may safely
/// retry on subsequent startup / window-geometry events until then.
pub fn ensure_reader_minimum_content_width(minimum_width: f64) -> bool {
    if READER_MINIMUM_CONFIGURED.load(Ordering::Acquire) {
        return true;
    }
    if !minimum_width.is_finite() || minimum_width <= 0.0 {
        return false;
    }

    unsafe {
        let block = objc_block!(move || {
            configure_reader_window_on_main_thread(minimum_width);
        });
        let main_queue: ObjcId = msg_send![class!(NSOperationQueue), mainQueue];
        if main_queue != nil {
            let () = msg_send![main_queue, addOperationWithBlock: &block];
        }
    }
    READER_MINIMUM_CONFIGURED.load(Ordering::Acquire)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_main_reader_window_receives_the_constraint() {
        assert!(is_reader_window_title("ReadWise"));
        assert!(!is_reader_window_title(""));
        assert!(!is_reader_window_title("Open EPUB"));
    }

    #[test]
    fn click_count_guard_accepts_mouse_events_and_rejects_pressure_or_key_events() {
        for mouse_ty in [1, 2, 3, 4, 6, 7, 25, 26, 27] {
            assert!(is_mouse_click_event_type(mouse_ty), "expected mouse type {mouse_ty} allowed");
        }
        // 5=MouseMoved, 10=KeyDown, 13=AppKitDefined, 22=ScrollWheel, 34=Pressure
        for non_mouse_ty in [0, 5, 8, 9, 10, 11, 13, 22, 29, 34] {
            assert!(
                !is_mouse_click_event_type(non_mouse_ty),
                "expected non-mouse type {non_mouse_ty} rejected before calling clickCount"
            );
        }
    }
}
