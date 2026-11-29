//! Tone levels → SVG: one layer per tone, traced into smooth curves.
//!
//! The layers nest the way a stencil is sprayed: the first is the whole subject (sprayed
//! in the lightest colour), each next one the darker part of it, the last the darkest.
//! So each layer is one stencil to cut, sprayed in order, and the traced edges never
//! leave gaps. Tracing is done once; colours are applied when the SVG is written, so
//! changing the palette or making a grid costs nothing.

use std::fmt::Write;

use visioncortex::{BinaryImage, PathSimplifyMode, PointF64};

use crate::pop::{Levels, Palette, tone_colors};

/// A traced layer.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    /// 1 = darkest.
    pub tone: u8,
    /// `<path>` elements, without a fill.
    pub paths: Vec<String>,
}

/// How finely to trace.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trace {
    /// Shapes smaller than this many pixels are left out.
    pub speckle: usize,
    /// Corners sharper than this (degrees) stay corners; the rest become curves.
    pub corner: f64,
}

impl Default for Trace {
    fn default() -> Self {
        Self {
            speckle: 12,
            corner: 60.0,
        }
    }
}

pub fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// The layers, lightest (sprayed first) to darkest.
pub fn trace(levels: &Levels, t: &Trace) -> Vec<Layer> {
    let (w, h) = (levels.width as usize, levels.height as usize);
    (1..=levels.tones)
        .rev()
        .map(|k| {
            let mut img = BinaryImage::new_w_h(w, h);
            for (i, &l) in levels.data.iter().enumerate() {
                if l >= 1 && l <= k {
                    img.set_pixel_index(i, true);
                }
            }
            let mut paths = Vec::new();
            for cluster in img.to_clusters(false).iter() {
                if cluster.points.len() < t.speckle {
                    continue;
                }
                let path = cluster.to_compound_path(
                    PathSimplifyMode::Spline,
                    t.corner.to_radians(),
                    4.0,
                    10,
                    45f64.to_radians(),
                );
                let (d, off) = path.to_svg_string(true, PointF64::default(), Some(2));
                paths.push(format!(
                    r#"<path d="{d}" transform="translate({},{})"/>"#,
                    off.x, off.y
                ));
            }
            Layer { tone: k, paths }
        })
        .collect()
}

/// One picture's background and layers, at (`x`, `y`).
fn picture_group(
    s: &mut String,
    levels: &Levels,
    palette: &Palette,
    layers: &[Layer],
    at: (u32, u32),
    background: bool,
) {
    let colors = tone_colors(palette, levels.tones);
    let (w, h) = (levels.width, levels.height);
    let _ = writeln!(s, r#"  <g transform="translate({},{})">"#, at.0, at.1);
    if background {
        let _ = writeln!(
            s,
            r#"    <rect width="{w}" height="{h}" fill="{}"/>"#,
            hex(palette.background)
        );
    }
    for l in layers {
        let _ = writeln!(
            s,
            r#"    <g id="tone-{}" fill="{}" fill-rule="evenodd">{}</g>"#,
            l.tone,
            hex(colors[(l.tone - 1) as usize]),
            l.paths.join("")
        );
    }
    s.push_str("  </g>\n");
}

fn open_svg(w: u32, h: u32) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\">\n"
    )
}

/// The picture as one SVG.
pub fn picture(levels: &Levels, palette: &Palette, layers: &[Layer], background: bool) -> String {
    let mut s = open_svg(levels.width, levels.height);
    picture_group(&mut s, levels, palette, layers, (0, 0), background);
    s.push_str("</svg>\n");
    s
}

/// Four copies in a 2 × 2 grid, each in its own palette.
pub fn grid(levels: &Levels, palettes: [&Palette; 4], layers: &[Layer]) -> String {
    let (w, h) = (levels.width, levels.height);
    let mut s = open_svg(w * 2, h * 2);
    for (i, p) in palettes.iter().enumerate() {
        picture_group(
            &mut s,
            levels,
            p,
            layers,
            (i as u32 % 2 * w, i as u32 / 2 * h),
            true,
        );
    }
    s.push_str("</svg>\n");
    s
}

/// One layer as a stencil to cut: its shapes in black, and registration marks in the
/// corners so the layers line up when sprayed.
pub fn stencil(
    levels: &Levels,
    layer: &Layer,
    color: [u8; 3],
    index: usize,
    count: usize,
) -> String {
    let (w, h) = (levels.width as f64, levels.height as f64);
    let m = 18.0;
    let (vw, vh) = (w + m * 4.0, h + m * 4.0);
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {vw} {vh}\" width=\"{vw}\" height=\"{vh}\">\n",
        -m * 2.0,
        -m * 2.0
    );
    let _ = writeln!(
        s,
        "  <!-- Stencil {} of {}: spray {} -->",
        index + 1,
        count,
        hex(color)
    );
    let _ = writeln!(
        s,
        "  <g fill=\"#000000\" fill-rule=\"evenodd\">{}</g>",
        layer.paths.join("")
    );
    s.push_str("  <g stroke=\"#000000\" stroke-width=\"1.5\" fill=\"none\">");
    for (x, y) in [(-m, -m), (w + m, -m), (-m, h + m), (w + m, h + m)] {
        let _ = write!(
            s,
            "<circle cx=\"{x}\" cy=\"{y}\" r=\"6\"/><path d=\"M {} {y} H {} M {x} {} V {}\"/>",
            x - 10.0,
            x + 10.0,
            y - 10.0,
            y + 10.0
        );
    }
    s.push_str("</g>\n</svg>\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pop::PALETTES;

    /// Two tones: a dark disc inside a light square.
    fn levels() -> Levels {
        let (w, h) = (60u32, 60u32);
        let data = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f32, (i / w) as f32);
                if !(10.0..50.0).contains(&x) || !(10.0..50.0).contains(&y) {
                    0
                } else if ((x - 30.0).powi(2) + (y - 30.0).powi(2)).sqrt() < 10.0 {
                    1
                } else {
                    2
                }
            })
            .collect();
        Levels {
            width: w,
            height: h,
            tones: 2,
            data,
        }
    }

    #[test]
    fn layers_nest_lightest_first() {
        let lv = levels();
        let layers = trace(&lv, &Trace::default());
        assert_eq!(layers.iter().map(|l| l.tone).collect::<Vec<_>>(), [2, 1]);
        assert!(layers.iter().all(|l| l.paths.len() == 1), "{layers:?}");
        let svg = picture(&lv, &PALETTES[0], &layers, true);
        assert!(svg.starts_with("<svg xmlns"));
        assert!(svg.contains(&hex(PALETTES[0].background)));
        assert!(svg.contains("id=\"tone-1\""));
        // It's well-formed enough for a renderer.
        assert!(svg.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn grids_and_stencils() {
        let lv = levels();
        let layers = trace(&lv, &Trace::default());
        let g = grid(&lv, crate::pop::grid_palettes(0), &layers);
        assert!(g.contains("viewBox=\"0 0 120 120\""));
        assert_eq!(g.matches("<rect").count(), 4);
        let st = stencil(&lv, &layers[1], [1, 2, 3], 1, 2);
        assert!(st.contains("Stencil 2 of 2: spray #010203"));
        assert_eq!(st.matches("<circle").count(), 4);
    }
}
