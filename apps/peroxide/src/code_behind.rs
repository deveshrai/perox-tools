//! Finding and adding event handlers in a form's code-behind: the
//! `impl MainWindowHandlers for App { … }` block.

use std::ops::Range;

/// The byte range inside the braces of `impl <trait_name> for …`.
pub fn find_impl(src: &str, trait_name: &str) -> Option<Range<usize>> {
    let needle = format!("{trait_name} for ");
    let mut from = 0;
    while let Some(i) = src[from..].find(&needle) {
        let at = from + i;
        from = at + needle.len();
        // Must be `impl … Trait for`, on the same item (no `;` or `}` in between).
        let line_start = src[..at].rfind(['\n', ';', '}']).map_or(0, |p| p + 1);
        if !src[line_start..at].trim_start().starts_with("impl") || in_comment_or_string(src, at) {
            continue;
        }
        let open = at + src[at..].find('{')?;
        let close = matching_brace(src, open)?;
        return Some(open + 1..close);
    }
    None
}

/// The offset of `fn <method>` inside `body`.
pub fn find_method(src: &str, body: Range<usize>, method: &str) -> Option<usize> {
    let text = &src[body.clone()];
    let needle = format!("fn {method}");
    let mut from = 0;
    while let Some(i) = text[from..].find(&needle) {
        let at = from + i;
        let after = text[at + needle.len()..].chars().next();
        let before = text[..at].chars().next_back();
        if !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
            && !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            return Some(body.start + at);
        }
        from = at + needle.len();
    }
    None
}

/// Where to insert a new handler and its text: just before the impl's closing brace,
/// indented like the other methods. Returns (offset, text, offset of the body's blank
/// line within the text).
pub fn new_method(
    src: &str,
    body: Range<usize>,
    form: &str,
    method: &str,
    params: &[(String, String)],
) -> (usize, String, usize) {
    let text = &src[body.clone()];
    let indent = text
        .lines()
        .find(|l| l.trim_start().starts_with("fn ") || l.trim_start().starts_with("pub fn "))
        .map(|l| l[..l.len() - l.trim_start().len()].to_owned())
        .unwrap_or_else(|| "    ".to_owned());
    let unit = if indent.starts_with('\t') {
        "\t"
    } else {
        "    "
    };
    // Insert at the start of the closing brace's line (or right before the brace
    // when the impl is on one line).
    let close = body.end;
    let line_start = src[..close].rfind('\n').map_or(0, |p| p + 1);
    let only_space_before = src[line_start..close].trim().is_empty();
    let has_methods = !text.trim().is_empty();
    let sep = if has_methods { "\n" } else { "" };
    let args: String = params.iter().map(|(n, t)| format!(", {n}: {t}")).collect();
    let head = format!("{sep}{indent}fn {method}(&mut self, ui: &{form}{args}) {{\n{indent}{unit}");
    let cursor = head.len();
    let body_text = format!("{head}\n{indent}}}\n");
    if only_space_before {
        (line_start, body_text, cursor)
    } else {
        (close, format!("\n{body_text}"), cursor + 1)
    }
}

/// Is `at` inside a comment or string? (Scans from the start; good enough for
/// source files of normal size.)
fn in_comment_or_string(src: &str, at: usize) -> bool {
    let mut state = Scan::default();
    for (i, _) in src.char_indices() {
        if i >= at {
            break;
        }
        state.step(src, i);
    }
    state.mode != Mode::Code
}

