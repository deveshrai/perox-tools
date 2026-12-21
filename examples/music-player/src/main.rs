//! Podcast & Music Player: your music folder as albums and songs, and the podcasts you
//! follow, downloaded to play offline and resumed where you stopped. A queue with shuffle
//! and repeat, a sleep timer, and a mini player on every page.
//!
//! A PeroxIDE showcase sample. The window (`ui/main_window.slint`) and its parts
//! (`ui/parts/`) were made in PeroxIDE's form designer; each `callback` the window
//! declares is a method of `MainWindowHandlers` below. `BUILDING.md` tells how.

mod library;
mod podcasts;
mod sample;

perox_ui::include_ui!();

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use perox_ui::audio::{self, clock};
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, Image, ModelRc, VecModel};

use library::{Album, Track};
use podcasts::Show;

const PAGES: [&str; 4] = ["albums", "songs", "podcasts", "settings"];

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn rgb(v: u32) -> slint::Color {
    slint::Color::from_argb_encoded(0xff00_0000 | v)
}

/// `42 min`, `1 h 5 min`, `40 s`.
fn long(seconds: f64) -> String {
    let s = seconds.round() as u64;
    match s {
        0..60 => format!("{s} s"),
        60..3600 => format!("{} min", (s + 30) / 60),
        _ => format!("{} h {} min", s / 3600, s / 60 % 60),
    }
}

/// What's in the queue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum Item {
    Song(PathBuf),
    Episode { feed: String, guid: String },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    music_dir: Option<PathBuf>,
    volume: f32,
    shuffle: bool,
    repeat: i32,
    /// What was playing, and where; the queue it was in.
    last: Option<(Item, f64)>,
    queue: Vec<Item>,
    at: usize,
}

