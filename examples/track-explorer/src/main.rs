//! Track Explorer: your GPX and FIT activities on a map, coloured by speed, heart rate
//! or height; the elevation profile, linked to the map; splits, heart-rate zones; and
//! the ground around a track in 3D from elevation data.
//!
//! A PeroxIDE showcase sample. The window (`ui/main_window.slint`) and its parts
//! (`ui/parts/`) were made in PeroxIDE's form designer; each `callback` the window
//! declares is a method of `MainWindowHandlers` below. `BUILDING.md` tells how.

mod draw;
mod fit;
mod gpx;
mod library;
mod sample;
mod terrain;
mod tiles;
mod track;

perox_ui::include_ui!();

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use perox_ui::canvas::Canvas;
use serde::{Deserialize, Serialize};
use slint::{Color, ComponentHandle, ModelRc, VecModel};

use draw::{Colour, View};
use library::Library;
use tiles::{Fetcher, Got, Key, Layer};
use track::{Sport, Track, clock};

const PAGES: [&str; 4] = ["activities", "map", "3d", "settings"];
const EXAGGERATE: [f64; 4] = [1.0, 1.5, 2.0, 3.0];

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn thousands(n: f64) -> String {
    let s = format!("{:.0}", n.abs());
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < -0.5 { format!("-{out}") } else { out }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    imperial: bool,
    max_hr: u16,
    tiles: bool,
    colour: i32,
    exaggerate: i32,
    last: Option<u64>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            imperial: false,
            max_hr: 185,
            tiles: true,
            colour: 1,
            exaggerate: 1,
            last: None,
        }
    }
}

impl Settings {
    fn dist(&self, m: f64) -> (String, &'static str) {
        if self.imperial {
            let mi = m / 1609.344;
            (format!("{mi:.1}"), "mi")
        } else if m < 1000.0 {
            (format!("{m:.0}"), "m")
        } else {
            (format!("{:.1}", m / 1000.0), "km")
        }
    }

    fn dist_text(&self, m: f64) -> String {
        let (v, u) = self.dist(m);
        format!("{v} {u}")
    }

    fn height(&self, m: f64) -> String {
        if self.imperial {
            format!("{} ft", thousands(m * 3.28084))
        } else {
            format!("{} m", thousands(m))
        }
    }

    fn split(&self) -> f64 {
        if self.imperial { 1609.344 } else { 1000.0 }
    }

    /// Pace (minutes a km or mile) on foot, speed on a bike.
    fn pace(&self, sport: Sport, metres: f64, secs: f64) -> String {
        if secs <= 0.0 || metres <= 0.0 {
            return "–".into();
        }
        if sport == Sport::Ride {
            let v = metres / secs * 3.6;
            if self.imperial {
                format!("{:.1} mph", v / 1.609_344)
            } else {
                format!("{v:.1} km/h")
            }
        } else {
            let per = secs / (metres / self.split());
            format!(
                "{} /{}",
                clock(per),
                if self.imperial { "mi" } else { "km" }
            )
        }
    }

    /// The zones' lower limits from zone 2 up: 60, 70, 80 and 90 % of the maximum.
    fn zone_bounds(&self) -> Vec<u16> {
        [0.6, 0.7, 0.8, 0.9]
            .iter()
            .map(|f| (self.max_hr as f64 * f).round() as u16)
            .collect()
    }
}

fn sport_kind(s: Sport) -> i32 {
    match s {
        Sport::Other => 0,
        Sport::Run => 1,
        Sport::Ride => 2,
        Sport::Hike => 3,
        Sport::Walk => 4,
    }
}

fn sport_colour(s: Sport) -> Color {
    match s {
        Sport::Run => Color::from_rgb_u8(249, 115, 22),
        Sport::Ride => Color::from_rgb_u8(37, 99, 235),
        Sport::Hike => Color::from_rgb_u8(13, 148, 136),
        Sport::Walk => Color::from_rgb_u8(147, 51, 234),
        Sport::Other => Color::from_rgb_u8(100, 116, 139),
    }
}

