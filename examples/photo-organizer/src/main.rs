//! Photo Organizer: the photos in your folders as one library, by month, however many
//! there are (thumbnails are made in the background, cached, and only the ones on screen
//! are kept in memory). A viewer with the EXIF details, favourites, albums, turning,
//! finding copies, and importing from a camera's card. The photos themselves are never
//! changed.
//!
//! A PeroxIDE showcase sample. The window (`ui/main_window.slint`) and its parts
//! (`ui/parts/`) were made in PeroxIDE's form designer; each `callback` the window
//! declares is a method of `MainWindowHandlers` below. `BUILDING.md` tells how.

mod library;
mod sample;
mod store;
mod thumbs;

perox_ui::include_ui!();

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};

use library::Photo;
use store::Store;
use thumbs::{Done, Job, Pool};

const PAGES: [&str; 4] = ["library", "albums", "duplicates", "settings"];
const GAP: f32 = 4.0;

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn tilde(p: &std::path::Path) -> String {
    let s = p.display().to_string();
    let home = std::env::var("HOME").unwrap_or_default();
    if !home.is_empty() && s.starts_with(&home) {
        format!("~{}", &s[home.len()..])
    } else {
        s
    }
}

fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A file's size in words: `45 KB`, `8.1 MB`.
fn file_size(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1} MB", n as f64 / 1_000_000.0)
    } else {
        format!("{} KB", n.div_ceil(1000))
    }
}

fn photos_word(n: usize) -> String {
    format!("{} photo{}", thousands(n), if n == 1 { "" } else { "s" })
}

/// What the library shows.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Scope {
    All,
    Favorites,
    Album(usize),
}

/// News from the threads that scan, look for copies and import.
enum Msg {
    Scanning(usize, usize),
    Scanned(Vec<Photo>),
    Checking(usize, usize),
    Dups(Vec<Vec<PathBuf>>),
    Importing(usize, usize),
    Imported { copied: usize, skipped: usize },
}

/// A row of the grid: a heading, or photos (positions in `shown`).
struct RowSpec {
    header: Option<(String, String)>,
    items: Vec<usize>,
}

struct App {
    data: PathBuf,
    store: Store,
    photos: Vec<Photo>,
    scope: Scope,
    /// The photos in the scope (indices into `photos`), in order.
    shown: Vec<usize>,
    rows: Vec<RowSpec>,
    tops: Vec<f32>,
    rows_model: Rc<VecModel<Row>>,
    row_of: HashMap<usize, usize>,
    loaded_rows: BTreeSet<usize>,
    dirty_rows: BTreeSet<usize>,
    thumbs: HashMap<usize, Image>,
    requested: BTreeSet<usize>,
    pool: Pool,
    done: Receiver<Done>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    busy: bool,
    size_key: (u32, u32),
    cols: usize,
    thumb: f32,
    last_scroll: f32,
    picked: BTreeSet<usize>,
    /// The viewer: the position in `shown`.
    viewing: Option<usize>,
    /// What the album sheet adds.
    adding: Vec<PathBuf>,
    dups: Vec<(PathBuf, bool, bool)>,
    armed: Option<Instant>,
}

impl App {
    fn toast(&self, ui: &MainWindow, msg: impl Into<String>) {
        ui.set_toast("".into());
        ui.set_toast(msg.into().into());
    }

    fn save(&self, ui: &MainWindow) {
        if let Err(e) = self.store.save(&self.data.join("library.json")) {
            self.toast(ui, format!("Couldn't save: {e}"));
        }
    }

    fn cache_dir(&self) -> PathBuf {
        self.data.join("Thumbnails")
    }

    fn confirm(&mut self, ui: &MainWindow) -> bool {
        if self.armed.is_some_and(|t| t.elapsed().as_secs() < 5) {
            self.armed = None;
            ui.set_delete_armed(false);
            true
        } else {
            self.armed = Some(Instant::now());
            ui.set_delete_armed(true);
            false
        }
    }

    // ---- the library ----

    fn scan(&mut self, ui: &MainWindow) {
        if self.busy {
            return;
        }
        self.busy = true;
        ui.set_busy_note("Looking through your photos…".into());
        let (folders, cache, tx) = (
            self.store.folders.clone(),
            self.photos.clone(),
            self.tx.clone(),
        );
        std::thread::spawn(move || {
            let t2 = tx.clone();
            let photos = library::scan(&folders, &cache, move |d, n| {
                let _ = t2.send(Msg::Scanning(d, n));
            });
            let _ = tx.send(Msg::Scanned(photos));
        });
    }

