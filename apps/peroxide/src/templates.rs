//! New projects, from templates: an empty window, seven GUI apps (a Slint window and an About dialog,
//! their code-behind, and a `build.rs` that compiles them; ADR 0011) and a console
//! program. The templates' own files are in `apps/peroxide/templates/`.

use std::path::Path;

/// A Cargo package name from a folder name: `My App` → `my-app`.
pub fn package_name(dir: &Path) -> String {
    let raw = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "app".into());
    let mut out = String::new();
    for c in raw.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_owned();
    match out.chars().next() {
        None => "app".into(),
        Some(c) if c.is_ascii_digit() => format!("app-{out}"),
        _ => out,
    }
}

/// `my-app` → `My App` (the window title).
fn title(name: &str) -> String {
    name.split('-')
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Cargo.toml's path to a runtime crate, with forward slashes (TOML strings on
/// Windows need them or escaping).
fn toml_path(p: &Path) -> String {
    p.display().to_string().replace('\\', "/")
}

/// A starting point for a new app.
#[derive(Debug, Clone, Copy)]
pub struct Template {
    pub id: &'static str,
    pub title: &'static str,
    /// Its picture in File › New App.
    pub icon: perox_icons::Icon,
    pub summary: &'static str,
    /// A console program (no window): no Slint, no forms.
    pub console: bool,
    /// Its own files: (path in the project, text with `{{TITLE}}` and `{{NAME}}`).
    files: &'static [(&'static str, &'static str)],
    /// The file to open first.
    pub open: &'static str,
}

macro_rules! file {
    ($dir:literal, $file:literal) => {
        include_str!(concat!("../templates/", $dir, "/", $file))
    };
}

/// Every template, the empty window first. Each builds as it is (a test checks).
pub const TEMPLATES: &[Template] = &[
    Template {
        id: "empty",
        title: "Empty Form",
        icon: perox_icons::Icon::SquareDashed,
        summary: "An empty window to design from scratch, and its code-behind ready for the events you add.",
        console: false,
        files: &[
            ("ui/main_window.slint", file!("empty", "main_window.slint")),
            ("src/main.rs", file!("empty", "main.rs")),
        ],
        open: "ui/main_window.slint",
    },
    Template {
        id: "starter",
        title: "Starter",
        icon: perox_icons::Icon::AppWindow,
        summary: "A window with a text field and a button, and an About dialog: the smallest app to build on.",
        console: false,
        files: &[
            (
                "ui/main_window.slint",
                file!("starter", "main_window.slint"),
            ),
            ("src/main.rs", file!("starter", "main.rs")),
        ],
        open: "ui/main_window.slint",
    },
    Template {
        id: "responsive",
        title: "Responsive App",
        icon: perox_icons::Icon::Smartphone,
        summary: "Fits any window, phone to desktop: a sidebar that becomes a tab bar, notes whose details open over the list when narrow, and figures that wrap.",
        console: false,
        files: &[
            (
                "ui/main_window.slint",
                file!("responsive", "main_window.slint"),
            ),
            (
                perox_designer::ready::NAV_PATH,
                perox_designer::ready::NAV_SOURCE,
            ),
            ("src/main.rs", file!("responsive", "main.rs")),
        ],
        open: "ui/main_window.slint",
    },
    Template {
        id: "document",
        title: "Document Editor",
        icon: perox_icons::Icon::FileText,
        summary: "A menu bar, a text area and a status line: New, Open, Save and Save As, with a question before unsaved changes are lost.",
        console: false,
        files: &[
            (
                "ui/main_window.slint",
                file!("document", "main_window.slint"),
            ),
            ("src/main.rs", file!("document", "main.rs")),
        ],
        open: "ui/main_window.slint",
    },
    Template {
        id: "records",
        title: "List and Details",
        icon: perox_icons::Icon::List,
        summary: "A searchable list on the left and the picked record's fields on the right, with Add and Delete.",
        console: false,
        files: &[
            (
                "ui/main_window.slint",
                file!("records", "main_window.slint"),
            ),
            ("src/main.rs", file!("records", "main.rs")),
        ],
        open: "ui/main_window.slint",
    },
    Template {
        id: "dashboard",
        title: "Dashboard",
        icon: perox_icons::Icon::LayoutDashboard,
        summary: "Figures on cards (a reusable part) and a chart drawn in Rust, with a range picker and Refresh.",
        console: false,
        files: &[
            (
                "ui/main_window.slint",
                file!("dashboard", "main_window.slint"),
            ),
            (
                "ui/parts/stat_card.slint",
                file!("dashboard", "parts/stat_card.slint"),
            ),
            ("src/main.rs", file!("dashboard", "main.rs")),
        ],
        open: "ui/main_window.slint",
    },
    Template {
        id: "drawing",
        title: "Drawing",
        icon: perox_icons::Icon::Paintbrush,
        summary: "A canvas you draw on with the mouse: colours, brush size, Undo, Clear and Save PNG.",
        console: false,
        files: &[
            (
                "ui/main_window.slint",
                file!("drawing", "main_window.slint"),
            ),
            ("src/main.rs", file!("drawing", "main.rs")),
        ],
        open: "ui/main_window.slint",
    },
    Template {
        id: "folder-report",
        title: "Folder Report",
        icon: perox_icons::Icon::Folder,
        summary: "Slow work done on another thread with progress: counts a folder's files by kind into a table.",
        console: false,
        files: &[
            (
                "ui/main_window.slint",
                file!("folder-report", "main_window.slint"),
            ),
            ("src/main.rs", file!("folder-report", "main.rs")),
        ],
        open: "ui/main_window.slint",
    },
    Template {
        id: "console",
        title: "Console Program",
        icon: perox_icons::Icon::Terminal,
        summary: "A command-line program with no window: Run starts it in the terminal panel, where you can type to it.",
        console: true,
        files: &[("src/main.rs", file!("console", "main.rs"))],
        open: "src/main.rs",
    },
];

/// The template with this id.
pub fn template(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.id == id)
}

