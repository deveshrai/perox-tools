#!/bin/sh
# PeroxIDE for Android previews: builds the self-contained APK and (with --publish)
# puts it on GitHub as a pre-release tagged android-<version> on the android-port branch.
#
#   android/release.sh              # builds PeroxIDE-<version><build letter>.apk
#   android/release.sh --publish    # and publishes it
#   android/release.sh p            # the same, checking the build letter is p
# The version and build letter are the workspace Cargo.toml's (`version`, and `build`
# under [workspace.metadata.peroxide]): the IDE's title bar shows the same.
#
# Needs (see README.md): android/env.sh's NDK, and
#   PEROX_ANDROID_TOOLCHAIN  folder with rustc-*/build/dist (x.py dist for Android hosts),
#                            cargo-target/ (cargo for Android), android-ndk/, skia/,
#                            libc++_shared.so
#   PEROX_ANDROID_KEY        the signing key (keep it: updates need the same key)
# Tags start with android-, never v: v* tags start the desktop release workflow, and
# the website skips android-* releases.
set -eu
suffix="${1:-}"; publish="${2:-}"
cd "$(dirname "$0")/.."
. android/env.sh
T="$PEROX_ANDROID_TOOLCHAIN"
base=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# The build letter is the one in Cargo.toml (the IDE shows it in its title): a letter
# given here must be that one.
build=$(sed -n '/^\[workspace.metadata.peroxide\]/,/^\[/s/^build = "\(.*\)"/\1/p' Cargo.toml)
if [ -n "$suffix" ] && [ "$suffix" != "--publish" ] && [ "$suffix" != "$build" ]; then
    echo "Cargo.toml's build letter is $build, not $suffix: change it there first" >&2; exit 1
fi
[ "$suffix" = "--publish" ] && publish="--publish"
suffix="$build"
version="$base$suffix"
# From the whole version, so every preview installs over the one before, across
# versions too: major*1000000 + minor*10000 + patch*100 + the letter (a=1, b=2, ...).
# 0.8.3a is 80301. (It was the letter alone: 0.8.3a, code 1, wouldn't replace 0.8.1n.)
letter=$(printf '%d' "'$suffix"); letter=$((letter - 96))
IFS=. read -r v_major v_minor v_patch <<EOF2
$base
EOF2
code=$((v_major * 1000000 + v_minor * 10000 + v_patch * 100 + letter))
out="target-android/PeroxIDE-$version.apk"

cargo build --release -p peroxide --lib --target aarch64-linux-android
cargo build --release -p perox-ld --target aarch64-linux-android
cargo build --release -p perox-lsp --bin perox-cargo-paths --target aarch64-linux-android
unset CARGO_TARGET_DIR
PEROX_ANDROID=1 PEROX_ANDROID_DIST="$(ls -d "$T"/rustc-*-src/build/dist)" \
  PEROX_ANDROID_CARGO="$T/cargo-target/aarch64-linux-android/release/cargo" \
  PEROX_ANDROID_EXTRA="$T" \
  PEROX_ANDROID_STRIP="$(dirname "$CC_aarch64_linux_android")/llvm-strip" \
  cargo run --release -p perox-bundle -- "$T/bundle"
# The exec hook (see android/exec/perox_exec.c): the APK targets a current Android,
# where an app can't start programs from its data folder on its own.
hook=target-android/libperox_exec.so
"$CC_aarch64_linux_android" -O2 -Wall -Wextra -Werror -shared -fPIC \
  -Wl,-z,max-page-size=16384 -o "$hook" android/exec/perox_exec.c
BUNDLE="$T/bundle" DEX=android/java/classes.dex ICON=assets/brand/icon-1024.png VERSION_NAME="$version" VERSION_CODE="$code" \
  cargo run --release -p perox-package --example make_apk -- \
  target-android/aarch64-linux-android/release/libperoxide.so "$out" "$PEROX_ANDROID_KEY" "$hook"
echo "built $out ($version, code $code)"

if [ "$publish" = "--publish" ]; then
  git push -q origin android-port
  gh release create "android-$version" "$out" \
    --target android-port --prerelease \
    --title "PeroxIDE for Android $version (preview)" \
    --notes-file android/RELEASE_NOTES.md
fi
