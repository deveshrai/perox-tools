//! The canvas samples.

use perox_ui::canvas::{Canvas, tiny_skia};
use slint::ComponentHandle;

use crate::MainWindow;

// ANCHOR: chart
pub fn draw_chart(ui: &MainWindow) {
    let mut c = Canvas::new(ui.window(), ui.get_plot_width(), ui.get_plot_height());
    let (w, h) = c.size(); // in points, whatever the screen's scale
    c.pixmap
        .fill(tiny_skia::Color::from_rgba8(250, 250, 250, 255));

    let values = [3.0, 5.0, 4.0, 7.0, 6.0, 9.0];
    let mut path = tiny_skia::PathBuilder::new();
    for (i, v) in values.iter().enumerate() {
        let x = 10.0 + i as f32 * (w - 20.0) / (values.len() - 1) as f32;
        let y = h - 10.0 - v / 10.0 * (h - 20.0);
        if i == 0 {
            path.move_to(x, y)
        } else {
            path.line_to(x, y)
        }
    }
    if let Some(path) = path.finish() {
        let mut paint = tiny_skia::Paint::default();
        paint.set_color_rgba8(194, 96, 47, 255);
        paint.anti_alias = true;
        let stroke = tiny_skia::Stroke {
            width: 2.5,
            ..Default::default()
        };
        // c.transform() maps points to the pixmap's pixels.
        c.pixmap
            .stroke_path(&path, &paint, &stroke, c.transform(), None);
    }
    ui.set_plot_image(c.image());
}
// ANCHOR_END: chart

// ANCHOR: rgba
/// A picture computed pixel by pixel: a gradient, as straight RGBA.
#[allow(dead_code)]
pub fn gradient(width: u32, height: u32) -> slint::Image {
    let mut px = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            px.extend_from_slice(&[(x * 255 / width) as u8, (y * 255 / height) as u8, 160, 255]);
        }
    }
    perox_ui::canvas::rgba(width, height, &px)
}
// ANCHOR_END: rgba