/// News from the threads that scan, fetch and download.
enum Msg {
    Scanning(usize, usize),
    Scanned(Vec<Track>),
    Feed {
        new: bool,
        result: Result<Show, String>,
    },
    Progress {
        guid: String,
        fraction: f32,
    },
    Downloaded {
        feed: String,
        guid: String,
        result: Result<PathBuf, String>,
    },
    Art {
        feed: String,
        file: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sleep {
    At(Instant),
    EndOfTrack,
}

struct App {
    data: PathBuf,
    settings: Settings,
    tracks: Vec<Track>,
    albums: Vec<Album>,
    shows: Vec<Show>,
    player: audio::Player,
    /// The queue as it plays, its order before shuffling, and where it is.
    queue: Vec<Item>,
    unshuffled: Vec<Item>,
    at: usize,
    covers: HashMap<String, Option<Image>>,
    open_album: Option<usize>,
    open_show: Option<usize>,
    /// The Songs list's tracks, as shown.
    shown_songs: Vec<usize>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    scanning: bool,
    downloads: HashMap<String, f32>,
    /// An episode to play once it's downloaded.
    play_when_ready: Option<String>,
    sleep: Option<Sleep>,
    last_save: Instant,
    armed: Option<Instant>,
}

impl App {
    fn toast(&self, ui: &MainWindow, msg: impl Into<String>) {
        ui.set_toast("".into());
        ui.set_toast(msg.into().into());
    }

    fn save_settings(&mut self) {
        self.settings.volume = self.player.volume();
        if let Some(item) = self.queue.get(self.at) {
            self.settings.last = Some((item.clone(), self.player.position().as_secs_f64()));
            self.settings.queue = self.queue.clone();
            self.settings.at = self.at;
        }
        if let Ok(t) = serde_json::to_string_pretty(&self.settings) {
            let _ = std::fs::write(self.data.join("settings.json"), t);
        }
    }

    fn save_shows(&self, ui: &MainWindow) {
        if let Err(e) = podcasts::save(&self.data.join("podcasts.json"), &self.shows) {
            self.toast(ui, format!("Couldn't save your podcasts: {e}"));
        }
    }

    fn music_dir(&self) -> PathBuf {
        self.settings
            .music_dir
            .clone()
            .unwrap_or_else(|| self.data.join("Sample Music"))
    }

    // ---- pictures ----

    fn album_cover(&mut self, album: usize) -> Option<Image> {
        let a = self.albums.get(album)?;
        if let Some(c) = self.covers.get(&a.key) {
            return c.clone();
        }
        let key = a.key.clone();
        let first = a.tracks.first().map(|&i| self.tracks[i].clone());
        let img = first.and_then(|t| {
            let embedded = t
                .embedded_cover
                .then(|| {
                    audio::tags(&t.path)
                        .ok()
                        .and_then(|tags| tags.cover_image())
                })
                .flatten();
            embedded.or_else(|| library::cover_file(&t).and_then(|p| load_image(&p)))
        });
        self.covers.insert(key, img.clone());
        img
    }

    fn show_cover(&mut self, show: usize) -> Option<Image> {
        let s = self.shows.get(show)?;
        let key = format!("show:{}", s.feed);
        if let Some(c) = self.covers.get(&key) {
            return c.clone();
        }
        let img = s.image_file.as_ref().and_then(|p| load_image(p));
        if img.is_some() {
            self.covers.insert(key, img.clone());
        }
        img
    }

    fn album_item(&mut self, i: usize) -> AlbumItem {
        let cover = self.album_cover(i);
        let a = &self.albums[i];
        AlbumItem {
            id: i as i32 + 1,
            title: a.title.clone().into(),
            artist: a.artist.clone().into(),
            detail: format!(
                "{}{} song{} · {}",
                a.year.map(|y| format!("{y} · ")).unwrap_or_default(),
                a.tracks.len(),
                if a.tracks.len() == 1 { "" } else { "s" },
                long(a.seconds)
            )
            .into(),
            has_cover: cover.is_some(),
            cover: cover.unwrap_or_default(),
            tint: rgb(library::tint(&a.key)),
            letters: library::letters(&a.title).into(),
            badge: "".into(),
        }
    }

    fn show_item(&mut self, i: usize) -> AlbumItem {
        let cover = self.show_cover(i);
        let s = &self.shows[i];
        let new = s.new_episodes();
        AlbumItem {
            id: i as i32 + 1,
            title: s.title.clone().into(),
            artist: s.author.clone().into(),
            detail: s.description.clone().into(),
            has_cover: cover.is_some(),
            cover: cover.unwrap_or_default(),
            tint: rgb(library::tint(&s.feed)),
            letters: library::letters(&s.title).into(),
            badge: if new > 0 {
                new.to_string()
            } else {
                String::new()
            }
            .into(),
        }
    }

    fn album_of(&self, track: usize) -> Option<usize> {
        let key = self.tracks.get(track)?.album_key();
        self.albums.iter().position(|a| a.key == key)
    }

    fn track_item(&mut self, track: usize, id: i32, number: String) -> TrackItem {
        let album = self.album_of(track);
        let cover = album.and_then(|a| self.album_cover(a));
        let t = &self.tracks[track];
        let playing = matches!(self.queue.get(self.at), Some(Item::Song(p)) if *p == t.path);
        TrackItem {
            id,
            title: t.title.clone().into(),
            subtitle: format!("{} · {}", t.artist, t.album).into(),
            length: clock(Duration::from_secs_f64(t.seconds)).into(),
            number: number.into(),
            has_cover: cover.is_some(),
            cover: cover.unwrap_or_default(),
            tint: rgb(library::tint(&t.album_key())),
            letters: library::letters(&t.album).into(),
            playing,
        }
    }

    fn find_episode(&self, feed: &str, guid: &str) -> Option<(usize, usize)> {
        let s = self.shows.iter().position(|s| s.feed == feed)?;
        let e = self.shows[s].episodes.iter().position(|e| e.guid == guid)?;
        Some((s, e))
    }

    fn item_view(&mut self, item: &Item, id: i32) -> Option<TrackItem> {
        match item {
            Item::Song(p) => {
                let t = self.tracks.iter().position(|t| &t.path == p)?;
                Some(self.track_item(t, id, String::new()))
            }
            Item::Episode { feed, guid } => {
                let (s, e) = self.find_episode(feed, guid)?;
                let cover = self.show_cover(s);
                let show = &self.shows[s];
                let ep = &show.episodes[e];
                Some(TrackItem {
                    id,
                    title: ep.title.clone().into(),
                    subtitle: show.title.clone().into(),
                    length: clock(Duration::from_secs_f64(ep.seconds)).into(),
                    number: "".into(),
                    has_cover: cover.is_some(),
                    cover: cover.unwrap_or_default(),
                    tint: rgb(library::tint(&show.feed)),
                    letters: library::letters(&show.title).into(),
                    playing: true,
                })
            }
        }
    }

    // ---- what's shown ----

    fn refresh(&mut self, ui: &MainWindow) {
        self.albums_page(ui);
        self.songs_page(ui);
        self.shows_page(ui);
        self.now_playing(ui);
        self.settings_page(ui);
    }

    fn albums_page(&mut self, ui: &MainWindow) {
        let items: Vec<AlbumItem> = (0..self.albums.len()).map(|i| self.album_item(i)).collect();
        ui.set_albums(model(items));
        ui.set_albums_note(
            if self.scanning {
                "Looking through your music…".to_owned()
            } else {
                format!("{} albums · {} songs", self.albums.len(), self.tracks.len())
            }
            .into(),
        );
        if let Some(a) = self.open_album.filter(|&a| a < self.albums.len()) {
            ui.set_album(self.album_item(a));
            let tracks = self.albums[a].tracks.clone();
            let multi_disc = tracks.iter().any(|&t| self.tracks[t].disc.unwrap_or(1) > 1);
            let rows: Vec<TrackItem> = tracks
                .iter()
                .enumerate()
                .map(|(n, &t)| {
                    let tr = &self.tracks[t];
                    let number = match (multi_disc, tr.disc, tr.track) {
                        (true, Some(d), Some(k)) => format!("{d}-{k}"),
                        (_, _, Some(k)) => k.to_string(),
                        _ => (n + 1).to_string(),
                    };
                    let subtitle = if tr.artist != self.albums[a].artist {
                        tr.artist.clone()
                    } else {
                        String::new()
                    };
                    let mut item = self.track_item(t, t as i32 + 1, number);
                    item.subtitle = subtitle.into();
                    item
                })
                .collect();
            ui.set_album_tracks(model(rows));
        } else {
            ui.set_album_open(false);
        }
    }

    fn songs_page(&mut self, ui: &MainWindow) {
        let q = ui.get_search().trim().to_lowercase();
        let mut idx: Vec<usize> = (0..self.tracks.len())
            .filter(|&i| {
                let t = &self.tracks[i];
                q.is_empty()
                    || q.split_whitespace().all(|w| {
                        t.title.to_lowercase().contains(w)
                            || t.artist.to_lowercase().contains(w)
                            || t.album.to_lowercase().contains(w)
                    })
            })
            .collect();
        idx.sort_by_key(|&i| self.tracks[i].title.to_lowercase());
        let rows: Vec<TrackItem> = idx
            .iter()
            .map(|&i| self.track_item(i, i as i32 + 1, String::new()))
            .collect();
        ui.set_songs_note(
            if q.is_empty() {
                format!("{} songs", self.tracks.len())
            } else {
                format!("{} of {} songs", idx.len(), self.tracks.len())
            }
            .into(),
        );
        self.shown_songs = idx;
        ui.set_songs(model(rows));
    }

    fn shows_page(&mut self, ui: &MainWindow) {
        let items: Vec<AlbumItem> = (0..self.shows.len()).map(|i| self.show_item(i)).collect();
        ui.set_shows(model(items));
        let new: usize = self.shows.iter().map(Show::new_episodes).sum();
        ui.set_shows_note(
            match self.shows.len() {
                0 => "Follow a show to hear its new episodes".to_owned(),
                n => format!("{n} show{} · {new} to hear", if n == 1 { "" } else { "s" }),
            }
            .into(),
        );
        if let Some(s) = self.open_show.filter(|&s| s < self.shows.len()) {
            ui.set_show(self.show_item(s));
            self.episodes(ui, s);
        } else {
            ui.set_show_open(false);
        }
    }

    fn episodes(&mut self, ui: &MainWindow, s: usize) {
        let current = match self.queue.get(self.at) {
            Some(Item::Episode { guid, .. }) => Some(guid.clone()),
            _ => None,
        };
        let year = chrono::Local::now().format("%Y").to_string();
        let show = &self.shows[s];
        let rows: Vec<EpisodeItem> = show
            .episodes
            .iter()
            .enumerate()
            .take(200)
            .map(|(i, e)| {
                let date = chrono::DateTime::from_timestamp(e.published, 0)
                    .map(|d| {
                        let local = d.with_timezone(&chrono::Local);
                        if local.format("%Y").to_string() == year {
                            local.format("%b %-d")
                        } else {
                            local.format("%b %-d, %Y")
                        }
                        .to_string()
                    })
                    .unwrap_or_default();
                let left = if e.position > 5.0 && e.seconds > 0.0 && !e.played {
                    format!(" · {} left", long(e.seconds - e.position))
                } else if e.seconds > 0.0 {
                    format!(" · {}", long(e.seconds))
                } else {
                    String::new()
                };
                let state = if e.file.as_ref().is_some_and(|f| f.is_file()) {
                    2
                } else if self.downloads.contains_key(&e.guid) {
                    1
                } else {
                    0
                };
                EpisodeItem {
                    id: i as i32 + 1,
                    title: e.title.clone().into(),
                    meta: format!("{date}{left}").to_uppercase().into(),
                    summary: e.summary.chars().take(300).collect::<String>().into(),
                    heard: if e.seconds > 0.0 {
                        (e.position / e.seconds).clamp(0.0, 1.0) as f32
                    } else {
                        0.0
                    },
                    state,
                    download: self.downloads.get(&e.guid).copied().unwrap_or(0.0),
                    played: e.played,
                    playing: current.as_deref() == Some(e.guid.as_str()),
                }
            })
            .collect();
        ui.set_episodes(model(rows));
    }

    fn now_playing(&mut self, ui: &MainWindow) {
        let Some(item) = self.queue.get(self.at).cloned() else {
            ui.set_has_track(false);
            ui.set_playing(false);
            return;
        };
        let Some(view) = self.item_view(&item, 0) else {
            ui.set_has_track(false);
            return;
        };
        ui.set_has_track(true);
        ui.set_np(view);
        ui.set_is_episode(matches!(item, Item::Episode { .. }));
        ui.set_shuffle(self.settings.shuffle);
        ui.set_repeat(self.settings.repeat);
        ui.set_volume(self.player.volume());
        let upcoming: Vec<Item> = self
            .queue
            .iter()
            .skip(self.at + 1)
            .take(100)
            .cloned()
            .collect();
        let rows: Vec<TrackItem> = upcoming
            .iter()
            .enumerate()
            .filter_map(|(k, it)| {
                let mut v = self.item_view(it, (self.at + 1 + k) as i32 + 1)?;
                v.playing = false;
                Some(v)
            })
            .collect();
        ui.set_queue(model(rows));
        self.progress(ui);
    }

    /// The position, often.
    fn progress(&self, ui: &MainWindow) {
        let pos = self.player.position();
        let len = self.player.duration().unwrap_or_default();
        ui.set_playing(self.player.is_playing());
        ui.set_position(if len.is_zero() {
            0.0
        } else {
            (pos.as_secs_f64() / len.as_secs_f64()).clamp(0.0, 1.0) as f32
        });
        ui.set_pos_text(clock(pos).into());
        ui.set_len_text(if len.is_zero() {
            "".into()
        } else {
            clock(len).into()
        });
        ui.set_sleep_note(match self.sleep {
            None => "".into(),
            Some(Sleep::EndOfTrack) => "Stopping after this one".into(),
            Some(Sleep::At(t)) => format!(
                "Stopping in {}",
                clock(t.saturating_duration_since(Instant::now()) + Duration::from_millis(999))
            )
            .into(),
        });
    }

    fn settings_page(&self, ui: &MainWindow) {
        let dir = self.music_dir().display().to_string();
        let home = std::env::var("HOME").unwrap_or_default();
        ui.set_music_dir(
            if !home.is_empty() && dir.starts_with(&home) {
                format!("~{}", &dir[home.len()..])
            } else {
                dir
            }
            .into(),
        );
        ui.set_library_note(
            if self.scanning {
                "Looking through it…".to_owned()
            } else {
                format!(
                    "{} songs in {} albums",
                    self.tracks.len(),
                    self.albums.len()
                )
            }
            .into(),
        );
        let files: Vec<&PathBuf> = self
            .shows
            .iter()
            .flat_map(|s| s.episodes.iter().filter_map(|e| e.file.as_ref()))
            .filter(|f| f.is_file())
            .collect();
        let bytes: u64 = files
            .iter()
            .filter_map(|f| std::fs::metadata(f).ok())
            .map(|m| m.len())
            .sum();
        ui.set_downloads_note(
            match files.len() {
                0 => "No episodes downloaded.".to_owned(),
                n => format!(
                    "{n} episode{} downloaded · {} MB",
                    if n == 1 { "" } else { "s" },
                    (bytes + 500_000) / 1_000_000
                ),
            }
            .into(),
        );
    }

    // ---- playing ----

    /// Remembers where the episode that's playing got to.
    fn keep_place(&mut self) {
        if let Some(Item::Episode { feed, guid }) = self.queue.get(self.at).cloned()
            && let Some((s, e)) = self.find_episode(&feed, &guid)
        {
            let pos = self.player.position().as_secs_f64();
            let ep = &mut self.shows[s].episodes[e];
            if self.player.finished() {
                ep.played = true;
                ep.position = 0.0;
            } else if pos > 1.0 {
                ep.position = pos;
            }
        }
    }

    /// Loads queue item `at` and, if `play`, plays it.
    fn load(&mut self, ui: &MainWindow, at: usize, play: bool, start: f64) -> bool {
        self.keep_place();
        let Some(item) = self.queue.get(at).cloned() else {
            return false;
        };
        let path = match &item {
            Item::Song(p) => Some(p.clone()),
            Item::Episode { feed, guid } => self
                .find_episode(feed, guid)
                .and_then(|(s, e)| self.shows[s].episodes[e].file.clone())
                .filter(|f| f.is_file()),
        };
        let Some(path) = path else {
            self.toast(ui, "That file isn't there any more");
            return false;
        };
        self.at = at;
        match self.player.open(&path) {
            Ok(()) => {
                let start = match (&item, start) {
                    (Item::Episode { feed, guid }, s) if s <= 0.0 => self
                        .find_episode(feed, guid)
                        .map(|(si, ei)| self.shows[si].episodes[ei].position)
                        .unwrap_or(0.0),
                    (_, s) => s,
                };
                if start > 1.0 {
                    let _ = self
                        .player
                        .seek(Duration::from_secs_f64((start - 2.0).max(0.0)));
                }
                if play {
                    self.player.play();
                }
                self.save_settings();
                self.save_shows(ui);
                self.refresh(ui);
                true
            }
            Err(e) => {
                self.toast(ui, format!("Couldn't play it: {e}"));
                false
            }
        }
    }

    /// Plays `items` from `start`, shuffled when asked.
    fn play_list(&mut self, ui: &MainWindow, items: Vec<Item>, start: usize, shuffle: bool) {
        if items.is_empty() {
            return;
        }
        self.unshuffled = items.clone();
        self.settings.shuffle = shuffle;
        let mut q = items;
        if shuffle {
            let first = q.remove(start.min(q.len() - 1));
            shuffle_in_place(&mut q);
            if start > 0 || !matches!(first, Item::Song(_)) {
                q.insert(0, first);
            } else {
                // "Shuffle" from the top: any song may come first.
                q.push(first);
                shuffle_in_place(&mut q);
            }
            self.queue = q;
            self.load(ui, 0, true, 0.0);
        } else {
            self.queue = q;
            self.load(ui, start, true, 0.0);
        }
    }

    fn advance(&mut self, ui: &MainWindow, by_user: bool) {
        if !by_user && self.settings.repeat == 2 {
            self.load(ui, self.at, true, 0.0);
            return;
        }
        if self.at + 1 < self.queue.len() {
            self.load(ui, self.at + 1, true, 0.0);
        } else if self.settings.repeat == 1
            && !self.queue.is_empty()
            && matches!(self.queue[0], Item::Song(_))
        {
            self.load(ui, 0, true, 0.0);
        } else {
            // The end: stay on the last one, stopped at its start.
            self.keep_place();
            let at = self.at;
            self.load(ui, at, false, 0.0);
        }
    }

    // ---- background work ----

    fn scan(&mut self) {
        if self.scanning {
            return;
        }
        self.scanning = true;
        let dir = self.music_dir();
        let cache = self.tracks.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let t2 = tx.clone();
            let tracks = library::scan(&dir, &cache, move |d, n| {
                let _ = t2.send(Msg::Scanning(d, n));
            });
            let _ = tx.send(Msg::Scanned(tracks));
        });
    }