    fn scope_photos(&self) -> Vec<usize> {
        match self.scope {
            Scope::All => (0..self.photos.len()).collect(),
            Scope::Favorites => (0..self.photos.len())
                .filter(|&i| self.store.favorites.contains(&self.photos[i].path))
                .collect(),
            Scope::Album(a) => {
                let Some(album) = self.store.albums.get(a) else {
                    return Vec::new();
                };
                let by_path: HashMap<&PathBuf, usize> = self
                    .photos
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (&p.path, i))
                    .collect();
                let mut v: Vec<usize> = album
                    .photos
                    .iter()
                    .filter_map(|p| by_path.get(p).copied())
                    .collect();
                v.sort_by(|a, b| self.photos[*b].taken.cmp(&self.photos[*a].taken));
                v
            }
        }
    }

    /// Lays the scope out for the window's width: months, rows of thumbnails.
    fn layout(&mut self, ui: &MainWindow) {
        let w = ui.get_win_w();
        let compact = ui.get_compact();
        let pad = if compact { 12.0 } else { 24.0 };
        let avail = (w - if compact { 0.0 } else { 210.0 } - 2.0 * pad - 24.0).max(200.0);
        let target = if compact { 110.0 } else { 170.0 };
        self.cols = (((avail + GAP) / (target + GAP)).floor() as usize).max(3);
        self.thumb = ((avail - GAP * (self.cols as f32 - 1.0)) / self.cols as f32).floor();
        ui.set_thumb_size(self.thumb);
        self.shown = self.scope_photos();
        self.rows.clear();
        let mut month = String::new();
        let mut start = 0;
        let fmt = |t: i64| {
            chrono::DateTime::from_timestamp(t, 0)
                .map(|d| d.naive_utc().format("%B %Y").to_string())
                .unwrap_or_default()
        };
        for (pos, &i) in self.shown.iter().enumerate() {
            let m = fmt(self.photos[i].taken);
            if m != month {
                start = pos;
                let n = self.shown[pos..]
                    .iter()
                    .take_while(|&&j| fmt(self.photos[j].taken) == m)
                    .count();
                self.rows.push(RowSpec {
                    header: Some((m.clone(), photos_word(n))),
                    items: Vec::new(),
                });
                month = m;
            }
            if (pos - start) % self.cols == 0 {
                self.rows.push(RowSpec {
                    header: None,
                    items: Vec::new(),
                });
            }
            if let Some(r) = self.rows.last_mut() {
                r.items.push(pos);
            }
        }
        self.tops.clear();
        self.row_of.clear();
        let mut y = 0.0;
        for (r, row) in self.rows.iter().enumerate() {
            self.tops.push(y);
            y += if row.header.is_some() {
                52.0
            } else {
                self.thumb + GAP
            };
            for &pos in &row.items {
                self.row_of.insert(self.shown[pos], r);
            }
        }
        let empty: Vec<Row> = self
            .rows
            .iter()
            .map(|r| match &r.header {
                Some((t, n)) => Row {
                    header: true,
                    title: t.clone().into(),
                    note: n.clone().into(),
                    photos: model(vec![]),
                },
                None => Row {
                    header: false,
                    title: "".into(),
                    note: "".into(),
                    photos: model(vec![]),
                },
            })
            .collect();
        self.rows_model.set_vec(empty);
        self.loaded_rows.clear();
        self.dirty_rows.clear();
        self.visible(ui, true);
        self.titles(ui);
    }

    fn titles(&self, ui: &MainWindow) {
        let (title, scoped) = match self.scope {
            Scope::All => ("Library".to_owned(), false),
            Scope::Favorites => ("Favourites".to_owned(), true),
            Scope::Album(a) => (
                self.store
                    .albums
                    .get(a)
                    .map(|a| a.name.clone())
                    .unwrap_or_default(),
                true,
            ),
        };
        ui.set_lib_title(title.into());
        ui.set_scoped(scoped);
        let years: Vec<i32> = self
            .shown
            .iter()
            .filter_map(|&i| {
                chrono::DateTime::from_timestamp(self.photos[i].taken, 0)
                    .map(|d| d.naive_utc().format("%Y").to_string().parse().unwrap_or(0))
            })
            .collect();
        let span = match (years.iter().min(), years.iter().max()) {
            (Some(a), Some(b)) if a != b => format!(" · {a}–{b}"),
            (Some(a), _) => format!(" · {a}"),
            _ => String::new(),
        };
        ui.set_lib_note(format!("{}{span}", photos_word(self.shown.len())).into());
        ui.set_picked_note(match self.picked.len() {
            0 => "Pick photos".into(),
            n => format!("{} picked", photos_word(n)).into(),
        });
        ui.set_picked_count(self.picked.len() as i32);
    }

    fn photo_item(&self, i: usize) -> PhotoItem {
        let img = self.thumbs.get(&i);
        PhotoItem {
            id: i as i32 + 1,
            loaded: img.is_some(),
            image: img.cloned().unwrap_or_default(),
            favorite: self.store.favorites.contains(&self.photos[i].path),
            picked: self.picked.contains(&i),
            label: self.photos[i].name().into(),
        }
    }

    fn fill_row(&self, r: usize) {
        let Some(spec) = self.rows.get(r) else { return };
        if spec.header.is_some() {
            return;
        }
        let items: Vec<PhotoItem> = spec
            .items
            .iter()
            .map(|&pos| self.photo_item(self.shown[pos]))
            .collect();
        if let Some(mut row) = self.rows_model.row_data(r) {
            row.photos = model(items);
            self.rows_model.set_row_data(r, row);
        }
    }

    /// Fills the rows on screen (and a few around), asks for their thumbnails, and lets
    /// go of the ones far away.
    fn visible(&mut self, ui: &MainWindow, force: bool) {
        let scroll = -ui.get_scroll_y();
        if !force && (scroll - self.last_scroll).abs() < 8.0 && self.dirty_rows.is_empty() {
            return;
        }
        self.last_scroll = scroll;
        let h = ui.get_win_h();
        let first = self.tops.partition_point(|&t| t < scroll).saturating_sub(1);
        let last = self.tops.partition_point(|&t| t < scroll + h);
        let near = first.saturating_sub(4)..(last + 8).min(self.rows.len());
        // Far rows give their pictures back.
        let far: Vec<usize> = self
            .loaded_rows
            .iter()
            .copied()
            .filter(|&r| r + 40 < first || r > last + 40)
            .collect();
        for r in far {
            self.loaded_rows.remove(&r);
            for &pos in &self.rows[r].items {
                let i = self.shown[pos];
                self.thumbs.remove(&i);
                self.requested.remove(&i);
            }
            if let Some(mut row) = self.rows_model.row_data(r) {
                row.photos = model(vec![]);
                self.rows_model.set_row_data(r, row);
            }
        }
        let mut jobs = Vec::new();
        // The far ones first: the pool does the last given first.
        for r in near.clone().rev() {
            for &pos in &self.rows[r].items {
                let i = self.shown[pos];
                if !self.thumbs.contains_key(&i) && self.requested.insert(i) {
                    let p = &self.photos[i];
                    let turns = self.store.turns(&p.path);
                    jobs.push(Job::Thumb {
                        id: i,
                        src: p.path.clone(),
                        cache: thumbs::cache_file(
                            &self.cache_dir(),
                            &p.path,
                            p.size,
                            p.modified,
                            turns,
                        ),
                        orientation: p.orientation,
                        turns,
                    });
                }
            }
        }
        // Keep the ones still waiting from before, too.
        let still: Vec<usize> = self
            .requested
            .iter()
            .copied()
            .filter(|i| !self.thumbs.contains_key(i))
            .collect();
        if !jobs.is_empty() || still.is_empty() {
            let mut all: Vec<Job> = still
                .into_iter()
                .filter(|i| self.row_of.get(i).is_some_and(|r| near.contains(r)))
                .filter(|i| {
                    !jobs
                        .iter()
                        .any(|j| matches!(j, Job::Thumb { id, .. } if id == i))
                })
                .map(|i| {
                    let p = &self.photos[i];
                    let turns = self.store.turns(&p.path);
                    Job::Thumb {
                        id: i,
                        src: p.path.clone(),
                        cache: thumbs::cache_file(
                            &self.cache_dir(),
                            &p.path,
                            p.size,
                            p.modified,
                            turns,
                        ),
                        orientation: p.orientation,
                        turns,
                    }
                })
                .collect();
            all.extend(jobs);
            self.pool.thumbs(all);
        }
        for r in near {
            if self.loaded_rows.insert(r) || self.dirty_rows.contains(&r) {
                self.fill_row(r);
            }
        }
        self.dirty_rows.clear();
    }

    fn refresh_photo(&mut self, i: usize) {
        if let Some(&r) = self.row_of.get(&i)
            && self.loaded_rows.contains(&r)
        {
            self.dirty_rows.insert(r);
        }
    }

    // ---- the viewer ----

    fn show_photo(&mut self, ui: &MainWindow, pos: usize) {
        let Some(&i) = self.shown.get(pos) else {
            return;
        };
        self.viewing = Some(pos);
        let p = self.photos[i].clone();
        ui.set_v_title(p.name().into());
        let when = chrono::DateTime::from_timestamp(p.taken, 0)
            .map(|d| d.naive_utc().format("%A, %B %-d, %Y · %H:%M").to_string())
            .unwrap_or_default();
        ui.set_v_sub(when.clone().into());
        ui.set_v_place(format!("{} of {}", thousands(pos + 1), thousands(self.shown.len())).into());
        ui.set_v_favorite(self.store.favorites.contains(&p.path));
        // The thumbnail at once, the picture when it's ready.
        ui.set_v_image(self.thumbs.get(&i).cloned().unwrap_or_default());
        self.pool.full(Job::Full {
            id: i,
            src: p.path.clone(),
            orientation: p.orientation,
            turns: self.store.turns(&p.path),
        });
        let (w, h) = p.shown_size();
        let mut info = vec![Info {
            label: "Taken".into(),
            value: if p.from_exif {
                when
            } else {
                format!("{when} (the file's date)")
            }
            .into(),
        }];
        if !p.camera.is_empty() {
            info.push(Info {
                label: "Camera".into(),
                value: p.camera.clone().into(),
            });
        }
        if !p.lens.is_empty() {
            info.push(Info {
                label: "Lens".into(),
                value: p.lens.clone().into(),
            });
        }
        if !p.exposure.is_empty() {
            info.push(Info {
                label: "Exposure".into(),
                value: p.exposure.clone().into(),
            });
        }
        let bytes = file_size(p.size);
        info.push(Info {
            label: "Size".into(),
            value: format!("{w} × {h} · {bytes}").into(),
        });
        if let Some((lat, lon)) = p.gps {
            info.push(Info {
                label: "Place".into(),
                value: format!("{lat:.4}, {lon:.4}").into(),
            });
        }
        let albums: Vec<&str> = self
            .store
            .albums
            .iter()
            .filter(|a| a.photos.contains(&p.path))
            .map(|a| a.name.as_str())
            .collect();
        if !albums.is_empty() {
            info.push(Info {
                label: "Albums".into(),
                value: albums.join(", ").into(),
            });
        }
        info.push(Info {
            label: "File".into(),
            value: tilde(&p.path).into(),
        });
        ui.set_v_info(model(info));
        ui.set_v_has_place(p.gps.is_some());
        ui.set_viewer(true);
    }

    fn current(&self) -> Option<usize> {
        self.viewing.and_then(|pos| self.shown.get(pos).copied())
    }

    /// Takes photos out of the library (after they've gone to the trash).
    fn drop_photos(&mut self, ui: &MainWindow, gone: &[usize]) {
        for &i in gone {
            let p = self.photos[i].path.clone();
            self.store.forget(&p);
        }
        let gone: BTreeSet<usize> = gone.iter().copied().collect();
        let keep: Vec<Photo> = self
            .photos
            .iter()
            .enumerate()
            .filter(|(i, _)| !gone.contains(i))
            .map(|(_, p)| p.clone())
            .collect();
        self.photos = keep;
        library::save_cache(&self.data.join("photos.json"), &self.photos);
        self.thumbs.clear();
        self.requested.clear();
        self.picked.clear();
        self.save(ui);
        self.layout(ui);
    }

    fn show_albums(&mut self, ui: &MainWindow) {
        let mut items = vec![AlbumItem {
            id: 1,
            name: "Favourites".into(),
            count: photos_word(self.store.favorites.len()).into(),
            cover: Image::default(),
            has_cover: false,
            special: true,
        }];
        let by_path: HashMap<&PathBuf, &Photo> = self.photos.iter().map(|p| (&p.path, p)).collect();
        for (k, a) in self.store.albums.iter().enumerate() {
            // The cover: the album's first photo's cached thumbnail, made if needed.
            let cover = a.photos.iter().find_map(|p| by_path.get(p)).and_then(|p| {
                let turns = self.store.turns(&p.path);
                let cache =
                    thumbs::cache_file(&self.cache_dir(), &p.path, p.size, p.modified, turns);
                thumbs::thumbnail(&p.path, &cache, p.orientation, turns).map(Image::from_rgba8)
            });
            items.push(AlbumItem {
                id: k as i32 + 2,
                name: a.name.clone().into(),
                count: photos_word(a.photos.len()).into(),
                has_cover: cover.is_some(),
                cover: cover.unwrap_or_default(),
                special: false,
            });
        }
        ui.set_albums(model(items));
        ui.set_albums_note(
            match self.store.albums.len() {
                0 => "Favourites, and albums you make".to_owned(),
                1 => "1 album and your favourites".to_owned(),
                n => format!("{n} albums and your favourites"),
            }
            .into(),
        );
        ui.set_album_names(model(
            self.store
                .albums
                .iter()
                .map(|a| a.name.clone().into())
                .collect(),
        ));
    }

    fn show_settings(&self, ui: &MainWindow) {
        ui.set_folders(model(
            self.store.folders.iter().map(|f| tilde(f).into()).collect(),
        ));
        ui.set_folders_note(
            format!(
                "{} in {} folder{}",
                photos_word(self.photos.len()),
                self.store.folders.len(),
                if self.store.folders.len() == 1 {
                    ""
                } else {
                    "s"
                }
            )
            .into(),
        );
        fn size(dir: &std::path::Path) -> u64 {
            std::fs::read_dir(dir)
                .map(|rd| {
                    rd.flatten()
                        .map(|e| {
                            if e.path().is_dir() {
                                size(&e.path())
                            } else {
                                e.metadata().map_or(0, |m| m.len())
                            }
                        })
                        .sum()
                })
                .unwrap_or(0)
        }
        let mb = size(&self.cache_dir()) as f64 / 1_000_000.0;
        let trash: usize = self
            .store
            .folders
            .iter()
            .map(|f| std::fs::read_dir(f.join(".trash")).map_or(0, |r| r.count()))
            .sum();
        ui.set_cache_note(
            format!(
                "Thumbnails: {mb:.0} MB, made again when needed.{}",
                if trash > 0 {
                    format!(" {} in the folders' .trash.", photos_word(trash))
                } else {
                    String::new()
                }
            )
            .into(),
        );
    }

    fn handle(&mut self, ui: &MainWindow, m: Msg) {
        match m {
            Msg::Scanning(d, n) => ui.set_busy_note(
                format!(
                    "Looking through your photos… {} of {}",
                    thousands(d),
                    thousands(n)
                )
                .into(),
            ),
            Msg::Scanned(photos) => {
                self.busy = false;
                ui.set_busy_note("".into());
                library::save_cache(&self.data.join("photos.json"), &photos);
                // Photos gone from disk leave the albums too.
                let paths: BTreeSet<&PathBuf> = photos.iter().map(|p| &p.path).collect();
                let gone: Vec<PathBuf> = self
                    .store
                    .favorites
                    .iter()
                    .filter(|p| !paths.contains(p))
                    .cloned()
                    .collect();
                for p in gone {
                    self.store.forget(&p);
                }
                self.photos = photos;
                self.thumbs.clear();
                self.requested.clear();
                self.picked.clear();
                self.layout(ui);
                self.show_settings(ui);
            }
            Msg::Checking(d, n) => {
                ui.set_dups_note(format!("Comparing… {} of {}", thousands(d), thousands(n)).into())
            }
            Msg::Dups(groups) => {
                ui.set_dups_busy(false);
                self.dups.clear();
                for g in &groups {
                    for (k, p) in g.iter().enumerate() {
                        self.dups.push((p.clone(), k == 0, k == 0));
                    }
                }
                ui.set_dups_note(
                    match groups.len() {
                        0 => "No copies: every photo is in the library once.".to_owned(),
                        n => format!("{n} photo{} in the library more than once. The first of each is kept; tick others to keep them too.", if n == 1 { "" } else { "s" }),
                    }
                    .into(),
                );
                self.show_dups(ui);
            }
            Msg::Importing(d, n) => ui.set_busy_note(format!("Importing… {d} of {n}").into()),
            Msg::Imported { copied, skipped } => {
                ui.set_busy_note("".into());
                self.busy = false;
                self.toast(
                    ui,
                    format!(
                        "Imported {}{}",
                        photos_word(copied),
                        if skipped > 0 {
                            format!(" ({skipped} already here)")
                        } else {
                            String::new()
                        }
                    ),
                );
                self.scan(ui);
            }
        }
    }

    fn show_dups(&self, ui: &MainWindow) {
        let rows: Vec<Dup> = self
            .dups
            .iter()
            .enumerate()
            .map(|(k, (p, keep, first))| {
                let meta = self.photos.iter().find(|x| &x.path == p);
                let image = meta
                    .and_then(|m| {
                        let cache = thumbs::cache_file(
                            &self.cache_dir(),
                            p,
                            m.size,
                            m.modified,
                            self.store.turns(p),
                        );
                        thumbs::thumbnail(p, &cache, m.orientation, self.store.turns(p))
                    })
                    .map(Image::from_rgba8)
                    .unwrap_or_default();
                Dup {
                    id: k as i32 + 1,
                    image,
                    path: tilde(p).into(),
                    note: meta.map(|m| file_size(m.size)).unwrap_or_default().into(),
                    keep: *keep,
                    first: *first,
                }
            })
            .collect();
        ui.set_dups(model(rows));
    }
}

