//! What the app keeps besides the photos themselves: the folders, favourites, albums and
//! turns. The photos are never changed: a turn is applied when they're shown.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Album {
    pub name: String,
    pub photos: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    pub folders: Vec<PathBuf>,
    pub favorites: BTreeSet<PathBuf>,
    pub albums: Vec<Album>,
    /// Quarter turns clockwise, per photo.
    pub turns: BTreeMap<PathBuf, u8>,
}

impl Store {
    pub fn load(path: &Path) -> Store {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let tmp = path.with_extension("tmp");
        std::fs::write(
            &tmp,
            serde_json::to_string_pretty(self).map_err(std::io::Error::other)?,
        )?;
        std::fs::rename(tmp, path)
    }

    pub fn turns(&self, p: &Path) -> u8 {
        self.turns.get(p).copied().unwrap_or(0)
    }

    pub fn turn(&mut self, p: &Path) {
        let t = (self.turns(p) + 1) % 4;
        if t == 0 {
            self.turns.remove(p);
        } else {
            self.turns.insert(p.to_owned(), t);
        }
    }

    /// Adds photos to the album called `name` (made if new). How many were new to it.
    pub fn add_to(&mut self, name: &str, photos: &[PathBuf]) -> usize {
        let i = match self
            .albums
            .iter()
            .position(|a| a.name.eq_ignore_ascii_case(name))
        {
            Some(i) => i,
            None => {
                self.albums.push(Album {
                    name: name.to_owned(),
                    photos: Vec::new(),
                });
                self.albums.len() - 1
            }
        };
        let a = &mut self.albums[i];
        let mut n = 0;
        for p in photos {
            if !a.photos.contains(p) {
                a.photos.push(p.clone());
                n += 1;
            }
        }
        n
    }

    /// A photo gone (deleted, or its file moved): out of favourites, albums and turns.
    pub fn forget(&mut self, p: &Path) {
        self.favorites.remove(p);
        self.turns.remove(p);
        for a in &mut self.albums {
            a.photos.retain(|x| x != p);
        }
    }
}

/// Moves a photo to the `.trash` folder beside its library folder's root (hidden from
/// the library; the system's file manager still sees it).
pub fn trash(p: &Path, folders: &[PathBuf]) -> std::io::Result<PathBuf> {
    let root = folders
        .iter()
        .find(|f| p.starts_with(f))
        .cloned()
        .or_else(|| p.parent().map(Path::to_owned))
        .unwrap_or_default();
    let dir = root.join(".trash");
    std::fs::create_dir_all(&dir)?;
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut to = dir.join(&name);
    let mut n = 2;
    while to.exists() {
        to = dir.join(format!("{n} {name}"));
        n += 1;
    }
    std::fs::rename(p, &to)
        .or_else(|_| std::fs::copy(p, &to).and_then(|_| std::fs::remove_file(p)))?;
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn albums_turns_and_the_trash() {
        let mut s = Store::default();
        let a = PathBuf::from("/p/a.jpg");
        assert_eq!(s.add_to("Trip", &[a.clone(), a.clone()]), 1);
        assert_eq!(s.add_to("trip", std::slice::from_ref(&a)), 0);
        assert_eq!(s.albums.len(), 1);
        s.turn(&a);
        s.turn(&a);
        assert_eq!(s.turns(&a), 2);
        s.turn(&a);
        s.turn(&a);
        assert!(s.turns.is_empty());
        s.favorites.insert(a.clone());
        s.forget(&a);
        assert!(s.favorites.is_empty() && s.albums[0].photos.is_empty());
        let dir = std::env::temp_dir().join(format!("photo-trash-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("2024")).unwrap();
        let f = dir.join("2024/x.jpg");
        std::fs::write(&f, b"1").unwrap();
        let to = trash(&f, std::slice::from_ref(&dir)).unwrap();
        assert_eq!(to, dir.join(".trash/x.jpg"));
        std::fs::write(&f, b"2").unwrap();
        assert_eq!(
            trash(&f, std::slice::from_ref(&dir)).unwrap(),
            dir.join(".trash/2 x.jpg")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
