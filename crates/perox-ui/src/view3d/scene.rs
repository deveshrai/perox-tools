//! What a 3D view shows: meshes (triangles), points and lines, in world coordinates (z up).

use std::collections::HashMap;

use super::math::{self, Bounds, V3};

/// Straight RGBA.
pub type Rgba = [u8; 4];

pub(crate) fn rgba(c: slint::Color) -> Rgba {
    [c.red(), c.green(), c.blue(), c.alpha()]
}

/// The colour meshes have unless they're given one.
pub const DEFAULT_MESH: Rgba = [157, 180, 214, 255];
pub const DEFAULT_POINTS: Rgba = [94, 200, 255, 255];
pub const DEFAULT_LINES: Rgba = [226, 232, 240, 255];

/// Triangles, with a normal per vertex (for light), one colour or a colour per vertex.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
    /// Empty: all `color`.
    pub colors: Vec<Rgba>,
    /// Three per triangle.
    pub indices: Vec<u32>,
    pub color: Rgba,
}

/// Points, drawn as small balls `size` across (in the scene's units), or as flat dots.
#[derive(Debug, Clone, PartialEq)]
pub struct Points {
    pub positions: Vec<V3>,
    /// Empty: all `color`.
    pub colors: Vec<Rgba>,
    pub color: Rgba,
    /// Diameter, in the scene's units. 0: a size that suits the cloud.
    pub size: f32,
    /// Flat dots instead of shaded balls.
    pub flat: bool,
}

/// Line segments: positions in pairs.
#[derive(Debug, Clone, PartialEq)]
pub struct Lines {
    pub positions: Vec<V3>,
    /// Empty: all `color`.
    pub colors: Vec<Rgba>,
    pub color: Rgba,
    /// In points (logical pixels).
    pub width: f32,
}

/// Anything a view can show.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Mesh(Mesh),
    Points(Points),
    Lines(Lines),
}

impl From<Mesh> for Item {
    fn from(m: Mesh) -> Self {
        Item::Mesh(m)
    }
}

impl From<Points> for Item {
    fn from(p: Points) -> Self {
        Item::Points(p)
    }
}

impl From<Lines> for Item {
    fn from(l: Lines) -> Self {
        Item::Lines(l)
    }
}

impl Item {
    pub fn bounds(&self) -> Bounds {
        Bounds::of(self.positions())
    }

    pub fn positions(&self) -> &[V3] {
        match self {
            Item::Mesh(m) => &m.positions,
            Item::Points(p) => &p.positions,
            Item::Lines(l) => &l.positions,
        }
    }

    /// Triangles, points or segments.
    pub fn count(&self) -> usize {
        match self {
            Item::Mesh(m) => m.indices.len() / 3,
            Item::Points(p) => p.positions.len(),
            Item::Lines(l) => l.positions.len() / 2,
        }
    }

    pub fn set_color(&mut self, c: slint::Color) {
        let c = rgba(c);
        match self {
            Item::Mesh(m) => {
                m.color = c;
                m.colors.clear();
            }
            Item::Points(p) => {
                p.color = c;
                p.colors.clear();
            }
            Item::Lines(l) => {
                l.color = c;
                l.colors.clear();
            }
        }
    }
}

// ---- meshes ----

impl Mesh {
    /// Triangles (`indices`, three per triangle, into `positions`), smoothly lit except at
    /// edges sharper than 35°.
    pub fn new(positions: Vec<V3>, indices: Vec<u32>) -> Mesh {
        smooth(&positions, &indices, 35.0)
    }

    /// Every three positions a triangle.
    pub fn from_triangles(positions: Vec<V3>) -> Mesh {
        let indices = (0..positions.len() as u32).collect();
        Mesh::new(positions, indices)
    }

    /// Each triangle lit flat.
    pub fn flat(positions: &[V3], indices: &[u32]) -> Mesh {
        smooth(positions, indices, 0.0)
    }

    /// With normals of your own (one per position).
    pub fn with_normals(positions: Vec<V3>, normals: Vec<V3>, indices: Vec<u32>) -> Mesh {
        Mesh {
            positions,
            normals,
            colors: Vec::new(),
            indices,
            color: DEFAULT_MESH,
        }
    }