impl MainWindowHandlers for App {
    fn page_changed(&mut self, ui: &MainWindow, index: i32) {
        match index {
            0 => self.layout(ui),
            1 => self.show_albums(ui),
            3 => self.show_settings(ui),
            _ => {}
        }
    }

    fn photo_clicked(&mut self, ui: &MainWindow, id: i32) {
        let Ok(i) = usize::try_from(id - 1) else {
            return;
        };
        if ui.get_picking() {
            if !self.picked.remove(&i) {
                self.picked.insert(i);
            }
            self.refresh_photo(i);
            self.titles(ui);
            self.visible(ui, true);
            return;
        }
        if let Some(pos) = self.shown.iter().position(|&x| x == i) {
            self.show_photo(ui, pos);
        }
    }

    fn close_viewer(&mut self, ui: &MainWindow) {
        ui.set_viewer(false);
        self.viewing = None;
    }

    fn next_photo(&mut self, ui: &MainWindow) {
        if let Some(pos) = self.viewing
            && pos + 1 < self.shown.len()
        {
            self.show_photo(ui, pos + 1);
        }
    }

    fn prev_photo(&mut self, ui: &MainWindow) {
        if let Some(pos) = self.viewing
            && pos > 0
        {
            self.show_photo(ui, pos - 1);
        }
    }

