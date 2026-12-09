//! Tip Splitter: what each person pays, with the tip.

perox_ui::include_ui!();

use slint::{ComponentHandle, SharedString};

#[derive(Default)]
struct App;

/// A number as people type it: `42`, `42.50` or `42,50`; nothing typed is 0.
fn amount(text: &str) -> Option<f64> {
    let t = text.trim().replace(',', ".");
    if t.is_empty() {
        return Some(0.0);
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}

impl App {
    /// Works everything out from what's in the window, and shows it.
    fn update(&self, ui: &MainWindow) {
        let tip_percent = ui.get_tip_value().round();
        ui.set_tip_label_text(format!("{tip_percent}%").into());
        let Some(bill) = amount(&ui.get_bill_text()) else {
            ui.set_each_text("–".into());
            ui.set_summary_text("That isn't a number".into());
            return;
        };
        let people = ui.get_people_value().max(1) as f64;
        let tip = bill * tip_percent as f64 / 100.0;
        let total = bill + tip;
        ui.set_each_text(format!("{:.2}", total / people).into());
        ui.set_summary_text(format!("Tip {tip:.2} · Total {total:.2}").into());
    }
}

impl MainWindowHandlers for App {
    fn bill_edited(&mut self, ui: &MainWindow, _text: SharedString) {
        self.update(ui);
    }

    fn tip_changed(&mut self, ui: &MainWindow, _value: f32) {
        self.update(ui);
    }

    fn people_edited(&mut self, ui: &MainWindow, _value: i32) {
        self.update(ui);
    }

    fn reset_clicked(&mut self, ui: &MainWindow) {
        ui.set_bill_text("".into());
        ui.set_tip_value(15.0);
        ui.set_people_value(2);
        self.update(ui);
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    // `--bill 84.20` fills the bill in, for screenshots and tests.
    if let Some(b) = std::env::args().skip_while(|a| a != "--bill").nth(1) {
        ui.set_bill_text(b.into());
    }
    App.update(&ui);
    ui.connect(App);
    ui.run()
}

#[cfg(test)]
mod tests {
    use super::amount;

    #[test]
    fn amounts_as_people_type_them() {
        assert_eq!(amount("42"), Some(42.0));
        assert_eq!(amount(" 42,50 "), Some(42.5));
        assert_eq!(amount(""), Some(0.0));
        assert_eq!(amount("forty"), None);
        assert_eq!(amount("-3"), None);
    }
}
