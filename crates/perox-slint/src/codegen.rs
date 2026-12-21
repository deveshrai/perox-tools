//! Rust code-behind glue for `.slint` components: for each component with callbacks, a
//! `<Name>Handlers` trait (one method per callback, empty defaults) and a `connect`
//! method that routes every callback to it. Slint itself generates the component struct.
//!
//! ```text
//! export component MainWindow inherits Window {
//!     callback ok_clicked();
//!     callback name_edited(text: string);
//! }
//! ```
//! becomes
//! ```text
//! pub trait MainWindowHandlers: 'static {
//!     fn ok_clicked(&mut self, ui: &MainWindow) {}
//!     fn name_edited(&mut self, ui: &MainWindow, text: slint::SharedString) {}
//! }
//! impl MainWindow { pub fn connect<H: MainWindowHandlers>(&self, h: H) -> Rc<RefCell<H>> }
//! ```

use crate::syntax::{Callback, Component, Document, normalize};

/// The Rust type Slint uses for a `.slint` type, if the glue supports it.
pub fn rust_type(slint: &str) -> Option<&'static str> {
    Some(match slint.trim() {
        "string" => "slint::SharedString",
        "int" => "i32",
        "float" | "length" | "physical-length" | "physical_length" | "relative-font-size"
        | "relative_font_size" | "angle" | "percent" => "f32",
        "duration" => "i64",
        "bool" => "bool",
        "color" => "slint::Color",
        "brush" => "slint::Brush",
        "image" => "slint::Image",
        _ => return None,
    })
}

const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for",
    "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where",
    "while", "async", "await", "dyn", "gen", "try", "box",
];

/// A `.slint` name as a Rust identifier (`ok-clicked` → `ok_clicked`, `type` → `type_`).
pub fn rust_name(name: &str) -> String {
    let n = normalize(name);
    if KEYWORDS.contains(&n.as_str()) {
        format!("{n}_")
    } else {
        n
    }
}

