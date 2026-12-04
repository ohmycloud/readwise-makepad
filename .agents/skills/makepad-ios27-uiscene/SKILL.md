---
name: makepad-ios27-uiscene
description: >-
  Temporary compatibility bridge and troubleshooting runbook for running Makepad
  apps on iOS 27+ (mandatory UIScene lifecycle) until upstream Makepad officially
  adopts UIScene. Use when debugging iOS 27 launch crashes ("adopting the UIScene
  lifecycle is mandatory"), iOS unresponsive buttons/touches caused by duplicate
  Startup / WindowId(1) mismatch (EventForOtherWindow), unbalanced appearance
  transitions, or when upgrading Makepad to check if the app-side UIScene bridge
  can be retired in favor of upstream support.
---

# Makepad iOS 27+ UIScene Compatibility Bridge

Starting with apps linked against the **iOS 27 SDK**, UIKit enforces the `UIScene` lifecycle at launch and aborts immediately if `UIApplicationSceneManifest` is absent. Because the pinned Makepad revision (`4f9ce7a`) still uses the legacy `UIApplicationDelegate` + `UIWindow(frame:)` startup path, this repository maintains a minimal app-side bridge that should be **replaced with upstream Makepad's native support** once available.

## Architecture of the App-Side Bridge

| File | Responsibility |
| --- | --- |
| [app/src/ios_scene.rs](../../../app/src/ios_scene.rs) | Registers `MakepadSceneDelegate` (`UIResponder` conforming to `UIWindowSceneDelegate`) before `UIApplicationMain`, attaches Makepad's existing `UIWindow` to the `UIWindowScene` via `setWindowScene:` (or creates a new `initWithWindowScene:` window on reconnect), forwards `Foreground`/`Background`/`Pause`/`Resume`, and provides `active_key_window()` via `connectedScenes`. |
| [app/src/app.rs](../../../app/src/app.rs) (`app_main_ios`) | Guards `Event::Startup` with a one-shot `started` flag on iOS so `App` is constructed exactly once and `main_window` stays at `WindowId(0)`. |
| [app/src/main.rs](../../../app/src/main.rs) | Calls `ios_scene::register_scene_delegate()` and `app::app_main_ios()` on `#[cfg(target_os = "ios")]`. |
| [app/src/mobile_import.rs](../../../app/src/mobile_import.rs) | Uses `ios_scene::active_key_window()` instead of deprecated `UIApplication.keyWindow` when presenting `UIDocumentPickerViewController`. |
| [scripts/deploy_ios_device.sh](../../../scripts/deploy_ios_device.sh) & [scripts/package_ios.sh](../../../scripts/package_ios.sh) | Inject `UIApplicationSceneManifest` (`UISceneDelegateClassName = MakepadSceneDelegate`, `UIApplicationSupportsMultipleScenes = false`) into `Info.plist`. |

## Four Pitfalls Captured from Real iOS 27.2.1 Debugging

1. **Mandatory `UIApplicationSceneManifest` crash on iOS 27 SDK**:
   - *Symptom*: App crashes immediately on icon tap with *"Starting with iOS 27 ... adopting the UIScene lifecycle is mandatory"*.
   - *Fix*: Inject `UIApplicationSceneManifest` into `Info.plist` and register the declared `UISceneDelegateClassName` (`MakepadSceneDelegate`) before `UIApplicationMain`.
2. **Do NOT register both `UIWindowSceneDelegate` and `UISceneDelegate` protocols**:
   - *Symptom*: Panic at startup: `Failed to add protocol UISceneDelegate` in `makepad-objc-sys`.
   - *Cause*: `UIWindowSceneDelegate` already inherits `UISceneDelegate`, so `class_addProtocol(cls, UISceneDelegate)` returns `NO` and `ClassDecl::add_protocol` panics.
   - *Fix*: Only call `decl.add_protocol(Protocol::get("UIWindowSceneDelegate"))`.
3. **Reuse Makepad's existing `UIWindow` via `setWindowScene:`**:
   - *Symptom*: UIKit logs `Unbalanced calls to begin/end appearance transitions for <MakepadViewController>`.
   - *Cause*: Detaching `MakepadViewController` from the window created in `did_finish_launching_with_options` and re-attaching it to a second `UIWindow` interrupts its initial appearance transition.
   - *Fix*: Call `[existing_window setWindowScene: scene]` and store `existing_window` on `MakepadSceneDelegate`; only allocate `[[UIWindow alloc] initWithWindowScene: scene]` if `existing_window == nil` (e.g. reconnecting after disconnect).
4. **All buttons unresponsive on iOS 27 (`EventForOtherWindow` / `WindowId(1)` shift)**:
   - *Symptom*: UI renders properly and `UITouch` events reach `App::handle_event` with accurate coordinates, yet every tap produces `WindowAction::EventForOtherWindow` and zero buttons click.
   - *Cause*: `makepad-platform`'s `IosApp::apply_new_window_geom` fires `IosEvent::Init` (`Event::Startup`) whenever `app.first_draw == true`, and `first_draw` is only cleared later inside `draw_in_rect()`. Under `UIScene`, `viewSafeAreaInsetsDidChange` fires before the first Metal draw, triggering `Event::Startup` **twice**. `_app_main_event_closure!` evaluates the second `App::script_from_value` before dropping the first `App`, so `main_window` is allocated at `WindowId(1, 0)` while `ios_app.rs` hardcodes `window_id: CxWindowPool::id_zero()` (`WindowId(0, 0)`) on all `TouchUpdate` / `LongPress` / `WindowGeomChange` events.
   - *Fix*: Guard `Event::Startup` to run once in `app_main_ios()`.

## Migrating Back to Official Upstream Makepad Support

Whenever upgrading the `makepad` git revision in `Cargo.lock`, check whether upstream Makepad now natively supports the iOS 27 `UIScene` lifecycle:

```bash
# Locate the checked-out makepad commit in Cargo's git cache and inspect iOS platform + cargo-makepad:
rg -n "UIScene|UIWindowSceneDelegate|setWindowScene|initWithWindowScene" \
  ~/.cargo/git/checkouts/makepad-*/**/platform/src/os/apple/ios/ \
  ~/.cargo/git/checkouts/makepad-*/**/tools/cargo_makepad/src/apple/
```

Only retire the app-side bridge when **all three** upstream conditions are verified:
1. `cargo-makepad` generates `UIApplicationSceneManifest` in `Info.plist` for iOS builds.
2. `makepad-platform` defines and registers its own `UIWindowSceneDelegate` (attaching the window to `UIWindowScene` and forwarding scene lifecycle callbacks).
3. `makepad-platform`'s `IosApp::apply_new_window_geom` (or `first_draw` / `init_sent` flag) guarantees `IosEvent::Init` / `Event::Startup` cannot fire twice before the first `draw_in_rect()` (so `main_window` stays at `WindowId(0)`).

### Removal Checklist (Once Upstream Meets All 3 Conditions)
1. Delete `app/src/ios_scene.rs` and remove `mod ios_scene;` + `ios_scene::register_scene_delegate()` from `app/src/main.rs`.
2. Switch `app/src/main.rs` on iOS back to calling `app::app_main()`, and delete `app_main_ios()` from `app/src/app.rs`.
3. Keep `active_key_window()` (inline inside `app/src/mobile_import.rs` or use Makepad's native file picker once available) so `UIDocumentPickerViewController` still finds the scene's key window.
4. Remove the `UIApplicationSceneManifest` Python injection block from `scripts/deploy_ios_device.sh` and `scripts/package_ios.sh`.
5. Delete this skill (`.agents/skills/makepad-ios27-uiscene/`) and verify cold launch, button taps, rotation, background/foreground resume, and file import on a physical iOS 27+ device.
