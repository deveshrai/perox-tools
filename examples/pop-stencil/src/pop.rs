//! From a picture and its subject mask to pop art: crop to the subject, smooth, cut the
//! subject's brightness into a few tones (equal shares of its pixels, so every picture
//! uses them all), clean up specks, and colour them with a palette.

use image::{GrayImage, RgbImage};

/// A pop-art palette: the background and the tones, darkest first.
#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    pub name: &'static str,
    pub background: [u8; 3],
    /// Darkest to lightest; as many as the most tones offered.
    pub tones: [[u8; 3]; 5],
}

const fn hex(v: u32) -> [u8; 3] {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

pub const PALETTES: [Palette; 6] = [
    Palette {
        name: "Marilyn",
        background: hex(0xf7c600),
        tones: [
            hex(0x141414),
            hex(0xd6246e),
            hex(0xf28ab2),
            hex(0x3cc8e8),
            hex(0xfff3dc),
        ],
    },
    Palette {
        name: "Electric",
        background: hex(0x1e3cff),
        tones: [
            hex(0x0b0b1a),
            hex(0xff2d87),
            hex(0xff9e2c),
            hex(0xfff23a),
            hex(0xf2fff8),
        ],
    },
    Palette {
        name: "Mint",
        background: hex(0xff6b6b),
        tones: [
            hex(0x10201c),
            hex(0x1d7a6a),
            hex(0x3fd1a8),
            hex(0xb7f5de),
            hex(0xffffff),
        ],
    },
    Palette {
        name: "Comic",
        background: hex(0xffe14d),
        tones: [
            hex(0x101010),
            hex(0xe3262e),
            hex(0x2b6cd9),
            hex(0x9fd3ff),
            hex(0xffffff),
        ],
    },
    Palette {
        name: "Sunset",
        background: hex(0x5b2a86),
        tones: [
            hex(0x1a0f24),
            hex(0xc2185b),
            hex(0xff7043),
            hex(0xffca28),
            hex(0xfff8e1),
        ],
    },
    Palette {
        name: "Noir",
        background: hex(0xe8e2d4),
        tones: [
            hex(0x0d0d0d),
            hex(0x4a4a4a),
            hex(0x8c8c8c),
            hex(0xc8c8c8),
            hex(0xffffff),
        ],
    },
];

/// The result: for each pixel, 0 for background, 1..=tones for the subject (1 darkest).
#[derive(Debug, Clone, PartialEq)]
pub struct Levels {
    pub width: u32,
    pub height: u32,
    pub tones: u8,
    pub data: Vec<u8>,
}

#[cfg(test)]
impl Levels {
    pub fn get(&self, x: u32, y: u32) -> u8 {
        self.data[(y * self.width + x) as usize]
    }
}

/// The colours for `tones` tones: always the darkest, then spread over the rest.
pub fn tone_colors(p: &Palette, tones: u8) -> Vec<[u8; 3]> {
    let n = tones.clamp(2, 5) as usize;
    (0..n)
        .map(|i| {
            let k = if n == 1 {
                0
            } else {
                (i * 4 + (n - 1) / 2) / (n - 1)
            };
            p.tones[k.min(4)]
        })
        .collect()
}

/// The box around the subject (mask above `cut`), with a margin; the whole picture if
/// there's no subject.
pub fn subject_box(mask: &GrayImage, cut: u8, margin: f32) -> (u32, u32, u32, u32) {
    let (w, h) = mask.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (x, y, p) in mask.enumerate_pixels() {
        if p[0] > cut {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return (0, 0, w, h);
    }
    let m = ((x1 - x0).max(y1 - y0) as f32 * margin) as u32;
    let (x0, y0) = (x0.saturating_sub(m), y0.saturating_sub(m));
    let (x1, y1) = ((x1 + m).min(w - 1), (y1 + m).min(h - 1));
    (x0, y0, x1 - x0 + 1, y1 - y0 + 1)
}

/// A box blur of `radius`, twice each way (close to a Gaussian).
fn blur(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    let mut l = src.to_vec();
    if radius == 0 {
        return l;
    }
    let r = radius as isize;
    for _ in 0..2 {
        let mut t = vec![0.0; l.len()];
        for y in 0..h {
            // A running sum along the row.
            let row = &l[y * w..(y + 1) * w];
            for x in 0..w {
                let (a, b) = (
                    (x as isize - r).max(0) as usize,
                    ((x as isize + r) as usize).min(w - 1),
                );
                t[y * w + x] = row[a..=b].iter().sum::<f32>() / (b - a + 1) as f32;
            }
        }
        for x in 0..w {
            for y in 0..h {
                let (a, b) = (
                    (y as isize - r).max(0) as usize,
                    ((y as isize + r) as usize).min(h - 1),
                );
                let mut sum = 0.0;
                for yy in a..=b {
                    sum += t[yy * w + x];
                }
                l[y * w + x] = sum / (b - a + 1) as f32;
            }
        }
    }
    l
}

/// Brightness for the tones: each pixel against its surroundings (so a white building
/// stands out from a bright sky, and a sky's gradient doesn't band), smoothed so the
/// tones form shapes, not noise.
fn tone_luma(img: &RgbImage, radius: u32) -> Vec<f32> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let l: Vec<f32> = img
        .pixels()
        .map(|p| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32)
        .collect();
    let wide = blur(&l, w, h, (w.max(h) / 24).max(2));
    let local: Vec<f32> = l
        .iter()
        .zip(&wide)
        .map(|(v, m)| v + 0.9 * (v - m))
        .collect();
    blur(&local, w, h, radius as usize)
}

/// Each pixel takes the label most of its neighbours have (removes specks).
fn majority(levels: &mut Levels, passes: usize) {
    let (w, h) = (levels.width as usize, levels.height as usize);
    for _ in 0..passes {
        let src = levels.data.clone();
        for y in 1..h.saturating_sub(1) {
            for x in 1..w.saturating_sub(1) {
                let mut count = [0u8; 8];
                for dy in 0..3 {
                    for dx in 0..3 {
                        count[src[(y + dy - 1) * w + x + dx - 1] as usize] += 1;
                    }
                }
                let (best, n) = count
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, n)| **n)
                    .map(|(i, n)| (i, *n))
                    .unwrap_or((0, 0));
                if n >= 5 {
                    levels.data[y * w + x] = best as u8;
                }
            }
        }
    }
}

