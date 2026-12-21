//! Team Kanban: boards of columns and cards, dragged from column to column, with
//! people, labels, due dates and checklists. Each board is a file; keep them in a folder
//! a sync service shares and a team works on the same boards, offline too: changes merge
//! card by card.
//!
//! A PeroxIDE showcase sample. The window (`ui/main_window.slint`) and its parts
//! (`ui/parts/`) were made in PeroxIDE's form designer; each `callback` the window
//! declares is a method of `MainWindowHandlers` below. `BUILDING.md` tells how.

mod board;
mod sample;
mod store;

perox_ui::include_ui!();

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use chrono::{Local, NaiveDate};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use board::{Board, COLORS, Check, NamedItem, Stamp, new_board, new_id, now};
use store::{Settings, Store};

const PAGES: [&str; 4] = ["boards", "board", "work", "settings"];

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn color(hex: &str) -> slint::Color {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x94a3b8);
    slint::Color::from_argb_encoded(0xff00_0000 | v)
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn strings(v: impl IntoIterator<Item = String>) -> ModelRc<SharedString> {
    model(v.into_iter().map(SharedString::from).collect())
}

fn initials(name: &str) -> String {
    let out: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .collect();
    if out.is_empty() {
        "?".into()
    } else {
        out.to_uppercase()
    }
}

fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

/// `Today`, `Tomorrow`, `Fri`, `Dec 12`, and its colour: red when late, amber when close.
fn due(text: &str, done: bool) -> (String, slint::Color) {
    let Some(d) = parse_date(text) else {
        return (String::new(), color("#64748b"));
    };
    let t = today();
    let days = (d - t).num_days();
    let label = match days {
        0 => "Today".to_owned(),
        1 => "Tomorrow".to_owned(),
        -1 => "Yesterday".to_owned(),
        2..=6 => d.format("%a").to_string(),
        _ => d.format("%b %-d").to_string(),
    };
    let tint = if done {
        "#64748b"
    } else if days < 0 {
        "#dc2626"
    } else if days <= 2 {
        "#d97706"
    } else {
        "#64748b"
    };
    (label, color(tint))
}

/// `just now`, `5 min ago`, `2 h ago`, `yesterday`, `Dec 3`.
fn ago(ms: i64) -> String {
    let secs = (now() - ms) / 1000;
    match secs {
        s if s < 60 => "just now".into(),
        s if s < 3600 => format!("{} min ago", s / 60),
        s if s < 86_400 => format!("{} h ago", s / 3600),
        s if s < 2 * 86_400 => "yesterday".into(),
        _ => chrono::DateTime::from_timestamp_millis(ms)
            .map(|d| d.with_timezone(&Local).format("%b %-d").to_string())
            .unwrap_or_default(),
    }
}

/// What the card panel is editing.
#[derive(Debug, Clone, PartialEq)]
enum Editing {
    Card(String),
    /// A new card, for this column.
    New(String),
}

struct App {
    store: Store,
    settings: Settings,
    settings_path: PathBuf,
    local_dir: PathBuf,
    /// The board on the Board page.
    current: Option<String>,
    /// The UI's numbers for ids: index + 1.
    board_ids: Vec<String>,
    col_ids: Vec<String>,
    card_ids: Vec<String>,
    member_ids: Vec<String>,
    label_ids: Vec<String>,
    /// The card panel: what it's editing, its labels and checklist until saved.
    editing: Option<Editing>,
    tags: Vec<String>,
    checks: Vec<Check>,
    /// The column the sheet is editing.
    column: Option<String>,
    filter: i32,
    armed: Option<(String, Instant)>,
    last_sync: Option<Instant>,
}

impl App {
    fn toast(&self, ui: &MainWindow, msg: impl Into<String>) {
        ui.set_toast("".into());
        ui.set_toast(msg.into().into());
    }

    fn device(&self) -> String {
        self.settings.device.clone()
    }

    fn board(&self) -> Option<&Board> {
        self.current.as_deref().and_then(|id| self.store.get(id))
    }

    /// Changes the current board with `f` and saves it.
    fn change(&mut self, ui: &MainWindow, f: impl FnOnce(&mut Board, &str)) {
        let Some(mut b) = self.board().cloned() else {
            return;
        };
        let device = self.device();
        f(&mut b, &device);
        if let Err(e) = self.store.save(&b) {
            self.toast(ui, format!("Couldn't save the board: {e}"));
        }
        self.refresh(ui);
    }

    fn confirm(&mut self, what: &str) -> bool {
        if let Some((w, at)) = &self.armed
            && w == what
            && at.elapsed().as_secs() < 5
        {
            self.armed = None;
            return true;
        }
        self.armed = Some((what.to_owned(), Instant::now()));
        false
    }

    /// Me, as a member of `b`: the member with my name.
    fn me_on(&self, b: &Board) -> Option<String> {
        let name = self.settings.name.trim().to_lowercase();
        b.members()
            .iter()
            .find(|m| !name.is_empty() && m.name.trim().to_lowercase() == name)
            .map(|m| m.id.clone())
    }

    // ---- what's shown ----

