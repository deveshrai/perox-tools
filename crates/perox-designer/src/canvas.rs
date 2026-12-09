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

/// What a rename changed: the new source, and the window's declarations renamed with
/// the element (Slint names), for the code-behind to follow.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Renamed {
    pub text: String,
    /// `(old, new)`: callbacks the element's events call (`button1_clicked`).
    pub callbacks: Vec<(String, String)>,
    /// `(old, new)`: properties tied to it (`line_edit1_text <=> line_edit1.text`, a
    /// Canvas's or 3D View's `_image`, `_width`, `_height`).
    pub properties: Vec<(String, String)>,
}

/// Names (or renames) the element at `path`, and what still carries its old name: the
/// callbacks its events call and the properties bound to it, named `<old>_…` (as
/// double-clicking and **Use from code** name them), and a Canvas's or 3D View's wiring.
/// Their uses in the component follow, and so do references to the element itself
/// (`old.width`). A name you chose (not `<old>_…`), or one that's taken, stays.
pub fn rename(
    src: &str,
    comp: &str,
    path: &[usize],
    id: Option<&str>,
) -> Result<Renamed, edit::EditError> {
    let doc = perox_slint::parse(src);
    let c = doc.component(comp).ok_or(edit::EditError::NoSuchElement)?;
    let el = c.at(path).ok_or(edit::EditError::NoSuchElement)?;
    let old = el.id.clone();
    let span = c.span.clone();
    let work = edit::apply(src, &edit::set_id(src, comp, path, id)?);
    let (Some(old), Some(new)) = (old, id) else {
        return Ok(Renamed {
            text: work,
            ..Default::default()
        });
    };
    if old == new {
        return Ok(Renamed {
            text: work,
            ..Default::default()
        });
    }
    let norm = |n: &str| n.replace('-', "_");
    // `<old>_rest` → `<new>_rest`.
    let follow = |name: &str| -> Option<String> {
        let n = norm(name);
        let rest = n.strip_prefix(&format!("{}_", norm(&old)))?;
        Some(format!("{}_{rest}", norm(new)))
    };
    let declared = |n: &str| {
        c.callbacks.iter().any(|cb| norm(&cb.name) == norm(n))
            || c.properties.iter().any(|p| norm(&p.name) == norm(n))
    };
    let mut callbacks = Vec::new();
    let mut properties = Vec::new();
    // The callbacks its events call: `root.<name>(`.
    let mut called = Vec::new();
    for h in &el.handlers {
        let mut rest = h.body.as_str();
        while let Some(i) = rest.find("root.") {
            rest = &rest[i + 5..];
            let name: String = rest
                .chars()
                .take_while(|ch| ch.is_alphanumeric() || *ch == '_' || *ch == '-')
                .collect();
            called.push(name);
        }
    }
    for cb in &c.callbacks {
        let wiring = ["resized", "view3d"]
            .iter()
            .any(|w| norm(&cb.name) == format!("{}_{w}", norm(&old)));
        if (wiring || called.iter().any(|n| norm(n) == norm(&cb.name)))
            && let Some(to) = follow(&cb.name)
            && !declared(&to)
        {
            callbacks.push((cb.name.clone(), to));
        }
    }
    for p in &c.properties {
        let bound = p
            .alias
            .as_deref()
            .is_some_and(|a| a.starts_with(&format!("{old}.")));
        let wiring = ["image", "width", "height"]
            .iter()
            .any(|w| norm(&p.name) == format!("{}_{w}", norm(&old)));
        if (bound || wiring)
            && let Some(to) = follow(&p.name)
            && !declared(&to)
        {
            properties.push((p.name.clone(), to));
        }
    }
    let names: Vec<(String, String)> = callbacks.iter().chain(&properties).cloned().collect();
    // The component's text moved by the id's change in length (the id is inside it).
    let end = (span.end as isize + work.len() as isize - src.len() as isize) as usize;
    let body = &work[span.start..end];
    let renamed = rename_tokens(body, &old, new, &names);
    Ok(Renamed {
        text: format!("{}{}{}", &work[..span.start], renamed, &work[end..]),
        callbacks,
        properties,
    })
}

/// The names in `names` (either spelling, `-` or `_`) become their new ones, and `old.`
/// becomes `new.`: whole names only, outside strings and comments.
fn rename_tokens(text: &str, old: &str, new: &str, names: &[(String, String)]) -> String {
    let norm = |n: &str| n.replace('-', "_");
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
            match names.iter().find(|(o, _)| norm(o) == norm(word)) {
                Some((_, to)) => out.push_str(to),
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
    fn renaming_takes_the_names_that_carry_the_old_one() {
        let src = "export component Main inherits Window {\n    callback button1_clicked();\n    callback save();\n    callback ok_clicked();\n    in-out property <string> button1_text <=> button1.text;\n    in-out property <string> button1_total;\n    VerticalBox {\n        button1 := Button { text: \"Go\"; clicked => { root.button1_clicked(); root.save(); } }\n        Text { text: root.button1_text; }\n    }\n}\n";
        let path = perox_slint::parse(src)
            .component("Main")
            .unwrap()
            .find("button1")
            .unwrap();
        let r = rename(src, "Main", &path, Some("go")).unwrap();
        assert!(perox_slint::parse(&r.text).errors.is_empty(), "{}", r.text);
        // Its event's callback and its bound property follow it.
        assert_eq!(
            r.callbacks,
            [("button1_clicked".to_string(), "go_clicked".to_string())]
        );
        assert_eq!(
            r.properties,
            [("button1_text".to_string(), "go_text".to_string())]
        );
        assert!(r.text.contains("callback go_clicked();"), "{}", r.text);
        assert!(
            r.text.contains(
                "go := Button { text: \"Go\"; clicked => { root.go_clicked(); root.save(); } }"
            ),
            "{}",
            r.text
        );
        assert!(
            r.text
                .contains("in-out property <string> go_text <=> go.text;"),
            "{}",
            r.text
        );
        assert!(r.text.contains("text: root.go_text;"), "{}", r.text);
        // A name you chose (`save`), and one not tied to it (`button1_total`), stay.
        assert!(
            r.text.contains("callback save();") && r.text.contains("button1_total"),
            "{}",
            r.text
        );
        // A name that's taken stays as it was.
        let r = rename(src, "Main", &path, Some("ok")).unwrap();
        assert!(r.callbacks.is_empty(), "{:?}", r.callbacks);
        assert!(r.text.contains("root.button1_clicked()"), "{}", r.text);
    }

    #[test]
    fn renaming_a_3d_view_takes_its_wiring() {
        let src = "export component Main inherits Window {\n    in property <string> note: \"viewport_image stays in strings\";\n    VerticalBox {\n        viewport := Image { image-fit: fill; }\n        Text { text: viewport.width / 1px > 100 ? \"wide\" : \"narrow\"; } // viewport_width\n    }\n}\n";
        let wired = wire_view3d(src, "Main", "viewport").unwrap();
        let path = perox_slint::parse(&wired)
            .component("Main")
            .unwrap()
            .find("viewport")
            .unwrap();
        let out = rename(&wired, "Main", &path, Some("surface")).unwrap().text;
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
