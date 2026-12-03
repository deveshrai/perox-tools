//! One picture's worth of everything both renderers need: the items, the camera's
//! matrices, the size, the background, the grid and the axes marker.

use super::math::{self, M4, V3};
use super::scene::{Item, Lines, Rgba};

pub(crate) struct Frame<'a> {
    /// (id, generation, item): renderers keep GPU copies by id until the generation changes.
    pub items: Vec<(u64, u64, &'a Item)>,
    pub view: M4,
    pub proj: M4,
    /// Pixels drawn (already multiplied by the supersampling factor).
    pub width: u32,
    pub height: u32,
    /// Pixels per point (scale factor × supersampling), for line widths.
    pub px_per_pt: f32,
    pub background: (Rgba, Rgba),
    pub grid: Option<Lines>,
    /// The axes marker: 2D segments in pixels (from, to, colour), drawn on top.
    pub overlay: Vec<Segment2>,
}

impl Frame<'_> {
    pub fn mvp(&self) -> M4 {
        math::mul(&self.proj, &self.view)
    }

    /// For points: pixels across per unit of diameter, at w = 1.
    pub fn point_scale(&self) -> f32 {
        self.proj[5] * self.height as f32 / 2.0
    }
}

/// Lights, in view space (x right, y up, towards the viewer +z).
pub const KEY: V3 = [-0.37, 0.55, 0.75];
pub const FILL: V3 = [0.6, -0.25, 0.45];

/// Two-sided lighting: the colour of a surface with view-space normal `n`, seen from
/// view-space position `p`.
pub fn shade(c: [f32; 3], n: V3, p: V3) -> [f32; 3] {
    let v = math::normalize(math::scale(p, -1.0));
    let mut n = math::normalize(n);
    if math::dot(n, v) < 0.0 {
        n = math::scale(n, -1.0);
    }
    let key = math::normalize(KEY);
    let fill = math::normalize(FILL);
    let d = math::dot(n, key).max(0.0) * 0.72 + math::dot(n, fill).max(0.0) * 0.22;
    let h = math::normalize(math::add(key, v));
    let s = math::dot(n, h).max(0.0).powi(40) * 0.28;
    let rim = (1.0 - math::dot(n, v).max(0.0)).powi(3) * 0.08;
    [0, 1, 2].map(|k| (c[k] * (0.26 + d) + s + rim).min(1.0))
}

/// A 2D segment in pixels, and its colour.
pub type Segment2 = ([f32; 2], [f32; 2], Rgba);

/// The axes marker for a view: three short lines from a corner, in pixels.
pub fn axes_overlay(view: &M4, height: u32, px_per_pt: f32) -> Vec<Segment2> {
    let c = [34.0 * px_per_pt, height as f32 - 34.0 * px_per_pt];
    let len = 22.0 * px_per_pt;
    let axes: [(V3, Rgba); 3] = [
        ([1.0, 0.0, 0.0], [239, 83, 80, 255]),
        ([0.0, 1.0, 0.0], [102, 187, 106, 255]),
        ([0.0, 0.0, 1.0], [66, 165, 245, 255]),
    ];
    let mut out: Vec<(f32, Segment2)> = axes
        .iter()
        .map(|(a, col)| {
            let d = math::rotate(view, *a);
            (d[2], (c, [c[0] + d[0] * len, c[1] - d[1] * len], *col))
        })
        .collect();
    // Farthest first, so the nearest is on top.
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, s)| s).collect()
}

/// A grid on the floor under `b`, its lines a "nice" distance apart.
pub fn grid(b: &math::Bounds, background: Rgba) -> Lines {
    let r = b.radius();
    let c = b.center();
    let raw = r / 4.0;
    let mag = 10f32.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .iter()
        .map(|m| m * mag)
        .find(|s| *s >= raw)
        .unwrap_or(10.0 * mag);
    let n = ((r * 1.6) / step).ceil() as i32;
    let z = if b.is_empty() { 0.0 } else { b.min[2] };
    let (cx, cy) = ((c[0] / step).round() * step, (c[1] / step).round() * step);
    let mix = |t: f32| -> Rgba {
        let k = |v: u8| (f32::from(v) * (1.0 - t) + 255.0 * t) as u8;
        [k(background[0]), k(background[1]), k(background[2]), 255]
    };
    let (minor, major) = (mix(0.07), mix(0.16));
    let mut pos = Vec::new();
    let mut col = Vec::new();
    let ext = n as f32 * step;
    for i in -n..=n {
        let o = i as f32 * step;
        let k = if ((cx + o) / step).round() as i64 % 5 == 0 {
            major
        } else {
            minor
        };
        pos.extend([[cx + o, cy - ext, z], [cx + o, cy + ext, z]]);
        col.extend([k, k]);
        let k = if ((cy + o) / step).round() as i64 % 5 == 0 {
            major
        } else {
            minor
        };
        pos.extend([[cx - ext, cy + o, z], [cx + ext, cy + o, z]]);
        col.extend([k, k]);
    }
    Lines {
        positions: pos,
        colors: col,
        color: minor,
        width: 1.0,
    }
}