/// What an app needs in its Cargo.toml to run on Android: a library target (Android
/// starts apps as libraries; `perox_ui::include_ui!` gives it `android_main`), Slint's
/// Android backend, and PeroxIDE's copies of the crates it patches (in the SDK's
/// `third_party`: rfd, Slint's Android backend and its compiler).
pub fn android_section(name: &str, sdk: &Path) -> String {
    let lib = name.replace('-', "_");
    // Installed: the SDK's third_party/. A development build's SDK is the source tree's
    // crates/, beside third_party/.
    let base = if sdk.join("third_party").is_dir() {
        sdk.join("third_party")
    } else {
        sdk.join("../third_party")
    };
    let third = |c: &str| toml_path(&perox_build::canonical(&base.join(c)));
    format!(
        r#"
# Android: the app is also a library, which Android starts (see perox_ui::include_ui!).
[lib]
name = "{lib}"
path = "src/main.rs"
crate-type = ["cdylib"]

[[bin]]
name = "{name}"
path = "src/main.rs"

[target.'cfg(target_os = "android")'.dependencies]
slint = {{ version = "=1.19.0", features = ["backend-android-activity-06"] }}

[patch.crates-io]
rfd = {{ path = "{rfd}" }}
i-slint-backend-android-activity = {{ path = "{slint_android}" }}
i-slint-compiler = {{ path = "{slint_compiler}" }}
"#,
        rfd = third("rfd"),
        slint_android = third("i-slint-backend-android-activity"),
        slint_compiler = third("i-slint-compiler"),
    )
}