fn when(t: Option<f64>, long: bool) -> String {
    t.and_then(|t| chrono::DateTime::from_timestamp(t as i64, 0))
        .map(|d| {
            let d = d.with_timezone(&chrono::Local);
            d.format(if long {
                "%A, %B %-d, %Y · %H:%M"
            } else {
                "%a, %b %-d · %H:%M"
            })
            .to_string()
        })
        .unwrap_or_else(|| "No time recorded".into())
}

/// The activity on show, and what's worked out from it once.
struct Shown {
    id: u64,
    track: Track,
    cum: Vec<f64>,
    ele: Vec<Option<f64>>,
}

struct App {
    data: PathBuf,
    lib: Library,
    set: Settings,
    shown: Option<Shown>,
    view: Option<View>,
    map_tiles: draw::Tiles,
    ground: HashMap<Key, image::RgbaImage>,
    fetcher: Fetcher,
    online: Arc<AtomicBool>,
    /// While dragging: where the pointer went down and the view then.
    drag: Option<(f32, f32, View)>,
    wheel: f32,
    cursor: Option<usize>,
    map_dirty: bool,
    profile_dirty: bool,
    scene_dirty: bool,
    armed: Option<Instant>,
}

impl App {
    fn toast(&self, ui: &MainWindow, msg: impl Into<String>) {
        ui.set_toast("".into());
        ui.set_toast(msg.into().into());
    }

    fn save(&self, ui: &MainWindow) {
        let r = self.lib.save(&self.data).and_then(|()| {
            std::fs::write(
                self.data.join("settings.json"),
                serde_json::to_string_pretty(&self.set).map_err(std::io::Error::other)?,
            )
        });
        if let Err(e) = r {
            self.toast(ui, format!("Couldn't save: {e}"));
        }
    }

    fn tile_dir(&self) -> PathBuf {
        self.data.join("Tiles")
    }

    // ---- the list ----

    fn show_list(&self, ui: &MainWindow) {
        let items: Vec<ActivityItem> = self
            .lib
            .entries
            .iter()
            .map(|e| ActivityItem {
                id: e.id as i32,
                name: e.name.clone().into(),
                sport: e.sport.name().into(),
                kind: sport_kind(e.sport),
                color: sport_colour(e.sport),
                when: when(e.start, false).into(),
                distance: self.set.dist_text(e.distance).into(),
                time: clock(if e.moving > 0.0 { e.moving } else { e.elapsed }).into(),
                climb: format!("↑ {}", self.set.height(e.climb)).into(),
                selected: self.shown.as_ref().is_some_and(|s| s.id == e.id),
            })
            .collect();
        ui.set_activities(model(items));
        let n = self.lib.entries.len();
        let years: Vec<i32> = self
            .lib
            .entries
            .iter()
            .filter_map(|e| {
                e.start
                    .and_then(|t| chrono::DateTime::from_timestamp(t as i64, 0))
                    .map(|d| d.format("%Y").to_string().parse().unwrap_or(0))
            })
            .collect();
        let span = match (years.iter().min(), years.iter().max()) {
            (Some(a), Some(b)) if a != b => format!(" · {a}–{b}"),
            (Some(a), _) => format!(" · {a}"),
            _ => String::new(),
        };
        ui.set_list_note(format!("{n} activit{}{span}", if n == 1 { "y" } else { "ies" }).into());
        let since = chrono::Utc::now().timestamp() as f64 - 30.0 * 86_400.0;
        let (count, d, t, c) = self.lib.totals(since);
        let (dv, du) = self.set.dist(d);
        let climb = self.set.height(c);
        let (cv, cu) = climb.split_once(' ').unwrap_or((&climb, ""));
        ui.set_totals(model(vec![
            Stat {
                label: "Last 30 days".into(),
                value: count.to_string().into(),
                unit: if count == 1 { "activity" } else { "activities" }.into(),
            },
            Stat {
                label: "Distance".into(),
                value: dv.into(),
                unit: du.into(),
            },
            Stat {
                label: "Moving time".into(),
                value: clock(t).into(),
                unit: "".into(),
            },
            Stat {
                label: "Climb".into(),
                value: cv.into(),
                unit: cu.into(),
            },
        ]));
    }

