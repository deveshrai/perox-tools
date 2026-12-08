//! A note's Markdown: its blocks as the preview shows them, its title, tags and links,
//! and its plain text for searching.

/// What a block is (the `kind` the preview draws by).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Paragraph = 0,
    H1 = 1,
    H2 = 2,
    H3 = 3,
    Item = 4,
    Task = 5,
    Code = 6,
    Quote = 7,
    Rule = 8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub kind: Kind,
    /// Inline Markdown (for `StyledText`), or the code.
    pub text: String,
    pub done: bool,
    /// The line it starts on (0-based): a task's, to tick it.
    pub line: usize,
    pub depth: usize,
    /// A list item's marker: `•`, `3.`.
    pub mark: String,
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let t = line.trim_start();
    let n = t.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&n) && (t.len() == n || t[n..].starts_with(' ')) {
        Some((n, t[n..].trim()))
    } else {
        None
    }
}

/// `- x`, `* x`, `+ x`, `1. x`, `2) x`: (depth, marker, rest).
fn list_item(line: &str) -> Option<(usize, String, &str)> {
    let indent = line.len() - line.trim_start().len();
    let t = line.trim_start();
    let depth = indent / 2;
    for m in ["- ", "* ", "+ "] {
        if let Some(rest) = t.strip_prefix(m) {
            return Some((depth, "•".into(), rest));
        }
    }
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && digits < 10 {
        let after = &t[digits..];
        if let Some(rest) = after
            .strip_prefix(". ")
            .or_else(|| after.strip_prefix(") "))
        {
            return Some((depth, format!("{}.", &t[..digits]), rest));
        }
    }
    None
}

fn is_rule(line: &str) -> bool {
    let t: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    t.len() >= 3
        && (t.chars().all(|c| c == '-')
            || t.chars().all(|c| c == '*')
            || t.chars().all(|c| c == '_'))
}

/// Splits a note into blocks.
pub fn blocks(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let block = |kind, text: String, line, depth, mark: &str, done| Block {
        kind,
        text,
        done,
        line,
        depth,
        mark: mark.to_owned(),
    };
    while i < lines.len() {
        let line = lines[i];
        let t = line.trim();
        if t.is_empty() {
            i += 1;
            continue;
        }
        // Code: fenced.
        if t.starts_with("```") || t.starts_with("~~~") {
            let fence = &t[..3];
            let start = i;
            let mut code = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with(fence) {
                code.push(lines[i]);
                i += 1;
            }
            i += 1;
            out.push(block(Kind::Code, code.join("\n"), start, 0, "", false));
            continue;
        }
        if let Some((n, rest)) = heading(line) {
            let kind = match n {
                1 => Kind::H1,
                2 => Kind::H2,
                _ => Kind::H3,
            };
            out.push(block(kind, rest.to_owned(), i, 0, "", false));
            i += 1;
            continue;
        }
        if is_rule(t) {
            out.push(block(Kind::Rule, String::new(), i, 0, "", false));
            i += 1;
            continue;
        }
        if let Some(rest) = t.strip_prefix('>') {
            let start = i;
            let mut q = vec![rest.trim().to_owned()];
            i += 1;
            while i < lines.len() && lines[i].trim().starts_with('>') {
                q.push(lines[i].trim()[1..].trim().to_owned());
                i += 1;
            }
            out.push(block(Kind::Quote, q.join(" "), start, 0, "", false));
            continue;
        }
        if let Some((depth, mark, rest)) = list_item(line) {
            let task = rest
                .strip_prefix("[ ] ")
                .map(|r| (false, r))
                .or_else(|| {
                    rest.strip_prefix("[x] ")
                        .or_else(|| rest.strip_prefix("[X] "))
                        .map(|r| (true, r))
                })
                .or_else(|| (rest == "[ ]").then_some((false, "")))
                .or_else(|| (rest == "[x]" || rest == "[X]").then_some((true, "")));
            match task {
                Some((done, r)) => out.push(block(Kind::Task, r.to_owned(), i, depth, "", done)),
                None => out.push(block(Kind::Item, rest.to_owned(), i, depth, &mark, false)),
            }
            i += 1;
            continue;
        }
        // A paragraph: lines up to a blank one or another kind of block.
        let start = i;
        let mut para = vec![t.to_owned()];
        i += 1;
        while i < lines.len() {
            let l = lines[i];
            let lt = l.trim();
            if lt.is_empty()
                || heading(l).is_some()
                || list_item(l).is_some()
                || lt.starts_with('>')
                || lt.starts_with("```")
                || is_rule(lt)
            {
                break;
            }
            para.push(lt.to_owned());
            i += 1;
        }
        out.push(block(Kind::Paragraph, para.join(" "), start, 0, "", false));
    }
    out
}