    fn refresh(&mut self, ui: &MainWindow) {
        ui.set_user_name(if self.settings.name.is_empty() {
            "Set your name in Settings".into()
        } else {
            self.settings.name.clone().into()
        });
        self.boards_page(ui);
        self.board_page(ui);
        self.work_page(ui);
        self.settings_page(ui);
    }

    fn boards_page(&mut self, ui: &MainWindow) {
        self.board_ids = self
            .store
            .boards
            .iter()
            .map(|b| b.board.id.clone())
            .collect();
        let items: Vec<BoardItem> = self
            .store
            .boards
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let b = &l.board;
                let people: Vec<SharedString> = b
                    .members()
                    .iter()
                    .take(5)
                    .map(|m| initials(&m.name).into())
                    .collect();
                BoardItem {
                    id: i as i32 + 1,
                    name: b.name.clone().into(),
                    color: color(&b.color),
                    detail: format!("{} cards · {} columns", b.live_cards(), b.columns().len())
                        .into(),
                    updated: format!("Changed {}", ago(b.last_change())).into(),
                    people: model(people),
                }
            })
            .collect();
        let n = items.len();
        ui.set_boards(model(items));
        let place = if self.settings.folder.is_some() {
            "in your synced folder"
        } else {
            "on this device"
        };
        ui.set_boards_note(
            match n {
                0 => format!("No boards yet, {place}"),
                1 => format!("1 board, {place}"),
                n => format!("{n} boards, {place}"),
            }
            .into(),
        );
    }

    fn board_page(&mut self, ui: &MainWindow) {
        let Some(b) = self.board().cloned() else {
            ui.set_has_board(false);
            ui.set_columns(model(Vec::new()));
            return;
        };
        ui.set_has_board(true);
        ui.set_board_name(b.name.clone().into());
        ui.set_board_color(color(&b.color));
        let members = b.members();
        ui.set_board_people(strings(members.iter().take(6).map(|m| initials(&m.name))));
        ui.set_board_note(
            format!(
                "{} cards · {} {}",
                b.live_cards(),
                members.len(),
                if members.len() == 1 {
                    "person"
                } else {
                    "people"
                }
            )
            .into(),
        );
        let search = ui.get_search().trim().to_lowercase();
        let me = self.me_on(&b);
        let done_col = b.done_column();
        let t = today();
        self.col_ids = b.columns().iter().map(|c| c.id.clone()).collect();
        self.card_ids = b.cards.iter().map(|c| c.id.clone()).collect();
        let mut cols = Vec::new();
        for col in b.columns() {
            let done = Some(&col.id) == done_col.as_ref();
            let all = b.cards_in(&col.id);
            let shown: Vec<CardData> = all
                .iter()
                .filter(|c| {
                    let hit = search.is_empty()
                        || c.title.to_lowercase().contains(&search)
                        || c.notes.to_lowercase().contains(&search)
                        || c.labels.iter().any(|l| {
                            b.labels
                                .iter()
                                .any(|x| &x.id == l && x.name.to_lowercase().contains(&search))
                        });
                    let filt = match self.filter {
                        1 => me.as_ref().is_some_and(|m| &c.person == m),
                        2 => !done && parse_date(&c.due).is_some_and(|d| (d - t).num_days() <= 3),
                        _ => true,
                    };
                    hit && filt
                })
                .map(|c| {
                    let (label, tint) = due(&c.due, done);
                    let person = b.members.iter().find(|m| m.id == c.person && !m.deleted);
                    let n_done = c.checks.iter().filter(|x| x.done).count();
                    CardData {
                        id: self
                            .card_ids
                            .iter()
                            .position(|x| x == &c.id)
                            .map_or(0, |i| i as i32 + 1),
                        title: c.title.clone().into(),
                        tags: model(
                            c.labels
                                .iter()
                                .filter_map(|l| b.labels.iter().find(|x| &x.id == l && !x.deleted))
                                .map(|x| Tag {
                                    name: x.name.clone().into(),
                                    color: color(&x.color),
                                })
                                .collect(),
                        ),
                        due: label.into(),
                        due_tint: tint,
                        checklist: if c.checks.is_empty() {
                            String::new()
                        } else {
                            format!("{n_done}/{}", c.checks.len())
                        }
                        .into(),
                        done,
                        has_notes: !c.notes.trim().is_empty(),
                        initials: person.map(|p| initials(&p.name)).unwrap_or_default().into(),
                        person: person.map_or(color("#94a3b8"), |p| color(&p.color)),
                    }
                })
                .collect();
            let count = if col.wip > 0 {
                format!("{} / {}", all.len(), col.wip)
            } else {
                all.len().to_string()
            };
            cols.push(Column {
                id: self
                    .col_ids
                    .iter()
                    .position(|x| x == &col.id)
                    .map_or(0, |i| i as i32 + 1),
                name: col.name.clone().into(),
                count: count.into(),
                over: col.wip > 0 && all.len() > col.wip as usize,
                cards: model(shown),
            });
        }
        ui.set_columns(model(cols));
        if ui.get_board_column() as usize >= self.col_ids.len() {
            ui.set_board_column(0);
        }
        ui.set_column_names(strings(b.columns().iter().map(|c| c.name.clone())));
        self.member_ids = members.iter().map(|m| m.id.clone()).collect();
        ui.set_people_names(strings(
            std::iter::once("Nobody".to_owned()).chain(members.iter().map(|m| m.name.clone())),
        ));
        let labels = b.labels();
        self.label_ids = labels.iter().map(|l| l.id.clone()).collect();
        ui.set_members(model(
            members
                .iter()
                .enumerate()
                .map(|(i, m)| Named {
                    id: i as i32 + 1,
                    name: m.name.clone().into(),
                    color: color(&m.color),
                })
                .collect(),
        ));
        ui.set_labels(model(
            labels
                .iter()
                .enumerate()
                .map(|(i, m)| Named {
                    id: i as i32 + 1,
                    name: m.name.clone().into(),
                    color: color(&m.color),
                })
                .collect(),
        ));
    }

    fn work_page(&mut self, ui: &MainWindow) {
        let t = today();
        let mut groups: [(&str, Vec<(NaiveDate, Task)>); 5] = [
            ("OVERDUE", vec![]),
            ("TODAY", vec![]),
            ("THIS WEEK", vec![]),
            ("LATER", vec![]),
            ("NO DATE", vec![]),
        ];
        let mut n = 0;
        for (bi, l) in self.store.boards.iter().enumerate() {
            let b = &l.board;
            let Some(me) = self.me_on(b) else { continue };
            let done = b.done_column();
            for col in b.columns() {
                if Some(&col.id) == done.as_ref() {
                    continue;
                }
                for c in b.cards_in(&col.id) {
                    if c.person != me {
                        continue;
                    }
                    n += 1;
                    let date = parse_date(&c.due);
                    let (label, tint) = due(&c.due, false);
                    let card_index = b.cards.iter().position(|x| x.id == c.id).unwrap_or(0);
                    let task = Task {
                        board: bi as i32 + 1,
                        id: card_index as i32 + 1,
                        title: c.title.clone().into(),
                        r#where: format!("{} · {}", b.name, col.name).into(),
                        color: color(&b.color),
                        due: label.into(),
                        due_tint: tint,
                        header: false,
                    };
                    let g = match date.map(|d| (d - t).num_days()) {
                        Some(d) if d < 0 => 0,
                        Some(0) => 1,
                        Some(d) if d <= 7 => 2,
                        Some(_) => 3,
                        None => 4,
                    };
                    groups[g].1.push((date.unwrap_or(NaiveDate::MAX), task));
                }
            }
        }
        let mut rows = Vec::new();
        for (title, mut tasks) in groups {
            if tasks.is_empty() {
                continue;
            }
            tasks.sort_by_key(|(d, _)| *d);
            rows.push(Task {
                header: true,
                title: title.into(),
                ..Default::default()
            });
            rows.extend(tasks.into_iter().map(|(_, t)| t));
        }
        ui.set_tasks(model(rows));
        ui.set_tasks_note(
            if self.settings.name.trim().is_empty() {
                "Set your name in Settings to see the cards that are yours".to_owned()
            } else {
                match n {
                    0 => "Nothing's yours right now".to_owned(),
                    1 => "1 card is yours".to_owned(),
                    n => format!("{n} cards are yours"),
                }
            }
            .into(),
        );
    }

    fn settings_page(&mut self, ui: &MainWindow) {
        let dir = self.store.dir.display().to_string();
        let home = std::env::var("HOME").unwrap_or_default();
        let shown = if !home.is_empty() && dir.starts_with(&home) {
            format!("~{}", &dir[home.len()..])
        } else {
            dir
        };
        ui.set_sync_dir(shown.into());
        ui.set_syncing(self.settings.folder.is_some());
        ui.set_sync_note(
            if self.settings.folder.is_some() {
                match self.last_sync {
                    Some(t) if t.elapsed().as_secs() < 10 => {
                        "Shared: checked for changes just now.".to_owned()
                    }
                    _ => "Shared: changes are checked for every few seconds.".to_owned(),
                }
            } else {
                "On this device only. Choose a synced folder to share boards.".to_owned()
            }
            .into(),
        );
    }

    fn save_settings_file(&self, ui: &MainWindow) {
        if let Err(e) = self.settings.save(&self.settings_path) {
            self.toast(ui, format!("Couldn't save the settings: {e}"));
        }
    }

    // ---- the card panel ----

    fn open_card(&mut self, ui: &MainWindow, id: &str) {
        let Some(b) = self.board().cloned() else {
            return;
        };
        let Some(c) = b.card(id).cloned() else { return };
        self.editing = Some(Editing::Card(c.id.clone()));
        self.tags = c.labels.clone();
        self.checks = c.checks.clone();
        ui.set_k_existing(true);
        ui.set_k_title(c.title.clone().into());
        ui.set_k_notes(c.notes.clone().into());
        ui.set_k_due(c.due.clone().into());
        ui.set_k_column(
            self.col_ids
                .iter()
                .position(|x| x == &c.column)
                .unwrap_or(0) as i32,
        );
        ui.set_k_person(
            self.member_ids
                .iter()
                .position(|x| x == &c.person)
                .map_or(0, |i| i as i32 + 1),
        );
        let by = if c.created_by.is_empty() {
            String::new()
        } else {
            format!(" by {}", c.created_by)
        };
        ui.set_k_meta(
            format!(
                "Added{by} {} · changed {}",
                ago(c.created),
                ago(c.stamp.updated)
            )
            .into(),
        );
        ui.set_k_new_item("".into());
        self.show_panel_lists(ui);
        ui.set_panel(true);
    }

    fn show_panel_lists(&self, ui: &MainWindow) {
        let Some(b) = self.board() else { return };
        ui.set_k_tags(model(
            b.labels()
                .iter()
                .enumerate()
                .map(|(i, l)| Toggle {
                    id: i as i32 + 1,
                    name: l.name.clone().into(),
                    color: color(&l.color),
                    on: self.tags.contains(&l.id),
                })
                .collect(),
        ));
        ui.set_k_checks(model(
            self.checks
                .iter()
                .enumerate()
                .map(|(i, c)| CheckItem {
                    id: i as i32 + 1,
                    text: c.text.clone().into(),
                    done: c.done,
                })
                .collect(),
        ));
        let done = self.checks.iter().filter(|c| c.done).count();
        let n = self.checks.len();
        ui.set_k_progress(if n == 0 { 0.0 } else { done as f32 / n as f32 });
        ui.set_k_check_note(if n == 0 {
            "Nothing yet".into()
        } else {
            format!("{done} of {n} done").into()
        });
    }

    /// Saves the panel's card. False (with a message) when it can't be.
    fn store_card(&mut self, ui: &MainWindow) -> bool {
        let Some(editing) = self.editing.clone() else {
            return false;
        };
        let title = ui.get_k_title().trim().to_owned();
        if title.is_empty() {
            self.toast(ui, "A card needs a title.");
            return false;
        }
        let due = ui.get_k_due().trim().to_owned();
        if !due.is_empty() && parse_date(&due).is_none() {
            self.toast(ui, "Dates are written 2026-12-31.");
            return false;
        }
        let column = self.col_ids.get(ui.get_k_column() as usize).cloned();
        let person = usize::try_from(ui.get_k_person() - 1)
            .ok()
            .and_then(|i| self.member_ids.get(i).cloned())
            .unwrap_or_default();
        let notes = ui.get_k_notes().to_string();
        let (tags, checks, me) = (
            self.tags.clone(),
            self.checks.clone(),
            self.settings.name.clone(),
        );
        let mut new_id_ = None;
        self.change(ui, |b, device| {
            let id = match &editing {
                Editing::Card(id) => id.clone(),
                Editing::New(col) => {
                    let id = new_id(device);
                    let order = b.end_of(col);
                    b.cards.push(board::Card {
                        id: id.clone(),
                        column: col.clone(),
                        order,
                        created: now(),
                        created_by: me,
                        ..Default::default()
                    });
                    new_id_ = Some(id.clone());
                    id
                }
            };
            let target = column.unwrap_or_default();
            let moved = b
                .card(&id)
                .is_some_and(|c| !target.is_empty() && c.column != target);
            if moved {
                let end = b.cards_in(&target).len();
                b.move_card(&id, &target, end, device);
            }
            if let Some(c) = b.card_mut(&id) {
                c.title = title;
                c.notes = notes;
                c.due = due;
                c.person = person;
                c.labels = tags;
                c.checks = checks;
                c.stamp = Stamp::new(device);
            }
        });
        if let Some(id) = new_id_ {
            self.editing = Some(Editing::Card(id));
        }
        true
    }
}

