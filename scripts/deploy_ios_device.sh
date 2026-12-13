#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
REPO_ROOT="$(pwd)"

# Avoid Homebrew rustc/cargo hijacking rustup cross-compilation targets.
unset RUSTC CARGO
export PATH="$REPO_ROOT/target/release-tools/installed/bin:$HOME/.cargo/bin:$PATH"

[[ "$(uname -s)" == Darwin ]] || {
    echo "Error: iOS packaging and deployment require macOS and Xcode." >&2
    exit 1
}

usage() {
    cat <<'EOF'
Usage: ./scripts/deploy_ios_device.sh [options]

Automates building, font-subsetting, signing, installing, and launching ReadWise
on a connected physical iOS device.

Options:
  --check           Inspect connected device, signing cert, and provisioning profile
                    (automatically renews expired profile if an Xcode project is found).
  --build-only      Compile aarch64-apple-ios binary, prune unused resources, subset
                    LXGWWenKaiRegular.ttf, and stage ReadWise.app (no signing/install).
  --install-only    Sign the already-staged ReadWise.app, install it via devicectl,
                    and attempt to launch it on the device.
  --skip-build      Alias for --install-only.
  --debug           Build debug profile instead of release (faster iteration, skips LTO).
  --no-launch       Install on device without attempting remote process launch.
  --ipa             Also package the signed app into target/dist/ReadWise-iOS-*.ipa.
  --bundle-id ID    Override Bundle ID (default: READWISE_IOS_BUNDLE_ID or auto-detected).
  --device ID       Override CoreDevice UUID or hardware UDID (default: auto-detected).
  --profile PATH    Override .mobileprovision path (default: auto-detected / renewed).
  --cert HASH       Override codesigning identity SHA-1 or name (default: auto-detected).
  --xcodeproj PATH  Override helper .xcodeproj used for automatic profile renewal.
  -h, --help        Show this help message.

Environment overrides:
  READWISE_IOS_BUNDLE_ID
  READWISE_IOS_DEVICE
  READWISE_IOS_PROFILE
  READWISE_IOS_CODESIGN_IDENTITY
  READWISE_IOS_XCODEPROJ
  READWISE_IOS_XCODE_SCHEME
EOF
}

MODE="all"
BUILD_PROFILE="release"
DO_LAUNCH=1
MAKE_IPA=0
BUNDLE_ID="${READWISE_IOS_BUNDLE_ID:-}"
DEVICE_OVERRIDE="${READWISE_IOS_DEVICE:-}"
PROFILE_CLI_OVERRIDE=""
PROFILE_ENV_HINT="${READWISE_IOS_PROFILE:-}"
CERT_OVERRIDE="${READWISE_IOS_CODESIGN_IDENTITY:-}"
XCODEPROJ_OVERRIDE="${READWISE_IOS_XCODEPROJ:-}"
XCODE_SCHEME="${READWISE_IOS_XCODE_SCHEME:-}"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --check) MODE="check"; shift ;;
        --build-only) MODE="build"; shift ;;
        --install-only|--skip-build) MODE="install"; shift ;;
        --debug) BUILD_PROFILE="debug"; shift ;;
        --no-launch) DO_LAUNCH=0; shift ;;
        --ipa) MAKE_IPA=1; shift ;;
        --bundle-id) BUNDLE_ID="$2"; shift 2 ;;
        --device) DEVICE_OVERRIDE="$2"; shift 2 ;;
        --profile) PROFILE_CLI_OVERRIDE="$2"; shift 2 ;;
        --cert) CERT_OVERRIDE="$2"; shift 2 ;;
        --xcodeproj) XCODEPROJ_OVERRIDE="$2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "Unknown option: $1" >&2; usage >&2; exit 2 ;;
    esac
done

VERSION="$(python3 -c 'import tomllib; print(tomllib.load(open("app/Cargo.toml", "rb"))["package"]["version"])')"
STAGE_DIR="$REPO_ROOT/target/dist/ios-device-install"
APP_DIR="$STAGE_DIR/ReadWise.app"

