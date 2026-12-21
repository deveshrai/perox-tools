//! The 3D view: the ground around a track as a shaded surface, the track laid on it.
//! Heights come from elevation tiles when they've arrived, otherwise from the track's
//! own heights (spread out, so there's still a landscape offline).

use std::collections::HashMap;

use perox_ui::view3d::{Lines, Mesh, V3};
use slint::Color;

use crate::tiles::{self, Key, Layer};
use crate::track::Track;

/// Metres east and north of an origin, near enough for a few tens of kilometres.
#[derive(Debug, Clone, Copy)]
pub struct Local {
    lat0: f64,
    lon0: f64,
    kx: f64,
}

impl Local {
    pub fn new(lat0: f64, lon0: f64) -> Local {
        Local {
            lat0,
            lon0,
            kx: 111_320.0 * lat0.to_radians().cos(),
        }
    }

    pub fn xy(&self, lat: f64, lon: f64) -> (f64, f64) {
        ((lon - self.lon0) * self.kx, (lat - self.lat0) * 110_540.0)
    }

    pub fn lat_lon(&self, x: f64, y: f64) -> (f64, f64) {
        (self.lat0 + y / 110_540.0, self.lon0 + x / self.kx)
    }
}

/// The area the 3D view shows: the track's box and a margin, (south, west, north, east).
pub fn area(t: &Track) -> Option<(f64, f64, f64, f64)> {
    let (s, w, n, e) = t.bounds()?;
    let l = Local::new((s + n) / 2.0, (w + e) / 2.0);
    let (x0, y0) = l.xy(s, w);
    let (x1, y1) = l.xy(n, e);
    let half = ((x1 - x0).max(y1 - y0) / 2.0 * 1.3).max(600.0);
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (s, w) = l.lat_lon(cx - half, cy - half);
    let (n, e) = l.lat_lon(cx + half, cy + half);
    Some((s, w, n, e))
}

/// The elevation tiles for an area: the deepest zoom that needs at most 9.
pub fn tiles_for(a: (f64, f64, f64, f64)) -> Vec<Key> {
    for z in (5..=13u8).rev() {
        let (x0, y0) = tiles::to_pixel(a.2, a.1, z as f64);
        let (x1, y1) = tiles::to_pixel(a.0, a.3, z as f64);
        let (tx0, ty0, tx1, ty1) = (
            (x0 / 256.0) as u32,
            (y0 / 256.0) as u32,
            (x1 / 256.0) as u32,
            (y1 / 256.0) as u32,
        );
        if (tx1 - tx0 + 1) * (ty1 - ty0 + 1) <= 9 {
            let mut out = Vec::new();
            for y in ty0..=ty1 {
                for x in tx0..=tx1 {
                    out.push(Key {
                        layer: Layer::Terrain,
                        z,
                        x,
                        y,
                    });
                }
            }
            return out;
        }
    }
    Vec::new()
}

/// Height at a place from elevation tiles (bilinear), if they're all here.
pub fn from_tiles(
    images: &HashMap<Key, image::RgbaImage>,
    z: u8,
    lat: f64,
    lon: f64,
) -> Option<f64> {
    let (x, y) = tiles::to_pixel(lat, lon, z as f64);
    let (x, y) = (x - 0.5, y - 0.5);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let at = |px: i64, py: i64| -> Option<f64> {
        let k = Key {
            layer: Layer::Terrain,
            z,
            x: px.div_euclid(256) as u32,
            y: py.div_euclid(256) as u32,
        };
        let img = images.get(&k)?;
        let p = img.get_pixel(px.rem_euclid(256) as u32, py.rem_euclid(256) as u32);
        Some(tiles::terrarium(p[0], p[1], p[2]))
    };
    let (ix, iy) = (x.floor() as i64, y.floor() as i64);
    let (a, b, c, d) = (
        at(ix, iy)?,
        at(ix + 1, iy)?,
        at(ix, iy + 1)?,
        at(ix + 1, iy + 1)?,
    );
    Some(a * (1.0 - fx) * (1.0 - fy) + b * fx * (1.0 - fy) + c * (1.0 - fx) * fy + d * fx * fy)
}

/// Heights spread out from the track's own: inverse-distance weighting over up to 300
/// of its points.
pub fn from_track(t: &Track, l: &Local) -> impl Fn(f64, f64) -> Option<f64> {
    let with: Vec<(f64, f64, f64)> = t
        .points
        .iter()
        .filter_map(|p| p.ele.map(|e| (p.lat, p.lon, e)))
        .collect();
    let step = (with.len() / 300).max(1);
    let pts: Vec<(f64, f64, f64)> = with
        .iter()
        .step_by(step)
        .map(|&(la, lo, e)| {
            let (x, y) = l.xy(la, lo);
            (x, y, e)
        })
        .collect();
    let l = *l;
    move |lat, lon| {
        if pts.is_empty() {
            return None;
        }
        let (x, y) = l.xy(lat, lon);
        let (mut num, mut den) = (0.0, 0.0);
        for &(px, py, e) in &pts {
            let d2 = (px - x).powi(2) + (py - y).powi(2);
            if d2 < 1.0 {
                return Some(e);
            }
            let w = 1.0 / (d2 * d2.sqrt());
            num += w * e;
            den += w;
        }
        Some(num / den)
    }
}

