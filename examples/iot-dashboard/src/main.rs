//! IoT Dashboard: tiles for the readings and switches of an MQTT broker (Mosquitto,
//! EMQX, HiveMQ, Home Assistant's): values with their recent history, gauges, switches
//! and sliders that send commands, text. Limits raise alerts and notifications. An
//! explorer shows every topic live and publishes. A demo home works without a broker.
//!
//! A PeroxIDE showcase sample. The window (`ui/main_window.slint`) and its parts
//! (`ui/parts/`) were made in PeroxIDE's form designer; each `callback` the window
//! declares is a method of `MainWindowHandlers` below. `BUILDING.md` tells how.

mod dash;
mod demo;
mod link;

perox_ui::include_ui!();

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, ModelRc, VecModel};

use dash::{History, Kind, Tile};
use link::{Broker, Event, Link, now_ms};

const PAGES: [&str; 4] = ["dashboard", "explorer", "alerts", "settings"];
const COLORS: [u32; 8] = [
    0x0284c7, 0x14b8a6, 0x22c55e, 0xf59e0b, 0xef4444, 0x8b5cf6, 0xec4899, 0x64748b,
];

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn rgb(v: u32) -> slint::Color {
    slint::Color::from_argb_encoded(0xff00_0000 | v)
}

/// `just now`, `12 s ago`, `5 min ago`, `2 h ago`.
fn ago(ms: i64) -> String {
    let s = (now_ms() - ms).max(0) / 1000;
    match s {
        0..2 => "just now".into(),
        2..60 => format!("{s} s ago"),
        60..3600 => format!("{} min ago", s / 60),
        3600..86400 => format!("{} h ago", s / 3600),
        _ => format!("{} d ago", s / 86400),
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    demo: bool,
    broker: Broker,
    tiles: Vec<Tile>,
}

#[derive(Debug, Clone, Default)]
struct Seen {
    payload: String,
    count: u64,
    at: i64,
    retain: bool,
    qos: u8,
    history: History,
}

#[derive(Debug, Clone)]
struct Alert {
    text: String,
    topic: String,
    at: i64,
    active: bool,
}

enum Conn {
    Off,
    Demo(demo::Home),
    Broker(Link),
}

struct App {
    settings: Settings,
    path: PathBuf,
    conn: Conn,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    status: (i32, String),
    topics: BTreeMap<String, Seen>,
    topic_ids: Vec<String>,
    /// Per tile: its value history and whether it's past a limit.
    tile_hist: HashMap<usize, History>,
    tile_alert: HashMap<usize, bool>,
    alerts: Vec<Alert>,
    editing: Option<usize>,
    last_demo: Instant,
    last_shown: Instant,
    changed: bool,
    armed: Option<Instant>,
    /// No notifications (while `--warm` runs the demo forward).
    quiet: bool,
}

impl App {
    fn toast(&self, ui: &MainWindow, msg: impl Into<String>) {
        ui.set_toast("".into());
        ui.set_toast(msg.into().into());
    }

    fn save(&self, ui: &MainWindow) {
        let text = serde_json::to_string_pretty(&self.settings).unwrap_or_default();
        let tmp = self.path.with_extension("tmp");
        if std::fs::write(&tmp, text)
            .and_then(|()| std::fs::rename(&tmp, &self.path))
            .is_err()
        {
            self.toast(ui, "Couldn't save the settings");
        }
    }

    fn set_status(&mut self, ui: &MainWindow, kind: i32, text: impl Into<String>) {
        self.status = (kind, text.into());
        ui.set_status_kind(kind);
        ui.set_status(self.status.1.clone().into());
    }

    // ---- connecting ----

    fn start(&mut self, ui: &MainWindow) {
        self.conn = Conn::Off;
        self.topics.clear();
        self.tile_hist.clear();
        let (tx, rx) = channel();
        self.tx = tx;
        self.rx = rx;
        if self.settings.demo {
            let mut home = demo::Home::new();
            for e in home.retained() {
                let _ = self.tx.send(e);
            }
            self.conn = Conn::Demo(home);
            self.set_status(ui, 1, "Connected to the demo home");
        } else {
            match Link::open(&self.settings.broker, self.tx.clone()) {
                Ok(l) => {
                    self.conn = Conn::Broker(l);
                    let host = self.settings.broker.host.clone();
                    self.set_status(ui, 2, format!("Connecting to {host}…"));
                }
                Err(e) => {
                    self.set_status(ui, 0, "Not connected");
                    ui.set_settings_error(e.into());
                }
            }
        }
        ui.set_demo(self.settings.demo);
    }

    fn send(&mut self, ui: &MainWindow, topic: &str, payload: &str, retain: bool) {
        match &mut self.conn {
            Conn::Demo(home) => {
                for e in home.receive(topic, payload) {
                    let _ = self.tx.send(e);
                }
            }
            Conn::Broker(l) => {
                if let Err(e) = l.publish(topic, payload, retain) {
                    self.toast(ui, e);
                }
            }
            Conn::Off => self.toast(ui, "Not connected: connect in Settings first"),
        }
    }

    fn take(&mut self, ui: &MainWindow, e: Event) {
        match e {
            Event::Connected => {
                let host = self.settings.broker.host.clone();
                self.set_status(ui, 1, format!("Connected to {host}"));
            }
            Event::Retrying(why) => {
                self.set_status(ui, 0, format!("Not connected: {why}. Trying again…"));
            }
            Event::Message {
                topic,
                payload,
                retain,
                qos,
            } => {
                let text = String::from_utf8(payload.clone())
                    .unwrap_or_else(|_| format!("<{} bytes of binary>", payload.len()));
                let s = self.topics.entry(topic.clone()).or_default();
                s.payload = text.clone();
                s.count += 1;
                s.at = now_ms();
                s.retain = retain;
                s.qos = qos;
                if let Some(x) = dash::parse_number(&text) {
                    s.history.push(x);
                }
                for (i, t) in self.settings.tiles.iter().enumerate() {
                    if t.topic != topic {
                        continue;
                    }
                    let Some(v) = t.pick(&text) else { continue };
                    if let Some(x) = dash::parse_number(&v) {
                        self.tile_hist.entry(i).or_default().push(x);
                        let past = t.alert(x);
                        let was = self.tile_alert.get(&i).copied().unwrap_or(false);
                        if let Some(limit) = &past
                            && !was
                        {
                            let msg =
                                format!("{} is {} {} ({limit})", t.title, dash::number(x), t.unit)
                                    .replace("  ", " ");
                            self.alerts.insert(
                                0,
                                Alert {
                                    text: msg.clone(),
                                    topic: topic.clone(),
                                    at: now_ms(),
                                    active: true,
                                },
                            );
                            self.alerts.truncate(200);
                            if !self.quiet {
                                let _ = perox_ui::notify::show("IoT Dashboard", &msg);
                            }
                        }
                        if past.is_none() && was {
                            for a in self.alerts.iter_mut().filter(|a| a.topic == topic) {
                                a.active = false;
                            }
                        }
                        self.tile_alert.insert(i, past.is_some());
                    }
                }
                self.changed = true;
            }
        }
    }

    // ---- what's shown ----

    fn show(&mut self, ui: &MainWindow) {
        self.show_tiles(ui);
        self.show_topics(ui);
        self.show_alerts(ui);
        self.changed = false;
        self.last_shown = Instant::now();
    }

    fn show_tiles(&mut self, ui: &MainWindow) {
        let mut newest = 0;
        let items: Vec<TileItem> = self
            .settings
            .tiles
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let seen = self.topics.get(&t.topic);
                let raw = seen.and_then(|s| t.pick(&s.payload));
                let x = raw.as_deref().and_then(dash::parse_number);
                let at = seen.map_or(0, |s| s.at);
                newest = newest.max(at);
                let stale = seen.is_none_or(|s| now_ms() - s.at > 10 * 60 * 1000);
                let value = match (t.kind, &raw, x) {
                    (_, None, _) => "–".to_owned(),
                    (Kind::Switch, Some(r), _) => if t.is_on(r) { "On" } else { "Off" }.to_owned(),
                    (Kind::Text, Some(r), _) => r.clone(),
                    (_, Some(_), Some(x)) => dash::number(x),
                    (_, Some(r), None) => r.chars().take(12).collect(),
                };
                let level = x.map_or(0.0, |x| t.level(x));
                let topic_note = if seen.is_some() {
                    format!("{} · {}", t.topic, ago(at))
                } else {
                    format!("{} · nothing yet", t.topic)
                };
                TileItem {
                    id: i as i32 + 1,
                    kind: t.kind.index(),
                    title: t.title.clone().into(),
                    value: value.into(),
                    unit: if raw.is_some() {
                        t.unit.clone()
                    } else {
                        String::new()
                    }
                    .into(),
                    detail: topic_note.into(),
                    spark: self
                        .tile_hist
                        .get(&i)
                        .map(|h| h.spark((t.high - t.low) * 0.08))
                        .unwrap_or_default()
                        .into(),
                    arc: dash::arc(level).into(),
                    level: level as f32,
                    on: raw.as_deref().is_some_and(|r| t.is_on(r)),
                    color: rgb(t.color),
                    stale,
                    alert: self.tile_alert.get(&i).copied().unwrap_or(false),
                    low: dash::number(t.low).into(),
                    high: dash::number(t.high).into(),
                }
            })
            .collect();
        let n = items.len();
        ui.set_tiles(model(items));
        ui.set_dash_note(
            match (n, newest) {
                (0, _) => "No tiles yet".to_owned(),
                (n, 0) => format!(
                    "{n} tile{} · waiting for readings",
                    if n == 1 { "" } else { "s" }
                ),
                (n, t) => format!(
                    "{n} tile{} · updated {}",
                    if n == 1 { "" } else { "s" },
                    ago(t)
                ),
            }
            .into(),
        );
    }

    fn show_topics(&mut self, ui: &MainWindow) {
        let filter = ui.get_topic_filter().trim().to_lowercase();
        let selected = ui.get_sel_topic().to_string();
        self.topic_ids = self
            .topics
            .keys()
            .filter(|t| {
                filter.is_empty()
                    || t.to_lowercase().contains(&filter)
                    || (filter.contains(['+', '#']) && dash::matches(&filter, t))
            })
            .cloned()
            .collect();
        let now = now_ms();
        let rows: Vec<TopicItem> = self
            .topic_ids
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let s = &self.topics[t];
                TopicItem {
                    id: i as i32 + 1,
                    topic: t.clone().into(),
                    payload: s
                        .payload
                        .replace('\n', " ")
                        .chars()
                        .take(120)
                        .collect::<String>()
                        .into(),
                    meta: format!("{} · {}", s.count, ago(s.at).replace(" ago", "")).into(),
                    selected: *t == selected,
                    fresh: now - s.at < 3000,
                }
            })
            .collect();
        let msgs: u64 = self.topics.values().map(|s| s.count).sum();
        ui.set_topics_note(
            format!(
                "{} topic{} · {msgs} message{}",
                self.topics.len(),
                if self.topics.len() == 1 { "" } else { "s" },
                if msgs == 1 { "" } else { "s" }
            )
            .into(),
        );
        ui.set_topics(model(rows));
        if let Some(s) = self.topics.get(&selected) {
            let pretty = serde_json::from_str::<serde_json::Value>(&s.payload)
                .ok()
                .filter(|v| v.is_object() || v.is_array())
                .and_then(|v| serde_json::to_string_pretty(&v).ok())
                .unwrap_or_else(|| s.payload.clone());
            ui.set_sel_payload(pretty.chars().take(4000).collect::<String>().into());
            ui.set_sel_meta(
                format!(
                    "{}QoS {} · {} messages · {}",
                    if s.retain { "Retained · " } else { "" },
                    s.qos,
                    s.count,
                    ago(s.at)
                )
                .into(),
            );
        }
    }

    fn show_alerts(&self, ui: &MainWindow) {
        let rows: Vec<AlertItem> = self
            .alerts
            .iter()
            .map(|a| {
                let when = chrono::DateTime::from_timestamp_millis(a.at)
                    .map(|d| {
                        d.with_timezone(&chrono::Local)
                            .format("%b %-d, %H:%M")
                            .to_string()
                    })
                    .unwrap_or_default();
                AlertItem {
                    text: a.text.clone().into(),
                    meta: format!("{when} · {}", a.topic).into(),
                    active: a.active,
                }
            })
            .collect();
        let active = self.alerts.iter().filter(|a| a.active).count();
        ui.set_alerts_note(
            match active {
                0 => "Every reading is inside its limits".to_owned(),
                1 => "1 reading past its limit".to_owned(),
                n => format!("{n} readings past their limits"),
            }
            .into(),
        );
        ui.set_alerts(model(rows));
    }

    fn show_settings(&self, ui: &MainWindow) {
        let b = &self.settings.broker;
        ui.set_demo(self.settings.demo);
        ui.set_host(b.host.clone().into());
        ui.set_port(b.port.to_string().into());
        ui.set_tls(b.tls);
        ui.set_user(b.user.clone().into());
        ui.set_password(b.password.clone().into());
        ui.set_client_id(b.client_id.clone().into());
        ui.set_subscribe(b.subscribe.join(", ").into());
        ui.set_ca_name(
            b.ca_file
                .as_ref()
                .and_then(|f| f.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
                .into(),
        );
    }

    // ---- the tile sheet ----

    fn open_sheet(&mut self, ui: &MainWindow, tile: Option<usize>, start: Tile) {
        self.editing = tile;
        let t = tile
            .and_then(|i| self.settings.tiles.get(i).cloned())
            .unwrap_or(start);
        ui.set_t_existing(tile.is_some());
        ui.set_t_kind(t.kind.index());
        ui.set_t_title(t.title.into());
        ui.set_t_topic(t.topic.into());
        ui.set_t_field(t.field.into());
        ui.set_t_unit(t.unit.into());
        ui.set_t_low(dash::number(t.low).into());
        ui.set_t_high(dash::number(t.high).into());
        ui.set_t_command(t.command.into());
        ui.set_t_on(t.on.into());
        ui.set_t_off(t.off.into());
        ui.set_t_alert_above(t.alert_above.map(dash::number).unwrap_or_default().into());
        ui.set_t_alert_below(t.alert_below.map(dash::number).unwrap_or_default().into());
        ui.set_t_color(COLORS.iter().position(|c| *c == t.color).unwrap_or(0) as i32);
        ui.set_t_error("".into());
        ui.set_delete_armed(false);
        ui.set_sheet(true);
    }
}

