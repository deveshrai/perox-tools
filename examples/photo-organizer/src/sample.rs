//! Sample photos, made by the app so they can be shared freely: skies, hills and suns in
//! many colours, as JPEGs with EXIF (when, which camera, the exposure, and for some,
//! where), spread over the past months in `YYYY/MM` folders.

use std::path::{Path, PathBuf};

use image::{Rgb, RgbImage};

/// A little EXIF writer: just what the sample needs, little-endian.
struct Tiff {
    out: Vec<u8>,
}

#[derive(Clone)]
enum Val {
    Ascii(String),
    Short(u16),
    Long(u32),
    Rationals(Vec<(u32, u32)>),
}

impl Tiff {
    /// An IFD at the end of `out`, its values after it. `next_ifd` 0: the last one.
    /// Returns where each entry's value is (for pointers set later).
    fn ifd(&mut self, entries: &[(u16, Val)]) -> Vec<usize> {
        let start = self.out.len();
        let n = entries.len();
        let mut data_at = start + 2 + n * 12 + 4;
        let mut table = Vec::new();
        let mut data = Vec::new();
        let mut value_at = Vec::new();
        table.extend_from_slice(&(n as u16).to_le_bytes());
        for (tag, v) in entries {
            let (ty, count, bytes): (u16, u32, Vec<u8>) = match v {
                Val::Ascii(s) => {
                    let mut b = s.as_bytes().to_vec();
                    b.push(0);
                    (2, b.len() as u32, b)
                }
                Val::Short(x) => (3, 1, x.to_le_bytes().to_vec()),
                Val::Long(x) => (4, 1, x.to_le_bytes().to_vec()),
                Val::Rationals(r) => (
                    5,
                    r.len() as u32,
                    r.iter()
                        .flat_map(|(a, b)| [a.to_le_bytes(), b.to_le_bytes()].concat())
                        .collect(),
                ),
            };
            table.extend_from_slice(&tag.to_le_bytes());
            table.extend_from_slice(&ty.to_le_bytes());
            table.extend_from_slice(&count.to_le_bytes());
            if bytes.len() <= 4 {
                value_at.push(start + table.len());
                let mut b = bytes.clone();
                b.resize(4, 0);
                table.extend_from_slice(&b);
            } else {
                value_at.push(start + table.len());
                table.extend_from_slice(&((data_at - 6) as u32).to_le_bytes());
                data_at += bytes.len() + bytes.len() % 2;
                data.extend_from_slice(&bytes);
                if bytes.len() % 2 == 1 {
                    data.push(0);
                }
            }
        }
        table.extend_from_slice(&0u32.to_le_bytes());
        self.out.extend_from_slice(&table);
        self.out.extend_from_slice(&data);
        value_at
    }

