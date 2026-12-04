---
name: ios-device-deploy
description: >-
  Automates building, font-subsetting, code-signing, provisioning-profile renewal,
  packaging (.ipa), and installing ReadWise onto a connected physical iOS device
  (iPhone/iPad) using Makepad, Xcode, and devicectl. Use this skill whenever the
  user asks to package iOS, build an iOS IPA, renew an iOS provisioning profile,
  or install/deploy/test ReadWise on an iPhone or iOS device (打包 iOS、安装到
  iPhone / iOS 手机、iOS 真机部署、续签描述文件).
---

# ReadWise iOS Device Packaging & Deployment

Use [deploy_ios_device.sh](../../../scripts/deploy_ios_device.sh) to build, optimize, sign, and deploy `readwise-app` onto a connected physical iPhone/iPad. For background context and first-time Xcode setup, see [ios-deploy-guide.md](../../../docs/ios-deploy-guide.md).

## Standard Agent Workflow (Sandbox-Friendly 3 Phases)

Split host/device operations from compilation so the heavy Rust build and font subsetting stay inside the sandbox:

1. **Discover device & renew expired profile** (requires access to CoreDevice, Keychain, and Xcode):
   ```bash
   ./scripts/deploy_ios_device.sh --check
   ```
   - Automatically locates the connected physical iPhone (CoreDevice UUID + hardware UDID + iOS version), valid `Apple Development` signing identity, and non-expired `.mobileprovision` matching the device UDID.
   - If the 7-day free Apple ID profile is missing or expired, automatically locates the helper Xcode project from Xcode DerivedData (or `READWISE_IOS_XCODEPROJ`) and runs `xcodebuild -allowProvisioningUpdates` to renew it.
   - Writes the resolved Bundle ID to `target/dist/ios-device-install/bundle_id.txt`.

2. **Build, prune assets & subset CJK font** (runs inside sandbox):
   ```bash
   ./scripts/deploy_ios_device.sh --build-only
   ```
   - Prepends `target/release-tools/installed/bin` and `$HOME/.cargo/bin` to `PATH` and unsets `RUSTC`/`CARGO` so Homebrew Rust cannot hijack `aarch64-apple-ios`.
   - Builds `aarch64-apple-ios` release (`--locked --offline`), prunes unused Makepad fonts/desktop/Android icons, subsets `LXGWWenKaiRegular.ttf` to Simplified Chinese (~3.5 MB), updates `Info.plist`, and stages `target/dist/ios-device-install/ReadWise.app`.
   - Pass `--debug` if the user wants rapid iteration without release LTO (~6 min on cold build).

3. **Sign, install & launch on device** (requires Keychain & CoreDevice access):
   ```bash
   ./scripts/deploy_ios_device.sh --install-only
   ```
   - Extracts matching entitlements from the profile, embeds `embedded.mobileprovision`, runs `codesign --force --generate-entitlement-der` + `codesign --verify --deep --strict`, installs via `xcrun devicectl device install app`, and attempts `xcrun devicectl device process launch`.
   - Add `--ipa` to also produce a signed `target/dist/ReadWise-iOS-arm64-<version>-signed.ipa`.

## Single-Command Mode (Terminal / Unsandboxed)

For direct human use in macOS Terminal:

```bash
./scripts/deploy_ios_device.sh           # Full release build + sign + install + launch
./scripts/deploy_ios_device.sh --debug   # Fast debug build + sign + install + launch
./scripts/deploy_ios_device.sh --ipa     # Also export signed .ipa to target/dist/
```

For an unsigned release archive (e.g. CI / external re-signing), use [package_ios.sh](../../../scripts/package_ios.sh) instead.

## Verification & Common Failure Handling

- **Build verification**: Confirm `target/dist/ios-device-install/ReadWise.app` exists, `LXGWWenKaiRegular.ttf` subsetting succeeded, and bundle size is ~45–55 MB (uncompressed).
- **Signature verification**: Confirm `codesign --verify --deep --strict` exits 0 and `devicectl device install app` outputs `App installed:`.
- **Launch blocked by profile trust** (`its profile has not been explicitly trusted by the user`): This is expected after renewing a free Apple ID profile, NOT a signing bug. Instruct the user to tap **Settings → General → VPN & Device Management → Developer App → Trust** on the iPhone, then open ReadWise.
- **No helper Xcode project found during renewal**: Ask the user to pass `--xcodeproj <path>` or run a blank Xcode iOS project once on the device with the target Bundle ID so Xcode generates the initial profile.
- **Device shows `connected (no DDI)`**: Ask the user to open Xcode → **Window → Devices and Simulators** and wait for "Preparing device for development" to finish.
- **iOS 27+ UIScene crash or unresponsive touches**: Both packaging scripts inject `UIApplicationSceneManifest` (`MakepadSceneDelegate`), paired with the temporary app-side bridge documented in [makepad-ios27-uiscene](../makepad-ios27-uiscene/SKILL.md) (retire once upstream Makepad officially adopts `UIScene`).
