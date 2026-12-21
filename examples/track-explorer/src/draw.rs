//! Drawing the map (tiles, the track coloured by speed, heart rate or height, its start,
//! finish and the point under the cursor) and the elevation profile, with tiny-skia.

use std::collections::HashMap;

use perox_ui::canvas::{Canvas, tiny_skia as sk};

use crate::tiles::{self, Key, Layer};
use crate::track::Track;

/// What the map is looking at: the world pixel at the canvas's centre, at zoom `z`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub cx: f64,
    pub cy: f64,
    pub z: u8,
}

impl View {
    pub fn fit(t: &Track, w: f64, h: f64) -> Option<View> {
        let b = t.bounds()?;
        let z = tiles::fit_zoom(b, (w - 60.0).max(50.0), (h - 60.0).max(50.0)).floor() as u8;
        let (x0, y0) = tiles::to_pixel(b.2, b.1, z as f64);
        let (x1, y1) = tiles::to_pixel(b.0, b.3, z as f64);
        Some(View {
            cx: (x0 + x1) / 2.0,
            cy: (y0 + y1) / 2.0,
            z,
        })
    }

    /// Canvas point of a place.
    pub fn point(&self, lat: f64, lon: f64, w: f64, h: f64) -> (f64, f64) {
        let (x, y) = tiles::to_pixel(lat, lon, self.z as f64);
        (x - self.cx + w / 2.0, y - self.cy + h / 2.0)
    }

