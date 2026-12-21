//! Thumbnails and full pictures: decoded and turned upright (by the photo's EXIF
//! orientation and the turns the user added) on worker threads; thumbnails cached as
//! small JPEGs, so the library opens fast the second time.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use image::DynamicImage;
use slint::{Rgba8Pixel, SharedPixelBuffer};

pub const SIZE: u32 = 320;

/// Upright: EXIF orientation 1–8, then `turns` quarter turns clockwise.
pub fn upright(img: DynamicImage, orientation: u16, turns: u8) -> DynamicImage {
    let img = match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    };
    match turns % 4 {
        1 => img.rotate90(),
        2 => img.rotate180(),
        3 => img.rotate270(),
        _ => img,
    }
}

pub fn pixels(img: &DynamicImage) -> SharedPixelBuffer<Rgba8Pixel> {
    let rgba = img.to_rgba8();
    SharedPixelBuffer::clone_from_slice(rgba.as_raw(), rgba.width(), rgba.height())
}

/// The cached thumbnail's file for a photo as it is (its size, time and turns).
pub fn cache_file(dir: &Path, path: &Path, size: u64, modified: u64, turns: u8) -> PathBuf {
    let key = format!("{}|{size}|{modified}|{turns}", path.display());
    let h = key.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100_0000_01b3)
    });
    dir.join(format!("{:02x}", h & 0xff))
        .join(format!("{h:016x}.jpg"))
}

/// Makes (or reads) a thumbnail.
pub fn thumbnail(
    src: &Path,
    cache: &Path,
    orientation: u16,
    turns: u8,
) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    if let Ok(img) = image::open(cache) {
        return Some(pixels(&img));
    }
    let img = image::ImageReader::open(src)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let img = upright(img.thumbnail(SIZE * 2, SIZE * 2), orientation, turns);
    // Square-ish crops happen in the grid; keep the whole picture.
    let img = img.thumbnail(SIZE, SIZE);
    if let Some(d) = cache.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = img
        .to_rgb8()
        .save_with_format(cache, image::ImageFormat::Jpeg);
    Some(pixels(&img))
}

/// A picture for the viewer: upright, at most `max` pixels on its long side.
pub fn full(
    src: &Path,
    orientation: u16,
    turns: u8,
    max: u32,
) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let img = image::ImageReader::open(src)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let img = if img.width().max(img.height()) > max {
        img.resize(max, max, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    Some(pixels(&upright(img, orientation, turns)))
}

pub enum Job {
    Thumb {
        id: usize,
        src: PathBuf,
        cache: PathBuf,
        orientation: u16,
        turns: u8,
    },
    Full {
        id: usize,
        src: PathBuf,
        orientation: u16,
        turns: u8,
    },
}

pub enum Done {
    Thumb {
        id: usize,
        pixels: Option<SharedPixelBuffer<Rgba8Pixel>>,
    },
    Full {
        id: usize,
        pixels: Option<SharedPixelBuffer<Rgba8Pixel>>,
    },
}

/// Worker threads that decode. Thumbnails wait behind the picture being viewed.
pub struct Pool {
    jobs: Arc<Mutex<(Vec<Job>, Vec<Job>)>>,
    wake: Sender<()>,
}

impl Pool {
    pub fn new(done: Sender<Done>) -> Pool {
        let jobs: Arc<Mutex<(Vec<Job>, Vec<Job>)>> = Arc::default();
        let (wake, rx) = channel::<()>();
        let rx = Arc::new(Mutex::new(rx));
        let n = std::thread::available_parallelism()
            .map_or(2, |n| n.get())
            .clamp(2, 6)
            - 1;
        for _ in 0..n {
            let (jobs, rx, done) = (jobs.clone(), rx.clone(), done.clone());
            std::thread::spawn(move || {
                loop {
                    let job = {
                        let mut q = jobs.lock().unwrap_or_else(|e| e.into_inner());
                        q.0.pop().or_else(|| q.1.pop())
                    };
                    let Some(job) = job else {
                        let r: &Receiver<()> = &rx.lock().unwrap_or_else(|e| e.into_inner());
                        if r.recv().is_err() {
                            return;
                        }
                        continue;
                    };
                    let msg = match job {
                        Job::Thumb {
                            id,
                            src,
                            cache,
                            orientation,
                            turns,
                        } => Done::Thumb {
                            id,
                            pixels: thumbnail(&src, &cache, orientation, turns),
                        },
                        Job::Full {
                            id,
                            src,
                            orientation,
                            turns,
                        } => Done::Full {
                            id,
                            pixels: full(&src, orientation, turns, 2560),
                        },
                    };
                    if done.send(msg).is_err() {
                        return;
                    }
                }
            });
        }
        Pool { jobs, wake }
    }

    /// Thumbnails wanted now, the ones on screen first (the last given is done first).
    pub fn thumbs(&self, jobs: Vec<Job>) {
        let n = jobs.len();
        let mut q = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        q.1 = jobs;
        drop(q);
        for _ in 0..n.min(8) {
            let _ = self.wake.send(());
        }
    }

    pub fn full(&self, job: Job) {
        self.jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .0
            .push(job);
        let _ = self.wake.send(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_come_out_upright() {
        let img = DynamicImage::ImageRgb8(image::RgbImage::new(30, 20));
        assert_eq!(upright(img.clone(), 6, 0).width(), 20);
        assert_eq!(upright(img.clone(), 1, 1).width(), 20);
        assert_eq!(upright(img.clone(), 6, 1).width(), 30);
        assert_eq!(upright(img, 3, 2).width(), 30);
        let a = cache_file(Path::new("/c"), Path::new("/p/a.jpg"), 1, 2, 0);
        assert_ne!(
            a,
            cache_file(Path::new("/c"), Path::new("/p/a.jpg"), 1, 2, 1)
        );
        assert!(a.starts_with("/c"));
    }
}
