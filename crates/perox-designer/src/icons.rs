//! An icon library for the apps people design: all of [Lucide](https://lucide.dev)
//! 0.460.0 (1,539 line icons, ISC licence, `icons/LICENSE-lucide`), searchable by name and
//! by the tags Lucide gives each (`money`, `finance`… for `wallet`).
//!
//! An icon goes into the app as an SVG file beside its form (`ui/images/wallet.svg`), drawn
//! in black lines, so `Image { colorize: … }` gives it any colour. The IDE's own icons
//! (`perox-icons`) are a separate, coloured set.

use std::path::Path;

/// `name \t tag,tag \t <inner SVG>` per line, made from lucide-static 0.460.0 (the npm
/// package, checked against the registry's checksum).
const SET: &str = include_str!("../icons/lucide-0.460.0.tsv");

/// The version the set comes from.
pub const VERSION: &str = "0.460.0";

/// One icon in the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Icon {
    pub name: &'static str,
    /// Comma-separated words it's also found by.
    pub tags: &'static str,
    body: &'static str,
}

impl Icon {
    /// The icon as a 24 × 24 SVG file: Lucide's lines, `stroke` (any SVG colour; black so
    /// Slint's `colorize` can recolour it) and `stroke_width` (Lucide's is 2).
    pub fn svg(&self, stroke: &str, stroke_width: f32) -> String {
        format!(
            "<!-- Lucide {VERSION} \"{}\" (ISC licence, https://lucide.dev) -->\n\
             <svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\" \
             fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{stroke_width}\" stroke-linecap=\"round\" \
             stroke-linejoin=\"round\">{}</svg>\n",
            self.name, self.body
        )
    }
}

/// Every icon, in name order.
pub fn all() -> impl Iterator<Item = Icon> {
    SET.lines().filter_map(|l| {
        let mut parts = l.splitn(3, '\t');
        Some(Icon {
            name: parts.next()?,
            tags: parts.next()?,
            body: parts.next()?,
        })
    })
}

/// The icon called `name` (`wallet`, `chevron-left`).
pub fn get(name: &str) -> Option<Icon> {
    all().find(|i| i.name == name)
}

/// Icons for `query` (words, any order), best first: a name that is the query, then
/// names that start with it, then names and tags that contain every word. An empty
/// query lists them all.
pub fn search(query: &str, limit: usize) -> Vec<Icon> {
    let q = query.trim().to_lowercase().replace(' ', "-");
    let words: Vec<String> = query
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    let mut scored: Vec<(u8, Icon)> = all()
        .filter_map(|i| {
            let rank = if q.is_empty() {
                3
            } else if i.name == q {
                0
            } else if i.name.starts_with(&q) {
                1
            } else if i.name.contains(&q) {
                2
            } else if words.iter().all(|w| {
                i.name.contains(w.as_str()) || i.tags.split(',').any(|t| t.contains(w.as_str()))
            }) {
                3
            } else {
                return None;
            };
            Some((rank, i))
        })
        .collect();
    scored.sort_by_key(|(rank, i)| (*rank, i.name.len(), i.name));
    scored.into_iter().take(limit).map(|(_, i)| i).collect()
}

/// Writes `icon` as `<form's folder>/images/<name>.svg` (once: an existing file of that
/// name is left as it is) and returns the path relative to the form's folder, for
/// [`crate::resources::image_url`].
pub fn add_to(icon: &Icon, form_dir: &Path) -> std::io::Result<String> {
    let dir = form_dir.join("images");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("{}.svg", icon.name));
    if !file.exists() {
        std::fs::write(&file, icon.svg("#000000", 2.0))?;
    }
    Ok(format!("images/{}.svg", icon.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_set_is_there_and_searchable() {
        assert_eq!(all().count(), 1539);
        let w = get("wallet").unwrap();
        assert!(w.tags.contains("money"));
        let svg = w.svg("#000000", 2.0);
        assert!(svg.starts_with("<!-- Lucide 0.460.0 \"wallet\""));
        assert!(svg.contains("<path d=\"M19 7V4"));
        // By name first, then by tag.
        assert_eq!(search("wallet", 5)[0].name, "wallet");
        assert!(search("money", 50).iter().any(|i| i.name == "wallet"));
        assert_eq!(search("chevron left", 3)[0].name, "chevron-left");
        assert!(search("zzzz-nothing", 5).is_empty());
        assert_eq!(search("", 10).len(), 10);
    }

    #[test]
    fn an_icon_goes_beside_the_form() {
        let dir = std::env::temp_dir().join(format!("perox-icons-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let rel = add_to(&get("rocket").unwrap(), &dir).unwrap();
        assert_eq!(rel, "images/rocket.svg");
        let text = std::fs::read_to_string(dir.join(&rel)).unwrap();
        assert!(text.contains("<svg") && text.contains("stroke=\"#000000\""));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
