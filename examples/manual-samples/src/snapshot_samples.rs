//! The snapshot samples.

use slint::ComponentHandle;

use crate::MainWindow;

// ANCHOR: save
pub fn save(ui: &MainWindow) {
    let path = std::env::temp_dir().join("window.png");
    match perox_ui::snapshot::save(ui.window(), &path) {
        Ok(()) => ui.set_status(format!("Saved {}", path.display()).into()),
        Err(e) => perox_ui::msgbox::error(ui, "Snapshot", &e),
    }
}
// ANCHOR_END: save