    fn toggle_favorite(&mut self, ui: &MainWindow) {
        let Some(i) = self.current() else { return };
        let p = self.photos[i].path.clone();
        let on = !self.store.favorites.remove(&p);
        if on {
            self.store.favorites.insert(p);
        }
        ui.set_v_favorite(on);
        self.refresh_photo(i);
        self.save(ui);
    }

    fn rotate(&mut self, ui: &MainWindow) {
        let Some(i) = self.current() else { return };
        let p = self.photos[i].path.clone();
        self.store.turn(&p);
        self.save(ui);
        self.thumbs.remove(&i);
        self.requested.remove(&i);
        if let Some(pos) = self.viewing {
            self.show_photo(ui, pos);
        }
        self.refresh_photo(i);
    }

    fn reveal(&mut self, ui: &MainWindow) {
        if let Some(i) = self.current()
            && let Err(e) = perox_ui::system::reveal(&self.photos[i].path)
        {
            self.toast(ui, format!("Couldn't show it: {e}"));
        }
    }

    fn open_external(&mut self, ui: &MainWindow) {
        if let Some(i) = self.current()
            && let Err(e) = perox_ui::system::open(&self.photos[i].path)
        {
            self.toast(ui, format!("Couldn't open it: {e}"));
        }
    }

    fn open_map(&mut self, ui: &MainWindow) {
        if let Some(i) = self.current()
            && let Some((lat, lon)) = self.photos[i].gps
        {
            let url = format!(
                "https://www.openstreetmap.org/?mlat={lat:.5}&mlon={lon:.5}#map=14/{lat:.5}/{lon:.5}"
            );
            if let Err(e) = perox_ui::system::open(url) {
                self.toast(ui, format!("Couldn't open the map: {e}"));
            }
        }
    }