fn matching_brace(src: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut scan = Scan::default();
    for (i, c) in src.char_indices() {
        let code = scan.mode == Mode::Code;
        scan.step(src, i);
        if i < open || !code || scan.mode != Mode::Code {
            continue;
        }
        match c {
            '{' => depth += 1,
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
enum Mode {
    #[default]
    Code,
    Line,
    Block,
    Str,
    Char,
}

#[derive(Debug, Default)]
struct Scan {
    mode: Mode,
    skip: usize,
}

impl Scan {
    /// Advance over the char at byte `i`; `mode` is the state after it.
    fn step(&mut self, src: &str, i: usize) {
        if self.skip > 0 {
            self.skip -= 1;
            return;
        }
        let rest = &src.as_bytes()[i..];
        let c = rest[0];
        match self.mode {
            Mode::Code => match c {
                b'/' if rest.get(1) == Some(&b'/') => self.mode = Mode::Line,
                b'/' if rest.get(1) == Some(&b'*') => {
                    self.mode = Mode::Block;
                    self.skip = 1;
                }
                b'"' => self.mode = Mode::Str,
                // A char literal (`'x'`, `'\n'`), not a lifetime (`'a`).
                b'\'' if rest.get(2) == Some(&b'\'') || rest.get(1) == Some(&b'\\') => {
                    self.mode = Mode::Char
                }
                _ => {}
            },
            Mode::Line => {
                if c == b'\n' {
                    self.mode = Mode::Code;
                }
            }
            Mode::Block => {
                if c == b'*' && rest.get(1) == Some(&b'/') {
                    self.mode = Mode::Code;
                    self.skip = 1;
                }
            }
            Mode::Str => match c {
                b'\\' => self.skip = 1,
                b'"' => self.mode = Mode::Code,
                _ => {}
            },
            Mode::Char => match c {
                b'\\' => self.skip = 1,
                b'\'' => self.mode = Mode::Code,
                _ => {}
            },
        }
    }
}

/// Edits renaming each identifier in `names` (`(old, new)`, whole words only) in Rust
/// source, outside strings, comments and char literals: a rename in the designer,
/// followed in the code-behind.
pub fn rename_idents(src: &str, names: &[(String, String)]) -> Vec<(Range<usize>, String)> {
    let b = src.as_bytes();
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80;
    let mut edits = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                i = src[i..].find('\n').map_or(b.len(), |n| i + n + 1);
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                // Nested, as Rust's are.
                let mut depth = 0;
                while i < b.len() {
                    if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
                        depth += 1;
                        i += 2;
                    } else if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            // r"…", r#"…"#, br"…" (not the end of a name like `bar"`).
            b'r' if (i == 0
                || !ident(b[i - 1])
                || (b[i - 1] == b'b' && (i < 2 || !ident(b[i - 2]))))
                && {
                    let mut j = i + 1;
                    while b.get(j) == Some(&b'#') {
                        j += 1;
                    }
                    b.get(j) == Some(&b'"')
                } =>
            {
                let mut j = i + 1;
                while b[j] == b'#' {
                    j += 1;
                }
                let close = format!("\"{}", "#".repeat(j - i - 1));
                i = src[j + 1..]
                    .find(&close)
                    .map_or(b.len(), |n| j + 1 + n + close.len());
            }
            b'"' => {
                let mut j = i + 1;
                while j < b.len() && b[j] != b'"' {
                    j += if b[j] == b'\\' { 2 } else { 1 };
                }
                i = j + 1;
            }
            // A char literal ('x', '\n', '"'), else a lifetime ('a).
            b'\'' => {
                let n = if b.get(i + 1) == Some(&b'\\') {
                    src[i + 2..].find('\'').map(|k| k + 3)
                } else {
                    let ch = src[i + 1..].chars().next().map_or(1, char::len_utf8);
                    (b.get(i + 1 + ch) == Some(&b'\'')).then_some(ch + 2)
                };
                i += n.unwrap_or(1);
            }
            c if ident(c) && !c.is_ascii_digit() => {
                let start = i;
                while i < b.len() && ident(b[i]) {
                    i += 1;
                }
                let word = &src[start..i];
                if let Some((_, to)) = names.iter().find(|(o, _)| o == word) {
                    edits.push((start..i, to.clone()));
                }
            }
            _ => i += 1,
        }
    }
    edits
}

/// The Rust names a designer rename touches: each callback's handler method and its
/// `on_`/`invoke_`, each property's `get_`/`set_`, and a 3D View's `<id>_view()`.
pub fn renamed_rust_names(
    callbacks: &[(String, String)],
    properties: &[(String, String)],
) -> Vec<(String, String)> {
    let r = |n: &str| n.replace('-', "_");
    let mut out = Vec::new();
    for (o, n) in callbacks {
        let (o, n) = (r(o), r(n));
        for p in ["", "on_", "invoke_"] {
            out.push((format!("{p}{o}"), format!("{p}{n}")));
        }
        if let (Some(ob), Some(nb)) = (o.strip_suffix("_view3d"), n.strip_suffix("_view3d")) {
            out.push((format!("{ob}_view"), format!("{nb}_view")));
        }
    }
    for (o, n) in properties {
        let (o, n) = (r(o), r(n));
        for p in ["get_", "set_"] {
            out.push((format!("{p}{o}"), format!("{p}{n}")));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renames_follow_in_rust_but_not_in_strings_or_comments() {
        let names = renamed_rust_names(
            &[
                ("button1_clicked".into(), "ok_button_clicked".into()),
                ("scene_view3d".into(), "viewport_view3d".into()),
            ],
            &[("line_edit1_text".into(), "name_field_text".into())],
        );
        let src = "impl MainWindowHandlers for App {\n    fn button1_clicked(&mut self, ui: &MainWindow) {\n        let t = ui.get_line_edit1_text(); // get_line_edit1_text\n        ui.set_line_edit1_text(\"get_line_edit1_text\".into());\n        let c = 'x'; let r = r#\"button1_clicked\"#;\n        fn inner<'a>(x: &'a str) {}\n        ui.invoke_button1_clicked(); ui.scene_view(); /* button1_clicked /* nested */ */\n        let button1_clickedx = 1;\n    }\n}\n";
        let edits = rename_idents(src, &names);
        let mut out = src.to_owned();
        for (r, t) in edits.iter().rev() {
            out.replace_range(r.clone(), t);
        }
        assert_eq!(
            out,
            "impl MainWindowHandlers for App {\n    fn ok_button_clicked(&mut self, ui: &MainWindow) {\n        let t = ui.get_name_field_text(); // get_line_edit1_text\n        ui.set_name_field_text(\"get_line_edit1_text\".into());\n        let c = 'x'; let r = r#\"button1_clicked\"#;\n        fn inner<'a>(x: &'a str) {}\n        ui.invoke_ok_button_clicked(); ui.viewport_view(); /* button1_clicked /* nested */ */\n        let button1_clickedx = 1;\n    }\n}\n"
        );
    }

    const SRC: &str = "use x::MainWindowHandlers;\n\n// impl MainWindowHandlers for Nope {\nstruct App;\n\nimpl MainWindowHandlers for App {\n    fn count_clicked(&mut self, ui: &MainWindow) {\n        let s = \"}\";\n        let c = '}';\n    }\n}\n\nfn main() {}\n";

    #[test]
    fn finds_the_impl_past_comments_and_braces_in_strings() {
        let body = find_impl(SRC, "MainWindowHandlers").unwrap();
        assert!(SRC[body.clone()].contains("count_clicked"));
        assert!(SRC[body.end..].starts_with("}\n\nfn main"));
        assert!(find_method(SRC, body.clone(), "count_clicked").is_some());
        assert!(find_method(SRC, body, "count").is_none());
    }

    #[test]
    fn adds_a_method_before_the_closing_brace() {
        let body = find_impl(SRC, "MainWindowHandlers").unwrap();
        let (at, text, cursor) = new_method(SRC, body, "MainWindow", "reset_clicked", &[]);
        let mut out = SRC.to_owned();
        out.insert_str(at, &text);
        assert!(
            out.contains(
                "    }\n\n    fn reset_clicked(&mut self, ui: &MainWindow) {\n        \n    }\n}\n"
            ),
            "{out}"
        );
        assert_eq!(&out[at + cursor - 8..at + cursor], "        ");
        let body = find_impl(&out, "MainWindowHandlers").unwrap();
        assert!(find_method(&out, body, "reset_clicked").is_some());
    }

    #[test]
    fn empty_one_line_impl() {
        let src = "impl FormHandlers for App {}\n";
        let body = find_impl(src, "FormHandlers").unwrap();
        let (at, text, _) = new_method(
            src,
            body,
            "Form",
            "go",
            &[("text".into(), "slint::SharedString".into())],
        );
        let mut out = src.to_owned();
        out.insert_str(at, &text);
        assert_eq!(
            out,
            "impl FormHandlers for App {\n    fn go(&mut self, ui: &Form, text: slint::SharedString) {\n        \n    }\n}\n"
        );
    }
}