    // ---- one activity ----

    fn open(&mut self, ui: &MainWindow, id: u64) {
        match self.lib.track(id) {
            Ok(track) => {
                let cum = track.cumulative();
                let ele = track.points.iter().map(|p| p.ele).collect();
                self.shown = Some(Shown {
                    id,
                    track,
                    cum,
                    ele,
                });
                self.set.last = Some(id);
                self.view = None;
                self.cursor = None;
                self.armed = None;
                ui.set_delete_armed(false);
                self.ground.clear();
                self.fetcher.forget_all();
                self.details(ui);
                self.want_ground();
                self.map_dirty = true;
                self.profile_dirty = true;
                self.scene_dirty = true;
                ui.set_has_track(true);
            }
            Err(e) => self.toast(ui, format!("Couldn't open it: {e}")),
        }
    }

    fn details(&self, ui: &MainWindow) {
        let Some(s) = &self.shown else { return };
        let t = &s.track;
        let st = t.stats();
        ui.set_t_name(t.name.clone().into());
        ui.set_t_note(format!("{} · {}", t.sport.name(), when(st.start, true)).into());
        let (dv, du) = self.set.dist(st.distance);
        let h = |m: f64| {
            let s = self.set.height(m);
            let (v, u) = s
                .split_once(' ')
                .map(|(a, b)| (a.to_owned(), b.to_owned()))
                .unwrap_or((s, String::new()));
            (v, u)
        };
        let mut stats = vec![Stat {
            label: "Distance".into(),
            value: dv.into(),
            unit: du.into(),
        }];
        if st.elapsed > 0.0 {
            stats.push(Stat {
                label: "Moving time".into(),
                value: clock(st.moving).into(),
                unit: "".into(),
            });
            let pace = self.set.pace(t.sport, st.distance, st.moving);
            let (pv, pu) = pace
                .split_once(' ')
                .map(|(a, b)| (a.to_owned(), b.to_owned()))
                .unwrap_or((pace, String::new()));
            stats.push(Stat {
                label: if t.sport == Sport::Ride {
                    "Average speed"
                } else {
                    "Average pace"
                }
                .into(),
                value: pv.into(),
                unit: pu.into(),
            });
            stats.push(Stat {
                label: "Elapsed time".into(),
                value: clock(st.elapsed).into(),
                unit: "".into(),
            });
        }
        let (cv, cu) = h(st.climb);
        stats.push(Stat {
            label: "Climb".into(),
            value: cv.into(),
            unit: cu.into(),
        });
        if let Some(top) = st.ele_max {
            let (v, u) = h(top);
            stats.push(Stat {
                label: "Highest point".into(),
                value: v.into(),
                unit: u.into(),
            });
        }
        if let Some(hr) = st.avg_hr {
            stats.push(Stat {
                label: "Average heart rate".into(),
                value: format!("{hr:.0}").into(),
                unit: "bpm".into(),
            });
        }
        if let Some(m) = st.max_hr {
            stats.push(Stat {
                label: "Highest heart rate".into(),
                value: m.to_string().into(),
                unit: "bpm".into(),
            });
        }
        if let Some(p) = st.avg_power {
            stats.push(Stat {
                label: "Average power".into(),
                value: format!("{p:.0}").into(),
                unit: "W".into(),
            });
        }
        if st.max_speed > 0.0 && t.sport == Sport::Ride {
            let v = st.max_speed * 3.6;
            let (v, u) = if self.set.imperial {
                (v / 1.609_344, "mph")
            } else {
                (v, "km/h")
            };
            stats.push(Stat {
                label: "Top speed".into(),
                value: format!("{v:.1}").into(),
                unit: u.into(),
            });
        }
        if stats.len() % 2 == 1 {
            stats.push(Stat {
                label: "Points".into(),
                value: thousands(t.points.len() as f64).into(),
                unit: "".into(),
            });
        }
        ui.set_stats(model(stats));
        // Zones, when there's heart rate.
        let bounds = self.set.zone_bounds();
        let secs = t.zones(&bounds);
        let total: f64 = secs.iter().sum();
        let names = [
            "Z1 Easy",
            "Z2 Steady",
            "Z3 Tempo",
            "Z4 Threshold",
            "Z5 Maximum",
        ];
        let colours = [
            (96, 165, 250),
            (52, 211, 153),
            (234, 179, 8),
            (249, 115, 22),
            (220, 38, 38),
        ];
        let zones: Vec<Zone> = if total > 0.0 {
            secs.iter()
                .enumerate()
                .map(|(i, s)| Zone {
                    name: names[i].into(),
                    range: match i {
                        0 => format!("below {}", bounds[0]),
                        4 => format!("{} and up", bounds[3]),
                        _ => format!("{}–{}", bounds[i - 1], bounds[i] - 1),
                    }
                    .into(),
                    time: clock(*s).into(),
                    share: (*s / total) as f32,
                    color: Color::from_rgb_u8(colours[i].0, colours[i].1, colours[i].2),
                })
                .collect()
        } else {
            Vec::new()
        };
        ui.set_zones(model(zones));
        // Splits: the bar's length is speed against the fastest split.
        let splits = t.splits(self.set.split());
        let speed = |s: &track::Split| s.time.filter(|&x| x > 0.0).map(|x| s.distance / x);
        let fastest = splits.iter().filter_map(speed).fold(0.0, f64::max);
        let items: Vec<SplitItem> = splits
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let last_part = i + 1 == splits.len() && s.distance < self.set.split() * 0.95;
                SplitItem {
                    n: if last_part {
                        format!("{:.1}", (i as f64) + s.distance / self.set.split())
                    } else {
                        (i + 1).to_string()
                    }
                    .into(),
                    pace: s
                        .time
                        .map(|x| self.set.pace(t.sport, s.distance, x))
                        .unwrap_or_else(|| self.set.dist_text(s.distance))
                        .into(),
                    climb: format!("+{}", self.set.height(s.climb)).into(),
                    hr: s.hr.map(|h| format!("{h:.0}")).unwrap_or_default().into(),
                    share: if fastest > 0.0 {
                        speed(s).map_or(0.0, |v| (v / fastest) as f32)
                    } else {
                        0.0
                    },
                }
            })
            .collect();
        ui.set_splits(model(items));
        ui.set_split_title(
            if self.set.imperial {
                "Splits per mile"
            } else {
                "Splits per kilometre"
            }
            .into(),
        );
        let (lo, hi) = (st.ele_min.unwrap_or(0.0), st.ele_max.unwrap_or(0.0));
        ui.set_ele_top(self.set.height(hi).into());
        ui.set_ele_bottom(self.set.height(lo).into());
        ui.set_dist_end(self.set.dist_text(st.distance).into());
        ui.set_cursor_note("".into());
        self.colour_note(ui);
    }

    fn colour(&self) -> Colour {
        match self.set.colour {
            1 => Colour::Speed,
            2 => Colour::HeartRate,
            3 => Colour::Height,
            _ => Colour::Plain,
        }
    }

    fn colour_note(&self, ui: &MainWindow) {
        let Some(s) = &self.shown else { return };
        let by = self.colour();
        let note = match draw::values(&s.track, by) {
            None if by != Colour::Plain => "Nothing recorded to colour by".to_owned(),
            None => String::new(),
            Some((_, lo, hi)) => match by {
                Colour::Speed => {
                    let (a, b, u) = if self.set.imperial {
                        (lo * 2.236_94, hi * 2.236_94, "mph")
                    } else {
                        (lo * 3.6, hi * 3.6, "km/h")
                    };
                    format!("Speed: blue {a:.1} → red {b:.1} {u}")
                }
                Colour::HeartRate => format!("Heart rate: blue {lo:.0} → red {hi:.0} bpm"),
                Colour::Height => format!(
                    "Height: blue {} → red {}",
                    self.set.height(lo),
                    self.set.height(hi)
                ),
                Colour::Plain => String::new(),
            },
        };
        ui.set_colour_note(note.into());
    }

    fn want_ground(&mut self) {
        if !self.set.tiles {
            return;
        }
        if let Some(a) = self.shown.as_ref().and_then(|s| terrain::area(&s.track)) {
            for k in terrain::tiles_for(a) {
                self.fetcher.want(k);
            }
        }
    }

    fn draw_map(&mut self, ui: &MainWindow) {
        let (w, h) = (ui.get_map_width(), ui.get_map_height());
        if w < 2.0 || h < 2.0 {
            return;
        }
        let t = self.shown.as_ref().map(|s| &s.track);
        if self.view.is_none() {
            self.view = t.and_then(|t| View::fit(t, w as f64, h as f64));
        }
        let Some(view) = self.view else { return };
        let mut c = Canvas::new(ui.window(), w, h);
        let missing = draw::map(
            &mut c,
            t,
            &view,
            &self.map_tiles,
            self.colour(),
            self.cursor,
            self.set.tiles,
        );
        ui.set_map_image(c.image());
        if self.set.tiles {
            for k in missing {
                self.fetcher.want(k);
            }
        }
        // Keep tiles near the zoom on show; let the rest go.
        if self.map_tiles.images.len() > 300 {
            let z = view.z;
            self.map_tiles.images.retain(|k, _| k.z.abs_diff(z) <= 1);
        }
    }

    fn draw_profile(&self, ui: &MainWindow) {
        let (w, h) = (ui.get_profile_width(), ui.get_profile_height());
        if w < 2.0 || h < 2.0 {
            return;
        }
        let mut c = Canvas::new(ui.window(), w, h);
        if let Some(s) = &self.shown {
            draw::profile(&mut c, &s.cum, &s.ele, self.cursor, false);
        }
        ui.set_profile_image(c.image());
    }

    fn build_scene(&mut self, ui: &MainWindow) {
        let Some(s) = &self.shown else { return };
        let k = EXAGGERATE[self.set.exaggerate.clamp(0, 3) as usize];
        let Some(sc) = terrain::build(&s.track, &self.ground, 160, k) else {
            return;
        };
        let v = ui.scene_view();
        v.clear();
        v.add(sc.ground);
        v.add(sc.line);
        v.set_grid(false);
        v.fit();
        v.look_from(30.0, 35.0);
        ui.set_scene_note(
            if sc.real {
                "Terrain from elevation data · drag to turn, scroll to zoom"
            } else if self.set.tiles {
                "Ground estimated from the track until the elevation data arrives"
            } else {
                "Ground estimated from the track (tiles are off in Settings)"
            }
            .into(),
        );
        self.scene_dirty = false;
    }
}