fn optional_number(s: &str) -> Result<Option<f64>, ()> {
    let t = s.trim();
    if t.is_empty() {
        Ok(None)
    } else {
        dash::parse_number(t).map(Some).ok_or(())
    }
}

impl MainWindowHandlers for App {
    fn page_changed(&mut self, ui: &MainWindow, index: i32) {
        if index == 3 {
            self.show_settings(ui);
        }
        self.show(ui);
    }

    fn tile_toggled(&mut self, ui: &MainWindow, id: i32) {
        let Some(t) = usize::try_from(id - 1)
            .ok()
            .and_then(|i| self.settings.tiles.get(i))
            .cloned()
        else {
            return;
        };
        let now_on = self
            .topics
            .get(&t.topic)
            .and_then(|s| t.pick(&s.payload))
            .is_some_and(|v| t.is_on(&v));
        let payload = if now_on { t.off.clone() } else { t.on.clone() };
        self.send(ui, t.command_topic(), &payload, false);
    }

    fn tile_set(&mut self, ui: &MainWindow, id: i32, value: f32) {
        let Some(t) = usize::try_from(id - 1)
            .ok()
            .and_then(|i| self.settings.tiles.get(i))
            .cloned()
        else {
            return;
        };
        let x = t.low + (t.high - t.low) * value as f64;
        let payload = if (t.high - t.low).abs() >= 10.0 {
            format!("{}", x.round())
        } else {
            dash::number(x)
        };
        self.send(ui, t.command_topic(), &payload, false);
    }