    fn set_long(&mut self, at: usize, v: u32) {
        self.out[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
}

/// The APP1 segment: EXIF with a camera, a time, an exposure and maybe a place.
fn exif(
    camera: (&str, &str),
    taken: &str,
    exposure: (u32, u32, u32, u32),
    gps: Option<(f64, f64)>,
) -> Vec<u8> {
    // "Exif\0\0" then the TIFF header; offsets count from the header (6 bytes in).
    let mut t = Tiff {
        out: b"Exif\0\0II*\0\x08\0\0\0".to_vec(),
    };
    let mut ifd0 = vec![
        (0x010f, Val::Ascii(camera.0.into())),
        (0x0110, Val::Ascii(camera.1.into())),
        (0x0112, Val::Short(1)),
        (0x8769, Val::Long(0)),
    ];
    if gps.is_some() {
        ifd0.push((0x8825, Val::Long(0)));
    }
    let at0 = t.ifd(&ifd0);
    let exif_at = t.out.len() - 6;
    t.set_long(at0[3], exif_at as u32);
    t.ifd(&[
        (0x829a, Val::Rationals(vec![(1, exposure.0)])),
        (0x829d, Val::Rationals(vec![(exposure.1, 10)])),
        (0x8827, Val::Short(exposure.2 as u16)),
        (0x9003, Val::Ascii(taken.into())),
        (0x920a, Val::Rationals(vec![(exposure.3, 1)])),
    ]);
    if let Some((lat, lon)) = gps {
        let gps_at = t.out.len() - 6;
        t.set_long(at0[4], gps_at as u32);
        let d = |v: f64| {
            let v = v.abs();
            let deg = v.floor();
            let min = ((v - deg) * 60.0).floor();
            let sec = ((v - deg) * 60.0 - min) * 60.0;
            vec![
                (deg as u32, 1),
                (min as u32, 1),
                ((sec * 100.0).round() as u32, 100),
            ]
        };
        t.ifd(&[
            (1, Val::Ascii(if lat < 0.0 { "S" } else { "N" }.into())),
            (2, Val::Rationals(d(lat))),
            (3, Val::Ascii(if lon < 0.0 { "W" } else { "E" }.into())),
            (4, Val::Rationals(d(lon))),
        ]);
    }
    let mut seg = vec![0xff, 0xe1];
    seg.extend_from_slice(&((t.out.len() + 2) as u16).to_be_bytes());
    seg.extend_from_slice(&t.out);
    seg
}

/// A picture: a sky in `hue`, hills, and a sun or moon.
fn picture(w: u32, h: u32, seed: u32) -> RgbImage {
    let hue = (seed * 47 % 360) as f32;
    let hsv = |h: f32, s: f32, v: f32| {
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let (r, g, b) = match (h / 60.0) as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = v - c;
        [
            ((r + m) * 255.0) as u8,
            ((g + m) * 255.0) as u8,
            ((b + m) * 255.0) as u8,
        ]
    };
    let sun = (
        0.25 + (seed % 5) as f32 * 0.12,
        0.3 + (seed % 3) as f32 * 0.08,
    );
    RgbImage::from_fn(w, h, |x, y| {
        let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
        let hill1 = 0.62 + 0.08 * (fx * 6.0 + seed as f32).sin();
        let hill2 = 0.74 + 0.06 * (fx * 9.0 + seed as f32 * 2.0).cos();
        let d = ((fx - sun.0).powi(2) + ((fy - sun.1) * h as f32 / w as f32).powi(2)).sqrt();
        if fy > hill2 {
            Rgb(hsv((hue + 150.0) % 360.0, 0.55, 0.25 + 0.1 * (1.0 - fy)))
        } else if fy > hill1 {
            Rgb(hsv((hue + 120.0) % 360.0, 0.45, 0.42))
        } else if d < 0.07 {
            Rgb(hsv((hue + 40.0) % 360.0, 0.25, 1.0))
        } else {
            Rgb(hsv(hue, 0.45 + 0.3 * fy, 0.95 - 0.35 * fy))
        }
    })
}

const CAMERAS: [(&str, &str); 4] = [
    ("Google", "Pixel 9"),
    ("FUJIFILM", "X-T5"),
    ("Apple", "iPhone 16"),
    ("SONY", "ILCE-7M4"),
];
const PLACES: [(f64, f64); 4] = [
    (38.7223, -9.1393),
    (51.5072, -0.1276),
    (35.6764, 139.65),
    (-33.8688, 151.2093),
];

/// Writes `n` sample photos into `dir`, taken over the months before `today`. Returns them.
pub fn write(dir: &Path, n: u32, today: chrono::NaiveDate) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for i in 0..n {
        let date = today - chrono::Days::new((i as u64) * 9 + (i as u64 % 3));
        let taken = date
            .and_hms_opt(8 + i % 11, (i * 7) % 60, (i * 13) % 60)
            .unwrap_or_default();
        let folder = dir
            .join(date.format("%Y").to_string())
            .join(date.format("%m").to_string());
        std::fs::create_dir_all(&folder)?;
        let (w, h) = if i % 4 == 3 { (900, 1200) } else { (1200, 800) };
        let img = picture(w, h, i + 3);
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 86)
            .encode_image(&img)
            .map_err(std::io::Error::other)?;
        let gps = (i % 3 != 2).then(|| PLACES[(i / 3) as usize % PLACES.len()]);
        let seg = exif(
            CAMERAS[i as usize % CAMERAS.len()],
            &taken.format("%Y:%m:%d %H:%M:%S").to_string(),
            (
                [60, 125, 250, 500][i as usize % 4],
                [18, 28, 40, 56][i as usize % 4],
                [100, 200, 400, 800][i as usize % 4],
                [24, 33, 50, 85][i as usize % 4],
            ),
            gps,
        );
        let mut bytes = jpeg[..2].to_vec();
        bytes.extend_from_slice(&seg);
        bytes.extend_from_slice(&jpeg[2..]);
        let path = folder.join(format!("PXL_{:03}.jpg", i + 1));
        std::fs::write(&path, bytes)?;
        // The file's time is when it was "taken" too, as a camera's card has it.
        let t = std::time::UNIX_EPOCH
            + std::time::Duration::from_secs(taken.and_utc().timestamp().max(0) as u64);
        let _ = std::fs::File::options()
            .write(true)
            .open(&path)
            .and_then(|f| f.set_modified(t));
        out.push(path);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_photos_have_exif() {
        let dir = std::env::temp_dir().join(format!("photo-sample-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let files = write(
            &dir,
            4,
            chrono::NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(),
        )
        .unwrap();
        let p = crate::library::read(&files[0], 0, 0);
        assert!(p.from_exif, "{p:?}");
        assert_eq!(p.camera, "Google Pixel 9");
        assert_eq!((p.width, p.height), (1200, 800));
        assert_eq!(p.exposure, "1/60 s · f/1.8 · ISO 100 · 24 mm");
        let (lat, lon) = p.gps.unwrap();
        assert!(
            (lat - 38.7223).abs() < 0.001 && (lon + 9.1393).abs() < 0.001,
            "{lat} {lon}"
        );
        let t = chrono::DateTime::from_timestamp(p.taken, 0)
            .unwrap()
            .naive_utc();
        assert_eq!(t.format("%Y-%m-%d %H:%M").to_string(), "2026-12-08 08:00");
        assert!(crate::library::read(&files[2], 0, 0).gps.is_none());
        assert_eq!(
            crate::library::read(&files[3], 0, 0).shown_size(),
            (900, 1200)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
