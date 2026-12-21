# perox_ui

`perox_ui` is the runtime every PeroxIDE window app uses, on top of [Slint](https://slint.dev). Slint draws the window and runs its event loop. `perox_ui` adds what desktop apps need around that: native message boxes, toasts and notifications, the system's Open and Save dialogs, dialogs designed in `.slint`, work on another thread with progress, drawing in Rust, and tables from SQLite.

It ships inside your app, under MIT or Apache-2.0, so your app can use any licence you choose.

## What's in it

| Item | What it does | Page |
|---|---|---|
| `include_ui!()` | Brings in the windows `build.rs` compiled, with a handlers trait for each | [Generated code](generated.md) |
| `msgbox` | Native message boxes: information, warning, error, OK/Cancel, Yes/No, your own buttons | [msgbox](msgbox.md) |
| `toast` | A short message that shows for a moment and goes | [toast](toast.md) |
| `notify` | A notification in the system's notification area | [notify](notify.md) |
| `files` | The system's Open, Save and folder dialogs; saving to Downloads | [files](files.md) |
| `dialog` | `exec` for dialogs designed in `.slint`, and the button that closed them | [dialog](dialog.md) |
| `background` | Slow work on another thread, with progress shown in the window | [background](background.md) |
| `canvas` | Drawing in Rust with tiny-skia, shown in an `Image` | [canvas](canvas.md) |
| `data` | Tables of text as list and table models; SQLite queries (feature `sqlite`) | [data](data.md) |
| `snapshot` | A PNG of the running window | [snapshot](snapshot.md) |
| `audio` | Playing music and podcasts; tags and cover art (feature `audio`) | [audio](audio.md) |
| `pdf` | PDF documents: text in real fonts, boxes, pictures, links | [pdf](pdf.md) |
| `system` | Opening files and links in the system's apps, sharing a file, showing a file in its folder, printing | [system](system.md) |
| `clipboard` | The clipboard's text, for an app's own Copy and Paste buttons | [clipboard](clipboard.md) |
| `view3d` | A 3D view: meshes, point clouds and lines, lit and navigable; STL, OBJ, PLY, XYZ and STEP files | [view3d](view3d.md) |
| `data_dir(app)` | The folder to keep an app's own files in (below) | |
| `image` | The `image` crate, re-exported: reading and writing PNG and JPEG pictures | |
| `slint` | Slint itself, re-exported, so the versions always match | |

## data_dir

```rust
pub fn data_dir(app: &str) -> std::path::PathBuf
```

The folder to keep an app's own files in (its database, settings, caches), by the system's rules:

| | |
|---|---|
| macOS | `~/Library/Application Support/<app>` |
| Windows | `%APPDATA%\<app>` |
| Linux | `$XDG_DATA_HOME/<app>`, or `~/.local/share/<app>` |
| Android | The app's private storage (`app` isn't needed there: each app has its own) |

It doesn't make the folder: call `std::fs::create_dir_all(&dir)` before writing into it. Use the app's display name, as people see it in their files:

```rust
let dir = perox_ui::data_dir("Expense Tracker");
std::fs::create_dir_all(&dir)?;
let db = perox_ui::data::Database::open(&format!("sqlite:{}", dir.join("expenses.db").display()))?;
```

## Adding it to an app

**File › New App** sets all of this up. By hand, an app needs `perox-ui` and `slint` as dependencies, and `perox-slint` to compile the UI in `build.rs`:

```toml
[dependencies]
perox-ui = "0.7"
slint = "=1.19.0"

[build-dependencies]
perox-slint = { version = "0.7", features = ["build"] }
```

For SQLite, turn on the `sqlite` feature: `perox-ui = { version = "0.7", features = ["sqlite"] }`.

The app's `build.rs`:

```rust
{{#include ../../../examples/manual-samples/build.rs:build}}
```

And its `src/main.rs`, which brings the windows in with [`include_ui!`](generated.md), implements the handlers and runs the main window:

```rust
{{#include ../../../examples/manual-samples/src/main.rs:include}}
```

```rust
{{#include ../../../examples/manual-samples/src/main.rs:main}}
```

## Threads

Slint windows live on the main thread, the UI thread. Every `perox_ui` function that takes a window runs on that thread, and the message boxes and file dialogs wait there until they're answered. For work that takes longer than a moment, use [`background::run`](background.md); it keeps the window responsive and hands the result back on the UI thread.

## Samples in this reference

Every Rust sample in this manual comes from one app, [`examples/manual-samples`](../../../examples/manual-samples). It is built and checked with clippy on every change, so the samples always compile against the current API.
