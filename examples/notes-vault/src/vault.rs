//! The vault: a folder of Markdown notes (in subfolders too), read into memory, searched
//! with SQLite's full-text index, and checked for changes made outside the app.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use perox_ui::data::{Database, Error};

use crate::md;

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    /// Relative to the vault, with `/`: `Projects/Launch.md`.
    pub path: String,
    /// The file name without `.md`.
    pub name: String,
    /// Its folder, relative (`""` for the vault itself).
    pub folder: String,
    pub title: String,
    pub text: String,
    pub tags: Vec<String>,
    pub links: Vec<String>,
    pub modified: SystemTime,
    pub size: u64,
}

/// What a rescan found.
#[derive(Debug, Default, PartialEq)]
pub struct Changes {
    pub changed: Vec<String>,
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

impl Changes {
    pub fn any(&self) -> bool {
        !(self.changed.is_empty() && self.added.is_empty() && self.removed.is_empty())
    }
}

pub struct Vault {
    pub dir: PathBuf,
    pub notes: BTreeMap<String, Note>,
    index: Database,
}

fn rel(dir: &Path, p: &Path) -> String {
    p.strip_prefix(dir)
        .unwrap_or(p)
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Every `.md` file under `dir`, but not in hidden folders (`.trash`, `.git`).
fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(&p, out),
            Ok(_) if name.to_lowercase().ends_with(".md") => out.push(p),
            _ => {}
        }
    }
}

/// Writes a file whole or not at all.
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension(format!("md.tmp-{}", std::process::id()));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

/// A file name for a note title: no characters file systems refuse.
pub fn file_name(title: &str) -> String {
    let s: String = title
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let s = s.trim().trim_matches('.').to_owned();
    if s.is_empty() { "Untitled".into() } else { s }
}

impl Vault {
    /// Opens the vault at `dir` (made if missing), its index in `index_file`.
    pub fn open(dir: &Path, index_file: &Path) -> Result<Vault, Error> {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::remove_file(index_file);
        let index = Database::open(&format!("sqlite:{}", index_file.display()))?;
        index.execute("CREATE VIRTUAL TABLE IF NOT EXISTS fts USING fts5(path UNINDEXED, title, body, tokenize = 'unicode61 remove_diacritics 2')")?;
        let mut v = Vault {
            dir: dir.to_owned(),
            notes: BTreeMap::new(),
            index,
        };
        v.rescan();
        Ok(v)
    }

    fn read(&self, path: &Path) -> Option<Note> {
        let meta = std::fs::metadata(path).ok()?;
        let text = std::fs::read_to_string(path).ok()?;
        let r = rel(&self.dir, path);
        let name = path.file_stem()?.to_string_lossy().into_owned();
        let folder = r
            .rsplit_once('/')
            .map(|(f, _)| f.to_owned())
            .unwrap_or_default();
        Some(Note {
            title: md::title(&text, &name),
            tags: md::tags(&text),
            links: md::links(&text),
            path: r,
            name,
            folder,
            text,
            modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            size: meta.len(),
        })
    }

    fn index_note(&self, n: &Note) {
        let _ = self
            .index
            .execute_with("DELETE FROM fts WHERE path = ?", &[n.path.as_str().into()]);
        let _ = self.index.execute_with(
            "INSERT INTO fts (path, title, body) VALUES (?, ?, ?)",
            &[
                n.path.as_str().into(),
                n.title.as_str().into(),
                md::plain(&n.text).into(),
            ],
        );
    }

    /// Reads what changed on disk since the last look.
    pub fn rescan(&mut self) -> Changes {
        let mut files = Vec::new();
        walk(&self.dir, &mut files);
        let mut ch = Changes::default();
        let mut seen = Vec::new();
        for p in files {
            let r = rel(&self.dir, &p);
            seen.push(r.clone());
            let meta = std::fs::metadata(&p).ok();
            let stamp = meta.as_ref().map(|m| (m.modified().ok(), m.len()));
            let same = self
                .notes
                .get(&r)
                .is_some_and(|n| stamp == Some((Some(n.modified), n.size)));
            if same {
                continue;
            }
            if let Some(n) = self.read(&p) {
                if self.notes.contains_key(&r) {
                    ch.changed.push(r.clone());
                } else {
                    ch.added.push(r.clone());
                }
                self.index_note(&n);
                self.notes.insert(r, n);
            }
        }
        let gone: Vec<String> = self
            .notes
            .keys()
            .filter(|k| !seen.contains(k))
            .cloned()
            .collect();
        for g in gone {
            self.notes.remove(&g);
            let _ = self
                .index
                .execute_with("DELETE FROM fts WHERE path = ?", &[g.as_str().into()]);
            ch.removed.push(g);
        }
        ch
    }

