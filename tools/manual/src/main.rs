//! Builds the PeroxIDE manual into a static site: `docs/manual/SUMMARY.md` lists the
//! pages in order, under section headings; a line ending in `@elements` or `@commands`
//! gets the generated pages as its children, and `@shortcuts` appends the generated
//! shortcut tables to its page.
//!
//!     cargo run -p perox-manual -- OUT_DIR [--base-url https://…/manual/]
//!
//! Writes OUT_DIR/index.html and a folder per page (`start/install/index.html`), with
//! `search.json` (the search index), `sitemap.xml`, `manual.css` and `manual.js`.

mod generate;
mod highlight;
mod markdown;

use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use highlight::escape;
use markdown::{Ctx, rel};

const GITHUB: &str = "https://github.com/deveshrai/perox-tools";
const DEFAULT_BASE: &str = "https://deveshrai.github.io/perox-tools/manual/";

/// A page to build.
struct Page {
    /// Markdown path (real, or virtual for generated pages), absolute.
    md_path: PathBuf,
    /// Its own Markdown, for generated pages.
    generated: Option<String>,
    /// Appended generated Markdown (`@shortcuts`, the reference indexes).
    extra: String,
    url: String,
    nav_title: String,
    section: String,
    /// Index into `pages` of the page it's listed under in the sidebar.
    parent: Option<usize>,
    group: String,
}

fn md_url(manual: &Path, md: &Path) -> String {
    let r = md
        .strip_prefix(manual)
        .unwrap_or(md)
        .to_string_lossy()
        .replace('\\', "/");
    let r = r.strip_suffix(".md").unwrap_or(&r).to_owned();
    if r == "index" {
        String::new()
    } else if let Some(dir) = r.strip_suffix("/index") {
        format!("{dir}/")
    } else {
        format!("{}/", r.to_lowercase())
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(out) = args.first().map(PathBuf::from) else {
        eprintln!("usage: perox-manual OUT_DIR [--base-url URL]");
        std::process::exit(2);
    };
    let base_url = args
        .iter()
        .position(|a| a == "--base-url")
        .and_then(|i| args.get(i + 1))
        .cloned()
        .unwrap_or_else(|| DEFAULT_BASE.to_owned());
    let repo = markdown::normalize(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    let manual = repo.join("docs/manual");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).expect("make the output folder");

    // The pages, in order.
    let summary =
        std::fs::read_to_string(manual.join("SUMMARY.md")).expect("docs/manual/SUMMARY.md");
    let mut pages: Vec<Page> = Vec::new();
    let mut section = String::new();
    for line in summary.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            section = h.trim().to_owned();
            continue;
        }
        let Some(item) = line.trim().strip_prefix("- [") else {
            continue;
        };
        let Some((title, rest)) = item.split_once("](") else {
            continue;
        };
        let Some((file, tail)) = rest.split_once(')') else {
            continue;
        };
        let md_path = manual.join(file);
        let url = md_url(&manual, &md_path);
        let me = pages.len();
        pages.push(Page {
            md_path: md_path.clone(),
            generated: None,
            extra: String::new(),
            url,
            nav_title: title.to_owned(),
            section: section.clone(),
            parent: None,
            group: String::new(),
        });
        let dir = md_path.parent().unwrap_or(&manual).to_owned();
        let (children, index) = match tail.trim() {
            "@elements" => generate::elements(&manual),
            "@commands" => generate::commands(&manual),
            "@shortcuts" => (Vec::new(), generate::shortcuts(&manual)),
            _ => (Vec::new(), String::new()),
        };
        pages[me].extra = index;
        for g in children {
            let md_path = dir.join(format!(
                "{}.md",
                if g.slug.starts_with("commands-") {
                    g.slug.clone()
                } else {
                    g.title.clone()
                }
            ));
            pages.push(Page {
                url: format!("{}{}/", md_url(&manual, &dir.join("index.md")), g.slug),
                md_path,
                generated: Some(g.md),
                extra: String::new(),
                nav_title: g.title,
                section: section.clone(),
                parent: Some(me),
                group: g.group,
            });
        }
    }
    let urls: HashMap<PathBuf, String> = pages
        .iter()
        .map(|p| (p.md_path.clone(), p.url.clone()))
        .collect();
    let ctx = Ctx {
        repo: &repo,
        pages: &urls,
        out: &out,
        github: GITHUB,
    };

    // Render.
    let mut errors = Vec::new();
    let mut rendered = Vec::new();
    for p in &pages {
        let md = match &p.generated {
            Some(md) => md.clone(),
            None => match std::fs::read_to_string(&p.md_path) {
                Ok(t) => t,
                Err(e) => {
                    errors.push(format!("{}: {e}", p.md_path.display()));
                    String::new()
                }
            },
        };
        let md = if p.extra.is_empty() {
            md
        } else {
            format!("{}\n\n{}", md.trim_end(), p.extra)
        };
        let base = p.md_path.parent().unwrap_or(&manual);
        let r = ctx.render(&md, base, &p.url);
        for e in &r.errors {
            errors.push(format!(
                "{}: {e}",
                p.md_path
                    .strip_prefix(&repo)
                    .unwrap_or(&p.md_path)
                    .display()
            ));
        }
        rendered.push(r);
    }

    // Write each page.
    let mut search = Vec::new();
    for (i, (p, r)) in pages.iter().zip(&rendered).enumerate() {
        let title = if r.title.is_empty() {
            p.nav_title.clone()
        } else {
            r.title.clone()
        };
        let html = layout(&pages, &rendered, i, &title, r, &base_url);
        let dir = out.join(&p.url);
        std::fs::create_dir_all(&dir).expect("page folder");
        std::fs::write(dir.join("index.html"), html).expect("write page");
        for (id, heading, text) in &r.sections {
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            if heading.is_empty() && text.is_empty() {
                continue;
            }
            let url = if id.is_empty() {
                p.url.clone()
            } else {
                format!("{}#{id}", p.url)
            };
            let short: String = text.chars().take(360).collect();
            search.push(serde_json::json!({ "p": title, "h": heading, "u": url, "t": short, "s": p.section }));
        }
    }
    std::fs::write(
        out.join("search.json"),
        serde_json::to_string(&search).expect("json"),
    )
    .expect("write search.json");
    std::fs::write(out.join("manual.css"), include_str!("../assets/manual.css")).expect("css");
    std::fs::write(out.join("manual.js"), include_str!("../assets/manual.js")).expect("js");
    let mut sitemap = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for p in &pages {
        let _ = writeln!(sitemap, "  <url><loc>{base_url}{}</loc></url>", p.url);
    }
    sitemap.push_str("</urlset>\n");
    std::fs::write(out.join("sitemap.xml"), sitemap).expect("sitemap");
    println!(
        "{} pages, {} search entries, in {}",
        pages.len(),
        search.len(),
        out.display()
    );
    if !errors.is_empty() {
        for e in &errors {
            eprintln!("error: {e}");
        }
        std::process::exit(1);
    }
}

