//! The window frame drawn around a form in the designer: the title bar of the system
//! the app will run on (the one the IDE runs on), light or dark like the preview. Drawn,
//! not taken from the system, so it's the same in every screenshot of the canvas.

use eframe::egui::{Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, vec2};

/// Whose title bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chrome {
    /// macOS: the three coloured buttons on the left, the title centred.
    MacOs,
    /// Windows 11: the title on the left; minimize, maximize and close on the right.
    Windows,
    /// Ubuntu and Debian (GNOME): the title centred; round buttons on the right.
    Linux,
    /// Android's desktop windows (Samsung DeX, Googlebook): the app's name in a chip
    /// on the left; minimize, maximize and close on the right.
    Android,
}

impl Chrome {
    /// The system's own; `PEROX_PREVIEW_CHROME` (`macos`, `windows`, `linux`,
    /// `android`) shows another, for screenshots of each made on one machine.
    pub fn current() -> Chrome {
        match std::env::var("PEROX_PREVIEW_CHROME").as_deref() {
            Ok("macos") => return Chrome::MacOs,
            Ok("windows") => return Chrome::Windows,
            Ok("linux") => return Chrome::Linux,
            Ok("android") => return Chrome::Android,
            _ => {}
        }
        if cfg!(target_os = "macos") {
            Chrome::MacOs
        } else if cfg!(target_os = "windows") {
            Chrome::Windows
        } else if cfg!(target_os = "android") {
            Chrome::Android
        } else {
            Chrome::Linux
        }
    }

    /// The title bar's height, in points.
    pub fn bar_height(self) -> f32 {
        match self {
            Chrome::MacOs => 28.0,
            Chrome::Windows => 32.0,
            Chrome::Linux => 38.0,
            Chrome::Android => 36.0,
        }
    }

    fn radius(self) -> u8 {
        match self {
            Chrome::MacOs => 10,
            Chrome::Windows | Chrome::Android => 8,
            Chrome::Linux => 12,
        }
    }
}

/// The colours of a title bar: its fill, the title and the button glyphs.
struct Colors {
    bar: Color32,
    title: Color32,
    glyph: Color32,
    /// The round backing of GNOME's buttons and of Android's app chip.
    soft: Color32,
    border: Color32,
}

fn colors(chrome: Chrome, dark: bool) -> Colors {
    let rgb = Color32::from_rgb;
    let (bar, title, glyph) = match (chrome, dark) {
        (Chrome::MacOs, false) => (
            rgb(0xEC, 0xEC, 0xEC),
            rgb(0x4D, 0x4D, 0x4D),
            rgb(0x4D, 0x4D, 0x4D),
        ),
        (Chrome::MacOs, true) => (
            rgb(0x2C, 0x2C, 0x2E),
            rgb(0xDF, 0xDF, 0xDF),
            rgb(0xDF, 0xDF, 0xDF),
        ),
        (Chrome::Windows, false) => (
            rgb(0xF3, 0xF3, 0xF3),
            rgb(0x1A, 0x1A, 0x1A),
            rgb(0x1A, 0x1A, 0x1A),
        ),
        (Chrome::Windows, true) => (
            rgb(0x20, 0x20, 0x20),
            rgb(0xFF, 0xFF, 0xFF),
            rgb(0xFF, 0xFF, 0xFF),
        ),
        (Chrome::Linux, false) => (
            rgb(0xEB, 0xEB, 0xEB),
            rgb(0x3D, 0x3D, 0x3D),
            rgb(0x3D, 0x3D, 0x3D),
        ),
        (Chrome::Linux, true) => (
            rgb(0x30, 0x30, 0x30),
            rgb(0xF6, 0xF6, 0xF6),
            rgb(0xF6, 0xF6, 0xF6),
        ),
        (Chrome::Android, false) => (
            rgb(0xED, 0xEE, 0xF2),
            rgb(0x1B, 0x1B, 0x1F),
            rgb(0x44, 0x47, 0x4E),
        ),
        (Chrome::Android, true) => (
            rgb(0x1F, 0x20, 0x24),
            rgb(0xE3, 0xE2, 0xE6),
            rgb(0xC4, 0xC6, 0xD0),
        ),
    };
    let (soft, border) = if dark {
        (Color32::from_white_alpha(26), Color32::from_white_alpha(30))
    } else {
        (Color32::from_black_alpha(20), Color32::from_black_alpha(40))
    };
    Colors {
        bar,
        title,
        glyph,
        soft,
        border,
    }
}

