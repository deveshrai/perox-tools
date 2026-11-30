//! One page's Markdown to HTML: includes, links between pages, pictures (light and dark),
//! headings with anchors, coloured code, and the text the search index needs.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::highlight::{escape, highlight};

/// What the renderer needs to know about the rest of the site.
pub struct Ctx<'a> {
    /// The repository root.
    pub repo: &'a Path,
    /// Markdown file → its page's URL (relative to the manual's root: `start/install/`).
    pub pages: &'a HashMap<PathBuf, String>,
    /// Where the output goes; pictures are copied to `assets/` under it.
    pub out: &'a Path,
    pub github: &'a str,
}

#[derive(Debug, Default, Clone)]
pub struct Rendered {
    pub title: String,
    pub html: String,
    /// `(level, id, text)` for h2 and h3.
    pub toc: Vec<(u8, String, String)>,
    pub description: String,
    /// `(heading id, heading, text)`: the page split at h2/h3, for search. The first has
    /// an empty id (the text before the first heading).
    pub sections: Vec<(String, String, String)>,
    pub errors: Vec<String>,
}

/// `a/./b/../c` → `a/c`, without touching the disk.
pub fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// A link from page `from` to page or file `to` (both relative to the manual's root).
pub fn rel(from: &str, to: &str) -> String {
    let depth = from.matches('/').count();
    let r = format!("{}{to}", "../".repeat(depth));
    if r.is_empty() { "./".into() } else { r }
}

