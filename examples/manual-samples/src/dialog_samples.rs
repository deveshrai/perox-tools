//! The dialog samples.

use slint::ComponentHandle;

use crate::{AboutDialog, MainWindow, SettingsDialog};

// ANCHOR: about
pub fn about(ui: &MainWindow) {
    if let Ok(about) = AboutDialog::new() {
        let _ = about.exec(Some(ui.window()), |_| {});
    }
}
// ANCHOR_END: about

// ANCHOR: settings
pub fn settings(ui: &MainWindow) {
    let Ok(dialog) = SettingsDialog::new() else {
        return;
    };
    dialog.set_user_name(ui.get_name());
    let weak_ui = ui.as_weak();
    let weak_dialog = dialog.as_weak();
    // exec returns at once; the closure runs when a button closes the dialog.
    let _ = dialog.exec(Some(ui.window()), move |result| {
        if result.accepted()
            && let (Some(ui), Some(d)) = (weak_ui.upgrade(), weak_dialog.upgrade())
        {
            ui.set_name(d.get_user_name());
        }
    });
}
// ANCHOR_END: settings
