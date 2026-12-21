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

/// Saves `bytes` as a new file called `name` in the user's Downloads folder, where they
/// find it in their file manager (on Android, in Files › Downloads). Returns where it
/// went, to hand to [`crate::system::open`], [`crate::system::share`] or
/// [`crate::system::reveal`]: a path on a desktop, a `content://` URI on Android.
///
/// On a desktop a file already there of that name isn't replaced: the new one gets a
/// number (`report (2).pdf`). Android numbers it the same way itself.
///
/// ```ignore
/// let saved = perox_ui::files::save_to_downloads("report.pdf", &pdf_bytes)?;
/// perox_ui::system::open(&saved)?;
/// ```
pub fn save_to_downloads(name: &str, bytes: &[u8]) -> Result<String, String> {
    if name.is_empty() || name.contains(['/', '\\']) {
        return Err(format!("`{name}` isn't a file name"));
    }
    #[cfg(target_os = "android")]
    {
        crate::android_native::save_to_downloads(name, bytes)
    }
    #[cfg(not(target_os = "android"))]
    {
        let dir = downloads_dir().ok_or("there's no Downloads folder")?;
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = free_name(&dir, name);
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path.to_string_lossy().into_owned())
    }
}

/// The user's Downloads folder on a desktop.
#[cfg(not(target_os = "android"))]
fn downloads_dir() -> Option<PathBuf> {
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)?;
    // Linux: where the desktop says (it may be translated, `Téléchargements`).
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Ok(dirs) = std::fs::read_to_string(home.join(".config/user-dirs.dirs"))
        && let Some(v) = dirs
            .lines()
            .find_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR="))
    {
        let v = v.trim().trim_matches('"');
        return Some(match v.strip_prefix("$HOME/") {
            Some(rest) => home.join(rest),
            None => PathBuf::from(v),
        });
    }
    Some(home.join("Downloads"))
}

/// `dir/name`, or `dir/stem (2).ext` and on while that's taken.
#[cfg(not(target_os = "android"))]
fn free_name(dir: &std::path::Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::*;

    #[test]
    fn a_taken_name_gets_a_number() {
        let dir = std::env::temp_dir().join(format!("perox-dl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(free_name(&dir, "a.pdf"), dir.join("a.pdf"));
        std::fs::write(dir.join("a.pdf"), b"").unwrap();
        assert_eq!(free_name(&dir, "a.pdf"), dir.join("a (2).pdf"));
        std::fs::write(dir.join("a (2).pdf"), b"").unwrap();
        assert_eq!(free_name(&dir, "a.pdf"), dir.join("a (3).pdf"));
        std::fs::write(dir.join("notes"), b"").unwrap();
        assert_eq!(free_name(&dir, "notes"), dir.join("notes (2)"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