/// `%20` for what a link target can't hold.
fn encode(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            ' ' => "%20".to_owned(),
            '(' => "%28".to_owned(),
            ')' => "%29".to_owned(),
            c => c.to_string(),
        })
        .collect()
}

pub fn decode(s: &str) -> String {
    s.replace("%20", " ")
        .replace("%28", "(")
        .replace("%29", ")")
}

/// A block's inline Markdown for `StyledText`: `[[Note]]` and `[[Note|label]]` become
/// links to `note:Note`.
pub fn inline(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        let Some(end) = rest[start + 2..].find("]]") else {
            break;
        };
        out.push_str(&rest[..start]);
        let inner = &rest[start + 2..start + 2 + end];
        let (target, label) = inner.split_once('|').unwrap_or((inner, inner));
        out.push_str(&format!(
            "[{}](note:{})",
            label.trim(),
            encode(target.trim())
        ));
        rest = &rest[start + 2 + end + 2..];
    }
    out.push_str(rest);
    out
}

/// The `[[links]]` a note makes: their targets.
pub fn links(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        let Some(end) = rest[start + 2..].find("]]") else {
            break;
        };
        let inner = &rest[start + 2..start + 2 + end];
        let target = inner.split('|').next().unwrap_or("").trim();
        if !target.is_empty() && !out.iter().any(|t: &String| t.eq_ignore_ascii_case(target)) {
            out.push(target.to_owned());
        }
        rest = &rest[start + 2 + end + 2..];
    }
    out
}

/// The `#tags` in a note (not headings, not in code), lowercase.
pub fn tags(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut in_code = false;
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || heading(line).is_some() {
            continue;
        }
        // Not inside `inline code`.
        let line: String = line
            .split('`')
            .enumerate()
            .map(|(i, part)| if i % 2 == 0 { part } else { "" })
            .collect::<Vec<_>>()
            .join(" ");
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let starts =
                chars[i] == '#' && (i == 0 || chars[i - 1].is_whitespace() || chars[i - 1] == '(');
            if starts {
                let tag: String = chars[i + 1..]
                    .iter()
                    .take_while(|c| c.is_alphanumeric() || **c == '-' || **c == '_' || **c == '/')
                    .collect();
                if tag.chars().any(|c| c.is_alphabetic()) {
                    let tag = tag.to_lowercase();
                    if !out.contains(&tag) {
                        out.push(tag.clone());
                    }
                }
                i += tag.len() + 1;
            } else {
                i += 1;
            }
        }
    }
    out
}

/// A note's title: its first heading, else its file name.
pub fn title(text: &str, name: &str) -> String {
    text.lines()
        .find_map(|l| {
            heading(l)
                .filter(|(n, _)| *n == 1)
                .map(|(_, t)| t.to_owned())
        })
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| name.to_owned())
}

/// `[[Note|label]]` as `label`, `[[Note]]` as `Note`, `[text](url)` as `text`.
fn strip_links(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    loop {
        let wiki = rest.find("[[");
        let md = rest.find('[').filter(|i| Some(*i) != wiki);
        match (wiki, md) {
            (Some(w), m) if m.is_none_or(|m| w <= m) => {
                let Some(end) = rest[w + 2..].find("]]") else {
                    break;
                };
                let inner = &rest[w + 2..w + 2 + end];
                out.push_str(&rest[..w]);
                out.push_str(inner.split_once('|').map_or(inner, |(_, l)| l).trim());
                rest = &rest[w + 2 + end + 2..];
            }
            (_, Some(m)) => {
                let close = rest[m..].find("](").map(|c| m + c);
                let end = close.and_then(|c| rest[c..].find(')').map(|e| c + e));
                match (close, end) {
                    (Some(c), Some(e)) => {
                        out.push_str(&rest[..m]);
                        out.push_str(&rest[m + 1..c]);
                        rest = &rest[e + 1..];
                    }
                    _ => {
                        out.push_str(&rest[..=m]);
                        rest = &rest[m + 1..];
                    }
                }
            }
            _ => break,
        }
    }
    out.push_str(rest);
    out
}

/// The note as plain words, for searching and for its first line in the list.
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let mut l = line.trim().to_owned();
        if l.starts_with("```") {
            continue;
        }
        if let Some((_, rest)) = heading(&l) {
            l = rest.to_owned();
        } else if let Some((_, _, rest)) = list_item(&l) {
            l = rest
                .trim_start_matches("[ ] ")
                .trim_start_matches("[x] ")
                .trim_start_matches("[X] ")
                .to_owned();
        }
        let l = strip_links(l.trim_start_matches('>'));
        let l: String = l
            .chars()
            .filter(|c| !matches!(c, '*' | '`' | '~'))
            .collect();
        if !l.trim().is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(l.trim());
        }
    }
    out
}

