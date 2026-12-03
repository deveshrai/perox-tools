//! Pictures for the 3D view and the flow map, drawn into pixel buffers: a small software
//! rasteriser (perspective, a depth buffer, per-face lighting) for the solid, and the
//! nozzle's section coloured by Mach number.

use crate::mesh::{Mesh, V3};

pub struct Image {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

impl Image {
    fn new(w: u32, h: u32, top: [u8; 3], bottom: [u8; 3]) -> Image {
        let mut px = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            let t = y as f32 / h.max(1) as f32;
            let c: Vec<u8> = (0..3)
                .map(|k| (f32::from(top[k]) * (1.0 - t) + f32::from(bottom[k]) * t) as u8)
                .collect();
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        Image { w, h, px }
    }
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-12);
    [a[0] / l, a[1] / l, a[2] / l]
}

/// Draws `m` seen from `yaw`, `pitch` (radians), filling the picture, in `rgb`.
pub fn solid(m: &Mesh, w: u32, h: u32, yaw: f64, pitch: f64, rgb: [f32; 3]) -> Image {
    let mut img = Image::new(w, h, [18, 28, 46], [7, 13, 24]);
    if m.t.is_empty() || w < 4 || h < 4 {
        return img;
    }
    let (lo, hi) = m.bounds();
    let c = [
        (lo[0] + hi[0]) / 2.0,
        (lo[1] + hi[1]) / 2.0,
        (lo[2] + hi[2]) / 2.0,
    ];
    let radius = (dot(sub(hi, lo), sub(hi, lo))).sqrt() / 2.0;
    // Camera: rotate the model, then look along -z from a distance that fits it.
    let (cy, sy, cp, sp) = (yaw.cos(), yaw.sin(), pitch.cos(), pitch.sin());
    let view = |p: V3| -> V3 {
        let q = sub(p, c);
        let x = q[0] * cy + q[2] * sy;
        let z = -q[0] * sy + q[2] * cy;
        let y = q[1] * cp - z * sp;
        let z2 = q[1] * sp + z * cp;
        [x, y, z2]
    };
    let dist = radius * 3.2;
    let f = f64::from(w.min(h)) * 1.35;
    let pts: Vec<V3> =
        m.v.iter()
            .map(|p| {
                let v = view(*p);
                let d = dist - v[2];
                [
                    f64::from(w) / 2.0 + v[0] * f / d,
                    f64::from(h) / 2.0 - v[1] * f / d,
                    d,
                ]
            })
            .collect();
    let light = norm([-0.4, 0.6, 0.7]);
    let mut depth = vec![f64::MAX; (w * h) as usize];
    for t in &m.t {
        let (a, b, cc) = (pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]);
        // The face's normal in view space, for light and for which way it faces.
        let n = norm(cross(
            sub(view(m.v[t[1] as usize]), view(m.v[t[0] as usize])),
            sub(view(m.v[t[2] as usize]), view(m.v[t[0] as usize])),
        ));
        let facing = n[2];
        let lit = 0.25 + 0.75 * dot(n, light).abs();
        let spec = dot(n, light).max(0.0).powi(24) * 0.35;
        let shade = |k: usize| ((rgb[k] as f64 * lit + spec).min(1.0) * 255.0) as u8;
        // Inside faces darker: the nozzle's bore.
        let col = if facing >= 0.0 {
            [shade(0), shade(1), shade(2)]
        } else {
            [shade(0) / 2, shade(1) / 2, shade(2) / 2]
        };
        let minx = a[0].min(b[0]).min(cc[0]).floor().max(0.0) as i64;
        let maxx = a[0].max(b[0]).max(cc[0]).ceil().min(f64::from(w - 1)) as i64;
        let miny = a[1].min(b[1]).min(cc[1]).floor().max(0.0) as i64;
        let maxy = a[1].max(b[1]).max(cc[1]).ceil().min(f64::from(h - 1)) as i64;
        let area = (b[0] - a[0]) * (cc[1] - a[1]) - (b[1] - a[1]) * (cc[0] - a[0]);
        if area.abs() < 1e-9 {
            continue;
        }
        for y in miny..=maxy {
            for x in minx..=maxx {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let w0 = ((b[0] - px) * (cc[1] - py) - (b[1] - py) * (cc[0] - px)) / area;
                let w1 = ((cc[0] - px) * (a[1] - py) - (cc[1] - py) * (a[0] - px)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let z = w0 * a[2] + w1 * b[2] + w2 * cc[2];
                let i = (y as u32 * w + x as u32) as usize;
                if z < depth[i] {
                    depth[i] = z;
                    img.px[i * 4..i * 4 + 4].copy_from_slice(&[col[0], col[1], col[2], 255]);
                }
            }
        }
    }
    img
}

