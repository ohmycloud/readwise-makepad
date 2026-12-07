---
name: makepad-ios27-uiscene
description: >-
  Temporary compatibility bridge and troubleshooting runbook for running Makepad
  apps on iOS 27+ (mandatory UIScene lifecycle) until upstream Makepad officially
  adopts UIScene. Use when debugging iOS 27 launch crashes ("adopting the UIScene
  lifecycle is mandatory"), iOS keyboard inputModeDidChange re-entrancy crashes
  (Issue #1126), unbalanced appearance transitions, or when upgrading Makepad to
  check if the app-side UIScene bridge can be retired in favor of upstream support.
---

# Makepad iOS 27+ UIScene Compatibility Bridge (`makepad-hal`)

Starting with apps linked against the **iOS 27 SDK**, UIKit enforces the `UIScene` lifecycle at launch and aborts immediately if `UIApplicationSceneManifest` is absent. Because Makepad `main` (`15cf31c`, `makepad-hal` UIKit backend) still creates its `UIWindow` inside `HalAppDelegate::application:didFinishLaunchingWithOptions:` and does not declare `UIApplicationSceneManifest`, this repository maintains a minimal Objective-C runtime bridge (decoupled from Makepad's private HAL internals) that should be **retired once upstream Makepad natively adopts `UIScene` and resolves Issue #1126**.

## Architecture of the App-Side Bridge

| File | Responsibility |
| --- | --- |
| [app/src/ios_scene.rs](../../../app/src/ios_scene.rs) | Hooks `-[UIWindow setRootViewController:]` to capture `HalAppDelegate`'s `UIWindow` and `HalViewController`, registers `MakepadSceneDelegate` (`UIResponder` conforming to `UIWindowSceneDelegate`) before `UIApplicationMain`, attaches the captured `UIWindow` to the `UIWindowScene` via `setWindowScene:` (or creates a new `initWithWindowScene:` window on reconnect), forwards `Foreground`/`Background`/`Pause`/`Resume` to `HalAppDelegate`, patches `-[HalKeyboardObserver inputModeDidChange:]` to a no-op (Issue #1126), and provides `active_key_window()` via `connectedScenes`. |
| [app/src/main.rs](../../../app/src/main.rs) | Calls `ios_scene::register_scene_delegate()` before `app::app_main()` on `#[cfg(target_os = "ios")]`. |
| [app/src/app/controllers/events.rs](../../../app/src/app/controllers/events.rs) | Calls `ios_scene::install_keyboard_workarounds()` on `Event::Startup` as belt-and-suspenders after `HalKeyboardObserver` registration. |
| [app/src/mobile_import.rs](../../../app/src/mobile_import.rs) | Dispatches `UIDocumentPickerViewController` presentation onto `NSOperationQueue.mainQueue` (required under `makepad-hal`'s background `makepad-app` thread) and uses `ios_scene::active_key_window()`. |
| [scripts/deploy_ios_device.sh](../../../scripts/deploy_ios_device.sh) & [scripts/package_ios.sh](../../../scripts/package_ios.sh) | Inject `UIApplicationSceneManifest` (`UISceneDelegateClassName = MakepadSceneDelegate`, `UIApplicationSupportsMultipleScenes = false`) into `Info.plist`. |

## Pitfalls Captured from Real iOS 27.2.1 Debugging

1. **Mandatory `UIApplicationSceneManifest` crash on iOS 27 SDK**:
   - *Symptom*: App crashes immediately on icon tap with *"Starting with iOS 27 ... adopting the UIScene lifecycle is mandatory"*.
   - *Fix*: Inject `UIApplicationSceneManifest` into `Info.plist` and register `MakepadSceneDelegate` before `UIApplicationMain`.
2. **Do NOT register both `UIWindowSceneDelegate` and `UISceneDelegate` protocols**:
   - *Symptom*: Panic at startup: `Failed to add protocol UISceneDelegate` in `makepad-objc-sys`.
   - *Cause*: `UIWindowSceneDelegate` already inherits `UISceneDelegate`, so `class_addProtocol(cls, UISceneDelegate)` returns `NO` and `ClassDecl::add_protocol` panics.
   - *Fix*: Only call `decl.add_protocol(Protocol::get("UIWindowSceneDelegate"))`.
3. **Reuse `HalAppDelegate`'s existing `UIWindow` via `setWindowScene:`**:
   - *Symptom*: UIKit logs `Unbalanced calls to begin/end appearance transitions for <HalViewController>`.
   - *Cause*: Detaching `HalViewController` from the window created in `did_finish_launching` and re-attaching it to a second `UIWindow` interrupts its initial appearance transition.
   - *Fix*: Capture the window via `-[UIWindow setRootViewController:]` when `vc` is a `HalViewController`, call `[existing_window setWindowScene: scene]`, and only allocate `[[UIWindow alloc] initWithWindowScene: scene]` when reconnecting after `sceneDidDisconnect:`.
4. **Focusing `TextInput` traps on multi-language iOS (`reloadInputViews` re-entrancy — Makepad Issue #1126)**:
   - *Symptom*: `EXC_BREAKPOINT (SIGTRAP)` with `+[UIKeyboardAutomatic sharedInstance]` appearing twice on the main thread stack inside `becomeFirstResponder` → `UITextInputCurrentInputModeDidChangeNotification` → `reloadInputViews`.
   - *Cause*: `makepad-hal`'s `HalKeyboardObserver::inputModeDidChange:` (`platform/hal/src/backend/apple/uikit/text.rs`) synchronously calls `[view reloadInputViews]` while UIKit holds the `dispatch_once` lock for `+[UIKeyboardAutomatic sharedInstance]`.
   - *Fix*: `ios_scene::install_keyboard_workarounds()` replaces `-[HalKeyboardObserver inputModeDidChange:]` with a no-op via `method_setImplementation`.
   - *Note*: The iOS 27 `UICompatibilityInputViewController assistantBarStyle` crash (Makepad PR #1309) and duplicate `Event::Startup` / `WindowId(1)` shift are already fixed natively in `makepad-hal` (`15cf31c`).

## Migrating Back to Official Upstream Makepad Support

Whenever upgrading the `makepad` git revision in `Cargo.lock`, check whether upstream Makepad has resolved the remaining two conditions:

```bash
rg -n "UIWindowSceneDelegate|UIApplicationSceneManifest|setWindowScene|initWithWindowScene|inputModeDidChange" \
  ~/.cargo/git/checkouts/makepad-*/**/platform/hal/src/backend/apple/uikit/ \
  ~/.cargo/git/checkouts/makepad-*/**/tools/cargo_makepad/src/apple/
```

Retire the bridge only when **both** conditions hold:
1. `cargo-makepad` generates `UIApplicationSceneManifest` in `Info.plist` AND `makepad-hal` registers its own `UIWindowSceneDelegate` (attaching the window to `UIWindowScene` and forwarding scene lifecycle transitions).
2. `makepad-hal` resolves Issue #1126 (no synchronous `reloadInputViews` inside `UITextInputCurrentInputModeDidChangeNotification` in `HalKeyboardObserver`).

### Removal Checklist (Once Upstream Meets Both Conditions)
1. Delete `app/src/ios_scene.rs` and remove `mod ios_scene;` + `ios_scene::register_scene_delegate()` from `app/src/main.rs` and `install_keyboard_workarounds()` from `app/src/app/controllers/events.rs`.
2. Move `active_key_window()` inline into `app/src/mobile_import.rs` (or adopt Makepad's native iOS file picker once available) and keep LAN background task grace handling if needed.
3. Remove the `UIApplicationSceneManifest` Python injection block from `scripts/deploy_ios_device.sh` and `scripts/package_ios.sh`.
4. Delete this skill (`.agents/skills/makepad-ios27-uiscene/`) and verify cold launch, button taps, `TextInput` focus/IME switching, rotation, background/foreground resume, and file import on a physical iOS 27+ device.