impl MainWindowHandlers for App {
    fn page_changed(&mut self, ui: &MainWindow, index: i32) {
        match index {
            0 => self.show_list(ui),
            1 => {
                self.map_dirty = true;
                self.profile_dirty = true;
            }
            2 => self.scene_dirty = true,
            _ => {
                let mb = tiles::cache_size(&self.tile_dir()) as f64 / 1e6;
                ui.set_cache_note(format!("Map and elevation tiles kept: {mb:.0} MB").into());
            }
        }
    }

    fn activity_clicked(&mut self, ui: &MainWindow, id: i32) {
        self.open(ui, id as u64);
        self.save(ui);
        self.show_list(ui);
        ui.set_page(1);
    }

    fn import_files(&mut self, ui: &MainWindow) {
        let Some(p) = perox_ui::files::open(
            ui,
            "Import an activity",
            &[("GPX or FIT", &["gpx", "fit", "GPX", "FIT"])],
        ) else {
            return;
        };
        match self.lib.import(&self.data, &p) {
            Ok((0, _)) => self.toast(ui, "It's already here"),
            Ok((n, _)) => {
                self.save(ui);
                self.show_list(ui);
                let first = self.lib.entries.iter().max_by_key(|e| e.id).map(|e| e.id);
                if let Some(id) = first {
                    self.open(ui, id);
                    ui.set_page(1);
                }
                self.toast(
                    ui,
                    if n == 1 {
                        "Imported".to_owned()
                    } else {
                        format!("Imported {n} activities")
                    },
                );
            }
            Err(e) => self.toast(ui, e),
        }
    }

