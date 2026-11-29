//! The code-behind for `ui/main_window.slint`: the records, the search, adding,
//! deleting and editing. They're kept in memory; save them wherever suits your app (a
//! file, or a database with `perox_ui::data`).

perox_ui::include_ui!();

use std::rc::Rc;

use slint::{Model, ModelRc, StandardListViewItem, VecModel};

#[derive(Debug, Clone, Default, PartialEq)]
struct Person {
    name: String,
    email: String,
    notes: String,
}

#[derive(Default)]
struct App {
    people: Vec<Person>,
    /// The people the list shows (those matching the search), by index into `people`.
    shown: Vec<usize>,
    /// The list's rows: their names.
    names: Rc<VecModel<StandardListViewItem>>,
}

/// A person's name as the list shows it.
fn label(p: &Person) -> StandardListViewItem {
    match p.name.trim() {
        "" => "(no name)".into(),
        n => n.into(),
    }
}

impl App {
    fn sample() -> Self {
        let p = |name: &str, email: &str, notes: &str| Person {
            name: name.into(),
            email: email.into(),
            notes: notes.into(),
        };
        Self {
            people: vec![
                p(
                    "Ada Lovelace",
                    "ada@example.com",
                    "Wrote the first program.",
                ),
                p("Grace Hopper", "grace@example.com", "Found the first bug."),
                p("Alan Turing", "alan@example.com", ""),
            ],
            shown: Vec::new(),
            names: Rc::default(),
        }
    }

    /// The person picked in the list, by index into `people`.
    fn selected(&self, ui: &MainWindow) -> Option<usize> {
        usize::try_from(ui.get_current())
            .ok()
            .and_then(|i| self.shown.get(i).copied())
    }

    /// Fills the list from the people and the search, keeping `select` picked.
    fn refresh(&mut self, ui: &MainWindow, select: Option<usize>) {
        let search = ui.get_search().to_lowercase();
        self.shown = (0..self.people.len())
            .filter(|&i| {
                let p = &self.people[i];
                search.is_empty()
                    || p.name.to_lowercase().contains(&search)
                    || p.email.to_lowercase().contains(&search)
            })
            .collect();
        self.names.set_vec(
            self.shown
                .iter()
                .map(|&i| label(&self.people[i]))
                .collect::<Vec<_>>(),
        );
        ui.set_count(format!("{} of {}", self.shown.len(), self.people.len()).into());
        let row = select.and_then(|s| self.shown.iter().position(|&i| i == s));
        ui.set_current(row.map_or(-1, |r| r as i32));
        self.show_picked(ui);
    }

    fn show_picked(&self, ui: &MainWindow) {
        let p = self
            .selected(ui)
            .map(|i| self.people[i].clone())
            .unwrap_or_default();
        ui.set_name(p.name.into());
        ui.set_email(p.email.into());
        ui.set_notes(p.notes.into());
    }
}

impl MainWindowHandlers for App {
    fn search_changed(&mut self, ui: &MainWindow) {
        let keep = self.selected(ui);
        self.refresh(ui, keep);
    }

    fn picked(&mut self, ui: &MainWindow) {
        self.show_picked(ui);
    }

    fn add_clicked(&mut self, ui: &MainWindow) {
        self.people.push(Person {
            name: "New person".into(),
            ..Default::default()
        });
        ui.set_search("".into());
        self.refresh(ui, Some(self.people.len() - 1));
    }

    fn delete_clicked(&mut self, ui: &MainWindow) {
        let Some(i) = self.selected(ui) else { return };
        self.people.remove(i);
        let next = (!self.people.is_empty()).then(|| i.min(self.people.len() - 1));
        self.refresh(ui, next);
    }

    fn field_edited(&mut self, ui: &MainWindow) {
        let Some(i) = self.selected(ui) else { return };
        self.people[i] = Person {
            name: ui.get_name().into(),
            email: ui.get_email().into(),
            notes: ui.get_notes().into(),
        };
        // The list shows the new name (in place: the search isn't applied again while
        // typing, so the record stays put).
        if let Ok(row) = usize::try_from(ui.get_current())
            && row < self.names.row_count()
        {
            self.names.set_row_data(row, label(&self.people[i]));
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let app = ui.connect(App::sample());
    ui.set_names(ModelRc::from(app.borrow().names.clone()));
    app.borrow_mut().refresh(&ui, Some(0));
    ui.run()
}