discover_device() {
    local json_tmp
    json_tmp="$(mktemp /tmp/readwise-ios-devices.XXXXXX.json)"
    trap 'rm -f "$json_tmp"' RETURN
    xcrun devicectl list devices --json-output "$json_tmp" >/dev/null
    python3 - "$json_tmp" "$DEVICE_OVERRIDE" <<'PY'
import json, sys

with open(sys.argv[1], "r", encoding="utf-8") as f:
    data = json.load(f)
wanted = sys.argv[2].strip().lower()
devices = data.get("result", {}).get("devices", [])

candidates = []
for dev in devices:
    hw = dev.get("hardwareProperties", {})
    if hw.get("reality") != "physical" or hw.get("platform") != "iOS":
        continue
    conn = dev.get("connectionProperties", {})
    dev_props = dev.get("deviceProperties", {})
    ident = dev.get("identifier", "")
    udid = hw.get("udid", "")
    name = dev_props.get("name", "iPhone")
    os_ver = dev_props.get("osVersionNumber", "unknown")
    tunnel = conn.get("tunnelState", "")
    pairing = conn.get("pairingState", "")
    transport = conn.get("transportType", "")
    if wanted:
        if wanted not in {ident.lower(), udid.lower(), name.lower()}:
            continue
    score = 0
    if tunnel == "connected":
        score += 4
    if transport == "wired":
        score += 2
    if pairing == "paired":
        score += 1
    candidates.append((score, ident, udid, name, os_ver, tunnel or pairing))

if not candidates:
    sys.exit(1)

candidates.sort(key=lambda item: item[0], reverse=True)
_, ident, udid, name, os_ver, state = candidates[0]
print(f"{ident}\t{udid}\t{name}\t{os_ver}\t{state}")
PY
}

discover_cert() {
    if [[ -n "$CERT_OVERRIDE" ]]; then
        printf '%s\n' "$CERT_OVERRIDE"
        return 0
    fi
    local line hash
    line="$(security find-identity -v -p codesigning | grep -E 'Apple Development|iPhone Developer' | head -n 1 || true)"
    hash="$(printf '%s\n' "$line" | awk '{print $2}')"
    [[ -n "$hash" ]] || {
        echo "Error: No valid 'Apple Development' signing identity found in Keychain." >&2
        exit 1
    }
    printf '%s\n' "$hash"
}

find_valid_profile() {
    local target_udid="$1"
    local preferred_bundle="$2"
    python3 - "$target_udid" "$preferred_bundle" "$PROFILE_CLI_OVERRIDE" "$PROFILE_ENV_HINT" <<'PY'
import datetime, fnmatch, glob, os, plistlib, subprocess, sys

target_udid = sys.argv[1]
preferred_bundle = sys.argv[2]
cli_override = sys.argv[3]
env_hint = sys.argv[4]

if cli_override:
    paths = [cli_override]
else:
    search_dirs = [
        os.path.expanduser("~/Library/Developer/Xcode/UserData/Provisioning Profiles"),
        os.path.expanduser("~/Library/MobileDevice/Provisioning Profiles"),
    ]
    paths = []
    if env_hint and os.path.isfile(env_hint):
        paths.append(env_hint)
    for d in search_dirs:
        if os.path.isdir(d):
            for p in glob.glob(os.path.join(d, "*.mobileprovision")):
                if p not in paths:
                    paths.append(p)

now = datetime.datetime.now(datetime.timezone.utc).replace(tzinfo=None)
matches = []

for path in paths:
    if not os.path.isfile(path):
        continue
    proc = subprocess.run(
        ["security", "cms", "-D", "-i", path],
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    )
    if proc.returncode != 0:
        continue
    try:
        prof = plistlib.loads(proc.stdout)
    except Exception:
        continue
    exp = prof.get("ExpirationDate")
    if not exp or exp <= now:
        continue
    devices = prof.get("ProvisionedDevices", [])
    if target_udid and devices and target_udid not in devices:
        continue
    app_id = prof.get("Entitlements", {}).get("application-identifier", "")
    prefixes = prof.get("ApplicationIdentifierPrefix", [])
    bundle = app_id
    if prefixes and app_id.startswith(prefixes[0] + "."):
        bundle = app_id[len(prefixes[0]) + 1:]
    if preferred_bundle:
        if not fnmatch.fnmatchcase(preferred_bundle, bundle):
            continue
        resolved_bundle = preferred_bundle
    else:
        if "readwise" not in bundle.lower():
            continue
        resolved_bundle = bundle
    exact_score = 1 if "*" not in bundle else 0
    matches.append((exact_score, exp, path, resolved_bundle))

if not matches:
    sys.exit(1)

matches.sort(key=lambda item: (item[0], item[1]), reverse=True)
_, exp, path, resolved_bundle = matches[0]
print(f"{path}\t{resolved_bundle}\t{exp.strftime('%Y-%m-%d %H:%M:%S UTC')}")
PY
}

