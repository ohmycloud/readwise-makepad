//! iOS UIScene lifecycle bridge and keyboard workaround for `makepad-hal` on iOS 27+.
//!
//! Starting with the iOS 27 SDK, UIKit requires apps to declare
//! `UIApplicationSceneManifest` in `Info.plist` and host their `UIWindow` inside
//! a `UIWindowSceneDelegate`. Makepad's `makepad-hal` UIKit backend (`HalAppDelegate`)
//! currently creates a legacy `UIWindow` in `application:didFinishLaunchingWithOptions:`
//! and expects foreground/background/active callbacks on `HalAppDelegate`.
//!
//! This module stays completely decoupled from Makepad's private HAL internals by
//! bridging purely at the Objective-C runtime level:
//! 1. Captures the `UIWindow` and `HalViewController` created by `HalAppDelegate`
//!    via a lightweight observation hook on `-[UIWindow setRootViewController:]`.
//! 2. Registers `MakepadSceneDelegate` before `UIApplicationMain` runs, attaches
//!    `HalAppDelegate`'s `UIWindow` directly to the connected `UIWindowScene` via
//!    `setWindowScene:` (avoiding unbalanced appearance transitions), and forwards
//!    scene lifecycle transitions to `HalAppDelegate`.
//! 3. Patches `-[HalKeyboardObserver inputModeDidChange:]` to a no-op to prevent
//!    Makepad Issue #1126 (synchronous `reloadInputViews` re-entrancy trap inside
//!    `+[UIKeyboardAutomatic sharedInstance]`). Upstream `makepad-hal` already
//!    ships the iOS 27 `UICompatibilityInputViewController` fallbacks (PR #1309).

use makepad_apple_sys::*;
use makepad_widgets::makepad_platform::makepad_objc_sys::{
    declare::MethodImplementation,
    runtime::{class_getInstanceMethod, method_setImplementation, objc_getClass, Method},
};
use std::ffi::{c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::OnceLock;

static SCENE_DELEGATE_CLASS: OnceLock<usize> = OnceLock::new();
static WINDOW_HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);
static ORIGINAL_SET_ROOT_VC: AtomicUsize = AtomicUsize::new(0);
static HAL_WINDOW: AtomicUsize = AtomicUsize::new(0);
static HAL_ROOT_VC: AtomicUsize = AtomicUsize::new(0);
static INPUT_MODE_HANDLER_PATCHED: AtomicBool = AtomicBool::new(false);
static LAN_TRANSFER_ACTIVE: AtomicBool = AtomicBool::new(false);
static LAN_BG_TASK_ID: AtomicUsize = AtomicUsize::new(0);

/// Observes `-[UIWindow setRootViewController:]` so we retain pointers to the
/// `UIWindow` and `HalViewController` created by `HalAppDelegate` during
/// `application:didFinishLaunchingWithOptions:`, before any `UIWindowScene`
/// connects.
fn install_window_capture_hook() {
    if WINDOW_HOOK_INSTALLED.swap(true, Ordering::AcqRel) {
        return;
    }

    extern "C" fn hooked_set_root_vc(this: &mut Object, sel: Sel, vc: ObjcId) {
        unsafe {
            if vc != nil {
                let hal_vc_cls = objc_getClass(b"HalViewController\0".as_ptr() as *const c_char);
                if !hal_vc_cls.is_null() {
                    let is_hal_vc: BOOL = msg_send![vc, isKindOfClass: hal_vc_cls as ObjcId];
                    if is_hal_vc == YES {
                        HAL_WINDOW.store(this as *mut Object as usize, Ordering::Release);
                        HAL_ROOT_VC.store(vc as usize, Ordering::Release);
                    }
                }
            }
            let orig = ORIGINAL_SET_ROOT_VC.load(Ordering::Acquire);
            if orig != 0 {
                let orig_fn: extern "C" fn(&mut Object, Sel, ObjcId) = std::mem::transmute(orig);
                orig_fn(this, sel, vc);
            }
        }
    }

    unsafe {
        let window_cls = objc_getClass(b"UIWindow\0".as_ptr() as *const c_char);
        if window_cls.is_null() {
            return;
        }
        let method = class_getInstanceMethod(window_cls, sel!(setRootViewController:));
        if method.is_null() {
            return;
        }
        let hook_imp = (hooked_set_root_vc as extern "C" fn(&mut Object, Sel, ObjcId)).imp();
        let prev_imp = method_setImplementation(method as *mut Method, hook_imp);
        ORIGINAL_SET_ROOT_VC.store(prev_imp as usize, Ordering::Release);
    }
}

/// Replaces `-[HalKeyboardObserver inputModeDidChange:]` with a safe no-op to
/// work around Makepad Issue #1126 (synchronous `reloadInputViews` re-entering
/// `+[UIKeyboardAutomatic sharedInstance]` inside `becomeFirstResponder`).
///
/// Safe to call multiple times: the patch takes effect once `makepad-hal`
/// registers `HalKeyboardObserver` during `did_finish_launching`.
pub fn install_keyboard_workarounds() {
    if INPUT_MODE_HANDLER_PATCHED.load(Ordering::Acquire) {
        return;
    }
    extern "C" fn input_mode_did_change_noop(_: &Object, _: Sel, _notif: ObjcId) {}

    unsafe {
        let observer_cls = objc_getClass(b"HalKeyboardObserver\0".as_ptr() as *const c_char);
        if observer_cls.is_null() {
            return;
        }
        let method = class_getInstanceMethod(observer_cls, sel!(inputModeDidChange:));
        if method.is_null() {
            return;
        }
        let noop_imp = (input_mode_did_change_noop as extern "C" fn(&Object, Sel, ObjcId)).imp();
        method_setImplementation(method as *mut Method, noop_imp);
        INPUT_MODE_HANDLER_PATCHED.store(true, Ordering::Release);
    }
}

