//! The code-behind for `ui/main_window.slint`: new, open, save and save as, with a
//! question before unsaved changes are lost (also when the window is closed).

perox_ui::include_ui!();

use std::path::PathBuf;

use slint::ComponentHandle;

/// The kinds of file Open and Save offer.
const TEXT: [(&str, &[&str]); 1] = [("Text", &["txt", "md", "csv", "json", "toml", "log"])];

/// `1 line`, `2 lines`.
fn count(n: usize, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

#[derive(Default)]
struct App {
    path: Option<PathBuf>,
    /// The text as last opened or saved: anything else is an unsaved change.
    saved: String,
}

impl App {
    fn name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or_else(|| "Untitled".into(), |n| n.to_string_lossy().into_owned())
    }

    /// Title, edited mark and status line, from the text.
    fn show(&self, ui: &MainWindow) {
        let text = ui.get_text();
        ui.set_file_name(self.name().into());
        ui.set_modified(text.as_str() != self.saved);
        let lines = text.lines().count().max(1);
        let words = text.split_whitespace().count();
        ui.set_status(format!("{}, {}", count(lines, "line"), count(words, "word")).into());
    }

    /// Before the text is replaced or the window closes: offers to save unsaved changes.
    /// `false` if the person cancelled.
    fn may_discard(&mut self, ui: &MainWindow) -> bool {
        if ui.get_text().as_str() == self.saved {
            return true;
        }
        let question = format!("Save the changes to {} first?", self.name());
        match perox_ui::msgbox::ask_cancel(ui, "Unsaved changes", &question) {
            Some(true) => self.save(ui, false),
            Some(false) => true,
            None => false,
        }
    }

    /// Saves (asking where when there's no file yet, or when `ask`). `false` if it
    /// didn't.
    fn save(&mut self, ui: &MainWindow, ask: bool) -> bool {
        let path = match (&self.path, ask) {
            (Some(p), false) => p.clone(),
            _ => match perox_ui::files::save(ui, "Save As", &self.name(), &TEXT) {
                Some(p) => p,
                None => return false,
            },
        };
        let text = ui.get_text();
        match std::fs::write(&path, text.as_str()) {
            Ok(()) => {
                self.path = Some(path);
                self.saved = text.into();
                self.show(ui);
                true
            }
            Err(e) => {
                perox_ui::msgbox::error(ui, "Couldn't save", &e.to_string());
                false
            }
        }
    }
}

impl MainWindowHandlers for App {
    fn new_file(&mut self, ui: &MainWindow) {
        if self.may_discard(ui) {
            self.path = None;
            self.saved.clear();
            ui.set_text("".into());
            self.show(ui);
        }
    }

    fn open_file(&mut self, ui: &MainWindow) {
        if !self.may_discard(ui) {
            return;
        }
        let Some(path) = perox_ui::files::open(ui, "Open", &TEXT) else {
            return;
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                ui.set_text(text.as_str().into());
                self.saved = text;
                self.path = Some(path);
                self.show(ui);
            }
            Err(e) => perox_ui::msgbox::error(ui, "Couldn't open", &e.to_string()),
        }
    }

    fn save_file(&mut self, ui: &MainWindow) {
        self.save(ui, false);
    }

    fn save_as(&mut self, ui: &MainWindow) {
        self.save(ui, true);
    }

    fn about_clicked(&mut self, ui: &MainWindow) {
        if let Ok(about) = AboutDialog::new() {
            let _ = about.exec(Some(ui.window()), |_| {});
        }
    }

    fn text_edited(&mut self, ui: &MainWindow) {
        self.show(ui);
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let app = ui.connect(App::default());
    app.borrow().show(&ui);
    // Closing the window: the same question as New and Open.
    let weak = ui.as_weak();
    ui.window().on_close_requested(move || {
        let keep_open = weak
            .upgrade()
            .is_some_and(|ui| !app.borrow_mut().may_discard(&ui));
        if keep_open {
            slint::CloseRequestResponse::KeepWindowShown
        } else {
            slint::CloseRequestResponse::HideWindow
        }
    });
    ui.run()
}