/// Settings for [`posterize`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// 2–5 tones.
    pub tones: u8,
    /// How sure the model must be that a pixel is the subject, 0–1.
    pub sensitivity: f32,
    /// Keep everything (no subject cut-out).
    pub whole_picture: bool,
    /// Smoothing radius in pixels at the working size: more is bolder, fewer details.
    pub smoothing: u32,
    /// The working size: the longer side, in pixels.
    pub size: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tones: 4,
            sensitivity: 0.5,
            whole_picture: false,
            smoothing: 2,
            size: 640,
        }
    }
}

/// Picture + mask → tone levels, cropped to the subject.
pub fn posterize(img: &RgbImage, mask: &GrayImage, s: &Settings) -> Levels {
    let cut = (s.sensitivity.clamp(0.02, 0.98) * 255.0) as u8;
    let (bx, by, bw, bh) = if s.whole_picture {
        (0, 0, img.width(), img.height())
    } else {
        subject_box(mask, cut, 0.06)
    };
    let scale = s.size as f32 / bw.max(bh) as f32;
    let (w, h) = (
        ((bw as f32 * scale).round() as u32).max(1),
        ((bh as f32 * scale).round() as u32).max(1),
    );
    let crop = image::imageops::crop_imm(img, bx, by, bw, bh).to_image();
    let crop = image::imageops::resize(&crop, w, h, image::imageops::FilterType::Triangle);
    let m = image::imageops::crop_imm(mask, bx, by, bw, bh).to_image();
    let m = image::imageops::resize(&m, w, h, image::imageops::FilterType::Triangle);
    let luma = tone_luma(&crop, s.smoothing);
    let inside: Vec<bool> = m.pixels().map(|p| s.whole_picture || p[0] > cut).collect();
    // Thresholds at equal shares of the subject's pixels.
    let mut vals: Vec<f32> = luma
        .iter()
        .zip(&inside)
        .filter(|(_, i)| **i)
        .map(|(l, _)| *l)
        .collect();
    vals.sort_by(f32::total_cmp);
    let n = s.tones.clamp(2, 5);
    let cuts: Vec<f32> = (1..n)
        .map(|k| {
            vals.get(vals.len() * k as usize / n as usize)
                .copied()
                .unwrap_or(128.0)
        })
        .collect();
    let data = luma
        .iter()
        .zip(&inside)
        .map(|(l, i)| {
            if *i {
                1 + cuts.iter().filter(|c| l > *c).count() as u8
            } else {
                0
            }
        })
        .collect();
    let mut levels = Levels {
        width: w,
        height: h,
        tones: n,
        data,
    };
    majority(&mut levels, 2);
    levels
}