    fn tile_edit(&mut self, ui: &MainWindow, id: i32) {
        if let Ok(i) = usize::try_from(id - 1) {
            self.open_sheet(ui, Some(i), Tile::default());
        }
    }

    fn add_tile(&mut self, ui: &MainWindow) {
        let color = COLORS[self.settings.tiles.len() % COLORS.len()];
        self.open_sheet(
            ui,
            None,
            Tile {
                color,
                ..Default::default()
            },
        );
    }

    fn save_tile(&mut self, ui: &MainWindow) {
        let title = ui.get_t_title().trim().to_owned();
        let topic = ui.get_t_topic().trim().to_owned();
        if topic.is_empty() {
            ui.set_t_error("Say which topic it shows.".into());
            return;
        }
        if topic.contains(['+', '#']) {
            ui.set_t_error("A tile shows one topic: no + or # in it.".into());
            return;
        }
        let num = |s: slint::SharedString, what: &str| {
            optional_number(&s).map_err(|()| format!("{what} must be a number."))
        };
        let parsed = (|| -> Result<_, String> {
            Ok((
                num(ui.get_t_low(), "Low")?.unwrap_or(0.0),
                num(ui.get_t_high(), "High")?.unwrap_or(100.0),
                num(ui.get_t_alert_above(), "Alert above")?,
                num(ui.get_t_alert_below(), "Alert below")?,
            ))
        })();
        let (low, high, above, below) = match parsed {
            Ok(v) => v,
            Err(e) => {
                ui.set_t_error(e.into());
                return;
            }
        };
        if high <= low {
            ui.set_t_error("High must be more than Low.".into());
            return;
        }
        let tile = Tile {
            kind: Kind::from_index(ui.get_t_kind()),
            title: if title.is_empty() {
                topic.rsplit('/').next().unwrap_or(&topic).to_owned()
            } else {
                title
            },
            topic,
            field: ui.get_t_field().trim().to_owned(),
            unit: ui.get_t_unit().trim().to_owned(),
            low,
            high,
            command: ui.get_t_command().trim().to_owned(),
            on: ui.get_t_on().trim().to_owned(),
            off: ui.get_t_off().trim().to_owned(),
            alert_above: above,
            alert_below: below,
            color: COLORS
                .get(ui.get_t_color() as usize)
                .copied()
                .unwrap_or(COLORS[0]),
        };
        match self.editing {
            Some(i) if i < self.settings.tiles.len() => {
                self.settings.tiles[i] = tile;
                self.tile_alert.remove(&i);
            }
            _ => self.settings.tiles.push(tile),
        }
        ui.set_sheet(false);
        self.save(ui);
        // Its history from what's been seen.
        self.tile_hist.clear();
        for (i, t) in self.settings.tiles.iter().enumerate() {
            if t.field.is_empty()
                && let Some(s) = self.topics.get(&t.topic)
            {
                self.tile_hist.insert(i, s.history.clone());
            }
        }
        self.show(ui);
    }

