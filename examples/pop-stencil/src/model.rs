//! Finding the subject: U²-Net-p, a small salient-object model (4.6 MB, Apache-2.0),
//! run in pure Rust with tract.
//!
//! The model isn't in the app: it's downloaded the first time it's needed, checked
//! against its SHA-256, and kept in the user's cache folder. `POP_STENCIL_MODEL` names
//! a copy to use instead (offline machines, tests).

use std::io::{Read, Write};
use std::path::PathBuf;

use image::{GrayImage, RgbImage};
use sha2::{Digest, Sha256};
use tract_onnx::prelude::*;

/// U²-Net-p in ONNX form, as published with rembg.
pub const URL: &str = "https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx";
pub const SHA256: &str = "309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8";
pub const SIZE: u64 = 4_574_861;
/// The model's input: 320 × 320.
const SIDE: usize = 320;

/// Where models are kept: the system's cache folder for apps.
pub fn cache_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let base = if cfg!(target_os = "macos") {
        home.join("Library/Caches")
    } else if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or(home)
    } else {
        std::env::var_os("XDG_CACHE_HOME").map_or_else(|| home.join(".cache"), PathBuf::from)
    };
    base.join("pop-stencil")
}

/// The model file: `POP_STENCIL_MODEL`, else the cached copy.
pub fn path() -> PathBuf {
    std::env::var_os("POP_STENCIL_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| cache_dir().join("u2netp.onnx"))
}

pub fn is_present() -> bool {
    path().is_file()
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Downloads the model, reporting the fraction done; checks it; keeps it.
pub fn download(progress: &dyn Fn(f32)) -> Result<PathBuf, String> {
    let target = path();
    let response = ureq::get(URL)
        .call()
        .map_err(|e| format!("Couldn't download the model: {e}"))?;
    let mut reader = response.into_body().into_reader();
    let mut bytes = Vec::with_capacity(SIZE as usize);
    let mut chunk = [0u8; 64 * 1024];
    loop {
        let n = reader
            .read(&mut chunk)
            .map_err(|e| format!("The download stopped: {e}"))?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..n]);
        progress((bytes.len() as f64 / SIZE as f64).min(1.0) as f32);
    }
    if sha256_hex(&bytes) != SHA256 {
        return Err("The downloaded model isn't the expected file (its checksum differs).".into());
    }
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    // Written beside it, then renamed: never half a model.
    let part = target.with_extension("part");
    std::fs::File::create(&part)
        .and_then(|mut f| f.write_all(&bytes))
        .map_err(|e| format!("Couldn't save the model: {e}"))?;
    std::fs::rename(&part, &target).map_err(|e| e.to_string())?;
    Ok(target)
}

/// The loaded model, ready to run.
pub struct Segmenter {
    model: std::sync::Arc<TypedRunnableModel>,
}

impl std::fmt::Debug for Segmenter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Segmenter")
    }
}

impl Segmenter {
    pub fn load(file: &std::path::Path) -> Result<Self, String> {
        let model = tract_onnx::onnx()
            .model_for_path(file)
            .and_then(|m| m.with_input_fact(0, f32::fact([1, 3, SIDE, SIDE]).into()))
            .and_then(|m| m.into_optimized())
            .and_then(|m| m.into_runnable())
            .map_err(|e| format!("Couldn't load the model: {e}"))?;
        Ok(Self { model })
    }

