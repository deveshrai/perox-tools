//! Every public item of perox-ui (functions, types, constants, and the public methods of
//! its types) is in the manual's API reference: a module's items on its page
//! (`docs/manual/api/<module>.md`), the crate root's on `index.md`. Items marked
//! `#[doc(hidden)]` and test code are left out. A new function without a line in the
//! manual fails here, so the reference keeps up with the code.

use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The public names in Rust source: `pub fn x`, `pub struct X`, … at any depth (methods
/// in `impl` blocks too), skipping `#[doc(hidden)]` ones, `#[cfg(test)]` modules and the
/// bodies of private `mod` blocks.
fn public_names(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut skip_depth: Option<usize> = None;
    let mut depth = 0usize;
    for (i, raw) in lines.iter().enumerate() {
        let l = raw.trim_start();
        let opens = raw.matches('{').count();
        let closes = raw.matches('}').count();
        if skip_depth.is_none() {
            let prev = |n: usize| i.checked_sub(n).map(|j| lines[j].trim()).unwrap_or("");
            let hidden = (1..=3).any(|n| prev(n) == "#[doc(hidden)]");
            let test = (1..=2).any(|n| prev(n) == "#[cfg(test)]");
            if (test && l.starts_with("mod ")) || (hidden && opens > closes) {
                skip_depth = Some(depth);
            } else if !hidden && !test {
                for kw in [
                    "pub fn ",
                    "pub const fn ",
                    "pub struct ",
                    "pub enum ",
                    "pub const ",
                    "pub type ",
                    "pub trait ",
                    "pub static ",
                ] {
                    if let Some(rest) = l.strip_prefix(kw) {
                        let name: String = rest
                            .chars()
                            .take_while(|c| c.is_alphanumeric() || *c == '_')
                            .collect();
                        if !name.is_empty() {
                            out.push(name);
                        }
                        break;
                    }
                }
            }
        }
        depth = depth + opens - closes.min(depth + opens);
        if let Some(d) = skip_depth
            && depth <= d
            && closes > 0
        {
            skip_depth = None;
        }
    }
    out.sort();
    out.dedup();
    out
}

/// (page, file) pairs: which page documents which source.
fn sources() -> Vec<(&'static str, &'static str)> {
    vec![
        ("index", "lib.rs"),
        ("audio", "audio.rs"),
        ("background", "background.rs"),
        ("canvas", "canvas.rs"),
        ("data", "data.rs"),
        ("dialog", "dialog.rs"),
        ("files", "files.rs"),
        ("msgbox", "msgbox.rs"),
        ("notify", "notify.rs"),
        ("pdf", "pdf.rs"),
        ("snapshot", "snapshot.rs"),
        ("system", "system.rs"),
        ("toast", "toast.rs"),
        ("view3d", "view3d/mod.rs"),
        ("view3d", "view3d/scene.rs"),
        ("view3d", "view3d/load.rs"),
        ("view3d", "view3d/math.rs"),
    ]
}

#[test]
fn every_public_item_is_in_the_api_reference() {
    let root = repo();
    let src = root.join("crates/perox-ui/src");
    let mut missing = Vec::new();
    for (page, file) in sources() {
        let page_path = root.join(format!("docs/manual/api/{page}.md"));
        let doc = std::fs::read_to_string(&page_path).unwrap_or_default();
        let text = std::fs::read_to_string(src.join(file)).unwrap();
        for name in public_names(&text) {
            // As code: `name`, `name(…)`, `Type::name`, `.name(`.
            let found = ["`", "(", "::", "."]
                .iter()
                .any(|p| doc.contains(&format!("{p}{name}")))
                || doc.contains(&format!("{name}("))
                || doc.contains(&format!("{name}`"));
            if !found {
                missing.push(format!("{page}.md: {name} ({file})"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "public items the API reference doesn't mention:\n{}",
        missing.join("\n")
    );
}

#[test]
fn the_name_finder_skips_hidden_and_test_code() {
    let src = "pub fn shown() {}\n#[doc(hidden)]\npub fn hidden() {}\n#[cfg(test)]\nmod tests {\n    pub fn helper() {}\n}\nimpl X {\n    pub fn method(&self) {}\n}\n";
    assert_eq!(public_names(src), ["method", "shown"]);
}