unsafe fn forward_app_delegate_lifecycle(selector: Sel) {
    let application: ObjcId = msg_send![class!(UIApplication), sharedApplication];
    if application == nil {
        return;
    }
    let delegate: ObjcId = msg_send![application, delegate];
    if delegate == nil {
        return;
    }
    let responds: BOOL = msg_send![delegate, respondsToSelector: selector];
    if responds == YES {
        let () = msg_send![delegate, performSelector: selector withObject: application];
    }
}

/// Tracks whether a user-started LAN transfer session is active so iOS can
/// request a brief background execution grace window when leaving the app.
pub fn set_lan_transfer_active(active: bool) {
    LAN_TRANSFER_ACTIVE.store(active, Ordering::Release);
    if !active {
        unsafe {
            let block = objc_block!(move || {
                end_lan_background_task();
            });
            let main_queue: ObjcId = msg_send![class!(NSOperationQueue), mainQueue];
            if main_queue != nil {
                let () = msg_send![main_queue, addOperationWithBlock: &block];
            } else {
                end_lan_background_task();
            }
        }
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
        let expiration = objc_block!(move || {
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
    install_window_capture_hook();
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

                install_keyboard_workarounds();

                let existing_window = HAL_WINDOW.load(Ordering::Acquire) as ObjcId;
                let root_vc = HAL_ROOT_VC.load(Ordering::Acquire) as ObjcId;
                let this_obj: ObjcId = this as *mut Object;

                // Reuse the UIWindow created in `HalAppDelegate`'s
                // `didFinishLaunchingWithOptions:` by attaching it directly to
                // `windowScene` so `HalViewController` is never detached
                // mid-transition (avoids unbalanced appearance transitions).
                // Fall back to a fresh scene window when reconnecting after a
                // scene disconnect.
                let window = if existing_window != nil {
                    let current_vc: ObjcId = msg_send![existing_window, rootViewController];
                    if current_vc == nil && root_vc != nil {
                        let () = msg_send![existing_window, setRootViewController: root_vc];
                    }
                    let () = msg_send![existing_window, setWindowScene: scene];
                    let bounds: NSRect = msg_send![existing_window, bounds];
                    if root_vc != nil {
                        let root_view: ObjcId = msg_send![root_vc, view];
                        if root_view != nil {
                            let () = msg_send![root_view, setFrame: bounds];
                        }
                    }
                    let () = msg_send![this_obj, setWindow: existing_window];
                    existing_window
                } else if root_vc != nil {
                    let window: ObjcId = msg_send![class!(UIWindow), alloc];
                    let window: ObjcId = msg_send![window, initWithWindowScene: scene];
                    if window == nil {
                        return;
                    }
                    let bounds: NSRect = msg_send![window, bounds];
                    let root_view: ObjcId = msg_send![root_vc, view];
                    if root_view != nil {
                        let () = msg_send![root_view, setFrame: bounds];
                    }
                    let () = msg_send![window, setRootViewController: root_vc];
                    let () = msg_send![this_obj, setWindow: window];
                    let () = msg_send![window, release];
                    window
                } else {
                    return;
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
                    if HAL_WINDOW.load(Ordering::Acquire) as ObjcId == old_window {
                        HAL_WINDOW.store(0, Ordering::Release);
                    }
                }
                let this_obj: ObjcId = this as *mut Object;
                let () = msg_send![this_obj, setWindow: nil];
            }
        }

        extern "C" fn scene_will_enter_foreground(_: &Object, _: Sel, _: ObjcId) {
            end_lan_background_task();
            unsafe {
                forward_app_delegate_lifecycle(sel!(applicationWillEnterForeground:));
            }
        }

        extern "C" fn scene_did_enter_background(_: &Object, _: Sel, _: ObjcId) {
            begin_lan_background_task();
            unsafe {
                forward_app_delegate_lifecycle(sel!(applicationDidEnterBackground:));
            }
        }

        extern "C" fn scene_will_resign_active(_: &Object, _: Sel, _: ObjcId) {
            unsafe {
                forward_app_delegate_lifecycle(sel!(applicationWillResignActive:));
            }
        }

        extern "C" fn scene_did_become_active(_: &Object, _: Sel, _: ObjcId) {
            unsafe {
                forward_app_delegate_lifecycle(sel!(applicationDidBecomeActive:));
            }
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

/// Returns the active scene's key `UIWindow`, falling back to the captured HAL
/// window or legacy `UIApplication.keyWindow` when no `UIWindowScene` is present.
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

    let captured = HAL_WINDOW.load(Ordering::Acquire) as ObjcId;
    if captured != nil {
        return captured;
    }

    msg_send![application, keyWindow]
}
