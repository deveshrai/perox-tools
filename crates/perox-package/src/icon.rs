//! An app's icon: a square SVG or PNG, drawn at whatever size a platform wants (resvg
//! for SVG), and the one PeroxIDE makes for an app that has none: its name's first
//! letter on a colour taken from the name, as an SVG whose letter is a path (no font
//! needed to show it). See docs/adr/0013-app-properties.md.

use image::{RgbaImage, imageops::FilterType};
use std::path::Path;

/// Where a project's icon is unless `icon` says otherwise; what PeroxIDE writes when it
/// makes one.
pub const DEFAULT_ICON: &str = "ui/images/app-icon.svg";

/// The icon at `path` (SVG or any image `image` reads), `px` pixels square. A picture
/// that isn't square is fitted in and centred.
pub fn render(path: &Path, px: u32) -> Result<RgbaImage, String> {
    let is_svg = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if is_svg {
        let data = std::fs::read(path)
            .map_err(|e| format!("couldn't read the icon {}: {e}", path.display()))?;
        render_svg(&data, px).map_err(|e| format!("the icon {}: {e}", path.display()))
    } else {
        let img = image::open(path)
            .map_err(|e| format!("couldn't read the icon {}: {e}", path.display()))?
            .to_rgba8();
        Ok(fit(&img, px))
    }
}

/// `svg` drawn `px` pixels square.
pub fn render_svg(svg: &[u8], px: u32) -> Result<RgbaImage, String> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default())
        .map_err(|e| format!("not an SVG this can read ({e})"))?;
    let size = tree.size();
    let scale = px as f32 / size.width().max(size.height());
    let dx = (px as f32 - size.width() * scale) / 2.0;
    let dy = (px as f32 - size.height() * scale) / 2.0;
    let mut pixmap = tiny_skia::Pixmap::new(px, px).ok_or("an icon size of 0")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, dx, dy),
        &mut pixmap.as_mut(),
    );
    let mut out = RgbaImage::new(px, px);
    for (dst, src) in out.pixels_mut().zip(pixmap.pixels()) {
        let c = src.demultiply();
        *dst = image::Rgba([c.red(), c.green(), c.blue(), c.alpha()]);
    }
    Ok(out)
}

fn fit(img: &RgbaImage, px: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w == h {
        return image::imageops::resize(img, px, px, FilterType::Lanczos3);
    }
    let scale = px as f32 / w.max(h) as f32;
    let (nw, nh) = (
        ((w as f32 * scale).round() as u32).max(1),
        ((h as f32 * scale).round() as u32).max(1),
    );
    let small = image::imageops::resize(img, nw, nh, FilterType::Lanczos3);
    let mut out = RgbaImage::new(px, px);
    image::imageops::overlay(
        &mut out,
        &small,
        i64::from((px - nw) / 2),
        i64::from((px - nh) / 2),
    );
    out
}

/// `img` as PNG bytes.
pub fn png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| format!("couldn't encode the icon: {e}"))?;
    Ok(out.into_inner())
}

/// A macOS `.icns` with every size from 16 to 1024 px, each a PNG (what macOS reads
/// since 10.7), made here rather than with `sips` and `iconutil`.
pub fn icns(path: &Path) -> Result<Vec<u8>, String> {
    // (type, pixels): 16, 32, 64 (32@2x), 128, 256, 512, 1024 (512@2x), and the @2x
    // of 16, 128 and 256.
    const SIZES: [(&[u8; 4], u32); 10] = [
        (b"icp4", 16),
        (b"ic11", 32),
        (b"icp5", 32),
        (b"ic12", 64),
        (b"ic07", 128),
        (b"ic13", 256),
        (b"ic08", 256),
        (b"ic14", 512),
        (b"ic09", 512),
        (b"ic10", 1024),
    ];
    let mut body = Vec::new();
    for (kind, px) in SIZES {
        let data = png(&render(path, px)?)?;
        body.extend_from_slice(kind);
        body.extend_from_slice(&(data.len() as u32 + 8).to_be_bytes());
        body.extend_from_slice(&data);
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// The icon PeroxIDE makes for an app called `name`: the first letter or digit of its
/// name, white, on a rounded square whose colour comes from the name (the same name
/// always gets the same colour).
pub fn generate(name: &str) -> String {
    let letter = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .and_then(|c| c.to_uppercase().next())
        .unwrap_or('A');
    let hue = name.bytes().fold(0x811c_9dc5u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    }) % 360;
    let (top, bottom) = (hsl(hue, 0.62, 0.52), hsl(hue, 0.66, 0.36));
    let path = letter_path(letter).unwrap_or_default();
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">
  <!-- Made by PeroxIDE for "{title}": replace it with the app's own (App Properties > Icon). -->
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="{top}"/>
      <stop offset="1" stop-color="{bottom}"/>
    </linearGradient>
  </defs>
  <rect x="64" y="64" width="896" height="896" rx="200" fill="url(#bg)"/>
  <path d="{path}" fill="#ffffff" stroke="#ffffff" stroke-width="22" stroke-linejoin="round"/>
</svg>
"##,
        title = xml_text(name),
    )
}