impl MainWindowHandlers for App {
    fn page_changed(&mut self, ui: &MainWindow, _index: i32) {
        self.refresh(ui);
    }

    // ---- boards ----

    fn open_board(&mut self, ui: &MainWindow, id: i32) {
        let Some(bid) = usize::try_from(id - 1)
            .ok()
            .and_then(|i| self.board_ids.get(i))
            .cloned()
        else {
            return;
        };
        self.current = Some(bid.clone());
        self.settings.last_board = bid;
        self.save_settings_file(ui);
        ui.set_search("".into());
        ui.set_board_column(0);
        ui.set_page(1);
        self.refresh(ui);
    }

    fn new_board(&mut self, ui: &MainWindow) {
        ui.set_b_name("".into());
        ui.set_b_template(0);
        ui.set_b_color((self.store.boards.len() % COLORS.len()) as i32);
        ui.set_sheet_title("New board".into());
        ui.set_sheet_error("".into());
        ui.set_sheet("newboard".into());
    }

    fn board_settings(&mut self, ui: &MainWindow) {
        let Some(b) = self.board() else { return };
        ui.set_b_name(b.name.clone().into());
        ui.set_b_color(
            COLORS
                .iter()
                .position(|c| c.eq_ignore_ascii_case(&b.color))
                .unwrap_or(0) as i32,
        );
        ui.set_b_new_member("".into());
        ui.set_b_new_label("".into());
        ui.set_delete_armed(false);
        ui.set_sheet_title("Board settings".into());
        ui.set_sheet_error("".into());
        ui.set_sheet("board".into());
    }

