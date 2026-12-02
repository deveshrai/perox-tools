//! Every designer edit on broken forms: an edit may be refused, but never panic (a
//! panic in an edit took the whole IDE down, with any unsaved work).
//!
//! The forms are the templates' (and with PEROX_FULL_SWEEP=1, every sample's), broken in
//! many ways: cut short, a character deleted, a brace, quote or comment opener added.
//! Each edit is tried on its own, on the root and a spread of elements, and the edits it
//! returns are applied. A failure lists each place that panicked, with how often.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Mutex;

use perox_slint::edit::{self, EditError, TextEdit};

fn forms(full: bool) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = Vec::new();
    let mut dirs = vec![root.join("apps/peroxide/templates")];
    if full {
        dirs.push(root.join("examples"));
    }
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() && !p.ends_with("target") {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "slint") {
                let name = p.strip_prefix(&root).unwrap_or(&p).display().to_string();
                out.push((name, std::fs::read_to_string(&p).unwrap()));
            }
        }
    }
    out.sort();
    assert!(!out.is_empty(), "found the forms");
    out
}

/// A small deterministic generator, so a failure repeats.
struct Rng(u64);
impl Rng {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n.max(1)
    }
}

fn boundary(s: &str, mut i: usize) -> usize {
    while i < s.len() && !s.is_char_boundary(i) {
        i += 1;
    }
    i.min(s.len())
}

/// Broken versions of `src`.
fn breakages(src: &str, rng: &mut Rng, rounds: usize) -> Vec<String> {
    let mut out = Vec::new();
    for _ in 0..rounds {
        out.push(src[..boundary(src, rng.next(src.len()))].to_owned());
        let at = boundary(src, rng.next(src.len()));
        let end = boundary(src, at + 1);
        out.push(format!("{}{}", &src[..at], &src[end..]));
        for add in ["{", "}", "\"", "/*", ":", ";", "=>", "(", "["] {
            let at = boundary(src, rng.next(src.len()));
            out.push(format!("{}{add}{}", &src[..at], &src[at..]));
        }
    }
    out
}

type Edit = Result<Vec<TextEdit>, EditError>;
type Step<'a> = (&'static str, Box<dyn Fn() -> Edit + 'a>);

/// Every edit the designer makes, each a step to try on its own.
fn steps(src: &str) -> Vec<Step<'_>> {
    let doc = perox_slint::parse(src);
    let mut out: Vec<Step> = Vec::new();
    for c in doc.components {
        let comp = c.name.clone();
        let mut paths = Vec::new();
        c.root
            .walk(&mut Vec::new(), &mut |_, p| paths.push(p.to_vec()));
        let every = (paths.len() / 10).max(1);
        let cm = comp.clone();
        out.push((
            "add_callback",
            Box::new(move || edit::add_callback(src, &cm, "go", &[(None, "int")])),
        ));
        let cm = comp.clone();
        out.push((
            "add_property",
            Box::new(move || edit::add_property(src, &cm, "p", "string", Some("\"x\""))),
        ));
        let cm = comp.clone();
        out.push((
            "expose_property",
            Box::new(move || edit::expose_property(src, &cm, "q", "string", "x.text")),
        ));
        let cm = comp.clone();
        out.push((
            "remove_property_decl",
            Box::new(move || edit::remove_property_decl(src, &cm, "p")),
        ));
        let cm = comp.clone();
        out.push((
            "remove_callback",
            Box::new(move || edit::remove_callback(src, &cm, "go")),
        ));
        for p in paths.into_iter().step_by(every) {
            macro_rules! step {
                ($name:literal, |$c:ident, $p:ident| $e:expr) => {{
                    let (cc, pp) = (comp.clone(), p.clone());
                    out.push((
                        $name,
                        Box::new(move || {
                            let ($c, $p) = (cc.as_str(), pp.as_slice());
                            $e
                        }),
                    ));
                }};
            }
            step!("set_property", |c, p| edit::set_property(
                src, c, p, "width", "10px"
            ));
            step!("remove_property", |c, p| edit::remove_property(
                src, c, p, "width"
            ));
            step!("set_handler", |c, p| edit::set_handler(
                src,
                c,
                p,
                "clicked",
                &[],
                "root.go();"
            ));
            step!("remove_handler", |c, p| edit::remove_handler(
                src, c, p, "clicked"
            ));
            step!("set_animation", |c, p| edit::set_animation(
                src,
                c,
                p,
                "x",
                "200ms",
                Some("ease")
            ));
            step!("remove_animation", |c, p| edit::remove_animation(
                src, c, p, "x"
            ));
            step!("set_kind", |c, p| edit::set_kind(src, c, p, "Rectangle"));
            step!("set_id", |c, p| edit::set_id(src, c, p, Some("thing")));
            step!("clear_id", |c, p| edit::set_id(src, c, p, None));
            step!("add_element", |c, p| edit::add_element(
                src,
                c,
                p,
                0,
                "Button",
                Some("b"),
                &[("text".into(), "\"Go\"".into())]
            ));
            step!("add_element_end", |c, p| edit::add_element(
                src,
                c,
                p,
                99,
                "Text",
                None,
                &[]
            ));
            step!("set_header", |c, p| edit::set_header(
                src,
                c,
                p,
                Some("if true")
            ));
            step!("add_children_slot", |c, p| edit::add_children_slot(
                src, c, p, 0
            ));
            step!("insert_source", |c, p| edit::insert_source(
                src, c, p, 0, "Text { }"
            ));
            step!("remove_element", |c, p| edit::remove_element(src, c, p));
            step!("move_element", |c, p| edit::move_element(src, c, p, &[], 0));
        }
    }
    out
}

static WHERE: Mutex<Option<String>> = Mutex::new(None);

#[test]
fn edits_on_broken_forms_never_panic() {
    let full = std::env::var_os("PEROX_FULL_SWEEP").is_some();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(|info| {
        let at = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        *WHERE.lock().unwrap() = Some(at);
    }));
    let mut rng = Rng(0x5eed);
    let (mut tried, mut failed) = (0usize, 0usize);
    let mut sites: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for (name, src) in forms(full) {
        let mut versions = vec![src.clone()];
        versions.extend(breakages(&src, &mut rng, if full { 4 } else { 1 }));
        for v in &versions {
            let all = match catch_unwind(AssertUnwindSafe(|| steps(v))) {
                Ok(s) => s,
                Err(_) => {
                    failed += 1;
                    let at = WHERE.lock().unwrap().take().unwrap_or_default();
                    sites
                        .entry(format!("parse at {at}"))
                        .or_insert((0, name.clone()))
                        .0 += 1;
                    continue;
                }
            };
            for (what, f) in &all {
                tried += 1;
                let r = catch_unwind(AssertUnwindSafe(|| {
                    if let Ok(e) = f() {
                        let _ = edit::apply(v, &e);
                    }
                }));
                if r.is_err() {
                    failed += 1;
                    let at = WHERE.lock().unwrap().take().unwrap_or_default();
                    sites
                        .entry(format!("{what} at {at}"))
                        .or_insert((0, name.clone()))
                        .0 += 1;
                }
            }
        }
    }
    std::panic::set_hook(previous);
    let report: Vec<String> = sites
        .iter()
        .map(|(k, (n, ex))| format!("{n:>6}  {k}   (e.g. {ex})"))
        .collect();
    assert!(
        failed == 0,
        "{failed} of {tried} edits panicked, by place:\n{}",
        report.join("\n")
    );
    assert!(tried > 500, "tried {tried}");
}
