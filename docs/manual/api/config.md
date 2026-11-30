# Project files

The files that describe an app, besides its code: what each setting means.

## Cargo.toml

A window app, as **File › New App** makes it:

```toml
[package]
name = "greeter"
version = "0.1.0"
edition = "2024"

[dependencies]
perox-ui = { path = "…" }
slint = "=1.19.0"

[build-dependencies]
perox-slint = { path = "…", features = ["build"] }
```

The paths point at the runtime installed with PeroxIDE, so the first build doesn't download anything.

### [package.metadata.peroxide]

How the app is packaged (**Build › Package App…**). Every key is optional.

| Key | Default | Means |
|---|---|---|
| `display-name` | the package name in words (`stock-viewer` → `Stock Viewer`) | The name people see: the app's title in Finder, the Start menu, the Linux menu |
| `identifier` | `dev.perox.<name>` | A reverse-DNS id, unique to the app (`com.example.greeter`). macOS and Windows use it to tell apps apart; don't change it after release |
| `publisher` | empty | Who makes it, shown by the installers |
| `icon` | `ui/images/app-icon.png`, `icon.png` or `assets/icon.png`, if there is one | A square PNG, 512 px or more, relative to the crate |
| `kind` | worked out | `"console"` or `"gui"`. Without it, an app that depends on a GUI crate (`slint`, `perox-ui`, `eframe`…) is a window app, anything else a console program |
| `resources` | none | Files and folders to ship with the app: a table of names and paths (see below) |
| `before-package` | none | A command to run before packaging, as a list (`["cargo", "run", "-p", "make-assets"]`) |

```toml
[package.metadata.peroxide]
display-name = "Greeter"
identifier = "com.example.greeter"
publisher = "Example Ltd"
icon = "ui/images/app-icon.png"

[package.metadata.peroxide.resources]
help = "data/help"           # a folder, shipped as help/
sample.db = "data/sample.db" # a file
```

Each resource is shipped under its name: in `Contents/Resources` on macOS, in `/usr/lib/<package>` on Linux, and beside the program on Windows and in a `.zip`. [Packaging](../guide/packaging.md#shipping-files-with-the-app) shows how the app finds them.

The package's `version` and `description` go into the installers too.

## .cargo/config.toml

New apps share one folder of compiled libraries, so only the first app compiles Slint and the rest:

```toml
[build]
build-dir = "{cargo-cache-home}/build/peroxide-apps"
```

Each app's own program still builds into its `target/`. Delete the file to give an app a build of its own.

## ui/slint-project.json

Slint's project file. Slint reads `edition` and `main`; PeroxIDE keeps the app's look under `metadata`, which Slint ignores:

```json
{ "edition": "1.19", "main": "app.slint",
  "metadata": { "peroxide": { "style": "fluent", "color-scheme": "dark", "database": "data/people.db" } } }
```

| Key | Means |
|---|---|
| `main` | The file whose exports Rust sees (usually `app.slint`) |
| `metadata.peroxide.style` | `fluent`, `cupertino`, `material` or `cosmic`. Missing: each system's own (Cupertino on macOS, Fluent on Windows and Linux) |
| `metadata.peroxide.color-scheme` | `light` or `dark`. Missing: follow the system |
| `metadata.peroxide.database` | The SQLite file the designer shows bound data from while you design. The app opens its own at run time |

The designer's **Style** menu and **Data** section write these for you.

## ui/app.slint

Lists every window and dialog the app uses. Only what it exports is visible to Rust:

```slint
export { MainWindow } from "main_window.slint";
export { AboutDialog } from "about_dialog.slint";
```
