//! The background samples.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::MainWindow;

// ANCHOR: run
pub fn report(ui: &MainWindow) {
    ui.set_status("Counting…".into());
    perox_ui::background::run(
        ui,
        // On another thread: the window stays responsive.
        |progress| {
            let mut total: u64 = 0;
            for step in 0..100u64 {
                total += (0..200_000u64).map(|n| n % 7).sum::<u64>() + step;
                progress.report(
                    (step + 1) as f32 / 100.0,
                    &format!("Step {} of 100", step + 1),
                );
            }
            total
        },
        // On the window's thread, each time progress is reported.
        |ui, fraction, note| {
            ui.set_progress(fraction);
            ui.set_status(note.into());
        },
        // On the window's thread, once, with what the work returned.
        |ui, total| ui.set_status(format!("Done: {total}").into()),
    );
}
// ANCHOR_END: run

// ANCHOR: stop
/// Counts the files in the folder named in the window, on another thread; setting
/// `stop` (from a Stop button's handler) ends it early.
pub fn count_files(ui: &MainWindow, stop: &mut Arc<AtomicBool>) {
    // Copy what the work needs: a String can go to another thread, the window can't.
    let folder = ui.get_folder().to_string();
    let flag = Arc::new(AtomicBool::new(false));
    *stop = flag.clone();
    perox_ui::background::run(
        ui,
        move |progress| {
            let entries: Vec<_> = std::fs::read_dir(&folder)
                .into_iter()
                .flatten()
                .flatten()
                .collect();
            let mut files = 0;
            for (i, entry) in entries.iter().enumerate() {
                if flag.load(Ordering::Relaxed) {
                    return None; // stopped
                }
                if entry.path().is_file() {
                    files += 1;
                }
                progress.report(
                    (i + 1) as f32 / entries.len() as f32,
                    &entry.file_name().to_string_lossy(),
                );
            }
            Some(files)
        },
        |ui, fraction, note| {
            ui.set_progress(fraction);
            ui.set_status(note.into());
        },
        |ui, files| match files {
            Some(n) => ui.set_status(format!("{n} files").into()),
            None => ui.set_status("Stopped".into()),
        },
    );
}
// ANCHOR_END: stop