    fn fetch(&self, feed: String, new: bool) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = podcasts::fetch_text(&feed).and_then(|xml| podcasts::parse(&feed, &xml));
            let _ = tx.send(Msg::Feed { new, result });
        });
    }

    fn fetch_art(&self, show: &Show) {
        if show.image_url.is_empty() || show.image_file.as_ref().is_some_and(|f| f.is_file()) {
            return;
        }
        let (url, feed, tx) = (show.image_url.clone(), show.feed.clone(), self.tx.clone());
        let file = self.data.join("Artwork").join(podcasts::file_key(&feed));
        std::thread::spawn(move || {
            if podcasts::download(&url, &file, |_| {}).is_ok() {
                let _ = tx.send(Msg::Art { feed, file });
            }
        });
    }

    fn download(&mut self, ui: &MainWindow, s: usize, e: usize) {
        let show = &self.shows[s];
        let ep = &show.episodes[e];
        if self.downloads.contains_key(&ep.guid) {
            return;
        }
        let file = self
            .data
            .join("Episodes")
            .join(podcasts::file_key(&show.feed))
            .join(format!(
                "{}.{}",
                podcasts::file_key(&ep.guid),
                podcasts::extension(&ep.url)
            ));
        let (url, feed, guid, tx) = (
            ep.url.clone(),
            show.feed.clone(),
            ep.guid.clone(),
            self.tx.clone(),
        );
        self.downloads.insert(guid.clone(), 0.0);
        std::thread::spawn(move || {
            let t2 = tx.clone();
            let g2 = guid.clone();
            let mut last = 0.0;
            let result = podcasts::download(&url, &file, |f| {
                if f - last >= 0.02 || f >= 1.0 {
                    last = f;
                    let _ = t2.send(Msg::Progress {
                        guid: g2.clone(),
                        fraction: f,
                    });
                }
            })
            .map(|()| file);
            let _ = tx.send(Msg::Downloaded { feed, guid, result });
        });
        self.episodes(ui, s);
    }

    fn handle(&mut self, ui: &MainWindow, msg: Msg) {
        match msg {
            Msg::Scanning(d, n) => {
                ui.set_albums_note(format!("Looking through your music… {d} of {n}").into());
            }
            Msg::Scanned(tracks) => {
                self.scanning = false;
                library::save_cache(&self.data.join("library.json"), &tracks);
                self.tracks = tracks;
                self.albums = library::albums(&self.tracks);
                self.covers.retain(|k, _| k.starts_with("show:"));
                if self.open_album.is_some_and(|a| a >= self.albums.len()) {
                    self.open_album = None;
                }
                self.refresh(ui);
            }
            Msg::Feed { new, result } => {
                ui.set_busy(false);
                match result {
                    Ok(show) => {
                        let at = self.shows.iter().position(|s| s.feed == show.feed);
                        match at {
                            Some(i) => {
                                let merged = podcasts::merge(&self.shows[i], show);
                                if new {
                                    self.toast(ui, format!("You follow {} already", merged.title));
                                }
                                self.shows[i] = merged;
                            }
                            None => {
                                self.toast(ui, format!("Following {}", show.title));
                                self.shows.push(show);
                                self.open_show = Some(self.shows.len() - 1);
                                ui.set_show_open(true);
                                ui.set_feed_url("".into());
                            }
                        }
                        let i = self.shows.len() - 1;
                        let target = at.unwrap_or(i);
                        self.shows[target].refreshed = chrono::Utc::now().timestamp();
                        let s = self.shows[target].clone();
                        self.fetch_art(&s);
                        self.save_shows(ui);
                        self.shows_page(ui);
                    }
                    Err(e) => {
                        if new {
                            self.toast(ui, e);
                        }
                    }
                }
            }
            Msg::Progress { guid, fraction } => {
                self.downloads.insert(guid, fraction);
                if let Some(s) = self.open_show
                    && ui.get_show_open()
                {
                    self.episodes(ui, s);
                }
            }
            Msg::Downloaded { feed, guid, result } => {
                self.downloads.remove(&guid);
                match result {
                    Ok(file) => {
                        if let Some((s, e)) = self.find_episode(&feed, &guid) {
                            self.shows[s].episodes[e].file = Some(file);
                            self.save_shows(ui);
                        }
                        if self.play_when_ready.as_deref() == Some(guid.as_str()) {
                            self.play_when_ready = None;
                            self.queue = vec![Item::Episode { feed, guid }];
                            self.unshuffled = self.queue.clone();
                            self.load(ui, 0, true, 0.0);
                        }
                    }
                    Err(e) => self.toast(ui, e),
                }
                self.refresh(ui);
            }
            Msg::Art { feed, file } => {
                if let Some(s) = self.shows.iter_mut().find(|s| s.feed == feed) {
                    s.image_file = Some(file);
                }
                self.covers.remove(&format!("show:{feed}"));
                self.save_shows(ui);
                self.shows_page(ui);
                self.now_playing(ui);
            }
        }
    }
}