pub fn slug(text: &str) -> String {
    let mut s = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() || c == '.' || c == '_' {
            s.extend(c.to_lowercase());
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    s.trim_matches('-').to_owned()
}

/// `{{#include path}}` or `{{#include path:anchor}}`, relative to `base`: the file, or
/// the lines between `ANCHOR: anchor` and `ANCHOR_END: anchor`, dedented, without other
/// anchor lines.
fn includes(md: &str, base: &Path, errors: &mut Vec<String>) -> String {
    let mut out = String::with_capacity(md.len());
    let mut rest = md;
    while let Some(at) = rest.find("{{#include ") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 11..];
        let Some(end) = after.find("}}") else {
            out.push_str(&rest[at..]);
            return out;
        };
        let spec = after[..end].trim();
        let (file, anchor) = match spec.rsplit_once(':') {
            Some((f, a)) if !a.contains('/') => (f, Some(a)),
            _ => (spec, None),
        };
        let path = normalize(&base.join(file));
        match std::fs::read_to_string(&path) {
            Ok(text) => match region(&text, anchor) {
                Some(r) => out.push_str(r.trim_end_matches('\n')),
                None => errors.push(format!(
                    "{}: no anchor `{}`",
                    path.display(),
                    anchor.unwrap_or("")
                )),
            },
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

fn region(text: &str, anchor: Option<&str>) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let (start, end) = match anchor {
        None => (0, lines.len()),
        Some(a) => {
            let s = lines.iter().position(|l| {
                l.trim_start().trim_start_matches("//").trim() == format!("ANCHOR: {a}")
            })?;
            let e = lines[s..].iter().position(|l| {
                l.trim_start().trim_start_matches("//").trim() == format!("ANCHOR_END: {a}")
            })?;
            (s + 1, s + e)
        }
    };
    let body: Vec<&str> = lines[start..end]
        .iter()
        .copied()
        .filter(|l| {
            let t = l.trim_start().trim_start_matches("//").trim();
            !t.starts_with("ANCHOR: ") && !t.starts_with("ANCHOR_END: ")
        })
        .collect();
    let indent = body
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    Some(
        body.iter()
            .map(|l| {
                if l.len() >= indent {
                    &l[indent..]
                } else {
                    l.trim_start()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n",
    )
}

impl Ctx<'_> {
    /// A picture: copied into `assets/`, its URL from `page`.
    fn asset(&self, file: &Path, page: &str) -> Option<String> {
        let rel_path = file.strip_prefix(self.repo).ok()?;
        let name = rel_path.to_string_lossy().replace(['/', '\\'], "-");
        let dest = self.out.join("assets").join(&name);
        if !dest.exists() {
            std::fs::create_dir_all(dest.parent()?).ok()?;
            std::fs::copy(file, &dest).ok()?;
        }
        Some(rel(page, &format!("assets/{name}")))
    }

    /// Where a link in a page goes.
    fn link(&self, dest: &str, base: &Path, page: &str, errors: &mut Vec<String>) -> String {
        if dest.starts_with("http:")
            || dest.starts_with("https:")
            || dest.starts_with("mailto:")
            || dest.starts_with('#')
        {
            return dest.to_owned();
        }
        let (path, frag) = match dest.split_once('#') {
            Some((p, f)) => (p, format!("#{f}")),
            None => (dest, String::new()),
        };
        let target = normalize(&base.join(path));
        if let Some(url) = self.pages.get(&target) {
            return rel(page, url) + &frag;
        }
        if target.exists()
            && let Ok(r) = target.strip_prefix(self.repo)
        {
            let kind = if target.is_dir() { "tree" } else { "blob" };
            return format!(
                "{}/{kind}/main/{}{frag}",
                self.github,
                r.to_string_lossy().replace('\\', "/")
            );
        }
        errors.push(format!("broken link `{dest}`"));
        dest.to_owned()
    }

    fn picture(
        &self,
        dest: &str,
        alt: &str,
        base: &Path,
        page: &str,
        errors: &mut Vec<String>,
    ) -> String {
        if dest.starts_with("http") {
            return format!(
                "<img src=\"{}\" alt=\"{}\" loading=\"lazy\">",
                escape(dest),
                escape(alt)
            );
        }
        let file = normalize(&base.join(dest));
        let Some(src) = self.asset(&file, page) else {
            errors.push(format!("missing picture `{dest}`"));
            return String::new();
        };
        let size = png_size(&file)
            .map(|(w, h)| format!(" width=\"{}\" height=\"{}\"", w / 2, h / 2))
            .unwrap_or_default();
        let name = file.to_string_lossy();
        if let Some(stem) = name.strip_suffix("-light.png") {
            let dark = PathBuf::from(format!("{stem}-dark.png"));
            if let Some(dark_src) = dark.exists().then(|| self.asset(&dark, page)).flatten() {
                return format!(
                    "<picture class=\"shot\"><source srcset=\"{dark_src}\" media=\"(prefers-color-scheme: dark)\" data-dark><img src=\"{src}\" data-light=\"{src}\" data-dark-src=\"{dark_src}\" alt=\"{}\"{size} loading=\"lazy\"></picture>",
                    escape(alt)
                );
            }
        }
        format!(
            "<img class=\"shot\" src=\"{src}\" alt=\"{}\"{size} loading=\"lazy\">",
            escape(alt)
        )
    }

    /// Renders `md` (whose relative paths are from `base`) for the page at `page`.
    pub fn render(&self, md: &str, base: &Path, page: &str) -> Rendered {
        let mut r = Rendered::default();
        let md = includes(md, base, &mut r.errors);
        let mut opts = Options::empty();
        opts.insert(Options::ENABLE_TABLES);
        opts.insert(Options::ENABLE_STRIKETHROUGH);
        opts.insert(Options::ENABLE_SMART_PUNCTUATION);
        let events: Vec<Event> = Parser::new_ext(&md, opts).collect();

        let mut out: Vec<Event> = Vec::new();
        let mut ids: HashMap<String, usize> = HashMap::new();
        let mut section = (String::new(), String::new(), String::new());
        let mut i = 0;
        let mut first_para = true;
        let mut in_para = false;
        let mut para_text = String::new();
        while i < events.len() {
            match &events[i] {
                Event::Start(Tag::Heading { level, .. }) => {
                    let level = *level;
                    let mut j = i + 1;
                    let mut inner = Vec::new();
                    let mut text = String::new();
                    while !matches!(events[j], Event::End(TagEnd::Heading(_))) {
                        if let Event::Text(t) | Event::Code(t) = &events[j] {
                            text.push_str(t);
                        }
                        inner.push(events[j].clone());
                        j += 1;
                    }
                    let mut inner_html = String::new();
                    pulldown_cmark::html::push_html(&mut inner_html, inner.into_iter());
                    if level == HeadingLevel::H1 {
                        if r.title.is_empty() {
                            r.title = text.clone();
                        }
                        out.push(Event::Html(format!("<h1>{inner_html}</h1>\n").into()));
                    } else {
                        let mut id = slug(&text);
                        let n = ids.entry(id.clone()).or_insert(0);
                        if *n > 0 {
                            id = format!("{id}-{n}");
                        }
                        *n += 1;
                        let lv = level as u8;
                        if lv <= 3 {
                            r.toc.push((lv, id.clone(), text.clone()));
                            r.sections.push(std::mem::take(&mut section));
                            section = (id.clone(), text.clone(), String::new());
                        }
                        out.push(Event::Html(
                            format!(
                                "<h{lv} id=\"{id}\">{inner_html}<a class=\"anchor\" href=\"#{id}\" aria-label=\"Link to this section\">#</a></h{lv}>\n"
                            )
                            .into(),
                        ));
                    }
                    i = j + 1;
                    continue;
                }
                Event::Start(Tag::CodeBlock(kind)) => {
                    let lang = match kind {
                        CodeBlockKind::Fenced(l) => {
                            l.split([',', ' ']).next().unwrap_or("").to_owned()
                        }
                        CodeBlockKind::Indented => String::new(),
                    };
                    let mut code = String::new();
                    let mut j = i + 1;
                    while !matches!(events[j], Event::End(TagEnd::CodeBlock)) {
                        if let Event::Text(t) = &events[j] {
                            code.push_str(t);
                        }
                        j += 1;
                    }
                    let label = match lang.as_str() {
                        "rust" | "rs" => "Rust",
                        "slint" => "Slint",
                        "toml" => "TOML",
                        "json" => "JSON",
                        "sh" | "shell" | "bash" | "console" => "Terminal",
                        _ => "",
                    };
                    out.push(Event::Html(
                        format!(
                            "<div class=\"code\"><div class=\"code-bar\"><span>{label}</span><button class=\"copy\" type=\"button\">Copy</button></div><pre><code class=\"lang-{}\">{}</code></pre></div>\n",
                            escape(&lang),
                            highlight(&lang, code.trim_end_matches('\n'))
                        )
                        .into(),
                    ));
                    i = j + 1;
                    continue;
                }
                Event::Start(Tag::Image { dest_url, .. }) => {
                    let mut alt = String::new();
                    let mut j = i + 1;
                    while !matches!(events[j], Event::End(TagEnd::Image)) {
                        if let Event::Text(t) = &events[j] {
                            alt.push_str(t);
                        }
                        j += 1;
                    }
                    out.push(Event::Html(
                        self.picture(dest_url, &alt, base, page, &mut r.errors)
                            .into(),
                    ));
                    i = j + 1;
                    continue;
                }
                Event::Start(Tag::Link {
                    link_type,
                    dest_url,
                    title,
                    id,
                }) => {
                    let dest = self.link(dest_url, base, page, &mut r.errors);
                    out.push(Event::Start(Tag::Link {
                        link_type: *link_type,
                        dest_url: dest.into(),
                        title: title.clone(),
                        id: id.clone(),
                    }));
                }
                Event::Start(Tag::Table(_)) => {
                    out.push(Event::Html("<div class=\"table-wrap\">".into()));
                    out.push(events[i].clone());
                }
                Event::End(TagEnd::Table) => {
                    out.push(events[i].clone());
                    out.push(Event::Html("</div>".into()));
                }
                Event::Start(Tag::Paragraph) => {
                    in_para = true;
                    out.push(events[i].clone());
                }
                Event::End(TagEnd::Paragraph) => {
                    in_para = false;
                    if first_para && !para_text.trim().is_empty() {
                        r.description = para_text.trim().to_owned();
                        first_para = false;
                    }
                    para_text.clear();
                    section.2.push(' ');
                    out.push(events[i].clone());
                }
                Event::Text(t) | Event::Code(t) => {
                    if in_para && first_para {
                        para_text.push_str(t);
                    }
                    section.2.push_str(t);
                    out.push(events[i].clone());
                }
                Event::SoftBreak | Event::HardBreak => {
                    if in_para && first_para {
                        para_text.push(' ');
                    }
                    section.2.push(' ');
                    out.push(events[i].clone());
                }
                Event::End(TagEnd::Item | TagEnd::TableCell) => {
                    section.2.push(' ');
                    out.push(events[i].clone());
                }
                _ => out.push(events[i].clone()),
            }
            i += 1;
        }
        r.sections.push(section);
        pulldown_cmark::html::push_html(&mut r.html, out.into_iter());
        r
    }
}

/// A PNG's size, from its header.
fn png_size(path: &Path) -> Option<(u32, u32)> {
    let mut head = [0u8; 24];
    use std::io::Read;
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    if &head[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let w = u32::from_be_bytes(head[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(head[20..24].try_into().ok()?);
    Some((w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_and_regions() {
        assert_eq!(
            rel("start/install/", "elements/button/"),
            "../../elements/button/"
        );
        assert_eq!(rel("", ""), "./");
        assert_eq!(slug("Open a file: `files::open`"), "open-a-file-files-open");
        let text = "a\n    // ANCHOR: x\n    let a = 1;\n    // ANCHOR: y\n    let b = 2;\n    // ANCHOR_END: y\n    // ANCHOR_END: x\n";
        assert_eq!(region(text, Some("x")).unwrap(), "let a = 1;\nlet b = 2;\n");
        assert_eq!(region(text, Some("y")).unwrap(), "let b = 2;\n");
    }
}
