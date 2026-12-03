//! The software renderer: where there's no OpenGL (the software renderer, a headless
//! test), the picture is drawn on the CPU, on every core: triangles with a depth buffer
//! and lighting per vertex, points as shaded balls, lines with a width.

use super::frame::{self, Frame};
use super::math::{self, V3};
use super::scene::{Item, Rgba};

struct Tri {
    x: [f32; 3],
    y: [f32; 3],
    z: [f32; 3],
    c: [[f32; 3]; 3],
}

struct Dot {
    x: f32,
    y: f32,
    z: f32,
    r: f32,
    c: [f32; 3],
    flat: bool,
}

struct Seg {
    a: [f32; 3],
    b: [f32; 3],
    c: [f32; 3],
    half: f32,
}

/// Clip-space vertex with a colour.
#[derive(Clone, Copy)]
struct CV {
    p: [f32; 4],
    c: [f32; 3],
}

fn lerp(a: CV, b: CV, t: f32) -> CV {
    CV {
        p: std::array::from_fn(|k| a.p[k] + (b.p[k] - a.p[k]) * t),
        c: std::array::from_fn(|k| a.c[k] + (b.c[k] - a.c[k]) * t),
    }
}

/// A polygon cut by the near plane (w ≥ near).
fn clip_near(poly: &[CV], near: f32) -> Vec<CV> {
    let mut out = Vec::with_capacity(4);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (ia, ib) = (a.p[3] >= near, b.p[3] >= near);
        if ia {
            out.push(a);
        }
        if ia != ib {
            out.push(lerp(a, b, (near - a.p[3]) / (b.p[3] - a.p[3])));
        }
    }
    out
}

fn unit(c: Rgba) -> [f32; 3] {
    [
        f32::from(c[0]) / 255.0,
        f32::from(c[1]) / 255.0,
        f32::from(c[2]) / 255.0,
    ]
}