    pub fn color(mut self, c: slint::Color) -> Mesh {
        self.color = rgba(c);
        self
    }

    /// A colour for each position.
    pub fn vertex_colors(mut self, colors: Vec<slint::Color>) -> Mesh {
        self.colors = colors.into_iter().map(rgba).collect();
        self
    }

    /// Moved by `d`.
    pub fn at(mut self, d: V3) -> Mesh {
        for p in &mut self.positions {
            *p = math::add(*p, d);
        }
        self
    }

    pub fn scaled(mut self, s: f32) -> Mesh {
        for p in &mut self.positions {
            *p = math::scale(*p, s);
        }
        if s < 0.0 {
            for n in &mut self.normals {
                *n = math::scale(*n, -1.0);
            }
        }
        self
    }

    /// Turned `degrees` about `axis` (through the origin).
    pub fn rotated(mut self, axis: V3, degrees: f32) -> Mesh {
        let r = rotation(axis, degrees);
        for p in &mut self.positions {
            *p = r(*p);
        }
        for n in &mut self.normals {
            *n = r(*n);
        }
        self
    }

    /// A box, centred on the origin.
    pub fn cuboid(size: V3) -> Mesh {
        let h = math::scale(size, 0.5);
        let mut pos = Vec::new();
        let mut nrm = Vec::new();
        let mut idx = Vec::new();
        // Each face: its normal and two axes along it.
        let faces: [(V3, V3, V3); 6] = [
            ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
            ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
        ];
        for (n, u, v) in faces {
            let base = pos.len() as u32;
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let p: V3 = std::array::from_fn(|k| (n[k] + a * u[k] + b * v[k]) * h[k]);
                pos.push(p);
                nrm.push(n);
            }
            idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        Mesh::with_normals(pos, nrm, idx)
    }

    pub fn cube(size: f32) -> Mesh {
        Mesh::cuboid([size; 3])
    }

    pub fn sphere(radius: f32) -> Mesh {
        let (rings, segs) = (24usize, 48usize);
        let mut pos = Vec::new();
        let mut nrm = Vec::new();
        for i in 0..=rings {
            let t = std::f32::consts::PI * i as f32 / rings as f32;
            for j in 0..=segs {
                let a = std::f32::consts::TAU * j as f32 / segs as f32;
                let n = [t.sin() * a.cos(), t.sin() * a.sin(), t.cos()];
                nrm.push(n);
                pos.push(math::scale(n, radius));
            }
        }
        let mut idx = Vec::new();
        let w = segs as u32 + 1;
        for i in 0..rings as u32 {
            for j in 0..segs as u32 {
                let (a, b) = (i * w + j, (i + 1) * w + j);
                idx.extend([a, b, b + 1, a, b + 1, a + 1]);
            }
        }
        Mesh::with_normals(pos, nrm, idx)
    }

    /// Along z, centred on the origin, closed at both ends.
    pub fn cylinder(radius: f32, height: f32) -> Mesh {
        Mesh::frustum(radius, radius, height)
    }

    /// Its base at z = −height/2, its tip at +height/2.
    pub fn cone(radius: f32, height: f32) -> Mesh {
        Mesh::frustum(radius, 0.0, height)
    }

    /// A cone cut off: radius `r0` at the bottom, `r1` at the top.
    pub fn frustum(r0: f32, r1: f32, height: f32) -> Mesh {
        let segs = 48;
        let (z0, z1) = (-height / 2.0, height / 2.0);
        let slope = (r0 - r1) / height.max(1e-9);
        let mut pos = Vec::new();
        let mut nrm = Vec::new();
        let mut idx = Vec::new();
        for j in 0..=segs {
            let a = std::f32::consts::TAU * j as f32 / segs as f32;
            let n = math::normalize([a.cos(), a.sin(), slope]);
            pos.push([r0 * a.cos(), r0 * a.sin(), z0]);
            nrm.push(n);
            pos.push([r1 * a.cos(), r1 * a.sin(), z1]);
            nrm.push(n);
        }
        for j in 0..segs as u32 {
            let (a, b) = (2 * j, 2 * j + 2);
            idx.extend([a, b, b + 1, a, b + 1, a + 1]);
        }
        for (r, z, up) in [(r0, z0, false), (r1, z1, true)] {
            if r <= 0.0 {
                continue;
            }
            let centre = pos.len() as u32;
            let n = [0.0, 0.0, if up { 1.0 } else { -1.0 }];
            pos.push([0.0, 0.0, z]);
            nrm.push(n);
            for j in 0..=segs {
                let a = std::f32::consts::TAU * j as f32 / segs as f32;
                pos.push([r * a.cos(), r * a.sin(), z]);
                nrm.push(n);
            }
            for j in 0..segs as u32 {
                let (a, b) = (centre + 1 + j, centre + 2 + j);
                if up {
                    idx.extend([centre, a, b]);
                } else {
                    idx.extend([centre, b, a]);
                }
            }
        }
        Mesh::with_normals(pos, nrm, idx)
    }

