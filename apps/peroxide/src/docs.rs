//! Open documents: each is a file with an editor.

use std::path::{Path, PathBuf};

use perox_editor::EditorState;
use perox_editor::syntax::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DocId(pub u64);

/// A `.slint` file, which opens in the designer.
pub fn is_form(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "slint")
}

#[derive(Debug)]
pub struct OpenDoc {
    pub id: DocId,
    pub path: PathBuf,
    pub editor: EditorState,
    /// `.slint` files: the designer, and whether it's showing (else the source is).
    pub designer: Option<Box<perox_designer::Designer>>,
    pub design_view: bool,
    /// What the file held when it was last read or written here (a hash): a save over
    /// a file that has changed since (another program, another PeroxIDE window) asks
    /// first, rather than silently replacing that change.
    pub on_disk: u64,
}

/// A hash of a file's contents.
pub fn content_hash(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// Why a save didn't happen: the file changed on disk since it was read here.
pub const CHANGED_ON_DISK: &str = "changed on disk";

impl OpenDoc {
    pub fn title(&self) -> String {
        let name = self
            .path
            .file_name()
            .map_or_else(|| "untitled".into(), |n| n.to_string_lossy().into_owned());
        if self.editor.core.doc.is_dirty() {
            format!("● {name}")
        } else {
            name
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.editor.core.doc.is_dirty()
    }
}

#[derive(Debug, Default)]
pub struct Docs {
    pub list: Vec<OpenDoc>,
    next: u64,
}

impl Docs {
    /// The open document for `path`, however it's spelled: documents are kept under their
    /// path with links resolved (Android's /data/user/0 is a link to /data/data).
    pub fn by_path(&self, path: &Path) -> Option<DocId> {
        if let Some(d) = self.list.iter().find(|d| d.path == path) {
            return Some(d.id);
        }
        let c = perox_build::canonical(path);
        self.list.iter().find(|d| d.path == c).map(|d| d.id)
    }

    pub fn get(&self, id: DocId) -> Option<&OpenDoc> {
        self.list.iter().find(|d| d.id == id)
    }

    pub fn get_mut(&mut self, id: DocId) -> Option<&mut OpenDoc> {
        self.list.iter_mut().find(|d| d.id == id)
    }

    /// Opens a file (or returns the already-open one). `true` if newly opened.
    pub fn open(&mut self, path: &Path) -> Result<(DocId, bool), String> {
        // One document per file, under its real path: the same file reached through a
        // link (Android's /data/user/0 → /data/data) opened a second tab of it.
        let path = &perox_build::canonical(path);
        if let Some(id) = self.by_path(path) {
            return Ok((id, false));
        }
        let bytes =
            std::fs::read(path).map_err(|e| format!("Couldn't open {}: {e}", path.display()))?;
        let on_disk = content_hash(&bytes);
        let text = String::from_utf8(bytes)
            .map_err(|_| format!("{} isn't UTF-8 text.", path.display()))?;
        self.next += 1;
        let id = DocId(self.next);
        self.list.push(OpenDoc {
            id,
            path: path.to_owned(),
            editor: EditorState::new(&text, Lang::from_path(path)),
            designer: is_form(path).then(|| {
                let mut d = perox_designer::Designer::new();
                // Typing in an inspector field compiles the form once the typing pauses.
                d.edit_debounce = std::time::Duration::from_millis(150);
                Box::new(d)
            }),
            design_view: is_form(path),
            on_disk,
        });
        Ok((id, true))
    }

    /// Saves, unless the file has changed on disk since it was read or written here
    /// (then the error names it and says CHANGED_ON_DISK; [`Docs::save_over`] saves
    /// anyway). A file deleted meanwhile is simply written again.
    pub fn save(&mut self, id: DocId) -> Result<PathBuf, String> {
        if self.changed_on_disk(id) {
            let doc = self.get(id).ok_or("No such document.")?;
            let name = doc
                .path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            return Err(format!(
                "{name} {CHANGED_ON_DISK} since it was opened or last saved here (another program or window changed it). Not saved: overwrite that change, or reload the file."
            ));
        }
        self.save_over(id)
    }

    /// Whether the file on disk differs from what was last read or written here.
    pub fn changed_on_disk(&self, id: DocId) -> bool {
        let Some(doc) = self.get(id) else {
            return false;
        };
        std::fs::read(&doc.path).is_ok_and(|b| content_hash(&b) != doc.on_disk)
    }

    /// Saves whatever is on disk now (the person chose to overwrite).
    pub fn save_over(&mut self, id: DocId) -> Result<PathBuf, String> {
        let doc = self.get_mut(id).ok_or("No such document.")?;
        let text = doc.editor.core.text();
        crate::atomic::write(&doc.path, text.as_bytes())
            .map_err(|e| format!("Couldn't save {}: {e}", doc.path.display()))?;
        doc.on_disk = content_hash(text.as_bytes());
        doc.editor.core.doc.mark_saved();
        Ok(doc.path.clone())
    }

    /// Replaces the editor's text with the file's (the person chose to reload).
    pub fn reload(&mut self, id: DocId) -> Result<(), String> {
        let doc = self.get_mut(id).ok_or("No such document.")?;
        let bytes = std::fs::read(&doc.path)
            .map_err(|e| format!("Couldn't read {}: {e}", doc.path.display()))?;
        let text = String::from_utf8(bytes)
            .map_err(|_| format!("{} isn't UTF-8 text.", doc.path.display()))?;
        doc.editor.set_text(&text);
        doc.editor.core.doc.mark_saved();
        doc.on_disk = content_hash(text.as_bytes());
        Ok(())
    }

    pub fn close(&mut self, id: DocId) -> Option<OpenDoc> {
        let i = self.list.iter().position(|d| d.id == id)?;
        Some(self.list.remove(i))
    }
}

#[cfg(test)]
mod save_tests {
    use super::*;

    /// The same file reached through a link (Android's /data/user/0 is a link to
    /// /data/data) is one document, not a second tab of it.
    #[cfg(unix)]
    #[test]
    fn a_file_reached_through_a_link_is_one_document() {
        let dir = std::env::temp_dir().join(format!("perox-docs-link-{}", std::process::id()));
        let real = dir.join("real");
        std::fs::create_dir_all(&real).unwrap();
        let link = dir.join("link");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&real, &link).unwrap();
        std::fs::write(
            real.join("form.slint"),
            "export component W inherits Window {}\n",
        )
        .unwrap();
        let mut docs = Docs::default();
        let (a, new_a) = docs.open(&link.join("form.slint")).unwrap();
        let (b, new_b) = docs.open(&real.join("form.slint")).unwrap();
        assert!(new_a && !new_b);
        assert_eq!(a, b);
        assert_eq!(docs.by_path(&link.join("form.slint")), Some(a));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_change_on_disk_is_never_saved_over_silently() {
        let dir = std::env::temp_dir().join(format!("perox-docs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.rs");
        std::fs::write(&f, "one\n").unwrap();
        let mut docs = Docs::default();
        let (id, _) = docs.open(&f).unwrap();
        // Our own saves don't count as changes.
        docs.get_mut(id).unwrap().editor.set_text("mine\n");
        docs.save(id).unwrap();
        docs.get_mut(id).unwrap().editor.set_text("mine again\n");
        docs.save(id).unwrap();
        // Another program writes it; our next save is refused, and the file kept.
        std::fs::write(&f, "theirs\n").unwrap();
        docs.get_mut(id).unwrap().editor.set_text("mine, third\n");
        let e = docs.save(id).unwrap_err();
        assert!(e.contains(CHANGED_ON_DISK), "{e}");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "theirs\n");
        // Overwriting is a choice; reloading takes theirs.
        docs.save_over(id).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "mine, third\n");
        std::fs::write(&f, "theirs again\n").unwrap();
        docs.reload(id).unwrap();
        assert_eq!(docs.get(id).unwrap().editor.core.text(), "theirs again\n");
        docs.save(id).unwrap();
        // A file deleted meanwhile is just written again.
        std::fs::remove_file(&f).unwrap();
        docs.save(id).unwrap();
        assert!(f.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
