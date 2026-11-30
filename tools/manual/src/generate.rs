//! The pages made from data rather than written: one per UI element (from the designer's
//! catalog, `data/elements.json`) and one per command area (from the IDE's registered
//! commands, `data/commands.json`). Each is Markdown, rendered like any other page.

use std::fmt::Write;
use std::path::Path;

use serde_json::Value;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

/// A Markdown page for a generated item.
pub struct Gen {
    pub slug: String,
    pub title: String,
    pub md: String,
    /// The sidebar group it's listed under ("Widgets", …).
    pub group: String,
}

fn group_title(g: &str) -> &'static str {
    match g {
        "layout" => "Layouts",
        "container" => "Containers",
        "widget" => "Widgets",
        "menu" => "Menus",
        "non-visual" => "Not drawn",
        _ => "Other",
    }
}

fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.extend(c.to_lowercase());
    }
    out
}

fn prop_rows(props: &[Value]) -> String {
    let mut t = String::from("| Property | Type | Rust | Notes |\n|---|---|---|---|\n");
    for p in props {
        let ty = s(p, "type");
        let choices: Vec<&str> = p["choices"]
            .as_array()
            .map(|c| c.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let ty = if ty == "enum" {
            format!("`{}`", s(p, "enum"))
        } else {
            format!("`{}`", cell(ty))
        };
        let mut note = s(p, "help").to_owned();
        if !choices.is_empty() {
            if !note.is_empty() {
                note.push_str(". ");
            }
            note.push_str(&format!(
                "One of {}",
                choices
                    .iter()
                    .map(|c| format!("`{c}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let rust = p["rust"].as_str().map_or(String::new(), |r| {
            format!("`{}`", r.trim_start_matches("slint::"))
        });
        let _ = writeln!(
            t,
            "| `{}` | {ty} | {rust} | {} |",
            s(p, "name"),
            cell(&note)
        );
    }
    t
}

/// Pages for the elements, sorted as in the palette, plus the reference's shared tables
/// (common, layout-child and grid-child properties) for its index page.
pub fn elements(manual: &Path) -> (Vec<Gen>, String) {
    let data: Value = serde_json::from_str(
        &std::fs::read_to_string(manual.join("data/elements.json")).expect("data/elements.json"),
    )
    .expect("elements.json parses");
    let mut pages = Vec::new();
    for e in data["elements"].as_array().into_iter().flatten() {
        let name = s(e, "name");
        let element = s(e, "element");
        let prose =
            std::fs::read_to_string(manual.join(format!("elements/{name}.md"))).unwrap_or_default();
        let (intro, more) = match prose.find("\n## ") {
            Some(i) => (&prose[..i], &prose[i..]),
            None => (prose.as_str(), ""),
        };
        let mut md = format!("# {name}\n\n{}\n\n", intro.trim());
        let shot = format!("../img/elements/{}-light.png", name.to_lowercase());
        if manual.join("elements").join(&shot).exists() {
            let _ = writeln!(md, "![{name}]({shot})\n");
        }
        if manual.join(format!("elements/{name}.slint")).exists() {
            let _ = writeln!(md, "```slint\n{{{{#include {name}.slint}}}}\n```\n");
        }
        md.push_str("## Using it\n\n");
        if name == "Window" || name == "Dialog" {
            let _ = writeln!(
                md,
                "Every form is a component that inherits `{name}`: `export component MyForm inherits {name} {{ … }}`. It's built in, so there's nothing to import.\n"
            );
        } else if let Some(import) = e["import"].as_str() {
            let _ = writeln!(
                md,
                "From the standard widgets; the designer adds the import when you drop one:\n\n```slint\nimport {{ {element} }} from \"{import}\";\n```\n"
            );
        } else {
            let _ = writeln!(md, "Built into Slint: no import needed.\n");
        }
        if element != name {
            let id = s(e, "template_id");
            let _ = writeln!(
                md,
                "In the palette, **{name}** is a template: it drops a `{element}` named `{id}`, set up as shown above.\n"
            );
        }
        let props = e["props"].as_array().cloned().unwrap_or_default();
        if !props.is_empty() {
            let _ = writeln!(md, "## Properties\n\n{}", prop_rows(&props));
            if e["geometry"].as_bool() == Some(true) && name != "Window" && name != "Dialog" {
                let _ = writeln!(
                    md,
                    "Plus the [size and position properties](index.md#common-properties) every element has.\n"
                );
            } else {
                md.push('\n');
            }
        } else if e["geometry"].as_bool() == Some(true) {
            let _ = writeln!(
                md,
                "## Properties\n\nThe [size and position properties](index.md#common-properties) every element has.\n"
            );
        }
        let events = e["events"].as_array().cloned().unwrap_or_default();
        if !events.is_empty() {
            let id = if s(e, "template_id").is_empty() {
                snake(name)
            } else {
                s(e, "template_id").to_owned()
            };
            let _ = writeln!(md, "## Events\n\n| Event | Parameters |\n|---|---|");
            for ev in &events {
                let params: Vec<String> = ev["params"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|p| format!("`{}: {}`", s(p, "name"), s(p, "type")))
                    .collect();
                let _ = writeln!(
                    md,
                    "| `{}` | {} |",
                    s(ev, "name"),
                    if params.is_empty() {
                        "None".into()
                    } else {
                        params.join(", ")
                    }
                );
            }
            let _ = writeln!(
                md,
                "\nDouble-click the element in the designer (or click the arrow beside an event in the inspector) and PeroxIDE wires the event to a callback on the window and writes the Rust method for it, then opens the editor there. For a {name} with the id `{id}` in `MainWindow`:\n"
            );
            md.push_str("```rust\nimpl MainWindowHandlers for App {\n");
            let mut unsupported = Vec::new();
            for ev in &events {
                let method = format!("{id}_{}", s(ev, "name").replace('-', "_"));
                let mut args = String::new();
                for p in ev["params"].as_array().into_iter().flatten() {
                    match p["rust"].as_str() {
                        Some(r) => {
                            let _ = write!(
                                args,
                                ", {}: {}",
                                s(p, "rust_name"),
                                r.trim_start_matches("slint::")
                            );
                        }
                        None => unsupported.push(s(ev, "name").to_owned()),
                    }
                }
                if !unsupported.contains(&s(ev, "name").to_owned()) {
                    let _ = writeln!(
                        md,
                        "    fn {method}(&mut self, ui: &MainWindow{args}) {{\n        // …\n    }}"
                    );
                }
            }
            md.push_str("}\n```\n\n");
            if !unsupported.is_empty() {
                let _ = writeln!(
                    md,
                    "`{}` passes a Slint struct, which the handlers trait doesn't route; handle it in `.slint`, or wire it with `ui.on_<callback>(…)` in Rust.\n",
                    unsupported.join("`, `")
                );
            }
            md.push_str("See [Windows and code](../guide/code.md) for how handlers work.\n\n");
        }
        md.push_str(more);
        pages.push(Gen {
            slug: name.to_lowercase(),
            title: name.to_owned(),
            md,
            group: if name == "Window" || name == "Dialog" {
                "Windows".to_owned()
            } else {
                group_title(s(e, "group")).to_owned()
            },
        });
    }
    // By group, in the palette's order within each.
    const ORDER: &[&str] = &[
        "Windows",
        "Layouts",
        "Containers",
        "Widgets",
        "Menus",
        "Not drawn",
        "Other",
    ];
    pages.sort_by_key(|p| {
        ORDER
            .iter()
            .position(|g| *g == p.group)
            .unwrap_or(ORDER.len())
    });
    let mut shared = String::new();
    let _ = writeln!(
        shared,
        "## Common properties\n\nEvery element that is drawn has these.\n\n{}",
        prop_rows(data["common"].as_array().map(Vec::as_slice).unwrap_or(&[]))
    );
    let _ = writeln!(
        shared,
        "### In a layout\n\nA child of a layout (`VerticalBox`, `HorizontalBox`, `GridBox`, `GroupBox`) is placed by it, and shares out spare room by these.\n\n{}",
        prop_rows(
            data["layout_child"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(&[])
        )
    );
    let _ = writeln!(
        shared,
        "### In a grid\n\n{}",
        prop_rows(
            data["grid_child"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(&[])
        )
    );
    let _ = writeln!(
        shared,
        "### Placed freely\n\nA child of anything that isn't a layout (a `Rectangle`, a `Window` without one) is placed by position.\n\n{}",
        prop_rows(
            data["free_child"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(&[])
        )
    );
    // The element list, by group.
    let mut list = String::from("## All elements\n\n");
    let mut groups: Vec<(&str, Vec<&Gen>)> = Vec::new();
    for p in &pages {
        match groups.iter_mut().find(|(g, _)| *g == p.group) {
            Some((_, v)) => v.push(p),
            None => groups.push((&p.group, vec![p])),
        }
    }
    for (g, ps) in groups {
        let _ = writeln!(
            list,
            "### {g}\n\n{}\n",
            ps.iter()
                .map(|p| format!("[{}]({}.md)", p.title, p.title))
                .collect::<Vec<_>>()
                .join(" · ")
        );
    }
    (pages, list + &shared)
}

fn area_title(a: &str) -> &'static str {
    match a {
        "activity" => "Activity",
        "app" => "App",
        "build" => "Build and run",
        "data" => "Data",
        "debug" => "Debugger",
        "demo" => "Demonstrations",
        "designer" => "Designer",
        "edit" => "Undo and redo",
        "editor" => "Editor",
        "file" => "Files",
        "form" => "Forms",
        "git" => "Source control",
        "i18n" => "Translations",
        "lsp" => "Rust analyzer",
        "perf" => "Performance",
        "problems" => "Problems",
        "project" => "Project",
        "record" => "Recording",
        "setup" => "Set Up",
        "status" => "Status bar",
        "terminal" => "Terminal",
        "test" => "Tests",
        "view" => "View",
        _ => "Other",
    }
}

fn example_value(cmd: &str, name: &str, schema: &Value) -> Value {
    if let Some(e) = schema
        .get("enum")
        .and_then(Value::as_array)
        .and_then(|e| e.first())
    {
        return e.clone();
    }
    if let Some(d) = schema.get("default") {
        return d.clone();
    }
    match schema
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("string")
    {
        "integer" | "number" => Value::from(match name {
            "line" | "start_line" | "end_line" => 12,
            "column" | "start_column" | "end_column" => 5,
            "frame" | "index" => 0,
            "port" => 27890,
            _ => 1,
        }),
        "boolean" => Value::Bool(true),
        "array" => Value::Array(vec![]),
        "object" => Value::Object(Default::default()),
        _ => Value::from(match name {
            "path"
                if cmd.starts_with("designer.")
                    || cmd.starts_with("i18n.")
                    || cmd.starts_with("data.")
                    || cmd.starts_with("form.") =>
            {
                "ui/main_window.slint"
            }
            "path" if cmd.starts_with("build.package") => ".",
            "path" => "src/main.rs",
            "widget" => "save",
            "name" if cmd.starts_with("designer.set_property") => "text",
            "name" if cmd.starts_with("designer.") => "count",
            "event" => "clicked",
            "method" => "save_clicked",
            "language" => "de",
            "template" => "starter",
            "new_name" => "total",
            "panel" => "problems",
            "keys" => "⌘R",
            "commit" => "HEAD",
            "reference" => "1001",
            "text" => "Hello",
            "message" => "Fix the greeting",
            "component" => "MainWindow",
            "element" | "id" => "save",
            "kind" => "Button",
            "property" | "name" => "text",
            "value" => "\"Save\"",
            "sql" | "query" => "SELECT name FROM people",
            "expression" => "x + 1",
            "branch" => "main",
            "command" => "cargo --version",
            _ => "…",
        }),
    }
}

fn type_of(schema: &Value) -> String {
    if let Some(e) = schema.get("enum").and_then(Value::as_array) {
        return e
            .iter()
            .map(|v| format!("`{v}`"))
            .collect::<Vec<_>>()
            .join(" or ");
    }
    match schema.get("type") {
        Some(Value::String(t)) => match t.as_str() {
            "array" => match schema
                .get("items")
                .and_then(|i| i.get("type"))
                .and_then(Value::as_str)
            {
                Some(it) => format!("array of {it}"),
                None => "array".into(),
            },
            t => t.to_owned(),
        },
        Some(Value::Array(ts)) => ts
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" or "),
        _ => "any".into(),
    }
}

/// One page per command area (agent-visible commands), and the index list.
pub fn commands(manual: &Path) -> (Vec<Gen>, String) {
    let data: Value = serde_json::from_str(
        &std::fs::read_to_string(manual.join("data/commands.json")).expect("data/commands.json"),
    )
    .expect("commands.json parses");
    let all = data["commands"].as_array().cloned().unwrap_or_default();
    let mut areas: Vec<(String, Vec<Value>)> = Vec::new();
    for c in all.iter().filter(|c| c["agents"].as_bool() == Some(true)) {
        let area = s(c, "id").split('.').next().unwrap_or("").to_owned();
        match areas.iter_mut().find(|(a, _)| *a == area) {
            Some((_, v)) => v.push(c.clone()),
            None => areas.push((area, vec![c.clone()])),
        }
    }
    let mut pages = Vec::new();
    let mut index = String::from("## By area\n\n| Area | Commands |\n|---|---|\n");
    for (area, cmds) in &areas {
        let title = area_title(area);
        let _ = writeln!(
            index,
            "| [{title}](commands-{area}.md) | {} |",
            cmds.iter()
                .map(|c| format!("`{}`", s(c, "id")))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let mut md = format!(
            "# {title} commands\n\nThe `{area}.*` commands, as an agent calls them through the `execute` tool (or `batch`). See [Using the MCP server](mcp.md) to connect one.\n\n"
        );
        for c in cmds {
            let id = s(c, "id");
            let _ = writeln!(
                md,
                "## {id}\n\n**{}**{}\n",
                s(c, "title").trim_end_matches('…'),
                if s(c, "description").is_empty() {
                    String::new()
                } else {
                    format!(": {}", s(c, "description"))
                }
            );
            let access = match s(c, "access") {
                "read" => "Look only (read)",
                "edit" => "Look and edit (edit)",
                _ => "Everything, including build and run (execute)",
            };
            let _ = write!(md, "Needs: {access}.");
            if let (Some(m), Some(o)) = (c["shortcut_mac"].as_str(), c["shortcut"].as_str()) {
                let _ = write!(md, " Shortcut: {m} on macOS, {o} elsewhere.");
            }
            md.push_str("\n\n");
            let props = c["params"]["properties"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            let required: Vec<&str> = c["params"]["required"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if !props.is_empty() {
                md.push_str("| Argument | Type | | What it is |\n|---|---|---|---|\n");
                for (name, schema) in &props {
                    let _ = writeln!(
                        md,
                        "| `{name}` | {} | {} | {} |",
                        cell(&type_of(schema)),
                        if required.contains(&name.as_str()) {
                            "required"
                        } else {
                            ""
                        },
                        cell(
                            schema
                                .get("description")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                        )
                    );
                }
                md.push('\n');
            }
            // An example call: the required arguments, and the optional ones that say
            // what to act on (not the tuning knobs).
            const KNOBS: &[&str] = &[
                "component",
                "style",
                "dark",
                "scale",
                "width",
                "height",
                "language",
                "out",
                "delay_ms",
                "args",
                "lines",
                "limit",
                "failed_only",
                "column",
                "discard",
                "show",
                "staged",
                "remove",
                "props",
                "params",
                "code",
                "easing",
                "default",
                "count",
                "harness",
                "target",
                "all",
                "create",
                "reset",
                "window_s",
                "fps",
                "seconds",
                "close",
                "move",
                "formats",
                "end_line",
                "end_column",
                "start_column",
                "test",
                "filter",
                "prefix",
                "failed",
                "frames",
                "context",
            ];
            let mut args = serde_json::Map::new();
            for (name, schema) in &props {
                if required.contains(&name.as_str()) || !KNOBS.contains(&name.as_str()) {
                    args.insert(name.clone(), example_value(id, name, schema));
                }
            }
            let call = serde_json::json!({ "command": id, "args": args });
            let _ = writeln!(
                md,
                "```json\n{}\n```\n",
                serde_json::to_string(&call).unwrap_or_default()
            );
        }
        pages.push(Gen {
            slug: format!("commands-{area}"),
            title: title.to_owned(),
            md,
            group: String::new(),
        });
    }
    (pages, index)
}

/// The keyboard shortcuts and menu-only commands, for the shortcuts page.
pub fn shortcuts(manual: &Path) -> String {
    let data: Value = serde_json::from_str(
        &std::fs::read_to_string(manual.join("data/commands.json")).expect("data/commands.json"),
    )
    .expect("commands.json parses");
    let all = data["commands"].as_array().cloned().unwrap_or_default();
    let mut md =
        String::from("## Shortcuts\n\n| Command | macOS | Windows and Linux |\n|---|---|---|\n");
    let mut with: Vec<&Value> = all.iter().filter(|c| c["shortcut"].is_string()).collect();
    with.sort_by_key(|c| s(c, "title"));
    for c in with {
        let _ = writeln!(
            md,
            "| {} | {} | {} |",
            s(c, "title").trim_end_matches('…'),
            s(c, "shortcut_mac"),
            s(c, "shortcut")
        );
    }
    md.push_str("\nThe editor's own keys (undo, redo, cut, copy, paste, select all, find, comment, indent, multiple cursors) work as on any editor on your system; they're listed under [The editor](editor.md#keys).\n\n## Commands in the palette\n\nEvery command is in the **command palette** (⇧⌘P, or Ctrl+Shift+P): type part of its name.\n\n| Command | Id |\n|---|---|\n");
    let mut sorted: Vec<&Value> = all
        .iter()
        .filter(|c| !s(c, "id").starts_with("demo.") && !s(c, "id").starts_with("record."))
        .collect();
    sorted.sort_by_key(|c| s(c, "title"));
    for c in sorted {
        let _ = writeln!(
            md,
            "| {} | `{}` |",
            s(c, "title").trim_end_matches('…'),
            s(c, "id")
        );
    }
    md
}
