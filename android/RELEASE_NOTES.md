A preview of PeroxIDE for Android phones and tablets, from the `android-port` branch. It is not
a release: expect rough edges. The aim is parity: Windows, macOS, Linux and Android
reach 1.0 together, and iPad comes later.

## What's in it

One APK holds the whole kit; nothing is downloaded:

- **The IDE:** editor, form designer, terminal, MCP server.
- **Rust 1.100.0 built to run on Android:** rustc, cargo, std, rustfmt, clippy,
  rust-analyzer, rust-src.
- **A C compiler:** clang (LLVM 23, the same as rustc's) with Android's headers, for
  crates with C in them, such as ring (HTTPS) and SQLite. Links with `perox-ld` and
  rust-lld.
- **The debugger:** lldb-dap, lldb, lldb-server.
- **git 2.56.** HTTPS works for cargo and git, using Android's own certificates.
- **The SDK and the samples,** plus the crates they build with, for offline use.

## New in this preview

- **Targets Android 17 (API 37),** with no "built for an older version of Android"
  warning. Cargo still runs the build scripts it compiles.
- **Collapsible sidebars,** on every platform: the Explorer, the designer's widgets
  library and its Objects and properties each collapse to a thin strip and open again
  from it. The interface starts at 100 %; Settings › Appearance › Size has 75 % to 125 %.
- **Mouse clicks work** in the IDE (menus and buttons took taps only), and in the apps
  it builds: one click opens a menu or a dropdown, right click and the wheel work, and
  the wheel no longer crashes an app.
- **Apps don't bring up the keyboard when they open;** tapping a field still does.
- **Stock Dashboard, Stock Viewer and Pop Stencil** ask for internet access, so their
  quotes and the subject finder's download work on Android.
- **Run without the installer:** pair PeroxIDE with this or another phone or tablet
  over Wireless debugging (Tools › Android Devices…). From then on Run installs and
  starts the app over adb: no package installer screens and no Play Protect prompts.
- **Menu bars stay clear of the status bar** in apps that draw their own (JS Pad).

## The same build for desktop

This pre-release also carries PeroxIDE for macOS (Apple silicon, `.dmg`) and Windows
(x64, `.msi` installer or `.zip`) from the same commit.

## Not yet

- **Debugging GUI apps.** Each app is installed as its own Android app, which
  PeroxIDE can't attach to yet.
- **Phone layouts for the samples.** Samples made for a desktop window are cut off on
  the right on a phone held upright.
- **Speed.** The first build of a Slint app takes a while (about 7 minutes on a Galaxy
  Fold); later builds reuse it.

## Installing

1. Download `PeroxIDE-<version>.apk` on the tablet, open it and allow installing from
   this source.
2. Leave about 6 GB free: the toolchain, plus a first build's dependencies.

Each preview installs over the one before; your projects stay. You need Android 11 or
newer on a 64-bit ARM phone or tablet.