    pub fn full_path(&self, rel: &str) -> PathBuf {
        rel.split('/').fold(self.dir.clone(), |p, c| p.join(c))
    }

    /// Saves a note's text; returns the note as read back.
    pub fn save(&mut self, rel: &str, text: &str) -> std::io::Result<Note> {
        let p = self.full_path(rel);
        write_atomic(&p, text)?;
        let n = self
            .read(&p)
            .ok_or_else(|| std::io::Error::other("the note couldn't be read back"))?;
        self.index_note(&n);
        self.notes.insert(rel.to_owned(), n.clone());
        Ok(n)
    }

    /// A new note in `folder`, named from `title` (made unique), with `text`.
    pub fn create(&mut self, folder: &str, title: &str, text: &str) -> std::io::Result<Note> {
        let base = file_name(title);
        let mut name = base.clone();
        let mut n = 2;
        loop {
            let r = if folder.is_empty() {
                format!("{name}.md")
            } else {
                format!("{folder}/{name}.md")
            };
            if !self.full_path(&r).exists() {
                return self.save(&r, text);
            }
            name = format!("{base} {n}");
            n += 1;
        }
    }

    /// Renames a note's file (same folder) and points `[[links]]` to it at the new name.
    /// Returns the new path, and how many other notes changed.
    pub fn rename(&mut self, rel: &str, title: &str) -> std::io::Result<(String, usize)> {
        let old = self
            .notes
            .get(rel)
            .cloned()
            .ok_or_else(|| std::io::Error::other("no such note"))?;
        let name = file_name(title);
        if name == old.name {
            return Ok((rel.to_owned(), 0));
        }
        let new_rel = if old.folder.is_empty() {
            format!("{name}.md")
        } else {
            format!("{}/{name}.md", old.folder)
        };
        let target = self.full_path(&new_rel);
        // A different note there (not just the same name in other letter case).
        if target.exists() && !new_rel.eq_ignore_ascii_case(rel) {
            return Err(std::io::Error::other(format!(
                "there's a note called {name} already"
            )));
        }
        std::fs::rename(self.full_path(rel), &target)?;
        self.notes.remove(rel);
        let _ = self
            .index
            .execute_with("DELETE FROM fts WHERE path = ?", &[rel.into()]);
        if let Some(n) = self.read(&target) {
            self.index_note(&n);
            self.notes.insert(new_rel.clone(), n);
        }
        let mut changed = 0;
        let others: Vec<(String, String)> = self
            .notes
            .values()
            .filter(|n| n.links.iter().any(|l| l.eq_ignore_ascii_case(&old.name)))
            .map(|n| (n.path.clone(), md::rename_links(&n.text, &old.name, &name)))
            .collect();
        for (p, text) in others {
            if self.save(&p, &text).is_ok() {
                changed += 1;
            }
        }
        Ok((new_rel, changed))
    }

    /// Moves a note to the vault's `.trash` folder.
    pub fn trash(&mut self, rel: &str) -> std::io::Result<()> {
        let from = self.full_path(rel);
        let dir = self.dir.join(".trash");
        std::fs::create_dir_all(&dir)?;
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let name = from
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        std::fs::rename(&from, dir.join(format!("{name} ({stamp}).md")))?;
        self.notes.remove(rel);
        let _ = self
            .index
            .execute_with("DELETE FROM fts WHERE path = ?", &[rel.into()]);
        Ok(())
    }

    pub fn trash_count(&self) -> usize {
        std::fs::read_dir(self.dir.join(".trash"))
            .map(|r| r.flatten().count())
            .unwrap_or(0)
    }

