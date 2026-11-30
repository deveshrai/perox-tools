//! The files samples.

use crate::MainWindow;

// ANCHOR: open
pub fn open_text(ui: &MainWindow) {
    let types = [("Text", &["txt", "md"][..]), ("All files", &["*"][..])];
    let Some(path) = perox_ui::files::open(ui, "Open", &types) else {
        return; // cancelled
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => ui.set_greeting(text.into()),
        Err(e) => perox_ui::msgbox::error(ui, "Couldn't open", &e.to_string()),
    }
}
// ANCHOR_END: open

// ANCHOR: save
pub fn save_text(ui: &MainWindow) {
    let types = [("Text", &["txt"][..])];
    if let Some(path) = perox_ui::files::save(ui, "Save As", "notes.txt", &types)
        && let Err(e) = std::fs::write(&path, ui.get_greeting().as_str())
    {
        perox_ui::msgbox::error(ui, "Couldn't save", &e.to_string());
    }
}
// ANCHOR_END: save

// ANCHOR: folder
pub fn choose_folder(ui: &MainWindow) {
    if let Some(dir) = perox_ui::files::folder(ui, "Choose a folder") {
        let count = std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0);
        ui.set_status(format!("{} has {count} items", dir.display()).into());
    }
}
// ANCHOR_END: folder