/// Draws the frame: RGBA bytes, `width` × `height` divided by `ss` (the frame is drawn
/// `ss` times larger and averaged down).
pub(crate) fn render(f: &Frame, ss: u32) -> (u32, u32, Vec<u8>) {
    let (w, h) = (f.width.max(1), f.height.max(1));
    let mvp = f.mvp();
    let near = 1e-4;
    let to_screen = |p: [f32; 4]| -> [f32; 3] {
        [
            (p[0] / p[3] * 0.5 + 0.5) * w as f32,
            (0.5 - p[1] / p[3] * 0.5) * h as f32,
            p[2] / p[3],
        ]
    };
    let mut tris: Vec<Tri> = Vec::new();
    let mut dots: Vec<Dot> = Vec::new();
    let mut segs: Vec<Seg> = Vec::new();
    let add_lines = |l: &super::scene::Lines, segs: &mut Vec<Seg>| {
        let half = (l.width * f.px_per_pt / 2.0).max(0.5);
        for (k, pair) in l.positions.as_chunks::<2>().0.iter().enumerate() {
            let c = unit(*l.colors.get(2 * k).unwrap_or(&l.color));
            let mut a = CV {
                p: math::transform(&mvp, pair[0]),
                c,
            };
            let mut b = CV {
                p: math::transform(&mvp, pair[1]),
                c,
            };
            if a.p[3] < near && b.p[3] < near {
                continue;
            }
            if a.p[3] < near {
                a = lerp(a, b, (near - a.p[3]) / (b.p[3] - a.p[3]));
            } else if b.p[3] < near {
                b = lerp(b, a, (near - b.p[3]) / (a.p[3] - b.p[3]));
            }
            segs.push(Seg {
                a: to_screen(a.p),
                b: to_screen(b.p),
                c,
                half,
            });
        }
    };
    if let Some(g) = &f.grid {
        add_lines(g, &mut segs);
    }
    for (_, _, item) in &f.items {
        match item {
            Item::Mesh(m) => {
                let base = unit(m.color);
                let verts: Vec<CV> = par(m.positions.len(), |r| {
                    r.map(|i| {
                        let p = m.positions[i];
                        let vp = math::transform(&f.view, p);
                        let n =
                            math::rotate(&f.view, *m.normals.get(i).unwrap_or(&[0.0, 0.0, 1.0]));
                        let c = m.colors.get(i).map_or(base, |c| unit(*c));
                        CV {
                            p: math::transform(&mvp, p),
                            c: frame::shade(c, n, [vp[0], vp[1], vp[2]]),
                        }
                    })
                    .collect()
                });
                let (fw, fh) = (w as f32, h as f32);
                let n = m.indices.len() / 3;
                tris.extend(par(n, |r| {
                    let mut out = Vec::with_capacity(r.len());
                    for t in r {
                        let ix = &m.indices[t * 3..t * 3 + 3];
                        let (Some(&a), Some(&b), Some(&c)) = (
                            verts.get(ix[0] as usize),
                            verts.get(ix[1] as usize),
                            verts.get(ix[2] as usize),
                        ) else {
                            continue;
                        };
                        let mut push = |a: CV, b: CV, c: CV| {
                            let (sa, sb, sc) = (to_screen(a.p), to_screen(b.p), to_screen(c.p));
                            // Off the picture: skip.
                            if sa[0].max(sb[0]).max(sc[0]) < 0.0
                                || sa[0].min(sb[0]).min(sc[0]) > fw
                                || sa[1].max(sb[1]).max(sc[1]) < 0.0
                                || sa[1].min(sb[1]).min(sc[1]) > fh
                            {
                                return;
                            }
                            out.push(Tri {
                                x: [sa[0], sb[0], sc[0]],
                                y: [sa[1], sb[1], sc[1]],
                                z: [sa[2], sb[2], sc[2]],
                                c: [a.c, b.c, c.c],
                            });
                        };
                        if a.p[3] >= near && b.p[3] >= near && c.p[3] >= near {
                            push(a, b, c);
                        } else {
                            let poly = clip_near(&[a, b, c], near);
                            for k in 1..poly.len().saturating_sub(1) {
                                push(poly[0], poly[k], poly[k + 1]);
                            }
                        }
                    }
                    out
                }));
            }
            Item::Points(p) => {
                let d = p.diameter() * f.point_scale() / 2.0;
                let base = unit(p.color);
                for (i, q) in p.positions.iter().enumerate() {
                    let c = math::transform(&mvp, *q);
                    if c[3] < near {
                        continue;
                    }
                    let s = to_screen(c);
                    dots.push(Dot {
                        x: s[0],
                        y: s[1],
                        z: s[2],
                        r: (d / c[3]).max(0.7),
                        c: p.colors.get(i).map_or(base, |c| unit(*c)),
                        flat: p.flat,
                    });
                }
            }
            Item::Lines(l) => add_lines(l, &mut segs),
        }
    }

    let mut color = vec![0u8; (w * h * 4) as usize];
    let mut depth = vec![f32::INFINITY; (w * h) as usize];
    let (top, bottom) = (unit(f.background.0), unit(f.background.1));
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, 16);
    let band = h.div_ceil(threads as u32 * 2).max(8);
    std::thread::scope(|scope| {
        let mut rest_c: &mut [u8] = &mut color;
        let mut rest_d: &mut [f32] = &mut depth;
        let mut y0 = 0;
        while y0 < h {
            let y1 = (y0 + band).min(h);
            let (c, rc) = std::mem::take(&mut rest_c).split_at_mut(((y1 - y0) * w * 4) as usize);
            let (d, rd) = std::mem::take(&mut rest_d).split_at_mut(((y1 - y0) * w) as usize);
            rest_c = rc;
            rest_d = rd;
            let (tris, dots, segs) = (&tris, &dots, &segs);
            scope.spawn(move || {
                let mut b = Band { y0, y1, w, c, d };
                for y in y0..y1 {
                    let t = y as f32 / h as f32;
                    let col: [u8; 3] =
                        [0, 1, 2].map(|k| ((top[k] * (1.0 - t) + bottom[k] * t) * 255.0) as u8);
                    for x in 0..w {
                        let i = (((y - y0) * w + x) * 4) as usize;
                        b.c[i..i + 4].copy_from_slice(&[col[0], col[1], col[2], 255]);
                    }
                }
                for t in tris {
                    b.triangle(t);
                }
                for s in segs {
                    b.segment(s);
                }
                for p in dots {
                    b.dot(p);
                }
            });
            y0 = y1;
        }
    });
    // The axes marker, on top.
    {
        let mut b = Band {
            y0: 0,
            y1: h,
            w,
            c: &mut color,
            d: &mut depth,
        };
        // In front of everything, each over the one before.
        for (k, (a, e, col)) in f.overlay.iter().enumerate() {
            let z = -2.0 - k as f32;
            b.segment(&Seg {
                a: [a[0], a[1], z],
                b: [e[0], e[1], z],
                c: unit(*col),
                half: f.px_per_pt.max(1.0),
            });
        }
    }
    if ss <= 1 {
        return (w, h, color);
    }
    // Average each ss × ss block.
    let (ow, oh) = ((w / ss).max(1), (h / ss).max(1));
    let mut out = vec![0u8; (ow * oh * 4) as usize];
    let n = ss * ss;
    for y in 0..oh {
        for x in 0..ow {
            let mut acc = [0u32; 3];
            for dy in 0..ss {
                for dx in 0..ss {
                    let i = (((y * ss + dy) * w + x * ss + dx) * 4) as usize;
                    for k in 0..3 {
                        acc[k] += u32::from(color[i + k]);
                    }
                }
            }
            let o = ((y * ow + x) * 4) as usize;
            out[o..o + 4].copy_from_slice(&[
                (acc[0] / n) as u8,
                (acc[1] / n) as u8,
                (acc[2] / n) as u8,
                255,
            ]);
        }
    }
    (ow, oh, out)
}