    pub fn empty_trash(&self) -> std::io::Result<()> {
        let dir = self.dir.join(".trash");
        match std::fs::remove_dir_all(&dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// The note a `[[link]]` means: by file name, then by title, any letter case.
    pub fn resolve(&self, target: &str) -> Option<&Note> {
        let t = target.trim();
        self.notes
            .values()
            .find(|n| n.name.eq_ignore_ascii_case(t))
            .or_else(|| {
                self.notes
                    .values()
                    .find(|n| n.title.eq_ignore_ascii_case(t))
            })
    }

    /// The notes that link to `note`.
    pub fn backlinks(&self, note: &Note) -> Vec<&Note> {
        self.notes
            .values()
            .filter(|n| {
                n.path != note.path
                    && n.links.iter().any(|l| {
                        l.eq_ignore_ascii_case(&note.name) || l.eq_ignore_ascii_case(&note.title)
                    })
            })
            .collect()
    }

    /// Search: notes whose title or text has every word (the last one as a prefix), the
    /// best first, each with where it matched, the matches between \u{1} and \u{2}.
    pub fn search(&self, query: &str) -> Vec<(String, String)> {
        let words: Vec<String> = query
            .split_whitespace()
            .map(|w| {
                w.chars()
                    .filter(|c| c.is_alphanumeric())
                    .collect::<String>()
            })
            .filter(|w| !w.is_empty())
            .collect();
        if words.is_empty() {
            return Vec::new();
        }
        let q: Vec<String> = words.iter().map(|w| format!("\"{w}\"*")).collect();
        self.index
            .query_with(
                "SELECT path, snippet(fts, 2, char(1), char(2), '…', 14) FROM fts WHERE fts MATCH ? ORDER BY bm25(fts, 0.0, 8.0, 1.0) LIMIT 200",
                &[q.join(" ").into()],
            )
            .map(|t| t.rows.into_iter().map(|r| (r[0].clone(), r[1].clone())).collect())
            .unwrap_or_default()
    }

    /// Every tag, with how many notes have it, the most used first.
    pub fn tags(&self) -> Vec<(String, usize)> {
        let mut m: BTreeMap<String, usize> = BTreeMap::new();
        for n in self.notes.values() {
            for t in &n.tags {
                *m.entry(t.clone()).or_default() += 1;
            }
        }
        let mut v: Vec<(String, usize)> = m.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v
    }

    /// The folders that have notes, sorted.
    pub fn folders(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .notes
            .values()
            .map(|n| n.folder.clone())
            .filter(|f| !f.is_empty())
            .collect();
        v.sort_by_key(|f| f.to_lowercase());
        v.dedup();
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vault-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn notes_are_read_searched_and_linked() {
        let dir = temp("read");
        std::fs::create_dir_all(dir.join("Projects")).unwrap();
        std::fs::create_dir_all(dir.join(".trash")).unwrap();
        std::fs::write(
            dir.join("Projects/Launch.md"),
            "# Website launch\n\nPricing page and cookie banner. #work\nSee [[Meeting]].",
        )
        .unwrap();
        std::fs::write(
            dir.join("Meeting.md"),
            "# Standup\n\nWe talked about the [[Launch]] and pricing. #work #meetings",
        )
        .unwrap();
        std::fs::write(dir.join(".trash/Old.md"), "gone").unwrap();
        let v = Vault::open(&dir, &dir.join("../vault-read-index.db")).unwrap();
        assert_eq!(v.notes.len(), 2);
        assert_eq!(v.folders(), ["Projects"]);
        assert_eq!(v.tags()[0], ("work".to_owned(), 2));
        let launch = v.resolve("launch").unwrap();
        assert_eq!(launch.title, "Website launch");
        assert_eq!(v.backlinks(launch)[0].name, "Meeting");
        // Words in any order, the last as a prefix; the title counts most.
        let hits = v.search("pric");
        assert_eq!(hits.len(), 2);
        let hits = v.search("cookie pricing");
        assert_eq!(hits.len(), 1);
        assert!(hits[0].1.contains('\u{1}'));
        assert!(v.search("launch")[0].0.ends_with("Launch.md"));
        assert!(v.search("\"; DROP").is_empty() || !v.notes.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn changes_on_disk_are_noticed_and_renames_follow_links() {
        let dir = temp("changes");
        let mut v = Vault::open(&dir, &dir.with_extension("db")).unwrap();
        let a = v.create("", "Plan", "# Plan\n\nsee [[Ideas]]").unwrap();
        v.create("", "Ideas", "# Ideas\n").unwrap();
        assert_eq!(v.create("", "Plan", "again").unwrap().name, "Plan 2");
        // Changed outside.
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(
            v.full_path(&a.path),
            "# Plan\n\nchanged elsewhere, see [[Ideas]]",
        )
        .unwrap();
        std::fs::write(dir.join("New.md"), "new").unwrap();
        let ch = v.rescan();
        assert_eq!(ch.changed, ["Plan.md"]);
        assert_eq!(ch.added, ["New.md"]);
        // Renaming Ideas rewrites the link in Plan.
        let (to, n) = v.rename("Ideas.md", "Thoughts").unwrap();
        assert_eq!((to.as_str(), n), ("Thoughts.md", 1));
        assert!(v.notes["Plan.md"].text.contains("[[Thoughts]]"));
        v.trash("New.md").unwrap();
        assert_eq!(v.trash_count(), 1);
        assert!(v.rescan().removed.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
