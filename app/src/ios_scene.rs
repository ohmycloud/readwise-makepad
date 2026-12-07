//! iOS UIScene lifecycle bridge for iOS 27+ compatibility.
//!
//! Starting with the iOS 27 SDK, UIKit requires apps to declare
//! `UIApplicationSceneManifest` in `Info.plist` and host their `UIWindow` inside
//! a `UIWindowSceneDelegate`. Makepad's `NSAppDelegate` currently creates a
//! legacy `UIWindow` in `application:didFinishLaunchingWithOptions:` and expects
//! foreground/background/active callbacks via `IosApp::do_callback`.
//!
//! This module registers `MakepadSceneDelegate` before `UIApplicationMain` runs,
//! re-hosts Makepad's `MakepadViewController` into a scene-attached `UIWindow`
//! (`initWithWindowScene:`), and forwards scene lifecycle transitions to
//! `IosApp`.

use makepad_widgets::makepad_platform::makepad_objc_sys::{
    declare::MethodImplementation,
    runtime::{
        class_addMethod, class_getInstanceMethod, method_setImplementation, objc_getClass, Method,
    },
    Encode,
};
use makepad_widgets::makepad_platform::os::apple::apple_sys::*;
use makepad_widgets::makepad_platform::os::apple::ios::{
    ios_app::IosApp, ios_delegates::try_with_ios_app, ios_event::IosEvent,
};
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Once, OnceLock};

static SCENE_DELEGATE_CLASS: OnceLock<usize> = OnceLock::new();
static COMPAT_INPUT_VC_PATCHED: AtomicBool = AtomicBool::new(false);
static INPUT_MODE_HANDLER_PATCHED: AtomicBool = AtomicBool::new(false);
static LAN_TRANSFER_ACTIVE: AtomicBool = AtomicBool::new(false);
static LAN_BG_TASK_ID: AtomicUsize = AtomicUsize::new(0);

unsafe fn objc_class_name(obj: ObjcId) -> String {
    if obj.is_null() {
        return "nil".to_string();
    }
    let class: ObjcId = msg_send![obj, class];
    let ns_name: ObjcId = NSStringFromClass(class);
    if ns_name.is_null() {
        return "unknown".to_string();
    }
    let utf8: *const c_char = msg_send![ns_name, UTF8String];
    if utf8.is_null() {
        return "unknown".to_string();
    }
    CStr::from_ptr(utf8).to_string_lossy().into_owned()
}