    fn delete_activity(&mut self, ui: &MainWindow) {
        let Some(id) = self.shown.as_ref().map(|s| s.id) else {
            return;
        };
        if !self.armed.is_some_and(|t| t.elapsed().as_secs() < 5) {
            self.armed = Some(Instant::now());
            ui.set_delete_armed(true);
            return;
        }
        self.armed = None;
        ui.set_delete_armed(false);
        self.lib.remove(id);
        self.shown = None;
        self.set.last = None;
        ui.set_has_track(false);
        self.save(ui);
        self.show_list(ui);
        ui.set_page(0);
        self.toast(ui, "Deleted");
    }

    fn export_gpx(&mut self, ui: &MainWindow) {
        let Some(s) = &self.shown else { return };
        let name = format!("{}.gpx", s.track.name.replace(['/', '\\', ':'], "-"));
        let Some(to) = perox_ui::files::save(ui, "Save as GPX", &name, &[("GPX", &["gpx"])]) else {
            return;
        };
        match std::fs::write(&to, gpx::write(&s.track)) {
            Ok(()) => self.toast(ui, "Saved as GPX"),
            Err(e) => self.toast(ui, format!("Couldn't save it: {e}")),
        }
    }

    fn colour_changed(&mut self, ui: &MainWindow) {
        self.set.colour = ui.get_colour_by();
        self.colour_note(ui);
        self.map_dirty = true;
        self.save(ui);
    }

