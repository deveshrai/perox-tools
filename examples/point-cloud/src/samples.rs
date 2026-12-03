//! Made-up scans to try things on: points sampled over a surface, with a scanner's noise
//! and a few stray points.

use perox_ui::view3d::V3;

use crate::cloud::Cloud;

pub const NAMES: [&str; 4] = [
    "Scanned vase",
    "Terrain (LiDAR)",
    "Torus knot",
    "Lumpy pebble",
];

/// A small, repeatable random source.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    /// Roughly normal, mean 0, deviation 1.
    fn gauss(&mut self) -> f32 {
        (0..4).map(|_| self.next()).sum::<f32>() * 1.732 - 3.464
    }
}

pub fn make(which: usize) -> Cloud {
    let mut r = Rng(0x9e37_79b9_7f4a_7c15 ^ (which as u64 + 1));
    let mut c = match which {
        0 => vase(&mut r),
        1 => terrain(&mut r),
        2 => knot(&mut r),
        _ => pebble(&mut r),
    };
    // Stray points: 0.5% of them, anywhere in the box.
    let b = c.bounds();
    let strays = c.len() / 200;
    for _ in 0..strays {
        c.pos.push(std::array::from_fn(|k| {
            b.min[k] + (b.max[k] - b.min[k]) * (r.next() * 1.3 - 0.15)
        }));
        if !c.col.is_empty() {
            c.col.push([200, 200, 200, 255]);
        }
    }
    c
}

fn jitter(p: V3, r: &mut Rng, s: f32) -> V3 {
    [
        p[0] + r.gauss() * s,
        p[1] + r.gauss() * s,
        p[2] + r.gauss() * s,
    ]
}

/// A glazed vase with walls (outside, inside, rim and base): a closed shape.
fn vase(r: &mut Rng) -> Cloud {
    let mut c = Cloud::default();
    let radius = |z: f32| 0.32 + 0.16 * (z * 4.2 - 1.2).sin() + 0.05 * (z * 11.0).sin() * (1.0 - z);
    let h = 1.1;
    let wall = 0.035;
    let n = 70_000;
    for _ in 0..n {
        let (z, a) = (r.next() * h, r.next() * std::f32::consts::TAU);
        let which = r.next();
        let (p, glaze) = if which < 0.62 {
            let rr = radius(z / h);
            ([rr * a.cos(), rr * a.sin(), z], true)
        } else if which < 0.9 {
            let rr = radius(z / h) - wall;
            ([rr * a.cos(), rr * a.sin(), z.max(0.06)], false)
        } else if which < 0.95 {
            // The rim.
            let t = r.next();
            let rr = radius(1.0) - wall * t;
            ([rr * a.cos(), rr * a.sin(), h], true)
        } else {
            // The base, top and bottom.
            let rr = radius(0.0) * r.next().sqrt();
            (
                [
                    rr * a.cos(),
                    rr * a.sin(),
                    if r.next() < 0.5 { 0.0 } else { 0.06 },
                ],
                false,
            )
        };
        c.pos.push(jitter(p, r, 0.002));
        // Blue glaze with a band; the inside unglazed clay.
        let band = ((p[2] * 9.0).sin() > 0.75) as u8;
        c.col.push(if glaze {
            if band == 1 {
                [235, 215, 160, 255]
            } else {
                [40, 90, 170, 255]
            }
        } else {
            [190, 140, 105, 255]
        });
    }
    c
}

