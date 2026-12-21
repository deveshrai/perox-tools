# Walkthrough: Reading List

From an empty form to a list you keep: books to read, being read and finished, saved between runs. About 30 minutes. It follows on from [Tip Splitter](tip-splitter.md), but stands on its own.

![The finished Reading List](../img/walkthroughs/reading-list/11-running.png)

You'll learn to:
- fill a list from Rust, and act on the item that's selected;
- filter what a list shows;
- keep data between runs, in a file in the app's own folder, with serde;
- ask before doing something that can't be undone, and confirm what was done with a toast.

The finished app is in `walkthroughs/reading-list`.

## 1. Make the app

1. **File › New App…**, pick **Empty Form**, press **Choose Folder and Create…** and name the folder `reading-list`.
2. In **Objects**, click **MainWindow** and set, in the inspector, **title** `Reading List`, **preferred-width** `480px` and **preferred-height** `640px`.

## 2. A heading and a count

1. Drag a **Text** into the window. Name it `heading`, set **text** to `Reading list`, **font-size** `24px`, **font-weight** `700`.
2. Drag another **Text** under it. Name it `count`, set **text** to `No books yet` and **color** to `#6b7280` (grey). The code will keep this up to date: "3 books, 1 finished".

## 3. The row for adding a book

1. Drag a **HorizontalBox** under the count. Name it `add_row`.
2. Drag a **LineEdit** into it. Name it `book_title`, set **placeholder-text** to `Title` and **horizontal-stretch** to `2`.
3. Drag a second **LineEdit** into the row, after the first. Name it `author`, **placeholder-text** `Author`, **horizontal-stretch** `1`. The title field gets two thirds of the space, the author one third.
4. Drag a **Button** into the row, last. Name it `add`, set **text** to `Add`, and switch **primary** on: it's drawn in the accent colour, as the main thing to press.

## 4. The filter

1. Drag a **HorizontalBox** under the add row. Name it `filter_row`.
2. Into it, a **Text** with **text** `Show` and **vertical-alignment** `center`.
3. Then a **ComboBox**. Name it `filter` and set **horizontal-stretch** to `1`.
4. Its **model** is the list of choices. Click **Bind to an expression** (`(x)`) beside **model** and type:

```slint
["All", "To read", "Reading", "Finished"]
```

and press <kbd>Enter</kbd>.

## 5. The list