/// Escapes what Markdown would read as formatting: for plain text shown as styled text.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(
            c,
            '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '>' | '#' | '~' | '|'
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Ticks or unticks the task on `line`. `None` if that line isn't a task.
pub fn toggle_task(text: &str, line: usize) -> Option<String> {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let l = lines.get_mut(line)?;
    let new = if let Some(i) = l.find("[ ]") {
        format!("{}[x]{}", &l[..i], &l[i + 3..])
    } else {
        let i = l.find("[x]").or_else(|| l.find("[X]"))?;
        format!("{}[ ]{}", &l[..i], &l[i + 3..])
    };
    *l = new;
    let mut out = lines.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    Some(out)
}

/// `[[Old]]` and `[[Old|label]]` pointed at `new` instead.
pub fn rename_links(text: &str, old: &str, new: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        let Some(end) = rest[start + 2..].find("]]") else {
            break;
        };
        let inner = &rest[start + 2..start + 2 + end];
        let (target, label) = match inner.split_once('|') {
            Some((t, l)) => (t, Some(l)),
            None => (inner, None),
        };
        out.push_str(&rest[..start]);
        if target.trim().eq_ignore_ascii_case(old) {
            match label {
                Some(l) => out.push_str(&format!("[[{new}|{l}]]")),
                None => out.push_str(&format!("[[{new}]]")),
            }
        } else {
            out.push_str(&rest[start..start + 2 + end + 2]);
        }
        rest = &rest[start + 2 + end + 2..];
    }
    out.push_str(rest);
    out
}

pub fn words(text: &str) -> usize {
    plain(text).split_whitespace().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "# Launch\n\nWe ship on **Jan 12**. See [[Meeting notes|the meeting]]\nand [[Plan]].\n\n## To do\n- [ ] Copy #work\n  - [x] Banner\n1. First\n> Ship small\n> often.\n\n```\nlet x = 1; # not a tag\n```\n---\nEnd #ideas.";

    #[test]
    fn a_note_splits_into_blocks() {
        let b = blocks(NOTE);
        let kinds: Vec<Kind> = b.iter().map(|b| b.kind).collect();
        use Kind::*;
        assert_eq!(
            kinds,
            [
                H1, Paragraph, H2, Task, Task, Item, Quote, Code, Rule, Paragraph
            ]
        );
        assert_eq!(
            b[1].text,
            "We ship on **Jan 12**. See [[Meeting notes|the meeting]] and [[Plan]]."
        );
        assert_eq!((b[3].done, b[3].line, b[3].depth), (false, 6, 0));
        assert_eq!((b[4].done, b[4].depth), (true, 1));
        assert_eq!(b[5].mark, "1.");
        assert_eq!(b[6].text, "Ship small often.");
        assert_eq!(b[7].text, "let x = 1; # not a tag");
    }

    #[test]
    fn links_tags_and_title() {
        assert_eq!(links(NOTE), ["Meeting notes", "Plan"]);
        assert_eq!(tags(NOTE), ["work", "ideas"]);
        assert_eq!(tags("Write `#tags` anywhere #real"), ["real"]);
        assert_eq!(title(NOTE, "file"), "Launch");
        assert_eq!(title("no heading", "file"), "file");
        assert_eq!(
            inline("See [[Meeting notes|the meeting]] and [[Plan]]"),
            "See [the meeting](note:Meeting%20notes) and [Plan](note:Plan)"
        );
        assert_eq!(decode("Meeting%20notes"), "Meeting notes");
        assert!(
            plain(NOTE).starts_with("Launch We ship on Jan 12. See the meeting and Plan."),
            "{}",
            plain(NOTE)
        );
        assert_eq!(strip_links("a [b](http://x) c [[D|e]] [f"), "a b c e [f");
    }

    #[test]
    fn tasks_tick_and_links_follow_a_rename() {
        let t = toggle_task(NOTE, 6).unwrap();
        assert!(t.contains("- [x] Copy #work"));
        assert_eq!(toggle_task(&t, 6).unwrap(), NOTE);
        assert!(toggle_task(NOTE, 0).is_none());
        let r = rename_links(NOTE, "meeting notes", "Standup");
        assert!(r.contains("[[Standup|the meeting]]") && r.contains("[[Plan]]"));
        assert_eq!(escape("a*b_[c]"), "a\\*b\\_\\[c\\]");
    }
}
