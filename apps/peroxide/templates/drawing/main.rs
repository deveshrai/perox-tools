//! The code-behind for `ui/main_window.slint`: the strokes, drawing them with
//! tiny-skia, undo, and saving a PNG.

perox_ui::include_ui!();

use perox_ui::canvas::{Canvas, tiny_skia as sk};
use slint::{Color, ComponentHandle};

const PNG: [(&str, &[&str]); 1] = [("PNG image", &["png"])];

struct Stroke {
    color: Color,
    width: f32,
    /// In points, from the canvas's top left.
    points: Vec<(f32, f32)>,
}

#[derive(Default)]
struct App {
    strokes: Vec<Stroke>,
}

impl App {
    /// Draws every stroke on white, `scale` pixels per point.
    fn paint(&self, width: f32, height: f32, scale: f32) -> Canvas {
        let mut c = Canvas::with_scale(width, height, scale);
        c.pixmap.fill(sk::Color::WHITE);
        let t = c.transform();
        for s in &self.strokes {
            let mut paint = sk::Paint {
                anti_alias: true,
                ..Default::default()
            };
            paint.set_color_rgba8(
                s.color.red(),
                s.color.green(),
                s.color.blue(),
                s.color.alpha(),
            );
            let stroke = sk::Stroke {
                width: s.width,
                line_cap: sk::LineCap::Round,
                line_join: sk::LineJoin::Round,
                ..Default::default()
            };
            let mut pb = sk::PathBuilder::new();
            let (x0, y0) = s.points[0];
            pb.move_to(x0, y0);
            // A single click is a dot: a line to (almost) the same point.
            if s.points.len() == 1 {
                pb.line_to(x0 + 0.01, y0);
            }
            for &(x, y) in &s.points[1..] {
                pb.line_to(x, y);
            }
            if let Some(p) = pb.finish() {
                c.pixmap.stroke_path(&p, &paint, &stroke, t, None);
            }
        }
        c
    }

    fn redraw(&self, ui: &MainWindow) {
        let c = self.paint(
            ui.get_canvas_width(),
            ui.get_canvas_height(),
            ui.window().scale_factor(),
        );
        ui.set_canvas_image(c.image());
        ui.set_can_undo(!self.strokes.is_empty());
    }
}

impl MainWindowHandlers for App {
    fn canvas_resized(&mut self, ui: &MainWindow) {
        self.redraw(ui);
    }

    fn stroke_start(&mut self, ui: &MainWindow, x: f32, y: f32) {
        self.strokes.push(Stroke {
            color: ui.get_ink(),
            width: ui.get_brush(),
            points: vec![(x, y)],
        });
        self.redraw(ui);
    }

    fn stroke_to(&mut self, ui: &MainWindow, x: f32, y: f32) {
        if let Some(s) = self.strokes.last_mut() {
            s.points.push((x, y));
            self.redraw(ui);
        }
    }

    fn undo_clicked(&mut self, ui: &MainWindow) {
        self.strokes.pop();
        self.redraw(ui);
    }

    fn clear_clicked(&mut self, ui: &MainWindow) {
        if perox_ui::msgbox::confirm(ui, "Clear", "Clear the whole drawing?") {
            self.strokes.clear();
            self.redraw(ui);
        }
    }

    fn save_clicked(&mut self, ui: &MainWindow) {
        let Some(path) = perox_ui::files::save(ui, "Save PNG", "drawing.png", &PNG) else {
            return;
        };
        // At twice the size on screen, so it's sharp.
        let c = self.paint(ui.get_canvas_width(), ui.get_canvas_height(), 2.0);
        if let Err(e) = c.pixmap.save_png(&path) {
            perox_ui::msgbox::error(ui, "Couldn't save", &e.to_string());
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    ui.connect(App::default());
    ui.run()
}