struct Sig {
    method: String,
    params: Vec<(String, &'static str)>,
    ret: Option<&'static str>,
}

fn signature(cb: &Callback) -> Result<Sig, String> {
    let mut params = Vec::new();
    for (i, (name, ty)) in cb.params.iter().enumerate() {
        let rust = rust_type(ty).ok_or_else(|| ty.clone())?;
        let name = name
            .as_deref()
            .map(rust_name)
            .unwrap_or_else(|| format!("arg{i}"));
        params.push((name, rust));
    }
    let ret = match &cb.ret {
        Some(t) => Some(rust_type(t).ok_or_else(|| t.clone())?),
        None => None,
    };
    Ok(Sig {
        method: rust_name(&cb.name),
        params,
        ret,
    })
}

/// The `StandardButton` kinds in a component (`ok`, `cancel`, …), in order, once each.
pub fn standard_buttons(c: &Component) -> Vec<String> {
    let mut kinds: Vec<String> = Vec::new();
    c.root.walk(&mut Vec::new(), &mut |el, _| {
        if el.kind == "StandardButton"
            && let Some(crate::Value::Ident(k)) = el.prop("kind")
        {
            let k = k.rsplit('.').next().unwrap_or(k).to_owned();
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        }
    });
    kinds
}

/// `exec` for a component that inherits `Dialog`: shows it over a parent and reports the
/// standard button that closed it (`perox_ui::dialog`).
fn dialog_exec(c: &Component) -> String {
    let name = &c.name;
    let mut wiring = String::new();
    for kind in standard_buttons(c) {
        let variant: String = kind
            .split(['-', '_'])
            .map(|w| {
                let mut ch = w.chars();
                ch.next()
                    .map(|f| f.to_ascii_uppercase().to_string() + ch.as_str())
                    .unwrap_or_default()
            })
            .collect();
        wiring.push_str(&format!(
            "        {{\n            let f = finish.clone();\n            self.on_{k}_clicked(move || f.finish(perox_ui::DialogResult::{variant}));\n        }}\n",
            k = rust_name(&kind),
        ));
    }
    format!(
        "impl {name} {{\n    /// Shows this dialog centred over `parent` and calls `done` once with the button\n    /// that closed it.\n    pub fn exec(\n        &self,\n        parent: Option<&slint::Window>,\n        done: impl FnOnce(perox_ui::DialogResult) + 'static,\n    ) -> Result<(), slint::PlatformError> {{\n        let finish = perox_ui::dialog::Finish::new(self, done);\n{wiring}        finish.on_close_requested(slint::ComponentHandle::window(self));\n        perox_ui::dialog::show_over(slint::ComponentHandle::window(self), parent)\n    }}\n}}\n"
    )
}

/// Handlers trait and `connect` for one component (and `exec` for a dialog); `None` if
/// there's nothing to generate.
pub fn component_handlers(c: &Component) -> Option<String> {
    let handlers = callback_handlers(c);
    let loaders = crate::data::loaders(c);
    match (handlers, loaders) {
        (None, None) => None,
        (Some(h), None) => Some(h),
        (None, Some(l)) => Some(l),
        (Some(h), Some(l)) => Some(format!("{h}\n{l}")),
    }
}

/// The 3D Views in a component (the designer's palette item): each is an element `x` with
/// `x_image`, `x_width`, `x_height`, `x_resized()` and `x_view3d(…)` on the root.
pub fn view3d_names(c: &Component) -> Vec<String> {
    c.callbacks
        .iter()
        .filter_map(|cb| {
            cb.name
                .strip_suffix("_view3d")
                .or_else(|| cb.name.strip_suffix("-view3d"))
        })
        .filter(|id| {
            let has = |p: &str| {
                c.properties
                    .iter()
                    .any(|d| normalize(&d.name) == normalize(&format!("{id}_{p}")))
            };
            has("image") && has("width") && has("height")
        })
        .map(str::to_owned)
        .collect()
}

/// `<x>_view()` for each 3D View: the view, with its navigation wired the first time.
fn view3d_accessors(c: &Component, views: &[String]) -> String {
    let name = &c.name;
    let mut out = String::new();
    for v in views {
        let r = normalize(v);
        out.push_str(&format!(
            "    /// The 3D View `{v}`: add meshes, points, lines or files to it (see\n    /// `perox_ui::view3d`). It draws and navigates by itself.\n    #[allow(non_snake_case, dead_code)]\n    pub fn {r}_view(&self) -> perox_ui::view3d::View3D {{\n        let (view, new) = perox_ui::view3d::View3D::attach(\n            self,\n            \"{v}\",\n            |ui: &{name}, img| ui.set_{r}_image(img),\n            |ui: &{name}| ui.get_{r}_width(),\n            |ui: &{name}| ui.get_{r}_height(),\n        );\n        if new {{\n            let v = view.clone();\n            self.on_{r}_view3d(move |kind, x, y, a, b| v.input(kind, x, y, a, b));\n            let v = view.clone();\n            self.on_{r}_resized(move || v.resized());\n        }}\n        view\n    }}\n"
        ));
    }
    out
}

fn callback_handlers(c: &Component) -> Option<String> {
    let dialog = (c.root.kind == "Dialog").then(|| dialog_exec(c));
    // A window gets its trait and `connect` even with no callbacks yet: the code-behind
    // is written against them from the start (an Empty Form), and `connect` also arms
    // Run and Screenshot.
    if c.callbacks.is_empty() && c.root.kind != "Window" {
        return dialog;
    }
    let name = &c.name;
    let views = view3d_names(c);
    // A 3D View's own callbacks go to the view, not to the handlers.
    let owned = |cb: &str| {
        let n = normalize(cb);
        views.iter().any(|v| {
            n == normalize(&format!("{v}_view3d")) || n == normalize(&format!("{v}_resized"))
        })
    };
    let mut trait_body = String::new();
    let mut wiring = String::new();
    for v in &views {
        wiring.push_str(&format!("        let _ = self.{}_view();\n", normalize(v)));
    }
    for cb in c.callbacks.iter().filter(|cb| !owned(&cb.name)) {
        let sig = match signature(cb) {
            Ok(s) => s,
            Err(ty) => {
                trait_body.push_str(&format!(
                    "    // `{}` isn't routed: PeroxIDE can't map the type `{ty}` yet; use `on_{}` directly.\n",
                    cb.name,
                    rust_name(&cb.name)
                ));
                continue;
            }
        };
        let args: String = sig
            .params
            .iter()
            .map(|(n, t)| format!(", {n}: {t}"))
            .collect();
        let ret = sig.ret.map(|r| format!(" -> {r}")).unwrap_or_default();
        let default = if sig.ret.is_some() {
            "Default::default()"
        } else {
            ""
        };
        trait_body.push_str(&format!(
            "    fn {m}(&mut self, ui: &{name}{args}){ret} {{ {default} }}\n",
            m = sig.method
        ));
        let names: Vec<&str> = sig.params.iter().map(|(n, _)| n.as_str()).collect();
        let pass: String = names.iter().map(|n| format!(", {n}")).collect();
        wiring.push_str(&format!(
            "        {{\n            let h = shared.clone();\n            let ui = slint::ComponentHandle::as_weak(self);\n            self.on_{m}(move |{closure}| {{\n                // Busy (a handler is running, e.g. showing a message box): skip.\n                let (Some(ui), Ok(mut h)) = (ui.upgrade(), h.try_borrow_mut()) else {{\n                    return Default::default();\n                }};\n                h.{m}(&ui{pass})\n            }});\n        }}\n",
            m = sig.method,
            closure = names.join(", "),
        ));
    }
    let accessors = view3d_accessors(c, &views);
    Some(format!(
        "/// Handlers for `{name}`'s callbacks. Every method has an empty default; implement the\n/// ones you need and pass your type to [`{name}::connect`].\n#[allow(unused_variables)]\npub trait {name}Handlers: 'static {{\n{trait_body}}}\n\nimpl {name} {{\n{accessors}    /// Routes every callback of this window to `handlers`, and returns them, shared.\n    #[allow(clippy::let_unit_value, clippy::unused_unit)]\n    pub fn connect<H: {name}Handlers>(&self, handlers: H) -> std::rc::Rc<std::cell::RefCell<H>> {{\n        let shared = std::rc::Rc::new(std::cell::RefCell::new(handlers));\n        perox_ui::snapshot::arm(self);\n        perox_ui::demo::arm(self);\n{wiring}        shared\n    }}\n}}\n{}",
        dialog.map(|d| format!("\n{d}")).unwrap_or_default()
    ))
}

/// Handlers for the named components of `doc` (each must be one Slint generates Rust for,
/// that is, exported from the main file).
pub fn handlers(doc: &Document, components: &[&str]) -> String {
    let mut out =
        String::from("// Generated by perox-slint from the .slint files. Don't edit.\n\n");
    for name in components {
        if let Some(code) = doc.component(name).and_then(component_handlers) {
            out.push_str(&code);
            out.push('\n');
        }
    }
    out
}

/// Exported components reachable from a main `.slint` file: its own exported components
/// plus anything it re-exports (`export { A } from "a.slint";`, `export * from …`).
/// `read` loads a file relative to the main file's directory. Returns `(exported name,
/// component, document)`.
pub fn exported_components(
    main: &std::path::Path,
    read: &mut dyn FnMut(&std::path::Path) -> Option<String>,
) -> Vec<(String, Document, String)> {
    let mut out = Vec::new();
    collect(main, None, read, &mut out, 0);
    out
}

/// `names`: which (name, alias) to take from this file; `None` = all exported.
fn collect(
    file: &std::path::Path,
    names: Option<&[(String, String)]>,
    read: &mut dyn FnMut(&std::path::Path) -> Option<String>,
    out: &mut Vec<(String, Document, String)>,
    depth: usize,
) {
    if depth > 16 {
        return;
    }
    let Some(src) = read(file) else { return };
    let doc = crate::parse(&src);
    for c in doc.components.iter().filter(|c| c.exported) {
        let alias = match names {
            None => Some(c.name.clone()),
            Some(list) => list
                .iter()
                .find(|(n, _)| *n == c.name)
                .map(|(_, a)| a.clone()),
        };
        if let Some(alias) = alias {
            out.push((alias, doc.clone(), c.name.clone()));
        }
    }
    let dir = file.parent().unwrap_or(std::path::Path::new("."));
    for re in &doc.re_exports {
        let wanted: Option<Vec<(String, String)>> = match (names, re.all) {
            (None, true) => None,
            (None, false) => Some(re.names.clone()),
            (Some(list), true) => Some(list.to_vec()),
            (Some(list), false) => Some(
                re.names
                    .iter()
                    .filter_map(|(n, a)| {
                        list.iter()
                            .find(|(ln, _)| ln == a)
                            .map(|(_, la)| (n.clone(), la.clone()))
                    })
                    .collect(),
            ),
        };
        collect(&dir.join(&re.from), wanted.as_deref(), read, out, depth + 1);
    }
}

/// Handlers for every component a main `.slint` file exports, ready to `include!`.
pub fn handlers_for_main(
    main: &std::path::Path,
    read: &mut dyn FnMut(&std::path::Path) -> Option<String>,
) -> String {
    let mut out =
        String::from("// Generated by perox-slint from the .slint files. Don't edit.\n\n");
    for (alias, doc, name) in exported_components(main, read) {
        if let Some(c) = doc.component(&name) {
            let mut c = c.clone();
            c.name = alias; // Slint names the Rust struct after the exported name.
            if let Some(code) = component_handlers(&c) {
                out.push_str(&code);
                out.push('\n');
            }
        }
    }
    out
}

/// For `build.rs`.
#[cfg(feature = "build")]
pub mod build {
    use std::path::{Path, PathBuf};

