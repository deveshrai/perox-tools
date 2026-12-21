//! The code-behind for `ui/main_window.slint`. Each `callback` you add to the window
//! (the designer's Events) becomes a method of `MainWindowHandlers`; implement the ones
//! you need below.

perox_ui::include_ui!();

use slint::ComponentHandle;

#[derive(Default)]
struct App;

impl MainWindowHandlers for App {}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    ui.connect(App);
    ui.run()
}