    fn save_board(&mut self, ui: &MainWindow) {
        let name = ui.get_b_name().trim().to_owned();
        if name.is_empty() {
            ui.set_sheet_error("A board needs a name.".into());
            return;
        }
        let color_hex = COLORS
            .get(ui.get_b_color() as usize)
            .copied()
            .unwrap_or(COLORS[0]);
        if ui.get_sheet() == "newboard" {
            let b = new_board(
                &name,
                color_hex,
                ui.get_b_template() as usize,
                self.settings.name.trim(),
                &self.device(),
            );
            match self.store.save(&b) {
                Ok(b) => {
                    self.current = Some(b.id.clone());
                    ui.set_sheet("".into());
                    ui.set_page(1);
                    self.toast(ui, format!("Made {}", b.name));
                }
                Err(e) => ui.set_sheet_error(format!("Couldn't save it: {e}").into()),
            }
            self.refresh(ui);
            return;
        }
        ui.set_sheet("".into());
        self.change(ui, |b, device| {
            b.name = name;
            b.color = color_hex.to_owned();
            b.stamp = Stamp::new(device);
        });
    }

    fn delete_board(&mut self, ui: &MainWindow) {
        if !ui.get_delete_armed() {
            ui.set_delete_armed(true);
            return;
        }
        ui.set_delete_armed(false);
        let Some(id) = self.current.clone() else {
            return;
        };
        let name = self.board().map(|b| b.name.clone()).unwrap_or_default();
        match self.store.delete(&id) {
            Ok(()) => {
                self.current = self.store.boards.first().map(|b| b.board.id.clone());
                ui.set_sheet("".into());
                ui.set_page(0);
                self.toast(ui, format!("Deleted {name}"));
            }
            Err(e) => ui.set_sheet_error(format!("Couldn't delete it: {e}").into()),
        }
        self.refresh(ui);
    }

