//! The document samples: Save and Save As, and asking before closing.

use std::path::PathBuf;

use slint::ComponentHandle;

use crate::MainWindow;

// ANCHOR: save
#[derive(Default)]
pub struct Document {
    /// Where the open document is; `None` until it's first saved.
    path: Option<PathBuf>,
}

impl Document {
    /// Save: to the document's file, or (the first time) where the person chooses.
    pub fn save(&mut self, ui: &MainWindow) {
        let types = [("Text", &["txt"][..])];
        let Some(path) = self
            .path
            .clone()
            .or_else(|| perox_ui::files::save(ui, "Save", "Untitled.txt", &types))
        else {
            return; // cancelled
        };
        match std::fs::write(&path, ui.get_text().as_str()) {
            Ok(()) => self.path = Some(path),
            Err(e) => perox_ui::msgbox::error(ui, "Couldn't save", &e.to_string()),
        }
    }

    /// Save As: always asks.
    #[allow(dead_code)]
    pub fn save_as(&mut self, ui: &MainWindow) {
        self.path = None;
        self.save(ui);
    }
}
// ANCHOR_END: save

// ANCHOR: close
/// Asks about unsaved changes when the window's close button is pressed.
pub fn ask_before_closing(ui: &MainWindow) {
    let weak = ui.as_weak();
    ui.window().on_close_requested(move || {
        let Some(ui) = weak.upgrade() else {
            return slint::CloseRequestResponse::HideWindow;
        };
        if ui.get_text().is_empty() {
            return slint::CloseRequestResponse::HideWindow; // nothing to lose
        }
        match perox_ui::msgbox::ask_cancel(&ui, "Quit", "Save your changes first?") {
            Some(true) => {
                // Save here, then close.
                slint::CloseRequestResponse::HideWindow
            }
            Some(false) => slint::CloseRequestResponse::HideWindow,
            None => slint::CloseRequestResponse::KeepWindowShown,
        }
    });
}
// ANCHOR_END: close
