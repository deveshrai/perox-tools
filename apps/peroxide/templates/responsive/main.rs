//! The code-behind for `ui/main_window.slint`: the notes, kept in memory (save them
//! wherever suits your app: a file, or a database with `perox_ui::data`). The window
//! changes its own layout with its width; the code doesn't need to know.

perox_ui::include_ui!();

use std::rc::Rc;

use slint::{ComponentHandle, Model, ModelRc, StandardListViewItem, VecModel};

#[derive(Debug, Clone, Default)]
struct Note {
    title: String,
    text: String,
}

#[derive(Default)]
struct App {
    notes: Vec<Note>,
    /// The list's rows: the notes' titles.
    titles: Rc<VecModel<StandardListViewItem>>,
}

fn label(n: &Note) -> StandardListViewItem {
    match n.title.trim() {
        "" => "(untitled)".into(),
        t => t.into(),
    }
}

impl App {
    fn sample() -> Self {
        let n = |title: &str, text: &str| Note {
            title: title.into(),
            text: text.into(),
        };
        Self {
            notes: vec![
                n(
                    "Welcome",
                    "Resize the window: below 720 px wide the sidebar becomes a tab bar, and a note opens over the list.",
                ),
                n("Shopping", "Bread\nCoffee\nApples"),
                n("Ideas", "A responsive app, designed once for every size."),
            ],
            titles: Rc::default(),
        }
    }

    fn selected(&self, ui: &MainWindow) -> Option<usize> {
        usize::try_from(ui.get_current())
            .ok()
            .filter(|&i| i < self.notes.len())
    }

    /// Fills the list and the figures, with note `select` picked.
    fn refresh(&self, ui: &MainWindow, select: Option<usize>) {
        self.titles
            .set_vec(self.notes.iter().map(label).collect::<Vec<_>>());
        ui.set_current(select.map_or(-1, |i| i as i32));
        self.show_picked(ui);
        self.figures(ui);
    }

    fn show_picked(&self, ui: &MainWindow) {
        let n = self
            .selected(ui)
            .map(|i| self.notes[i].clone())
            .unwrap_or_default();
        ui.set_note_title(n.title.into());
        ui.set_note_text(n.text.into());
    }

    fn figures(&self, ui: &MainWindow) {
        let words = |n: &Note| n.text.split_whitespace().count();
        ui.set_notes_count(self.notes.len().to_string().into());
        ui.set_words_count(
            self.notes
                .iter()
                .map(words)
                .sum::<usize>()
                .to_string()
                .into(),
        );
        let longest = self.notes.iter().map(words).max().unwrap_or(0);
        ui.set_longest(format!("{longest} words").into());
    }
}

impl MainWindowHandlers for App {
    fn picked(&mut self, ui: &MainWindow) {
        self.show_picked(ui);
    }

    fn add_clicked(&mut self, ui: &MainWindow) {
        self.notes.push(Note {
            title: "New note".into(),
            text: String::new(),
        });
        self.refresh(ui, Some(self.notes.len() - 1));
        // Compact: straight to the new note.
        ui.set_show_details(true);
    }

    fn delete_clicked(&mut self, ui: &MainWindow) {
        let Some(i) = self.selected(ui) else { return };
        self.notes.remove(i);
        let next = (!self.notes.is_empty()).then(|| i.min(self.notes.len() - 1));
        self.refresh(ui, next);
        ui.set_show_details(false);
    }

    fn note_edited(&mut self, ui: &MainWindow) {
        let Some(i) = self.selected(ui) else { return };
        self.notes[i] = Note {
            title: ui.get_note_title().into(),
            text: ui.get_note_text().into(),
        };
        if i < self.titles.row_count() {
            self.titles.set_row_data(i, label(&self.notes[i]));
        }
        self.figures(ui);
    }

    fn about_clicked(&mut self, ui: &MainWindow) {
        if let Ok(about) = AboutDialog::new() {
            let _ = about.exec(Some(ui.window()), |_| {});
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let app = ui.connect(App::sample());
    ui.set_titles(ModelRc::from(app.borrow().titles.clone()));
    app.borrow().refresh(&ui, Some(0));
    ui.run()
}
