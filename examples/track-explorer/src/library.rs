//! The activities: each imported file copied into the app's folder, with a summary kept
//! in an index so the list opens without reading every track.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::track::{Sport, Track};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub id: u64,
    /// The copy in the app's folder.
    pub file: PathBuf,
    /// Which track in the file (a GPX file can hold several).
    pub index: usize,
    pub name: String,
    pub sport: Sport,
    pub start: Option<f64>,
    pub distance: f64,
    pub moving: f64,
    pub elapsed: f64,
    pub climb: f64,
    pub avg_hr: Option<f64>,
    pub points: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub entries: Vec<Entry>,
    pub next: u64,
}

/// Reads every track in a GPX or FIT file.
pub fn read_file(p: &Path) -> Result<Vec<Track>, String> {
    let bytes = std::fs::read(p).map_err(|e| format!("Couldn't read {}: {e}", p.display()))?;
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().replace(['-', '_'], " "))
        .unwrap_or_default();
    let mut tracks = if crate::fit::is_fit(&bytes) {
        vec![crate::fit::read(&bytes)?]
    } else {
        let text =
            String::from_utf8(bytes).map_err(|_| "It isn't a GPX or FIT file.".to_owned())?;
        crate::gpx::read(&text)?
    };
    for t in &mut tracks {
        if t.name.trim().is_empty() {
            // A name from the file, its first letter in capitals: "morning ride" → "Morning ride".
            let mut c = stem.chars();
            t.name = c
                .next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_else(|| "Activity".into());
        }
    }
    Ok(tracks)
}

pub fn summary(id: u64, file: PathBuf, index: usize, t: &Track) -> Entry {
    let s = t.stats();
    Entry {
        id,
        file,
        index,
        name: t.name.clone(),
        sport: t.sport,
        start: s.start,
        distance: s.distance,
        moving: s.moving,
        elapsed: s.elapsed,
        climb: s.climb,
        avg_hr: s.avg_hr,
        points: t.points.len(),
    }
}

impl Library {
    pub fn load(dir: &Path) -> Library {
        std::fs::read_to_string(dir.join("library.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let tmp = dir.join("library.tmp");
        std::fs::write(
            &tmp,
            serde_json::to_string_pretty(self).map_err(std::io::Error::other)?,
        )?;
        std::fs::rename(tmp, dir.join("library.json"))
    }

    /// Newest first.
    pub fn sort(&mut self) {
        self.entries.sort_by(|a, b| {
            b.start
                .unwrap_or(0.0)
                .total_cmp(&a.start.unwrap_or(0.0))
                .then(b.id.cmp(&a.id))
        });
    }

    /// Imports a file: copies it into `dir/Tracks` and adds its tracks. Ones already
    /// here (same start and length) are skipped. Returns (added, skipped).
    pub fn import(&mut self, dir: &Path, src: &Path) -> Result<(usize, usize), String> {
        let tracks = read_file(src)?;
        let store = dir.join("Tracks");
        std::fs::create_dir_all(&store).map_err(|e| e.to_string())?;
        let name = src
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "track.gpx".into());
        let mut to = store.join(&name);
        let mut n = 2;
        while to.exists() {
            to = store.join(format!("{n}-{name}"));
            n += 1;
        }
        let (mut added, mut skipped) = (0, 0);
        let mut copied = false;
        for (i, t) in tracks.iter().enumerate() {
            let e = summary(0, to.clone(), i, t);
            let dup = self.entries.iter().any(|x| {
                x.start == e.start && (x.distance - e.distance).abs() < 1.0 && x.points == e.points
            });
            if dup {
                skipped += 1;
                continue;
            }
            if !copied {
                std::fs::copy(src, &to).map_err(|e| format!("Couldn't copy it: {e}"))?;
                copied = true;
            }
            self.next += 1;
            self.entries.push(Entry { id: self.next, ..e });
            added += 1;
        }
        self.sort();
        Ok((added, skipped))
    }

    pub fn get(&self, id: u64) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn track(&self, id: u64) -> Result<Track, String> {
        let e = self.get(id).ok_or("No such activity.")?;
        let mut ts = read_file(&e.file)?;
        if e.index >= ts.len() {
            return Err("The activity's file has changed.".into());
        }
        let mut t = ts.swap_remove(e.index);
        t.name = e.name.clone();
        t.sport = e.sport;
        Ok(t)
    }

    /// Removes an activity, and its file when nothing else uses it.
    pub fn remove(&mut self, id: u64) {
        let Some(i) = self.entries.iter().position(|e| e.id == id) else {
            return;
        };
        let e = self.entries.remove(i);
        if !self.entries.iter().any(|x| x.file == e.file) {
            let _ = std::fs::remove_file(&e.file);
        }
    }

    /// Totals over the activities that started at or after `since`: count, metres,
    /// seconds moving, metres climbed.
    pub fn totals(&self, since: f64) -> (usize, f64, f64, f64) {
        self.entries
            .iter()
            .filter(|e| e.start.is_some_and(|s| s >= since))
            .fold((0, 0.0, 0.0, 0.0), |(n, d, t, c), e| {
                (n + 1, d + e.distance, t + e.moving, c + e.climb)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_twice_rename_remove() {
        let dir = std::env::temp_dir().join(format!("gps-lib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let files = crate::sample::write(&dir.join("in"), 1_765_000_000.0).unwrap();
        let mut lib = Library::default();
        for f in &files {
            assert_eq!(lib.import(&dir, f).unwrap(), (1, 0));
        }
        assert_eq!(
            lib.import(&dir, &files[0]).unwrap(),
            (0, 1),
            "the same activity twice is skipped"
        );
        assert_eq!(lib.entries.len(), 4);
        assert!(
            lib.entries.windows(2).all(|w| w[0].start >= w[1].start),
            "newest first"
        );
        // The FIT ride has no name inside: it's named from its file.
        let ride = lib.entries.iter().find(|e| e.sport == Sport::Ride).unwrap();
        assert_eq!(ride.name, "Girona hills");
        let t = lib.track(ride.id).unwrap();
        assert_eq!(t.points.len(), ride.points);
        lib.save(&dir).unwrap();
        let back = Library::load(&dir);
        assert_eq!(back.next, lib.next);
        assert!(
            back.entries
                .iter()
                .zip(&lib.entries)
                .all(|(a, b)| a.id == b.id
                    && a.name == b.name
                    && (a.distance - b.distance).abs() < 1e-6)
        );
        let (n, d, _, c) = lib.totals(0.0);
        assert_eq!(n, 4);
        assert!(d > 30_000.0 && c > 900.0);
        let id = lib.entries[0].id;
        let file = lib.entries[0].file.clone();
        lib.remove(id);
        assert!(!file.exists());
        assert!(read_file(&dir.join("library.json")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