    fn add_member(&mut self, ui: &MainWindow) {
        let name = ui.get_b_new_member().trim().to_owned();
        if name.is_empty() {
            return;
        }
        ui.set_b_new_member("".into());
        self.change(ui, |b, device| {
            let c = COLORS[(b.members.len() + 1) % COLORS.len()];
            b.members.push(NamedItem {
                id: new_id(device),
                name,
                color: c.into(),
                stamp: Stamp::new(device),
                deleted: false,
            });
        });
    }

    fn remove_member(&mut self, ui: &MainWindow, id: i32) {
        let Some(mid) = usize::try_from(id - 1)
            .ok()
            .and_then(|i| self.member_ids.get(i))
            .cloned()
        else {
            return;
        };
        self.change(ui, |b, device| {
            if let Some(m) = b.members.iter_mut().find(|m| m.id == mid) {
                m.deleted = true;
                m.stamp = Stamp::new(device);
            }
        });
    }

    fn add_label(&mut self, ui: &MainWindow) {
        let name = ui.get_b_new_label().trim().to_owned();
        if name.is_empty() {
            return;
        }
        ui.set_b_new_label("".into());
        self.change(ui, |b, device| {
            let c = COLORS[(b.labels.len() + 4) % COLORS.len()];
            b.labels.push(NamedItem {
                id: new_id(device),
                name,
                color: c.into(),
                stamp: Stamp::new(device),
                deleted: false,
            });
        });
    }

    fn remove_label(&mut self, ui: &MainWindow, id: i32) {
        let Some(lid) = usize::try_from(id - 1)
            .ok()
            .and_then(|i| self.label_ids.get(i))
            .cloned()
        else {
            return;
        };
        self.change(ui, |b, device| {
            if let Some(m) = b.labels.iter_mut().find(|m| m.id == lid) {
                m.deleted = true;
                m.stamp = Stamp::new(device);
            }
        });
    }

    // ---- cards ----

    fn card_clicked(&mut self, ui: &MainWindow, id: i32) {
        if let Some(cid) = usize::try_from(id - 1)
            .ok()
            .and_then(|i| self.card_ids.get(i))
            .cloned()
        {
            self.open_card(ui, &cid);
        }
    }

    fn card_moved(&mut self, ui: &MainWindow, id: i32, column: i32, index: i32) {
        let Some(cid) = usize::try_from(id - 1)
            .ok()
            .and_then(|i| self.card_ids.get(i))
            .cloned()
        else {
            return;
        };
        let Some(col) = usize::try_from(column - 1)
            .ok()
            .and_then(|i| self.col_ids.get(i))
            .cloned()
        else {
            return;
        };
        // The index counts what's shown; with a search or filter on, the cards hidden
        // between keep their places relative to it.
        let Some(b) = self.board() else { return };
        let shown: Vec<String> = ui
            .get_columns()
            .iter()
            .find(|c| c.id == column)
            .map(|c| {
                c.cards
                    .iter()
                    .filter_map(|k| self.card_ids.get(k.id as usize - 1).cloned())
                    .collect()
            })
            .unwrap_or_default();
        let all: Vec<String> = b
            .cards_in(&col)
            .iter()
            .map(|c| c.id.clone())
            .filter(|x| x != &cid)
            .collect();
        let shown: Vec<&String> = shown.iter().filter(|x| **x != cid).collect();
        let index = index.max(0) as usize;
        let real = match shown.get(index) {
            Some(before) => all.iter().position(|x| &x == before).unwrap_or(all.len()),
            None => shown
                .last()
                .and_then(|l| all.iter().position(|x| &x == l))
                .map_or(all.len(), |p| p + 1),
        };
        self.change(ui, |b, device| b.move_card(&cid, &col, real, device));
    }

