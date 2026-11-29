#!/usr/bin/env bash
# The packaged IDE, as installed, makes a new app from its own SDK and crates, and its
# own toolchain builds it with no network (cargo --offline) and an empty cargo home.
# Run after perox-package; used by .github/workflows/release.yml on each OS.
set -euo pipefail
OUT="$(pwd)/target/peroxide/package"
WORK="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/peroxide-smoke"
rm -rf "$WORK"
mkdir -p "$WORK/home"
EXE=""
case "$(uname -s)" in
  Darwin)
    IDE="$OUT/PeroxIDE.app/Contents/MacOS/peroxide"
    TC="$OUT/PeroxIDE.app/Contents/Resources/toolchain/bin" ;;
  Linux)
    dpkg -x "$(ls "$OUT"/peroxide_*.deb | head -1)" "$WORK/root"
    IDE="$WORK/root/usr/bin/peroxide"
    TC="$WORK/root/usr/lib/peroxide/toolchain/bin" ;;
  *)
    EXE=".exe"
    unzip -q "$(ls "$OUT"/*-windows.zip | head -1)" -d "$WORK/zip"
    IDE="$WORK/zip/PeroxIDE/peroxide.exe"
    TC="$WORK/zip/PeroxIDE/toolchain/bin" ;;
esac
export HOME="$WORK/home" CARGO_HOME="$WORK/home/.cargo"
"$IDE" --new-app "$WORK/app" --template records
cd "$WORK/app"
PATH="$TC:$PATH" RUSTC="$TC/rustc$EXE" "$TC/cargo$EXE" build --offline
echo "smoke: the installed IDE made an app and built it offline"