discover_helper_xcodeproj() {
    if [[ -n "$XCODEPROJ_OVERRIDE" ]]; then
        printf '%s\n' "$XCODEPROJ_OVERRIDE"
        return 0
    fi
    python3 - <<'PY'
import glob, os, plistlib, sys

derived = os.path.expanduser("~/Library/Developer/Xcode/DerivedData")
candidates = []
for info in glob.glob(os.path.join(derived, "*", "info.plist")):
    try:
        with open(info, "rb") as f:
            data = plistlib.load(f)
    except Exception:
        continue
    ws = data.get("WorkspacePath", "")
    if ws.endswith(".xcodeproj") and "readwise" in os.path.basename(ws).lower() and os.path.isdir(ws):
        accessed = data.get("LastAccessedDate")
        candidates.append((str(accessed or ""), ws))

if not candidates:
    sys.exit(1)

candidates.sort(reverse=True)
print(candidates[0][1])
PY
}

renew_profile_via_xcode() {
    local target_udid="$1"
    local proj scheme
    proj="$(discover_helper_xcodeproj || true)"
    if [[ -z "$proj" || ! -d "$proj" ]]; then
        echo "Error: No valid provisioning profile found and no helper Xcode project discovered." >&2
        echo "Hint: Open Xcode and run an empty iOS project with Bundle ID '${BUNDLE_ID:-com.ohmycloudy.readwise}' on this device once, or pass --xcodeproj <path>." >&2
        exit 1
    fi
    scheme="$XCODE_SCHEME"
    if [[ -z "$scheme" ]]; then
        scheme="$(basename "$proj" .xcodeproj)"
    fi
    echo "==> Provisioning profile missing or expired; renewing via Xcode ($proj, scheme=$scheme)..."
    xcodebuild \
        -project "$proj" \
        -scheme "$scheme" \
        -destination "id=$target_udid" \
        -allowProvisioningUpdates \
        build >/dev/null
}

resolve_bundle_id_for_build() {
    if [[ -n "$BUNDLE_ID" ]]; then
        return 0
    fi
    # In --build-only mode (sandbox-friendly), read cached bundle id if present,
    # otherwise fall back to the default project bundle id.
    if [[ -f "$STAGE_DIR/bundle_id.txt" ]]; then
        BUNDLE_ID="$(cat "$STAGE_DIR/bundle_id.txt")"
    else
        BUNDLE_ID="com.ohmycloudy.readwise"
    fi
}

run_check() {
    echo "==> Checking connected iOS device..."
    local dev_line
    dev_line="$(discover_device)" || {
        echo "Error: No paired/connected physical iOS device found via xcrun devicectl." >&2
        exit 1
    }
    IFS=$'\t' read -r DEVICE_COREDEVICE_ID DEVICE_UDID DEVICE_NAME DEVICE_OS DEVICE_STATE <<<"$dev_line"
    echo "    Device: $DEVICE_NAME (iOS $DEVICE_OS, state=$DEVICE_STATE)"
    echo "    CoreDevice UUID: $DEVICE_COREDEVICE_ID"
    echo "    Hardware UDID:   $DEVICE_UDID"

    CERT_HASH="$(discover_cert)"
    echo "    Signing Identity: $CERT_HASH"

    local prof_line=""
    if ! prof_line="$(find_valid_profile "$DEVICE_UDID" "$BUNDLE_ID")"; then
        renew_profile_via_xcode "$DEVICE_UDID"
        prof_line="$(find_valid_profile "$DEVICE_UDID" "$BUNDLE_ID")" || {
            echo "Error: Xcode build succeeded, but still no valid profile found for UDID $DEVICE_UDID." >&2
            exit 1
        }
    fi
    IFS=$'\t' read -r PROFILE_PATH RESOLVED_BUNDLE PROFILE_EXPIRES <<<"$prof_line"
    BUNDLE_ID="$RESOLVED_BUNDLE"
    mkdir -p "$STAGE_DIR"
    printf '%s\n' "$BUNDLE_ID" > "$STAGE_DIR/bundle_id.txt"
    echo "    Bundle ID: $BUNDLE_ID"
    echo "    Profile:   $PROFILE_PATH (expires $PROFILE_EXPIRES)"
}

