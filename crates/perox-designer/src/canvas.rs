//! The Canvas palette item: an `Image` that shows what the Rust code draws (with
//! `perox_ui::canvas`), for plots, charts, games, anything a layout of widgets can't.
//!
//! Dropping one named `plot` adds, besides the element:
//!
//! ```slint
//! in property <image> plot_image;             // what the code draws
//! out property <length> plot_width: plot.width;
//! out property <length> plot_height: plot.height;
//! callback plot_resized();                    // draw again at the new size
//! plot := Image {
//!     source: root.plot_image;
//!     image-fit: fill;
//!     changed width => { root.plot_resized(); }
//!     changed height => { root.plot_resized(); }
//! }
//! ```

use perox_slint::edit;

/// After the `Image` named `id` was added to `comp`: its declarations and wiring.
pub fn wire(src: &str, comp: &str, id: &str) -> Result<String, edit::EditError> {
    // Each step edits the text the one before made.
    fn step(
        work: &mut String,
        f: impl FnOnce(&str) -> Result<Vec<edit::TextEdit>, edit::EditError>,
    ) -> Result<(), edit::EditError> {
        let e = f(work)?;
        *work = edit::apply(work, &e);
        Ok(())
    }
    let mut work = src.to_owned();
    // Inside a `for` or `if` (a page shown only sometimes) the root can't reach the
    // canvas by id: the canvas reports its size itself, as it changes.
    let doc = perox_slint::parse(src);
    let hidden = doc.component(comp).is_some_and(|c| {
        c.find(id).is_some_and(|path| {
            (1..=path.len()).any(|n| c.at(&path[..n]).is_some_and(|e| e.header.is_some()))
        })
    });
    step(&mut work, |w| {
        edit::declare_property(w, comp, "in", &format!("{id}_image"), "image", None)
    })?;
    for side in ["width", "height"] {
        step(&mut work, |w| {
            if hidden {
                edit::declare_property(w, comp, "in-out", &format!("{id}_{side}"), "length", None)
            } else {
                edit::declare_property(
                    w,
                    comp,
                    "out",
                    &format!("{id}_{side}"),
                    "length",
                    Some(&format!("{id}.{side}")),
                )
            }
        })?;
    }
    step(&mut work, |w| {
        edit::add_callback(w, comp, &format!("{id}_resized"), &[])
    })?;
    let path = perox_slint::parse(&work)
        .component(comp)
        .and_then(|c| c.find(id))
        .ok_or(edit::EditError::NoSuchElement)?;
    step(&mut work, |w| {
        edit::set_property(w, comp, &path, "source", &format!("root.{id}_image"))
    })?;
    for side in ["width", "height"] {
        step(&mut work, |w| {
            edit::set_handler(
                w,
                comp,
                &path,
                &format!("changed {side}"),
                &[],
                &if hidden {
                    format!(
                        "root.{id}_width = self.width; root.{id}_height = self.height; root.{id}_resized();"
                    )
                } else {
                    format!("root.{id}_resized();")
                },
            )
        })?;
    }
    // Made already at its size (as when its page is shown), it never changes size:
    // report the size when it's made, too.
    if hidden {
        step(&mut work, |w| {
            edit::set_handler(
                w,
                comp,
                &path,
                "init",
                &[],
                &format!(
                    "root.{id}_width = self.width; root.{id}_height = self.height; root.{id}_resized();"
                ),
            )
        })?;
    }
    Ok(work)
}

