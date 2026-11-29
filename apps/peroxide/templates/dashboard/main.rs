//! The code-behind for `ui/main_window.slint`: the figures and the chart. The numbers
//! here are made up (a seeded random walk); put your own source in `App::load`.

perox_ui::include_ui!();

use std::rc::Rc;

use perox_ui::canvas::{Canvas, tiny_skia as sk};
use slint::{ComponentHandle, ModelRc, VecModel};

#[derive(Default)]
struct App {
    /// One value per day, oldest first.
    series: Vec<f32>,
    /// Changes with each refresh, so the made-up numbers do.
    seed: u64,
}

/// A small, repeatable random number generator (xorshift), so the template needs no
/// crates beyond its own.
fn next(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % 10_000) as f32 / 10_000.0
}

impl App {
    /// Loads the figures for the range picked (7, 30 or 90 days).
    fn load(&mut self, ui: &MainWindow) {
        let days = [7, 30, 90][ui.get_range().clamp(0, 2) as usize];
        let mut seed = 0x9e37_79b9_7f4a_7c15 ^ self.seed;
        let mut value = 1_000.0;
        self.series = (0..days)
            .map(|_| {
                value = (value + (next(&mut seed) - 0.45) * 120.0).max(100.0);
                value
            })
            .collect();
        let total: f32 = self.series.iter().sum();
        let first = self.series.first().copied().unwrap_or(1.0);
        let last = self.series.last().copied().unwrap_or(1.0);
        let change = (last - first) / first * 100.0;
        let stat = |label: &str, value: String, note: String, up: bool| Stat {
            label: label.into(),
            value: value.into(),
            change: note.into(),
            up,
        };
        let over = |c: f32| format!("{c:+.1}% over the range");
        let (best_day, best) = self
            .series
            .iter()
            .enumerate()
            .fold((0, 0.0f32), |b, (i, v)| if *v > b.1 { (i, *v) } else { b });
        let stats = vec![
            stat("Sales", format!("{total:.0}"), over(change), change >= 0.0),
            stat(
                "Daily average",
                format!("{:.0}", total / days as f32),
                over(change / 2.0),
                change >= 0.0,
            ),
            stat(
                "Latest day",
                format!("{last:.0}"),
                over(change),
                change >= 0.0,
            ),
            stat(
                "Best day",
                format!("{best:.0}"),
                format!("day {} of {days}", best_day + 1),
                true,
            ),
        ];
        ui.set_stats(ModelRc::from(Rc::new(VecModel::from(stats))));
        ui.set_updated(
            format!("Made-up figures for the last {days} days. Refresh makes new ones.").into(),
        );
        self.draw(ui);
    }

    /// The chart: the series as a line over a soft fill, on a light grid.
    fn draw(&self, ui: &MainWindow) {
        let mut c = Canvas::new(ui.window(), ui.get_chart_width(), ui.get_chart_height());
        let (w, h) = c.size();
        c.pixmap.fill(sk::Color::TRANSPARENT);
        if self.series.len() < 2 || w < 20.0 || h < 20.0 {
            ui.set_chart_image(c.image());
            return;
        }
        let (lo, hi) = self
            .series
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        let span = (hi - lo).max(1.0);
        let pad = 12.0;
        let x = |i: usize| pad + (w - 2.0 * pad) * i as f32 / (self.series.len() - 1) as f32;
        let y = |v: f32| h - pad - (h - 2.0 * pad) * (v - lo) / span;
        let t = c.transform();
        let mut paint = sk::Paint {
            anti_alias: true,
            ..Default::default()
        };
        // Grid.
        paint.set_color_rgba8(128, 128, 128, 50);
        let thin = sk::Stroke {
            width: 1.0,
            ..Default::default()
        };
        for k in 0..=4 {
            let gy = pad + (h - 2.0 * pad) * k as f32 / 4.0;
            let mut pb = sk::PathBuilder::new();
            pb.move_to(pad, gy);
            pb.line_to(w - pad, gy);
            if let Some(p) = pb.finish() {
                c.pixmap.stroke_path(&p, &paint, &thin, t, None);
            }
        }
        // Fill under the line, then the line.
        let mut line = sk::PathBuilder::new();
        line.move_to(x(0), y(self.series[0]));
        for (i, v) in self.series.iter().enumerate().skip(1) {
            line.line_to(x(i), y(*v));
        }
        let mut area = line.clone();
        area.line_to(x(self.series.len() - 1), h - pad);
        area.line_to(x(0), h - pad);
        area.close();
        if let Some(p) = area.finish() {
            paint.set_color_rgba8(31, 111, 235, 40);
            c.pixmap
                .fill_path(&p, &paint, sk::FillRule::Winding, t, None);
        }
        if let Some(p) = line.finish() {
            paint.set_color_rgba8(31, 111, 235, 255);
            let stroke = sk::Stroke {
                width: 2.5,
                line_join: sk::LineJoin::Round,
                ..Default::default()
            };
            c.pixmap.stroke_path(&p, &paint, &stroke, t, None);
        }
        ui.set_chart_image(c.image());
    }
}

impl MainWindowHandlers for App {
    fn chart_resized(&mut self, ui: &MainWindow) {
        self.draw(ui);
    }

    fn refresh_clicked(&mut self, ui: &MainWindow) {
        self.seed += 1;
        self.load(ui);
    }

    fn range_changed(&mut self, ui: &MainWindow) {
        self.load(ui);
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let app = ui.connect(App::default());
    app.borrow_mut().load(&ui);
    ui.run()
}