/// The palettes for a grid that starts with `first`: it and the next three.
pub fn grid_palettes(first: usize) -> [&'static Palette; 4] {
    std::array::from_fn(|i| &PALETTES[(first + i) % PALETTES.len()])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grey ramp with a bright square in the middle, the square being the subject.
    fn picture() -> (RgbImage, GrayImage) {
        let img = RgbImage::from_fn(120, 80, |x, y| {
            let v = (x * 2) as u8;
            if (40..80).contains(&x) && (20..60).contains(&y) {
                image::Rgb([v, v, v])
            } else {
                image::Rgb([10, 10, 10])
            }
        });
        let mask = GrayImage::from_fn(120, 80, |x, y| {
            image::Luma([if (40..80).contains(&x) && (20..60).contains(&y) {
                255
            } else {
                0
            }])
        });
        (img, mask)
    }

    #[test]
    fn the_subject_is_cropped_and_toned() {
        let (img, mask) = picture();
        let s = Settings {
            tones: 3,
            size: 100,
            smoothing: 0,
            ..Default::default()
        };
        let lv = posterize(&img, &mask, &s);
        // Cropped to the square plus a margin, scaled to 100 on the long side.
        assert_eq!(lv.width.max(lv.height), 100);
        // All three tones are used, and the corners are background.
        for t in 1..=3 {
            assert!(lv.data.contains(&t), "tone {t} missing");
        }
        assert_eq!(lv.get(0, 0), 0);
        // Darker on the left of the ramp than on the right.
        let mid = lv.height / 2;
        assert!(lv.get(lv.width / 4, mid) < lv.get(lv.width * 3 / 4, mid));
    }

    #[test]
    fn the_whole_picture_when_asked() {
        let (img, mask) = picture();
        let s = Settings {
            whole_picture: true,
            size: 120,
            ..Default::default()
        };
        let lv = posterize(&img, &mask, &s);
        assert_eq!((lv.width, lv.height), (120, 80));
        assert!(!lv.data.contains(&0));
    }

    #[test]
    fn colours_and_grid_palettes() {
        assert_eq!(
            tone_colors(&PALETTES[0], 2),
            vec![PALETTES[0].tones[0], PALETTES[0].tones[4]]
        );
        assert_eq!(tone_colors(&PALETTES[0], 5), PALETTES[0].tones.to_vec());
        let g = grid_palettes(4);
        assert_eq!(
            g.map(|p| p.name),
            [
                PALETTES[4].name,
                PALETTES[5].name,
                PALETTES[0].name,
                PALETTES[1].name
            ]
        );
    }
}