fn shade(t: f64) -> Color {
    // Green valleys, brown slopes, grey rock, snow on the tops.
    let stops: [(f64, [f64; 3]); 4] = [
        (0.0, [77.0, 124.0, 15.0]),
        (0.45, [161.0, 128.0, 70.0]),
        (0.8, [120.0, 113.0, 108.0]),
        (1.0, [245.0, 245.0, 244.0]),
    ];
    let t = t.clamp(0.0, 1.0);
    let i = stops.iter().rposition(|s| s.0 <= t).unwrap_or(0).min(2);
    let (a, b) = (stops[i], stops[i + 1]);
    let f = (t - a.0) / (b.0 - a.0);
    let c = |k: usize| (a.1[k] + (b.1[k] - a.1[k]) * f) as u8;
    Color::from_rgb_u8(c(0), c(1), c(2))
}

pub struct Scene {
    pub ground: Mesh,
    pub line: Lines,
    /// Where the heights came from: true for elevation tiles.
    pub real: bool,
}

/// Builds the scene: `cells` squares on a side; heights `exaggerated`.
pub fn build(
    t: &Track,
    images: &HashMap<Key, image::RgbaImage>,
    cells: usize,
    exaggerate: f64,
) -> Option<Scene> {
    let a = area(t)?;
    let l = Local::new((a.0 + a.2) / 2.0, (a.1 + a.3) / 2.0);
    let keys = tiles_for(a);
    let z = keys.first().map(|k| k.z);
    let real = z.is_some() && keys.iter().all(|k| images.contains_key(k));
    let guess = from_track(t, &l);
    let height = |lat: f64, lon: f64| -> Option<f64> {
        if real && let Some(z) = z {
            from_tiles(images, z, lat, lon)
        } else {
            guess(lat, lon)
        }
    };
    let (x0, y0) = l.xy(a.0, a.1);
    let (x1, y1) = l.xy(a.2, a.3);
    let n = cells.max(4);
    let mut hs = vec![0.0f64; (n + 1) * (n + 1)];
    for j in 0..=n {
        for i in 0..=n {
            let x = x0 + (x1 - x0) * i as f64 / n as f64;
            let y = y0 + (y1 - y0) * j as f64 / n as f64;
            let (la, lo) = l.lat_lon(x, y);
            hs[j * (n + 1) + i] = height(la, lo).unwrap_or(0.0);
        }
    }
    let lo = hs.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = hs
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max)
        .max(lo + 1.0);
    let base = lo;
    let k = exaggerate;
    let ground = Mesh::surface(
        [x0 as f32, y0 as f32],
        [x1 as f32, y1 as f32],
        n,
        n,
        |x, y| {
            let i = (((x as f64 - x0) / (x1 - x0) * n as f64).round() as usize).min(n);
            let j = (((y as f64 - y0) / (y1 - y0) * n as f64).round() as usize).min(n);
            ((hs[j * (n + 1) + i] - base) * k) as f32
        },
    );
    let colours: Vec<Color> = ground
        .positions
        .iter()
        .map(|p| shade((p[2] as f64 / k + base - lo) / (hi - lo)))
        .collect();
    let ground = ground.vertex_colors(colours);
    // The track, a little above the ground so it isn't hidden in it.
    let path: Vec<V3> = t
        .points
        .iter()
        .map(|p| {
            let (x, y) = l.xy(p.lat, p.lon);
            let g = if real {
                height(p.lat, p.lon)
            } else {
                p.ele.or_else(|| height(p.lat, p.lon))
            };
            [
                x as f32,
                y as f32,
                ((g.unwrap_or(base) - base) * k + 6.0 * k) as f32,
            ]
        })
        .collect();
    let line = Lines::strip(&path)
        .color(Color::from_rgb_u8(239, 68, 68))
        .width(3.5);
    Some(Scene { ground, line, real })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::Point;

    #[test]
    fn a_scene_from_the_track_alone() {
        let points = (0..40)
            .map(|i| {
                let a = i as f64 / 40.0 * std::f64::consts::TAU;
                Point {
                    lat: 46.56 + 0.01 * a.sin(),
                    lon: 7.96 + 0.014 * a.cos(),
                    ele: Some(1500.0 + 300.0 * a.sin()),
                    ..Default::default()
                }
            })
            .collect();
        let t = Track {
            points,
            ..Default::default()
        };
        let a = area(&t).unwrap();
        assert!(
            a.0 < 46.55 && a.2 > 46.57 && a.1 < 7.946 && a.3 > 7.974,
            "{a:?}"
        );
        let keys = tiles_for(a);
        assert!(!keys.is_empty() && keys.len() <= 9 && keys.iter().all(|k| k.z == keys[0].z));
        let s = build(&t, &HashMap::new(), 32, 1.0).unwrap();
        assert!(!s.real);
        assert_eq!(s.ground.positions.len(), 33 * 33);
        // The highest ground is near the track's highest point, about 600 m above its lowest.
        let top = s.ground.positions.iter().map(|p| p[2]).fold(0.0, f32::max);
        assert!((450.0..=620.0).contains(&top), "{top}");
        // With tiles, heights come from them: a flat 1000 m everywhere.
        let mut imgs = HashMap::new();
        for k in &keys {
            imgs.insert(
                *k,
                image::RgbaImage::from_pixel(256, 256, image::Rgba([131, 232, 0, 255])),
            );
        }
        assert_eq!(from_tiles(&imgs, keys[0].z, 46.56, 7.96), Some(1000.0));
        let s = build(&t, &imgs, 16, 1.0).unwrap();
        assert!(s.real);
        assert!(s.ground.positions.iter().all(|p| p[2].abs() < 1e-3));
    }
}