    fn delete_tile(&mut self, ui: &MainWindow) {
        if !ui.get_delete_armed() {
            ui.set_delete_armed(true);
            return;
        }
        if let Some(i) = self.editing.filter(|&i| i < self.settings.tiles.len()) {
            self.settings.tiles.remove(i);
            self.tile_hist.clear();
            self.tile_alert.clear();
        }
        ui.set_sheet(false);
        self.save(ui);
        self.show(ui);
    }

    fn close_sheet(&mut self, ui: &MainWindow) {
        ui.set_sheet(false);
    }

    fn filter_changed(&mut self, ui: &MainWindow) {
        self.show_topics(ui);
    }

    fn topic_clicked(&mut self, ui: &MainWindow, id: i32) {
        if let Some(t) = usize::try_from(id - 1)
            .ok()
            .and_then(|i| self.topic_ids.get(i))
            .cloned()
        {
            ui.set_sel_topic(t.clone().into());
            ui.set_pub_topic(t.into());
            self.show_topics(ui);
        }
    }

    fn tile_from_topic(&mut self, ui: &MainWindow) {
        let topic = ui.get_sel_topic().to_string();
        let Some(s) = self.topics.get(&topic) else {
            return;
        };
        // A number: a value tile; ON/OFF: a switch; JSON: its first number; else text.
        let mut t = Tile {
            topic: topic.clone(),
            color: COLORS[self.settings.tiles.len() % COLORS.len()],
            ..Default::default()
        };
        t.title = topic
            .rsplit('/')
            .next()
            .unwrap_or(&topic)
            .replace(['_', '-'], " ");
        if let Some(c) = t.title.get(..1) {
            t.title = c.to_uppercase() + &t.title[1..];
        }
        let p = s.payload.trim();
        if p.eq_ignore_ascii_case("on") || p.eq_ignore_ascii_case("off") {
            t.kind = Kind::Switch;
        } else if dash::parse_number(p).is_some() {
            t.kind = Kind::Value;
        } else if let Ok(serde_json::Value::Object(m)) =
            serde_json::from_str::<serde_json::Value>(p)
        {
            if let Some((k, _)) = m.iter().find(|(_, v)| v.is_number()) {
                t.field = k.clone();
            } else {
                t.kind = Kind::Text;
            }
        } else {
            t.kind = Kind::Text;
        }
        if let Some(h) = s.history.points.iter().copied().reduce(f64::max)
            && t.kind == Kind::Value
        {
            t.high = (h * 1.5).max(1.0).ceil();
        }
        ui.set_page(0);
        self.open_sheet(ui, None, t);
    }