fn load_image(path: &std::path::Path) -> Option<Image> {
    // Artwork files may have no extension: the format is read from the file.
    let img = perox_ui::image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let img = if img.width() > 600 || img.height() > 600 {
        img.thumbnail(600, 600)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    );
    Some(Image::from_rgba8(buf))
}

/// Fisher–Yates with a small generator seeded from the clock.
fn shuffle_in_place<T>(v: &mut [T]) {
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1)
        | 1;
    for i in (1..v.len()).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        v.swap(i, (seed % (i as u64 + 1)) as usize);
    }
}

impl MainWindowHandlers for App {
    fn page_changed(&mut self, ui: &MainWindow, _index: i32) {
        self.refresh(ui);
    }

    // ---- music ----

    fn album_clicked(&mut self, ui: &MainWindow, id: i32) {
        self.open_album = usize::try_from(id - 1)
            .ok()
            .filter(|&a| a < self.albums.len());
        ui.set_album_open(self.open_album.is_some());
        self.albums_page(ui);
    }

    fn play_album(&mut self, ui: &MainWindow, shuffled: bool) {
        let tracks: Vec<usize> = match self.open_album.filter(|_| ui.get_album_open()) {
            Some(a) => self.albums[a].tracks.clone(),
            None => self.albums.iter().flat_map(|a| a.tracks.clone()).collect(),
        };
        let items = tracks
            .iter()
            .map(|&t| Item::Song(self.tracks[t].path.clone()))
            .collect();
        self.play_list(ui, items, 0, shuffled);
    }