    /// The main `.slint` file for `path`: the file itself, or for a directory, the `main`
    /// of its `slint-project.json` (else `app.slint`, else its only `.slint` file).
    pub fn main_file(path: &Path) -> PathBuf {
        if path.is_file() {
            if path.file_name().is_some_and(|n| n == "slint-project.json") {
                return main_file(path.parent().unwrap_or(Path::new(".")));
            }
            return path.to_owned();
        }
        if let Ok(json) = std::fs::read_to_string(path.join("slint-project.json"))
            && let Some(main) = json_string_field(&json, "main")
        {
            return path.join(main);
        }
        if path.join("app.slint").exists() {
            return path.join("app.slint");
        }
        let mut slint: Vec<PathBuf> = std::fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "slint"))
            .collect();
        slint.sort();
        slint
            .into_iter()
            .next()
            .unwrap_or_else(|| path.join("app.slint"))
    }

    fn json_string_field(json: &str, key: &str) -> Option<String> {
        let at = json.find(&format!("\"{key}\""))?;
        let rest = json[at + key.len() + 2..]
            .trim_start()
            .strip_prefix(':')?
            .trim_start();
        let rest = rest.strip_prefix('"')?;
        Some(rest[..rest.find('"')?].to_owned())
    }

    /// Compiles the UI with `slint-build` and writes the handlers glue to
    /// `$OUT_DIR/perox_handlers.rs`. `path` is a `.slint` file, or a directory with a
    /// `slint-project.json`. Use with `perox_ui::include_ui!()`.
    pub fn compile(path: impl AsRef<Path>) {
        let path = path.as_ref();
        // The app's style and colour scheme from slint-project.json (PeroxIDE's
        // App Style), for the OS being built for.
        let dir = if path.is_dir() {
            path.to_owned()
        } else {
            path.parent().map(Path::to_path_buf).unwrap_or_default()
        };
        let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
        let mut config = slint_build::CompilerConfiguration::new();
        if let Some(style) = crate::project::settings_for(&dir).style_for(&os) {
            config = config.with_style(style);
        }
        if let Some(p) = crate::project::find(&dir) {
            println!("cargo:rerun-if-changed={}", p.display());
        }
        // ui/translations/<lang>/LC_MESSAGES/<crate>.po, bundled into the app.
        let translations = dir.join(crate::i18n::DIR);
        if translations.is_dir() {
            println!("cargo:rerun-if-changed={}", translations.display());
            config = config.with_bundled_translations(translations);
        }
        match slint_build::compile_with_config(path, config) {
            Ok(()) => {}
            // Each error as cargo's own (`error: <file>:<line>: <message>`), so the IDE
            // lists them in Problems at their lines, and the build fails cleanly (a
            // panic here printed them as one long Rust list).
            Err(slint_build::CompileError::CompileError(errors)) => {
                for e in errors {
                    println!("cargo::error={}", e.replace('\n', " "));
                }
                return;
            }
            Err(e) => {
                println!("cargo::error=Slint couldn't build {}: {e}", path.display());
                return;
            }
        }
        let main = main_file(path);
        let code = super::handlers_for_main(&main, &mut |p| std::fs::read_to_string(p).ok());
        let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR: run from build.rs"));
        std::fs::write(out.join("perox_handlers.rs"), code).expect("write perox_handlers.rs");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_trait_and_connect() {
        let doc = crate::parse(
            "export component MainWindow inherits Window {\n    callback ok-clicked();\n    callback name_edited(text: string);\n    callback compute(int, float) -> int;\n    callback pick(MyStruct);\n}\n",
        );
        let code = handlers(&doc, &["MainWindow"]);
        assert!(
            code.contains("pub trait MainWindowHandlers: 'static {"),
            "{code}"
        );
        assert!(
            code.contains("fn ok_clicked(&mut self, ui: &MainWindow) {  }"),
            "{code}"
        );
        assert!(
            code.contains("fn name_edited(&mut self, ui: &MainWindow, text: slint::SharedString)"),
            "{code}"
        );
        assert!(code.contains("fn compute(&mut self, ui: &MainWindow, arg0: i32, arg1: f32) -> i32 { Default::default() }"), "{code}");
        assert!(code.contains("`pick` isn't routed"), "{code}");
        assert!(code.contains("self.on_ok_clicked(move || {"), "{code}");
        assert!(
            code.contains("self.on_compute(move |arg0, arg1| {"),
            "{code}"
        );
        assert!(code.contains("h.name_edited(&ui, text)"), "{code}");
        assert_eq!(
            component_handlers(&crate::parse("export component A { }").components[0]),
            None
        );
    }

    #[test]
    fn dialogs_get_exec() {
        let doc = crate::parse(
            "import { StandardButton } from \"std-widgets.slint\";\nexport component About inherits Dialog {\n    StandardButton { kind: ok; }\n    StandardButton { kind: StandardButtonKind.cancel; }\n}\n",
        );
        assert_eq!(standard_buttons(&doc.components[0]), ["ok", "cancel"]);
        let code = handlers(&doc, &["About"]);
        assert!(code.contains("impl About {"), "{code}");
        assert!(code.contains("pub fn exec("), "{code}");
        assert!(
            code.contains("self.on_ok_clicked(move || f.finish(perox_ui::DialogResult::Ok));"),
            "{code}"
        );
        assert!(code.contains("perox_ui::DialogResult::Cancel"), "{code}");
        assert!(
            !code.contains("AboutHandlers"),
            "no callbacks, no trait: {code}"
        );
    }

    #[test]
    fn follows_re_exports() {
        use std::collections::HashMap;
        use std::path::{Path, PathBuf};
        let files: HashMap<PathBuf, &str> = [
            ("ui/app.slint", "export { MainWindow } from \"main_window.slint\";\nexport { About as AboutDialog } from \"about.slint\";\nexport component Local inherits Window { callback x(); }\n"),
            ("ui/main_window.slint", "export component MainWindow inherits Window { callback go(); }\nexport component Hidden { callback no(); }\n"),
            ("ui/about.slint", "export component About inherits Dialog { callback closed(); }\n"),
        ]
        .into_iter()
        .map(|(p, s)| (PathBuf::from(p), s))
        .collect();
        let mut read = |p: &Path| files.get(p).map(|s| (*s).to_owned());
        let names: Vec<String> = exported_components(Path::new("ui/app.slint"), &mut read)
            .into_iter()
            .map(|(a, _, _)| a)
            .collect();
        assert_eq!(names, ["Local", "MainWindow", "AboutDialog"]);
        let code = handlers_for_main(Path::new("ui/app.slint"), &mut read);
        assert!(code.contains("pub trait AboutDialogHandlers"), "{code}");
        assert!(code.contains("impl AboutDialog {"), "{code}");
        assert!(!code.contains("Hidden"), "{code}");
    }

    #[test]
    fn a_3d_view_wires_itself() {
        let src = "export component MainWindow inherits Window {\n    in property <image> scene_image;\n    in-out property <length> scene_width;\n    in-out property <length> scene_height;\n    callback scene_resized();\n    callback scene_view3d(int, float, float, float, float);\n    callback go();\n    scene := Image { source: root.scene_image; }\n}\n";
        let doc = crate::parse(src);
        let code = handlers(&doc, &["MainWindow"]);
        assert!(
            code.contains("pub fn scene_view(&self) -> perox_ui::view3d::View3D"),
            "{code}"
        );
        assert!(code.contains("let _ = self.scene_view();"), "{code}");
        assert!(code.contains("fn go(&mut self"), "{code}");
        assert!(!code.contains("fn scene_view3d(&mut self"), "{code}");
        assert!(!code.contains("fn scene_resized(&mut self"), "{code}");
    }
}
