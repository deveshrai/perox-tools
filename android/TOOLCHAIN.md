# Building the tools PeroxIDE for Android carries

Everything runs on a Mac with the Android NDK 30, and goes into
`$PEROX_ANDROID_TOOLCHAIN`, which defaults to `../android-toolchain`. `android/release.sh` then
bundles it.

## Rust 1.100.0 for Android hosts

1. Get the source from static.rust-lang.org (`rustc-1.100.0-src.tar.xz`) and check its
   sha256.
2. Write a `bootstrap.toml` with:
   - `build = "aarch64-apple-darwin"`;
   - `host = target = ["aarch64-linux-android"]`;
   - `[build] android-ndk = <ndk>`;
   - the NDK's clang and llvm-ar in `[target.aarch64-linux-android]`;
   - `[llvm] download-ci-llvm = false`, `targets = "AArch64"`;
   - `[rust] lld = true`;
   - `extended = true`, `tools = ["rustfmt", "clippy", "rust-analyzer", "src"]`.
3. Put cmake and ninja on the PATH: from PyPI, in a venv.
4. Run `python3 x.py dist rustc rust-std rustfmt clippy rust-analyzer rust-src`. It takes
   about 2 hours on an 8-core Mac, mostly the two LLVM builds.

## OpenSSL 3.6.3 for Android

The OpenSSL that `openssl-src` builds for Android is configured with `no-stdio`, so it
can't read a CA bundle file and HTTPS fails. Build it yourself instead:

```sh
cp -R rustc-1.100.0-src/vendor/openssl-src-300.6.1+3.6.3/openssl openssl-src
cd openssl-src
ANDROID_NDK_ROOT=<ndk> PATH=<ndk>/toolchains/llvm/prebuilt/darwin-x86_64/bin:$PATH \
  ./Configure android-arm64 -D__ANDROID_API__=30 no-shared no-tests no-module no-zlib \
  --prefix=$PWD/../openssl-android --libdir=lib
make -j8 build_libs && make install_dev
```

## cargo

Build it from the Rust source's `src/tools/cargo`, with `android/env.sh` sourced:

```sh
OPENSSL_DIR=.../openssl-android OPENSSL_STATIC=1 \
  cargo build --release --locked --target aarch64-linux-android \
  --features "curl/static-curl,vendored-libgit2"
```

Use the output folder `cargo-target/`.

## git 2.56.1

1. Get the source from kernel.org and check it against `sha256sums.asc`.
2. Write a `config.mak` with:
   - the NDK's clang and llvm-ar;
   - `CFLAGS = -O2 -include android-compat.h -I<curl include>`;
   - `LDFLAGS` pointing at cargo's static libcurl and the OpenSSL above;
   - `CURL_LDFLAGS = -lcurl -lnghttp2 -lssl -lcrypto -lz`.
3. Set these in `config.mak` too:
   - `NO_GETTEXT NO_TCLTK NO_PERL NO_PYTHON NO_EXPAT NO_ICONV NO_REGEX NO_OPENSSL NO_RUST`
     (each `= YesPlease`);
   - `RUNTIME_PREFIX = YesPlease`, `SHELL_PATH = /bin/sh`;
   - empty `HAVE_SYNC_FILE_RANGE`, `PTHREAD_LIBS` and `NEEDS_LIBRT`.
4. Make these three changes to the source:
   - `android-compat.h`: no-op `pthread_setcancelstate`; bionic has no thread
     cancellation.
   - Makefile: `BASIC_CFLAGS += -DSHELL_PATH='"/system/bin/sh"'`, so the shell compiled
     in is Android's while the build itself uses `/bin/sh`.
   - `ident.c` `copy_gecos`: Android's passwd entries have no GECOS (NULL); without the
     fix, a clone crashes writing its first reflog.
5. Build with `make uname_S=Linux uname_M=aarch64 uname_O=GNU/Linux all install
   DESTDIR=.../git-install`.

perox-bundle keeps what a tablet needs from the install (see `android_git`).

## HTTPS on the device

Android stores its CA certificates one per file, named by OpenSSL's old hash, which
OpenSSL 3 doesn't look up. At each start PeroxIDE joins them into
`.cache/ca-certificates.pem`. It then sets `SSL_CERT_FILE`, `CARGO_HTTP_CAINFO` and
`GIT_SSL_CAINFO` to that file.

## clang, llvm-ar and lldb

These come from the LLVM source inside the Rust tarball (`src/llvm-project`), so they
are the same LLVM 23 as rustc.

1. Build `lldb-tblgen` for the Mac: cmake with `LLVM_ENABLE_PROJECTS="clang;lldb"`,
   `LLVM_INCLUDE_BENCHMARKS=OFF` and no tests, then `ninja lldb-tblgen`.
2. Cross-configure `clang-build/` with:
   - the NDK's `android.toolchain.cmake`, `ANDROID_ABI=arm64-v8a`,
     `ANDROID_PLATFORM=android-30`;
   - `LLVM_HOST_TRIPLE=aarch64-linux-android`,
     `LLVM_DEFAULT_TARGET_TRIPLE=aarch64-linux-android30`,
     `LLVM_TARGETS_TO_BUILD=AArch64`;
   - `LLVM_ENABLE_PROJECTS="clang;lldb"`;
   - no zlib, zstd, libxml2, terminfo, libedit, python, lua, curses or lzma;
   - `LLVM_NATIVE_TOOL_DIR` and `LLVM_TABLEGEN` from x.py's Mac LLVM build;
   - `LLDB_TABLEGEN_EXE` from step 1.
3. Run `ninja clang llvm-ar lldb-dap lldb-server lldb`. This takes about an hour.

perox-bundle (`android_c`) installs:

- `clang` and `llvm-ar`, with `cc`, `c++` and `ar` wrappers that give clang the target
  and the sysroot;
- clang's headers;
- a sysroot from the NDK;
- `lldb-dap`, `lldb-server`, `lldb` and `liblldb.so`.

All of it is stripped.

One change to lldb's source: `lldb/source/Host/posix/ProcessLauncherPosixFork.cpp`
calls `setgid(getgid())` in the child it launches. An Android app has no setgid powers
to drop, and its seccomp filter kills any process that calls `setgid`; that showed as
"could not sync with inferior process". Skip the call `#if !defined(__ANDROID__)`.
Termux carries the same fix.