    fn add_card(&mut self, ui: &MainWindow, column: i32) {
        let Some(col) = usize::try_from(column - 1)
            .ok()
            .and_then(|i| self.col_ids.get(i))
            .cloned()
        else {
            return;
        };
        self.editing = Some(Editing::New(col.clone()));
        self.tags.clear();
        self.checks.clear();
        ui.set_k_existing(false);
        ui.set_k_title("".into());
        ui.set_k_notes("".into());
        ui.set_k_due("".into());
        ui.set_k_column(self.col_ids.iter().position(|x| x == &col).unwrap_or(0) as i32);
        ui.set_k_person(0);
        ui.set_k_meta("".into());
        ui.set_k_new_item("".into());
        self.show_panel_lists(ui);
        ui.set_panel(true);
    }

    fn save_card(&mut self, ui: &MainWindow) {
        if self.store_card(ui) {
            ui.set_panel(false);
            self.editing = None;
        }
    }

    fn close_card(&mut self, ui: &MainWindow) {
        // Changes to a card are kept; a new card with no title is dropped.
        let keep =
            matches!(self.editing, Some(Editing::Card(_))) || !ui.get_k_title().trim().is_empty();
        if keep && !self.store_card(ui) {
            return;
        }
        ui.set_panel(false);
        self.editing = None;
    }

    fn delete_card(&mut self, ui: &MainWindow) {
        let Some(Editing::Card(id)) = self.editing.clone() else {
            return;
        };
        if !self.confirm(&format!("card {id}")) {
            self.toast(ui, "Press Delete again to delete the card");
            return;
        }
        ui.set_panel(false);
        self.editing = None;
        self.change(ui, |b, device| {
            if let Some(c) = b.card_mut(&id) {
                c.deleted = true;
                c.stamp = Stamp::new(device);
            }
        });
        self.toast(ui, "Deleted");
    }

    fn move_card(&mut self, ui: &MainWindow, step: i32) {
        let n = self.col_ids.len() as i32;
        let next = (ui.get_k_column() + step).clamp(0, (n - 1).max(0));
        ui.set_k_column(next);
        if matches!(self.editing, Some(Editing::Card(_))) {
            self.store_card(ui);
        }
    }

    fn toggle_tag(&mut self, ui: &MainWindow, id: i32) {
        let Some(lid) = usize::try_from(id - 1)
            .ok()
            .and_then(|i| self.label_ids.get(i))
            .cloned()
        else {
            return;
        };
        match self.tags.iter().position(|t| t == &lid) {
            Some(i) => {
                self.tags.remove(i);
            }
            None => self.tags.push(lid),
        }
        self.show_panel_lists(ui);
    }

    fn toggle_check(&mut self, ui: &MainWindow, id: i32) {
        if let Some(c) = usize::try_from(id - 1)
            .ok()
            .and_then(|i| self.checks.get_mut(i))
        {
            c.done = !c.done;
        }
        self.show_panel_lists(ui);
    }

    fn remove_check(&mut self, ui: &MainWindow, id: i32) {
        if let Ok(i) = usize::try_from(id - 1)
            && i < self.checks.len()
        {
            self.checks.remove(i);
        }
        self.show_panel_lists(ui);
    }

    fn add_check(&mut self, ui: &MainWindow) {
        let text = ui.get_k_new_item().trim().to_owned();
        if text.is_empty() {
            return;
        }
        self.checks.push(Check {
            id: new_id(&self.settings.device),
            text,
            done: false,
        });
        ui.set_k_new_item("".into());
        self.show_panel_lists(ui);
    }

    fn date_picked(&mut self, ui: &MainWindow, year: i32, month: i32, day: i32) {
        if let Some(d) = NaiveDate::from_ymd_opt(year, month as u32, day as u32) {
            ui.set_k_due(d.to_string().into());
        }
    }

    fn clear_due(&mut self, ui: &MainWindow) {
        ui.set_k_due("".into());
    }

    // ---- columns ----

    fn column_clicked(&mut self, ui: &MainWindow, id: i32) {
        let Some(cid) = usize::try_from(id - 1)
            .ok()
            .and_then(|i| self.col_ids.get(i))
            .cloned()
        else {
            return;
        };
        let Some(col) = self
            .board()
            .and_then(|b| b.columns().into_iter().find(|c| c.id == cid).cloned())
        else {
            return;
        };
        self.column = Some(cid);
        ui.set_c_name(col.name.into());
        ui.set_c_wip(
            if col.wip > 0 {
                col.wip.to_string()
            } else {
                String::new()
            }
            .into(),
        );
        ui.set_sheet_title("Column".into());
        ui.set_sheet_error("".into());
        ui.set_sheet("column".into());
    }