/// Installs runtime workarounds for two iOS `TextInput` focus crashes present
/// in the pinned Makepad revision (`4f9ce7a`):
///
/// 1. **iOS 27 `UICompatibilityInputViewController` unrecognized selector**
///    (fixed upstream in Makepad PR #1309): while animating the keyboard in,
///    `-[UIInputWindowController _updatePlacementWithPlacement:]` can send
///    `assistantBarStyle`, `isInputAssistantItemEmpty`, or `barFrame` to a
///    `UICompatibilityInputViewController` without checking its class. Add
///    neutral fallbacks only if the class does not already respond to them.
///
/// 2. **`NSTextFieldDlg::inputModeDidChange:` re-entrant `reloadInputViews`**
///    (Makepad issue #1126): UIKit can post
///    `UITextInputCurrentInputModeDidChangeNotification` synchronously inside
///    `becomeFirstResponder` while `+[UIKeyboardAutomatic sharedInstance]`
///    holds its `dispatch_once` lock. Calling `reloadInputViews` synchronously
///    from that notification traps (`EXC_BREAKPOINT`). `MakepadTextView` is a
///    real `UITextView` that adapts autocorrection natively, and
///    `IosApp::configure_keyboard` already calls `reloadInputViews` for
///    Makepad-driven trait changes, so replacing `inputModeDidChange:` with a
///    no-op avoids the trap safely.
///
/// Safe to call multiple times: `UICompatibilityInputViewController` is
/// patched as soon as UIKit is loaded, while `NSTextFieldDlg` is patched once
/// Makepad registers `IosClasses`.
pub fn install_keyboard_workarounds() {
    unsafe {
        if !COMPAT_INPUT_VC_PATCHED.load(Ordering::Acquire) {
            extern "C" fn assistant_bar_style(this: &Object, _: Sel) -> i64 {
                static LOG_ONCE: Once = Once::new();
                LOG_ONCE.call_once(|| unsafe {
                    let view: ObjcId = msg_send![this, viewIfLoaded];
                    let superview: ObjcId = if view.is_null() {
                        nil
                    } else {
                        msg_send![view, superview]
                    };
                    let children: ObjcId = msg_send![this, childViewControllers];
                    let child_count: u64 = if children.is_null() {
                        0
                    } else {
                        msg_send![children, count]
                    };
                    let child_names: Vec<String> = (0..child_count)
                        .map(|i| objc_class_name(msg_send![children, objectAtIndex: i]))
                        .collect();
                    log::warn!(
                        "iOS: UIKit asked UICompatibilityInputViewController for assistantBarStyle \
                         (view: {}, superview: {}, children: [{}])",
                        objc_class_name(view),
                        objc_class_name(superview),
                        child_names.join(", "),
                    );
                });
                0
            }

            extern "C" fn is_input_assistant_item_empty(_: &Object, _: Sel) -> BOOL {
                NO
            }

            extern "C" fn bar_frame(_: &Object, _: Sel) -> NSRect {
                NSRect {
                    origin: NSPoint { x: 0.0, y: 0.0 },
                    size: NSSize {
                        width: 0.0,
                        height: 0.0,
                    },
                }
            }

            let compat_cls =
                objc_getClass(b"UICompatibilityInputViewController\0".as_ptr() as *const c_char);
            if !compat_cls.is_null() {
                let compat_cls_obj = compat_cls as ObjcId;
                let fallbacks = [
                    (
                        sel!(assistantBarStyle),
                        (assistant_bar_style as extern "C" fn(&Object, Sel) -> i64).imp(),
                        i64::encode(),
                    ),
                    (
                        sel!(isInputAssistantItemEmpty),
                        (is_input_assistant_item_empty as extern "C" fn(&Object, Sel) -> BOOL)
                            .imp(),
                        BOOL::encode(),
                    ),
                    (
                        sel!(barFrame),
                        (bar_frame as extern "C" fn(&Object, Sel) -> NSRect).imp(),
                        NSRect::encode(),
                    ),
                ];
                for (selector, imp, return_type) in fallbacks {
                    let responds: BOOL =
                        msg_send![compat_cls_obj, instancesRespondToSelector: selector];
                    if responds != YES {
                        let types = format!("{}@:\0", return_type.as_str());
                        class_addMethod(
                            compat_cls as *mut _,
                            selector,
                            imp,
                            types.as_ptr() as *const c_char,
                        );
                    }
                }
                COMPAT_INPUT_VC_PATCHED.store(true, Ordering::Release);
            }
        }

        if !INPUT_MODE_HANDLER_PATCHED.load(Ordering::Acquire) {
            extern "C" fn input_mode_did_change_noop(_: &Object, _: Sel, _notif: ObjcId) {}

            let dlg_cls = objc_getClass(b"NSTextFieldDlg\0".as_ptr() as *const c_char);
            if !dlg_cls.is_null() {
                let method = class_getInstanceMethod(dlg_cls, sel!(inputModeDidChange:));
                if !method.is_null() {
                    let noop_imp =
                        (input_mode_did_change_noop as extern "C" fn(&Object, Sel, ObjcId)).imp();
                    method_setImplementation(method as *mut Method, noop_imp);
                    INPUT_MODE_HANDLER_PATCHED.store(true, Ordering::Release);
                }
            }
        }
    }
}

/// Tracks whether a user-started LAN transfer session is active so iOS can
/// request a brief background execution grace window when leaving the app.
pub fn set_lan_transfer_active(active: bool) {
    LAN_TRANSFER_ACTIVE.store(active, Ordering::Release);
    if !active {
        end_lan_background_task();
    }
}

fn begin_lan_background_task() {
    if !LAN_TRANSFER_ACTIVE.load(Ordering::Acquire) {
        return;
    }
    if LAN_BG_TASK_ID.load(Ordering::Acquire) != 0 {
        return;
    }
    unsafe {
        let application: ObjcId = msg_send![class!(UIApplication), sharedApplication];
        if application == nil {
            return;
        }
        let name = str_to_nsstring("ReadWiseLanTransfer");
        let expiration =
            makepad_widgets::makepad_platform::makepad_objc_sys::objc_block!(move || {
                end_lan_background_task();
            });
        let task_id: usize = msg_send![
            application,
            beginBackgroundTaskWithName: name
            expirationHandler: &expiration
        ];
        if task_id != 0 {
            LAN_BG_TASK_ID.store(task_id, Ordering::Release);
        }
    }
}

