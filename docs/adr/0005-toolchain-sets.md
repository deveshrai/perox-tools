# 0005. Bundled, pinned Toolchain Sets; no self-update

- **Status:** Accepted
- **Date:** 2026-11-17

## Context
One install must contain everything, and nothing may change underneath the user.
Self-updating toolchains break builds unexpectedly.

## Decision
Each IDE release ships exactly one **Toolchain Set**, versioned like `2027.1`, built and
tested in CI from one manifest:
- rustc, cargo, std (host and all supported targets), rustfmt, clippy
- rust-analyzer, lldb-dap, lld
- a **vendored local registry** of approved crates (egui, `perox-ui`, bundled
  components and their dependencies), so new projects build offline
- a **pre-warmed build cache** for the project templates, so the first build is fast

Nothing in the set updates on its own. The only way to update is to install a new IDE
release. Projects can still add crates from crates.io when online; vendored crates
resolve first.

## Consequences
- Large installers, about 0.6–1 GB per platform.
- We must build, test and sign the set for every OS and architecture.
- Platform linkers can't be redistributed: macOS needs Xcode Command Line Tools,
  Windows needs MSVC Build Tools (or we evaluate the GNU target with bundled
  MinGW). The IDE detects what's missing and guides the user through installing it.

## Alternatives considered
- Installing through rustup on first run: smaller download, but not "everything in one
  install", and versions drift.

## Implementation (2026-11-29)

- `toolchain-set/bundle` (`perox-bundle`) puts together what installs with the IDE:
  the runtime SDK, rustup's install of the pinned Rust (minus its docs), and the
  `.crate` files, index entries and lockfile for everything a new app builds with.
  PeroxIDE's Package App runs it (`before-package`) and installs the folders with the
  IDE (`[package.metadata.peroxide.resources]`). macOS: 752 MB installed, a 364 MB DMG.
- The IDE uses the bundled toolchain before rustup or `PATH`, and copies the bundled
  crates into cargo's cache when it makes an app, whose lockfile pins them: a new app's
  first build needs no network (checked offline, from a clean home folder).
- **Tools › Set Up** checks what can't be shipped (the C compiler and linker; on Linux
  Slint's window and font libraries; the debugger) and installs it with the OS's own
  installer. It opens by itself when something required is missing.
- Not done: a pre-warmed build cache (new apps share one build folder instead, so only
  the first app compiles the libraries); lldb-dap on Linux and Windows still comes from
  the system's LLVM.