    /// How likely each pixel is to be the subject, 0–255, at the picture's size.
    pub fn mask(&self, img: &RgbImage) -> Result<GrayImage, String> {
        let small = image::imageops::resize(
            img,
            SIDE as u32,
            SIDE as u32,
            image::imageops::FilterType::Triangle,
        );
        let max = small.pixels().flat_map(|p| p.0).max().unwrap_or(255).max(1) as f32;
        const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
        const STD: [f32; 3] = [0.229, 0.224, 0.225];
        let input: Tensor =
            tract_ndarray::Array4::from_shape_fn((1, 3, SIDE, SIDE), |(_, c, y, x)| {
                (small.get_pixel(x as u32, y as u32)[c] as f32 / max - MEAN[c]) / STD[c]
            })
            .into();
        let out = self
            .model
            .run(tvec!(input.into()))
            .map_err(|e| format!("The model failed: {e}"))?;
        let m = out[0]
            .to_plain_array_view::<f32>()
            .map_err(|e| e.to_string())?;
        // Spread to 0–255, as rembg does.
        let (lo, hi) = m
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        let span = (hi - lo).max(1e-6);
        let mask = GrayImage::from_fn(SIDE as u32, SIDE as u32, |x, y| {
            image::Luma([(((m[[0, 0, y as usize, x as usize]] - lo) / span) * 255.0) as u8])
        });
        Ok(image::imageops::resize(
            &mask,
            img.width(),
            img.height(),
            image::imageops::FilterType::Triangle,
        ))
    }
}

/// The threshold that best splits the mask in two (Otsu's method), 0–1: where "the
/// subject" starts when the model is unsure.
pub fn auto_sensitivity(mask: &GrayImage) -> f32 {
    let mut hist = [0u64; 256];
    for p in mask.pixels() {
        hist[p[0] as usize] += 1;
    }
    let total: u64 = hist.iter().sum();
    let sum: f64 = hist
        .iter()
        .enumerate()
        .map(|(i, n)| i as f64 * *n as f64)
        .sum();
    // Where the split is best; a range when several thresholds are equally good (a gap
    // between two groups): its middle, so neither group is cut into.
    let (mut sum_b, mut w_b, mut best, mut best_lo, mut best_hi) =
        (0.0, 0u64, -1.0, 128usize, 128usize);
    for (t, n) in hist.iter().enumerate() {
        w_b += n;
        if w_b == 0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f == 0 {
            break;
        }
        sum_b += t as f64 * *n as f64;
        let (m_b, m_f) = (sum_b / w_b as f64, (sum - sum_b) / w_f as f64);
        let between = w_b as f64 * w_f as f64 * (m_b - m_f).powi(2);
        if between > best * (1.0 + 1e-9) {
            best = between;
            best_lo = t;
            best_hi = t;
        } else if between >= best * (1.0 - 1e-9) {
            best_hi = t;
        }
    }
    ((best_lo + best_hi) as f32 / 2.0 / 255.0).clamp(0.05, 0.9)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn otsu_splits_two_groups() {
        let m = GrayImage::from_fn(100, 10, |x, _| image::Luma([if x < 70 { 20 } else { 200 }]));
        let t = auto_sensitivity(&m);
        // As the app uses it: above the cut is the subject.
        let cut = (t * 255.0) as u8;
        assert!((20..200).contains(&cut), "{t}");
        assert!(cut > 60 && cut < 160, "the middle of the gap: {cut}");
    }

    #[test]
    fn checksums() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(path().ends_with("u2netp.onnx") || std::env::var_os("POP_STENCIL_MODEL").is_some());
    }

    /// With the model at hand (`POP_STENCIL_MODEL`), the subject of a simple picture is
    /// found: a bright disc on a dark background.
    #[test]
    #[ignore = "needs the model: POP_STENCIL_MODEL=…/u2netp.onnx cargo test -- --ignored"]
    fn finds_a_disc() {
        let img = RgbImage::from_fn(200, 200, |x, y| {
            let d = ((x as f32 - 100.0).powi(2) + (y as f32 - 100.0).powi(2)).sqrt();
            if d < 50.0 {
                image::Rgb([230, 60, 40])
            } else {
                image::Rgb([30, 60, 30])
            }
        });
        let s = Segmenter::load(&path()).unwrap();
        let m = s.mask(&img).unwrap();
        assert!(m.get_pixel(100, 100)[0] > m.get_pixel(5, 5)[0]);
    }
}