fn end_lan_background_task() {
    let task_id = LAN_BG_TASK_ID.swap(0, Ordering::AcqRel);
    if task_id == 0 {
        return;
    }
    unsafe {
        let application: ObjcId = msg_send![class!(UIApplication), sharedApplication];
        if application != nil {
            let () = msg_send![application, endBackgroundTask: task_id];
        }
    }
}

/// Registers the `MakepadSceneDelegate` Objective-C class referenced by
/// `Info.plist`'s `UIApplicationSceneManifest`. Must be called before
/// `UIApplicationMain`.
pub fn register_scene_delegate() {
    install_keyboard_workarounds();
    let _ = *SCENE_DELEGATE_CLASS.get_or_init(|| {
        let superclass = class!(UIResponder);
        let mut decl = ClassDecl::new("MakepadSceneDelegate", superclass)
            .expect("failed to declare MakepadSceneDelegate");
        if let Some(protocol) = Protocol::get("UIWindowSceneDelegate") {
            decl.add_protocol(protocol);
        }

        decl.add_ivar::<*mut c_void>("_window");

        extern "C" fn get_window(this: &Object, _: Sel) -> ObjcId {
            unsafe { *this.get_ivar::<*mut c_void>("_window") as ObjcId }
        }

        extern "C" fn set_window(this: &mut Object, _: Sel, new_window: ObjcId) {
            unsafe {
                let old = *this.get_ivar::<*mut c_void>("_window") as ObjcId;
                if old == new_window {
                    return;
                }
                if new_window != nil {
                    let _: ObjcId = msg_send![new_window, retain];
                }
                this.set_ivar::<*mut c_void>("_window", new_window as *mut c_void);
                if old != nil {
                    let () = msg_send![old, release];
                }
            }
        }

        extern "C" fn will_connect_to_session(
            this: &mut Object,
            _: Sel,
            scene: ObjcId,
            _session: ObjcId,
            _connection_options: ObjcId,
        ) {
            unsafe {
                let window_scene_cls = class!(UIWindowScene);
                let is_window_scene: BOOL = msg_send![scene, isKindOfClass: window_scene_cls];
                if is_window_scene != YES {
                    return;
                }

                // Ensure Makepad has built its view controller + MTKView. Normally
                // `application:didFinishLaunchingWithOptions:` already ran first.
                let views = try_with_ios_app(|app| {
                    if app.view_controller.is_none() || app.mtk_view.is_none() {
                        app.did_finish_launching_with_options();
                    }
                    (app.view_controller, app.mtk_view)
                });
                install_keyboard_workarounds();
                let Some((Some(view_ctrl_obj), Some(mtk_view_obj))) = views else {
                    return;
                };

                // Reuse the UIWindow created in `did_finish_launching_with_options` by
                // attaching it directly to `windowScene` so Makepad's root view controller
                // is never detached mid-transition (avoids unbalanced appearance transitions).
                // Fall back to a fresh scene window when reconnecting after a disconnect.
                let existing_window: ObjcId = msg_send![mtk_view_obj, window];
                let this_obj: ObjcId = this as *mut Object;
                let window = if existing_window != nil {
                    let () = msg_send![existing_window, setWindowScene: scene];
                    let bounds: NSRect = msg_send![existing_window, bounds];
                    let () = msg_send![mtk_view_obj, setFrame: bounds];
                    let () = msg_send![this_obj, setWindow: existing_window];
                    existing_window
                } else {
                    let window: ObjcId = msg_send![class!(UIWindow), alloc];
                    let window: ObjcId = msg_send![window, initWithWindowScene: scene];
                    if window == nil {
                        return;
                    }
                    let bounds: NSRect = msg_send![window, bounds];
                    let () = msg_send![mtk_view_obj, setFrame: bounds];
                    let () = msg_send![window, setRootViewController: view_ctrl_obj];
                    let () = msg_send![this_obj, setWindow: window];
                    let () = msg_send![window, release];
                    window
                };

                let () = msg_send![window, makeKeyAndVisible];
            }
        }

        extern "C" fn scene_did_disconnect(this: &mut Object, _: Sel, _scene: ObjcId) {
            unsafe {
                let old_window = *this.get_ivar::<*mut c_void>("_window") as ObjcId;
                if old_window != nil {
                    let () = msg_send![old_window, setHidden: YES];
                    let () = msg_send![old_window, setRootViewController: nil];
                }
                let this_obj: ObjcId = this as *mut Object;
                let () = msg_send![this_obj, setWindow: nil];
            }
        }

        extern "C" fn scene_will_enter_foreground(_: &Object, _: Sel, _: ObjcId) {
            end_lan_background_task();
            IosApp::do_callback(IosEvent::Foreground);
        }

        extern "C" fn scene_did_enter_background(_: &Object, _: Sel, _: ObjcId) {
            begin_lan_background_task();
            IosApp::do_callback(IosEvent::Background);
        }

        extern "C" fn scene_will_resign_active(_: &Object, _: Sel, _: ObjcId) {
            IosApp::do_callback(IosEvent::Pause);
        }

        extern "C" fn scene_did_become_active(_: &Object, _: Sel, _: ObjcId) {
            IosApp::do_callback(IosEvent::Resume);
        }

        extern "C" fn dealloc(this: &mut Object, _: Sel) {
            unsafe {
                let old = *this.get_ivar::<*mut c_void>("_window") as ObjcId;
                this.set_ivar::<*mut c_void>("_window", std::ptr::null_mut());
                if old != nil {
                    let () = msg_send![old, release];
                }
                let () = msg_send![super(this, class!(UIResponder)), dealloc];
            }
        }

        unsafe {
            decl.add_method(
                sel!(window),
                get_window as extern "C" fn(&Object, Sel) -> ObjcId,
            );
            decl.add_method(
                sel!(setWindow:),
                set_window as extern "C" fn(&mut Object, Sel, ObjcId),
            );
            decl.add_method(
                sel!(scene:willConnectToSession:options:),
                will_connect_to_session as extern "C" fn(&mut Object, Sel, ObjcId, ObjcId, ObjcId),
            );
            decl.add_method(
                sel!(sceneDidDisconnect:),
                scene_did_disconnect as extern "C" fn(&mut Object, Sel, ObjcId),
            );
            decl.add_method(
                sel!(sceneWillEnterForeground:),
                scene_will_enter_foreground as extern "C" fn(&Object, Sel, ObjcId),
            );
            decl.add_method(
                sel!(sceneDidEnterBackground:),
                scene_did_enter_background as extern "C" fn(&Object, Sel, ObjcId),
            );
            decl.add_method(
                sel!(sceneWillResignActive:),
                scene_will_resign_active as extern "C" fn(&Object, Sel, ObjcId),
            );
            decl.add_method(
                sel!(sceneDidBecomeActive:),
                scene_did_become_active as extern "C" fn(&Object, Sel, ObjcId),
            );
            decl.add_method(sel!(dealloc), dealloc as extern "C" fn(&mut Object, Sel));
        }

        decl.register() as *const Class as usize
    });
}