    fn delete_photo(&mut self, ui: &MainWindow) {
        let Some(i) = self.current() else { return };
        if !self.confirm(ui) {
            self.toast(ui, "Press the bin again to move it to the trash");
            return;
        }
        match store::trash(&self.photos[i].path, &self.store.folders) {
            Ok(_) => {
                let pos = self.viewing.unwrap_or(0);
                self.drop_photos(ui, &[i]);
                if self.shown.is_empty() {
                    self.close_viewer(ui);
                } else {
                    self.show_photo(ui, pos.min(self.shown.len() - 1));
                }
                self.toast(ui, "Moved to the trash");
            }
            Err(e) => self.toast(ui, format!("Couldn't move it: {e}")),
        }
    }

    fn add_to_album(&mut self, ui: &MainWindow) {
        if let Some(i) = self.current() {
            self.adding = vec![self.photos[i].path.clone()];
            self.show_albums(ui);
            ui.set_new_album("".into());
            ui.set_album_sheet(true);
        }
    }

    fn album_chosen(&mut self, ui: &MainWindow) {
        let Some(name) = self
            .store
            .albums
            .get(ui.get_album_pick() as usize)
            .map(|a| a.name.clone())
        else {
            return;
        };
        let n = self.store.add_to(&name, &self.adding.clone());
        ui.set_album_sheet(false);
        self.save(ui);
        self.toast(
            ui,
            if n == 0 {
                format!("Already in {name}")
            } else {
                format!("Added {} to {name}", photos_word(n))
            },
        );
        self.picked.clear();
        ui.set_picking(false);
        self.layout(ui);
    }