    fn map_pointer(&mut self, _ui: &MainWindow, kind: i32, x: f32, y: f32) {
        match (kind, self.view) {
            (0, Some(v)) => self.drag = Some((x, y, v)),
            (1, _) => {
                if let Some((x0, y0, v)) = self.drag {
                    self.view = Some(View {
                        cx: v.cx - (x - x0) as f64,
                        cy: v.cy - (y - y0) as f64,
                        ..v
                    });
                    self.map_dirty = true;
                }
            }
            _ => self.drag = None,
        }
    }

    fn map_wheel(&mut self, ui: &MainWindow, dy: f32, x: f32, y: f32) {
        // A wheel's notch is about 40-120 points; a trackpad sends many small ones.
        self.wheel += dy;
        if self.wheel.abs() >= 60.0 {
            let steps = if self.wheel > 0.0 { 1 } else { -1 };
            self.wheel = 0.0;
            self.map_zoom(ui, steps, x, y);
        }
    }

    fn map_zoom(&mut self, ui: &MainWindow, steps: i32, x: f32, y: f32) {
        if let Some(v) = self.view {
            self.view = Some(v.zoom(
                steps.clamp(-4, 4) as i8,
                x as f64,
                y as f64,
                ui.get_map_width() as f64,
                ui.get_map_height() as f64,
            ));
            self.map_dirty = true;
        }
    }

    fn map_fit(&mut self, _ui: &MainWindow) {
        self.view = None;
        self.map_dirty = true;
    }

    fn map_resized(&mut self, _ui: &MainWindow) {
        self.map_dirty = true;
    }

    fn profile_resized(&mut self, _ui: &MainWindow) {
        self.profile_dirty = true;
    }