fn nav(pages: &[Page], rendered: &[markdown::Rendered], current: usize) -> String {
    let _ = rendered;
    let mut html = String::new();
    let mut section = None;
    let cur = &pages[current];
    let link = |p: &Page, i: usize| {
        format!(
            "<a href=\"{}\"{}>{}</a>",
            rel(&cur.url, &p.url),
            if i == current {
                " aria-current=\"page\""
            } else {
                ""
            },
            escape(&p.nav_title)
        )
    };
    for (i, p) in pages.iter().enumerate() {
        if p.parent.is_some() {
            continue;
        }
        if section.as_deref() != Some(p.section.as_str()) {
            if section.is_some() {
                html.push_str("</ul>");
            }
            let _ = write!(
                html,
                "<div class=\"nav-section\">{}</div><ul>",
                escape(&p.section)
            );
            section = Some(p.section.clone());
        }
        let children: Vec<usize> = (0..pages.len())
            .filter(|&c| pages[c].parent == Some(i))
            .collect();
        if children.is_empty() {
            let _ = write!(html, "<li>{}</li>", link(p, i));
            continue;
        }
        let open = current == i || children.contains(&current);
        let _ = write!(
            html,
            "<li><details{}><summary>{}</summary><ul>",
            if open { " open" } else { "" },
            link(p, i)
        );
        let mut group = String::new();
        for c in children {
            if pages[c].group != group && !pages[c].group.is_empty() {
                group = pages[c].group.clone();
                let _ = write!(html, "<li class=\"nav-group\">{}</li>", escape(&group));
            }
            let _ = write!(html, "<li>{}</li>", link(&pages[c], c));
        }
        html.push_str("</ul></details></li>");
    }
    html.push_str("</ul>");
    html
}