    fn album_track_clicked(&mut self, ui: &MainWindow, id: i32) {
        let Some(a) = self.open_album else { return };
        let tracks = self.albums[a].tracks.clone();
        let start = tracks.iter().position(|&t| t as i32 + 1 == id).unwrap_or(0);
        let items = tracks
            .iter()
            .map(|&t| Item::Song(self.tracks[t].path.clone()))
            .collect();
        let shuffle = self.settings.shuffle;
        self.play_list(ui, items, start, shuffle);
    }

    fn song_clicked(&mut self, ui: &MainWindow, id: i32) {
        let shown = self.shown_songs.clone();
        let start = shown.iter().position(|&t| t as i32 + 1 == id).unwrap_or(0);
        let items = shown
            .iter()
            .map(|&t| Item::Song(self.tracks[t].path.clone()))
            .collect();
        let shuffle = self.settings.shuffle;
        self.play_list(ui, items, start, shuffle);
    }

    fn search_changed(&mut self, ui: &MainWindow) {
        self.songs_page(ui);
    }

    // ---- podcasts ----

    fn show_clicked(&mut self, ui: &MainWindow, id: i32) {
        self.open_show = usize::try_from(id - 1)
            .ok()
            .filter(|&s| s < self.shows.len());
        ui.set_show_open(self.open_show.is_some());
        self.shows_page(ui);
    }

