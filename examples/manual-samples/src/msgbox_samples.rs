//! The msgbox samples.

use crate::MainWindow;

// ANCHOR: confirm
pub fn delete(ui: &MainWindow) {
    if perox_ui::msgbox::confirm(ui, "Delete", "Delete the selected file?") {
        // OK was pressed: delete it.
        ui.set_status("Deleted".into());
    }
}
// ANCHOR_END: confirm

// ANCHOR: ask_cancel
pub fn quit(ui: &MainWindow) {
    match perox_ui::msgbox::ask_cancel(ui, "Quit", "Save your changes before quitting?") {
        Some(true) => { /* save, then quit */ }
        Some(false) => { /* quit without saving */ }
        None => return, // Cancel: stay
    }
    let _ = slint::quit_event_loop();
}
// ANCHOR_END: ask_cancel

// ANCHOR: one_liners
pub fn one_liners(ui: &MainWindow) {
    use perox_ui::msgbox;
    msgbox::info(ui, "Saved", "Your changes were saved.");
    msgbox::warning(ui, "Low space", "Less than 1 GB is free on this disk.");
    msgbox::error(ui, "Couldn't open", "The file is missing.");
    if msgbox::ask(ui, "Updates", "Check for updates now?") {
        // Yes
    }
}
// ANCHOR_END: one_liners

// ANCHOR: custom
pub fn custom(ui: &MainWindow) {
    use perox_ui::msgbox::{Answer, Buttons, Level, MessageBox};
    use slint::ComponentHandle;
    let answer = MessageBox::new("Unsaved changes", "Save “notes.txt” before closing?")
        .level(Level::Warning)
        .buttons(Buttons::Custom(vec![
            "Save".into(),
            "Don't Save".into(),
            "Cancel".into(),
        ]))
        .show(Some(ui.window()));
    match answer {
        Answer::Custom(label) if label == "Save" => { /* save */ }
        Answer::Custom(label) if label == "Don't Save" => { /* discard */ }
        _ => { /* cancelled */ }
    }
}
// ANCHOR_END: custom