    fn add_column(&mut self, ui: &MainWindow) {
        let mut made = None;
        self.change(ui, |b, device| {
            let order = b.columns().last().map_or(1.0, |c| c.order + 1.0);
            let id = new_id(device);
            b.columns.push(board::Column {
                id: id.clone(),
                name: "New column".into(),
                wip: 0,
                order,
                stamp: Stamp::new(device),
                deleted: false,
            });
            made = Some(id);
        });
        if let Some(id) = made
            && let Some(i) = self.col_ids.iter().position(|c| c == &id)
        {
            self.column_clicked(ui, i as i32 + 1);
        }
    }

    fn save_column(&mut self, ui: &MainWindow) {
        let Some(id) = self.column.clone() else {
            return;
        };
        let name = ui.get_c_name().trim().to_owned();
        if name.is_empty() {
            ui.set_sheet_error("A column needs a name.".into());
            return;
        }
        let wip: u32 = match ui.get_c_wip().trim() {
            "" => 0,
            w => match w.parse() {
                Ok(n) if n < 1000 => n,
                _ => {
                    ui.set_sheet_error("The limit is a number of cards, or empty for none.".into());
                    return;
                }
            },
        };
        ui.set_sheet("".into());
        self.change(ui, |b, device| {
            if let Some(c) = b.columns.iter_mut().find(|c| c.id == id) {
                c.name = name;
                c.wip = wip;
                c.stamp = Stamp::new(device);
            }
        });
    }

    fn delete_column(&mut self, ui: &MainWindow) {
        let Some(id) = self.column.clone() else {
            return;
        };
        if self.board().is_some_and(|b| !b.cards_in(&id).is_empty()) {
            ui.set_sheet_error("Move or delete its cards first.".into());
            return;
        }
        ui.set_sheet("".into());
        self.change(ui, |b, device| {
            if let Some(c) = b.columns.iter_mut().find(|c| c.id == id) {
                c.deleted = true;
                c.stamp = Stamp::new(device);
            }
        });
    }

    fn shift_column(&mut self, ui: &MainWindow, step: i32) {
        let Some(id) = self.column.clone() else {
            return;
        };
        self.change(ui, |b, device| {
            let cols: Vec<(String, f64)> = b
                .columns()
                .iter()
                .map(|c| (c.id.clone(), c.order))
                .collect();
            let Some(i) = cols.iter().position(|c| c.0 == id) else {
                return;
            };
            let j = i as i32 + step;
            if j < 0 || j as usize >= cols.len() {
                return;
            }
            let other = cols[j as usize].clone();
            for c in b.columns.iter_mut() {
                if c.id == id {
                    c.order = other.1;
                    c.stamp = Stamp::new(device);
                } else if c.id == other.0 {
                    c.order = cols[i].1;
                    c.stamp = Stamp::new(device);
                }
            }
        });
    }

    // ---- finding ----

    fn search_changed(&mut self, ui: &MainWindow) {
        self.board_page(ui);
    }

    fn filter_changed(&mut self, ui: &MainWindow, index: i32) {
        self.filter = index;
        if index == 1 && self.board().is_some_and(|b| self.me_on(b).is_none()) {
            self.toast(
                ui,
                "You're not on this board: add your name in its settings.",
            );
        }
        self.board_page(ui);
    }

    fn task_clicked(&mut self, ui: &MainWindow, board: i32, id: i32) {
        let Some(bid) = usize::try_from(board - 1)
            .ok()
            .and_then(|i| self.board_ids.get(i))
            .cloned()
        else {
            return;
        };
        self.current = Some(bid);
        ui.set_page(1);
        self.refresh(ui);
        if let Some(cid) = usize::try_from(id - 1)
            .ok()
            .and_then(|i| self.card_ids.get(i))
            .cloned()
        {
            self.open_card(ui, &cid);
        }
    }

    // ---- settings ----

    fn save_settings(&mut self, ui: &MainWindow) {
        self.settings.name = ui.get_s_name().trim().to_owned();
        self.save_settings_file(ui);
        self.toast(ui, "Saved");
        self.refresh(ui);
    }

    fn choose_sync(&mut self, ui: &MainWindow) {
        let Some(dir) = perox_ui::files::folder(ui, "Keep boards in which folder?") else {
            return;
        };
        match self.store.move_to(&dir) {
            Ok(()) => {
                self.settings.folder = Some(dir);
                self.save_settings_file(ui);
                self.toast(
                    ui,
                    format!(
                        "Boards are kept there now ({} in all)",
                        self.store.boards.len()
                    ),
                );
            }
            Err(e) => self.toast(ui, format!("Couldn't use that folder: {e}")),
        }
        self.refresh(ui);
    }