fn xml_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace("--", "- -")
}

/// `letter`'s outline from egui's own font (Ubuntu Light, drawn with a stroke to make
/// it bold), as SVG path data centred on the 1024 square, its height set by `H`'s so
/// every letter has the same size.
fn letter_path(letter: char) -> Option<String> {
    use ab_glyph::{Font, FontRef, OutlineCurve, Point};
    let font = FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).ok()?;
    let cap = font.outline(font.glyph_id('H'))?.bounds;
    let outline = font.outline(font.glyph_id(letter))?;
    if outline.curves.is_empty() {
        return None;
    }
    // (ab_glyph's bounds can have max.y below min.y.)
    let scale = 440.0 / (cap.max.y - cap.min.y).abs();
    let b = outline.bounds;
    // Font units have y going up; centre the letter's own box.
    let cx = (b.min.x + b.max.x) / 2.0;
    let cy = (cap.min.y + cap.max.y) / 2.0;
    let at = |p: Point| (512.0 + (p.x - cx) * scale, 512.0 - (p.y - cy) * scale);
    let mut d = String::new();
    let mut last: Option<Point> = None;
    let push = |d: &mut String, last: Option<Point>, start: Point| {
        if last != Some(start) {
            // A new contour: close the last one, or its stroke leaves a notch.
            if last.is_some() {
                d.push('Z');
            }
            let (x, y) = at(start);
            d.push_str(&format!("M{x:.1} {y:.1}"));
        }
    };
    for c in &outline.curves {
        match *c {
            OutlineCurve::Line(p0, p1) => {
                push(&mut d, last, p0);
                let (x, y) = at(p1);
                d.push_str(&format!("L{x:.1} {y:.1}"));
                last = Some(p1);
            }
            OutlineCurve::Quad(p0, p1, p2) => {
                push(&mut d, last, p0);
                let ((x1, y1), (x, y)) = (at(p1), at(p2));
                d.push_str(&format!("Q{x1:.1} {y1:.1} {x:.1} {y:.1}"));
                last = Some(p2);
            }
            OutlineCurve::Cubic(p0, p1, p2, p3) => {
                push(&mut d, last, p0);
                let ((x1, y1), (x2, y2), (x, y)) = (at(p1), at(p2), at(p3));
                d.push_str(&format!("C{x1:.1} {y1:.1} {x2:.1} {y2:.1} {x:.1} {y:.1}"));
                last = Some(p3);
            }
        }
    }
    d.push('Z');
    Some(d)
}

/// `#rrggbb` for a hue (degrees), saturation and lightness (0-1).
fn hsl(h: u32, s: f32, l: f32) -> String {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h as f32 / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let v = |f: f32| ((f + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", v(r), v(g), v(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_generated_icon_draws_its_letter() {
        let svg = generate("word-counter");
        assert!(svg.contains("<path d=\"M"), "{svg}");
        assert_eq!(
            svg,
            generate("word-counter"),
            "the same name, the same icon"
        );
        assert_ne!(generate("barista"), svg);
        let img = render_svg(svg.as_bytes(), 64).unwrap();
        // The corner is outside the rounded square; the middle is the white letter's
        // or the colour's, but drawn.
        assert_eq!(img.get_pixel(0, 0)[3], 0);
        assert_eq!(img.get_pixel(32, 32)[3], 255);
        // Some white: the letter.
        assert!(img.pixels().any(|p| p[0] > 240 && p[1] > 240 && p[2] > 240));
    }

    #[test]
    fn a_name_without_letters_still_gets_an_icon() {
        assert!(generate("--").contains("<path d=\"M"));
        assert!(generate("<&\"x\">").contains("&lt;&amp;&quot;x&quot;&gt;"));
    }

    #[test]
    fn icns_has_every_size() {
        let dir = std::env::temp_dir().join(format!("perox-icns-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let svg = dir.join("i.svg");
        std::fs::write(&svg, generate("Barista")).unwrap();
        let data = icns(&svg).unwrap();
        assert_eq!(&data[..4], b"icns");
        assert_eq!(
            u32::from_be_bytes(data[4..8].try_into().unwrap()) as usize,
            data.len()
        );
        let mut at = 8;
        let mut kinds = Vec::new();
        while at < data.len() {
            kinds.push(String::from_utf8_lossy(&data[at..at + 4]).into_owned());
            at += u32::from_be_bytes(data[at + 4..at + 8].try_into().unwrap()) as usize;
        }
        assert_eq!(kinds.len(), 10);
        assert!(kinds.contains(&"ic10".to_string()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_wide_png_is_fitted_in() {
        let img = RgbaImage::from_pixel(40, 20, image::Rgba([255, 0, 0, 255]));
        let out = fit(&img, 32);
        assert_eq!(out.dimensions(), (32, 32));
        assert_eq!(out.get_pixel(16, 0)[3], 0);
        assert_eq!(out.get_pixel(16, 16)[3], 255);
    }
}