    fn create_album(&mut self, ui: &MainWindow) {
        let name = ui.get_new_album().trim().to_owned();
        if name.is_empty() {
            self.toast(ui, "Give the album a name");
            return;
        }
        let n = self.store.add_to(&name, &self.adding.clone());
        ui.set_album_sheet(false);
        self.save(ui);
        self.toast(ui, format!("Made {name} with {}", photos_word(n)));
        self.picked.clear();
        ui.set_picking(false);
        self.show_albums(ui);
        self.layout(ui);
    }

    fn album_clicked(&mut self, ui: &MainWindow, id: i32) {
        self.scope = if id == 1 {
            Scope::Favorites
        } else {
            Scope::Album((id - 2).max(0) as usize)
        };
        self.picked.clear();
        ui.set_page(0);
        self.layout(ui);
    }

    fn clear_scope(&mut self, ui: &MainWindow) {
        self.scope = Scope::All;
        self.picked.clear();
        ui.set_picking(false);
        self.layout(ui);
    }

    fn start_picking(&mut self, ui: &MainWindow) {
        self.picked.clear();
        ui.set_picking(true);
        self.titles(ui);
    }

    fn stop_picking(&mut self, ui: &MainWindow) {
        ui.set_picking(false);
        let was: Vec<usize> = self.picked.iter().copied().collect();
        self.picked.clear();
        for i in was {
            self.refresh_photo(i);
        }
        self.titles(ui);
        self.visible(ui, true);
    }

    fn picked_to_album(&mut self, ui: &MainWindow) {
        self.adding = self
            .picked
            .iter()
            .map(|&i| self.photos[i].path.clone())
            .collect();
        self.show_albums(ui);
        ui.set_new_album("".into());
        ui.set_album_sheet(true);
    }

    fn picked_delete(&mut self, ui: &MainWindow) {
        if self.picked.is_empty() || !self.confirm(ui) {
            return;
        }
        let mut gone = Vec::new();
        for &i in &self.picked {
            if store::trash(&self.photos[i].path, &self.store.folders).is_ok() {
                gone.push(i);
            }
        }
        let n = gone.len();
        ui.set_picking(false);
        self.drop_photos(ui, &gone);
        self.toast(ui, format!("Moved {} to the trash", photos_word(n)));
    }