/// Returns the active scene's key `UIWindow`, falling back to the legacy
/// `UIApplication.keyWindow` when no `UIWindowScene` is present.
pub unsafe fn active_key_window() -> ObjcId {
    let application: ObjcId = msg_send![class!(UIApplication), sharedApplication];
    if application == nil {
        return nil;
    }

    let responds_scenes: BOOL = msg_send![application, respondsToSelector: sel!(connectedScenes)];
    if responds_scenes == YES {
        let scenes: ObjcId = msg_send![application, connectedScenes];
        if scenes != nil {
            let window_scene_cls = class!(UIWindowScene);
            let enumerator: ObjcId = msg_send![scenes, objectEnumerator];
            let mut fallback_window: ObjcId = nil;
            loop {
                let scene: ObjcId = msg_send![enumerator, nextObject];
                if scene == nil {
                    break;
                }
                let is_window_scene: BOOL = msg_send![scene, isKindOfClass: window_scene_cls];
                if is_window_scene != YES {
                    continue;
                }
                // UISceneActivationStateForegroundActive = 0
                let state: i64 = msg_send![scene, activationState];
                let windows: ObjcId = msg_send![scene, windows];
                let count: usize = msg_send![windows, count];
                for index in 0..count {
                    let candidate: ObjcId = msg_send![windows, objectAtIndex: index];
                    if candidate == nil {
                        continue;
                    }
                    let is_key: BOOL = msg_send![candidate, isKeyWindow];
                    if is_key == YES && state == 0 {
                        return candidate;
                    }
                    if fallback_window == nil || is_key == YES {
                        fallback_window = candidate;
                    }
                }
            }
            if fallback_window != nil {
                return fallback_window;
            }
        }
    }

    msg_send![application, keyWindow]
}
