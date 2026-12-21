//! Syntax highlighting with tree-sitter: incremental parsing after each edit, and the
//! highlight query run only over the lines on screen.
//! rust-analyzer's semantic tokens are layered on top by the view (see `Decorations`).

use std::ops::Range;
use std::sync::OnceLock;

use ropey::Rope;
use tree_sitter::{
    InputEdit, Language, Node, Parser, Point, Query, QueryCursor, StreamingIterator, Tree,
};

use crate::text::Edited;

/// What a span of text is, for colouring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hl {
    Keyword,
    Function,
    Method,
    Macro,
    Type,
    BuiltinType,
    Constant,
    Number,
    String,
    Escape,
    Comment,
    DocComment,
    Attribute,
    Property,
    Label,
    Operator,
    Punctuation,
    Variable,
    Parameter,
    SelfKw,
    Lifetime,
    Namespace,
    Mutable,
    Unsafe,
}

impl Hl {
    /// Maps a tree-sitter capture name (`function.method`) to a highlight.
    pub fn from_capture(name: &str) -> Option<Self> {
        Some(match name {
            "keyword" => Hl::Keyword,
            "function" => Hl::Function,
            "function.method" => Hl::Method,
            "function.macro" => Hl::Macro,
            "type" | "constructor" => Hl::Type,
            "type.builtin" => Hl::BuiltinType,
            "constant" => Hl::Constant,
            "constant.builtin" => Hl::Number,
            "string" => Hl::String,
            "escape" => Hl::Escape,
            "comment" => Hl::Comment,
            "comment.documentation" => Hl::DocComment,
            "attribute" => Hl::Attribute,
            "property" => Hl::Property,
            "label" => Hl::Label,
            "operator" => Hl::Operator,
            "punctuation.bracket" | "punctuation.delimiter" => Hl::Punctuation,
            "variable.parameter" => Hl::Parameter,
            "variable.builtin" => Hl::SelfKw,
            _ => return None,
        })
    }
}

/// Languages the editor knows. Others are plain text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Rust,
    Slint,
    Plain,
}

impl Lang {
    pub fn from_path(path: &std::path::Path) -> Self {
        match path.extension().and_then(|e| e.to_str()) {
            Some("rs") => Lang::Rust,
            Some("slint") => Lang::Slint,
            _ => Lang::Plain,
        }
    }
}

struct Highlighter {
    language: Language,
    query: Query,
    /// Capture index → highlight.
    map: Vec<Option<Hl>>,
}

fn rust() -> &'static Highlighter {
    static RUST: OnceLock<Highlighter> = OnceLock::new();
    RUST.get_or_init(|| {
        let language: Language = tree_sitter_rust::LANGUAGE.into();
        let query = Query::new(&language, tree_sitter_rust::HIGHLIGHTS_QUERY)
            .expect("bundled Rust highlight query compiles");
        let map = query
            .capture_names()
            .iter()
            .map(|n| Hl::from_capture(n))
            .collect();
        Highlighter {
            language,
            query,
            map,
        }
    })
}

fn slint() -> &'static Highlighter {
    static SLINT: OnceLock<Highlighter> = OnceLock::new();
    SLINT.get_or_init(|| {
        let language: Language = tree_sitter_slint::LANGUAGE.into();
        let query = Query::new(&language, include_str!("../queries/slint-highlights.scm"))
            .expect("bundled Slint highlight query compiles");
        let map = query
            .capture_names()
            .iter()
            .map(|n| Hl::from_capture(n))
            .collect();
        Highlighter {
            language,
            query,
            map,
        }
    })
}

/// A parse tree kept in step with a document.
pub struct Syntax {
    parser: Parser,
    tree: Option<Tree>,
    hl: &'static Highlighter,
    /// A big file's reparse, waiting for a pause in typing (see [`Syntax::update`]).
    reparse_at: Option<std::time::Instant>,
}

/// Files bigger than this reparse once typing pauses, not on every keystroke: the
/// incremental reparse still walks the top of the tree, which for a big flat file made
/// each keystroke slow (200,000 lines: about 260 ms).
const REPARSE_LATER_BYTES: usize = 1 << 20;
/// How long a pause in typing a big file's reparse waits for.
pub const REPARSE_PAUSE: std::time::Duration = std::time::Duration::from_millis(200);

impl std::fmt::Debug for Syntax {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Syntax").finish_non_exhaustive()
    }
}

