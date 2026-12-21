//! Notes Vault: a folder of Markdown notes, searched as you type, linked with
//! `[[double brackets]]` (and showing what links back), tagged with #tags, read as
//! formatted text or edited as plain text, side by side. Notes changed by other apps or
//! other devices show up in a couple of seconds.
//!
//! A PeroxIDE showcase sample. The window (`ui/main_window.slint`) and its parts
//! (`ui/parts/`) were made in PeroxIDE's form designer; each `callback` the window
//! declares is a method of `MainWindowHandlers` below. `BUILDING.md` tells how.

mod md;
mod sample;
mod vault;

perox_ui::include_ui!();

use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Instant, SystemTime};

use chrono::Local;
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, ModelRc, SharedString, StyledText, VecModel};

use vault::{Note, Vault};

const PAGES: [&str; 3] = ["notes", "tags", "settings"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    vault: Option<PathBuf>,
    font: i32,
    mode: i32,
    last: String,
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn styled(markdown: &str) -> StyledText {
    StyledText::from_markdown(markdown).unwrap_or_else(|_| StyledText::from_plain_text(markdown))
}

/// `today`, `yesterday`, `Mon`, `Dec 3`, `Dec 3, 2025`.
fn when(t: SystemTime) -> String {
    let d: chrono::DateTime<Local> = t.into();
    let days = (Local::now().date_naive() - d.date_naive()).num_days();
    match days {
        0 => d.format("%-H:%M").to_string(),
        1 => "yesterday".into(),
        2..=6 => d.format("%a").to_string(),
        _ if d.date_naive().format("%Y").to_string() == Local::now().format("%Y").to_string() => {
            d.format("%b %-d").to_string()
        }
        _ => d.format("%b %-d, %Y").to_string(),
    }
}

/// A note's first line of text, after its title.
fn first_line(n: &Note) -> String {
    let plain = md::plain(&n.text);
    let rest = plain.strip_prefix(&n.title).unwrap_or(&plain).trim();
    rest.chars().take(160).collect()
}

struct App {
    vault: Vault,
    settings: Settings,
    settings_path: PathBuf,
    default_dir: PathBuf,
    index_file: PathBuf,
    /// The UI's numbers for notes: index + 1 (never reused while the app runs).
    ids: Vec<String>,
    /// The open note, and its file's state when last read or written.
    open: Option<String>,
    disk: Option<(SystemTime, u64)>,
    armed: Option<Instant>,
}

impl App {
    fn toast(&self, ui: &MainWindow, msg: impl Into<String>) {
        ui.set_toast("".into());
        ui.set_toast(msg.into().into());
    }

    fn id_of(&mut self, path: &str) -> i32 {
        match self.ids.iter().position(|p| p == path) {
            Some(i) => i as i32 + 1,
            None => {
                self.ids.push(path.to_owned());
                self.ids.len() as i32
            }
        }
    }

    fn path_of(&self, id: i32) -> Option<String> {
        usize::try_from(id - 1)
            .ok()
            .and_then(|i| self.ids.get(i))
            .cloned()
    }

    fn save_settings(&self) {
        let _ = vault::write_atomic(
            &self.settings_path,
            &serde_json::to_string_pretty(&self.settings).unwrap_or_default(),
        );
    }

    fn note_item(&mut self, n: &Note, detail: String) -> NoteItem {
        let mut meta = vec![when(n.modified)];
        if !n.folder.is_empty() {
            meta.insert(0, n.folder.clone());
        }
        let tags: Vec<String> = n.tags.iter().take(3).map(|t| format!("#{t}")).collect();
        if !tags.is_empty() {
            meta.push(tags.join(" "));
        }
        NoteItem {
            id: self.id_of(&n.path),
            title: n.title.clone().into(),
            detail: styled(&detail),
            meta: meta.join(" · ").into(),
            selected: self.open.as_deref() == Some(n.path.as_str()),
        }
    }

    // ---- what's shown ----

    fn refresh(&mut self, ui: &MainWindow) {
        self.list(ui);
        self.show_note(ui);
        let tags: Vec<SharedString> = self
            .vault
            .tags()
            .into_iter()
            .map(|(t, n)| format!("#{t}  {n}").into())
            .collect();
        ui.set_tags(model(tags));
        self.settings_page(ui);
    }

    fn list(&mut self, ui: &MainWindow) {
        let folders = self.vault.folders();
        let mut names: Vec<SharedString> = vec!["All notes".into()];
        names.extend(folders.iter().map(|f| SharedString::from(f.as_str())));
        let current = usize::try_from(ui.get_folder() - 1)
            .ok()
            .and_then(|i| folders.get(i))
            .cloned();
        ui.set_folders(model(names));
        if current.is_none() && ui.get_folder() != 0 {
            ui.set_folder(0);
        }
        let in_folder = |n: &Note| {
            current
                .as_ref()
                .is_none_or(|f| n.folder == *f || n.folder.starts_with(&format!("{f}/")))
        };
        // `#tag` words filter by tag; the rest search the text.
        let query = ui.get_search().to_string();
        let tag_words: Vec<String> = query
            .split_whitespace()
            .filter(|w| w.starts_with('#') && w.len() > 1)
            .map(|w| w[1..].to_lowercase())
            .collect();
        let text: String = query
            .split_whitespace()
            .filter(|w| !w.starts_with('#'))
            .collect::<Vec<_>>()
            .join(" ");
        let has_tags = |n: &Note| tag_words.iter().all(|t| n.tags.contains(t));
        let rows: Vec<(Note, String)> = if text.trim().is_empty() {
            let mut v: Vec<&Note> = self
                .vault
                .notes
                .values()
                .filter(|n| in_folder(n) && has_tags(n))
                .collect();
            if ui.get_sort() == 1 {
                v.sort_by_key(|n| n.title.to_lowercase());
            } else {
                v.sort_by_key(|n| std::cmp::Reverse(n.modified));
            }
            v.into_iter()
                .map(|n| (n.clone(), md::escape(&first_line(n))))
                .collect()
        } else {
            self.vault
                .search(&text)
                .into_iter()
                .filter_map(|(p, snip)| {
                    let n = self.vault.notes.get(&p)?;
                    (in_folder(n) && has_tags(n)).then(|| {
                        let s = md::escape(&snip).replace(['\u{1}', '\u{2}'], "**");
                        (n.clone(), s)
                    })
                })
                .collect()
        };
        let total = self.vault.notes.len();
        ui.set_list_note(
            if query.trim().is_empty() && current.is_none() {
                format!("{total} note{}", if total == 1 { "" } else { "s" })
            } else {
                format!("{} of {total}", rows.len())
            }
            .into(),
        );
        let items: Vec<NoteItem> = rows
            .iter()
            .map(|(n, d)| self.note_item(n, d.clone()))
            .collect();
        ui.set_notes(model(items));
    }

    /// The open note: its name, how it reads, what links to it and what it links to that
    /// isn't written yet. The text is set only when `with_text` (not while it's typed).
    fn show_note(&mut self, ui: &MainWindow) {
        let Some(n) = self
            .open
            .as_ref()
            .and_then(|p| self.vault.notes.get(p))
            .cloned()
        else {
            ui.set_has_note(false);
            return;
        };
        ui.set_has_note(true);
        ui.set_note_where(n.path.clone().into());
        if !ui.get_dirty() {
            ui.set_note_status(format!("Saved · {} words", md::words(&n.text)).into());
        }
        self.preview(ui, &n.text);
        let back: Vec<Note> = self.vault.backlinks(&n).into_iter().cloned().collect();
        let items: Vec<NoteItem> = back
            .iter()
            .map(|b| {
                // The line that mentions this note.
                let line = b
                    .text
                    .lines()
                    .find(|l| {
                        l.to_lowercase()
                            .contains(&format!("[[{}", n.name.to_lowercase()))
                    })
                    .map(md::plain)
                    .unwrap_or_else(|| first_line(b));
                self.note_item(b, md::escape(&line))
            })
            .collect();
        ui.set_backlinks(model(items));
        let missing: Vec<SharedString> = n
            .links
            .iter()
            .filter(|l| self.vault.resolve(l).is_none())
            .map(|l| SharedString::from(l.as_str()))
            .collect();
        ui.set_missing(model(missing));
    }

    fn preview(&self, ui: &MainWindow, text: &str) {
        let blocks: Vec<Block> = md::blocks(text)
            .into_iter()
            .map(|b| {
                let inline = md::inline(&b.text);
                let text = match b.kind {
                    md::Kind::H1 | md::Kind::H2 | md::Kind::H3 => {
                        styled(&format!("**{}**", inline.trim()))
                    }
                    md::Kind::Task if b.done && !inline.trim().is_empty() => {
                        styled(&format!("~~{}~~", inline.trim()))
                    }
                    md::Kind::Code | md::Kind::Rule => StyledText::default(),
                    _ => styled(&inline),
                };
                Block {
                    kind: b.kind as i32,
                    text,
                    code: if b.kind == md::Kind::Code {
                        b.text.clone()
                    } else {
                        String::new()
                    }
                    .into(),
                    done: b.done,
                    line: b.line as i32,
                    depth: b.depth as i32,
                    mark: b.mark.into(),
                }
            })
            .collect();
        ui.set_blocks(model(blocks));
    }

    fn settings_page(&self, ui: &MainWindow) {
        let dir = self.vault.dir.display().to_string();
        let home = std::env::var("HOME").unwrap_or_default();
        ui.set_vault_dir(
            if !home.is_empty() && dir.starts_with(&home) {
                format!("~{}", &dir[home.len()..])
            } else {
                dir
            }
            .into(),
        );
        ui.set_vault_name(
            self.vault
                .dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
                .into(),
        );
        let n = self.vault.notes.len();
        ui.set_vault_note(
            format!(
                "{n} notes · {} folders · {} tags",
                self.vault.folders().len(),
                self.vault.tags().len()
            )
            .into(),
        );
        let t = self.vault.trash_count();
        ui.set_trash_note(match t {
            0 => "The trash is empty.".into(),
            1 => "1 note in the trash (the vault's .trash folder).".into(),
            n => format!("{n} notes in the trash (the vault's .trash folder).").into(),
        });
    }

    // ---- opening and saving ----

    fn open_note(&mut self, ui: &MainWindow, path: &str) {
        self.save_now(ui);
        let Some(n) = self.vault.notes.get(path).cloned() else {
            return;
        };
        self.open = Some(n.path.clone());
        self.disk = Some((n.modified, n.size));
        self.settings.last = n.path.clone();
        self.save_settings();
        ui.set_dirty(false);
        ui.set_conflict(false);
        ui.set_note_name(n.name.clone().into());
        ui.set_note_text(n.text.clone().into());
        ui.set_note_open(true);
        self.refresh(ui);
    }

    /// Writes the open note if it has changes.
    fn save_now(&mut self, ui: &MainWindow) {
        if !ui.get_dirty() || ui.get_conflict() {
            return;
        }
        let Some(path) = self.open.clone() else {
            return;
        };
        let text = ui.get_note_text().to_string();
        match self.vault.save(&path, &text) {
            Ok(n) => {
                self.disk = Some((n.modified, n.size));
                ui.set_dirty(false);
                ui.set_note_status(format!("Saved · {} words", md::words(&text)).into());
            }
            Err(e) => self.toast(ui, format!("Couldn't save: {e}")),
        }
    }

    fn create(&mut self, ui: &MainWindow, folder: &str, title: &str, text: &str) {
        match self.vault.create(folder, title, text) {
            Ok(n) => {
                ui.set_page(0);
                self.open_note(ui, &n.path);
            }
            Err(e) => self.toast(ui, format!("Couldn't make the note: {e}")),
        }
    }

    fn current_folder(&self, ui: &MainWindow) -> String {
        usize::try_from(ui.get_folder() - 1)
            .ok()
            .and_then(|i| self.vault.folders().get(i).cloned())
            .unwrap_or_default()
    }

    fn switch_vault(&mut self, ui: &MainWindow, dir: PathBuf, custom: bool) {
        self.save_now(ui);
        match Vault::open(&dir, &self.index_file) {
            Ok(v) => {
                self.vault = v;
                self.settings.vault = custom.then_some(dir);
                self.open = None;
                self.save_settings();
                ui.set_folder(0);
                ui.set_search("".into());
                self.toast(ui, format!("{} notes", self.vault.notes.len()));
            }
            Err(e) => self.toast(ui, format!("Couldn't open that folder: {e}")),
        }
        self.refresh(ui);
    }
}

impl MainWindowHandlers for App {
    fn page_changed(&mut self, ui: &MainWindow, _index: i32) {
        self.save_now(ui);
        self.refresh(ui);
    }

    fn search_changed(&mut self, ui: &MainWindow) {
        self.list(ui);
    }

    fn folder_changed(&mut self, ui: &MainWindow) {
        self.list(ui);
    }

    fn sort_changed(&mut self, ui: &MainWindow, _index: i32) {
        self.list(ui);
    }

    fn note_clicked(&mut self, ui: &MainWindow, id: i32) {
        if let Some(p) = self.path_of(id) {
            self.open_note(ui, &p);
        }
    }

    fn new_note(&mut self, ui: &MainWindow) {
        let folder = self.current_folder(ui);
        self.create(ui, &folder, "Untitled", "# Untitled\n\n");
        ui.set_mode(0);
    }

    fn daily_note(&mut self, ui: &MainWindow) {
        let (path, text) = sample::daily(Local::now().date_naive());
        if self.vault.notes.contains_key(&path) {
            ui.set_page(0);
            self.open_note(ui, &path);
            return;
        }
        match self.vault.save(&path, &text) {
            Ok(_) => {
                ui.set_page(0);
                self.open_note(ui, &path);
                ui.set_mode(0);
            }
            Err(e) => self.toast(ui, format!("Couldn't write today's note: {e}")),
        }
    }

    fn delete_note(&mut self, ui: &MainWindow) {
        let Some(path) = self.open.clone() else {
            return;
        };
        ui.set_dirty(false);
        match self.vault.trash(&path) {
            Ok(()) => {
                self.open = None;
                ui.set_note_open(false);
                self.toast(ui, "Moved to the trash");
            }
            Err(e) => self.toast(ui, format!("Couldn't move it to the trash: {e}")),
        }
        self.refresh(ui);
    }

    fn rename_note(&mut self, ui: &MainWindow) {
        self.save_now(ui);
        let Some(path) = self.open.clone() else {
            return;
        };
        let title = ui.get_note_name().trim().to_owned();
        if title.is_empty() {
            return;
        }
        match self.vault.rename(&path, &title) {
            Ok((new, links)) => {
                if let Some(i) = self.ids.iter().position(|p| p == &path) {
                    self.ids[i] = new.clone();
                }
                self.open = Some(new.clone());
                if let Some(n) = self.vault.notes.get(&new) {
                    self.disk = Some((n.modified, n.size));
                    ui.set_note_name(n.name.clone().into());
                }
                if links > 0 {
                    self.toast(
                        ui,
                        format!(
                            "Renamed, and the links in {links} other note{} with it",
                            if links == 1 { "" } else { "s" }
                        ),
                    );
                }
            }
            Err(e) => self.toast(ui, format!("Couldn't rename it: {e}")),
        }
        self.refresh(ui);
    }

    fn text_edited(&mut self, ui: &MainWindow) {
        ui.set_dirty(true);
    }

    fn autosave(&mut self, ui: &MainWindow) {
        if ui.get_conflict() {
            return;
        }
        let text = ui.get_note_text().to_string();
        ui.set_note_status(format!("Saving… · {} words", md::words(&text)).into());
        self.save_now(ui);
        // How it reads, and the list (a title may have changed).
        self.preview(ui, &text);
        self.list(ui);
    }

    fn mode_changed(&mut self, ui: &MainWindow, index: i32) {
        self.save_now(ui);
        self.settings.mode = index;
        self.save_settings();
        self.show_note(ui);
    }

    fn open_link(&mut self, ui: &MainWindow, target: SharedString) {
        if let Some(name) = target.strip_prefix("note:") {
            let name = md::decode(name);
            match self.vault.resolve(&name).map(|n| n.path.clone()) {
                Some(p) => self.open_note(ui, &p),
                None => self.create_missing(ui, name.into()),
            }
        } else if let Err(e) = perox_ui::system::open(target.as_str()) {
            self.toast(ui, format!("Couldn't open the link: {e}"));
        }
    }

    fn toggle_task(&mut self, ui: &MainWindow, line: i32) {
        let text = ui.get_note_text().to_string();
        if let Some(t) = md::toggle_task(&text, line.max(0) as usize) {
            ui.set_note_text(t.into());
            ui.set_dirty(true);
            self.autosave(ui);
        }
    }

    fn create_missing(&mut self, ui: &MainWindow, name: SharedString) {
        let name = name.to_string();
        let (folder, title) = match name.rsplit_once('/') {
            Some((f, t)) => (f.to_owned(), t.to_owned()),
            None => (String::new(), name.clone()),
        };
        let back = self
            .open
            .as_ref()
            .and_then(|p| self.vault.notes.get(p))
            .map(|n| n.name.clone());
        let text = match back {
            Some(b) => format!("# {title}\n\nFrom [[{b}]].\n\n"),
            None => format!("# {title}\n\n"),
        };
        self.create(ui, &folder, &title, &text);
        ui.set_mode(0);
    }

    fn keep_mine(&mut self, ui: &MainWindow) {
        ui.set_conflict(false);
        ui.set_dirty(true);
        self.save_now(ui);
        self.toast(ui, "Kept your version");
        self.refresh(ui);
    }

    fn use_theirs(&mut self, ui: &MainWindow) {
        ui.set_conflict(false);
        ui.set_dirty(false);
        if let Some(p) = self.open.clone() {
            self.open_note(ui, &p);
        }
    }

    fn tag_clicked(&mut self, ui: &MainWindow, tag: SharedString) {
        let t = tag.split_whitespace().next().unwrap_or("").to_owned();
        ui.set_search(t.into());
        ui.set_folder(0);
        ui.set_page(0);
        ui.set_note_open(false);
        self.refresh(ui);
    }

    fn reveal_note(&mut self, ui: &MainWindow) {
        if let Some(p) = &self.open
            && let Err(e) = perox_ui::system::reveal(&self.vault.full_path(p))
        {
            self.toast(ui, format!("Couldn't show it: {e}"));
        }
    }

    fn choose_vault(&mut self, ui: &MainWindow) {
        if let Some(dir) = perox_ui::files::folder(ui, "Use which folder of notes?") {
            self.switch_vault(ui, dir, true);
        }
    }

    fn default_vault(&mut self, ui: &MainWindow) {
        let d = self.default_dir.clone();
        self.switch_vault(ui, d, false);
    }

    fn open_vault(&mut self, ui: &MainWindow) {
        if let Err(e) = perox_ui::system::open(&self.vault.dir) {
            self.toast(ui, format!("Couldn't open the folder: {e}"));
        }
    }

    fn reindex(&mut self, ui: &MainWindow) {
        let d = self.vault.dir.clone();
        let custom = self.settings.vault.is_some();
        let open = self.open.clone();
        self.switch_vault(ui, d, custom);
        if let Some(p) = open {
            self.open_note(ui, &p);
        }
    }

    fn load_sample(&mut self, ui: &MainWindow) {
        let today = Local::now().date_naive();
        let mut n = 0;
        for (path, text) in sample::NOTES {
            let path = path.replace("{today}", &today.format("%Y-%m-%d").to_string());
            if self.vault.full_path(&path).exists() {
                continue;
            }
            let text = text
                .replace("{today}", &today.format("%Y-%m-%d").to_string())
                .replace("{title}", &today.format("%A, %B %-d").to_string());
            if self.vault.save(&path, &text).is_ok() {
                n += 1;
            }
        }
        self.toast(
            ui,
            if n == 0 {
                "The sample notes are here already".to_owned()
            } else {
                format!("Added {n} sample notes")
            },
        );
        self.refresh(ui);
    }

    fn empty_trash(&mut self, ui: &MainWindow) {
        if !ui.get_delete_armed() {
            ui.set_delete_armed(true);
            self.armed = Some(Instant::now());
            return;
        }
        ui.set_delete_armed(false);
        if self.armed.is_none_or(|t| t.elapsed().as_secs() > 10) {
            return;
        }
        match self.vault.empty_trash() {
            Ok(()) => self.toast(ui, "The trash is empty"),
            Err(e) => self.toast(ui, format!("Couldn't empty it: {e}")),
        }
        self.settings_page(ui);
    }

    fn font_changed(&mut self, ui: &MainWindow) {
        self.settings.font = ui.get_font_size();
        self.save_settings();
    }

    fn poll(&mut self, ui: &MainWindow) {
        let ch = self.vault.rescan();
        if !ch.any() {
            return;
        }
        if let Some(p) = self.open.clone() {
            if ch.removed.contains(&p) {
                // Deleted or renamed elsewhere.
                self.open = None;
                ui.set_dirty(false);
                ui.set_note_open(false);
                self.toast(ui, "The open note was moved or deleted outside the app");
            } else if let Some(n) = self.vault.notes.get(&p).cloned()
                && self.disk != Some((n.modified, n.size))
            {
                self.disk = Some((n.modified, n.size));
                if ui.get_dirty() {
                    ui.set_conflict(true);
                } else if n.text != ui.get_note_text().as_str() {
                    ui.set_note_text(n.text.clone().into());
                    self.toast(ui, "Updated: it changed in another app");
                }
            }
        }
        self.refresh(ui);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = perox_ui::data_dir("Notes Vault");
    let settings_path = data.join("settings.json");
    let first_run = !settings_path.exists();
    let mut settings: Settings = std::fs::read_to_string(&settings_path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if settings.font == 0 {
        settings.font = 15;
        settings.mode = 1;
    }
    let default_dir = data.join("Vault");
    let dir = settings
        .vault
        .clone()
        .filter(|d| d.is_dir())
        .unwrap_or_else(|| default_dir.clone());
    let index_file = data.join("search-index.db");
    let vault = Vault::open(&dir, &index_file)?;
    let ui = MainWindow::new()?;
    ui.set_font_size(settings.font);
    ui.set_mode(settings.mode);
    let last = settings.last.clone();
    let mut app = App {
        vault,
        settings,
        settings_path,
        default_dir,
        index_file,
        ids: Vec::new(),
        open: None,
        disk: None,
        armed: None,
    };
    if first_run {
        app.load_sample(&ui);
        app.save_settings();
    }
    let start = if app.vault.notes.contains_key(&last) {
        last
    } else {
        "Welcome.md".to_owned()
    };
    if app.vault.notes.contains_key(&start) {
        app.open_note(&ui, &start);
    }
    ui.set_note_open(false);
    // `--page tags` opens on a page, `--note "Reading list"` on a note.
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    if let Some(name) = arg("--page")
        && let Some(p) = PAGES.iter().position(|p| p.eq_ignore_ascii_case(&name))
    {
        ui.set_page(p as i32);
    }
    if let Some(name) = arg("--note")
        && let Some(p) = app.vault.resolve(&name).map(|n| n.path.clone())
    {
        app.open_note(&ui, &p);
    }
    app.refresh(&ui);
    if first_run {
        app.toast(
            &ui,
            "Welcome! These are sample notes, in a folder of Markdown files.",
        );
    }
    ui.connect(app);
    ui.run()?;
    Ok(())
}