/// Wires an `Image` named `id` as a 3D View (`perox_ui::view3d`): a Canvas, plus a pinch
/// handler and a TouchArea inside it that pass the pointer to `root.<id>_view3d(kind, x,
/// y, a, b)`. The generated `<id>_view()` hands those to the view, which turns, slides
/// and zooms by itself.
pub fn wire_view3d(src: &str, comp: &str, id: &str) -> Result<String, edit::EditError> {
    let mut work = wire(src, comp, id)?;
    let cb = format!("{id}_view3d");
    let e = edit::add_callback(
        &work,
        comp,
        &cb,
        &[
            (Some("kind"), "int"),
            (Some("x"), "float"),
            (Some("y"), "float"),
            (Some("a"), "float"),
            (Some("b"), "float"),
        ],
    )?;
    work = edit::apply(&work, &e);
    let path = |w: &str| {
        perox_slint::parse(w)
            .component(comp)
            .and_then(|c| c.find(id))
            .ok_or(edit::EditError::NoSuchElement)
    };
    let image = path(&work)?;
    let e = edit::add_element(
        &work,
        comp,
        &image,
        0,
        "ScaleRotateGestureHandler",
        None,
        &[],
    )?;
    work = edit::apply(&work, &e);
    let mut gesture = image.clone();
    gesture.push(0);
    let e = edit::add_element(&work, comp, &gesture, 0, "TouchArea", None, &[])?;
    work = edit::apply(&work, &e);
    let mut touch = gesture.clone();
    touch.push(0);
    let call = |kind: &str, x: &str, y: &str, a: &str, b: &str| {
        format!("root.{cb}({kind}, {x}, {y}, {a}, {b});")
    };
    let (mx, my) = ("self.mouse-x / 1px", "self.mouse-y / 1px");
    let (cx, cy) = ("self.center.x / 1px", "self.center.y / 1px");
    let handlers: Vec<(&[usize], &str, Vec<&str>, String)> = vec![
        (
            &gesture,
            "started",
            vec![],
            call("5", cx, cy, "self.scale", "self.rotation / 1deg"),
        ),
        (
            &gesture,
            "updated",
            vec![],
            call("6", cx, cy, "self.scale", "self.rotation / 1deg"),
        ),
        (
            &gesture,
            "ended",
            vec![],
            call("7", cx, cy, "self.scale", "0"),
        ),
        (&gesture, "cancelled", vec![], call("7", cx, cy, "1", "0")),
        (
            &touch,
            "pointer-event",
            vec!["event"],
            format!(
                "if event.kind == PointerEventKind.down {{ {} }} else if event.kind == PointerEventKind.up || event.kind == PointerEventKind.cancel {{ {} }}",
                call(
                    "0",
                    mx,
                    my,
                    "event.button == PointerEventButton.left ? 0 : (event.button == PointerEventButton.right ? 1 : 2)",
                    "(event.modifiers.shift ? 1 : 0) + (event.modifiers.control ? 2 : 0) + (event.modifiers.alt ? 4 : 0) + (event.modifiers.meta ? 8 : 0)"
                ),
                call("2", mx, my, "0", "0")
            ),
        ),
        (&touch, "moved", vec![], call("1", mx, my, "0", "0")),
        (
            &touch,
            "double-clicked",
            vec![],
            call("4", mx, my, "0", "0"),
        ),
        (
            &touch,
            "scroll-event",
            vec!["event"],
            format!(
                "{} return accept;",
                call("3", mx, my, "event.delta-x / 1px", "event.delta-y / 1px")
            ),
        ),
    ];
    for (at, event, params, body) in handlers {
        let e = edit::set_handler(&work, comp, at, event, &params, &body)?;
        work = edit::apply(&work, &e);
    }
    Ok(work)
}

/// Removes the element at `path` (and its children), and the window's wiring for any
/// Canvas or 3D View among them (`<id>_image`, `_width`, `_height`, `_resized`,
/// `_view3d`), which would otherwise point at nothing.
pub fn remove(src: &str, comp: &str, path: &[usize]) -> Result<String, edit::EditError> {
    let doc = perox_slint::parse(src);
    let c = doc.component(comp).ok_or(edit::EditError::NoSuchElement)?;
    let mut ids = Vec::new();
    if let Some(el) = c.at(path) {
        el.walk(&mut Vec::new(), &mut |e, _| ids.extend(e.id.clone()));
    }
    let mut work = edit::apply(src, &edit::remove_element(src, comp, path)?);
    for id in ids {
        let wired = |w: &str| {
            perox_slint::parse(w).component(comp).is_some_and(|c| {
                c.properties
                    .iter()
                    .any(|p| p.name == format!("{id}_image") || p.name == format!("{id}-image"))
            })
        };
        if !wired(&work) {
            continue;
        }
        for p in ["image", "width", "height"] {
            let e = edit::remove_property_decl(&work, comp, &format!("{id}_{p}"))?;
            work = edit::apply(&work, &e);
        }
        for cb in ["resized", "view3d"] {
            let name = format!("{id}_{cb}");
            let has = perox_slint::parse(&work)
                .component(comp)
                .is_some_and(|c| c.callback(&name).is_some());
            if has {
                let e = edit::remove_callback(&work, comp, &name)?;
                work = edit::apply(&work, &e);
            }
        }
    }
    Ok(edit::prune_std_imports(&work))
}