    fn add_feed(&mut self, ui: &MainWindow) {
        let mut url = ui.get_feed_url().trim().to_owned();
        if url.is_empty() {
            self.toast(ui, "Paste the show's feed address first");
            return;
        }
        if !url.contains("://") && !url.starts_with('/') {
            url = format!("https://{url}");
        }
        ui.set_busy(true);
        self.fetch(url, true);
    }

    fn refresh_feeds(&mut self, ui: &MainWindow) {
        if self.shows.is_empty() {
            return;
        }
        for s in &self.shows {
            self.fetch(s.feed.clone(), false);
        }
        self.toast(ui, "Looking for new episodes…");
    }

    fn unsubscribe(&mut self, ui: &MainWindow) {
        let Some(s) = self.open_show else { return };
        if self.armed.is_none_or(|t| t.elapsed().as_secs() > 5) {
            self.armed = Some(Instant::now());
            self.toast(
                ui,
                "Press Unsubscribe again to stop following it (its downloads go too)",
            );
            return;
        }
        self.armed = None;
        let show = self.shows.remove(s);
        if self
            .queue
            .iter()
            .any(|i| matches!(i, Item::Episode { feed, .. } if *feed == show.feed))
        {
            self.player.stop();
            self.queue.clear();
            self.at = 0;
        }
        let _ = std::fs::remove_dir_all(
            self.data
                .join("Episodes")
                .join(podcasts::file_key(&show.feed)),
        );
        self.open_show = None;
        ui.set_show_open(false);
        self.save_shows(ui);
        self.toast(ui, format!("Stopped following {}", show.title));
        self.refresh(ui);
    }

    fn episode_clicked(&mut self, ui: &MainWindow, id: i32) {
        let Some(s) = self.open_show else { return };
        let Some(e) = usize::try_from(id - 1)
            .ok()
            .filter(|&e| e < self.shows[s].episodes.len())
        else {
            return;
        };
        let ep = &self.shows[s].episodes[e];
        let item = Item::Episode {
            feed: self.shows[s].feed.clone(),
            guid: ep.guid.clone(),
        };
        if self.queue.get(self.at) == Some(&item) {
            self.player.toggle();
            self.progress(ui);
            return;
        }
        if ep.file.as_ref().is_some_and(|f| f.is_file()) {
            if ep.played {
                self.shows[s].episodes[e].played = false;
                self.shows[s].episodes[e].position = 0.0;
            }
            self.queue = vec![item];
            self.unshuffled = self.queue.clone();
            self.load(ui, 0, true, 0.0);
        } else {
            self.play_when_ready = Some(ep.guid.clone());
            self.toast(ui, "Downloading: it plays when it's ready");
            self.download(ui, s, e);
        }
    }