    fn publish(&mut self, ui: &MainWindow) {
        let topic = ui.get_pub_topic().trim().to_owned();
        if topic.is_empty() || topic.contains(['+', '#']) {
            self.toast(ui, "Say a topic to send to (no + or #)");
            return;
        }
        let payload = ui.get_pub_payload().to_string();
        let retain = ui.get_pub_retain();
        self.send(ui, &topic, &payload, retain);
        self.toast(ui, format!("Sent to {topic}"));
    }

    fn clear_alerts(&mut self, ui: &MainWindow) {
        self.alerts.retain(|a| a.active);
        self.show_alerts(ui);
    }

    fn connect(&mut self, ui: &MainWindow) {
        ui.set_settings_error("".into());
        let (host, port, tls) = link::parse_address(&ui.get_host(), &ui.get_port(), ui.get_tls());
        if host.is_empty() {
            ui.set_settings_error("Say which broker: its host name or address.".into());
            return;
        }
        let subscribe: Vec<String> = ui
            .get_subscribe()
            .split(',')
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        self.settings.broker = Broker {
            host,
            port,
            tls,
            user: ui.get_user().trim().to_owned(),
            password: ui.get_password().to_string(),
            client_id: ui.get_client_id().trim().to_owned(),
            subscribe: if subscribe.is_empty() {
                vec!["#".into()]
            } else {
                subscribe
            },
            ca_file: self.settings.broker.ca_file.clone(),
        };
        self.settings.demo = false;
        self.save(ui);
        self.show_settings(ui);
        self.start(ui);
        self.show(ui);
    }