/// Names (or renames) the element at `path`. A Canvas or 3D View takes its wiring with
/// it: the window's `<old>_image`, `_width`, `_height`, `_resized` and `_view3d`, and
/// every use of them, become `<new>_…`, so the code it generates (`<new>_view()`)
/// follows the name you see. References to the element itself (`old.width`) in the
/// component are renamed too.
pub fn rename(
    src: &str,
    comp: &str,
    path: &[usize],
    id: Option<&str>,
) -> Result<String, edit::EditError> {
    let doc = perox_slint::parse(src);
    let c = doc.component(comp).ok_or(edit::EditError::NoSuchElement)?;
    let old = c.at(path).and_then(|e| e.id.clone());
    let span = c.span.clone();
    let work = edit::apply(src, &edit::set_id(src, comp, path, id)?);
    let (Some(old), Some(new)) = (old, id) else {
        return Ok(work);
    };
    if old == new {
        return Ok(work);
    }
    // The component's text moved by the id's change in length (the id is inside it).
    let end = (span.end as isize + work.len() as isize - src.len() as isize) as usize;
    let body = &work[span.start..end];
    let renamed = rename_tokens(body, &old, new);
    Ok(format!(
        "{}{}{}",
        &work[..span.start],
        renamed,
        &work[end..]
    ))
}

