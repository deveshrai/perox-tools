//! The music library: the audio files in a folder (and the folders inside it), their tags,
//! grouped into albums. Tags are kept in a cache file, so only new or changed files are
//! read again.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub year: Option<i32>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub seconds: f64,
    /// The file has a picture inside it.
    pub embedded_cover: bool,
    // For the cache: the file as it was when read.
    pub size: u64,
    pub modified: u64,
}

impl Track {
    pub fn album_key(&self) -> String {
        format!(
            "{}\u{1}{}",
            self.album_artist().to_lowercase(),
            self.album.to_lowercase()
        )
    }

    /// Who the album is by: the album artist, else the artist.
    pub fn album_artist(&self) -> &str {
        if self.album_artist.is_empty() {
            &self.artist
        } else {
            &self.album_artist
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Album {
    pub key: String,
    pub title: String,
    pub artist: String,
    pub year: Option<i32>,
    /// Its tracks, in disc and track order.
    pub tracks: Vec<usize>,
    pub seconds: f64,
}

fn stamp(path: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(path).ok()?;
    let t = m
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some((m.len(), t))
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 12 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(&p, out, depth + 1),
            Ok(_) if perox_ui::audio::is_audio(&p) => out.push(p),
            _ => {}
        }
    }
}

/// Reads the folder, using `cache` for files that haven't changed. `progress(done, total)`
/// is called as it goes. Runs on a background thread.
pub fn scan(dir: &Path, cache: &[Track], mut progress: impl FnMut(usize, usize)) -> Vec<Track> {
    let mut files = Vec::new();
    walk(dir, &mut files, 0);
    let known: HashMap<&Path, &Track> = cache.iter().map(|t| (t.path.as_path(), t)).collect();
    let total = files.len();
    let mut out = Vec::with_capacity(total);
    for (i, p) in files.into_iter().enumerate() {
        let Some((size, modified)) = stamp(&p) else {
            continue;
        };
        if let Some(t) = known.get(p.as_path())
            && t.size == size
            && t.modified == modified
        {
            out.push((*t).clone());
        } else if let Ok(tags) = perox_ui::audio::tags(&p) {
            let folder = p
                .parent()
                .and_then(|d| d.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            out.push(Track {
                title: tags.title,
                artist: if tags.artist.is_empty() {
                    "Unknown artist".into()
                } else {
                    tags.artist
                },
                album: if tags.album.is_empty() {
                    folder
                } else {
                    tags.album
                },
                album_artist: tags.album_artist,
                year: tags.year,
                track: tags.track,
                disc: tags.disc,
                seconds: tags.duration.map_or(0.0, |d| d.as_secs_f64()),
                embedded_cover: tags.cover.is_some(),
                size,
                modified,
                path: p,
            });
        }
        if i % 16 == 0 || i + 1 == total {
            progress(i + 1, total);
        }
    }
    out
}

/// The tracks grouped into albums, sorted by artist then year then title.
pub fn albums(tracks: &[Track]) -> Vec<Album> {
    let mut map: BTreeMap<String, Album> = BTreeMap::new();
    for (i, t) in tracks.iter().enumerate() {
        let a = map.entry(t.album_key()).or_insert_with(|| Album {
            key: t.album_key(),
            title: t.album.clone(),
            artist: t.album_artist().to_owned(),
            year: t.year,
            tracks: Vec::new(),
            seconds: 0.0,
        });
        a.tracks.push(i);
        a.seconds += t.seconds;
        a.year = a.year.or(t.year);
    }
    let mut v: Vec<Album> = map.into_values().collect();
    for a in &mut v {
        a.tracks.sort_by_key(|&i| {
            let t = &tracks[i];
            (
                t.disc.unwrap_or(1),
                t.track.unwrap_or(u32::MAX),
                t.title.to_lowercase(),
            )
        });
    }
    v.sort_by_key(|a| {
        (
            a.artist.to_lowercase(),
            a.year.unwrap_or(0),
            a.title.to_lowercase(),
        )
    });
    v
}

/// The picture for an album: inside its first track that has one, else a cover file beside
/// the tracks.
pub fn cover_file(track: &Track) -> Option<PathBuf> {
    let dir = track.path.parent()?;
    [
        "cover.jpg",
        "cover.png",
        "folder.jpg",
        "folder.png",
        "front.jpg",
        "album.jpg",
        "Cover.jpg",
        "Folder.jpg",
    ]
    .iter()
    .map(|n| dir.join(n))
    .find(|p| p.is_file())
}

/// Two letters for an album without a picture.
pub fn letters(title: &str) -> String {
    let words: Vec<&str> = title
        .split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .collect();
    let pick = |w: &str| {
        w.chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default()
    };
    match words.as_slice() {
        [] => "♪".into(),
        [one] => one
            .chars()
            .filter(|c| c.is_alphanumeric())
            .take(2)
            .collect::<String>()
            .to_uppercase(),
        [a, b, ..] => pick(a) + &pick(b),
    }
}

/// A colour for an album, the same every time.
pub fn tint(key: &str) -> u32 {
    const COLORS: [u32; 10] = [
        0x6366f1, 0x0ea5e9, 0x14b8a6, 0xf59e0b, 0xec4899, 0x8b5cf6, 0x22c55e, 0xef4444, 0x06b6d4,
        0xf97316,
    ];
    let h = key
        .bytes()
        .fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
    COLORS[h as usize % COLORS.len()]
}

pub fn load_cache(path: &Path) -> Vec<Track> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_cache(path: &Path, tracks: &[Track]) {
    if let Ok(t) = serde_json::to_string(tracks) {
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, t).is_ok() {
            let _ = std::fs::rename(tmp, path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(title: &str, artist: &str, album: &str, n: u32) -> Track {
        Track {
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            track: Some(n),
            seconds: 60.0,
            ..Default::default()
        }
    }

    #[test]
    fn tracks_group_into_albums() {
        let tracks = vec![
            t("B", "Zed", "Second", 2),
            t("A", "Zed", "Second", 1),
            t("X", "Amy", "First", 1),
            Track {
                album_artist: "Zed".into(),
                ..t("C", "Zed feat. Amy", "Second", 3)
            },
        ];
        let a = albums(&tracks);
        assert_eq!(a.len(), 2);
        assert_eq!(
            (a[0].title.as_str(), a[0].artist.as_str()),
            ("First", "Amy")
        );
        // The album artist keeps the guest's track on the album.
        assert_eq!(a[1].tracks, [1, 0, 3]);
        assert_eq!(a[1].seconds, 180.0);
        assert_eq!(letters("Night Drive"), "ND");
        assert_eq!(letters("Lumen"), "LU");
        assert_eq!(letters(""), "♪");
        assert_eq!(tint("x"), tint("x"));
    }

    #[test]
    fn a_folder_is_scanned_and_cached() {
        let dir = std::env::temp_dir().join(format!("lib-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::sample::write_music(&dir).unwrap();
        let mut calls = 0;
        let first = scan(&dir, &[], |_, _| calls += 1);
        assert_eq!(first.len(), crate::sample::SONGS.len());
        assert!(calls > 0);
        let a = albums(&first);
        assert_eq!(a.len(), 3);
        assert!(a.iter().all(|a| cover_file(&first[a.tracks[0]]).is_some()));
        let night = a.iter().find(|a| a.title == "Night Drive").unwrap();
        assert_eq!(first[night.tracks[0]].title, "Midnight Signal");
        assert!(first[night.tracks[0]].seconds > 10.0);
        // From the cache: the same, without reading tags.
        let again = scan(&dir, &first, |_, _| {});
        assert_eq!(again, first);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