    fn profile_hover(&mut self, ui: &MainWindow, x: f32) {
        let Some(s) = &self.shown else { return };
        let i = draw::profile_index(&s.cum, x as f64, ui.get_profile_width() as f64);
        if i == self.cursor {
            return;
        }
        self.cursor = i;
        if let Some(i) = i {
            let p = &s.track.points[i];
            let mut parts = vec![self.set.dist_text(s.cum[i])];
            if let Some(e) = p.ele {
                parts.push(self.set.height(e));
            }
            if let (Some(t0), Some(t)) = (s.track.points[0].time, p.time) {
                parts.push(clock(t - t0));
            }
            if let Some(h) = p.hr {
                parts.push(format!("{h} bpm"));
            }
            ui.set_cursor_note(parts.join(" · ").into());
        }
        self.map_dirty = true;
        self.profile_dirty = true;
    }

    fn profile_leave(&mut self, ui: &MainWindow) {
        self.cursor = None;
        ui.set_cursor_note("".into());
        self.map_dirty = true;
        self.profile_dirty = true;
    }

    fn scene_fit(&mut self, ui: &MainWindow) {
        let v = ui.scene_view();
        v.fit();
        v.look_from(30.0, 35.0);
    }

    fn spin_toggled(&mut self, ui: &MainWindow) {
        let on = !ui.get_spinning();
        ui.set_spinning(on);
        ui.scene_view().spin(if on { 12.0 } else { 0.0 });
    }

    fn exaggerate_changed(&mut self, ui: &MainWindow) {
        self.set.exaggerate = ui.get_exaggerate();
        self.scene_dirty = true;
        self.save(ui);
    }

    fn units_changed(&mut self, ui: &MainWindow) {
        self.set.imperial = ui.get_units() == 1;
        self.save(ui);
        self.show_list(ui);
        self.details(ui);
    }

    fn max_hr_changed(&mut self, ui: &MainWindow) {
        self.set.max_hr = ui.get_max_hr().clamp(120, 230) as u16;
        self.zones_note(ui);
        self.save(ui);
        self.details(ui);
    }

    fn tiles_toggled(&mut self, ui: &MainWindow) {
        self.set.tiles = ui.get_tiles_on();
        self.online.store(self.set.tiles, Ordering::Relaxed);
        self.fetcher.forget_all();
        self.want_ground();
        self.map_dirty = true;
        self.scene_dirty = true;
        self.save(ui);
    }

    fn clear_cache(&mut self, ui: &MainWindow) {
        let _ = std::fs::remove_dir_all(self.tile_dir());
        self.map_tiles.images.clear();
        self.fetcher.forget_all();
        ui.set_cache_note("Map and elevation tiles kept: 0 MB".into());
        self.toast(ui, "Tiles cleared: they're fetched again when needed");
    }

    fn load_sample(&mut self, ui: &MainWindow) {
        let dir = self.data.join("Samples");
        let now = chrono::Utc::now().timestamp() as f64;
        match sample::write(&dir, now) {
            Ok(files) => {
                let mut added = 0;
                for f in &files {
                    added += self.lib.import(&self.data, f).map(|r| r.0).unwrap_or(0);
                }
                let _ = std::fs::remove_dir_all(&dir);
                self.save(ui);
                self.show_list(ui);
                self.toast(
                    ui,
                    if added == 0 {
                        "The samples are already here".to_owned()
                    } else {
                        format!("Added {added} sample activities")
                    },
                );
            }
            Err(e) => self.toast(ui, format!("Couldn't make them: {e}")),
        }
    }

    fn tick(&mut self, ui: &MainWindow) {
        while let Ok(got) = self.fetcher.rx.try_recv() {
            match got {
                Got::Tile(k, img) => match k.layer {
                    Layer::Map => {
                        if let Some(p) = draw::pixmap(&img) {
                            self.map_tiles.images.insert(k, p);
                            self.map_dirty = true;
                        }
                    }
                    Layer::Terrain => {
                        self.ground.insert(k, img);
                        let done = self
                            .shown
                            .as_ref()
                            .and_then(|s| terrain::area(&s.track))
                            .map(terrain::tiles_for)
                            .is_some_and(|ks| ks.iter().all(|k| self.ground.contains_key(k)));
                        if done {
                            self.scene_dirty = true;
                        }
                    }
                },
                // Offline or refused: asked again next time it's needed.
                Got::Failed(k) => self.fetcher.forget(&k),
            }
        }
        let page = ui.get_page();
        if page == 1 && self.map_dirty {
            self.map_dirty = false;
            self.draw_map(ui);
        }
        if page == 1 && self.profile_dirty {
            self.profile_dirty = false;
            self.draw_profile(ui);
        }
        if page == 2 && self.scene_dirty {
            self.build_scene(ui);
        }
    }
}

