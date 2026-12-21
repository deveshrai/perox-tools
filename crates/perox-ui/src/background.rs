//! Work that takes a while (a download, a model, a big file), done on another thread so
//! the window stays responsive, with progress reported back to it.
//!
//! ```ignore
//! perox_ui::background::run(
//!     &ui,
//!     |progress| {
//!         progress.report(0.5, "Halfway");
//!         heavy_work()
//!     },
//!     |ui, p, note| { ui.set_progress(p); ui.set_status(note.into()); },
//!     |ui, result| ui.set_result(result.into()),
//! );
//! ```

use slint::ComponentHandle;

/// Reports how far the work has got (0–1) and what it's doing.
pub struct Progress {
    send: Box<dyn Fn(f32, String) + Send>,
}

impl std::fmt::Debug for Progress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Progress")
    }
}

impl Progress {
    /// Progress that goes nowhere: for running the work directly (in a test, say).
    pub fn silent() -> Progress {
        Progress {
            send: Box::new(|_, _| {}),
        }
    }

    pub fn report(&self, fraction: f32, note: &str) {
        (self.send)(fraction.clamp(0.0, 1.0), note.to_owned());
    }
}

/// Runs `work` on a new thread. `progress` and `done` run on the UI thread, with the
/// window (if it's still open).
pub fn run<C, T>(
    ui: &C,
    work: impl FnOnce(&Progress) -> T + Send + 'static,
    progress: impl Fn(&C, f32, &str) + Send + Sync + Clone + 'static,
    done: impl FnOnce(&C, T) + Send + 'static,
) where
    C: ComponentHandle + 'static,
    T: Send + 'static,
{
    let weak = ui.as_weak();
    let for_progress = weak.clone();
    let reporter = Progress {
        send: Box::new(move |f, note| {
            let p = progress.clone();
            let _ = for_progress.upgrade_in_event_loop(move |ui| p(&ui, f, &note));
        }),
    };
    std::thread::spawn(move || {
        let result = work(&reporter);
        let _ = weak.upgrade_in_event_loop(move |ui| done(&ui, result));
    });
}