/// Writes a new app from `t` into `dir`, which must not exist or be empty. Returns the
/// file to open first.
pub fn create_app(dir: &Path, sdk: &Path, t: &Template) -> Result<std::path::PathBuf, String> {
    if dir.exists() && dir.read_dir().map_err(|e| e.to_string())?.next().is_some() {
        return Err(format!("{} isn't empty.", dir.display()));
    }
    let name = package_name(dir);
    let title = title(&name);
    let fill = |text: &str| text.replace("{{TITLE}}", &title).replace("{{NAME}}", &name);
    let toolchain = format!(
        "[toolchain]\nchannel = \"{}\"\n",
        perox_build::tools::RUST_VERSION
    );
    let mut files: Vec<(&str, String)> = vec![
        ("rust-toolchain.toml", toolchain),
        (".gitignore", "/target\n".into()),
        (".cargo/config.toml", SHARED_BUILD.into()),
    ];
    if t.console {
        files.push((
            "Cargo.toml",
            format!(
                r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[dependencies]

# A console program: PeroxIDE runs it in its terminal panel.
[package.metadata.peroxide]
kind = "console"
"#
            ),
        ));
    } else {
        let ui = toml_path(&sdk.join("perox-ui"));
        let slint_tools = toml_path(&sdk.join("perox-slint"));
        files.extend([
            (
                "Cargo.toml",
                format!(
                    r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[dependencies]
perox-ui = {{ path = "{ui}" }}
slint = "=1.19.0"

[build-dependencies]
perox-slint = {{ path = "{slint_tools}", features = ["build"] }}

# Slint and the other libraries are optimised even in debug builds, so the window draws
# smoothly while your own code still builds quickly and debugs fully. (They're compiled
# once, into the build folder PeroxIDE apps share.)
[profile.dev.package."*"]
opt-level = 2
"#
                ),
            ),
            (
                "build.rs",
                "fn main() {\n    // Compiles ui/ (see ui/slint-project.json) and writes the MainWindowHandlers glue.\n    perox_slint::build::compile(\"ui\");\n}\n".into(),
            ),
            (
                "ui/slint-project.json",
                "{ \"edition\": \"1.19\", \"main\": \"app.slint\" }\n".into(),
            ),
            (
                "ui/app.slint",
                "// Every window the app uses. Rust sees what this file exports.\nexport { MainWindow } from \"main_window.slint\";\nexport { AboutDialog } from \"about_dialog.slint\";\n".into(),
            ),
            ("ui/about_dialog.slint", fill(ABOUT_DIALOG)),
        ]);
    }
    files.extend(t.files.iter().map(|(rel, text)| (*rel, fill(text))));
    // Every GUI app runs on Android too: it also builds as the library Android starts.
    if !t.console {
        for (rel, text) in files.iter_mut() {
            if *rel == "Cargo.toml" {
                text.push_str(&android_section(&name, sdk));
            }
        }
    }
    // Made inside another project's workspace (a folder of projects with a Cargo.toml
    // higher up): cargo won't open the app until it's a member there, or its own
    // workspace. A new app is its own.
    if in_workspace(dir) {
        for (rel, text) in files.iter_mut() {
            if *rel == "Cargo.toml" {
                text.push_str(STANDALONE);
            }
        }
    }
    // With the crates installed with PeroxIDE: pin them, and put them in cargo's cache,
    // so the first build downloads nothing.
    if !t.console
        && let Some(lock) = perox_build::setup::gui_lock(&name)
    {
        files.push(("Cargo.lock", lock));
        let _ = perox_build::setup::seed_crates();
    }
    for (rel, text) in files {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(dir.join(t.open))
}

/// Added to a new app's Cargo.toml when it's made inside another workspace.
const STANDALONE: &str =
    "\n# Its own workspace, not part of the project in a folder above it.\n[workspace]\n";

/// Whether a Cargo.toml in a folder above `dir` declares a workspace.
fn in_workspace(dir: &Path) -> bool {
    dir.ancestors().skip(1).any(|d| {
        std::fs::read_to_string(d.join("Cargo.toml")).is_ok_and(|text| {
            text.lines()
                .map(str::trim)
                .any(|l| l == "[workspace]" || l.starts_with("[workspace."))
        })
    })
}

/// Apps made from the templates share their compiled libraries (Slint and the rest) in
/// one build folder, so a new app's first build takes seconds, not a minute. Each keeps
/// its own `target/` for what it builds. The path is portable (cargo fills it in).
const SHARED_BUILD: &str = r#"# PeroxIDE apps share compiled libraries (Slint and the rest) in one folder, so a new
# app's first build takes seconds. Your app's own build is still in ./target.
# Delete this file to build everything in ./target instead.
[build]
build-dir = "{cargo-cache-home}/build/peroxide-apps"
"#;

/// Every GUI template's About dialog.
const ABOUT_DIALOG: &str = r#"import { AboutSlint, StandardButton, VerticalBox } from "std-widgets.slint";

// Shown from the About command. `AboutSlint` credits Slint, as its royalty-free
// license asks; keep it (or buy a Slint license) when you ship.
export component AboutDialog inherits Dialog {
    title: "About {{TITLE}}";

    VerticalBox {
        Text { text: "{{TITLE}}"; font-size: 18px; font-weight: 700; }
        Text { text: "Version 0.1.0"; }
        AboutSlint { }
    }
    StandardButton { kind: ok; }
}
"#;

/// What a new form is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormKind {
    Window,
    Dialog,
    /// A reusable part for other forms (like a frame): offered in the palette, not a
    /// window of its own.
    Component,
}

