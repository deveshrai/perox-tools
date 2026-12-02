//! The radar map: OpenStreetMap's tiles, darkened to suit the app, with RainViewer's
//! radar on top, centred on the
//! place, one picture per radar frame (the last two hours, every ten minutes).

use image::{Rgba, RgbaImage};

/// The picture's size in pixels.
pub const W: u32 = 960;
pub const H: u32 = 640;
const TILE: u32 = 256;
/// RainViewer serves radar up to zoom 7.
pub const MIN_ZOOM: u8 = 3;
pub const MAX_ZOOM: u8 = 7;

/// The place in world pixels at `zoom`.
pub fn world_px(lat: f64, lon: f64, zoom: u8) -> (f64, f64) {
    let n = f64::from(1u32 << zoom) * f64::from(TILE);
    let lat = lat.clamp(-85.05, 85.05).to_radians();
    let x = (lon + 180.0) / 360.0 * n;
    let y = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) / 2.0 * n;
    (x, y)
}

/// The tiles the picture needs: (x, y, where its top left goes in the picture).
pub fn tiles(lat: f64, lon: f64, zoom: u8) -> Vec<(i64, i64, i64, i64)> {
    let (cx, cy) = world_px(lat, lon, zoom);
    let left = cx - f64::from(W) / 2.0;
    let top = cy - f64::from(H) / 2.0;
    let count = 1i64 << zoom;
    let (tx0, ty0) = ((left / 256.0).floor() as i64, (top / 256.0).floor() as i64);
    let (tx1, ty1) = (
        ((left + f64::from(W)) / 256.0).floor() as i64,
        ((top + f64::from(H)) / 256.0).floor() as i64,
    );
    let mut out = Vec::new();
    for ty in ty0..=ty1 {
        if ty < 0 || ty >= count {
            continue;
        }
        for tx in tx0..=tx1 {
            out.push((
                tx.rem_euclid(count),
                ty,
                tx * 256 - left as i64,
                ty * 256 - top as i64,
            ));
        }
    }
    out
}

pub fn base_url(x: i64, y: i64, zoom: u8) -> String {
    format!("https://tile.openstreetmap.org/{zoom}/{x}/{y}.png")
}

/// OpenStreetMap's light map as a dark one: brightness inverted and dimmed, tinted
/// slate, so land is dark, roads and borders faint and the radar stands out.
pub fn darken(img: &mut RgbaImage) {
    for p in img.pixels_mut() {
        let l = 0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2]);
        let v = (255.0 - l) * 0.5 + 12.0;
        *p = Rgba([
            (v * 0.86) as u8,
            (v * 0.92) as u8,
            (v * 1.08).min(255.0) as u8,
            p[3],
        ]);
    }
}

pub fn radar_url(host: &str, path: &str, x: i64, y: i64, zoom: u8) -> String {
    // Colour scheme 2 (Universal Blue), smoothed, snow shown.
    format!("{host}{path}/256/{zoom}/{x}/{y}/2/1_1.png")
}

/// Draws `tile` (PNG bytes) at `(dx, dy)`, its alpha scaled by `alpha`; `dark` darkens a
/// map tile first.
pub fn draw(onto: &mut RgbaImage, tile: &[u8], dx: i64, dy: i64, alpha: f32, dark: bool) {
    let Ok(img) = image::load_from_memory(tile) else {
        return;
    };
    let mut img = img.to_rgba8();
    if dark {
        darken(&mut img);
    }
    for (x, y, p) in img.enumerate_pixels() {
        let (ox, oy) = (dx + i64::from(x), dy + i64::from(y));
        if ox < 0 || oy < 0 || ox >= i64::from(W) || oy >= i64::from(H) {
            continue;
        }
        let a = f32::from(p[3]) / 255.0 * alpha;
        if a <= 0.0 {
            continue;
        }
        let under = *onto.get_pixel(ox as u32, oy as u32);
        let mix = |i: usize| (f32::from(p[i]) * a + f32::from(under[i]) * (1.0 - a)).round() as u8;
        onto.put_pixel(ox as u32, oy as u32, Rgba([mix(0), mix(1), mix(2), 255]));
    }
}

pub fn blank() -> RgbaImage {
    RgbaImage::from_pixel(W, H, Rgba([15, 23, 42, 255]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_cover_the_picture() {
        let t = tiles(38.72, -9.14, 6);
        assert!(t.len() >= 12 && t.len() <= 20, "{}", t.len());
        // The place is in the middle.
        let (cx, cy) = world_px(38.72, -9.14, 6);
        assert!((cx / 256.0) as i64 >= 0 && (cy / 256.0) as i64 >= 0);
        assert!(
            t.iter()
                .any(|(_, _, dx, dy)| *dx <= 480 && dx + 256 > 480 && *dy <= 320 && dy + 256 > 320)
        );
        assert!(base_url(1, 2, 3).ends_with("/3/1/2.png"));
        let mut img = blank();
        draw(&mut img, b"not a png", 0, 0, 1.0, false);
        let mut white = RgbaImage::from_pixel(1, 1, Rgba([255, 255, 255, 255]));
        darken(&mut white);
        assert!(white.get_pixel(0, 0)[0] < 30);
        assert_eq!(img.get_pixel(0, 0)[0], 15);
    }
}
