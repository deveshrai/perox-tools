//! The code-behind for `ui/main_window.slint`: counting a folder's files by kind on
//! another thread (`perox_ui::background`), with progress, and showing the result.

perox_ui::include_ui!();

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use perox_ui::data::Table;

#[derive(Default)]
struct App {
    folder: Option<PathBuf>,
}

/// Files of one kind (extension): how many, and their size in bytes.
#[derive(Debug, Default, Clone, PartialEq)]
struct Kind {
    files: u64,
    bytes: u64,
}

/// Counts the files under `dir` by extension, reporting every few hundred. Doesn't
/// follow symbolic links; folders it can't read are skipped.
fn scan(dir: &Path, mut tick: impl FnMut(u64)) -> HashMap<String, Kind> {
    let mut kinds: HashMap<String, Kind> = HashMap::new();
    let mut stack = vec![dir.to_path_buf()];
    let mut seen = 0u64;
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                stack.push(e.path());
            } else if meta.is_file() {
                let ext = e
                    .path()
                    .extension()
                    .map_or_else(|| "(none)".into(), |x| x.to_string_lossy().to_lowercase());
                let k = kinds.entry(ext).or_default();
                k.files += 1;
                k.bytes += meta.len();
                seen += 1;
                if seen.is_multiple_of(500) {
                    tick(seen);
                }
            }
        }
    }
    kinds
}

/// The table's headings.
fn columns() -> Vec<String> {
    ["Kind", "Files", "Size", "Share"]
        .map(String::from)
        .to_vec()
}

/// `1536` → `1.5 KB`.
fn size(bytes: u64) -> String {
    let units = ["bytes", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < units.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{bytes} bytes")
    } else {
        format!("{v:.1} {}", units[u])
    }
}

impl App {
    fn start(&mut self, ui: &MainWindow) {
        let Some(dir) = self.folder.clone() else {
            return;
        };
        ui.set_folder(dir.display().to_string().into());
        ui.set_has_folder(true);
        ui.set_busy(true);
        ui.set_status("Counting…".into());
        perox_ui::background::run(
            ui,
            move |progress| {
                scan(&dir, |n| {
                    progress.report(0.0, &format!("Counted {n} files…"))
                })
            },
            |ui: &MainWindow, _, note| ui.set_status(note.into()),
            |ui: &MainWindow, kinds| {
                let mut list: Vec<(String, Kind)> = kinds.into_iter().collect();
                list.sort_by_key(|(_, k)| std::cmp::Reverse(k.bytes));
                let total: u64 = list.iter().map(|(_, k)| k.bytes).sum();
                let files: u64 = list.iter().map(|(_, k)| k.files).sum();
                let rows = list
                    .iter()
                    .map(|(ext, k)| {
                        let share = if total == 0 {
                            0.0
                        } else {
                            k.bytes as f64 * 100.0 / total as f64
                        };
                        vec![
                            ext.clone(),
                            k.files.to_string(),
                            size(k.bytes),
                            format!("{share:.1}%"),
                        ]
                    })
                    .collect();
                let table = Table::new(columns(), rows);
                ui.set_rows(table.rows_model());
                ui.set_busy(false);
                ui.set_status(format!("{files} files, {} in all", size(total)).into());
            },
        );
    }
}

impl MainWindowHandlers for App {
    fn choose_clicked(&mut self, ui: &MainWindow) {
        if let Some(dir) = perox_ui::files::folder(ui, "Choose a folder") {
            self.folder = Some(dir);
            self.start(ui);
        }
    }

    fn rescan_clicked(&mut self, ui: &MainWindow) {
        self.start(ui);
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let app = ui.connect(App::default());
    ui.set_columns(Table::new(columns(), Vec::new()).columns_model());
    // A folder given on the command line is counted straight away.
    if let Some(dir) = std::env::args_os().nth(1) {
        app.borrow_mut().folder = Some(dir.into());
        app.borrow_mut().start(&ui);
    }
    ui.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_counts() {
        assert_eq!(size(12), "12 bytes");
        assert_eq!(size(1536), "1.5 KB");
        let dir = std::env::temp_dir().join(format!("folder-report-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), "hello").unwrap();
        std::fs::write(dir.join("sub/b.TXT"), "hi").unwrap();
        std::fs::write(dir.join("sub/c"), "x").unwrap();
        let kinds = scan(&dir, |_| {});
        assert_eq!(kinds["txt"], Kind { files: 2, bytes: 7 });
        assert_eq!(kinds["(none)"].files, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