/// Draws the frame: shadow, title bar (for a window), border. `window` includes the
/// bar; the form is drawn below it afterwards.
pub fn paint(
    painter: &Painter,
    window: Rect,
    title: &str,
    is_window: bool,
    selected: Option<Color32>,
    chrome: Chrome,
    dark: bool,
) {
    let c = colors(chrome, dark);
    let r = if is_window { chrome.radius() } else { 0 };
    painter.add(
        eframe::egui::epaint::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(if dark { 120 } else { 70 }),
        }
        .as_shape(window, r),
    );
    if is_window {
        let bar = Rect::from_min_size(window.min, vec2(window.width(), chrome.bar_height()));
        let top = CornerRadius {
            nw: r,
            ne: r,
            sw: 0,
            se: 0,
        };
        painter.rect_filled(bar, top, c.bar);
        match chrome {
            Chrome::MacOs => mac(painter, bar, title, &c, dark),
            Chrome::Windows => windows(painter, bar, title, &c),
            Chrome::Linux => linux(painter, bar, title, &c),
            Chrome::Android => android(painter, bar, title, &c),
        }
    }
    let stroke = match selected {
        Some(color) => Stroke::new(2.0, color),
        None => Stroke::new(1.0, c.border),
    };
    painter.rect_stroke(window, r, stroke, StrokeKind::Outside);
}

