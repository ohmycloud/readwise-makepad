#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "$0")" && pwd)"
project_dir="$(cd "$script_dir/.." && pwd)"
cd "$project_dir"

# Ensure rustup's cargo/rustc (which has Android targets installed) takes
# precedence over any Homebrew/system rustc in PATH.
if [[ -d "$HOME/.cargo/bin" ]]; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi
unset RUSTC CARGO

app_version="$(awk '
    /^\[package\]$/ { in_package = 1; next }
    /^\[/ { in_package = 0 }
    in_package && /^version[[:space:]]*=/ {
        value = $0
        sub(/^[^=]*=[[:space:]]*"/, "", value)
        sub(/"[[:space:]]*$/, "", value)
        print value
        exit
    }
' app/Cargo.toml)"

if [[ -z "$app_version" ]]; then
    echo "Could not read readwise-app version from app/Cargo.toml" >&2
    exit 1
fi

android_abi="${READWISE_ANDROID_ABI:-aarch64}"
version_code="${READWISE_ANDROID_VERSION_CODE:-2}"
dist_dir="$project_dir/target/dist"

# Validate the workspace lockfile first. `cargo makepad android` builds via a
# generated single-crate wrapper workspace that excludes `readwise-web`, so its
# copied wrapper Cargo.lock prunes web-only entries and cannot take `--locked`
# directly; `--offline` still pins every dependency to the local lockfile/cache.
cargo metadata --locked --offline --no-deps --format-version 1 >/dev/null

# `cargo makepad android` generates a standalone wrapper Cargo.toml without the
# root `[profile.release]` table; forward release size settings explicitly.
export CARGO_PROFILE_RELEASE_OPT_LEVEL="${CARGO_PROFILE_RELEASE_OPT_LEVEL:-z}"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS="${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-1}"
export CARGO_PROFILE_RELEASE_STRIP="${CARGO_PROFILE_RELEASE_STRIP:-symbols}"

common_args=(
    "--abi=$android_abi"
    "--version-code=$version_code"
)

if [[ -n "${READWISE_ANDROID_SDK_PATH:-}" ]]; then
    common_args+=("--sdk-path=$READWISE_ANDROID_SDK_PATH")
fi

cargo makepad android "${common_args[@]}" build \
    -p readwise-app --release --offline

# cargo-makepad currently generates a fixed MakepadApp subclass and does not
# include app-owned Java sources. Compile our picker and LAN service into its
# persistent Java output, then run the packager once more. On the second pass
# cargo-makepad reuses those classes while rebuilding/signing the APK.
android_build_root="$project_dir/target/android/makepad-android-apk/readwise_app"
generated_activity="$android_build_root/tmp/org/ohmycloud/readwise/MakepadApp.java"
java_classes="$android_build_root/java"
activity_source="$project_dir/app/android/MakepadApp.java"

if [[ ! -f "$generated_activity" || ! -d "$java_classes" ]]; then
    echo "cargo-makepad did not generate the expected Android Java staging tree" >&2
    exit 1
fi

if [[ -n "${READWISE_ANDROID_SDK_PATH:-}" ]]; then
    android_sdk_dir="$(cd "$READWISE_ANDROID_SDK_PATH" && pwd)"
else
    android_jar_guess="$(find "$HOME/.cargo/git/checkouts" -type f \
        -path '*/tools/cargo_makepad/android_33_*/platforms/*/android.jar' \
        -print -quit 2>/dev/null)"
    if [[ -z "$android_jar_guess" ]]; then
        echo "Could not locate cargo-makepad's Android SDK; set READWISE_ANDROID_SDK_PATH" >&2
        exit 1
    fi
    android_sdk_dir="$(dirname "$(dirname "$(dirname "$android_jar_guess")")")"
fi

android_jar="$(find "$android_sdk_dir/platforms" -type f -name android.jar -print -quit)"
if [[ -z "$android_jar" ]]; then
    echo "Could not locate android.jar under $android_sdk_dir/platforms" >&2
    exit 1
fi

install -m 0644 "$activity_source" "$generated_activity"
cargo makepad android "${common_args[@]}" javac \
    -source 1.8 \
    -target 1.8 \
    -Xlint:-options \
    -classpath "$android_jar:$java_classes" \
    -d "$java_classes" \
    "$generated_activity"

activity_class="$java_classes/org/ohmycloud/readwise/MakepadApp.class"
if [[ ! -f "$activity_class" ]] \
    || ! grep -a -q 'nativeOnEpubPickerResult' "$activity_class" \
    || ! grep -a -q 'startLanTransferService' "$activity_class" \
    || ! grep -a -q 'requestLanBackgroundAccess' "$activity_class" \
    || [[ ! -f "$java_classes/org/ohmycloud/readwise/MakepadApp\$LanTransferService.class" ]]; then
    echo "Android EPUB import and LAN service bridges did not compile correctly" >&2
    exit 1
fi

cargo makepad android "${common_args[@]}" build \
    -p readwise-app --release --offline

built_apk="$project_dir/target/android/makepad-android-apk/readwise_app/apk/read_wise.apk"
dist_apk="$dist_dir/ReadWise-android-$android_abi-$app_version.apk"

if [[ ! -f "$built_apk" ]]; then
    echo "Expected APK was not generated at $built_apk" >&2
    exit 1
fi

built_dex="$android_build_root/apk/classes.dex"
if [[ ! -f "$built_dex" ]] \
    || ! grep -a -q 'openEpubPicker' "$built_dex" \
    || ! grep -a -q 'nativeOnEpubPickerResult' "$built_dex" \
    || ! grep -a -q 'nativeOnLanTransferServiceStopped' "$built_dex" \
    || ! grep -a -q 'MakepadApp\$LanTransferService' "$built_dex"; then
    echo "Generated APK is missing an Android EPUB import or LAN service bridge" >&2
    exit 1
fi

prune_android_archive() {
    local src_archive="$1"
    local dst_archive="$2"
    local asset_prefix="$3"
    python3 - "$src_archive" "$dst_archive" "$asset_prefix" "$project_dir" <<'PY'
import os, subprocess, sys, tempfile, zipfile

src_path, dst_path, asset_prefix, project_dir = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]

cjk_font_entry = f"{asset_prefix}makepad/makepad_widgets/resources/LXGWWenKaiRegular.ttf"
drop_exact = {
    f"{asset_prefix}makepad/makepad_widgets/resources/LXGWWenKaiBold.ttf",
    f"{asset_prefix}makepad/makepad_widgets/resources/NotoColorEmoji.ttf",
    f"{asset_prefix}makepad/makepad_widgets/resources/NewCMMath-Regular.otf",
    f"{asset_prefix}makepad/makepad_widgets/resources/fa-solid-900.ttf",
    f"{asset_prefix}makepad/makepad_widgets/resources/jetbrains_mono_variable.ttf",
    f"{asset_prefix}makepad/makepad_widgets/resources/NotoSans-Regular.ttf",
    f"{asset_prefix}makepad/readwise_app/resources/icon.icns",
    f"{asset_prefix}makepad/readwise_app/resources/icon.ico",
    f"{asset_prefix}makepad/readwise_app/resources/icon.svg",
    f"{asset_prefix}makepad/readwise_app/resources/icon-small.svg",
    f"{asset_prefix}makepad/readwise_app/resources/lan_transfer.html",
}
drop_prefixes = (
    f"{asset_prefix}makepad/readwise_app/resources/android/",
    "META-INF/",
)
icon_png_prefix = f"{asset_prefix}makepad/readwise_app/resources/icon_"

def should_drop(name: str) -> bool:
    if name in drop_exact:
        return True
    if any(name.startswith(p) for p in drop_prefixes):
        return True
    if name.startswith(icon_png_prefix) and name.endswith(".png"):
        return True
    return False

with zipfile.ZipFile(src_path, "r") as zin, zipfile.ZipFile(
    dst_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9
) as zout:
    for info in zin.infolist():
        if should_drop(info.filename):
            continue
        data = zin.read(info.filename)
        if info.filename == cjk_font_entry:
            with tempfile.TemporaryDirectory() as tmpdir:
                raw_font = os.path.join(tmpdir, "LXGWWenKaiRegular.ttf")
                sub_font = os.path.join(tmpdir, "LXGWWenKaiRegular-sc.ttf")
                with open(raw_font, "wb") as f:
                    f.write(data)
                subprocess.check_call([
                    sys.executable,
                    os.path.join(project_dir, "scripts", "subset_cjk_font.py"),
                    raw_font,
                    sub_font,
                    project_dir,
                ])
                with open(sub_font, "rb") as f:
                    data = f.read()
        out_info = zipfile.ZipInfo(filename=info.filename, date_time=info.date_time)
        out_info.compress_type = info.compress_type
        out_info.external_attr = info.external_attr
        out_info.flag_bits = info.flag_bits & ~0x8
        if info.compress_type == zipfile.ZIP_STORED:
            zout.writestr(out_info, data, compress_type=zipfile.ZIP_STORED)
        else:
            zout.writestr(out_info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
PY
}

if [[ -d "$android_sdk_dir/openjdk" ]]; then
    export JAVA_HOME="$android_sdk_dir/openjdk"
fi
java_bin="$android_sdk_dir/openjdk/bin/java"
if [[ ! -x "$java_bin" ]]; then
    java_bin="$(command -v java)"
fi
zipalign_bin="$(find "$android_sdk_dir/build-tools" -type f -name zipalign -print -quit)"
apksigner_jar="$(find "$android_sdk_dir/build-tools" -type f -name apksigner.jar -print -quit)"
debug_keystore="$(find "$HOME/.cargo/git/checkouts" -type f \
    -path '*/tools/cargo_makepad/debug.keystore' -print -quit 2>/dev/null || true)"

if [[ -z "$zipalign_bin" || -z "$apksigner_jar" || -z "$debug_keystore" ]]; then
    echo "Could not locate zipalign, apksigner.jar, or cargo-makepad debug.keystore" >&2
    exit 1
fi

pruned_unaligned_apk="$android_build_root/apk/read_wise.pruned.unaligned.apk"
pruned_apk="$android_build_root/apk/read_wise.pruned.apk"
rm -f "$pruned_unaligned_apk" "$pruned_apk"
prune_android_archive "$built_apk" "$pruned_unaligned_apk" "assets/"
"$zipalign_bin" -f 4 "$pruned_unaligned_apk" "$pruned_apk"
"$java_bin" -jar "$apksigner_jar" sign \
    -ks "$debug_keystore" \
    --ks-key-alias androiddebugkey \
    --ks-pass pass:android \
    "$pruned_apk"
"$java_bin" -jar "$apksigner_jar" verify "$pruned_apk"

mkdir -p "$dist_dir"
install -m 0644 "$pruned_apk" "$dist_apk"
test -s "$dist_apk"

echo "Android APK: $dist_apk"
echo "The APK uses cargo-makepad's development signature and is intended for device testing."

release_keystore="${READWISE_ANDROID_KEYSTORE:-}"
if [[ -z "$release_keystore" ]]; then
    echo "Set READWISE_ANDROID_KEYSTORE and MAKEPAD_KEYSTORE_PASS to also build a Play Store AAB."
    exit 0
fi

if [[ ! -f "$release_keystore" ]]; then
    echo "Release keystore does not exist: $release_keystore" >&2
    exit 1
fi

if [[ -z "${MAKEPAD_KEYSTORE_PASS:-}" ]]; then
    echo "MAKEPAD_KEYSTORE_PASS is required when READWISE_ANDROID_KEYSTORE is set." >&2
    exit 1
fi

signing_args=("--keystore=$release_keystore")
if [[ -n "${READWISE_ANDROID_KEY_ALIAS:-}" ]]; then
    signing_args+=("--keystore-key-alias=$READWISE_ANDROID_KEY_ALIAS")
fi

CARGO_PROFILE_RELEASE_LTO="${CARGO_PROFILE_RELEASE_LTO:-true}" \
cargo makepad android "${common_args[@]}" "${signing_args[@]}" build-aab \
    -p readwise-app --release --offline

built_aab="$project_dir/target/android/makepad-android-aab/readwise_app/read_wise.aab"
dist_aab="$dist_dir/ReadWise-android-$android_abi-$app_version.aab"

if [[ ! -f "$built_aab" ]]; then
    echo "Expected AAB was not generated at $built_aab" >&2
    exit 1
fi

jarsigner_bin="$android_sdk_dir/openjdk/bin/jarsigner"
if [[ ! -x "$jarsigner_bin" ]]; then
    jarsigner_bin="$(command -v jarsigner)"
fi
aab_alias="${READWISE_ANDROID_KEY_ALIAS:-}"
if [[ -z "$aab_alias" && -f "${release_keystore}.info" ]]; then
    aab_alias="$(awk -F= '/^alias=/{print $2; exit}' "${release_keystore}.info")"
fi
if [[ -z "$aab_alias" ]]; then
    keytool_bin="$android_sdk_dir/openjdk/bin/keytool"
    [[ -x "$keytool_bin" ]] || keytool_bin="$(command -v keytool)"
    aab_alias="$("$keytool_bin" -list \
        -keystore "$release_keystore" -storepass "$MAKEPAD_KEYSTORE_PASS" \
        | awk -F, '/PrivateKeyEntry/{print $1; exit}')"
fi
if [[ -z "$aab_alias" ]]; then
    echo "Could not determine signing key alias for AAB; set READWISE_ANDROID_KEY_ALIAS" >&2
    exit 1
fi

pruned_aab="$project_dir/target/android/makepad-android-aab/readwise_app/read_wise.pruned.aab"
rm -f "$pruned_aab"
prune_android_archive "$built_aab" "$pruned_aab" "base/assets/"
"$jarsigner_bin" \
    -keystore "$release_keystore" \
    -storepass "$MAKEPAD_KEYSTORE_PASS" \
    -keypass "$MAKEPAD_KEYSTORE_PASS" \
    "$pruned_aab" "$aab_alias"
"$jarsigner_bin" -verify "$pruned_aab" >/dev/null

install -m 0644 "$pruned_aab" "$dist_aab"
test -s "$dist_aab"

echo "Play Store AAB: $dist_aab"
echo "The AAB was signed with the configured release keystore."