    /// One step in or out, keeping the place under (`px`, `py`) where it is.
    pub fn zoom(&self, by: i8, px: f64, py: f64, w: f64, h: f64) -> View {
        let z = (self.z as i16 + by as i16).clamp(2, 18) as u8;
        let f = 2f64.powi(z as i32 - self.z as i32);
        let (wx, wy) = (self.cx + px - w / 2.0, self.cy + py - h / 2.0);
        View {
            cx: wx * f - (px - w / 2.0),
            cy: wy * f - (py - h / 2.0),
            z,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Colour {
    #[default]
    Plain,
    Speed,
    HeartRate,
    Height,
}

/// Blue, through green and yellow, to red, for 0–1.
pub fn ramp(t: f64) -> [u8; 3] {
    let stops: [[f64; 3]; 5] = [
        [37.0, 99.0, 235.0],
        [16.0, 185.0, 129.0],
        [234.0, 179.0, 8.0],
        [249.0, 115.0, 22.0],
        [220.0, 38.0, 38.0],
    ];
    let t = t.clamp(0.0, 1.0) * 4.0;
    let i = (t.floor() as usize).min(3);
    let f = t - i as f64;
    let c = |k: usize| (stops[i][k] + (stops[i + 1][k] - stops[i][k]) * f) as u8;
    [c(0), c(1), c(2)]
}

/// The values the track is coloured by, 0–1, and the range they came from.
pub fn values(t: &Track, by: Colour) -> Option<(Vec<f64>, f64, f64)> {
    let raw: Vec<Option<f64>> = match by {
        Colour::Plain => return None,
        Colour::Speed => t.speeds(20.0).into_iter().map(Some).collect(),
        Colour::HeartRate => t.points.iter().map(|p| p.hr.map(f64::from)).collect(),
        Colour::Height => t.points.iter().map(|p| p.ele).collect(),
    };
    let mut known: Vec<f64> = raw
        .iter()
        .flatten()
        .copied()
        .filter(|v| v.is_finite())
        .collect();
    if known.len() < 2 {
        return None;
    }
    known.sort_by(f64::total_cmp);
    // The 5th to 95th percentile, so one glitch doesn't wash the colours out.
    let mut lo = known[known.len() / 20];
    let mut hi = known[known.len() * 19 / 20].max(lo + 1e-6);
    // A span of at least a fifth of the middle value: small wobbles stay one colour.
    let min_span = (lo + hi).abs() / 2.0 * 0.2;
    if hi - lo < min_span {
        let mid = (lo + hi) / 2.0;
        (lo, hi) = (mid - min_span / 2.0, mid + min_span / 2.0);
    }
    let mut last = (lo + hi) / 2.0;
    let v = raw
        .into_iter()
        .map(|x| {
            if let Some(x) = x {
                last = x;
            }
            (last - lo) / (hi - lo)
        })
        .collect();
    Some((v, lo, hi))
}

pub struct Tiles {
    pub images: HashMap<Key, sk::Pixmap>,
}

pub fn pixmap(img: &image::RgbaImage) -> Option<sk::Pixmap> {
    let mut data = img.as_raw().clone();
    for px in data.chunks_mut(4) {
        let a = px[3] as u16;
        if a < 255 {
            for c in &mut px[..3] {
                *c = (*c as u16 * a / 255) as u8;
            }
        }
    }
    sk::Pixmap::from_vec(data, sk::IntSize::from_wh(img.width(), img.height())?)
}

fn paint(rgb: [u8; 3], a: u8) -> sk::Paint<'static> {
    let mut p = sk::Paint::default();
    p.set_color_rgba8(rgb[0], rgb[1], rgb[2], a);
    p.anti_alias = true;
    p
}

fn circle(c: &mut Canvas, x: f32, y: f32, r: f32, fill: [u8; 3], ring: [u8; 3], ring_w: f32) {
    if let Some(path) = sk::PathBuilder::from_circle(x, y, r) {
        let t = c.transform();
        c.pixmap
            .fill_path(&path, &paint(fill, 255), sk::FillRule::Winding, t, None);
        let s = sk::Stroke {
            width: ring_w,
            ..Default::default()
        };
        c.pixmap.stroke_path(&path, &paint(ring, 255), &s, t, None);
    }
}

/// Draws the map. Returns the tiles it needs and hasn't got.
pub fn map(
    c: &mut Canvas,
    t: Option<&Track>,
    v: &View,
    tiles: &Tiles,
    by: Colour,
    cursor: Option<usize>,
    show_tiles: bool,
) -> Vec<Key> {
    let (w, h) = c.size();
    let (w, h) = (w as f64, h as f64);
    c.pixmap.fill(sk::Color::from_rgba8(236, 240, 243, 255));
    let mut missing = Vec::new();
    let tr = c.transform();
    // On a sharp (2×) screen, tiles one zoom deeper, drawn at half size.
    let deeper = if c.scale >= 1.5 && v.z < 18 { 1 } else { 0 };
    let tz = v.z + deeper;
    let size = tiles::SIZE / 2f64.powi(deeper as i32);
    let f = 2f64.powi(deeper as i32);
    let n = 1u32 << tz;
    if show_tiles {
        let (left, top) = ((v.cx - w / 2.0) * f, (v.cy - h / 2.0) * f);
        let (x0, y0) = (
            (left / tiles::SIZE).floor() as i64,
            (top / tiles::SIZE).floor() as i64,
        );
        let (x1, y1) = (
            ((left + w * f) / tiles::SIZE).floor() as i64,
            ((top + h * f) / tiles::SIZE).floor() as i64,
        );
        for ty in y0..=y1 {
            if ty < 0 || ty >= n as i64 {
                continue;
            }
            for tx in x0..=x1 {
                let k = Key {
                    layer: Layer::Map,
                    z: tz,
                    x: tx.rem_euclid(n as i64) as u32,
                    y: ty as u32,
                };
                let px = (tx as f64 * tiles::SIZE - left) / f;
                let py = (ty as f64 * tiles::SIZE - top) / f;
                match tiles.images.get(&k) {
                    Some(img) => {
                        let s = (size / tiles::SIZE) as f32;
                        let paint = sk::PixmapPaint {
                            quality: sk::FilterQuality::Bilinear,
                            ..Default::default()
                        };
                        c.pixmap.draw_pixmap(
                            0,
                            0,
                            img.as_ref(),
                            &paint,
                            tr.pre_translate(px as f32, py as f32).pre_scale(s, s),
                            None,
                        );
                    }
                    None => missing.push(k),
                }
            }
        }
    } else {
        // A light grid instead of the map.
        let mut pb = sk::PathBuilder::new();
        let step = 64.0;
        let (ox, oy) = (
            (-(v.cx - w / 2.0)).rem_euclid(step),
            (-(v.cy - h / 2.0)).rem_euclid(step),
        );
        let mut x = ox;
        while x < w {
            pb.move_to(x as f32, 0.0);
            pb.line_to(x as f32, h as f32);
            x += step;
        }
        let mut y = oy;
        while y < h {
            pb.move_to(0.0, y as f32);
            pb.line_to(w as f32, y as f32);
            y += step;
        }
        if let Some(p) = pb.finish() {
            c.pixmap.stroke_path(
                &p,
                &paint([210, 218, 226], 255),
                &sk::Stroke {
                    width: 1.0,
                    ..Default::default()
                },
                tr,
                None,
            );
        }
    }
    let Some(t) = t else { return missing };
    if t.points.is_empty() {
        return missing;
    }
    let pts: Vec<(f32, f32)> = t
        .points
        .iter()
        .map(|p| v.point(p.lat, p.lon, w, h))
        .map(|(x, y)| (x as f32, y as f32))
        .collect();
    // A white casing under the line, so it reads on any map.
    let mut pb = sk::PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    let round = |width| sk::Stroke {
        width,
        line_cap: sk::LineCap::Round,
        line_join: sk::LineJoin::Round,
        ..Default::default()
    };
    if let Some(path) = pb.finish() {
        c.pixmap
            .stroke_path(&path, &paint([255, 255, 255], 230), &round(7.0), tr, None);
        if by == Colour::Plain || values(t, by).is_none() {
            c.pixmap
                .stroke_path(&path, &paint([79, 70, 229], 255), &round(4.0), tr, None);
        }
    }
    if let Some((vals, _, _)) = values(t, by) {
        // Runs of points of about the same colour, as one path each.
        let mut i = 0;
        while i + 1 < pts.len() {
            let band = (vals[i] * 12.0).round();
            let mut j = i + 1;
            while j + 1 < pts.len() && (vals[j] * 12.0).round() == band {
                j += 1;
            }
            let mut pb = sk::PathBuilder::new();
            pb.move_to(pts[i].0, pts[i].1);
            for p in &pts[i + 1..=j] {
                pb.line_to(p.0, p.1);
            }
            if let Some(path) = pb.finish() {
                c.pixmap
                    .stroke_path(&path, &paint(ramp(band / 12.0), 255), &round(4.0), tr, None);
            }
            i = j;
        }
    }
    let (s, e) = (pts[0], pts[pts.len() - 1]);
    circle(c, e.0, e.1, 6.0, [220, 38, 38], [255, 255, 255], 2.5);
    circle(c, s.0, s.1, 6.0, [22, 163, 74], [255, 255, 255], 2.5);
    if let Some(&p) = cursor.and_then(|i| pts.get(i)) {
        circle(c, p.0, p.1, 7.0, [255, 255, 255], [17, 24, 39], 3.0);
    }
    missing
}

/// The elevation profile against distance, with the cursor's line. `x` of the cursor in
/// points maps back to a point with `profile_index`.
pub fn profile(
    c: &mut Canvas,
    cum: &[f64],
    ele: &[Option<f64>],
    cursor: Option<usize>,
    dark: bool,
) {
    let (w, h) = c.size();
    c.pixmap.fill(sk::Color::TRANSPARENT);
    let known: Vec<f64> = ele.iter().flatten().copied().collect();
    let (Some(lo), Some(hi)) = (
        known.iter().copied().reduce(f64::min),
        known.iter().copied().reduce(f64::max),
    ) else {
        return;
    };
    let total = cum.last().copied().unwrap_or(0.0).max(1.0);
    let span = (hi - lo).max(20.0);
    let (lo, hi) = (lo - span * 0.1, lo + span * 1.1);
    let tr = c.transform();
    let x = |d: f64| (d / total * w as f64) as f32;
    let y = |e: f64| (h as f64 - (e - lo) / (hi - lo) * h as f64) as f32;
    // Horizontal guides at four heights.
    let mut g = sk::PathBuilder::new();
    for k in 1..4 {
        let yy = h * k as f32 / 4.0;
        g.move_to(0.0, yy);
        g.line_to(w, yy);
    }
    if let Some(p) = g.finish() {
        let col = if dark { [55, 65, 81] } else { [229, 231, 235] };
        c.pixmap.stroke_path(
            &p,
            &paint(col, 255),
            &sk::Stroke {
                width: 1.0,
                ..Default::default()
            },
            tr,
            None,
        );
    }
    let mut line = sk::PathBuilder::new();
    let mut started = false;
    let mut last_e = known[0];
    for (d, e) in cum.iter().zip(ele) {
        let e = e.unwrap_or(last_e);
        last_e = e;
        if started {
            line.line_to(x(*d), y(e));
        } else {
            line.move_to(x(*d), y(e));
            started = true;
        }
    }
    let Some(stroke_path) = line.clone().finish() else {
        return;
    };
    line.line_to(w, h);
    line.line_to(0.0, h);
    line.close();
    if let Some(area) = line.finish() {
        let shader = sk::LinearGradient::new(
            sk::Point::from_xy(0.0, 0.0),
            sk::Point::from_xy(0.0, h),
            vec![
                sk::GradientStop::new(0.0, sk::Color::from_rgba8(99, 102, 241, 110)),
                sk::GradientStop::new(1.0, sk::Color::from_rgba8(99, 102, 241, 10)),
            ],
            sk::SpreadMode::Pad,
            sk::Transform::identity(),
        );
        if let Some(shader) = shader {
            let p = sk::Paint {
                shader,
                anti_alias: true,
                ..Default::default()
            };
            c.pixmap
                .fill_path(&area, &p, sk::FillRule::Winding, tr, None);
        }
    }
    c.pixmap.stroke_path(
        &stroke_path,
        &paint([79, 70, 229], 255),
        &sk::Stroke {
            width: 2.0,
            ..Default::default()
        },
        tr,
        None,
    );
    if let Some(i) = cursor.filter(|&i| i < cum.len()) {
        let cx = x(cum[i]);
        let mut pb = sk::PathBuilder::new();
        pb.move_to(cx, 0.0);
        pb.line_to(cx, h);
        if let Some(p) = pb.finish() {
            let col = if dark { [229, 231, 235] } else { [17, 24, 39] };
            c.pixmap.stroke_path(
                &p,
                &paint(col, 160),
                &sk::Stroke {
                    width: 1.0,
                    ..Default::default()
                },
                tr,
                None,
            );
        }
        if let Some(e) = ele[..=i].iter().rev().flatten().next() {
            circle(c, cx, y(*e), 4.5, [255, 255, 255], [79, 70, 229], 2.5);
        }
    }
}

/// The point at `x` points across a profile `w` points wide.
pub fn profile_index(cum: &[f64], x: f64, w: f64) -> Option<usize> {
    let total = *cum.last()?;
    let d = (x / w.max(1.0)).clamp(0.0, 1.0) * total;
    let i = cum.partition_point(|&c| c < d);
    Some(i.min(cum.len() - 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::Point;

    fn line() -> Track {
        let points = (0..50)
            .map(|i| Point {
                lat: 46.56 + i as f64 * 2e-4,
                lon: 7.96,
                ele: Some(1000.0 + i as f64 * 5.0),
                time: Some(i as f64 * 5.0),
                hr: Some(100 + i),
                ..Default::default()
            })
            .collect();
        Track {
            points,
            ..Default::default()
        }
    }

    #[test]
    fn views_zoom_about_the_cursor() {
        let t = line();
        let v = View::fit(&t, 800.0, 600.0).unwrap();
        // The start and the end both on the canvas.
        for p in [&t.points[0], &t.points[49]] {
            let (x, y) = v.point(p.lat, p.lon, 800.0, 600.0);
            assert!(
                (0.0..800.0).contains(&x) && (0.0..600.0).contains(&y),
                "{x} {y}"
            );
        }
        let p = &t.points[10];
        let (x, y) = v.point(p.lat, p.lon, 800.0, 600.0);
        let z = v.zoom(1, x, y, 800.0, 600.0);
        assert_eq!(z.z, v.z + 1);
        let (x2, y2) = z.point(p.lat, p.lon, 800.0, 600.0);
        assert!((x - x2).abs() < 1e-6 && (y - y2).abs() < 1e-6);
    }

    #[test]
    fn colours_and_drawing() {
        assert_eq!(ramp(0.0), [37, 99, 235]);
        assert_eq!(ramp(1.0), [220, 38, 38]);
        let t = line();
        let (v, lo, hi) = values(&t, Colour::HeartRate).unwrap();
        assert!(lo >= 100.0 && hi <= 149.0 && v[0] <= 0.0 && v[49] >= 1.0);
        assert!(values(&t, Colour::Plain).is_none());
        let mut c = Canvas::with_scale(400.0, 300.0, 2.0);
        let view = View::fit(&t, 400.0, 300.0).unwrap();
        let missing = map(
            &mut c,
            Some(&t),
            &view,
            &Tiles {
                images: HashMap::new(),
            },
            Colour::Speed,
            Some(20),
            true,
        );
        assert!(
            !missing.is_empty() && missing.iter().all(|k| k.z == view.z + 1),
            "sharp tiles one deeper"
        );
        // The start's green is drawn where the start is.
        let (sx, sy) = view.point(t.points[0].lat, t.points[0].lon, 400.0, 300.0);
        let px = c
            .pixmap
            .pixel((sx * 2.0) as u32, (sy * 2.0) as u32)
            .unwrap();
        assert!(px.green() > 140 && px.red() < 60, "{px:?}");
        let cum = t.cumulative();
        let ele: Vec<Option<f64>> = t.points.iter().map(|p| p.ele).collect();
        let mut pc = Canvas::with_scale(300.0, 100.0, 1.0);
        profile(&mut pc, &cum, &ele, Some(25), false);
        assert_eq!(profile_index(&cum, 0.0, 300.0), Some(0));
        assert_eq!(profile_index(&cum, 300.0, 300.0), Some(49));
        assert_eq!(
            profile_index(&cum, 150.0, 300.0).map(|i| (24..=26).contains(&i)),
            Some(true)
        );
    }
}