/// The title, centred in the bar (or at `left`) but kept between `left` and `right`.
fn title_text(
    painter: &Painter,
    bar: Rect,
    title: &str,
    size: f32,
    color: Color32,
    (left, right): (f32, f32),
    centred: bool,
) {
    if title.is_empty() || right <= left {
        return;
    }
    let galley = painter.layout_no_wrap(title.to_owned(), FontId::proportional(size), color);
    let x = if centred {
        (bar.center().x - galley.size().x / 2.0).max(left)
    } else {
        left
    };
    let clip = Rect::from_x_y_ranges(left..=right, bar.y_range());
    painter.with_clip_rect(clip).galley(
        Pos2::new(x, bar.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
}

fn mac(painter: &Painter, bar: Rect, title: &str, c: &Colors, dark: bool) {
    let lights = [
        Color32::from_rgb(0xFF, 0x5F, 0x57),
        Color32::from_rgb(0xFE, 0xBC, 0x2E),
        Color32::from_rgb(0x28, 0xC8, 0x40),
    ];
    let edge = Color32::from_black_alpha(if dark { 60 } else { 30 });
    for (i, color) in lights.into_iter().enumerate() {
        let at = bar.left_center() + vec2(14.0 + i as f32 * 20.0, 0.0);
        painter.circle(at, 6.0, color, Stroke::new(0.5, edge));
    }
    title_text(
        painter,
        bar,
        title,
        13.0,
        c.title,
        (bar.left() + 76.0, bar.right() - 12.0),
        true,
    );
}

/// Minimize, maximize and close glyphs, centred on `min`, `max` and `close`.
fn glyphs(
    painter: &Painter,
    min: Pos2,
    max: Pos2,
    close: Pos2,
    size: f32,
    stroke: Stroke,
    rounded: u8,
) {
    let h = size / 2.0;
    painter.line_segment([min - vec2(h, 0.0), min + vec2(h, 0.0)], stroke);
    painter.rect_stroke(
        Rect::from_center_size(max, vec2(size, size)),
        rounded,
        stroke,
        StrokeKind::Middle,
    );
    painter.line_segment([close + vec2(-h, -h), close + vec2(h, h)], stroke);
    painter.line_segment([close + vec2(-h, h), close + vec2(h, -h)], stroke);
}

fn windows(painter: &Painter, bar: Rect, title: &str, c: &Colors) {
    // Three buttons, each 46 wide, filling the bar's height at the right.
    const W: f32 = 46.0;
    let close = Pos2::new(bar.right() - W / 2.0, bar.center().y);
    let max = close - vec2(W, 0.0);
    let min = max - vec2(W, 0.0);
    glyphs(painter, min, max, close, 10.0, Stroke::new(1.0, c.glyph), 0);
    title_text(
        painter,
        bar,
        title,
        12.0,
        c.title,
        (bar.left() + 14.0, min.x - W / 2.0 - 8.0),
        false,
    );
}

fn linux(painter: &Painter, bar: Rect, title: &str, c: &Colors) {
    // Round buttons, 24 across, 10 apart, the last 8 in from the edge.
    const D: f32 = 24.0;
    const GAP: f32 = 10.0;
    let close = Pos2::new(bar.right() - 8.0 - D / 2.0, bar.center().y);
    let max = close - vec2(D + GAP, 0.0);
    let min = max - vec2(D + GAP, 0.0);
    for at in [min, max, close] {
        painter.circle_filled(at, D / 2.0, c.soft);
    }
    glyphs(painter, min, max, close, 8.0, Stroke::new(1.5, c.glyph), 1);
    let right = min.x - D / 2.0 - 8.0;
    // Centred on the whole bar, as GNOME does, but never under the buttons.
    title_text(
        painter,
        bar,
        title,
        13.0,
        c.title,
        (bar.left() + 12.0, right),
        true,
    );
}

fn android(painter: &Painter, bar: Rect, title: &str, c: &Colors) {
    // The app chip: an icon dot, the name and a menu chevron, in a soft pill.
    let font = FontId::proportional(12.0);
    let name = painter.layout_no_wrap(title.to_owned(), font, c.title);
    const S: f32 = 36.0;
    let close = Pos2::new(bar.right() - S / 2.0 - 4.0, bar.center().y);
    let max = close - vec2(S, 0.0);
    let min = max - vec2(S, 0.0);
    let room = (min.x - S / 2.0 - 8.0) - (bar.left() + 8.0);
    let text_w = name.size().x.min((room - 50.0).max(0.0));
    let chip = Rect::from_min_size(
        Pos2::new(bar.left() + 8.0, bar.center().y - 13.0),
        vec2(text_w + 50.0, 26.0),
    );
    if room > 40.0 {
        painter.rect_filled(chip, 13, c.soft);
        painter.circle_filled(
            chip.left_center() + vec2(14.0, 0.0),
            7.0,
            c.glyph.gamma_multiply(0.6),
        );
        let text_at = Pos2::new(chip.left() + 28.0, bar.center().y - name.size().y / 2.0);
        let clip = Rect::from_x_y_ranges(chip.left()..=chip.left() + 28.0 + text_w, bar.y_range());
        painter.with_clip_rect(clip).galley(text_at, name, c.title);
        let v = Pos2::new(chip.right() - 12.0, bar.center().y);
        let stroke = Stroke::new(1.5, c.glyph);
        painter.line_segment([v + vec2(-4.0, -2.0), v + vec2(0.0, 2.0)], stroke);
        painter.line_segment([v + vec2(0.0, 2.0), v + vec2(4.0, -2.0)], stroke);
    }
    glyphs(painter, min, max, close, 10.0, Stroke::new(1.5, c.glyph), 2);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_system_has_its_bar_light_and_dark() {
        for chrome in [
            Chrome::MacOs,
            Chrome::Windows,
            Chrome::Linux,
            Chrome::Android,
        ] {
            assert!(chrome.bar_height() >= 28.0);
            let (l, d) = (colors(chrome, false), colors(chrome, true));
            // Light bars are light and dark ones dark, with readable titles on each.
            let lum = |c: Color32| c.r() as u32 + c.g() as u32 + c.b() as u32;
            assert!(lum(l.bar) > 600 && lum(d.bar) < 150, "{chrome:?}");
            assert!(lum(l.bar) - lum(l.title) > 300, "{chrome:?}");
            assert!(lum(d.title) - lum(d.bar) > 300, "{chrome:?}");
        }
    }
}