1. Drag a **StandardListView** under the filter row. Name it `books`.
2. Set its **vertical-stretch** to `1`, so it takes the height that's left.
3. Select the **VerticalBox** in **Objects** (the window's layout) and set its **alignment** to `stretch`. The Empty Form starts with `start`, which stacks everything at the top at its own size; `stretch` lets the list grow with the window.

## 6. Buttons for the selected book

1. Drag a **HorizontalBox** under the list. Name it `actions`.
2. Into it, a **Button**: name `next`, **text** `Move on`. Switch **enabled** off: nothing is selected yet.
3. And a second **Button**: name `remove`, **text** `Remove`, **enabled** off too.
4. Save.

![The finished design](../img/walkthroughs/reading-list/06-designed.png)

## 7. Use from code

Select each element and click **Use from code** (`<>`) beside the property:

| Element | Property | In Rust |
|---|---|---|
| `count` | **text** | `ui.set_count_text(…)` |
| `book_title` | **text** | `ui.get_book_title_text()`, `ui.set_book_title_text(…)` |
| `author` | **text** | `ui.get_author_text()`, `ui.set_author_text(…)` |
| `filter` | **current-index** | `ui.get_filter_current_index()`: 0 for All, 1 for To read… |
| `books` | **model** | `ui.set_books_model(…)`: the rows to show |
| `books` | **current-item** | `ui.get_books_current_item()`: the selected row, or -1 |
| `next` | **enabled** | `ui.set_next_enabled(…)` |
| `remove` | **enabled** | `ui.set_remove_enabled(…)` |

![Use from code](../img/walkthroughs/reading-list/07-use-from-code.png)

A list's **model** is its rows. In the window it's declared as `[StandardListViewItem]`, a list of rows of text; Rust gives it a model of them.

## 8. Events

Wire these (select the element, then click the arrow beside the event in **Events**):

| Element | Event | Why |
|---|---|---|
| `add` | **clicked** | Add the book |
| `book_title` | **accepted** | Pressing <kbd>Enter</kbd> in the title adds it too |
| `filter` | **selected** | Show the books the filter lets through |
| `books` | **current-item-changed** | Enable the buttons when a book is selected |
| `next` | **clicked** | Move it on: to read, reading, finished |
| `remove` | **clicked** | Take it off the list (after asking) |

`src/main.rs` now has a method for each, empty:

```rust
impl MainWindowHandlers for App {
    fn add_clicked(&mut self, ui: &MainWindow) {}
    fn book_title_accepted(&mut self, ui: &MainWindow, text: slint::SharedString) {}
    fn filter_selected(&mut self, ui: &MainWindow, current_value: slint::SharedString) {}
    fn books_current_item_changed(&mut self, ui: &MainWindow, current_item: i32) {}
    fn next_clicked(&mut self, ui: &MainWindow) {}
    fn remove_clicked(&mut self, ui: &MainWindow) {}
}
```

## 9. Two libraries, for saving

The list is saved as JSON. [serde](https://serde.rs) turns Rust values into JSON and back. Open `Cargo.toml` (in **Explorer**) and add two lines under `[dependencies]`, after `slint`:

```toml
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
```

Save. PeroxIDE ships these libraries with its other crates, so this works offline too.

## 10. The code

Open `src/main.rs`. Write it in this order; each part is explained after it. (Leave the `perox_ui::include_ui!();` line at the top as it is.)

### What a book is

```rust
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
```

`#[derive(Serialize, Deserialize)]` is all serde needs to save a `Book` and read it back.

### Saving and loading

```rust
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
```

[`perox_ui::data_dir`](../api/index.md#data_dir) is the folder each system sets aside for an app's own files: `~/Library/Application Support/Reading List` on a Mac, `%APPDATA%\Reading List` on Windows, the app's private storage on Android. `load` starts with an empty list if there's no file yet, or it can't be read.

### The app's state

```rust
#[derive(Default)]
struct App {
    books: Vec<Book>,
    /// Which books the list shows, in order: positions in `books`.
    shown: Vec<usize>,
}
```

Replace the template's `struct App;` with this. `shown` matters once the list is filtered: row 0 of the list may be book 2.

### Filling the list

```rust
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
                let by = if b.author.is_empty() { String::new() } else { format!(" by {}", b.author) };
                StandardListViewItem::from(format!("{}{by} · {}", b.title, b.status.name()).as_str())
            })
            .collect();
        ui.set_books_model(ModelRc::from(Rc::new(VecModel::from(rows))));
        let finished = self.books.iter().filter(|b| b.status == Status::Finished).count();
        ui.set_count_text(match self.books.len() {
            0 => "No books yet".into(),
            n => format!("{n} books, {finished} finished").into(),
        });
        ui.set_books_current_item(-1);
        self.selection_changed(ui);
    }
```

A `VecModel` is a list Slint can show; `ModelRc` is how a window property holds it. Setting the model replaces the rows, so the selection is cleared too.

### The selected book

```rust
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
```

`current-item` is -1 when nothing is selected; `usize::try_from` turns that into `None`.

### Saving, and adding a book

```rust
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
        self.books.push(Book { title: title.clone(), author, status: Status::ToRead });
        self.store(ui);
        ui.set_book_title_text("".into());
        ui.set_author_text("".into());
        self.show(ui);
        perox_ui::toast::show(ui, &format!("Added {title}"));
    }
}
```

A [toast](../api/toast.md) is a short message that goes by itself: right for "Added Piranesi", where there's nothing to answer. If saving fails (a full disk), a [message box](../api/msgbox.md) says so, because that needs reading.

### The handlers

Fill in the methods the designer wrote:

```rust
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
            perox_ui::toast::show(ui, &format!("{} is now {}", self.books[i].title, self.books[i].status.name()));
        }
        self.selection_changed(ui);
    }

    fn remove_clicked(&mut self, ui: &MainWindow) {
        let Some(i) = self.selected(ui) else { return };
        let title = self.books[i].title.clone();
        if !perox_ui::msgbox::confirm(ui, "Remove this book?", &format!("{title} will be taken off the list.")) {
            return;
        }
        self.books.remove(i);
        self.store(ui);
        self.show(ui);
        perox_ui::toast::show(ui, &format!("Removed {title}"));
    }
}
```

`msgbox::confirm` shows the system's own OK / Cancel box and waits for the answer; it returns `true` for OK. Removing can't be undone, so it asks.

When a filter is on and a book moves on to another status, it leaves the list; the toast says where it went.

### main

```rust
fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let mut app = App { books: load(), shown: Vec::new() };
    app.show(&ui);
    ui.connect(app);
    ui.run()
}
```

`show` fills the list before the window opens. `connect` hands the app to the window: from then on, the window calls its methods.

![The code](../img/walkthroughs/reading-list/10-code.png)

## 11. Run it

Press **Run**. Add a book or two (type a title, press <kbd>Enter</kbd>). Select one and press **Move on** twice, then pick **Finished** in **Show**. Close the app and run it again: the list is as you left it.

The finished example also puts three books in the list on its very first run, so there's something to look at: see `main` in `walkthroughs/reading-list/src/main.rs`.

## 12. Tests

```rust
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
        let books = vec![Book { title: "Piranesi".into(), author: "Susanna Clarke".into(), status: Status::Reading }];
        let text = serde_json::to_string(&books).unwrap();
        let back: Vec<Book> = serde_json::from_str(&text).unwrap();
        assert_eq!(back, books);
    }
}
```

Press **Test**.

## Where to go from here

- Show each book's status as a coloured badge: replace the StandardListView with a **ListView** and a component of your own for the row (see [Components](../guide/components.md)).
- Keep the list in SQLite instead of JSON, with [`data::Database`](../api/data.md): worth it once there are hundreds of books, or several kinds of thing to keep.
- Next walkthrough: [3D Shape Studio](viewer.md), the 3D viewer.