/// `settings_dialog` / `settings-dialog` → `SettingsDialog`.
pub fn type_name(stem: &str) -> String {
    let mut out: String = stem
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect();
    if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert_str(0, "Form");
    }
    out
}

/// `SettingsDialog` → `Settings Dialog`.
fn words(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if i > 0 && c.is_ascii_uppercase() {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// The source of a new window or dialog called `name`.
pub fn form_source(name: &str, kind: FormKind) -> String {
    let title = words(name);
    match kind {
        FormKind::Window => format!(
            r#"import {{ VerticalBox }} from "std-widgets.slint";

// A window. Show it from Rust: `let w = {name}::new()?; w.show()?;`
export component {name} inherits Window {{
    title: "{title}";
    preferred-width: 400px;
    preferred-height: 300px;

    VerticalBox {{
        Text {{ text: "{title}"; }}
    }}
}}
"#
        ),
        FormKind::Dialog => format!(
            r#"import {{ StandardButton, VerticalBox }} from "std-widgets.slint";

// A dialog. Show it from Rust:
// `{name}::new()?.exec(Some(ui.window()), |result| {{ if result.accepted() {{ … }} }})?;`
export component {name} inherits Dialog {{
    title: "{title}";

    VerticalBox {{
        Text {{ text: "Put the dialog's content here."; }}
    }}
    StandardButton {{ kind: ok; }}
    StandardButton {{ kind: cancel; }}
}}
"#
        ),
        FormKind::Component => format!(
            r#"import {{ VerticalBox }} from "std-widgets.slint";

// A reusable part: drop it on any form from the designer's palette (This project).
export component {name} inherits Rectangle {{
    in property <string> title: "{title}";

    VerticalBox {{
        Text {{ text: root.title; }}
    }}
}}
"#
        ),
    }
}

/// The project's main `.slint` file for `ui_dir` (from its `slint-project.json`).
fn main_slint(ui_dir: &Path) -> Option<std::path::PathBuf> {
    let json = std::fs::read_to_string(ui_dir.join("slint-project.json")).ok()?;
    let at = json.find("\"main\"")?;
    let rest = json[at + 6..]
        .trim_start()
        .strip_prefix(':')?
        .trim_start()
        .strip_prefix('"')?;
    Some(ui_dir.join(&rest[..rest.find('"')?]))
}

/// Writes a new form at `path` (a `.slint` file that doesn't exist yet) and exports it
/// from the project's main `.slint` file, so Rust can use it. Returns the type name.
pub fn add_form(path: &Path, kind: FormKind) -> Result<String, String> {
    // Components are imported where they're used; only windows are made from Rust.
    add_form_with(path, kind != FormKind::Component, |name| {
        form_source(name, kind)
    })
}

/// Adds a form that inherits `base` (a component exported from `base_file`): it starts
/// with everything `base` has, and adds to it.
pub fn add_inherited_form(path: &Path, base: &str, base_file: &Path) -> Result<String, String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let rel = relative_path(base_file, dir);
    let base_src = std::fs::read_to_string(base_file).map_err(|e| e.to_string())?;
    let doc = perox_slint::parse(&base_src);
    let forwards = doc.component(base).map(base_forwards).unwrap_or_default();
    add_form_with(path, true, |name| {
        format!(
            "import {{ {base} }} from \"{rel}\";\n\n// {name}: a {base} with more on it. What {base} has is edited in {file}.\nexport component {name} inherits {base} {{\n{forwards}}}\n",
            file = base_file
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default()
        )
    })
}

/// Slint gives Rust only a component's own properties and callbacks, not inherited ones.
/// So an inheriting form passes its base's on under `base_` names:
/// `in-out property <string> base_name <=> self.name;` and
/// `callback base_save_clicked(); save_clicked => { root.base_save_clicked(); }`.
fn base_forwards(base: &perox_slint::Component) -> String {
    let mut out = String::new();
    let props: Vec<_> = base
        .properties
        .iter()
        .filter(|p| matches!(p.visibility.as_str(), "in" | "in-out" | "out") && p.ty.is_some())
        .collect();
    if props.is_empty() && base.callbacks.is_empty() {
        return out;
    }
    out.push_str(
        "    // The base form's properties and events for Rust (Slint doesn't pass them on).\n",
    );
    for p in props {
        let vis = if p.visibility == "out" {
            "out"
        } else {
            "in-out"
        };
        out.push_str(&format!(
            "    {vis} property <{}> base_{} <=> self.{};\n",
            p.ty.as_deref().unwrap_or_default(),
            p.name.replace('-', "_"),
            p.name
        ));
    }
    for cb in &base.callbacks {
        let names: Vec<String> = (0..cb.params.len())
            .map(|i| match &cb.params[i].0 {
                Some(n) => n.clone(),
                None => format!("arg{i}"),
            })
            .collect();
        let decl: Vec<String> = cb
            .params
            .iter()
            .zip(&names)
            .map(|((_, t), n)| format!("{n}: {t}"))
            .collect();
        let ret = cb
            .ret
            .as_ref()
            .map(|r| format!(" -> {r}"))
            .unwrap_or_default();
        let fwd = cb.name.replace('-', "_");
        let call = format!("root.base_{fwd}({})", names.join(", "));
        let body = if cb.ret.is_some() {
            format!("return {call};")
        } else {
            format!("{call};")
        };
        let params = if names.is_empty() {
            String::new()
        } else {
            format!("({})", names.join(", "))
        };
        out.push_str(&format!(
            "    callback base_{fwd}({}){ret};\n    {}{params} => {{ {body} }}\n",
            decl.join(", "),
            cb.name
        ));
    }
    out
}

/// Components exported from the `.slint` files under `dir` (a project's `ui/`): what a
/// new form can inherit. Sorted by name.
pub fn exported_forms(dir: &Path) -> Vec<(String, std::path::PathBuf)> {
    fn walk(d: &Path, out: &mut Vec<(String, std::path::PathBuf)>, depth: usize) {
        if depth > 4 {
            return;
        }
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                if e.file_name() != "translations" {
                    walk(&p, out, depth + 1);
                }
            } else if p.extension().is_some_and(|x| x == "slint")
                && let Ok(src) = std::fs::read_to_string(&p)
            {
                for c in perox_slint::parse(&src).components {
                    if c.exported {
                        out.push((c.name, p.clone()));
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, &mut out, 0);
    out.sort();
    out
}

/// `to` relative to the folder `from`, with `/` and `..` as needed.
fn relative_path(to: &Path, from: &Path) -> String {
    let to: Vec<_> = to.components().collect();
    let from: Vec<_> = from.components().collect();
    let common = to.iter().zip(&from).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> =
        std::iter::repeat_n("..".to_owned(), from.len() - common).collect();
    parts.extend(
        to[common..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    parts.join("/")
}

fn add_form_with(
    path: &Path,
    export: bool,
    source: impl FnOnce(&str) -> String,
) -> Result<String, String> {
    if path.exists() {
        return Err(format!("{} already exists.", path.display()));
    }
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = type_name(&stem);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, source(&name)).map_err(|e| e.to_string())?;
    if !export {
        return Ok(name);
    }
    // Export it from the main file (ui/app.slint), next to it or above it.
    let mut dir = path.parent();
    while let Some(d) = dir {
        if let Some(main) = main_slint(d).filter(|m| m.exists() && m != path) {
            let rel = pathdiff(path, main.parent().unwrap_or(d));
            let mut text = std::fs::read_to_string(&main).map_err(|e| e.to_string())?;
            if !text.ends_with('\n') && !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&format!("export {{ {name} }} from \"{rel}\";\n"));
            std::fs::write(&main, text).map_err(|e| e.to_string())?;
            break;
        }
        if d.join("Cargo.toml").exists() {
            break;
        }
        dir = d.parent();
    }
    Ok(name)
}

/// `path` relative to `base` with forward slashes (both absolute, `path` under `base`
/// or beside it).
fn pathdiff(path: &Path, base: &Path) -> String {
    match path.strip_prefix(base) {
        Ok(r) => r.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_android_section_names_the_library_and_patches() {
        let sdk = std::env::temp_dir().join(format!("perox-sdk-{}", std::process::id()));
        for c in [
            "rfd",
            "i-slint-backend-android-activity",
            "i-slint-compiler",
        ] {
            std::fs::create_dir_all(sdk.join("third_party").join(c)).unwrap();
        }
        std::fs::create_dir_all(sdk.join("crates")).unwrap();
        let t = android_section("my-app", &sdk);
        assert!(t.contains("name = \"my_app\""));
        assert!(t.contains("crate-type = [\"cdylib\"]"));
        assert!(t.contains("third_party/rfd"), "{t}");
        // A development build's SDK (crates/): third_party beside it.
        let dev = android_section("my-app", &sdk.join("crates"));
        assert!(
            dev.contains("third_party/rfd") && !dev.contains("crates/../"),
            "{dev}"
        );
        assert!(t.contains("backend-android-activity-06"));
        // It parses as TOML.
        let _: toml::Table = toml::from_str(&t).unwrap();
        let _ = std::fs::remove_dir_all(&sdk);
    }

    #[test]
    fn an_app_made_inside_a_workspace_is_its_own() {
        let dir = std::env::temp_dir().join(format!("perox-in-ws-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Cargo.toml"), "[workspace]\nmembers = []\n").unwrap();
        let sdk = Path::new("/nowhere");
        create_app(&dir.join("work/inside"), sdk, template("console").unwrap()).unwrap();
        let toml = std::fs::read_to_string(dir.join("work/inside/Cargo.toml")).unwrap();
        assert!(toml.ends_with("\n[workspace]\n"), "{toml}");
        // Outside any workspace: no table.
        std::fs::remove_file(dir.join("Cargo.toml")).unwrap();
        create_app(&dir.join("outside"), sdk, template("console").unwrap()).unwrap();
        let toml = std::fs::read_to_string(dir.join("outside/Cargo.toml")).unwrap();
        assert!(!toml.contains("[workspace]"), "{toml}");
        // cargo agrees, when it's here.
        if let Ok(cargo) = std::env::var("CARGO") {
            std::fs::write(dir.join("Cargo.toml"), "[workspace]\nmembers = []\n").unwrap();
            let out = std::process::Command::new(cargo)
                .args(["metadata", "--no-deps", "--format-version", "1"])
                .current_dir(dir.join("work/inside"))
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_forms_are_exported_from_the_main_file() {
        let dir = std::env::temp_dir().join(format!("perox-forms-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = dir.join("app");
        let sdk = Path::new("/nowhere");
        create_app(&app, sdk, template("starter").unwrap()).unwrap();
        let name = add_form(&app.join("ui/settings_dialog.slint"), FormKind::Dialog).unwrap();
        assert_eq!(name, "SettingsDialog");
        let main = std::fs::read_to_string(app.join("ui/app.slint")).unwrap();
        assert!(
            main.ends_with("export { SettingsDialog } from \"settings_dialog.slint\";\n"),
            "{main}"
        );
        let src = std::fs::read_to_string(app.join("ui/settings_dialog.slint")).unwrap();
        let doc = perox_slint::parse(&src);
        assert!(doc.errors.is_empty());
        assert_eq!(doc.components[0].root.kind, "Dialog");
        assert!(add_form(&app.join("ui/settings_dialog.slint"), FormKind::Dialog).is_err());
        assert_eq!(type_name("tool-window"), "ToolWindow");
        // Inherited: imports its base relative to itself, and is exported too.
        let name = add_inherited_form(
            &app.join("ui/forms/big_window.slint"),
            "MainWindow",
            &app.join("ui/main_window.slint"),
        )
        .unwrap();
        assert_eq!(name, "BigWindow");
        let src = std::fs::read_to_string(app.join("ui/forms/big_window.slint")).unwrap();
        assert!(
            src.starts_with("import { MainWindow } from \"../main_window.slint\";"),
            "{src}"
        );
        assert!(
            src.contains("export component BigWindow inherits MainWindow {"),
            "{src}"
        );
        assert!(src.contains("callback base_greet_clicked();\n    greet_clicked => { root.base_greet_clicked(); }"), "{src}");
        assert!(
            src.contains("in-out property <string> base_name <=> self.name;"),
            "{src}"
        );
        assert!(perox_slint::parse(&src).errors.is_empty(), "{src}");
        let main = std::fs::read_to_string(app.join("ui/app.slint")).unwrap();
        assert!(
            main.ends_with("export { BigWindow } from \"forms/big_window.slint\";\n"),
            "{main}"
        );
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(type_name("2nd"), "Form2nd");
    }

    #[test]
    fn names() {
        assert_eq!(package_name(Path::new("/x/My Cool App")), "my-cool-app");
        assert_eq!(package_name(Path::new("/x/2048")), "app-2048");
        assert_eq!(title("my-cool-app"), "My Cool App");
    }

    /// Every template is rustfmt-clean, builds, passes clippy and its own tests (runs cargo against this
    /// tree; slow, so ignored by default: `cargo test -p peroxide templates_build --
    /// --ignored`).
    #[test]
    #[ignore]
    fn templates_build() {
        let base = std::env::temp_dir().join(format!("perox-templates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let sdk = perox_build::tools::sdk_dir().expect("sdk");
        let cargo = perox_build::tools::cargo().unwrap();
        for t in TEMPLATES {
            let dir = base.join(format!("my {}", t.id));
            let first = create_app(&dir, &sdk, t).unwrap();
            assert!(first.exists(), "{}", t.id);
            assert!(
                dir.join(".cargo/config.toml").is_file(),
                "{}: no shared build folder",
                t.id
            );
            if !t.console {
                let src = std::fs::read_to_string(dir.join("ui/main_window.slint")).unwrap();
                assert!(!src.contains("{{"), "{}: a placeholder is left", t.id);
                let doc = perox_slint::parse(&src);
                assert!(doc.errors.is_empty(), "{}: {:?}", t.id, doc.errors);
            }
            for cmd in [
                &["fmt", "--check"][..],
                &["clippy", "--all-targets", "--", "-D", "warnings"][..],
                &["test"][..],
            ] {
                let status = std::process::Command::new(&cargo)
                    .args(cmd)
                    .current_dir(&dir)
                    .envs(perox_build::tools::env())
                    .env(
                        "CARGO_TARGET_DIR",
                        std::env::temp_dir().join("perox-template-target"),
                    )
                    .status()
                    .unwrap();
                assert!(status.success(), "{}: cargo {cmd:?} failed", t.id);
            }
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