/// A colour for Mach `m` from 0 to `max`: blue, cyan, green, yellow, red.
pub fn mach_colour(m: f64, max: f64) -> [u8; 3] {
    let t = (m / max.max(1.0)).clamp(0.0, 1.0);
    let stops: [(f64, [f64; 3]); 5] = [
        (0.0, [30.0, 64.0, 175.0]),
        (0.25, [14.0, 165.0, 233.0]),
        (0.5, [34.0, 197.0, 94.0]),
        (0.75, [250.0, 204.0, 21.0]),
        (1.0, [239.0, 68.0, 68.0]),
    ];
    for w in stops.windows(2) {
        if t <= w[1].0 {
            let u = (t - w[0].0) / (w[1].0 - w[0].0);
            return [0, 1, 2].map(|k| (w[0].1[k] + u * (w[1].1[k] - w[0].1[k])) as u8);
        }
    }
    [239, 68, 68]
}

/// The nozzle's section (above and below the axis), each column coloured by the Mach
/// number there, the wall drawn over it.
pub fn flow_map(contour: &[(f64, f64)], machs: &[f64], w: u32, h: u32) -> Image {
    let mut img = Image::new(w, h, [7, 13, 24], [7, 13, 24]);
    if contour.len() < 2 || w < 8 || h < 8 {
        return img;
    }
    let len = contour.last().map_or(1.0, |p| p.0).max(1e-9);
    let rmax = contour.iter().map(|p| p.1).fold(0.0, f64::max).max(1e-9);
    let s = (f64::from(w) * 0.94 / len).min(f64::from(h) * 0.46 / rmax);
    let x0 = (f64::from(w) - len * s) / 2.0;
    let mid = f64::from(h) / 2.0;
    let max_m = machs.iter().copied().fold(1.0, f64::max);
    for px in 0..w {
        let x = (f64::from(px) - x0) / s;
        if x < 0.0 || x > len {
            continue;
        }
        let k = contour
            .partition_point(|p| p.0 < x)
            .clamp(1, contour.len() - 1);
        let (a, b) = (contour[k - 1], contour[k]);
        let t = if b.0 > a.0 {
            (x - a.0) / (b.0 - a.0)
        } else {
            0.0
        };
        let r = a.1 + t * (b.1 - a.1);
        let m = machs[k - 1] + t * (machs[k] - machs[k - 1]);
        let col = mach_colour(m, max_m);
        let half = r * s;
        let (top, bottom) = (
            (mid - half).max(0.0) as u32,
            (mid + half).min(f64::from(h - 1)) as u32,
        );
        for py in top..=bottom {
            let i = ((py * w + px) * 4) as usize;
            img.px[i..i + 4].copy_from_slice(&[col[0], col[1], col[2], 255]);
        }
        for edge in [top, bottom] {
            for d in 0..3u32 {
                let py = if edge == top {
                    edge.saturating_sub(d)
                } else {
                    (edge + d).min(h - 1)
                };
                let i = ((py * w + px) * 4) as usize;
                img.px[i..i + 4].copy_from_slice(&[226, 232, 240, 255]);
            }
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_something() {
        let m = crate::mesh::revolve(&[(0.0, 0.05), (0.2, 0.02), (0.4, 0.08)], 0.003, 24);
        let img = solid(&m, 200, 120, 0.6, 0.3, [0.8, 0.5, 0.3]);
        let lit = img.px.chunks(4).filter(|p| p[0] > 80).count();
        assert!(lit > 1000, "{lit}");
        let map = flow_map(
            &[(0.0, 0.05), (0.2, 0.02), (0.4, 0.08)],
            &[0.1, 1.0, 3.0],
            300,
            120,
        );
        assert_eq!(map.px.len(), 300 * 120 * 4);
        assert_eq!(mach_colour(0.0, 3.0), [30, 64, 175]);
    }
}
