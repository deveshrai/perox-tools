//! Code blocks coloured the way PeroxIDE's editor colours them: the same tree-sitter
//! grammars and queries, turned into `<span class>`s.

use std::sync::OnceLock;

use tree_sitter::{Language, Parser, Query, QueryCursor, StreamingIterator};

struct Lang {
    language: Language,
    query: Query,
    /// Capture index → CSS class.
    classes: Vec<Option<&'static str>>,
}

fn class(capture: &str) -> Option<&'static str> {
    Some(match capture {
        "keyword" => "kw",
        "function" | "function.method" => "fn",
        "function.macro" => "mac",
        "type" | "constructor" | "type.builtin" => "ty",
        "constant" => "const",
        "constant.builtin" => "num",
        "string" => "str",
        "escape" => "esc",
        "comment" | "comment.documentation" => "com",
        "attribute" => "attr",
        "property" => "prop",
        "label" => "label",
        "operator" => "op",
        "punctuation.bracket" | "punctuation.delimiter" => "punc",
        "variable.parameter" => "param",
        "variable.builtin" => "kw",
        _ => return None,
    })
}

fn load(language: Language, query: &str) -> Lang {
    let query = Query::new(&language, query).expect("the highlight query compiles");
    let classes = query.capture_names().iter().map(|n| class(n)).collect();
    Lang {
        language,
        query,
        classes,
    }
}

fn rust() -> &'static Lang {
    static L: OnceLock<Lang> = OnceLock::new();
    L.get_or_init(|| {
        load(
            tree_sitter_rust::LANGUAGE.into(),
            tree_sitter_rust::HIGHLIGHTS_QUERY,
        )
    })
}

fn slint() -> &'static Lang {
    static L: OnceLock<Lang> = OnceLock::new();
    L.get_or_init(|| {
        load(
            tree_sitter_slint::LANGUAGE.into(),
            include_str!("../../../crates/perox-editor/queries/slint-highlights.scm"),
        )
    })
}

pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// `code` as HTML (without the `<pre>`), coloured if `lang` is one we know.
pub fn highlight(lang: &str, code: &str) -> String {
    let l = match lang {
        "rust" | "rs" => rust(),
        "slint" => slint(),
        "toml" | "sh" | "shell" | "bash" | "console" | "text" | "json" | "" => {
            return hash_comments(lang, code);
        }
        _ => return escape(code),
    };
    let mut parser = Parser::new();
    if parser.set_language(&l.language).is_err() {
        return escape(code);
    }
    let Some(tree) = parser.parse(code, None) else {
        return escape(code);
    };
    // Each byte's class; inner (shorter) captures override outer ones.
    let mut spans: Vec<(usize, usize, &'static str)> = Vec::new();
    let mut cursor = QueryCursor::new();
    let mut captures = cursor.captures(&l.query, tree.root_node(), code.as_bytes());
    while let Some((m, idx)) = captures.next() {
        let cap = m.captures()[*idx];
        if let Some(&Some(c)) = l.classes.get(cap.index as usize) {
            let r = cap.node.byte_range();
            spans.push((r.start, r.end, c));
        }
    }
    spans.sort_by_key(|(s, e, _)| std::cmp::Reverse(e - s));
    let mut by_byte: Vec<Option<&'static str>> = vec![None; code.len()];
    for (s, e, c) in spans {
        for b in &mut by_byte[s..e.min(code.len())] {
            *b = Some(c);
        }
    }
    let mut out = String::with_capacity(code.len() * 2);
    let mut i = 0;
    while i < code.len() {
        let c = by_byte[i];
        let mut j = i + 1;
        while j < code.len() && (by_byte[j] == c || !code.is_char_boundary(j)) {
            j += 1;
        }
        let text = escape(&code[i..j]);
        match c {
            Some(c) => out.push_str(&format!("<span class=\"{c}\">{text}</span>")),
            None => out.push_str(&text),
        }
        i = j;
    }
    out
}

/// TOML, shell and the like: `#` comments coloured, strings in TOML too.
fn hash_comments(lang: &str, code: &str) -> String {
    let mut out = String::new();
    for (n, line) in code.split_inclusive('\n').enumerate() {
        let _ = n;
        let (body, nl) = match line.strip_suffix('\n') {
            Some(b) => (b, "\n"),
            None => (line, ""),
        };
        let comment_at = if lang == "json" || lang == "text" || lang.is_empty() {
            None
        } else {
            comment_start(body)
        };
        let (code_part, comment) = match comment_at {
            Some(i) => (&body[..i], &body[i..]),
            None => (body, ""),
        };
        if lang == "toml" {
            out.push_str(&toml_line(code_part));
        } else if lang == "console" && code_part.starts_with("$ ") {
            out.push_str("<span class=\"punc\">$ </span>");
            out.push_str(&escape(&code_part[2..]));
        } else {
            out.push_str(&escape(code_part));
        }
        if !comment.is_empty() {
            out.push_str(&format!("<span class=\"com\">{}</span>", escape(comment)));
        }
        out.push_str(nl);
    }
    out
}

/// Where a `#` comment starts, outside quotes.
fn comment_start(line: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (i, c) in line.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, '#') if i == 0 || line[..i].ends_with(char::is_whitespace) => return Some(i),
            _ => {}
        }
    }
    None
}

fn toml_line(line: &str) -> String {
    let t = line.trim_start();
    if t.starts_with('[') {
        return format!("<span class=\"ty\">{}</span>", escape(line));
    }
    let mut out = String::new();
    let mut rest = line;
    if let Some(eq) = line.find('=')
        && !line[..eq].contains('"')
    {
        out.push_str(&format!(
            "<span class=\"prop\">{}</span>",
            escape(&line[..eq])
        ));
        rest = &line[eq..];
    }
    // Strings.
    let mut in_str = false;
    let mut buf = String::new();
    for c in rest.chars() {
        if c == '"' {
            if in_str {
                buf.push(c);
                out.push_str(&format!("<span class=\"str\">{}</span>", escape(&buf)));
                buf.clear();
                in_str = false;
                continue;
            }
            out.push_str(&escape(&buf));
            buf.clear();
            in_str = true;
        }
        buf.push(c);
    }
    out.push_str(&escape(&buf));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_and_slint_are_coloured() {
        let h = highlight("rust", "fn main() { let x = \"a<b\"; }");
        assert!(h.contains("<span class=\"kw\">fn</span>"), "{h}");
        assert!(h.contains("&lt;"), "{h}");
        let h = highlight("slint", "export component A inherits Window { }");
        assert!(h.contains("class=\"kw\""), "{h}");
        let h = highlight("toml", "name = \"x\" # hi");
        assert!(h.contains("<span class=\"com\"># hi</span>"), "{h}");
    }
}
