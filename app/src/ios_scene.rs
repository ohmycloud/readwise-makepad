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

use makepad_widgets::makepad_platform::os::apple::apple_sys::*;
use makepad_widgets::makepad_platform::os::apple::ios::{
    ios_app::IosApp, ios_delegates::try_with_ios_app, ios_event::IosEvent,
};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::OnceLock;

static SCENE_DELEGATE_CLASS: OnceLock<usize> = OnceLock::new();
static LAN_TRANSFER_ACTIVE: AtomicBool = AtomicBool::new(false);
static LAN_BG_TASK_ID: AtomicUsize = AtomicUsize::new(0);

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
        let expiration = makepad_widgets::makepad_platform::makepad_objc_sys::objc_block!(move || {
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