    fn use_local(&mut self, ui: &MainWindow) {
        let local = self.local_dir.clone();
        match self.store.move_to(&local) {
            Ok(()) => {
                self.settings.folder = None;
                self.save_settings_file(ui);
                self.toast(
                    ui,
                    "Boards are on this device only now (the shared copies stay)",
                );
            }
            Err(e) => self.toast(ui, format!("Couldn't copy the boards: {e}")),
        }
        self.refresh(ui);
    }

    fn sync_now(&mut self, ui: &MainWindow) {
        let ch = self.store.poll();
        self.last_sync = Some(Instant::now());
        let n = ch.changed.len() + ch.added.len() + ch.removed.len();
        self.toast(
            ui,
            if n == 0 {
                "Everything's up to date".to_owned()
            } else {
                format!("{n} board{} changed", if n == 1 { "" } else { "s" })
            },
        );
        self.refresh(ui);
    }

    fn poll(&mut self, ui: &MainWindow) {
        let ch = self.store.poll();
        if !ch.any() {
            return;
        }
        self.last_sync = Some(Instant::now());
        if let Some(cur) = &self.current
            && ch.removed.contains(cur)
        {
            ui.set_panel(false);
            self.editing = None;
            self.current = self.store.boards.first().map(|b| b.board.id.clone());
            self.toast(ui, "That board was deleted on another device");
        }
        // The open card stays as it's being edited; the rest is shown fresh.
        self.refresh(ui);
    }

    fn export_markdown(&mut self, ui: &MainWindow) {
        let Some(b) = self.board().cloned() else {
            self.toast(ui, "Open a board first.");
            return;
        };
        let filters = [("Markdown", &["md"][..])];
        let name = format!("{}.md", b.name.replace(['/', '\\', ':'], "-"));
        let Some(path) = perox_ui::files::save(ui, "Export the board", &name, &filters) else {
            return;
        };
        match std::fs::write(&path, sample::markdown(&b)) {
            Ok(()) => self.toast(ui, format!("Exported {}", b.name)),
            Err(e) => self.toast(ui, format!("Couldn't export: {e}")),
        }
    }

    fn load_sample(&mut self, ui: &MainWindow) {
        if self
            .store
            .boards
            .iter()
            .any(|b| b.board.name == "Website relaunch")
        {
            self.toast(ui, "The sample boards are here already.");
            return;
        }
        for b in sample::boards(&self.settings.name, &self.device(), today()) {
            if let Ok(b) = self.store.save(&b)
                && self.current.is_none()
            {
                self.current = Some(b.id.clone());
            }
        }
        self.toast(ui, "Sample boards added");
        self.refresh(ui);
    }

    fn delete_all(&mut self, ui: &MainWindow) {
        if !ui.get_delete_armed() {
            ui.set_delete_armed(true);
            return;
        }
        ui.set_delete_armed(false);
        let ids: Vec<String> = self
            .store
            .boards
            .iter()
            .map(|b| b.board.id.clone())
            .collect();
        for id in ids {
            let _ = self.store.delete(&id);
        }
        self.current = None;
        self.toast(ui, "Every board is deleted");
        self.refresh(ui);
    }
}

use slint::Model;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = perox_ui::data_dir("Team Kanban");
    let settings_path = data.join("settings.json");
    let mut settings = Settings::load(&settings_path);
    let local_dir = data.join("boards");
    let first_run = !settings_path.exists();
    let dir = settings
        .folder
        .clone()
        .filter(|d| d.is_dir())
        .unwrap_or_else(|| local_dir.clone());
    let mut store = Store::open(&dir)?;
    if first_run {
        settings.name = "Dana Reyes".into();
        for b in sample::boards(&settings.name, &settings.device, today()) {
            let _ = store.save(&b);
        }
        store.poll();
    }
    let _ = settings.save(&settings_path);
    let ui = MainWindow::new()?;
    ui.set_s_name(settings.name.clone().into());
    let current = store
        .get(&settings.last_board)
        .map(|b| b.id.clone())
        .or_else(|| store.boards.first().map(|b| b.board.id.clone()));
    ui.set_page(if current.is_some() { 1 } else { 0 });
    let mut app = App {
        store,
        settings,
        settings_path,
        local_dir,
        current,
        board_ids: Vec::new(),
        col_ids: Vec::new(),
        card_ids: Vec::new(),
        member_ids: Vec::new(),
        label_ids: Vec::new(),
        editing: None,
        tags: Vec::new(),
        checks: Vec::new(),
        column: None,
        filter: 0,
        armed: None,
        last_sync: None,
    };
    // `--page work` opens on a page, for screenshots and links.
    let args: Vec<String> = std::env::args().collect();
    if let Some(name) = args
        .iter()
        .position(|a| a == "--page")
        .and_then(|i| args.get(i + 1))
        && let Some(p) = PAGES.iter().position(|p| p.eq_ignore_ascii_case(name))
    {
        ui.set_page(p as i32);
    }
    app.refresh(&ui);
    if first_run {
        app.toast(
            &ui,
            "Welcome! Drag cards between columns. These are sample boards.",
        );
    }
    ui.connect(app);
    ui.run()?;
    Ok(())
}