    fn choose_ca(&mut self, ui: &MainWindow) {
        let filters = [("Certificate (PEM)", &["pem", "crt", "cer"][..])];
        if let Some(f) = perox_ui::files::open(ui, "The broker's certificate authority", &filters) {
            self.settings.broker.ca_file = Some(f);
            self.save(ui);
            self.show_settings(ui);
        }
    }

    fn clear_ca(&mut self, ui: &MainWindow) {
        self.settings.broker.ca_file = None;
        self.save(ui);
        self.show_settings(ui);
    }

    fn disconnect(&mut self, ui: &MainWindow) {
        self.conn = Conn::Off;
        self.set_status(ui, 0, "Not connected");
    }

    fn use_demo(&mut self, ui: &MainWindow) {
        self.settings.demo = true;
        if self.settings.tiles.is_empty() {
            self.settings.tiles = dash::demo_tiles();
        }
        self.save(ui);
        self.start(ui);
        self.show(ui);
        self.toast(ui, "Using the demo home");
    }

    fn export_dashboard(&mut self, ui: &MainWindow) {
        let filters = [("Dashboard", &["json"][..])];
        let Some(path) =
            perox_ui::files::save(ui, "Save the dashboard", "dashboard.json", &filters)
        else {
            return;
        };
        let text = serde_json::to_string_pretty(&self.settings.tiles).unwrap_or_default();
        match std::fs::write(&path, text) {
            Ok(()) => self.toast(ui, "Saved"),
            Err(e) => self.toast(ui, format!("Couldn't save it: {e}")),
        }
    }