/// `old_image` → `new_image` (and `_width`, `_height`, `_resized`, `_view3d`, with `-`
/// too), and `old.` → `new.`: whole names only, outside strings and comments.
fn rename_tokens(text: &str, old: &str, new: &str) -> String {
    const WIRING: [&str; 5] = ["image", "width", "height", "resized", "view3d"];
    let is_name = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    let mut out = String::with_capacity(text.len());
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '"' {
            // A string, as written (escapes included).
            out.push(c);
            let mut escaped = false;
            for (_, d) in chars.by_ref() {
                out.push(d);
                if escaped {
                    escaped = false;
                } else if d == '\\' {
                    escaped = true;
                } else if d == '"' {
                    break;
                }
            }
        } else if c == '/' && text[i..].starts_with("//") {
            // A line comment, as written.
            out.push(c);
            for (_, d) in chars.by_ref() {
                out.push(d);
                if d == '\n' {
                    break;
                }
            }
        } else if c == '/' && text[i..].starts_with("/*") {
            // A block comment, as written.
            out.push(c);
            if let Some((_, star)) = chars.next() {
                out.push(star);
            }
            let mut prev = ' ';
            for (_, d) in chars.by_ref() {
                out.push(d);
                if prev == '*' && d == '/' {
                    break;
                }
                prev = d;
            }
        } else if is_name(c) && !(c.is_ascii_digit() || c == '-') {
            let mut end = i + c.len_utf8();
            while let Some(&(j, d)) = chars.peek() {
                if !is_name(d) {
                    break;
                }
                end = j + d.len_utf8();
                chars.next();
            }
            let word = &text[i..end];
            let next = text[end..].chars().next();
            let wiring = WIRING.iter().find_map(|w| {
                (word == format!("{old}_{w}") || word == format!("{old}-{w}"))
                    .then(|| format!("{new}_{w}"))
            });
            match wiring {
                Some(w) => out.push_str(&w),
                None if word == old && next == Some('.') => out.push_str(new),
                None => out.push_str(word),
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renaming_a_3d_view_takes_its_wiring() {
        let src = "export component Main inherits Window {\n    in property <string> note: \"viewport_image stays in strings\";\n    VerticalBox {\n        viewport := Image { image-fit: fill; }\n        Text { text: viewport.width / 1px > 100 ? \"wide\" : \"narrow\"; } // viewport_width\n    }\n}\n";
        let wired = wire_view3d(src, "Main", "viewport").unwrap();
        let path = perox_slint::parse(&wired)
            .component("Main")
            .unwrap()
            .find("viewport")
            .unwrap();
        let out = rename(&wired, "Main", &path, Some("surface")).unwrap();
        let doc = perox_slint::parse(&out);
        assert!(doc.errors.is_empty(), "{out}");
        let c = doc.component("Main").unwrap();
        // The build sees a 3D View named surface: `surface_view()` is generated.
        assert_eq!(perox_slint::codegen::view3d_names(c), ["surface"], "{out}");
        assert!(out.contains("surface := Image"), "{out}");
        assert!(out.contains("root.surface_view3d(0,"), "{out}");
        assert!(out.contains("text: surface.width / 1px"), "{out}");
        // Strings and comments are left as written.
        assert!(out.contains("\"viewport_image stays in strings\""), "{out}");
        assert!(out.contains("// viewport_width\n"), "{out}");
        assert!(
            !out.replace("\"viewport_image stays in strings\"", "")
                .replace("// viewport_width", "")
                .contains("viewport"),
            "{out}"
        );
    }

    #[test]
    fn removing_a_3d_view_takes_its_wiring() {
        let src = "export component Main inherits Window {\n    VerticalBox {\n        box := Rectangle {\n            viewport := Image { }\n        }\n        Text { text: \"hi\"; }\n    }\n}\n";
        let wired = wire_view3d(src, "Main", "viewport").unwrap();
        let path = perox_slint::parse(&wired)
            .component("Main")
            .unwrap()
            .find("box")
            .unwrap();
        let out = remove(&wired, "Main", &path).unwrap();
        assert!(!out.contains("viewport"), "{out}");
        assert!(perox_slint::parse(&out).errors.is_empty(), "{out}");
    }

    #[test]
    fn a_3d_view_is_wired() {
        let src = "export component Main inherits Window {\n    VerticalBox {\n        viewport := Image { image-fit: fill; }\n    }\n}\n";
        let out = wire_view3d(src, "Main", "viewport").unwrap();
        let doc = perox_slint::parse(&out);
        assert!(doc.errors.is_empty(), "{out}\n{:?}", doc.errors);
        assert!(
            out.contains(
                "callback viewport_view3d(kind: int, x: float, y: float, a: float, b: float);"
            ),
            "{out}"
        );
        assert!(out.contains("ScaleRotateGestureHandler"), "{out}");
        assert!(out.contains("root.viewport_view3d(3,"), "{out}");
        let c = doc.component("Main").unwrap();
        assert!(perox_slint::codegen::view3d_names(c) == vec!["viewport".to_owned()]);
    }

    #[test]
    fn a_canvas_on_a_page_reports_its_size() {
        let src = "export component Main inherits Window {\n    in property <int> page;\n    VerticalBox {\n        if root.page == 1 : VerticalBox {\n            plot := Image { }\n        }\n    }\n}\n";
        let out = wire(src, "Main", "plot").unwrap();
        assert!(!out.contains("plot.width"), "{out}");
        assert!(out.contains("in-out property <length> plot_width"), "{out}");
        assert!(out.contains("root.plot_width = self.width;"), "{out}");
        assert!(out.contains("init => {"), "{out}");
        assert!(perox_slint::parse(&out).errors.is_empty());
    }

    #[test]
    fn a_canvas_is_wired_for_drawing() {
        let src = "export component Main inherits Window {\n    VerticalBox {\n        plot := Image { image-fit: fill; }\n    }\n}\n";
        let out = wire(src, "Main", "plot").unwrap();
        let doc = perox_slint::parse(&out);
        assert!(doc.errors.is_empty(), "{out}\n{:?}", doc.errors);
        assert!(out.contains("in property <image> plot_image;"), "{out}");
        assert!(out.contains("out property <length> plot_width: plot.width;"));
        assert!(out.contains("callback plot_resized();"));
        assert!(out.contains("source: root.plot_image;"));
        assert!(out.contains("changed height => { root.plot_resized(); }"));
    }
}