/// Rolling ground with trees, as an airborne scanner sees it.
fn terrain(r: &mut Rng) -> Cloud {
    let mut c = Cloud::default();
    let ground = |x: f32, y: f32| {
        8.0 * (x * 0.021).sin() * (y * 0.017).cos()
            + 4.0 * (x * 0.053 + 1.0).sin() * (y * 0.047).sin()
            + 1.5 * ((x + y) * 0.13).sin()
    };
    let trees: Vec<(f32, f32, f32)> = (0..60)
        .map(|_| (r.next() * 200.0, r.next() * 200.0, 4.0 + r.next() * 6.0))
        .collect();
    // Scan lines across, a little uneven.
    for line in 0..360 {
        let y0 = line as f32 * 0.56;
        for k in 0..340 {
            let x = k as f32 * 0.59 + r.next() * 0.3;
            let y = y0 + r.next() * 0.3;
            let g = ground(x, y);
            // A tree here?
            let tree = trees
                .iter()
                .find(|(tx, ty, h)| ((x - tx).powi(2) + (y - ty).powi(2)).sqrt() < h * 0.35);
            let (z, col) = match tree {
                Some((tx, ty, h)) if r.next() < 0.8 => {
                    let d = ((x - tx).powi(2) + (y - ty).powi(2)).sqrt() / (h * 0.35);
                    (
                        ground(*tx, *ty) + h * (1.0 - d * 0.8) + r.gauss() * 0.3,
                        [46, 110 + (r.next() * 40.0) as u8, 52, 255],
                    )
                }
                _ => {
                    let t = ((g + 14.0) / 28.0).clamp(0.0, 1.0);
                    (
                        g,
                        [
                            (120.0 + 60.0 * t) as u8,
                            (130.0 + 30.0 * t) as u8,
                            (80.0 + 20.0 * t) as u8,
                            255,
                        ],
                    )
                }
            };
            c.pos.push([x, y, z + r.gauss() * 0.04]);
            c.col.push(col);
        }
    }
    c
}

/// A (2, 3) torus knot: a tube around the curve.
fn knot(r: &mut Rng) -> Cloud {
    let mut c = Cloud::default();
    let curve = |t: f32| {
        let (p, q) = (2.0, 3.0);
        let rr = 1.0 + 0.45 * (q * t).cos();
        [rr * (p * t).cos(), rr * (p * t).sin(), 0.45 * (q * t).sin()]
    };
    let tube = 0.16;
    for _ in 0..80_000 {
        let t = r.next() * std::f32::consts::TAU;
        let a = r.next() * std::f32::consts::TAU;
        let (p0, p1) = (curve(t), curve(t + 1e-3));
        let d = perox_ui::view3d::math::normalize(perox_ui::view3d::math::sub(p1, p0));
        let up = if d[2].abs() < 0.9 {
            [0.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let u = perox_ui::view3d::math::normalize(perox_ui::view3d::math::cross(d, up));
        let v = perox_ui::view3d::math::cross(d, u);
        let p: V3 = std::array::from_fn(|k| p0[k] + tube * (a.cos() * u[k] + a.sin() * v[k]));
        c.pos.push(jitter(p, r, 0.003));
        let h = t / std::f32::consts::TAU;
        let rgb =
            |o: f32| ((((h + o) * std::f32::consts::TAU).sin() * 0.5 + 0.5) * 200.0 + 40.0) as u8;
        c.col.push([rgb(0.0), rgb(0.33), rgb(0.67), 255]);
    }
    c
}

/// A smooth lumpy stone.
fn pebble(r: &mut Rng) -> Cloud {
    let mut c = Cloud::default();
    for _ in 0..50_000 {
        let z = r.next() * 2.0 - 1.0;
        let a = r.next() * std::f32::consts::TAU;
        let s = (1.0 - z * z).sqrt();
        let n = [s * a.cos(), s * a.sin(), z];
        let bump =
            1.0 + 0.12 * (3.0 * n[0]).sin() * (2.0 * n[1]).cos() + 0.08 * (5.0 * n[2] + 1.0).sin();
        let p = [n[0] * bump * 1.3, n[1] * bump, n[2] * bump * 0.7];
        c.pos.push(jitter(p, r, 0.006));
        let g = (150.0 + 40.0 * (n[0] * 7.0).sin() * (n[2] * 5.0).cos()) as u8;
        c.col.push([
            g,
            (f32::from(g) * 0.92) as u8,
            (f32::from(g) * 0.8) as u8,
            255,
        ]);
    }
    c
}