impl Syntax {
    pub fn new(lang: Lang, rope: &Rope) -> Option<Self> {
        let hl = match lang {
            Lang::Rust => rust(),
            Lang::Slint => slint(),
            Lang::Plain => return None,
        };
        let mut parser = Parser::new();
        parser.set_language(&hl.language).ok()?;
        let mut s = Self {
            parser,
            tree: None,
            hl,
            reparse_at: None,
        };
        s.reparse(rope);
        Some(s)
    }

    /// Tells the tree about edits (in order), then reparses incrementally: at once, or
    /// for a big file once typing pauses (the edited tree keeps the colours in place
    /// meanwhile; call [`Syntax::settle`] each frame).
    pub fn update(&mut self, edits: &[Edited], rope: &Rope) {
        if edits.is_empty() {
            return;
        }
        if let Some(tree) = &mut self.tree {
            for e in edits {
                tree.edit(&InputEdit {
                    start_byte: e.start_byte,
                    old_end_byte: e.old_end_byte,
                    new_end_byte: e.new_end_byte,
                    start_position: Point::new(e.start_point.0, e.start_point.1),
                    old_end_position: Point::new(e.old_end_point.0, e.old_end_point.1),
                    new_end_position: Point::new(e.new_end_point.0, e.new_end_point.1),
                });
            }
        }
        if rope.len_bytes() > REPARSE_LATER_BYTES && self.tree.is_some() {
            self.reparse_at = Some(std::time::Instant::now() + REPARSE_PAUSE);
        } else {
            self.reparse(rope);
        }
    }

    /// Does a big file's waiting reparse once its pause is over. `true` while one is
    /// still waiting (so the caller looks again).
    pub fn settle(&mut self, rope: &Rope) -> bool {
        match self.reparse_at {
            Some(t) if std::time::Instant::now() >= t => {
                self.reparse_at = None;
                self.reparse(rope);
                false
            }
            Some(_) => true,
            None => false,
        }
    }

    fn reparse(&mut self, rope: &Rope) {
        let len = rope.len_bytes();
        let mut read = |byte: usize, _: Point| -> &[u8] {
            if byte >= len {
                return &[];
            }
            let (chunk, start, _, _) = rope.chunk_at_byte(byte);
            &chunk.as_bytes()[byte - start..]
        };
        self.tree = self
            .parser
            .parse_with_options(&mut read, self.tree.as_ref(), None);
    }

    /// Highlight spans (byte ranges) intersecting `bytes`, sorted by start. Where
    /// captures overlap, the innermost (shortest) wins.
    pub fn highlights(&self, rope: &Rope, bytes: Range<usize>) -> Vec<(Range<usize>, Hl)> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let mut cursor = QueryCursor::new();
        cursor.set_byte_range(bytes);
        let text = |node: Node<'_>| {
            let r = node.byte_range();
            let end = r.end.min(rope.len_bytes());
            rope.byte_slice(r.start.min(end)..end)
                .chunks()
                .map(str::as_bytes)
        };
        let mut spans: Vec<(Range<usize>, Hl)> = Vec::new();
        let mut captures = cursor.captures(&self.hl.query, tree.root_node(), text);
        while let Some((m, idx)) = captures.next() {
            let cap = m.captures()[*idx];
            if let Some(Some(hl)) = self.hl.map.get(cap.index as usize) {
                spans.push((cap.node.byte_range(), *hl));
            }
        }
        // Lifetimes are `'a` labels in this grammar's query: recolour them.
        for (r, hl) in &mut spans {
            if *hl == Hl::Label && rope.byte_slice(r.clone()).chars().next() == Some('\'') {
                *hl = Hl::Lifetime;
            }
        }
        // Innermost first: sort by start, then by length so later passes can override.
        spans.sort_by_key(|(r, _)| (r.start, std::cmp::Reverse(r.end)));
        spans
    }

    /// Smallest node kinds around a byte offset (for "in string or comment" checks).
    /// For a `{` at `byte` that opens a closure's body: the row the closure starts on.
    /// Its parameters can run over several lines (`let add = |a: i64,` … `b: i64| {`),
    /// and the body and its `}` go by the closure's first line, as rustfmt writes them,
    /// not by the continuation line the `{` ends.
    pub fn closure_start_row(&self, byte: usize) -> Option<usize> {
        let tree = self.tree.as_ref()?;
        let node = tree.root_node().descendant_for_byte_range(byte, byte + 1)?;
        if node.kind() != "{" {
            return None;
        }
        let block = node.parent()?;
        let closure = block.parent()?;
        (block.kind() == "block" && closure.kind() == "closure_expression")
            .then(|| closure.start_position().row)
    }

    pub fn is_in_comment_or_string(&self, byte: usize) -> bool {
        let Some(tree) = &self.tree else { return false };
        let Some(node) = tree
            .root_node()
            .descendant_for_byte_range(byte.saturating_sub(1), byte)
        else {
            return false;
        };
        let mut n = Some(node);
        while let Some(x) = n {
            let k = x.kind();
            if k.contains("comment")
                || k == "string_literal"
                || k == "raw_string_literal"
                || k == "char_literal"
            {
                return true;
            }
            n = x.parent();
        }
        false
    }
}