    fn remove_from_album(&mut self, ui: &MainWindow) {
        let Scope::Album(a) = self.scope else { return };
        let paths: Vec<PathBuf> = self
            .picked
            .iter()
            .map(|&i| self.photos[i].path.clone())
            .collect();
        if let Some(album) = self.store.albums.get_mut(a) {
            album.photos.retain(|p| !paths.contains(p));
        }
        self.picked.clear();
        ui.set_picking(false);
        self.save(ui);
        self.layout(ui);
        self.toast(
            ui,
            format!("Took {} out of the album", photos_word(paths.len())),
        );
    }

    fn find_duplicates(&mut self, ui: &MainWindow) {
        ui.set_dups_busy(true);
        let (photos, tx) = (self.photos.clone(), self.tx.clone());
        std::thread::spawn(move || {
            let t2 = tx.clone();
            let d = library::duplicates(&photos, move |a, b| {
                if a % 10 == 0 || a == b {
                    let _ = t2.send(Msg::Checking(a, b));
                }
            });
            let _ = tx.send(Msg::Dups(d));
        });
    }

    fn dup_toggled(&mut self, ui: &MainWindow, id: i32) {
        if let Some(d) = usize::try_from(id - 1)
            .ok()
            .and_then(|k| self.dups.get_mut(k))
        {
            d.1 = !d.1;
        }
        self.show_dups(ui);
    }

    fn delete_duplicates(&mut self, ui: &MainWindow) {
        let to_go: Vec<PathBuf> = self
            .dups
            .iter()
            .filter(|d| !d.1)
            .map(|d| d.0.clone())
            .collect();
        if to_go.is_empty() {
            self.toast(ui, "Untick the copies you don't want first");
            return;
        }
        let gone: Vec<usize> = to_go
            .iter()
            .filter(|p| store::trash(p, &self.store.folders).is_ok())
            .filter_map(|p| self.photos.iter().position(|x| &x.path == p))
            .collect();
        let n = gone.len();
        self.dups.retain(|d| d.1);
        self.drop_photos(ui, &gone);
        self.show_dups(ui);
        self.toast(ui, format!("Moved {} to the trash", photos_word(n)));
    }

    fn add_folder(&mut self, ui: &MainWindow) {
        if let Some(f) = perox_ui::files::folder(ui, "Add which folder of photos?") {
            if !self.store.folders.contains(&f) {
                self.store.folders.push(f);
                self.save(ui);
            }
            self.show_settings(ui);
            self.scan(ui);
        }
    }

    fn remove_folder(&mut self, ui: &MainWindow, index: i32) {
        if let Ok(i) = usize::try_from(index)
            && i < self.store.folders.len()
        {
            self.store.folders.remove(i);
            self.save(ui);
            self.show_settings(ui);
            self.scan(ui);
        }
    }

    fn import_folder(&mut self, ui: &MainWindow) {
        let Some(dest) = self.store.folders.first().cloned() else {
            self.toast(ui, "Add a folder for your photos first");
            return;
        };
        let Some(src) = perox_ui::files::folder(
            ui,
            "Import photos from which folder (a camera's card, a phone)?",
        ) else {
            return;
        };
        if self.busy {
            return;
        }
        self.busy = true;
        let (tx, existing) = (
            self.tx.clone(),
            self.photos
                .iter()
                .map(|p| (p.size, p.name()))
                .collect::<BTreeSet<_>>(),
        );
        std::thread::spawn(move || {
            let found = library::scan(&[src], &[], |_, _| {});
            let (mut copied, mut skipped) = (0, 0);
            for (k, p) in found.iter().enumerate() {
                let _ = tx.send(Msg::Importing(k + 1, found.len()));
                if existing.contains(&(p.size, p.name())) {
                    skipped += 1;
                    continue;
                }
                let d = chrono::DateTime::from_timestamp(p.taken, 0)
                    .map(|d| d.naive_utc())
                    .unwrap_or_default();
                let folder = dest
                    .join(d.format("%Y").to_string())
                    .join(d.format("%m").to_string());
                let mut to = folder.join(p.name());
                let mut n = 2;
                while to.exists() {
                    to = folder.join(format!("{n} {}", p.name()));
                    n += 1;
                }
                if std::fs::create_dir_all(&folder)
                    .and_then(|_| std::fs::copy(&p.path, &to))
                    .is_ok()
                {
                    copied += 1;
                }
            }
            let _ = tx.send(Msg::Imported { copied, skipped });
        });
    }

    fn rescan(&mut self, ui: &MainWindow) {
        self.scan(ui);
    }

    fn clear_cache(&mut self, ui: &MainWindow) {
        let _ = std::fs::remove_dir_all(self.cache_dir());
        self.thumbs.clear();
        self.requested.clear();
        self.layout(ui);
        self.show_settings(ui);
        self.toast(ui, "Thumbnails cleared: they're made again as you scroll");
    }

    fn load_sample(&mut self, ui: &MainWindow) {
        let dir = self.data.join("Sample Photos");
        if let Err(e) = sample::write(&dir, 30, chrono::Local::now().date_naive()) {
            self.toast(ui, format!("Couldn't make them: {e}"));
            return;
        }
        if !self.store.folders.contains(&dir) {
            self.store.folders.push(dir);
            self.save(ui);
        }
        self.show_settings(ui);
        self.scan(ui);
    }

