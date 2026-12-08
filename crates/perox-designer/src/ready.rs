//! Ready-made responsive pieces in the palette (Responsive): navigation that is a sidebar
//! on a wide window and a tab bar or menu on a narrow one, and a list with its details
//! side by side that stack on a phone.
//!
//! The navigation is a part: its file is copied into the project (`parts/adaptive_nav.slint`
//! next to the form) the first time it's used, then it's the project's own to change. A
//! list with details can't be one: a Slint component has one place for what's put inside
//! it, and this needs two. So it's written into the form as elements shown by size
//! (`if !root.compact || …`), which the designer edits like any others.

use std::path::Path;

use perox_slint::edit;

use crate::{free, responsive, unique_id};

/// The palette name of the navigation (also its component's name).
pub const NAV: &str = "AdaptiveNav";
/// The palette name of the list with details.
pub const MASTER_DETAIL: &str = "ListAndDetails";

/// The navigation's file, as written into a project.
pub const NAV_SOURCE: &str = include_str!("../ready/adaptive_nav.slint");
/// Where it goes, relative to the form's folder (and what the form imports).
pub const NAV_FILE: &str = "parts/adaptive_nav.slint";
/// Where it is in a new app made from the Responsive App template.
pub const NAV_PATH: &str = "ui/parts/adaptive_nav.slint";

pub fn is_ready(kind: &str) -> bool {
    kind == NAV || kind == MASTER_DETAIL
}

/// Copies the navigation's file into the project, unless it's there already (then it's
/// left alone: it may have been changed). Returns what the form imports it from.
pub fn install_nav(form_dir: &Path) -> std::io::Result<&'static str> {
    let file = form_dir.join(NAV_FILE);
    if !file.exists() {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&file, NAV_SOURCE)?;
    }
    Ok(NAV_FILE)
}

/// The navigation's starting properties: the form's size and, in a window, the room
/// the system takes at the edges.
pub fn nav_props(bp: Option<&responsive::Breakpoint>, window: bool) -> Vec<(String, String)> {
    let mut out = vec![("pages".to_owned(), "[\"Home\", \"Settings\"]".to_owned())];
    if let Some(bp) = bp {
        out.push(("compact".into(), bp.cond()));
    }
    if window {
        out.push(("inset-top".into(), "root.safe-area-insets.top".into()));
        out.push(("inset-bottom".into(), "root.safe-area-insets.bottom".into()));
    }
    out
}

/// The pages a new navigation `id` starts with, one per name in [`nav_props`].
pub fn nav_pages(id: &str) -> String {
    format!(
        "if {id}.current == 0 : home := VerticalLayout {{\n\tpadding: 16px;\n\tText {{ text: \"Home\"; font-size: 20px; }}\n}}\nif {id}.current == 1 : settings := VerticalLayout {{\n\tpadding: 16px;\n\tText {{ text: \"Settings\"; font-size: 20px; }}\n}}"
    )
}

