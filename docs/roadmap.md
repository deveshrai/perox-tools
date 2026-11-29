# Roadmap

**Milestone 1 = desktop: macOS, Linux, Windows.** Every phase must work on all three
(CI builds and tests on each). Day-to-day development happens on macOS.
Android is milestone 2 ([ADR 0007](adr/0007-android.md)).

Each phase ends with a usable build and a short demo note in `docs/`.

## Milestone 1: desktop

### Phase 0: foundation ✅
- [x] Workspace, pinned toolchain, CI on macOS/Linux/Windows
- [x] Licenses, CLA draft, README, ARCHITECTURE, ADRs 0001–0008
- [x] Command bus with access levels (`perox-core`), app shell with menus wired to it
- [x] Toolchain Set 2026.11 pinned, set check on every OS ([ADR 0009](adr/0009-toolchain-set-2026-11.md))
- [x] Docking layout (egui_tiles), command palette, keybindings, settings storage
- [x] MCP server: Streamable HTTP, token, sessions, four tools over the bus,
      Tools › MCP Server toggle, settings page ([docs/mcp.md](mcp.md))

**Done when:** Claude Code connects to a running PeroxIDE and calls `app.info`.
✅ Done 2026-11-17: a headless Claude Code session listed the commands, ran `app.info` and
posted a status message. The IDE's Activity panel showed each call.

**Carried into Phase 1:** save and restore the layout; user-defined keybindings; the `pending`
tool for long calls; the `peroxide mcp` stdio shim.

### Phase 1: a real Rust IDE ✅
- [x] Projects: open a Cargo package or workspace, Explorer tree, recent projects
- [x] Editor: rope buffer, multi-cursor, undo/redo, auto-pairs, smart indent, ⌘D, comments
- [x] Syntax highlighting: tree-sitter, plus rust-analyzer's semantic colours on top
- [x] Completion: fast popup, fuzzy ranking with recency, snippets with Tab stops,
      auto-imports, docs panel, signature help. Measured: median 27 ms, p90 36 ms