    fn tick(&mut self, ui: &MainWindow) {
        while let Ok(m) = self.rx.try_recv() {
            self.handle(ui, m);
        }
        let mut changed = false;
        while let Ok(d) = self.done.try_recv() {
            match d {
                Done::Thumb { id, pixels } => {
                    if let Some(px) = pixels
                        && self.requested.contains(&id)
                    {
                        self.thumbs.insert(id, Image::from_rgba8(px));
                        self.refresh_photo(id);
                        changed = true;
                    }
                }
                Done::Full { id, pixels } => {
                    if self.current() == Some(id)
                        && let Some(px) = pixels
                    {
                        ui.set_v_image(Image::from_rgba8(px));
                    }
                }
            }
        }
        let key = (ui.get_win_w() as u32, ui.get_win_h() as u32);
        if key != self.size_key && ui.get_page() == 0 {
            self.size_key = key;
            self.layout(ui);
            return;
        }
        if ui.get_page() == 0 {
            self.visible(ui, changed);
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = perox_ui::data_dir("Photo Organizer");
    let _ = std::fs::create_dir_all(&data);
    let first = !data.join("library.json").exists();
    let mut store = Store::load(&data.join("library.json"));
    if first {
        let dir = data.join("Sample Photos");
        let _ = sample::write(&dir, 30, chrono::Local::now().date_naive());
        store.folders = vec![dir.clone()];
        let found = library::scan(std::slice::from_ref(&dir), &[], |_, _| {});
        store
            .favorites
            .extend(found.iter().step_by(7).map(|p| p.path.clone()));
        // An album to start with: the ones taken in Lisbon.
        let lisbon: Vec<PathBuf> = found
            .iter()
            .filter(|p| {
                p.gps
                    .is_some_and(|(lat, lon)| (lat - 38.72).abs() < 0.1 && (lon + 9.14).abs() < 0.1)
            })
            .map(|p| p.path.clone())
            .collect();
        store.add_to("Trip to Lisbon", &lisbon);
    }
    let ui = MainWindow::new()?;
    let rows_model = Rc::new(VecModel::<Row>::default());
    ui.set_rows(ModelRc::from(rows_model.clone()));
    let (dtx, drx) = channel();
    let (tx, rx) = channel();
    let mut app = App {
        photos: library::load_cache(&data.join("photos.json")),
        data,
        store,
        scope: Scope::All,
        shown: Vec::new(),
        rows: Vec::new(),
        tops: Vec::new(),
        rows_model,
        row_of: HashMap::new(),
        loaded_rows: BTreeSet::new(),
        dirty_rows: BTreeSet::new(),
        thumbs: HashMap::new(),
        requested: BTreeSet::new(),
        pool: Pool::new(dtx),
        done: drx,
        tx,
        rx,
        busy: false,
        size_key: (0, 0),
        cols: 4,
        thumb: 160.0,
        last_scroll: 0.0,
        picked: BTreeSet::new(),
        viewing: None,
        adding: Vec::new(),
        dups: Vec::new(),
        armed: None,
    };
    app.save(&ui);
    if first {
        // Read the samples before the window shows, so it opens full.
        app.photos = library::scan(&app.store.folders, &[], |_, _| {});
        library::save_cache(&app.data.join("photos.json"), &app.photos);
    } else {
        app.scan(&ui);
    }
    // `--page albums` opens on a page; `--album 2` an album; `--view 3` the third photo.
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    // `--size 390x844`: the window at that size (to see the phone layout on a desktop).
    if let Some((w, h)) = arg("--size").and_then(|s| {
        s.split_once('x')
            .map(|(w, h)| (w.parse::<f32>(), h.parse::<f32>()))
    }) && let (Ok(w), Ok(h)) = (w, h)
    {
        ui.window().set_size(slint::LogicalSize::new(w, h));
    }
    if let Some(name) = arg("--page")
        && let Some(p) = PAGES.iter().position(|p| p.eq_ignore_ascii_case(&name))
    {
        ui.set_page(p as i32);
    }
    if let Some(n) = arg("--album").and_then(|n| n.parse::<i32>().ok()) {
        app.album_clicked(&ui, n);
    }
    app.show_albums(&ui);
    app.show_settings(&ui);
    if let Some(n) = arg("--view").and_then(|n| n.parse::<usize>().ok()) {
        app.shown = app.scope_photos();
        app.show_photo(&ui, n.saturating_sub(1));
        // `--details 1`: with the details open (on a phone, the sheet).
        if arg("--details").is_some() {
            ui.set_info_sheet(true);
        }
    }
    // `--dups 1`: on Duplicates, looking for copies.
    if arg("--dups").is_some() {
        ui.set_page(2);
        app.find_duplicates(&ui);
    }
    if first {
        app.toast(
            &ui,
            "Welcome! These are sample photos: add your own folders in Settings.",
        );
    }
    ui.connect(app);
    ui.run()?;
    Ok(())
}
