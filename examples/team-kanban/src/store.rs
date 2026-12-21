//! Boards as files in a folder: `<id>.kanban.json`, one per board. The folder can be
//! one Dropbox, iCloud Drive, OneDrive or Syncthing keeps in step between people and
//! devices: saving merges with what's on disk first, and [`Store::poll`] notices files
//! other devices changed.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::board::Board;

const SUFFIX: &str = ".kanban.json";

/// The app's own settings (kept beside, not in, the boards folder).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub name: String,
    /// The folder boards are kept in, when it isn't the app's own.
    pub folder: Option<PathBuf>,
    /// This device, in what it changes.
    pub device: String,
    pub last_board: String,
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        let mut s: Settings = std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        if s.device.is_empty() {
            s.device = crate::board::new_id("dev");
        }
        s
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        write_atomic(
            path,
            serde_json::to_string_pretty(self)
                .unwrap_or_default()
                .as_bytes(),
        )
    }
}

/// Writes a file whole or not at all: another device (or the sync program) never sees
/// half of it.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}

/// A board and the file it's in.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub board: Board,
    pub path: PathBuf,
    /// What the file held when last read or written (a fingerprint of it). Not its
    /// modification time: two devices' saves can land in the same tick of the file
    /// system's clock (a second, on some shared and synced folders), and the second would
    /// go unnoticed.
    pub seen: Option<u64>,
}

pub struct Store {
    pub dir: PathBuf,
    pub boards: Vec<Loaded>,
}

fn fingerprint(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

fn file_fingerprint(p: &Path) -> Option<u64> {
    std::fs::read(p).ok().map(|b| fingerprint(&b))
}

fn read(p: &Path) -> Option<Board> {
    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
}

/// What [`Store::poll`] found.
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

impl Store {
    /// The boards in `dir` (made if it's missing).
    pub fn open(dir: &Path) -> std::io::Result<Store> {
        std::fs::create_dir_all(dir)?;
        let mut s = Store {
            dir: dir.to_owned(),
            boards: Vec::new(),
        };
        s.poll();
        Ok(s)
    }

    fn files(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.to_string_lossy().ends_with(SUFFIX))
            .collect();
        v.sort();
        v
    }

    pub fn path_for(&self, board: &Board) -> PathBuf {
        let id: String = board
            .id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        self.dir.join(format!("{id}{SUFFIX}"))
    }

    pub fn get(&self, id: &str) -> Option<&Board> {
        self.boards
            .iter()
            .find(|b| b.board.id == id)
            .map(|b| &b.board)
    }

    /// Saves a board: merged with the file's copy first (another device may have
    /// changed it), then written. Returns the merged board.
    pub fn save(&mut self, board: &Board) -> std::io::Result<Board> {
        let path = self
            .boards
            .iter()
            .find(|b| b.board.id == board.id)
            .map(|b| b.path.clone())
            .unwrap_or_else(|| self.path_for(board));
        let merged = match read(&path) {
            Some(disk) if disk.id == board.id => board.merge(&disk),
            _ => board.clone(),
        };
        let text = serde_json::to_string_pretty(&merged).map_err(std::io::Error::other)?;
        write_atomic(&path, text.as_bytes())?;
        let loaded = Loaded {
            board: merged.clone(),
            path: path.clone(),
            seen: Some(fingerprint(text.as_bytes())),
        };
        match self.boards.iter_mut().find(|b| b.board.id == board.id) {
            Some(b) => *b = loaded,
            None => self.boards.push(loaded),
        }
        Ok(merged)
    }

    pub fn delete(&mut self, id: &str) -> std::io::Result<()> {
        if let Some(i) = self.boards.iter().position(|b| b.board.id == id) {
            let b = self.boards.remove(i);
            match std::fs::remove_file(&b.path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        Ok(())
    }

    /// Reads what changed on disk since last time: boards other devices changed (merged
    /// with ours), added or deleted.
    pub fn poll(&mut self) -> Changes {
        let mut ch = Changes::default();
        let files = self.files();
        for path in &files {
            let t = file_fingerprint(path);
            match self.boards.iter_mut().find(|b| &b.path == path) {
                Some(b) if b.seen == t => {}
                Some(b) => {
                    if let Some(disk) = read(path) {
                        let merged = b.board.merge(&disk);
                        if merged != b.board {
                            ch.changed.push(merged.id.clone());
                        }
                        b.board = merged;
                    }
                    b.seen = t;
                }
                None => {
                    if let Some(disk) = read(path) {
                        // The same board under another file name (copied): keep one.
                        if self.boards.iter().any(|b| b.board.id == disk.id) {
                            continue;
                        }
                        ch.added.push(disk.id.clone());
                        self.boards.push(Loaded {
                            board: disk,
                            path: path.clone(),
                            seen: t,
                        });
                    }
                }
            }
        }
        let before = self.boards.len();
        self.boards.retain(|b| {
            let keep = files.contains(&b.path);
            if !keep {
                ch.removed.push(b.board.id.clone());
            }
            keep
        });
        debug_assert!(self.boards.len() + ch.removed.len() == before);
        self.boards.sort_by_key(|b| b.board.name.to_lowercase());
        ch
    }

    /// Copies every board into `dir` (merging with any there) and keeps them there.
    pub fn move_to(&mut self, dir: &Path) -> std::io::Result<()> {
        let boards: Vec<Board> = self.boards.iter().map(|b| b.board.clone()).collect();
        let mut next = Store::open(dir)?;
        for b in &boards {
            next.save(b)?;
        }
        next.poll();
        *self = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Card, Stamp, new_board};

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kanban-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn two_devices_sharing_a_folder_see_each_others_changes() {
        let dir = temp("share");
        let mut a = Store::open(&dir).unwrap();
        let mut b = Store::open(&dir).unwrap();
        let mut board = new_board("Shared", "#000", 0, "Ann", "devA");
        let col = board.columns()[0].id.clone();
        board = a.save(&board).unwrap();
        // B finds it.
        let ch = b.poll();
        assert_eq!(ch.added, vec![board.id.clone()]);
        // Both add a card without having seen the other's.
        let mut on_a = a.get(&board.id).unwrap().clone();
        on_a.cards.push(Card {
            id: "x".into(),
            column: col.clone(),
            title: "from A".into(),
            stamp: Stamp::new("devA"),
            ..Default::default()
        });
        let mut on_b = b.get(&board.id).unwrap().clone();
        on_b.cards.push(Card {
            id: "y".into(),
            column: col.clone(),
            title: "from B".into(),
            stamp: Stamp::new("devB"),
            ..Default::default()
        });
        let saved_a = a.save(&on_a).unwrap();
        let path = a.path_for(&saved_a);
        let a_time = std::fs::metadata(&path).unwrap().modified().unwrap();
        let merged = b.save(&on_b).unwrap();
        assert_eq!(merged.cards_in(&col).len(), 2, "B's save kept A's card");
        // A picks up B's card, also when B's save has the same modification time as A's
        // (both in one tick of the file system's clock).
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(a_time)
            .unwrap();
        assert_eq!(a.poll().changed, vec![board.id.clone()]);
        assert_eq!(a.get(&board.id).unwrap().cards_in(&col).len(), 2);
        // A deletes the board; B sees it go.
        a.delete(&board.id).unwrap();
        assert_eq!(b.poll().removed, vec![board.id.clone()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_get_a_device_and_round_trip() {
        let dir = temp("settings");
        let p = dir.join("settings.json");
        let mut s = Settings::load(&p);
        assert!(!s.device.is_empty());
        s.name = "Ann".into();
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p), s);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