    fn import_dashboard(&mut self, ui: &MainWindow) {
        let filters = [("Dashboard", &["json"][..])];
        let Some(path) = perox_ui::files::open(ui, "Open a dashboard", &filters) else {
            return;
        };
        match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<Vec<Tile>>(&t).map_err(|e| e.to_string()))
        {
            Ok(tiles) => {
                let n = tiles.len();
                self.settings.tiles = tiles;
                self.tile_hist.clear();
                self.tile_alert.clear();
                self.save(ui);
                self.show(ui);
                self.toast(ui, format!("{n} tiles"));
            }
            Err(e) => self.toast(ui, format!("That isn't a dashboard file ({e})")),
        }
    }

    fn reset_dashboard(&mut self, ui: &MainWindow) {
        if !ui.get_delete_armed() || self.armed.is_none_or(|t| t.elapsed().as_secs() > 5) {
            ui.set_delete_armed(true);
            self.armed = Some(Instant::now());
            return;
        }
        ui.set_delete_armed(false);
        self.settings.tiles = if self.settings.demo {
            dash::demo_tiles()
        } else {
            Vec::new()
        };
        self.tile_hist.clear();
        self.tile_alert.clear();
        self.alerts.clear();
        self.save(ui);
        self.show(ui);
    }

    fn tick(&mut self, ui: &MainWindow) {
        if let Conn::Demo(home) = &mut self.conn
            && self.last_demo.elapsed().as_secs_f64() >= 2.0
        {
            let dt = self.last_demo.elapsed().as_secs_f64();
            self.last_demo = Instant::now();
            for e in home.step(dt) {
                let _ = self.tx.send(e);
            }
        }
        let mut n = 0;
        while let Ok(e) = self.rx.try_recv() {
            self.take(ui, e);
            n += 1;
            if n > 5000 {
                break;
            }
        }
        // Times ("3 s ago") move on even when nothing arrives.
        if self.changed || self.last_shown.elapsed().as_secs() >= 5 {
            self.show(ui);
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = perox_ui::data_dir("IoT Dashboard");
    let _ = std::fs::create_dir_all(&data);
    let path = data.join("settings.json");
    let first = !path.exists();
    let mut settings: Settings = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if first {
        settings.demo = true;
        settings.tiles = dash::demo_tiles();
        settings.broker = Broker {
            host: "test.mosquitto.org".into(),
            subscribe: vec!["home/#".into()],
            ..Default::default()
        };
    }
    let ui = MainWindow::new()?;
    let (tx, rx) = channel();
    let mut app = App {
        settings,
        path,
        conn: Conn::Off,
        tx,
        rx,
        status: (0, String::new()),
        topics: BTreeMap::new(),
        topic_ids: Vec::new(),
        tile_hist: HashMap::new(),
        tile_alert: HashMap::new(),
        alerts: Vec::new(),
        editing: None,
        last_demo: Instant::now(),
        last_shown: Instant::now(),
        changed: true,
        armed: None,
        quiet: false,
    };
    app.save(&ui);
    app.show_settings(&ui);
    app.start(&ui);
    // `--page explorer` opens on a page; `--warm 120` runs the demo home that many
    // seconds first, so the history has something in it.
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    if let Some(secs) = arg("--warm").and_then(|s| s.parse::<u32>().ok())
        && let Conn::Demo(home) = &mut app.conn
    {
        for _ in 0..secs / 2 {
            for e in home.step(2.0) {
                let _ = app.tx.send(e);
            }
        }
    }
    app.quiet = true;
    while let Ok(e) = app.rx.try_recv() {
        app.take(&ui, e);
    }
    app.quiet = false;
    if let Some(name) = arg("--page")
        && let Some(p) = PAGES.iter().position(|p| p.eq_ignore_ascii_case(&name))
    {
        ui.set_page(p as i32);
    }
    if let Some(t) = arg("--topic") {
        ui.set_sel_topic(t.clone().into());
        ui.set_pub_topic(t.into());
    }
    app.show(&ui);
    ui.connect(app);
    ui.run()?;
    Ok(())
}