- [x] Hover, go to definition (F12 / ⌘-click), live diagnostics, Problems panel
- [x] cargo check/build/run/test/clippy, Output panel, Stop
- [x] Agents: project, file, editor, build and problem commands; screenshots
- [x] Find and replace (case, whole word, regex, replace all, matches to cursors), go to line, quick open (⌘P)
- [x] Rename (all files), find references, quick fixes and refactorings (⌘.), format, format on save
- [x] Icons: Lucide SVGs for every toolbar button and menu item ([ADR 0010](adr/0010-icons.md))
- [x] Everything the IDE starts uses the pinned toolchain; quitting asks to save
- [x] Inlay hints (types, parameter names); decorations follow edits without flicker
- [x] Reload files changed on disk (never over unsaved edits); Explorer refreshes; open files restored per project
- [x] Integrated terminal (⌃`), shell in the project with the pinned toolchain; agents: terminal.run / terminal.read
- [x] Git basics: branch, file states in the Explorer, change bars in the gutter, Source Control panel
      with commit; agents: git.status / git.diff / git.commit. Uses the `git` CLI for now;
      moving to pure-Rust `gix` (no git install needed) is planned for the installers (Phase 5)
- [x] Completion benchmark: 25 everyday cases (methods, fields, associated functions, macros,
      auto-imports) against real rust-analyzer: **25/25 in the top 3**, median 7 ms.
      Run: `cargo test -p peroxide completion_benchmark -- --ignored --nocapture`

**Done when:** you can comfortably write, build and run a multi-file Rust project in PeroxIDE.
✅ Done 2026-11-17.

### Phase 2: forms ✅ (core, 2026-11-17)
`.pxui` parser, formatter and interpreter; `perox-ui` runtime with taffy layouts and core
widgets; designer canvas, palette, object tree, property inspector; code generation and
handler hookup; live preview.

**Done when:** you can drag out a window with laid-out widgets, wire a button to Rust code,
hand-edit the `.pxui`, and run it.

| Part | State |
|---|---|
| `.pxui` parser with spans, text-preserving edits | ✅ |
| `perox-ui` runtime: 18 widgets, flex/grid layouts, events | ✅ |
| Code generation, `build.rs` helper, `include_form!` | ✅ |
| Designer: palette drag-drop, move, resize, object tree, inspector, events | ✅ |
| Go to handler (adds the method to the code-behind) | ✅ |
| `designer.*` MCP commands for agents | ✅ |
| Free placement (`Panel`, `layout: free`): snap grid, move, resize handles, nudge, Break layout / Lay out | ✅ |
| File → New GUI App (template with form, code-behind, `build.rs`) | ✅ |
| `.pxui` formatter, multi-select, copy/paste, align/distribute, inspector shows defaults, live preview window | follow-ups |

### Phase 2b: forms on Slint ✅ (2026-11-24) ([ADR 0011](adr/0011-slint-for-user-apps.md))
User apps move to Slint; `.slint` replaces `.pxui`. The designer keeps its gestures
(palette, move, resize, free placement, layouts, inspector, Go to handler) but renders the
real Slint UI.

| Part | State |
|---|---|
| `perox-slint`: `.slint` element tree with spans, text-preserving edits | ✅ |
| Handlers codegen (`MainWindowHandlers`, `connect`) and `build.rs` helper | ✅ |
| `perox-ui` runtime: message boxes (native), dialogs with `exec` | ✅ |
| Designer canvas rendered by `slint-interpreter`, hit-testing, selection | ✅ |
| Designer gestures ported: drop, move, resize, free placement, layouts | ✅ |
| Inspector, events, Go to handler on Slint callbacks | ✅ |
| New GUI App template (with About dialog / `AboutSlint`), word-counter example | ✅ |
| MCP `designer.*` commands, docs, screenshots | ✅ |

**Done when:** everything Phase 2 could do works with `.slint`, and a new app looks native.

Since then: "use from code" toggle per property (`in-out property <=> id.prop`, also
`designer.expose`), `.slint` highlighting in the Source view, light/dark preview, unset
values show as "auto"/defaults; Shift/Cmd-click multi-select with align and distribute;
copy, cut, paste and duplicate (Cmd+D) of elements, renaming clashing ids; File → New
Window… / New Dialog… (exported from `app.slint`, dialogs with OK/Cancel and `exec`);
snippets `msgbox`, `msgwarn`, `msgerror`, `msgconfirm`, `msgask`, `dialog` in Rust code.
Still to come:
OS-level dialog modality when Slint has it.

### Phase 3: pro tooling ✅ (2026-11-24)
Debugger (lldb-dap on macOS/Linux; on Windows, lldb-dap or cppvsdbg, decided by ADR), test
explorer, full git, clippy and rustfmt integration, all major features exposed over MCP,
including designer operations and form screenshots.

| Part | State |
|---|---|
| Test Explorer: discovery, tree by target and module, run all / failed / module / one, failure output, `test.*` over MCP | ✅ |
| Debugger: lldb-dap over DAP, gutter breakpoints, stepping, call stack, variables with Rust formatters, watches, console, stop on panic, debug a test, `debug.*` over MCP ([ADR 0012](adr/0012-debugger.md)) | ✅ |
| Full git: stage, unstage, discard (confirmed), branches, history, commit view, Diff pane, fetch / pull / push, `git.*` over MCP | ✅ |
| clippy and rustfmt: clippy lints as you save (rust-analyzer, with quick fixes; switchable to plain check), Apply Clippy Fixes, Format Project, Check Formatting | ✅ |
| Form screenshots over MCP: `designer.screenshot` renders any `.slint` component to PNG in any style, light or dark | ✅ |

Then a test of the whole: Claude Code built a sample app, [Stock Viewer](../examples/stock-viewer),
inside PeroxIDE over MCP ([how](../examples/stock-viewer/BUILDING.md)). It found and fixed
four designer gaps and added `StandardTableView` and `Path` to the palette. Still open:
removing a property or callback declaration from the designer, and offering to remove a
handler whose callback is gone.

Every part is checked three ways before it's ticked: automated tests, a live run of the IDE
driven over MCP (with screenshots), and CI. The Windows CI job is paused for now, so the
CI leg covers macOS and Linux; Windows needs another pass before a Windows release.

### Phase 4: RAD depth ✅ (2026-11-24)
Third-party components and the preview host, non-visual components, menus, actions and
toolbars, resources, themes, i18n, model/view and data-aware controls (sqlx), form
inheritance, tab order. Each part uses what Slint 1.19 already has, so the result is plain
`.slint` that also works without PeroxIDE.

| Part | Built on | State |
|---|---|---|
| Non-visual components: a tray under the canvas | `Timer` | ✅ |
| Menus: menu bar editor, context menus, recorded shortcuts, Go to handler | `MenuBar`, `Menu`, `MenuItem`, `ContextMenuArea` | ✅ |
| Actions and toolbars: one handler and one enabled flag shared by menu items and toolbar buttons | root callbacks and properties | ✅ |
| Resources: images and fonts copied into the project, image and font pickers, images in the palette | `@image-url`, `import "font.ttf"` | ✅ |
| Themes: app style and colour scheme per project (built and previewed), theme colours | Slint styles, `Palette` | ✅ |
| i18n: translatable text, string extraction, translation editor, preview in a language | `@tr()`, gettext `.po`, bundled translations | ✅ |
| Model/view and data-aware controls: list and table models, SQLite queries bound to tables, lists and combo boxes, live data while designing | `VecModel`, `sqlx` in `perox-ui` | ✅ |
| Form inheritance: new form from an existing one; inherited elements shown, not editable; base properties settable; base events and properties passed on to Rust | `inherits` | ✅ |
| Tab order: show the focus order on the canvas and change it | element order | ✅ |
| Component libraries: New Component…, the project's own components and `.slint` libraries in the palette, their properties in the inspector | `import`, library paths | ✅ |
| Windows pass: CI back on (macOS, Linux and Windows green), paths without `\\?\` for git and cargo, CRLF-safe edits | | ✅ |

Then a second sample: [Stock Dashboard](../examples/stock-dashboard), the Stock Viewer
redesigned the way Slint apps usually look, built by Claude Code over MCP with the IDE's
tools only ([how](../examples/stock-dashboard/BUILDING.md)). It found seven gaps, all fixed:
components taking content (`@children`), `for` and `if` elements, setting a component's
own properties, declaring and removing properties and callbacks, handlers with `.slint`
code, `fit` for paths, and expressions shown as empty values in the inspector.

Components written in `.slint` run in the designer's own preview. Components with Rust code
behind them (the out-of-process preview host of [ADR 0008](adr/0008-preview-host.md)) are
left for later: nothing in Slint's ecosystem needs it yet.

### Phase 5: ship
Toolchain Sets per OS ([ADR 0005](adr/0005-toolchain-sets.md)), installers
(signed and notarized DMG; MSI; AppImage and deb), packaging user apps for all three OSes,
templates, examples, user docs.

| Part | State |
|---|---|
| Packaging user apps: Build › Package App makes a macOS .app and DMG, a Linux .deb and AppImage, a Windows installer; `build.package` over MCP | ✅ (MSI needs WiX, AppImage needs appimagetool) |
| App icon and opening animation: a chrome anvil, a bottle pouring liquid metal, rust spreading (two shades only: chrome and rust; concept in `assets/brand/concept`) | ✅ drawn in code (`perox-brand`); window icon, About, opening animation |
| PeroxIDE's own installers, built for all three OSes by a release workflow | |
| The Toolchain Set in the installer: the pinned Rust toolchain, used without rustup; the SDK; the crates new apps build with (offline first build); Tools › Set Up for what can't be shipped | ✅ |
| Templates: six GUI starting points and a console program in File › New App; console programs run in the terminal panel and package as a zip / .deb / .msi | ✅ |
| User guide | |
| 1.0 | |

Signing and notarization need the publisher's certificates (Apple Developer ID, a Windows
code-signing certificate). The packaging takes them from the environment when they're
there; without them it makes unsigned packages, which run after the OS asks.

## Milestone 2: Android
Android spike ([spikes/0001](spikes/0001-android-toolchain.md)), IDE on Android, on-device
APK builds and installation, MCP for Termux and Wi-Fi, packaging user apps as APKs.
