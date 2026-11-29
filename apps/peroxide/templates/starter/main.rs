//! The code-behind for `ui/main_window.slint`. Each `callback` the window declares is
//! a method of `MainWindowHandlers`; implement the ones you need.

perox_ui::include_ui!();

use slint::ComponentHandle;

#[derive(Default)]
struct App;

impl MainWindowHandlers for App {
    fn greet_clicked(&mut self, ui: &MainWindow) {
        let name = ui.get_name();
        let name = if name.trim().is_empty() {
            "world"
        } else {
            name.trim()
        };
        ui.set_greeting(format!("Hello, {name}!").into());
    }

    fn about_clicked(&mut self, ui: &MainWindow) {
        if let Ok(about) = AboutDialog::new() {
            let _ = about.exec(Some(ui.window()), |_| {});
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    ui.connect(App);
    ui.run()
}