fn layout(
    pages: &[Page],
    rendered: &[markdown::Rendered],
    i: usize,
    title: &str,
    r: &markdown::Rendered,
    base_url: &str,
) -> String {
    let p = &pages[i];
    let root = rel(&p.url, "");
    let site = format!("{root}../");
    let description = if r.description.is_empty() {
        format!("{title}, in the PeroxIDE manual.")
    } else {
        let d: String = r.description.chars().take(158).collect();
        if r.description.chars().count() > 158 {
            format!("{}…", d.trim_end())
        } else {
            d
        }
    };
    let full_title = if p.url.is_empty() {
        "PeroxIDE Manual".to_owned()
    } else {
        format!("{title} · PeroxIDE Manual")
    };
    let toc: String = if r.toc.len() >= 2 {
        let items: String = r
            .toc
            .iter()
            .map(|(lv, id, text)| {
                format!(
                    "<li class=\"l{lv}\"><a href=\"#{id}\">{}</a></li>",
                    escape(text)
                )
            })
            .collect();
        format!(
            "<nav class=\"toc\" aria-label=\"On this page\"><div class=\"toc-title\">On this page</div><ul>{items}</ul></nav>"
        )
    } else {
        String::new()
    };
    let prev = i.checked_sub(1).map(|j| (j, &pages[j]));
    let next = pages.get(i + 1).map(|n| (i + 1, n));
    let pn = |x: Option<(usize, &Page)>, label: &str, class: &str| {
        x.map(|(_, q)| {
            format!(
                "<a class=\"{class}\" href=\"{}\"><span>{label}</span>{}</a>",
                rel(&p.url, &q.url),
                escape(&q.nav_title)
            )
        })
        .unwrap_or_default()
    };
    let edit = match &p.generated {
        Some(_) => String::new(),
        None => {
            let src = p.md_path.to_string_lossy();
            let at = src.find("docs/manual/").unwrap_or(0);
            format!(
                "<a class=\"edit\" href=\"{GITHUB}/blob/main/{}\">Edit this page on GitHub</a>",
                &src[at..]
            )
        }
    };
    let crumbs = if p.section.is_empty() {
        String::new()
    } else {
        format!("<div class=\"crumbs\">{}</div>", escape(&p.section))
    };
    let ld = serde_json::json!({
        "@context": "https://schema.org",
        "@type": "TechArticle",
        "headline": title,
        "description": description,
        "url": format!("{base_url}{}", p.url),
        "isPartOf": { "@type": "WebSite", "name": "PeroxIDE Manual", "url": base_url },
    });
    format!(
        r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{t}</title>
<meta name="description" content="{d}">
<link rel="canonical" href="{base_url}{url}">
<meta property="og:type" content="article">
<meta property="og:title" content="{t}">
<meta property="og:description" content="{d}">
<meta property="og:url" content="{base_url}{url}">
<meta property="og:site_name" content="PeroxIDE">
<meta name="color-scheme" content="light dark">
<link rel="icon" type="image/png" href="{site}img/icon-64.png">
<link rel="stylesheet" href="{root}manual.css">
<script type="application/ld+json">{ld}</script>
</head>
<body data-root="{root}">
<header class="top">
  <button class="menu" type="button" aria-label="Show the contents" aria-expanded="false"><svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 6h16M4 12h16M4 18h16"/></svg></button>
  <a class="brand" href="{site}"><img src="{site}img/icon-64.png" alt="" width="28" height="28">PeroxIDE</a>
  <a class="brand-sub" href="{root}">Manual</a>
  <div class="search">
    <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
    <input type="search" id="q" placeholder="Search the manual" aria-label="Search the manual" autocomplete="off" spellcheck="false">
    <kbd>/</kbd>
    <div class="results" id="results" role="listbox" hidden></div>
  </div>
  <nav class="links"><a href="{site}download/">Download</a><a href="{GITHUB}">GitHub</a></nav>
</header>
<div class="shell">
<aside class="sidebar" id="sidebar"><nav aria-label="Manual">{nav}</nav></aside>
<main class="content">
{crumbs}
<article>
{body}
</article>
<div class="pager">{prev}{next}</div>
<footer>{edit}<span>PeroxIDE · free and open source</span></footer>
</main>
{toc}
</div>
<script src="{root}manual.js" defer></script>
</body>
</html>
"##,
        t = escape(&full_title),
        d = escape(&description),
        url = p.url,
        nav = nav(pages, rendered, i),
        body = r.html,
        prev = pn(prev, "Previous", "prev"),
        next = pn(next, "Next", "next"),
    )
}