/// Flattens possibly-nested spans into non-overlapping char-column sections for one
/// line: later (inner) spans override earlier (outer) ones.
pub fn line_sections(
    spans: &[(Range<usize>, Hl)],
    line_start_byte: usize,
    line_text: &str,
) -> Vec<(Range<usize>, Hl)> {
    let n_bytes = line_text.len();
    let mut per_byte: Vec<Option<Hl>> = vec![None; n_bytes];
    let line_end = line_start_byte + n_bytes;
    for (r, hl) in spans {
        if r.end <= line_start_byte || r.start >= line_end {
            continue;
        }
        let s = r.start.max(line_start_byte) - line_start_byte;
        let e = r.end.min(line_end) - line_start_byte;
        for b in &mut per_byte[s..e] {
            *b = Some(*hl);
        }
    }
    // Convert byte runs to char columns.
    let mut out: Vec<(Range<usize>, Hl)> = Vec::new();
    for (col, (b, _)) in line_text.char_indices().enumerate() {
        if let Some(hl) = per_byte[b] {
            match out.last_mut() {
                Some((r, h)) if *h == hl && r.end == col => r.end = col + 1,
                _ => out.push((col..col + 1, hl)),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::{Selection, Selections};
    use crate::text::{Change, Document, EditKind};

    fn kinds(src: &str) -> Vec<(String, Hl)> {
        kinds_in(Lang::Rust, src)
    }

    fn kinds_in(lang: Lang, src: &str) -> Vec<(String, Hl)> {
        let rope = Rope::from_str(src);
        let s = Syntax::new(lang, &rope).unwrap();
        let spans = s.highlights(&rope, 0..rope.len_bytes());
        let mut out = Vec::new();
        for (line_no, line) in src.lines().enumerate() {
            let start = rope.line_to_byte(line_no);
            for (r, hl) in line_sections(&spans, start, line) {
                out.push((line.chars().skip(r.start).take(r.len()).collect(), hl));
            }
        }
        out
    }

    #[test]
    fn highlights_slint() {
        let k = kinds_in(
            Lang::Slint,
            "import { Button } from \"std-widgets.slint\";\n// note\nexport component Main inherits Window {\n    in-out property <string> name: \"x\";\n    callback go();\n    ok := Button { text: \"OK\"; width: 12px; clicked => { root.go(); } }\n}\n",
        );
        let find = |t: &str| k.iter().find(|(s, _)| s == t).map(|(_, h)| *h);
        assert_eq!(find("import"), Some(Hl::Keyword), "{k:?}");
        assert_eq!(find("component"), Some(Hl::Keyword));
        assert_eq!(find("Main"), Some(Hl::Type));
        assert_eq!(find("Button"), Some(Hl::Type));
        assert_eq!(find("// note"), Some(Hl::Comment));
        assert_eq!(find("\"OK\""), Some(Hl::String));
        assert_eq!(find("12px"), Some(Hl::Number));
        assert_eq!(find("text"), Some(Hl::Property));
        assert_eq!(find("go"), Some(Hl::Function));
        assert_eq!(find("root"), Some(Hl::SelfKw));
        assert_eq!(
            Lang::from_path(std::path::Path::new("a/b.slint")),
            Lang::Slint
        );
    }

    #[test]
    fn highlights_rust() {
        let k = kinds(
            "fn main() {\n    let s: String = \"hi\\n\"; // note\n    println!(\"{}\", s);\n}\n",
        );
        let find = |t: &str| k.iter().find(|(s, _)| s == t).map(|(_, h)| *h);
        assert_eq!(find("fn"), Some(Hl::Keyword));
        assert_eq!(find("main"), Some(Hl::Function));
        assert_eq!(find("String"), Some(Hl::Type));
        assert_eq!(find("// note"), Some(Hl::Comment));
        assert_eq!(find("println!"), Some(Hl::Macro).or(find("println")));
        assert!(
            k.iter().any(|(s, h)| s == "\\n" && *h == Hl::Escape),
            "{k:?}"
        );
    }

    #[test]
    fn a_big_file_reparses_after_a_pause() {
        let body: String = (0..40_000)
            .map(|i| format!("const C{i}: u32 = {i};\n"))
            .collect();
        assert!(body.len() > REPARSE_LATER_BYTES);
        let mut d = Document::new(&body);
        let mut s = Syntax::new(Lang::Rust, d.rope()).unwrap();
        let sel = Selections::single(Selection::cursor(0));
        let edits = d.apply(
            vec![Change::insert(0, "struct B;\n")],
            &sel,
            sel.clone(),
            EditKind::Other,
        );
        s.update(&edits, d.rope());
        assert!(s.settle(d.rope()), "waits for a pause");
        std::thread::sleep(REPARSE_PAUSE + std::time::Duration::from_millis(20));
        assert!(!s.settle(d.rope()), "reparsed");
        let fresh = Syntax::new(Lang::Rust, d.rope()).unwrap();
        assert_eq!(
            s.tree.as_ref().unwrap().root_node().to_sexp(),
            fresh.tree.as_ref().unwrap().root_node().to_sexp()
        );
    }

    #[test]
    fn incremental_update_matches_full_parse() {
        let mut d = Document::new("fn a() {}\n");
        let mut s = Syntax::new(Lang::Rust, d.rope()).unwrap();
        let sel = Selections::single(Selection::cursor(0));
        let edits = d.apply(
            vec![Change::insert(10, "struct B;\n")],
            &sel,
            sel.clone(),
            EditKind::Other,
        );
        s.update(&edits, d.rope());
        let fresh = Syntax::new(Lang::Rust, d.rope()).unwrap();
        let all = 0..d.rope().len_bytes();
        assert_eq!(
            s.highlights(d.rope(), all.clone()),
            fresh.highlights(d.rope(), all)
        );
    }

    #[test]
    fn knows_strings_and_comments() {
        let src = "let a = \"x\"; // c\n";
        let s = Syntax::new(Lang::Rust, &Rope::from_str(src)).unwrap();
        assert!(s.is_in_comment_or_string(10));
        assert!(s.is_in_comment_or_string(17));
        assert!(!s.is_in_comment_or_string(5));
    }
}

/// Whether Rust source ending at `before` (the text up to the cursor) leaves the cursor
/// in a string, raw string or comment. tree-sitter doesn't count a string that isn't
/// closed yet, which is just when one is being typed (`r#"` over several lines).
pub fn rust_open_string_or_comment(before: &str) -> bool {
    let b = before.as_bytes();
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => match b[i..].iter().position(|&c| c == b'\n') {
                Some(n) => i += n + 1,
                None => return true,
            },
            b'/' if b.get(i + 1) == Some(&b'*') => match before[i + 2..].find("*/") {
                Some(n) => i += n + 4,
                None => return true,
            },
            // r"…", r#"…"#, br#"…"# (not the end of a name like `bar"`).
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
                match before[j + 1..].find(&close) {
                    Some(n) => i = j + 1 + n + close.len(),
                    None => return true,
                }
            }
            b'"' => {
                let mut j = i + 1;
                loop {
                    match b.get(j) {
                        None => return true,
                        Some(b'\\') => j += 2,
                        Some(b'"') => break,
                        _ => j += 1,
                    }
                }
                i = j + 1;
            }
            // A char literal ('x', '\n', '"'); else a lifetime ('a).
            b'\'' => {
                if b.get(i + 1) == Some(&b'\\') {
                    i += 2;
                    while i < b.len() && b[i] != b'\'' {
                        i += 1;
                    }
                    i += 1;
                } else if b.get(i + 2) == Some(&b'\'') {
                    i += 3;
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    false
}

#[cfg(test)]
mod open_string_tests {
    use super::rust_open_string_or_comment as open;

    #[test]
    fn strings_and_comments_still_open_at_the_end() {
        assert!(open("let s = r#\"\n{\"a\": 1}]}"));
        assert!(open("let s = \"abc"));
        assert!(open("let s = \"a\\\"b"));
        assert!(open("// a note"));
        assert!(open("/* a"));
        assert!(open("let s = br##\"x\"# y"));
        assert!(!open("let s = r#\"a\"# ;"));
        assert!(!open("let s = \"a\"; f("));
        assert!(!open("let c = '\"'; f("));
        assert!(!open("fn f<'a>(x: &'a str) { g("));
        assert!(!open("let bar = 1; bar"));
        assert!(!open("/* done */ f("));
    }
}