ensure_patched_cargo_makepad() {
    local tool_bin="$REPO_ROOT/target/release-tools/installed/bin/cargo-makepad"
    local stamp="$REPO_ROOT/target/release-tools/installed/.makepad-rev"
    local locked_rev
    locked_rev="$(python3 -c '
import pathlib, tomllib
lock = tomllib.loads(pathlib.Path("Cargo.lock").read_text())
revs = {p["source"].split("#")[1] for p in lock["package"]
        if p.get("source", "").startswith("git+https://github.com/makepad/makepad?")}
assert len(revs) == 1
print(revs.pop())
')"
    if [[ ! -x "$tool_bin" ]] || [[ "$(cat "$stamp" 2>/dev/null || true)" != "$locked_rev" ]]; then
        echo "==> Installing pinned cargo-makepad ($locked_rev) with build-device support..."
        python3 scripts/install_release_tools.py
    fi
}

run_build() {
    ensure_patched_cargo_makepad
    resolve_bundle_id_for_build
    local org="${BUNDLE_ID%.*}"
    local app_name="${BUNDLE_ID##*.}"
    local cargo_flags=(-p readwise-app --locked --offline)
    local out_dir="target/apple/makepad-apple-app/aarch64-apple-ios/debug/readwise-app.app"
    if [[ "$BUILD_PROFILE" == "release" ]]; then
        cargo_flags+=(--release)
        out_dir="target/apple/makepad-apple-app/aarch64-apple-ios/release/readwise-app.app"
    fi

    echo "==> Building ReadWise for aarch64-apple-ios ($BUILD_PROFILE, bundle=$BUNDLE_ID)..."
    cargo makepad apple ios "--org=$org" "--app=$app_name" build-device "${cargo_flags[@]}"

    echo "==> Staging and optimizing $APP_DIR..."
    mkdir -p "$STAGE_DIR"
    rm -rf "$APP_DIR"
    ditto "$out_dir" "$APP_DIR"
    rm -rf "$APP_DIR/_CodeSignature"
    rm -f "$APP_DIR/embedded.mobileprovision"
    codesign --remove-signature "$APP_DIR/readwise-app" 2>/dev/null || true

    # Prune unused Makepad widget fonts and desktop/Android packaging icons.
    rm -f \
        "$APP_DIR/makepad/makepad_widgets/resources/LXGWWenKaiBold.ttf" \
        "$APP_DIR/makepad/makepad_widgets/resources/NotoColorEmoji.ttf" \
        "$APP_DIR/makepad/makepad_widgets/resources/NewCMMath-Regular.otf" \
        "$APP_DIR/makepad/makepad_widgets/resources/fa-solid-900.ttf" \
        "$APP_DIR/makepad/makepad_widgets/resources/jetbrains_mono_variable.ttf" \
        "$APP_DIR/makepad/makepad_widgets/resources/NotoSans-Regular.ttf" \
        "$APP_DIR/makepad/readwise_app/resources/icon.icns" \
        "$APP_DIR/makepad/readwise_app/resources/icon.ico" \
        "$APP_DIR/makepad/readwise_app/resources/icon.svg" \
        "$APP_DIR/makepad/readwise_app/resources/icon-small.svg" \
        "$APP_DIR/makepad/readwise_app/resources/"icon_*.png \
        "$APP_DIR/makepad/readwise_app/resources/lan_transfer.html"
    rm -rf "$APP_DIR/makepad/readwise_app/resources/android"

    local cjk_font="$APP_DIR/makepad/makepad_widgets/resources/LXGWWenKaiRegular.ttf"
    if [[ -f "$cjk_font" ]]; then
        python3 scripts/subset_cjk_font.py "$cjk_font" "$cjk_font" "$REPO_ROOT"
    fi

    /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VERSION" "$APP_DIR/Info.plist"
    /usr/libexec/PlistBuddy -c "Set :CFBundleVersion $VERSION" "$APP_DIR/Info.plist"
    /usr/libexec/PlistBuddy -c 'Set :CFBundleDisplayName ReadWise' "$APP_DIR/Info.plist"
    # iOS 27+ SDK requires adopting the UIScene lifecycle (`UIApplicationSceneManifest`).
    python3 - "$APP_DIR/Info.plist" <<'PY'
import plistlib, sys
path = sys.argv[1]
with open(path, "rb") as f:
    plist = plistlib.load(f)
plist["NSLocalNetworkUsageDescription"] = (
    "ReadWise uses the local network only when you start Wi-Fi book transfer "
    "to receive EPUB and PDF files from a browser on the same Wi-Fi."
)
plist["UIApplicationSceneManifest"] = {
    "UIApplicationSupportsMultipleScenes": False,
    "UISceneConfigurations": {
        "UIWindowSceneSessionRoleApplication": [
            {
                "UISceneConfigurationName": "Default Configuration",
                "UISceneDelegateClassName": "MakepadSceneDelegate",
            }
        ]
    },
}
with open(path, "wb") as f:
    plistlib.dump(plist, f, fmt=plistlib.FMT_XML)
PY
    printf '%s\n' "$BUNDLE_ID" > "$STAGE_DIR/bundle_id.txt"
    echo "==> Staged app size: $(du -sh "$APP_DIR" | awk '{print $1}')"
}

