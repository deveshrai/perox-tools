//! Prints a .slint file's components as JSON: what the usability suite
//! (`tests/usability`) rebuilds by hand in the designer, and compares with the result.
//!
//! `slintdump <file.slint>`
//!
//! Lines are 1-based. Besides the tree: each element's brace lines (where code typed by
//! hand goes), its statements the designer doesn't model (`others`), each handler's and
//! property's whole text, and the file's text outside imports and components
//! (`top_level`: structs, globals, enums), which the suite types as code.
use serde_json::{Value as J, json};

/// 1-based line of a byte offset.
fn line(src: &str, at: usize) -> usize {
    src[..at.min(src.len())].matches('\n').count() + 1
}

fn element(src: &str, e: &perox_slint::Element) -> J {
    json!({
        "kind": e.kind,
        "id": e.id,
        "header": e.header,
        "line": line(src, e.span.start),
        "open_line": line(src, e.open),
        "close_line": line(src, e.close),
        "props": e.props.iter().map(|p| json!([p.name, src[p.value_span.clone()].trim()])).collect::<Vec<_>>(),
        "prop_sources": e.props.iter().map(|p| src[p.span.clone()].trim()).collect::<Vec<_>>(),
        "handlers": e.handlers.iter().map(|h| json!({
            "event": h.event,
            "params": h.params,
            "body": h.body.trim(),
            "source": src[h.span.clone()].trim(),
        })).collect::<Vec<_>>(),
        "others": e.others.iter().map(|r| src[r.clone()].trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>(),
        "children": e.children.iter().map(|c| element(src, c)).collect::<Vec<_>>(),
    })
}

/// The file's text outside its imports, re-exports and components, in pieces (comments
/// dropped): structs, globals and enums.
fn top_level(src: &str, doc: &perox_slint::Document) -> Vec<String> {
    let mut taken: Vec<std::ops::Range<usize>> = doc
        .imports
        .iter()
        .map(|i| i.span.clone())
        .chain(doc.components.iter().map(|c| c.span.clone()))
        .collect();
    taken.sort_by_key(|r| r.start);
    let mut pieces = Vec::new();
    let mut at = 0;
    for r in taken.iter().chain(std::iter::once(&(src.len()..src.len()))) {
        if r.start > at {
            let text: String = src[at..r.start]
                .lines()
                // Comments, and re-exports (`export { A } from "a.slint";`, one line).
                .filter(|l| {
                    let t = l.trim_start();
                    !t.starts_with("//")
                        && !(t.starts_with("export {") && t.contains(" from "))
                        && !t.starts_with("export *")
                })
                .collect::<Vec<_>>()
                .join("\n");
            if !text.trim().is_empty() {
                pieces.push(text.trim().to_owned());
            }
        }
        at = at.max(r.end);
    }
    pieces
}

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: slintdump <file.slint>");
        std::process::exit(2);
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{path}: {e}");
            std::process::exit(1);
        }
    };
    let doc = perox_slint::parse(&src);
    let comps: Vec<J> = doc
        .components
        .iter()
        .map(|c| {
            json!({
                "name": c.name,
                "exported": c.exported,
                "line": line(&src, c.span.start),
                "end_line": line(&src, c.span.end.saturating_sub(1)),
                "properties": c.properties.iter().map(|p| json!({"name": p.name, "ty": p.ty, "visibility": p.visibility, "alias": p.alias, "source": src[p.span.clone()].trim()})).collect::<Vec<_>>(),
                "callbacks": c.callbacks.iter().map(|cb| json!({"name": cb.name, "source": src[cb.span.clone()].trim()})).collect::<Vec<_>>(),
                "root": element(&src, &c.root),
            })
        })
        .collect();
    let out = json!({
        "imports": doc.imports.iter().map(|i| json!({"names": i.names, "from": i.from, "source": src[i.span.clone()].trim()})).collect::<Vec<_>>(),
        "components": comps,
        "top_level": top_level(&src, &doc),
        "lines": src.lines().count(),
        "errors": doc.errors.len(),
    });
    println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
}
