//! The library: the photos in the chosen folders (and the folders inside them), with
//! what their EXIF says: when they were taken, the camera, the exposure, where. Kept in a
//! cache file, so only new or changed photos are read again.

use std::collections::HashMap;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

pub const EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "tif", "tiff", "bmp"];

pub fn is_photo(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Photo {
    pub path: PathBuf,
    /// When it was taken (EXIF), else the file's time: seconds since 1970, local time.
    pub taken: i64,
    pub from_exif: bool,
    pub width: u32,
    pub height: u32,
    pub size: u64,
    pub modified: u64,
    pub camera: String,
    pub lens: String,
    pub exposure: String,
    /// EXIF orientation, 1–8 (1: as stored).
    pub orientation: u16,
    pub gps: Option<(f64, f64)>,
}

impl Photo {
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// Width and height as it's shown (turned by its orientation).
    pub fn shown_size(&self) -> (u32, u32) {
        if (5..=8).contains(&self.orientation) {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        }
    }
}

fn stamp(p: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(p).ok()?;
    Some((
        m.len(),
        m.modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_secs(),
    ))
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 16 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let name = e.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let p = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(&p, out, depth + 1),
            Ok(_) if is_photo(&p) => out.push(p),
            _ => {}
        }
    }
}

/// `2024:06:04 18:22:05` → seconds since 1970 (as if UTC: EXIF has no time zone, and the
/// app shows it as it was on the camera's clock).
fn exif_time(s: &str) -> Option<i64> {
    let s = s.trim().trim_matches('"');
    // As stored (`2024:06:04 18:22:05`), or as the EXIF reader shows it (`2024-06-04 18:22:05`).
    ["%Y:%m:%d %H:%M:%S", "%Y-%m-%d %H:%M:%S"]
        .iter()
        .find_map(|f| chrono::NaiveDateTime::parse_from_str(s, f).ok())
        .map(|d| d.and_utc().timestamp())
}

fn rational(f: &exif::Field) -> Option<f64> {
    match &f.value {
        exif::Value::Rational(v) => v.first().map(|r| r.to_f64()),
        exif::Value::SRational(v) => v.first().map(|r| r.to_f64()),
        exif::Value::Short(v) => v.first().map(|x| *x as f64),
        exif::Value::Long(v) => v.first().map(|x| *x as f64),
        _ => None,
    }
}

fn dms(f: &exif::Field) -> Option<f64> {
    match &f.value {
        exif::Value::Rational(v) if v.len() >= 3 => {
            Some(v[0].to_f64() + v[1].to_f64() / 60.0 + v[2].to_f64() / 3600.0)
        }
        _ => None,
    }
}

/// Reads a photo: its EXIF when it has one, its size from its header.
pub fn read(p: &Path, size: u64, modified: u64) -> Photo {
    let mut ph = Photo {
        path: p.to_owned(),
        size,
        modified,
        orientation: 1,
        taken: modified as i64,
        ..Default::default()
    };
    if let Ok((w, h)) = image::image_dimensions(p) {
        ph.width = w;
        ph.height = h;
    }
    let Ok(file) = std::fs::File::open(p) else {
        return ph;
    };
    let Ok(ex) = exif::Reader::new().read_from_container(&mut BufReader::new(file)) else {
        return ph;
    };
    let get = |tag| ex.get_field(tag, exif::In::PRIMARY);
    let text = |tag| {
        get(tag).map(|f| {
            f.display_value()
                .to_string()
                .trim()
                .trim_matches('"')
                .trim()
                .to_owned()
        })
    };
    if let Some(t) = text(exif::Tag::DateTimeOriginal)
        .or_else(|| text(exif::Tag::DateTime))
        .and_then(|s| exif_time(&s))
    {
        ph.taken = t;
        ph.from_exif = true;
    }
    let make = text(exif::Tag::Make).unwrap_or_default();
    let model = text(exif::Tag::Model).unwrap_or_default();
    ph.camera = if !make.is_empty()
        && model.to_lowercase().starts_with(
            &make
                .to_lowercase()
                .split(' ')
                .next()
                .unwrap_or("")
                .to_owned(),
        ) {
        model
    } else {
        format!("{make} {model}").trim().to_owned()
    };
    ph.lens = text(exif::Tag::LensModel).unwrap_or_default();
    let mut parts = Vec::new();
    if let Some(t) = get(exif::Tag::ExposureTime).and_then(rational) {
        parts.push(if t < 1.0 && t > 0.0 {
            format!("1/{:.0} s", 1.0 / t)
        } else {
            format!("{t} s")
        });
    }
    if let Some(n) = get(exif::Tag::FNumber).and_then(rational) {
        parts.push(format!("f/{n:.1}").replace(".0", ""));
    }
    if let Some(i) = get(exif::Tag::PhotographicSensitivity).and_then(rational) {
        parts.push(format!("ISO {i:.0}"));
    }
    if let Some(fl) = get(exif::Tag::FocalLength).and_then(rational) {
        parts.push(format!("{fl:.0} mm"));
    }
    ph.exposure = parts.join(" · ");
    if let Some(o) = get(exif::Tag::Orientation).and_then(|f| f.value.get_uint(0)) {
        ph.orientation = o.clamp(1, 8) as u16;
    }
    if let (Some(lat), Some(lon)) = (
        get(exif::Tag::GPSLatitude).and_then(dms),
        get(exif::Tag::GPSLongitude).and_then(dms),
    ) {
        let s = text(exif::Tag::GPSLatitudeRef).unwrap_or_default();
        let w = text(exif::Tag::GPSLongitudeRef).unwrap_or_default();
        let lat = if s.starts_with('S') { -lat } else { lat };
        let lon = if w.starts_with('W') { -lon } else { lon };
        if lat.abs() <= 90.0 && lon.abs() <= 180.0 && (lat, lon) != (0.0, 0.0) {
            ph.gps = Some((lat, lon));
        }
    }
    ph
}

