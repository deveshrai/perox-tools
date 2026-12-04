# PeroxIDE for Android

This branch (`android-port`) ports PeroxIDE, the Rust RAD IDE, to Android tablets.
It is work in progress, kept apart from `main`; nothing here ships in a release yet.

## The goal

One APK that is a complete Rust workstation on a tablet, with no PC:

- **Self-contained.** The APK carries everything it needs: the Rust toolchain (rustc,
  cargo, the standard library, rust-lld, rustfmt, clippy, rust-analyzer), the PeroxIDE
  runtime crates, and the crates new apps build with. Nothing is downloaded to start
  working.
- **Builds APKs on the device.** Write an app in PeroxIDE on the tablet, build it, and
  install the APK it makes, all on the tablet.
- **A real terminal.** A fully working shell (Android's own `/system/bin/sh` and its
  toolbox), with what PeroxIDE carries on the PATH and nothing else: no package manager.
  It behaves like a Rust playground's terminal.
- **Tablet-first.** Keyboard and mouse or trackpad, in a resizable window (Android's
  desktop windowing), as well as touch.

## Status

| Area | State |
| --- | --- |
| The IDE starts and draws on an Android tablet | Working (emulator, Android 15) |
| Driving the IDE over MCP | Working: the MCP server through `adb forward` (needs the INTERNET permission, now in the manifest) |
| Keeps clear of the status and navigation bars | Working (insets read from the window through JNI) |
| APK packaging without the Android SDK tools | Working: manifest, zip and v2 signature in pure Rust (`perox-package/src/apk`), verified by `apksigner` |
| Linking on the device without a C compiler | Working: `tools/perox-ld` does clang's part (Android start files, libc, libunwind, 1.6 MB of NDK pieces) and calls rust-lld. The IDE itself, linked this way, runs. No new-app template needs a C compiler. |
| Rust 1.100.0 that runs on Android (`aarch64-linux-android` host) | Built from source (rustc, std, rustfmt, clippy, rust-analyzer, rust-src; 36 min on an 8-core Mac after LLVM). On the tablet, `cargo new` and `cargo run` compile, link and run a program in PeroxIDE's terminal. |
| cargo for Android | Built from the 1.100.0 source with OpenSSL, curl, libgit2 and libssh2 compiled in (44 MB, no other libraries); runs from the app's storage |
| Running the toolchain from inside the app | Working for cargo (targetSdk 28); rustc next |
| The bundle inside the APK | Working: `assets/bundle/{toolchain,sdk,crates}` unpacked into the app's storage on first start and after updates, with progress; Set Up waits for it |
| git | Working: git 2.56.1 built for Android (android/TOOLCHAIN.md), in the toolchain; HTTPS clone, fetch and push through curl and OpenSSL, using Android's CA certificates |
| Terminal on Android's shell | Working: `/system/bin/sh` with toybox; PeroxIDE's `toolchain/bin` first on the PATH; `cargo new` works in it |
| File dialogs | Working: PeroxIDE's own Open/Save window (projects, forms, icons, designer images, fonts and data), since system pickers give content URIs, not paths |
| A C compiler | Working: clang (LLVM 23) with Android's headers; ring and SQLite compile on the tablet |
| Debugging | Working for programs run from the IDE: breakpoints, stepping, variables (lldb-dap, lldb-server) |
| Samples | Working: all eight, the same source as desktop, build and run on the tablet (File › Open Sample…) |
| App Properties, Package App (APK), Export Package | Working: one page for every platform's name, icon (SVG or PNG; made from the name if none), version and the rest, written into Cargo.toml; APKs with icon, id, version code, permissions; export through Android's save picker |
| A PeroxIDE app on Android | Working when cross-built on the Mac: the Starter app, linked by perox-ld, packaged by perox-package, runs on the tablet (Slint with Skia on the GPU; its code-behind works). `include_ui!` gives apps their `android_main`. |
| Building and installing an app's APK on the device | Working: New App, Build (all of Slint compiled on the tablet, about 13 minutes the first time on the emulator), Run (an APK packaged on the tablet in 2.5 s, handed to Android's installer by `ApkProvider`), Install, Open |
| Debugging GUI apps | Next (each is its own installed Android app) |
| iPad | Later, after a design session on how apps get built and installed there |

## How it fits together

- **Entry point.** On Android the IDE is a library that NativeActivity loads
  (`android_main` in `apps/peroxide/src/main.rs`). No Java or Kotlin code of our own.
- **Home.** The IDE's home, temporary and settings folders are in the app's private
  storage (`/data/user/0/dev.perox.peroxide/files`).
- **Rendering.** eframe and wgpu, with Vulkan or GLES, whichever the device has.
- **Apps on Android.** `perox_ui::include_ui!()` also emits `android_main` on Android:
  Slint takes the activity, then the app's own `main` runs. Apps made on Android get a
  `cdylib` target, Slint's `backend-android-activity-06`, and `[patch.crates-io]` for
  the two crates below.
- **Slint's Android backend.** `third_party/i-slint-backend-android-activity` ships its
  Java helper prebuilt (`java/classes.dex`), since upstream's build script needs javac
  and d8, which the device doesn't have. Skia's prebuilt Android binaries come in the
  bundle (`SKIA_BINARIES_URL=file://...`), and `perox-ld` links the NDK's static libc++.
- **Native file dialogs.** `rfd` is vendored in `third_party/rfd` with an Android backend
  that answers "cancelled" until the in-app browser exists.
- **Packaging.** `perox-package`'s `apk` module writes Android's binary XML manifest,
  zips the native libraries and signs with APK Signature Scheme v2 (ECDSA P-256, a
  self-signed certificate). It uses no aapt, apksigner or Java, so the same code runs on
  the tablet.
- **Running programs.** Android lets an app run programs only from its native-library
  folder, or, for apps targeting API 28, from its own storage. The port targets API 28 for
  now, so cargo can run build scripts and load proc-macros it compiles into the
  project's `target` folder. Moving to a newer target, through the system linker
  (`/system/bin/linker64`), is an open question.

## Building (on a Mac, for now)

You need:

- the Android SDK and NDK 30;
- Rust 1.100.0 with the `aarch64-linux-android` target;
- Java only for `apksigner verify`, which is optional.

```sh
source android/env.sh             # NDK compilers and linker, CARGO_TARGET_DIR=target-android
cargo build --release -p peroxide --lib --target aarch64-linux-android
cargo run --release -p perox-package --example make_apk -- \
    target-android/aarch64-linux-android/release/libperoxide.so peroxide.apk dev.key
adb install -r peroxide.apk
```

`make_apk` makes the signing key file on first use. Keep it: an update installs over
an earlier version only when both were signed with the same key.

## Testing

- **Emulator.** An Android 15 tablet AVD (2560x1600, hardware keyboard and mouse).
  The Android 37 images fall back to software CPU emulation on Apple silicon and hang,
  so use API 35.
- **Toolchain.** Rust for Android hosts builds from the 1.100.0 source tarball with
  `x.py dist`, with `aarch64-linux-android` as both host and target, using the NDK.

## Licence

As for PeroxIDE: MIT or Apache-2.0. Vendored crates keep their own licences.
