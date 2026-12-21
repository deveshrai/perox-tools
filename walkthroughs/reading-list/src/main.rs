//! Reading List: books to read, being read and finished, kept between runs.

perox_ui::include_ui!();

use std::path::PathBuf;
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, ModelRc, SharedString, StandardListViewItem, VecModel};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Status {
    ToRead,
    Reading,
    Finished,
}

impl Status {
    fn name(self) -> &'static str {
        match self {
            Status::ToRead => "to read",
            Status::Reading => "reading",
            Status::Finished => "finished",
        }
    }

    /// The next step: to read, then reading, then finished (and round again).
    fn next(self) -> Status {
        match self {
            Status::ToRead => Status::Reading,
            Status::Reading => Status::Finished,
            Status::Finished => Status::ToRead,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Book {
    title: String,
    author: String,
    status: Status,
}

/// Where the list is kept: a file in the app's own folder.
fn books_file() -> PathBuf {
    perox_ui::data_dir("Reading List").join("books.json")
}

fn load() -> Vec<Book> {
    std::fs::read_to_string(books_file())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save(books: &[Book]) -> std::io::Result<()> {
    let file = books_file();
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string_pretty(books).map_err(std::io::Error::other)?;
    std::fs::write(file, text)
}

#[derive(Default)]
struct App {
    books: Vec<Book>,
    /// Which books the list shows, in order: positions in `books`.
    shown: Vec<usize>,
}

impl App {
    /// Fills the list with the books the filter lets through.
    fn show(&mut self, ui: &MainWindow) {
        let wanted = match ui.get_filter_current_index() {
            1 => Some(Status::ToRead),
            2 => Some(Status::Reading),
            3 => Some(Status::Finished),
            _ => None,
        };
        self.shown = (0..self.books.len())
            .filter(|&i| wanted.is_none_or(|s| self.books[i].status == s))
            .collect();
        let rows: Vec<StandardListViewItem> = self
            .shown
            .iter()
            .map(|&i| {
                let b = &self.books[i];
                let by = if b.author.is_empty() {
                    String::new()
                } else {
                    format!(" by {}", b.author)
                };
                StandardListViewItem::from(
                    format!("{}{by} · {}", b.title, b.status.name()).as_str(),
                )
            })
            .collect();
        ui.set_books_model(ModelRc::from(Rc::new(VecModel::from(rows))));
        let finished = self
            .books
            .iter()
            .filter(|b| b.status == Status::Finished)
            .count();
        ui.set_count_text(match self.books.len() {
            0 => "No books yet".into(),
            n => format!("{n} books, {finished} finished").into(),
        });
        ui.set_books_current_item(-1);
        self.selection_changed(ui);
    }

    /// The selected book: its position in `books`.
    fn selected(&self, ui: &MainWindow) -> Option<usize> {
        let row = usize::try_from(ui.get_books_current_item()).ok()?;
        self.shown.get(row).copied()
    }

    fn selection_changed(&self, ui: &MainWindow) {
        let any = self.selected(ui).is_some();
        ui.set_next_enabled(any);
        ui.set_remove_enabled(any);
    }

    fn store(&self, ui: &MainWindow) {
        if let Err(e) = save(&self.books) {
            perox_ui::msgbox::error(ui, "Couldn't save the list", &e.to_string());
        }
    }

    fn add_book(&mut self, ui: &MainWindow) {
        let title = ui.get_book_title_text().trim().to_string();
        if title.is_empty() {
            perox_ui::toast::show(ui, "Type a title first");
            return;
        }
        let author = ui.get_author_text().trim().to_string();
        self.books.push(Book {
            title: title.clone(),
            author,
            status: Status::ToRead,
        });
        self.store(ui);
        ui.set_book_title_text("".into());
        ui.set_author_text("".into());
        self.show(ui);
        perox_ui::toast::show(ui, &format!("Added {title}"));
    }
}

impl MainWindowHandlers for App {
    fn add_clicked(&mut self, ui: &MainWindow) {
        self.add_book(ui);
    }

    fn book_title_accepted(&mut self, ui: &MainWindow, _text: SharedString) {
        self.add_book(ui);
    }

    fn filter_selected(&mut self, ui: &MainWindow, _current_value: SharedString) {
        self.show(ui);
    }

    fn books_current_item_changed(&mut self, ui: &MainWindow, _current_item: i32) {
        self.selection_changed(ui);
    }

    fn next_clicked(&mut self, ui: &MainWindow) {
        let Some(i) = self.selected(ui) else { return };
        let row = ui.get_books_current_item();
        self.books[i].status = self.books[i].status.next();
        self.store(ui);
        self.show(ui);
        // Keep it selected, if the filter still shows it.
        if let Some(r) = self.shown.iter().position(|&s| s == i) {
            ui.set_books_current_item(r as i32);
        } else if row >= 0 {
            perox_ui::toast::show(
                ui,
                &format!(
                    "{} is now {}",
                    self.books[i].title,
                    self.books[i].status.name()
                ),
            );
        }
        self.selection_changed(ui);
    }

    fn remove_clicked(&mut self, ui: &MainWindow) {
        let Some(i) = self.selected(ui) else { return };
        let title = self.books[i].title.clone();
        if !perox_ui::msgbox::confirm(
            ui,
            "Remove this book?",
            &format!("{title} will be taken off the list."),
        ) {
            return;
        }
        self.books.remove(i);
        self.store(ui);
        self.show(ui);
        perox_ui::toast::show(ui, &format!("Removed {title}"));
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let mut app = App {
        books: load(),
        shown: Vec::new(),
    };
    // First run: a few books to show how it looks.
    if app.books.is_empty() && !books_file().exists() {
        for (t, a, s) in [
            (
                "The Left Hand of Darkness",
                "Ursula K. Le Guin",
                Status::Finished,
            ),
            ("Piranesi", "Susanna Clarke", Status::Reading),
            (
                "The Rust Programming Language",
                "Steve Klabnik, Carol Nichols",
                Status::ToRead,
            ),
        ] {
            app.books.push(Book {
                title: t.into(),
                author: a.into(),
                status: s,
            });
        }
        let _ = save(&app.books);
    }
    app.show(&ui);
    ui.connect(app);
    ui.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_goes_round() {
        assert_eq!(Status::ToRead.next(), Status::Reading);
        assert_eq!(Status::Reading.next(), Status::Finished);
        assert_eq!(Status::Finished.next(), Status::ToRead);
    }

    #[test]
    fn books_survive_saving() {
        let books = vec![Book {
            title: "Piranesi".into(),
            author: "Susanna Clarke".into(),
            status: Status::Reading,
        }];
        let text = serde_json::to_string(&books).unwrap();
        let back: Vec<Book> = serde_json::from_str(&text).unwrap();
        assert_eq!(back, books);
    }
}