/// `f` over 0..n in pieces, on every core; the results in order.
fn par<U: Send>(n: usize, f: impl Fn(std::ops::Range<usize>) -> Vec<U> + Sync) -> Vec<U> {
    let threads = std::thread::available_parallelism()
        .map_or(4, |t| t.get())
        .clamp(1, 16);
    if n < 20_000 || threads == 1 {
        return f(0..n);
    }
    let chunk = n.div_ceil(threads);
    let f = &f;
    std::thread::scope(|s| {
        let parts: Vec<_> = (0..threads)
            .map(|k| s.spawn(move || f(k * chunk..((k + 1) * chunk).min(n))))
            .collect();
        parts
            .into_iter()
            .flat_map(|p| p.join().unwrap_or_default())
            .collect()
    })
}

struct Band<'a> {
    y0: u32,
    y1: u32,
    w: u32,
    c: &'a mut [u8],
    d: &'a mut [f32],
}

impl Band<'_> {
    fn put(&mut self, x: i64, y: i64, z: f32, c: [f32; 3]) {
        if x < 0 || x >= i64::from(self.w) || y < i64::from(self.y0) || y >= i64::from(self.y1) {
            return;
        }
        let i = ((y as u32 - self.y0) * self.w + x as u32) as usize;
        if z < self.d[i] {
            self.d[i] = z;
            self.c[i * 4] = (c[0].clamp(0.0, 1.0) * 255.0) as u8;
            self.c[i * 4 + 1] = (c[1].clamp(0.0, 1.0) * 255.0) as u8;
            self.c[i * 4 + 2] = (c[2].clamp(0.0, 1.0) * 255.0) as u8;
        }
    }

    fn triangle(&mut self, t: &Tri) {
        let miny = t.y[0].min(t.y[1]).min(t.y[2]).floor().max(self.y0 as f32) as i64;
        let maxy = t.y[0]
            .max(t.y[1])
            .max(t.y[2])
            .ceil()
            .min(self.y1 as f32 - 1.0) as i64;
        if miny > maxy {
            return;
        }
        let minx = t.x[0].min(t.x[1]).min(t.x[2]).floor().max(0.0) as i64;
        let maxx = t.x[0]
            .max(t.x[1])
            .max(t.x[2])
            .ceil()
            .min(self.w as f32 - 1.0) as i64;
        if minx > maxx {
            return;
        }
        let area = (t.x[1] - t.x[0]) * (t.y[2] - t.y[0]) - (t.y[1] - t.y[0]) * (t.x[2] - t.x[0]);
        if area.abs() < 1e-12 {
            return;
        }
        let inv = 1.0 / area;
        // Edge functions, stepped along each row.
        let e = |i: usize, j: usize, px: f32, py: f32| {
            (t.x[j] - t.x[i]) * (py - t.y[i]) - (t.y[j] - t.y[i]) * (px - t.x[i])
        };
        for y in miny..=maxy {
            let py = y as f32 + 0.5;
            let px0 = minx as f32 + 0.5;
            let mut w0 = e(1, 2, px0, py) * inv;
            let mut w1 = e(2, 0, px0, py) * inv;
            let dw0 = -(t.y[2] - t.y[1]) * inv;
            let dw1 = -(t.y[0] - t.y[2]) * inv;
            for x in minx..=maxx {
                let w2 = 1.0 - w0 - w1;
                if w0 >= -1e-6 && w1 >= -1e-6 && w2 >= -1e-6 {
                    let z = w0 * t.z[0] + w1 * t.z[1] + w2 * t.z[2];
                    let c = [0, 1, 2].map(|k| w0 * t.c[0][k] + w1 * t.c[1][k] + w2 * t.c[2][k]);
                    self.put(x, y, z, c);
                }
                w0 += dw0;
                w1 += dw1;
            }
        }
    }

    fn dot(&mut self, p: &Dot) {
        if p.y + p.r < self.y0 as f32 || p.y - p.r > self.y1 as f32 {
            return;
        }
        let key = math::normalize(frame::KEY);
        let r2 = p.r * p.r;
        let (y0, y1) = ((p.y - p.r).floor() as i64, (p.y + p.r).ceil() as i64);
        let (x0, x1) = ((p.x - p.r).floor() as i64, (p.x + p.r).ceil() as i64);
        for y in y0.max(i64::from(self.y0))..=y1.min(i64::from(self.y1) - 1) {
            for x in x0..=x1 {
                let (dx, dy) = (x as f32 + 0.5 - p.x, y as f32 + 0.5 - p.y);
                let d2 = dx * dx + dy * dy;
                if d2 > r2 {
                    continue;
                }
                let c = if p.flat {
                    p.c
                } else {
                    let n: V3 = [dx / p.r, -dy / p.r, (1.0 - d2 / r2).max(0.0).sqrt()];
                    let l = math::dot(n, key).max(0.0);
                    let s = math::dot(n, math::normalize(math::add(key, [0.0, 0.0, 1.0])))
                        .max(0.0)
                        .powi(32)
                        * 0.3;
                    [0, 1, 2].map(|k| p.c[k] * (0.35 + 0.65 * l) + s)
                };
                self.put(x, y, p.z, c);
            }
        }
    }

    fn segment(&mut self, s: &Seg) {
        let (dx, dy) = (s.b[0] - s.a[0], s.b[1] - s.a[1]);
        let steps = dx.abs().max(dy.abs()).ceil().max(1.0);
        if steps > 20_000.0 {
            return;
        }
        if s.a[1].max(s.b[1]) + s.half < self.y0 as f32
            || s.a[1].min(s.b[1]) - s.half > self.y1 as f32
        {
            return;
        }
        let r = s.half.ceil() as i64;
        let thin = s.half <= 0.75;
        for k in 0..=steps as i64 {
            let t = k as f32 / steps;
            let (x, y) = (s.a[0] + dx * t, s.a[1] + dy * t);
            // A little in front, so lines on a surface show.
            let z = s.a[2] + (s.b[2] - s.a[2]) * t - 2e-5;
            if thin {
                self.put(x.floor() as i64, y.floor() as i64, z, s.c);
                continue;
            }
            for oy in -r..=r {
                for ox in -r..=r {
                    if ((ox * ox + oy * oy) as f32) <= s.half * s.half + 0.25 {
                        self.put(x.floor() as i64 + ox, y.floor() as i64 + oy, z, s.c);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod bench {
    /// `PEROX_3D_BENCH=model.stp cargo test -p perox-ui --release soft_bench -- --nocapture`
    #[test]
    fn soft_bench() {
        let Some(p) = std::env::var_os("PEROX_3D_BENCH") else {
            return;
        };
        let l = super::super::load::load(std::path::Path::new(&p)).unwrap();
        let item = &l.items[0];
        let b = item.bounds();
        let cam = super::super::Camera {
            target: b.center(),
            distance: b.radius() * 3.0,
            ..Default::default()
        };
        let view = cam.view_matrix();
        let proj = super::super::math::perspective(
            35f32.to_radians(),
            1.5,
            b.radius() * 0.5,
            b.radius() * 6.0,
        );
        for (w, h) in [(1800, 1200), (900, 600)] {
            let f = super::super::frame::Frame {
                items: vec![(1, 1, item)],
                view,
                proj,
                width: w,
                height: h,
                px_per_pt: 2.0,
                background: ([0, 0, 0, 255], [0, 0, 0, 255]),
                grid: Some(super::super::frame::grid(&b, [0, 0, 0, 255])),
                overlay: Vec::new(),
            };
            let t = std::time::Instant::now();
            for _ in 0..5 {
                super::render(&f, 1);
            }
            println!(
                "{w}x{h}: {:.1} ms a frame",
                t.elapsed().as_secs_f64() * 200.0
            );
        }
    }
}
