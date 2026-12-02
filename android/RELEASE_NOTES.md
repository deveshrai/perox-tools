A preview of PeroxIDE for Android tablets, from the `android-port` branch. It is not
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

## New since 0.8.1a

- **Samples on every platform (File › Open Sample…).** The eight samples from the
  repo, each the same source on desktop and Android: Barista, Graphing Calculator, JS
  Pad, Manual Samples, Pop Stencil, Stock Dashboard, Stock Viewer, Word Counter. They
  build on the tablet, including the ones that compile C, and run there.
- **App Details (Build › App Details…):** an app's name, version, description,
  identifier, publisher and icon, plus its Android package id, version code and
  permissions. They're written into Cargo.toml, keeping its comments.
- **Package App makes APKs,** with the app's icon and details.
- **Export Package (Build › Export Package…):** saves a package where you choose:
  Downloads, a cloud drive or a USB stick, through Android's own picker.
- **Open and Save:** PeroxIDE's own file window replaces Android's pickers, which don't
  give real paths. That covers projects, forms, icons, and images and fonts in the
  designer.
- **Debugging:** breakpoints, stepping and variables, for programs you run from the
  IDE.
- **Problems:** a dependency whose build script fails now shows as a Problem, with the
  reason.
- **Clear of the system bars:** new apps and the samples keep clear of the status and
  navigation bars.

## Not yet

- **Debugging GUI apps.** Each app is installed as its own Android app, which
  PeroxIDE can't attach to yet.
- **JS Pad's menu bar** still sits under the status bar.
- **Speed.** The first build of a Slint app takes a while (about 13 minutes on an
  emulator); later builds reuse it.

## Installing

1. Download `PeroxIDE-<version>.apk` on the tablet, open it and allow installing from
   this source.
2. Android may warn that the app was built for an older version of Android. It targets
   API 28 so that cargo may run the build scripts it compiles.
3. Leave about 6 GB free: the toolchain, plus a first build's dependencies.

0.8.1b installs over 0.8.1a; your projects stay. You need Android 11 or newer on a
64-bit ARM tablet.