/// A list beside its details (wide); on a narrow window one at a time, with Back.
/// `open` is the root property that says the details are showing there.
pub fn master_detail(bp: &responsive::Breakpoint, open: &str) -> String {
    let c = bp.cond();
    format!(
        "HorizontalLayout {{
\tif !{c} || !root.{open} : list := VerticalLayout {{
\t\tmax-width: {c} ? 100000px : 320px;
\t\tpadding: 12px;
\t\tspacing: 8px;
\t\talignment: start;
\t\tText {{ text: \"Items\"; font-size: 18px; }}
\t\tButton {{
\t\t\ttext: \"Open an item\";
\t\t\tclicked => {{ root.{open} = true; }}
\t\t}}
\t}}
\tif !{c} || root.{open} : details := VerticalLayout {{
\t\tpadding: 12px;
\t\tspacing: 8px;
\t\talignment: start;
\t\tif {c} : back := Button {{
\t\t\ttext: \"Back\";
\t\t\tclicked => {{ root.{open} = false; }}
\t\t}}
\t\tText {{ text: \"Details\"; font-size: 18px; }}
\t}}
}}"
    )
}

/// Adds ready-made `kind` to component `comp` of `src` (a form in `form_dir`, with
/// breakpoint `bp`) as child `index` of `parent`: the new source and the new element's
/// path, or what went wrong.
pub fn add(
    src: &str,
    comp: &str,
    parent: &[usize],
    index: usize,
    kind: &str,
    form_dir: &Path,
    bp: Option<&responsive::Breakpoint>,
) -> Result<(String, Vec<usize>), String> {
    let doc = perox_slint::parse(src);
    let c = doc
        .component(comp)
        .ok_or_else(|| format!("No component {comp}"))?;
    let count = c.at(parent).ok_or("No such parent")?.children.len();
    let mut path = parent.to_vec();
    path.push(index.min(count));
    let mut work = src.to_owned();
    let e = |e: perox_slint::edit::EditError| e.to_string();
    if kind == NAV {
        if form_dir.as_os_str().is_empty() {
            return Err("Save the form first: the navigation is a file next to it".into());
        }
        let from = install_nav(form_dir).map_err(|e| format!("Couldn't write {NAV_FILE}: {e}"))?;
        let id = match c.find("nav") {
            None => "nav".to_owned(),
            Some(_) => unique_id(c, "nav"),
        };
        let props = nav_props(bp, c.is_window());
        free::step(
            &mut work,
            edit::add_element(src, comp, parent, index, NAV, Some(&id), &props),
        )
        .map_err(e)?;
        let pages = edit::insert_source(&work, comp, &path, 0, &nav_pages(&id));
        free::step(&mut work, pages).map_err(e)?;
        let imp = edit::ensure_import(&work, NAV, from);
        return Ok((edit::apply(&work, &imp), path));
    }
    if kind != MASTER_DETAIL {
        return Err(format!("{kind} isn't a ready-made piece"));
    }
    // It's shown by size: a form without sizes gets them.
    let bp = match bp {
        Some(bp) => bp.clone(),
        None => {
            let value = responsive::declaration_value(responsive::DEFAULT_BELOW);
            let d =
                edit::declare_property(&work, comp, "out", responsive::PROP, "bool", Some(&value));
            free::step(&mut work, d).map_err(e)?;
            responsive::Breakpoint {
                prop: responsive::PROP.into(),
                below: Some(responsive::DEFAULT_BELOW),
            }
        }
    };
    let open = (1..)
        .map(|n| match n {
            1 => "show-details".to_owned(),
            n => format!("show-details-{n}"),
        })
        .find(|n| c.property(n).is_none())
        .unwrap_or_default();
    let d = edit::declare_property(&work, comp, "in-out", &open, "bool", None);
    free::step(&mut work, d).map_err(e)?;
    let block = master_detail(&bp, &open);
    let i = edit::insert_source(&work, comp, parent, index, &block);
    free::step(&mut work, i).map_err(e)?;
    free::import(&mut work, "Button");
    Ok((work, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compiles(src: &str) {
        let r = spin_on::spin_on(
            slint_interpreter::Compiler::default()
                .build_from_source(src.into(), "/p/ui/main.slint".into()),
        );
        let errors: Vec<_> = r
            .diagnostics()
            .filter(|d| d.level() == slint_interpreter::DiagnosticLevel::Error)
            .map(|d| d.to_string())
            .collect();
        assert!(errors.is_empty(), "{errors:#?}\n{src}");
    }

    #[test]
    #[should_panic]
    fn the_check_sees_errors() {
        compiles("export component W { Nope { } }");
    }

    #[test]
    fn the_navigation_compiles() {
        compiles(NAV_SOURCE);
    }

    #[test]
    fn a_form_with_both_compiles() {
        let bp = responsive::Breakpoint {
            prop: "compact".into(),
            below: Some(720.0),
        };
        let nav = NAV_SOURCE.replace("export component AdaptiveNav", "component AdaptiveNav");
        let props: String = nav_props(Some(&bp), true)
            .iter()
            .map(|(k, v)| format!("{k}: {v}; "))
            .collect();
        let src = format!(
            "import {{ Button }} from \"std-widgets.slint\";\n{nav}\nexport component W inherits Window {{\n    out property <bool> compact: self.width < 720px;\n    in-out property <bool> show-details;\n    nav := AdaptiveNav {{ {props}\n{}\n{}\n    }}\n}}\n",
            nav_pages("nav").replace('\t', "    "),
            master_detail(&bp, "show-details").replace('\t', "    "),
        );
        compiles(&src);
    }

    #[test]
    fn installing_keeps_a_changed_file() {
        let dir = std::env::temp_dir().join(format!("perox-ready-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(install_nav(&dir).unwrap(), NAV_FILE);
        assert_eq!(
            std::fs::read_to_string(dir.join(NAV_FILE)).unwrap(),
            NAV_SOURCE
        );
        std::fs::write(dir.join(NAV_FILE), "// mine").unwrap();
        install_nav(&dir).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join(NAV_FILE)).unwrap(),
            "// mine"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