    /// A ring in the xy plane: `radius` to the tube's middle, the tube `tube` thick (radius).
    pub fn torus(radius: f32, tube: f32) -> Mesh {
        let (segs, sides) = (64usize, 24usize);
        let mut pos = Vec::new();
        let mut nrm = Vec::new();
        for i in 0..=segs {
            let a = std::f32::consts::TAU * i as f32 / segs as f32;
            for j in 0..=sides {
                let b = std::f32::consts::TAU * j as f32 / sides as f32;
                let n = [b.cos() * a.cos(), b.cos() * a.sin(), b.sin()];
                nrm.push(n);
                pos.push([
                    (radius + tube * b.cos()) * a.cos(),
                    (radius + tube * b.cos()) * a.sin(),
                    tube * b.sin(),
                ]);
            }
        }
        let mut idx = Vec::new();
        let w = sides as u32 + 1;
        for i in 0..segs as u32 {
            for j in 0..sides as u32 {
                let (a, b) = (i * w + j, (i + 1) * w + j);
                idx.extend([a, b, b + 1, a, b + 1, a + 1]);
            }
        }
        Mesh::with_normals(pos, nrm, idx)
    }

    /// A rectangle in the xy plane, facing up.
    pub fn plane(width: f32, depth: f32) -> Mesh {
        let (w, d) = (width / 2.0, depth / 2.0);
        Mesh::with_normals(
            vec![[-w, -d, 0.0], [w, -d, 0.0], [w, d, 0.0], [-w, d, 0.0]],
            vec![[0.0, 0.0, 1.0]; 4],
            vec![0, 1, 2, 0, 2, 3],
        )
    }

    /// A surface z = f(x, y) over a grid, `nx` × `ny` cells from `min` to `max` (x, y).
    pub fn surface(
        min: [f32; 2],
        max: [f32; 2],
        nx: usize,
        ny: usize,
        f: impl Fn(f32, f32) -> f32,
    ) -> Mesh {
        let (nx, ny) = (nx.max(1), ny.max(1));
        let mut pos = Vec::with_capacity((nx + 1) * (ny + 1));
        for j in 0..=ny {
            for i in 0..=nx {
                let x = min[0] + (max[0] - min[0]) * i as f32 / nx as f32;
                let y = min[1] + (max[1] - min[1]) * j as f32 / ny as f32;
                pos.push([x, y, f(x, y)]);
            }
        }
        let w = nx as u32 + 1;
        let mut idx = Vec::with_capacity(nx * ny * 6);
        for j in 0..ny as u32 {
            for i in 0..nx as u32 {
                let a = j * w + i;
                let b = a + w;
                let quad = [a, a + 1, b + 1, a, b + 1, b];
                // Skip cells where the function isn't defined.
                if quad.iter().all(|k| pos[*k as usize][2].is_finite()) {
                    idx.extend(quad);
                }
            }
        }
        let normals = vertex_normals(&pos, &idx);
        Mesh::with_normals(pos, normals, idx)
    }

    pub fn bounds(&self) -> Bounds {
        Bounds::of(&self.positions)
    }
}

