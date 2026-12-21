# PeroxIDE user guide

The full [PeroxIDE manual](https://deveshrai.github.io/perox-tools/manual/) (source in [docs/manual](manual)) covers all of this in depth, with every UI element, API call and IDE command. This page is the short version.

From a new app to an installer, in the order you'll need it. Shortcuts are shown for
macOS (⌘); on Windows and Linux use Ctrl.

## 0. Set up

The installer brings the Rust toolchain, the runtime SDK and the crates new apps use.
What the OS must supply (its C compiler and linker; on Linux, Slint's window and font
libraries) **Tools › Set Up…** checks, and installs with one button, **Install What's
Missing**, through the OS's own installer. It opens by itself the first time if
something is missing.

## 1. Start an app

**File › New App…** and pick a template, then a folder for it (its name becomes the
app's name):

![The GUI templates](screenshots/templates.png)

| Template | Start here when |
|---|---|
| Empty Form | You'd rather start from a blank window and design it yourself. |
| Starter | You want the smallest app: a window, a field, a button, an About dialog. |
| Responsive App | The app runs on phones and desktops: its layout changes with the window's width. |
| Document Editor | The app opens and saves files: menu, text area, unsaved-changes question. |
| List and Details | The app manages records: a searchable list and a form for the picked one. |
| Dashboard | The app shows figures and a chart (drawn in Rust). |
| Drawing | The app draws, or is drawn on, with the mouse. |
| Folder Report | The app does slow work: on another thread, with progress. |
| Console Program | There's no window: a command-line tool. |

Every template builds and passes its tests as created. Apps made this way share their
compiled libraries (Slint and the rest) in one folder (`.cargo/config.toml` says
where), so only the first app ever compiles them: a new app's first build then takes
seconds. Each app's own build is still in its `target/`. An existing Cargo project opens
with **File › Open Project…** (⌘O).

## 2. Design the window

A GUI app's window is a `.slint` file in `ui/`; it opens in the **designer**.

- **Palette** (left): drag a widget onto the window, or into a layout.
- **Canvas** (middle): the window as it will look, drawn by Slint in your app's style.
  Click to select, drag to move, drag a handle to resize.
- **Object tree** and **inspector** (right): every element, and the selected one's
  properties and events. Values are `.slint` expressions (`12px`, `"Hello"`, `#ff8800`).
- **Design / Source**: the same file as a form or as text; edits in either show in
  both. Undo (⌘Z) covers both.

More windows: **File › New Window…**, **New Dialog…** (with OK and Cancel),
**New Component…** (a reusable part that appears in the palette), **New Inherited
Form…** (starts with everything another form has).

## 3. Write the code

Each `callback` the window declares is a method of a Rust trait made for it
(`MainWindowHandlers`); `src/main.rs` implements the ones it needs:

```rust
impl MainWindowHandlers for App {
    fn greet_clicked(&mut self, ui: &MainWindow) {
        ui.set_greeting(format!("Hello, {}!", ui.get_name()).into());
    }
}
```

- **Double-click** a button on the canvas (or click the arrow beside any event in the
  inspector): its handler is wired and the Rust method written if they're missing, and
  the editor opens on it.
- Properties are read and set with `get_…` / `set_…`.
- `perox_ui` has what apps usually need: `files` (Open, Save, folder dialogs),
  `msgbox`, `background::run` (slow work with progress), `canvas` (drawing in Rust),
  `data` (SQLite), `snapshot` (a picture of the window).

The editor has rust-analyzer: completion, hover, go to definition (⌘-click),
references, rename and quick fixes (⌘.). It starts when a Rust file is opened and stops
when none is, so a project you only design costs nothing.

It runs **light** by default: it reads your code and the libraries it can name (Slint,
`perox_ui`, std, anything in your Cargo.toml), not the platform layers under them
(windowing, OS bindings, renderers, fonts). A window app's rust-analyzer takes about
500 MB instead of about 3 GB, with the same completions. The check on save still builds
everything, so its errors are exactly the compiler's. **Code › Full Code Analysis**
analyses every library, if you need to explore one of those layers.

## 4. Run, debug, test

| | |
|---|---|
| **Run** (⌘R) | Builds and starts the app. A window app's output appears in Output; a console program starts in the **terminal panel** (Ctrl-\`), where you type to it. |
| **Debug** (F5) | Builds and starts under the debugger. F9 sets a breakpoint, F10 steps over; variables, watches and the call stack are in the Debug panel. |
| **Test** (⌘⇧T) | Runs `cargo test`; the **Test Explorer** shows each test, and runs or debugs one. |
| **Check** (⌘⇧K) | Compiles without building, fast; errors go to Problems. |

Errors and warnings are in **Problems**; click one to go there. On save, clippy runs
(Code › Plain cargo check on Save switches to the faster check).

## 5. Keep it tidy

- **Code › Format** (rustfmt) and **Build › Clippy Fix**.
- **View › Source Control**: changes, staging, commits, branches, history.

## 6. Ship it

**Build › Package App…** makes a release build and installable packages, in
`target/peroxide/package`:

| | Window app | Console program |
|---|---|---|
| macOS | `.app` and `.dmg` | `.zip` of the program |
| Linux | `.deb` (and an AppImage with appimagetool) | `.deb`, `.zip` |
| Windows | `.msi` (with WiX) and `.zip` | `.msi` that puts it on PATH, `.zip` |

Name, identifier, publisher and icon come from `Cargo.toml`:

```toml
[package.metadata.peroxide]
display-name = "My App"
identifier = "com.example.myapp"
publisher = "Example Ltd"
icon = "ui/images/app-icon.png"     # square PNG, 512 px or more
```

## 7. Let an agent help

**Tools › Turn On MCP Server** starts PeroxIDE's MCP server; an agent such as Claude Code then
uses the IDE as you do: designer, editor, build, run, debug, tests, git. See
[mcp.md](mcp.md). Every edit an agent makes is on the undo stack, and a designer edit
that would break the form is refused.

## 8. If it feels slow

**View › Show Performance Overlay** shows frame times and memory, the IDE's and its
helpers' (rust-analyzer is usually most of it). Numbers, and what's been done about
them, are in [performance.md](performance.md).
