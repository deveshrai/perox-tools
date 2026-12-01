//! Open and Save dialogs: the system's own, over a window.
//!
//! ```ignore
//! let js = [("JavaScript", &["js", "mjs"][..])];
//! if let Some(path) = perox_ui::files::open(&ui, "Open", &js) { … }
//! if let Some(path) = perox_ui::files::save(&ui, "Save As", "untitled.js", &js) { … }
//! if let Some(dir) = perox_ui::files::folder(&ui, "Choose a folder") { … }
//! ```

use std::path::PathBuf;

use slint::ComponentHandle;

/// File types to offer: a name and its extensions, without dots.
pub type Filters<'a> = [(&'a str, &'a [&'a str])];

fn dialog(parent: &impl ComponentHandle, title: &str, filters: &Filters) -> rfd::FileDialog {
    let mut d = rfd::FileDialog::new().set_title(title);
    for (name, exts) in filters {
        d = d.add_filter(*name, exts);
    }
    d.set_parent(&parent.window().window_handle())
}

/// While a video is recorded, the dialog is drawn by the video and answered by its
/// script with a path or `cancel` (see [`crate::demo`]). `None`: show the real one.
fn demo_answer(kind: &str, title: &str, name: &str, filters: &Filters) -> Option<Option<PathBuf>> {
    let types: Vec<String> = filters
        .iter()
        .map(|(n, exts)| format!("{n} ({})", exts.join(", ")))
        .collect();
    let a = crate::demo::ask(kind, &[title, name, &types.join("; ")])?;
    Some((a != "cancel").then(|| PathBuf::from(a)))
}

/// Asks for a file to open; `None` if cancelled.
pub fn open(parent: &impl ComponentHandle, title: &str, filters: &Filters) -> Option<PathBuf> {
    if let Some(a) = demo_answer("open", title, "", filters) {
        return a;
    }
    dialog(parent, title, filters).pick_file()
}

/// Asks for a folder; `None` if cancelled.
pub fn folder(parent: &impl ComponentHandle, title: &str) -> Option<PathBuf> {
    if let Some(a) = demo_answer("folder", title, "", &[]) {
        return a;
    }
    dialog(parent, title, &[]).pick_folder()
}

/// Asks where to save, suggesting `name`; `None` if cancelled.
pub fn save(
    parent: &impl ComponentHandle,
    title: &str,
    name: &str,
    filters: &Filters,
) -> Option<PathBuf> {
    if let Some(a) = demo_answer("save", title, name, filters) {
        return a;
    }
    dialog(parent, title, filters)
        .set_file_name(name)
        .save_file()
}