/// Area-weighted normals, one per position, ignoring creases.
pub fn vertex_normals(pos: &[V3], idx: &[u32]) -> Vec<V3> {
    let mut n = vec![[0.0f32; 3]; pos.len()];
    for t in idx.as_chunks::<3>().0 {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        if a >= pos.len() || b >= pos.len() || c >= pos.len() {
            continue;
        }
        let f = math::cross(math::sub(pos[b], pos[a]), math::sub(pos[c], pos[a]));
        for k in [a, b, c] {
            n[k] = math::add(n[k], f);
        }
    }
    n.into_iter().map(math::normalize).collect()
}

fn rotation(axis: V3, degrees: f32) -> impl Fn(V3) -> V3 {
    let k = math::normalize(axis);
    let (s, c) = degrees.to_radians().sin_cos();
    move |v| {
        // Rodrigues.
        let kv = math::cross(k, v);
        let kd = math::dot(k, v);
        std::array::from_fn(|i| v[i] * c + kv[i] * s + k[i] * kd * (1.0 - c))
    }
}

/// Lit smoothly where neighbouring triangles meet at less than `crease` degrees (0: flat).
/// Corners at the same place are joined first, so a triangle soup (as in STL) works.
fn smooth(positions: &[V3], indices: &[u32], crease: f32) -> Mesh {
    // Triangles with no area add nothing to the picture and have no normal: dropped.
    let tiny = (Bounds::of(positions).radius() * 1e-6).powi(2);
    let tris: Vec<[usize; 3]> = indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| [t[0] as usize, t[1] as usize, t[2] as usize])
        .filter(|t| t.iter().all(|k| *k < positions.len()))
        .filter(|t| {
            let (a, b, c) = (positions[t[0]], positions[t[1]], positions[t[2]]);
            math::length(math::cross(math::sub(b, a), math::sub(c, a))) > tiny
        })
        .collect();
    // Weld: the same place, the same vertex.
    let r = Bounds::of(positions).radius();
    let q = 1.0 / (r * 1e-6).max(1e-12);
    let key = |p: V3| {
        [
            (p[0] * q).round() as i64,
            (p[1] * q).round() as i64,
            (p[2] * q).round() as i64,
        ]
    };
    let mut weld: HashMap<[i64; 3], usize> = HashMap::new();
    let welded: Vec<usize> = positions
        .iter()
        .map(|p| {
            let n = weld.len();
            *weld.entry(key(*p)).or_insert(n)
        })
        .collect();
    let face_n: Vec<V3> = tris
        .iter()
        .map(|t| {
            let (a, b, c) = (positions[t[0]], positions[t[1]], positions[t[2]]);
            math::cross(math::sub(b, a), math::sub(c, a))
        })
        .collect();
    let mut around: Vec<Vec<usize>> = vec![Vec::new(); weld.len()];
    for (f, t) in tris.iter().enumerate() {
        for k in t {
            let w = welded[*k];
            if around[w].last() != Some(&f) {
                around[w].push(f);
            }
        }
    }
    let cos = crease.to_radians().cos();
    let mut out_pos = Vec::new();
    let mut out_n = Vec::new();
    let mut out_idx = Vec::with_capacity(tris.len() * 3);
    let mut seen: HashMap<(usize, [i32; 3]), u32> = HashMap::new();
    for (f, t) in tris.iter().enumerate() {
        let nf = math::normalize(face_n[f]);
        for k in t {
            let w = welded[*k];
            let n = if crease <= 0.0 {
                nf
            } else {
                let mut s = [0.0; 3];
                for g in &around[w] {
                    if math::dot(nf, math::normalize(face_n[*g])) >= cos {
                        s = math::add(s, face_n[*g]);
                    }
                }
                math::normalize(s)
            };
            let nk = [
                (n[0] * 1000.0) as i32,
                (n[1] * 1000.0) as i32,
                (n[2] * 1000.0) as i32,
            ];
            let i = *seen.entry((w, nk)).or_insert_with(|| {
                out_pos.push(positions[*k]);
                out_n.push(n);
                (out_pos.len() - 1) as u32
            });
            out_idx.push(i);
        }
    }
    Mesh::with_normals(out_pos, out_n, out_idx)
}

// ---- points and lines ----

impl Points {
    pub fn new(positions: Vec<V3>) -> Points {
        Points {
            positions,
            colors: Vec::new(),
            color: DEFAULT_POINTS,
            size: 0.0,
            flat: false,
        }
    }

