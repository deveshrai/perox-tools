A preview of PeroxIDE for Android tablets, from the `android-port` branch. It is not
a release: expect rough edges. At 1.0, Windows, macOS, Linux, Android and iPad get
the same build.

## What's in it

One APK holds the whole kit; nothing is downloaded:

- the IDE: editor, form designer, terminal, MCP server;
- Rust 1.100.0 built to run on Android: rustc, cargo, std, rustfmt, clippy,
  rust-analyzer, rust-src;
- a linker for Android with no C compiler needed (`perox-ld` and rust-lld);
- the PeroxIDE runtime crates, plus the 597 crates new apps build with, for offline use.

## What works

- **First start.** PeroxIDE unpacks its toolchain, about 660 MB, once.
- **The terminal.** Android's own shell, with PeroxIDE's tools first on the PATH.
  `cargo new` / `cargo run` compile, link and run programs on the tablet.
- **New App, Build and Run.** Building a new Slint app compiles everything natively on
  the tablet; about 13 minutes the first time, on an emulator. Run packages the app as
  an APK on the tablet and opens Android's installer: Install, then Open. The first
  time, Android asks you to allow installing apps from PeroxIDE.
- **Keyboard and mouse,** and a resizable window.

## Not yet

- **Open and Save dialogs.** Android's own dialogs don't give real file paths, so
  PeroxIDE needs its own; until then, new apps go in `Projects/` in PeroxIDE's storage.
- **Apps' windows draw under the status bar.**
- **Debugging (lldb-dap).**

## Installing

1. Download `PeroxIDE-<version>.apk` on the tablet, open it and allow installing from
   this source.
2. Android may warn that the app was built for an older version of Android. It
   targets API 28 so that cargo may run the build scripts it compiles.
3. Leave about 4 GB free: the toolchain, plus a first build's dependencies.

You need Android 11 or newer on a 64-bit ARM tablet.