run_sign_and_install() {
    [[ -d "$APP_DIR" ]] || {
        echo "Error: Staged app not found at $APP_DIR. Run without --install-only first." >&2
        exit 1
    }
    local plist_bundle
    plist_bundle="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$APP_DIR/Info.plist")"
    if [[ "$plist_bundle" != "$BUNDLE_ID" ]]; then
        /usr/libexec/PlistBuddy -c "Set :CFBundleIdentifier $BUNDLE_ID" "$APP_DIR/Info.plist"
    fi

    echo "==> Signing $APP_DIR..."
    security cms -D -i "$PROFILE_PATH" > "$STAGE_DIR/profile.plist"
    python3 - "$STAGE_DIR/profile.plist" "$STAGE_DIR/entitlements.plist" "$BUNDLE_ID" <<'PY'
import datetime, fnmatch, plistlib, sys
with open(sys.argv[1], "rb") as f:
    profile = plistlib.load(f)
if profile["ExpirationDate"] <= datetime.datetime.now(datetime.timezone.utc).replace(tzinfo=None):
    raise SystemExit("Provisioning profile expired")
entitlements = profile["Entitlements"]
prefix = profile["ApplicationIdentifierPrefix"][0]
app_id = prefix + "." + sys.argv[3]
if not fnmatch.fnmatchcase(app_id, entitlements["application-identifier"]):
    raise SystemExit(f"Profile App ID {entitlements['application-identifier']} does not match {app_id}")
entitlements["application-identifier"] = app_id
if "keychain-access-groups" in entitlements:
    entitlements["keychain-access-groups"] = [
        s.replace("*", sys.argv[3]) for s in entitlements["keychain-access-groups"]
    ]
with open(sys.argv[2], "wb") as f:
    plistlib.dump(entitlements, f)
PY
    cp "$PROFILE_PATH" "$APP_DIR/embedded.mobileprovision"
    codesign --force --sign "$CERT_HASH" --entitlements "$STAGE_DIR/entitlements.plist" --generate-entitlement-der "$APP_DIR"
    codesign --verify --deep --strict "$APP_DIR"

    if [[ "$MAKE_IPA" -eq 1 ]]; then
        local ipa_stage="$STAGE_DIR/ipa-payload"
        local archive="$REPO_ROOT/target/dist/ReadWise-iOS-arm64-$VERSION-signed.ipa"
        rm -rf "$ipa_stage" "$archive"
        mkdir -p "$ipa_stage/Payload"
        ditto "$APP_DIR" "$ipa_stage/Payload/ReadWise.app"
        (cd "$ipa_stage" && /usr/bin/zip -9qry "$archive" Payload)
        unzip -tq "$archive" >/dev/null
        echo "==> Signed IPA: $archive ($(du -sh "$archive" | awk '{print $1}'))"
    fi

    echo "==> Installing onto $DEVICE_NAME (iOS $DEVICE_OS)..."
    xcrun devicectl device install app --device "$DEVICE_COREDEVICE_ID" "$APP_DIR"

    if [[ "$DO_LAUNCH" -eq 1 ]]; then
        echo "==> Launching $BUNDLE_ID on $DEVICE_NAME..."
        local launch_err
        if ! launch_err="$(xcrun devicectl device process launch --device "$DEVICE_COREDEVICE_ID" "$BUNDLE_ID" 2>&1)"; then
            if grep -qi "not been explicitly trusted" <<<"$launch_err"; then
                echo ""
                echo "Installed successfully, but iOS requires one-time manual trust for this provisioning profile:"
                echo "  Settings -> General -> VPN & Device Management -> Developer App -> Trust"
                echo "Then tap ReadWise on the Home Screen (or re-run with --install-only)."
            else
                echo "$launch_err" >&2
                exit 1
            fi
        else
            echo "$launch_err"
        fi
    fi
}

case "$MODE" in
    check)
        run_check
        ;;
    build)
        run_build
        ;;
    install)
        run_check
        run_sign_and_install
        ;;
    all)
        run_check
        run_build
        run_sign_and_install
        ;;
esac