    fn episode_download(&mut self, ui: &MainWindow, id: i32) {
        let Some(s) = self.open_show else { return };
        if let Some(e) = usize::try_from(id - 1)
            .ok()
            .filter(|&e| e < self.shows[s].episodes.len())
        {
            self.download(ui, s, e);
        }
    }

    fn episode_mark(&mut self, ui: &MainWindow, id: i32) {
        let Some(s) = self.open_show else { return };
        if let Some(ep) = usize::try_from(id - 1)
            .ok()
            .and_then(|e| self.shows[s].episodes.get_mut(e))
        {
            ep.played = !ep.played;
            ep.position = 0.0;
        }
        self.save_shows(ui);
        self.shows_page(ui);
    }

    // ---- the controls ----

    fn toggle_play(&mut self, ui: &MainWindow) {
        if self.player.path().is_none() {
            if !self.queue.is_empty() {
                let at = self.at;
                self.load(ui, at, true, 0.0);
            }
            return;
        }
        if self.player.finished() {
            let _ = self.player.seek(Duration::ZERO);
            self.player.play();
        } else {
            self.player.toggle();
        }
        if !self.player.is_playing() {
            self.keep_place();
            self.save_settings();
            self.save_shows(ui);
        }
        self.progress(ui);
    }

    fn next(&mut self, ui: &MainWindow) {
        self.advance(ui, true);
    }

    fn previous(&mut self, ui: &MainWindow) {
        if self.player.position() > Duration::from_secs(3) || self.at == 0 {
            let _ = self.player.seek(Duration::ZERO);
            self.progress(ui);
        } else {
            let playing = self.player.is_playing();
            self.load(ui, self.at - 1, playing, 0.0);
        }
    }

    fn seek(&mut self, ui: &MainWindow, value: f32) {
        if let Some(len) = self.player.duration() {
            let _ = self.player.seek(len.mul_f32(value.clamp(0.0, 1.0)));
            self.keep_place();
            self.progress(ui);
        }
    }

    fn skip(&mut self, ui: &MainWindow, seconds: i32) {
        let _ = self.player.skip(seconds as i64);
        self.progress(ui);
    }

    fn toggle_shuffle(&mut self, ui: &MainWindow) {
        self.settings.shuffle = !self.settings.shuffle;
        let current = self.queue.get(self.at).cloned();
        if self.settings.shuffle {
            self.unshuffled = self.queue.clone();
            let mut rest: Vec<Item> = self.queue.split_off((self.at + 1).min(self.queue.len()));
            shuffle_in_place(&mut rest);
            self.queue.extend(rest);
        } else if !self.unshuffled.is_empty() {
            self.queue = self.unshuffled.clone();
            self.at = current
                .and_then(|c| self.queue.iter().position(|i| *i == c))
                .unwrap_or(0);
        }
        self.save_settings();
        self.now_playing(ui);
    }

    fn cycle_repeat(&mut self, ui: &MainWindow) {
        self.settings.repeat = (self.settings.repeat + 1) % 3;
        self.toast(
            ui,
            ["Repeat is off", "Repeating the list", "Repeating this song"]
                [self.settings.repeat as usize],
        );
        self.save_settings();
        self.now_playing(ui);
    }

    fn volume_changed(&mut self, ui: &MainWindow) {
        self.player.set_volume(ui.get_volume());
        self.save_settings();
    }

    fn queue_clicked(&mut self, ui: &MainWindow, id: i32) {
        if let Ok(at) = usize::try_from(id - 1) {
            self.load(ui, at, true, 0.0);
        }
    }

    fn sleep(&mut self, ui: &MainWindow) {
        let mins = |m: u64| Some(Sleep::At(Instant::now() + Duration::from_secs(m * 60)));
        // Off, 15, 30, 60 minutes, the end of this one, off.
        let (next, note) = match self.sleep {
            None => (mins(15), "Sleep in 15 minutes"),
            Some(Sleep::At(t)) => {
                let left = t.saturating_duration_since(Instant::now()).as_secs();
                if left > 45 * 60 {
                    (Some(Sleep::EndOfTrack), "Sleep at the end of this one")
                } else if left > 20 * 60 {
                    (mins(60), "Sleep in an hour")
                } else {
                    (mins(30), "Sleep in 30 minutes")
                }
            }
            Some(Sleep::EndOfTrack) => (None, "Sleep timer off"),
        };
        self.sleep = next;
        self.toast(ui, note);
        self.progress(ui);
    }

    // ---- settings ----

    fn choose_music(&mut self, ui: &MainWindow) {
        let Some(dir) = perox_ui::files::folder(ui, "Where's your music?") else {
            return;
        };
        self.settings.music_dir = Some(dir);
        self.save_settings();
        self.tracks.clear();
        self.albums.clear();
        self.covers.clear();
        self.open_album = None;
        self.scan();
        self.refresh(ui);
    }

    fn rescan(&mut self, ui: &MainWindow) {
        self.scan();
        self.refresh(ui);
    }

    fn load_sample(&mut self, ui: &MainWindow) {
        let dir = self.data.join("Sample Music");
        if let Err(e) = sample::write_music(&dir) {
            self.toast(ui, format!("Couldn't write the samples: {e}"));
            return;
        }
        if self
            .settings
            .music_dir
            .as_ref()
            .is_some_and(|d| !dir.starts_with(d))
        {
            self.toast(
                ui,
                "The sample songs are in the app's folder: Settings › Use … to hear them",
            );
        }
        let feed = sample::write_podcast(
            &self.data.join("Sample Podcast"),
            chrono::Local::now().date_naive(),
        );
        if let Ok(feed) = feed
            && !self
                .shows
                .iter()
                .any(|s| s.feed == feed.display().to_string())
        {
            self.fetch(feed.display().to_string(), false);
        }
        self.scan();
        self.refresh(ui);
    }

