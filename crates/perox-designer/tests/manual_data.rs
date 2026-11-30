//! The manual's element reference (docs/manual/data/elements.json) is made from the
//! designer's catalog. This test fails when it's out of date; refresh it with
//! `PEROX_UPDATE_DOCS=1 cargo test -p perox-designer --test manual_data`.

use perox_designer::catalog::{self, Group, Kind, PropKind, PropSpec};
use perox_slint::codegen::{rust_name, rust_type};
use serde_json::{Value, json};

fn prop(p: &PropSpec) -> Value {
    let (ty, choices): (&str, &[&str]) = match p.kind {
        PropKind::Text => ("string", &[]),
        PropKind::Length => ("length", &[]),
        PropKind::Int => ("int", &[]),
        PropKind::Float => ("float", &[]),
        PropKind::Bool => ("bool", &[]),
        PropKind::Color => ("brush", &[]),
        PropKind::Items => ("[string]", &[]),
        PropKind::Choice(c) => ("enum", c),
        PropKind::Source => ("expression", &[]),
        PropKind::Data(t) => (t, &[]),
        PropKind::Duration => ("duration", &[]),
        PropKind::Keys => ("keys", &[]),
        PropKind::Image => ("image", &[]),
        PropKind::Font => ("string", &[]),
    };
    json!({
        "name": p.name,
        "type": ty,
        "enum": catalog::enum_type(&p.name),
        "choices": choices,
        "help": p.help,
        "rust": catalog::slint_type(p).and_then(rust_type),
    })
}

fn kind(k: &Kind) -> Value {
    let group = match k.group {
        Group::Layout => "layout",
        Group::Container => "container",
        Group::Widget => "widget",
        Group::Menu => "menu",
        Group::NonVisual => "non-visual",
    };
    let (element, id) = catalog::template(k.name).unwrap_or((k.name, ""));
    let events: Vec<Value> = k
        .events
        .iter()
        .map(|e| {
            json!({
                "name": e.name,
                "params": e.params.iter().map(|(n, t)| json!({
                    "name": n, "type": t, "rust": rust_type(t), "rust_name": rust_name(n),
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "name": k.name,
        "element": element,
        "template_id": id,
        "group": group,
        "import": k.std.then_some(catalog::STD_WIDGETS),
        "props": k.props.iter().map(prop).collect::<Vec<_>>(),
        "events": events,
        "defaults": catalog::defaults(k.name),
        "layout": catalog::is_layout(k.name),
        "free": catalog::is_free(k.name),
        "one_child": catalog::takes_one_child(k.name),
        "geometry": catalog::has_geometry(k.name),
        "accepts_children": catalog::accepts(k.name, "Button") || catalog::accepts(k.name, "Tab") || catalog::accepts(k.name, "Menu") || catalog::accepts(k.name, "MenuItem"),
    })
}

fn elements() -> Value {
    let mut list: Vec<Value> = catalog::KINDS.iter().map(kind).collect();
    list.push(kind(&catalog::WINDOW));
    list.push(kind(&catalog::DIALOG));
    json!({
        "elements": list,
        "common": catalog::COMMON.iter().map(prop).collect::<Vec<_>>(),
        "free_child": catalog::FREE_CHILD.iter().map(prop).collect::<Vec<_>>(),
        "layout_child": catalog::LAYOUT_CHILD.iter().map(prop).collect::<Vec<_>>(),
        "grid_child": catalog::GRID_CHILD.iter().map(prop).collect::<Vec<_>>(),
        "styles": perox_designer::preview::STYLES,
    })
}

#[test]
fn manual_data_elements_are_current() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/manual/data/elements.json"
    );
    let fresh = serde_json::to_string_pretty(&elements()).unwrap() + "\n";
    if std::env::var_os("PEROX_UPDATE_DOCS").is_some() {
        std::fs::create_dir_all(std::path::Path::new(path).parent().unwrap()).unwrap();
        std::fs::write(path, &fresh).unwrap();
        return;
    }
    // (Windows checkouts may have CRLF line endings.)
    let old = std::fs::read_to_string(path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        old == fresh,
        "docs/manual/data/elements.json is out of date: run \
         PEROX_UPDATE_DOCS=1 cargo test -p perox-designer --test manual_data"
    );
}

/// Every complete `.slint` example in the manual (a block with `export component`)
/// compiles, so a reader can paste it and it works.
#[test]
fn manual_slint_examples_compile() {
    let manual = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/manual"));
    let mut files = Vec::new();
    let mut stack = vec![manual.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "md" || x == "slint") {
                files.push(p);
            }
        }
    }
    files.sort();
    let mut checked = 0;
    let mut failures = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file)
            .unwrap()
            .replace("\r\n", "\n");
        let blocks: Vec<String> = if file.extension().is_some_and(|x| x == "slint") {
            vec![text]
        } else {
            text.split("```slint\n")
                .skip(1)
                .filter_map(|b| b.split("\n```").next())
                // (Not ones importing a font file: the reader brings their own.)
                .filter(|b| {
                    b.contains("export component")
                        && !b.contains("{{#include")
                        && !b.contains("import \"fonts/")
                })
                .map(str::to_owned)
                .collect()
        };
        for src in blocks {
            // Images are relative to the elements folder, where the samples live.
            let at = manual.join("elements/example.slint");
            let errors = perox_designer::preview::compile_errors(&src, &at, "fluent");
            checked += 1;
            if !errors.is_empty() {
                failures.push(format!("{}: {errors:?}\n{src}", file.display()));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    assert!(checked > 40, "only {checked} examples found");
}
