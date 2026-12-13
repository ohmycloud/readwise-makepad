#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
unset RUSTC CARGO
export PATH="$(pwd)/target/release-tools/installed/bin:$HOME/.cargo/bin:$PATH"
[[ "$(uname -s)" == Darwin ]] || { echo 'iOS packaging requires macOS and Xcode' >&2; exit 1; }
version="$(python3 -c 'import tomllib; print(tomllib.load(open("app/Cargo.toml", "rb"))["package"]["version"])')"
bundle_id="${READWISE_IOS_BUNDLE_ID:-org.ohmycloud.readwise}"
identity="${READWISE_IOS_CODESIGN_IDENTITY:-}"
profile="${READWISE_IOS_PROFILE:-}"
if [[ -n "$identity" || -n "$profile" ]]; then
    [[ -n "$identity" && -f "$profile" ]] || { echo 'Set both READWISE_IOS_CODESIGN_IDENTITY and READWISE_IOS_PROFILE' >&2; exit 1; }
fi
# Ensure the pinned cargo-makepad with `build-device` support is installed.
tool_bin="$(pwd)/target/release-tools/installed/bin/cargo-makepad"
stamp="$(pwd)/target/release-tools/installed/.makepad-rev"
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
cargo makepad apple ios "--org=${bundle_id%.*}" "--app=${bundle_id##*.}" \
    build-device -p readwise-app --release --locked --offline
stage="target/dist/ios-stage"
app="$stage/Payload/ReadWise.app"
mkdir -p "$stage/Payload"
rm -rf "$app"
ditto target/apple/makepad-apple-app/aarch64-apple-ios/release/readwise-app.app "$app"
rm -rf "$app/_CodeSignature"
rm -f "$app/embedded.mobileprovision"
codesign --remove-signature "$app/readwise-app" 2>/dev/null || true
# Prune unused Makepad widget fonts and desktop/Android packaging icons while
# retaining LXGWWenKaiRegular.ttf, IBMPlexSans/LiberationMono, SVG UI icons,
# and third-party/typst-assets license notices.
rm -f \
    "$app/makepad/makepad_widgets/resources/LXGWWenKaiBold.ttf" \
    "$app/makepad/makepad_widgets/resources/NotoColorEmoji.ttf" \
    "$app/makepad/makepad_widgets/resources/NewCMMath-Regular.otf" \
    "$app/makepad/makepad_widgets/resources/fa-solid-900.ttf" \
    "$app/makepad/makepad_widgets/resources/jetbrains_mono_variable.ttf" \
    "$app/makepad/makepad_widgets/resources/NotoSans-Regular.ttf" \
    "$app/makepad/readwise_app/resources/icon.icns" \
    "$app/makepad/readwise_app/resources/icon.ico" \
    "$app/makepad/readwise_app/resources/icon.svg" \
    "$app/makepad/readwise_app/resources/icon-small.svg" \
    "$app/makepad/readwise_app/resources/"icon_*.png \
    "$app/makepad/readwise_app/resources/lan_transfer.html"
rm -rf "$app/makepad/readwise_app/resources/android"
# Subset LXGWWenKaiRegular.ttf to Simplified Chinese + app/vocab symbols
# (drops Traditional-only CJK, Japanese Kana/Kanji, Korean Hangul: 19.1 MB -> ~3.5 MB).
cjk_font="$app/makepad/makepad_widgets/resources/LXGWWenKaiRegular.ttf"
if [[ -f "$cjk_font" ]]; then
    python3 scripts/subset_cjk_font.py "$cjk_font" "$cjk_font" "$(pwd)"
fi
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $version" "$app/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $version" "$app/Info.plist"
/usr/libexec/PlistBuddy -c 'Set :CFBundleDisplayName ReadWise' "$app/Info.plist"
# iOS 27+ SDK requires adopting the UIScene lifecycle (`UIApplicationSceneManifest`).
python3 - "$app/Info.plist" <<'PY'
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
suffix=unsigned
if [[ -n "$identity" ]]; then
    security cms -D -i "$profile" > "$stage/profile.plist"
    python3 - "$stage/profile.plist" "$stage/entitlements.plist" "$bundle_id" <<'PY'
import datetime, fnmatch, plistlib, sys
with open(sys.argv[1], 'rb') as f:
    profile = plistlib.load(f)
if profile['ExpirationDate'] < datetime.datetime.now(datetime.timezone.utc).replace(tzinfo=None):
    raise SystemExit('Provisioning profile expired')
entitlements = profile['Entitlements']
prefix = profile['ApplicationIdentifierPrefix'][0]
app_id = prefix + '.' + sys.argv[3]
if not fnmatch.fnmatchcase(app_id, entitlements['application-identifier']):
    raise SystemExit('Profile does not match bundle identifier')
entitlements['application-identifier'] = app_id
if 'keychain-access-groups' in entitlements:
    entitlements['keychain-access-groups'] = [s.replace('*', sys.argv[3]) for s in entitlements['keychain-access-groups']]
with open(sys.argv[2], 'wb') as f:
    plistlib.dump(entitlements, f)
PY
    cp "$profile" "$app/embedded.mobileprovision"
    codesign --force --sign "$identity" --entitlements "$stage/entitlements.plist" --generate-entitlement-der "$app"
    codesign --verify --deep --strict "$app"
    suffix=signed
fi
archive="$(pwd)/target/dist/ReadWise-iOS-arm64-$version-$suffix.ipa"
rm -f "$archive"
(cd "$stage" && /usr/bin/zip -9qry "$archive" Payload)
unzip -tq "$archive"
echo "iOS IPA: $archive"
[[ "$suffix" != unsigned ]] || echo 'Unsigned device IPA: re-sign before installing; not an App Store submission.'