    fn delete_downloads(&mut self, ui: &MainWindow) {
        if !ui.get_delete_armed() {
            ui.set_delete_armed(true);
            self.armed = Some(Instant::now());
            return;
        }
        ui.set_delete_armed(false);
        if matches!(self.queue.get(self.at), Some(Item::Episode { .. })) {
            self.keep_place();
            self.player.stop();
            self.queue.clear();
        }
        for s in &mut self.shows {
            for e in &mut s.episodes {
                e.file = None;
            }
        }
        let _ = std::fs::remove_dir_all(self.data.join("Episodes"));
        self.save_shows(ui);
        self.toast(ui, "Downloads deleted");
        self.refresh(ui);
    }

    fn tick(&mut self, ui: &MainWindow) {
        while let Ok(msg) = self.rx.try_recv() {
            self.handle(ui, msg);
        }
        if self.player.path().is_none() {
            return;
        }
        if self.player.finished() && ui.get_playing() {
            // It came to its end.
            self.keep_place();
            if self.sleep == Some(Sleep::EndOfTrack) {
                self.sleep = None;
                self.player.pause();
                self.save_shows(ui);
            } else if matches!(self.queue.get(self.at), Some(Item::Episode { .. })) {
                self.save_shows(ui);
                let at = self.at;
                self.load(ui, at, false, 0.0);
            } else {
                self.advance(ui, false);
            }
        }
        if let Some(Sleep::At(t)) = self.sleep
            && Instant::now() >= t
        {
            self.sleep = None;
            self.player.pause();
            self.keep_place();
            self.save_shows(ui);
            self.toast(ui, "Good night");
        }
        if self.player.is_playing() && self.last_save.elapsed() > Duration::from_secs(10) {
            self.last_save = Instant::now();
            self.keep_place();
            self.save_settings();
            if matches!(self.queue.get(self.at), Some(Item::Episode { .. })) {
                self.save_shows(ui);
            }
        }
        self.progress(ui);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = perox_ui::data_dir("Music Player");
    let _ = std::fs::create_dir_all(&data);
    let first_run = !data.join("settings.json").exists();
    let mut settings: Settings = std::fs::read_to_string(data.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if first_run {
        settings.volume = 0.8;
    }
    let ui = MainWindow::new()?;
    let (tx, rx) = channel();
    let tracks = library::load_cache(&data.join("library.json"));
    let mut player = audio::Player::new();
    player.set_volume(settings.volume);
    let mut app = App {
        albums: library::albums(&tracks),
        tracks,
        shows: podcasts::load(&data.join("podcasts.json")),
        data,
        settings,
        player,
        queue: Vec::new(),
        unshuffled: Vec::new(),
        at: 0,
        covers: HashMap::new(),
        open_album: None,
        open_show: None,
        shown_songs: Vec::new(),
        tx,
        rx,
        scanning: false,
        downloads: HashMap::new(),
        play_when_ready: None,
        sleep: None,
        last_save: Instant::now(),
        armed: None,
    };
    if first_run {
        app.load_sample(&ui);
        // The samples are on disk now; read them before the window shows.
        while app.scanning {
            if let Ok(msg) = app.rx.recv_timeout(Duration::from_secs(30)) {
                app.handle(&ui, msg);
            } else {
                break;
            }
        }
        if let Some(a) = app.albums.first() {
            let items = a
                .tracks
                .iter()
                .map(|&t| Item::Song(app.tracks[t].path.clone()))
                .collect();
            app.queue = items;
            app.unshuffled = app.queue.clone();
            app.load(&ui, 0, false, 0.0);
        }
    } else {
        // Where it was: the last thing playing, paused at its place, and a fresh look at
        // the music folder and the feeds.
        if let Some((item, pos)) = app.settings.last.clone() {
            let saved = std::mem::take(&mut app.settings.queue);
            let at = app.settings.at;
            if saved.get(at) == Some(&item) {
                app.queue = saved;
                app.load(&ui, at, false, pos);
            } else {
                app.queue = vec![item];
                app.load(&ui, 0, false, pos);
            }
            app.unshuffled = app.queue.clone();
        }
        app.scan();
        for s in &app.shows {
            app.fetch(s.feed.clone(), false);
        }
    }
    // `--page podcasts` opens on a page; `--album 2`, `--show 1` open one; `--now` the
    // now-playing view.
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
    if let Some(n) = arg("--album").and_then(|n| n.parse::<i32>().ok()) {
        ui.set_page(0);
        app.album_clicked(&ui, n);
    }
    if let Some(n) = arg("--show").and_then(|n| n.parse::<i32>().ok()) {
        ui.set_page(2);
        app.show_clicked(&ui, n);
    }
    if args.iter().any(|a| a == "--now") {
        ui.set_np_open(true);
    }
    app.refresh(&ui);
    if first_run {
        app.toast(
            &ui,
            "Welcome! These are sample songs: choose your music folder in Settings.",
        );
    }
    ui.connect(app);
    ui.run()?;
    Ok(())
}