impl App {
    fn zones_note(&self, ui: &MainWindow) {
        let b = self.set.zone_bounds();
        ui.set_zones_note(
            format!("Zones: below {}, {}–{}, {}–{}, {}–{}, {} and up (60, 70, 80 and 90 % of your maximum).", b[0], b[0], b[1] - 1, b[1], b[2] - 1, b[2], b[3] - 1, b[3]).into(),
        );
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = perox_ui::data_dir("Track Explorer");
    let _ = std::fs::create_dir_all(&data);
    let first = !data.join("library.json").exists();
    let set: Settings = std::fs::read_to_string(data.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    // `--offline 1`: no tiles fetched this time (for tests and screenshots).
    let online = Arc::new(AtomicBool::new(set.tiles && arg("--offline").is_none()));
    let ui = MainWindow::new()?;
    let mut app = App {
        fetcher: Fetcher::new(data.join("Tiles"), online.clone()),
        online,
        lib: Library::load(&data),
        data,
        set,
        shown: None,
        view: None,
        map_tiles: draw::Tiles {
            images: HashMap::new(),
        },
        ground: HashMap::new(),
        drag: None,
        wheel: 0.0,
        cursor: None,
        map_dirty: true,
        profile_dirty: true,
        scene_dirty: true,
        armed: None,
    };
    if first {
        app.load_sample(&ui);
        ui.set_toast("".into());
    }
    ui.set_units(if app.set.imperial { 1 } else { 0 });
    ui.set_max_hr(app.set.max_hr as i32);
    ui.set_tiles_on(app.set.tiles);
    ui.set_colour_by(app.set.colour);
    ui.set_exaggerate(app.set.exaggerate);
    app.zones_note(&ui);
    ui.set_has_track(false);
    // `--open 2` opens the second activity in the list; `--page map` a page;
    // `--size 390x844` the window's size; `--cursor 0.4` the profile's cursor that far in.
    if let Some((w, h)) = arg("--size").and_then(|s| {
        s.split_once('x')
            .map(|(w, h)| (w.parse::<f32>(), h.parse::<f32>()))
    }) && let (Ok(w), Ok(h)) = (w, h)
    {
        ui.window().set_size(slint::LogicalSize::new(w, h));
    }
    let open = arg("--open")
        .and_then(|n| n.parse::<usize>().ok())
        .and_then(|n| app.lib.entries.get(n.saturating_sub(1)))
        .map(|e| e.id)
        .or(app.set.last)
        .or(app.lib.entries.first().map(|e| e.id));
    if let Some(id) = open
        && app.lib.get(id).is_some()
    {
        app.open(&ui, id);
    }
    if let Some(f) = arg("--cursor").and_then(|f| f.parse::<f64>().ok())
        && let Some(s) = &app.shown
    {
        let i = s
            .cum
            .partition_point(|&c| c < f * s.cum.last().copied().unwrap_or(0.0))
            .min(s.cum.len().saturating_sub(1));
        app.cursor = Some(i);
    }
    app.show_list(&ui);
    if let Some(name) = arg("--page")
        && let Some(p) = PAGES.iter().position(|p| p.eq_ignore_ascii_case(&name))
    {
        ui.set_page(p as i32);
        app.page_changed(&ui, p as i32);
    }
    if first {
        app.toast(
            &ui,
            "Welcome! These are sample activities: import your own GPX or FIT files.",
        );
    }
    ui.scene_view().set_background(
        Color::from_rgb_u8(30, 41, 59),
        Color::from_rgb_u8(11, 18, 32),
    );
    ui.connect(app);
    ui.run()?;
    Ok(())
}