    /// Each point's diameter, in the scene's units.
    pub fn size(mut self, diameter: f32) -> Points {
        self.size = diameter;
        self
    }

    pub fn color(mut self, c: slint::Color) -> Points {
        self.color = rgba(c);
        self
    }

    pub fn colors(mut self, colors: Vec<slint::Color>) -> Points {
        self.colors = colors.into_iter().map(rgba).collect();
        self
    }

    /// Colours as straight RGBA bytes.
    pub fn rgba(mut self, colors: Vec<Rgba>) -> Points {
        self.colors = colors;
        self
    }

    /// Flat dots, not balls.
    pub fn flat(mut self, flat: bool) -> Points {
        self.flat = flat;
        self
    }

    /// The diameter drawn: `size`, or for 0 one that suits the cloud's spread.
    pub fn diameter(&self) -> f32 {
        if self.size > 0.0 {
            return self.size;
        }
        let r = Bounds::of(&self.positions).radius();
        // About the spacing of points spread over a surface.
        let n = self.positions.len().max(1) as f32;
        (r * 2.0 / n.sqrt() * 0.9).clamp(r * 0.002, r * 0.05)
    }
}

impl Lines {
    /// Segments: positions in pairs.
    pub fn new(positions: Vec<V3>) -> Lines {
        Lines {
            positions,
            colors: Vec::new(),
            color: DEFAULT_LINES,
            width: 1.5,
        }
    }

    pub fn segments(segments: &[[V3; 2]]) -> Lines {
        Lines::new(segments.iter().flatten().copied().collect())
    }

    /// One line through `points`.
    pub fn strip(points: &[V3]) -> Lines {
        Lines::new(points.windows(2).flatten().copied().collect())
    }

    /// The edges of a box.
    pub fn box_edges(min: V3, max: V3) -> Lines {
        let c = |i: usize| -> V3 {
            [
                if i & 1 == 0 { min[0] } else { max[0] },
                if i & 2 == 0 { min[1] } else { max[1] },
                if i & 4 == 0 { min[2] } else { max[2] },
            ]
        };
        let mut s = Vec::new();
        for i in 0..8 {
            for bit in [1, 2, 4] {
                if i & bit == 0 {
                    s.push([c(i), c(i | bit)]);
                }
            }
        }
        Lines::segments(&s)
    }

    pub fn color(mut self, c: slint::Color) -> Lines {
        self.color = rgba(c);
        self
    }

    pub fn colors(mut self, colors: Vec<slint::Color>) -> Lines {
        self.colors = colors.into_iter().map(rgba).collect();
        self
    }

    /// In points.
    pub fn width(mut self, w: f32) -> Lines {
        self.width = w;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitives_and_smoothing() {
        let c = Mesh::cube(2.0);
        assert_eq!(c.indices.len(), 36);
        assert_eq!(c.bounds().max, [1.0; 3]);
        // A soup of a cube's 12 triangles: its edges are sharp, so 24 vertices (4 a face).
        let soup: Vec<V3> = c.indices.iter().map(|i| c.positions[*i as usize]).collect();
        let m = Mesh::from_triangles(soup);
        assert_eq!(m.positions.len(), 24);
        // A sphere's are smooth.
        let s = Mesh::sphere(1.0);
        assert!(
            s.normals
                .iter()
                .zip(&s.positions)
                .all(|(n, p)| math::dot(*n, *p) > 0.99)
        );
        let t = Mesh::cylinder(1.0, 2.0).rotated([1.0, 0.0, 0.0], 90.0);
        let b = t.bounds();
        assert!((b.max[1] - 1.0).abs() < 1e-5 && (b.max[2] - 1.0).abs() < 1e-5);
        let f = Mesh::surface([-1.0, -1.0], [1.0, 1.0], 4, 4, |x, y| {
            if x > 0.6 && y > 0.6 { f32::NAN } else { x * y }
        });
        assert_eq!(f.indices.len() / 6, 15);
        assert_eq!(Lines::box_edges([0.0; 3], [1.0; 3]).positions.len(), 24);
        assert!(Points::new(vec![[0.0; 3], [1.0; 3]]).diameter() > 0.0);
    }
}