/// Reads the folders, taking unchanged photos from `cache`. `progress(done, total)` as
/// it goes. Runs on a background thread. Newest first.
pub fn scan(
    folders: &[PathBuf],
    cache: &[Photo],
    mut progress: impl FnMut(usize, usize),
) -> Vec<Photo> {
    let mut files = Vec::new();
    for f in folders {
        walk(f, &mut files, 0);
    }
    files.sort();
    files.dedup();
    let known: HashMap<&Path, &Photo> = cache.iter().map(|p| (p.path.as_path(), p)).collect();
    let total = files.len();
    let mut out = Vec::with_capacity(total);
    for (i, p) in files.into_iter().enumerate() {
        let Some((size, modified)) = stamp(&p) else {
            continue;
        };
        match known.get(p.as_path()) {
            Some(k) if k.size == size && k.modified == modified => out.push((*k).clone()),
            _ => out.push(read(&p, size, modified)),
        }
        if i % 25 == 0 || i + 1 == total {
            progress(i + 1, total);
        }
    }
    out.sort_by(|a, b| b.taken.cmp(&a.taken).then_with(|| a.path.cmp(&b.path)));
    out
}

pub fn load_cache(path: &Path) -> Vec<Photo> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_cache(path: &Path, photos: &[Photo]) {
    if let Ok(t) = serde_json::to_string(photos) {
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, t).is_ok() {
            let _ = std::fs::rename(tmp, path);
        }
    }
}

/// Groups of files that are the same photo: same size, then same bytes. Runs on a
/// background thread.
pub fn duplicates(photos: &[Photo], mut progress: impl FnMut(usize, usize)) -> Vec<Vec<PathBuf>> {
    use std::hash::{Hash, Hasher};
    let mut by_size: HashMap<u64, Vec<&Photo>> = HashMap::new();
    for p in photos {
        by_size.entry(p.size).or_default().push(p);
    }
    let candidates: Vec<Vec<&Photo>> = by_size.into_values().filter(|v| v.len() > 1).collect();
    let total = candidates.iter().map(Vec::len).sum();
    let mut done = 0;
    let mut out = Vec::new();
    for group in candidates {
        let mut by_hash: HashMap<u64, Vec<PathBuf>> = HashMap::new();
        for p in group {
            done += 1;
            progress(done, total);
            let Ok(bytes) = std::fs::read(&p.path) else {
                continue;
            };
            let mut h = std::collections::hash_map::DefaultHasher::new();
            bytes.hash(&mut h);
            by_hash.entry(h.finish()).or_default().push(p.path.clone());
        }
        for (_, paths) in by_hash {
            if paths.len() < 2 {
                continue;
            }
            // The same hash: make sure, byte for byte, against the first.
            let first = std::fs::read(&paths[0]).unwrap_or_default();
            let same: Vec<PathBuf> = paths
                .into_iter()
                .filter(|p| std::fs::read(p).is_ok_and(|b| b == first))
                .collect();
            if same.len() > 1 {
                // The original first (the one kept): the shortest name, so `IMG_1.jpg`
                // comes before `IMG_1 (copy).jpg` and `IMG_1-2.jpg`.
                let mut same = same;
                same.sort_by_key(|p| (p.file_name().map_or(0, |n| n.len()), p.clone()));
                out.push(same);
            }
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exif_times_and_a_scan() {
        assert_eq!(exif_time("2024:06:04 18:22:05"), Some(1_717_525_325));
        assert_eq!(exif_time("2024-06-04 18:22:05"), Some(1_717_525_325));
        assert_eq!(exif_time("0000:00:00 00:00:00"), None);
        let dir = std::env::temp_dir().join(format!("photo-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::sample::write(
            &dir,
            6,
            chrono::NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(),
        )
        .unwrap();
        std::fs::create_dir_all(dir.join(".trash")).unwrap();
        std::fs::copy(dir.join("2026/12/PXL_001.jpg"), dir.join(".trash/x.jpg")).unwrap();
        let first = scan(std::slice::from_ref(&dir), &[], |_, _| {});
        assert_eq!(first.len(), 6, "the trash is skipped");
        assert!(
            first.windows(2).all(|w| w[0].taken >= w[1].taken),
            "newest first"
        );
        assert!(first.iter().all(|p| p.width > 0 && p.height > 0));
        assert_eq!(scan(std::slice::from_ref(&dir), &first, |_, _| {}), first);
        // A copy is found as a duplicate.
        std::fs::copy(&first[0].path, dir.join("PXL_001 (copy).jpg")).unwrap();
        let again = scan(std::slice::from_ref(&dir), &first, |_, _| {});
        let d = duplicates(&again, |_, _| {});
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].len(), 2);
        assert!(
            d[0][0].ends_with("PXL_001.jpg"),
            "the original is kept: {:?}",
            d[0]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
