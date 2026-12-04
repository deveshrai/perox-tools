//! Weather: current conditions, the next 24 hours and 7 days for saved places, with
//! warnings, an animated radar map, airport METARs and TAFs, and how today compares with
//! the last 20 years. Refreshes in the background.
//!
//! A PeroxIDE showcase sample. The window (`ui/main_window.slint`) and its parts
//! (`ui/parts/`) were made in PeroxIDE's form designer; each `callback` the window
//! declares is a method of `MainWindowHandlers` below. `BUILDING.md` tells how.
//!
//! Network calls run on threads; what they fetch goes into [`Shared`], and the window is
//! drawn from it on the UI thread.

mod api;
mod prefs;
mod radar;
mod wx;

perox_ui::include_ui!();

use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use chrono::{Datelike, Local, NaiveDate, Utc};
use serde_json::Value;
use slint::{
    ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel, Weak,
};

use prefs::{Prefs, Store};
use wx::Units;

/// What the threads fetch and the window shows.
#[derive(Default)]
struct Shared {
    prefs: Prefs,
    /// The selected place's forecast (Open-Meteo's JSON).
    forecast: Option<Value>,
    /// When it was fetched; `None` while it's only from the cache.
    fetched: Option<chrono::DateTime<Local>>,
    /// Why the last refresh failed, if it did.
    offline: Option<String>,
    /// US AQI and PM2.5.
    air: Option<(f64, f64)>,
    official: Vec<(String, String, i32)>,
    /// Each saved place's (temperature, code, day, UTC offset).
    currents: Vec<Option<(f64, i64, bool, i32)>>,
    results: Vec<api::Place>,
    metars: Vec<Value>,
    tafs: Vec<Value>,
    radar: Vec<(i64, SharedPixelBuffer<Rgba8Pixel>)>,
    radar_index: usize,
    radar_playing: bool,
    /// The place and zoom the radar is for.
    radar_for: Option<(String, u8)>,
    radar_note: String,
    /// The place the history is for, and the archive's JSON.
    history: Option<(String, Value)>,
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shared")
    }
}

type Sh = Arc<Mutex<Shared>>;

fn lock(sh: &Sh) -> MutexGuard<'_, Shared> {
    sh.lock().unwrap_or_else(PoisonError::into_inner)
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn rgb(v: u32) -> slint::Color {
    slint::Color::from_argb_encoded(0xff00_0000 | v)
}

fn key(p: &api::Place) -> String {
    format!("{:.3},{:.3}", p.lat, p.lon)
}

fn units(p: &Prefs) -> Units {
    Units {
        temp: p.unit_temp,
        wind: p.unit_wind,
        pressure: p.unit_pressure,
    }
}

/// Runs `f` on the UI thread with the window, if it's still open.
fn on_ui(ui: &Weak<MainWindow>, f: impl FnOnce(&MainWindow) + Send + 'static) {
    let _ = ui.upgrade_in_event_loop(move |ui| f(&ui));
}

// --- Drawing the window from Shared ---

fn render_places(ui: &MainWindow, sh: &Shared) {
    let u = units(&sh.prefs);
    let rows: Vec<Place> = sh
        .prefs
        .places
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let cur = sh.currents.get(i).copied().flatten();
            let (temp, cond, kind, time) = match cur {
                Some((t, code, day, off)) => {
                    let (kind, words) = wx::describe(code, day);
                    let local = Utc::now() + chrono::Duration::seconds(i64::from(off));
                    (
                        u.t(t),
                        words.to_owned(),
                        kind,
                        local.format("%H:%M").to_string(),
                    )
                }
                None => ("—".into(), p.region.clone(), 4, String::new()),
            };
            Place {
                name: p.name.clone().into(),
                region: p.region.clone().into(),
                temp: temp.into(),
                condition: cond.into(),
                kind,
                time: time.into(),
            }
        })
        .collect();
    ui.set_places(model(rows));
    ui.set_selected(sh.prefs.selected as i32);
}

fn status(sh: &Shared) -> String {
    match (&sh.offline, sh.fetched) {
        (Some(why), _) => format!("Offline: {why}"),
        (None, Some(t)) => {
            let mins = (Local::now() - t).num_minutes();
            if mins < 1 {
                "Updated just now".into()
            } else if mins < 60 {
                format!("Updated {mins} min ago")
            } else {
                format!("Updated at {}", t.format("%H:%M"))
            }
        }
        (None, None) => "Updating…".into(),
    }
}

fn render_overview(ui: &MainWindow, sh: &Shared) {
    ui.set_status(status(sh).into());
    let Some(place) = sh.prefs.places.get(sh.prefs.selected) else {
        ui.set_city("Add a place".into());
        ui.set_region("Search for a city on the left".into());
        ui.set_temp("".into());
        return;
    };
    ui.set_city(place.name.clone().into());
    ui.set_region(place.region.clone().into());
    let Some(fc) = sh.forecast.as_ref().and_then(wx::parse_forecast) else {
        ui.set_condition("Loading…".into());
        return;
    };
    let u = units(&sh.prefs);
    let local = Utc::now() + chrono::Duration::seconds(i64::from(fc.offset));
    ui.set_local_time(format!("{} · local time {}", place.name, local.format("%A %H:%M")).into());
    let (kind, words) = wx::describe(fc.code, fc.day);
    let (top, bottom) = wx::sky(kind);
    ui.set_sky_top(rgb(top));
    ui.set_sky_bottom(rgb(bottom));
    ui.set_kind(kind);
    ui.set_temp(u.t(fc.temp).into());
    ui.set_condition(words.into());
    ui.set_feels(format!("Feels like {}", u.t(fc.feels)).into());
    if let Some(d) = fc.days.first() {
        ui.set_high_low(format!("H {}  L {}", u.t(d.high), u.t(d.low)).into());
    }
    ui.set_summary(wx::summary(&fc, &u).into());

    // Alerts: official ones first, then the forecast's.
    let mut alerts: Vec<Alert> = Vec::new();
    if sh.prefs.official_alerts {
        alerts.extend(sh.official.iter().take(3).map(|(t, d, l)| Alert {
            title: t.clone().into(),
            detail: d.clone().into(),
            level: *l,
            source: "NOAA National Weather Service".into(),
        }));
    }
    alerts.extend(
        wx::derived_alerts(&fc, &u)
            .into_iter()
            .take(4 - alerts.len().min(4))
            .map(|(t, d, l)| Alert {
                title: t.into(),
                detail: d.into(),
                level: l,
                source: "From the forecast".into(),
            }),
    );
    ui.set_alerts(model(alerts));

    // The next 24 hours: a line through each hour, a cell every two.
    let temps: Vec<f64> = fc.hours.iter().take(25).map(|h| h.1).collect();
    ui.set_hour_line(wx::line(&temps).into());
    let hours: Vec<Hour> = fc
        .hours
        .iter()
        .take(24)
        .step_by(2)
        .enumerate()
        .map(|(i, (t, temp, rain, code, day))| Hour {
            time: if i == 0 {
                "Now".into()
            } else {
                t.format("%H").to_string().into()
            },
            temp: u.t(*temp).into(),
            kind: wx::describe(*code, *day).0,
            rain: if *rain >= 20.0 {
                format!("{rain:.0}%").into()
            } else {
                "".into()
            },
            now: i == 0,
        })
        .collect();
    ui.set_hours(model(hours));

    // The week, each day's range on the week's scale.
    let week: Vec<&wx::Day> = fc.days.iter().take(7).collect();
    let lo = week.iter().map(|d| d.low).fold(f64::MAX, f64::min);
    let hi = week.iter().map(|d| d.high).fold(f64::MIN, f64::max);
    let span = (hi - lo).max(1.0);
    let today = fc.time.date();
    let days: Vec<Day> = week
        .iter()
        .map(|d| Day {
            name: wx::day_name(d.date, today).into(),
            kind: wx::describe(d.code, true).0,
            rain: if d.rain_chance >= 10.0 {
                format!("{:.0}%", d.rain_chance).into()
            } else {
                "".into()
            },
            low: u.t(d.low).into(),
            high: u.t(d.high).into(),
            lo: ((d.low - lo) / span) as f32,
            hi: ((d.high - lo) / span) as f32,
            now: if d.date == today {
                ((fc.temp - lo) / span).clamp(0.0, 1.0) as f32
            } else {
                -1.0
            },
            summary: wx::describe(d.code, true).1.into(),
        })
        .collect();
    ui.set_days(model(days));

    // The details.
    let icons = ui.get_tiles();
    let icon = |i: usize| icons.row_data(i).map(|t| t.icon).unwrap_or_default();
    let trend = match fc.pressure_in_3h {
        Some(p) if p - fc.pressure > 1.0 => "Rising",
        Some(p) if fc.pressure - p > 1.0 => "Falling",
        Some(_) => "Steady",
        None => "",
    };
    let (sunrise, sunset) = fc
        .days
        .first()
        .map(|d| (d.sunrise.clone(), d.sunset.clone()))
        .unwrap_or_default();
    let tile = |i: usize, label: &str, value: String, detail: String| Tile {
        icon: icon(i),
        label: label.into(),
        value: value.into(),
        detail: detail.into(),
    };
    let tiles = vec![
        tile(
            0,
            "HUMIDITY",
            format!("{:.0}%", fc.humidity),
            format!("Dew point {}", u.t(fc.dew)),
        ),
        tile(
            1,
            "WIND",
            u.wind(fc.wind),
            format!(
                "From the {} · gusts {}",
                wx::compass(fc.wind_dir),
                u.wind(fc.gusts)
            ),
        ),
        tile(2, "PRESSURE", u.pressure(fc.pressure), trend.into()),
        tile(
            3,
            "UV INDEX",
            format!("{:.0}", fc.uv),
            format!(
                "{} · sunrise {sunrise}, sunset {sunset}",
                wx::uv_level(fc.uv)
            ),
        ),
        tile(
            4,
            "VISIBILITY",
            if fc.visibility >= 1000.0 {
                format!("{:.0} km", fc.visibility / 1000.0)
            } else {
                format!("{:.0} m", fc.visibility)
            },
            if fc.visibility >= 10_000.0 {
                "Clear".into()
            } else if fc.visibility >= 4000.0 {
                "Hazy".into()
            } else {
                "Poor".into()
            },
        ),
        match sh.air {
            Some((aqi, pm)) => tile(
                5,
                "AIR QUALITY",
                format!("{aqi:.0}"),
                format!("{} · PM2.5 {pm:.0} µg/m³", wx::aqi_level(aqi)),
            ),
            None => tile(5, "AIR QUALITY", "—".into(), "Not available here".into()),
        },
    ];
    ui.set_tiles(model(tiles));
}

fn render_radar(ui: &MainWindow, sh: &Shared) {
    ui.set_radar_frames(sh.radar.len().max(1) as i32);
    ui.set_radar_playing(sh.radar_playing);
    ui.set_radar_note(sh.radar_note.clone().into());
    if let Some((t, buf)) = sh.radar.get(sh.radar_index) {
        ui.set_radar(Image::from_rgba8(buf.clone()));
        ui.set_radar_frame(sh.radar_index as i32);
        let local = chrono::DateTime::from_timestamp(*t, 0).map(|d| d.with_timezone(&Local));
        let ago = (Utc::now().timestamp() - t) / 60;
        ui.set_radar_time(
            match local {
                Some(d) if ago <= 12 => format!("Now · {}", d.format("%H:%M")),
                Some(d) => format!("-{ago} min · {}", d.format("%H:%M")),
                None => String::new(),
            }
            .into(),
        );
    }
}

fn metar_card(m: Option<&Value>, id: &str, taf: Option<&Value>, u: &Units) -> Metar {
    let Some(m) = m else {
        return Metar {
            id: id.into(),
            name: "No report".into(),
            category: "—".into(),
            color: rgb(0x64748b),
            raw: format!("No METAR for {id}: is the code right? (ICAO, four letters: KSFO, EGLL)")
                .into(),
            ..Default::default()
        };
    };
    let num = |k: &str| {
        m[k].as_f64().or_else(|| {
            m[k].as_str()
                .and_then(|s| s.trim_end_matches('+').parse().ok())
        })
    };
    let vis = num("visib");
    let ceiling = m["clouds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| matches!(c["cover"].as_str(), Some("BKN" | "OVC" | "OVX")))
        .filter_map(|c| Some((c["cover"].as_str()?, c["base"].as_f64()?)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let (cat, color) = {
        let c = ceiling.map_or(f64::MAX, |c| c.1);
        let v = vis.unwrap_or(10.0);
        if c < 500.0 || v < 1.0 {
            ("LIFR", 0xd946ef)
        } else if c < 1000.0 || v < 3.0 {
            ("IFR", 0xef4444)
        } else if c <= 3000.0 || v <= 5.0 {
            ("MVFR", 0x3b82f6)
        } else {
            ("VFR", 0x22c55e)
        }
    };
    let thousands = |ft: f64| {
        let s = format!("{ft:.0}");
        if s.len() > 3 {
            format!("{},{}", &s[..s.len() - 3], &s[s.len() - 3..])
        } else {
            s
        }
    };
    let ceiling_text = match ceiling {
        Some((cover, base)) => format!(
            "{} at {} ft",
            if cover == "BKN" { "Broken" } else { "Overcast" },
            thousands(base)
        ),
        None => match m["clouds"].as_array().and_then(|c| c.first()) {
            Some(c) if c["base"].as_f64().is_some() => format!(
                "None ({} clouds at {} ft)",
                match c["cover"].as_str() {
                    Some("FEW") => "few",
                    Some("SCT") => "scattered",
                    _ => "some",
                },
                thousands(c["base"].as_f64().unwrap_or(0.0))
            ),
            _ => "None (clear)".into(),
        },
    };
    let wspd = num("wspd").unwrap_or(0.0);
    let wind = if wspd == 0.0 {
        "Calm".to_owned()
    } else {
        let dir = match m["wdir"].as_f64() {
            Some(d) => format!("{d:.0}°"),
            None => "Variable".into(),
        };
        let gust = num("wgst")
            .map(|g| format!(", gusts {g:.0} kt"))
            .unwrap_or_default();
        format!("{dir} at {wspd:.0} kt{gust}")
    };
    let age = m["obsTime"].as_i64().map_or(String::new(), |t| {
        let mins = (Utc::now().timestamp() - t) / 60;
        if mins < 60 {
            format!("{mins} min ago")
        } else {
            format!("{} h {} min ago", mins / 60, mins % 60)
        }
    });
    let altim = num("altim").unwrap_or(0.0);
    Metar {
        id: id.into(),
        name: m["name"].as_str().unwrap_or("").to_owned().into(),
        category: cat.into(),
        color: rgb(color),
        age: age.into(),
        wind: wind.into(),
        visibility: match m["visib"].as_str() {
            Some(s) => format!("{s} mi"),
            None => vis.map_or("—".into(), |v| {
                format!("{} mi", format!("{v:.1}").trim_end_matches(".0"))
            }),
        }
        .into(),
        ceiling: ceiling_text.into(),
        temp: match (num("temp"), num("dewp")) {
            (Some(t), Some(dp)) => format!("{} / dew {}", u.t(t), u.t(dp)),
            _ => "—".into(),
        }
        .into(),
        altimeter: if u.pressure == 1 {
            format!("{:.2} inHg", altim / 33.863_9)
        } else {
            format!("{altim:.0} hPa")
        }
        .into(),
        raw: m["rawOb"].as_str().unwrap_or("").to_owned().into(),
        taf: taf
            .and_then(|t| t["rawTAF"].as_str())
            .unwrap_or("")
            .to_owned()
            .into(),
    }
}

fn render_metars(ui: &MainWindow, sh: &Shared) {
    let u = units(&sh.prefs);
    let cards: Vec<Metar> = sh
        .prefs
        .airports
        .iter()
        .map(|id| {
            let m = sh
                .metars
                .iter()
                .find(|m| m["icaoId"].as_str() == Some(id.as_str()));
            let t = sh
                .tafs
                .iter()
                .find(|m| m["icaoId"].as_str() == Some(id.as_str()));
            metar_card(m, id, t, &u)
        })
        .collect();
    ui.set_metars(model(cards));
}

fn render_history(ui: &MainWindow, sh: &Shared) {
    let (Some(place), Some(fc)) = (
        sh.prefs.places.get(sh.prefs.selected),
        sh.forecast.as_ref().and_then(wx::parse_forecast),
    ) else {
        return;
    };
    let today = fc.time.date();
    ui.set_history_title(format!("{} over the last 20 years", today.format("%B %-d")).into());
    let Some((k, arch)) = &sh.history else {
        ui.set_years(model(Vec::new()));
        ui.set_history_facts(model(vec![Fact {
            label: "Loading the archive…".into(),
            value: "".into(),
        }]));
        return;
    };
    if *k != key(place) {
        return;
    }
    let u = units(&sh.prefs);
    let dl = &arch["daily"];
    let mut by_date = std::collections::HashMap::new();
    for (i, t) in dl["time"].as_array().into_iter().flatten().enumerate() {
        if let (Some(t), Some(hi), Some(lo)) = (
            t.as_str(),
            dl["temperature_2m_max"][i].as_f64(),
            dl["temperature_2m_min"][i].as_f64(),
        ) && let Ok(d) = NaiveDate::parse_from_str(t, "%Y-%m-%d")
        {
            by_date.insert(d, (hi, lo));
        }
    }
    let mut bars: Vec<(i32, f64, f64, bool)> = (today.year() - 19..today.year())
        .filter_map(|y| {
            by_date
                .get(&wx::same_day(today, y))
                .map(|(h, l)| (y, *h, *l, false))
        })
        .collect();
    if let Some(d) = fc.days.first() {
        bars.push((today.year(), d.high, d.low, true));
    }
    let lo = bars.iter().map(|b| b.2).fold(f64::MAX, f64::min) - 1.0;
    let hi = bars.iter().map(|b| b.1).fold(f64::MIN, f64::max) + 1.0;
    let span = (hi - lo).max(1.0);
    ui.set_years(model(
        bars.iter()
            .map(|(y, h, l, this)| Year {
                label: format!("'{:02}", y % 100).into(),
                high: ((h - lo) / span) as f32,
                low: ((l - lo) / span) as f32,
                text: u.t(*h).into(),
                this: *this,
            })
            .collect(),
    ));
    let past: Vec<&(i32, f64, f64, bool)> = bars.iter().filter(|b| !b.3).collect();
    let mut facts = Vec::new();
    let delta = |d: f64| if u.temp == 1 { d * 9.0 / 5.0 } else { d };
    if !past.is_empty() {
        let usual = past.iter().map(|b| b.1).sum::<f64>() / past.len() as f64;
        let warm = past.iter().max_by(|a, b| a.1.total_cmp(&b.1)).copied();
        let cold = past.iter().min_by(|a, b| a.2.total_cmp(&b.2)).copied();
        if let Some(d) = fc.days.first() {
            facts.push(Fact {
                label: "Today's high".into(),
                value: u.t(d.high).into(),
            });
            let diff = delta(d.high - usual);
            facts.push(Fact {
                label: "Against the usual high".into(),
                value: format!(
                    "{:+.1}° {}",
                    diff,
                    if diff >= 0.0 { "warmer" } else { "cooler" }
                )
                .into(),
            });
        }
        facts.push(Fact {
            label: format!("Usual high ({} years)", past.len()).into(),
            value: format!(
                "{:.1}°",
                delta(usual) + if u.temp == 1 { 32.0 } else { 0.0 }
            )
            .into(),
        });
        if let Some(w) = warm {
            facts.push(Fact {
                label: "Warmest on this date".into(),
                value: format!("{} ({})", u.t(w.1), w.0).into(),
            });
        }
        if let Some(c) = cold {
            facts.push(Fact {
                label: "Coldest night on this date".into(),
                value: format!("{} ({})", u.t(c.2), c.0).into(),
            });
        }
    }
    // The last 30 days in the archive against each date's usual.
    let last = by_date.keys().max().copied();
    if let Some(last) = last {
        let mut actual = Vec::new();
        let mut usual = Vec::new();
        for k in (0..30).rev() {
            let d = last - chrono::Duration::days(k);
            let Some((h, _)) = by_date.get(&d) else {
                continue;
            };
            let prior: Vec<f64> = (d.year() - 19..d.year())
                .filter_map(|y| by_date.get(&wx::same_day(d, y)).map(|v| v.0))
                .collect();
            if prior.is_empty() {
                continue;
            }
            actual.push(*h);
            usual.push(prior.iter().sum::<f64>() / prior.len() as f64);
        }
        if !actual.is_empty() {
            let (a, b) = wx::lines(&actual, &usual);
            ui.set_month_line(a.into());
            ui.set_normal_line(b.into());
            let diff = delta(
                actual.iter().zip(&usual).map(|(a, b)| a - b).sum::<f64>() / actual.len() as f64,
            );
            facts.push(Fact {
                label: format!(
                    "{} days to {}, against usual",
                    actual.len(),
                    last.format("%b %-d")
                )
                .into(),
                value: format!(
                    "{:+.1}° {}",
                    diff,
                    if diff >= 0.0 { "warmer" } else { "cooler" }
                )
                .into(),
            });
        }
    }
    ui.set_history_facts(model(facts));
}

fn render_all(ui: &MainWindow, sh: &Shared) {
    render_places(ui, sh);
    render_overview(ui, sh);
    render_metars(ui, sh);
    render_history(ui, sh);
    render_radar(ui, sh);
}

// --- Fetching (on threads) ---

/// The selected place's forecast, air quality and official alerts.
fn fetch_selected(ui: Weak<MainWindow>, sh: Sh, store: Store) {
    let (place, official) = {
        let s = lock(&sh);
        (
            s.prefs.places.get(s.prefs.selected).cloned(),
            s.prefs.official_alerts,
        )
    };
    let Some(place) = place else { return };
    on_ui(&ui, |ui| ui.set_busy(true));
    std::thread::spawn(move || {
        let agent = api::agent();
        let result = api::get_json(&agent, &api::forecast_url(&place));
        let air = api::get_json(&agent, &api::air_url(&place))
            .ok()
            .and_then(|v| {
                Some((
                    v["current"]["us_aqi"].as_f64()?,
                    v["current"]["pm2_5"].as_f64().unwrap_or(0.0),
                ))
            });
        let nws = if official {
            api::nws_url(&place)
                .and_then(|u| api::get_json(&agent, &u).ok())
                .map(|v| api::parse_nws(&v))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        {
            let mut s = lock(&sh);
            // Still the place on show?
            if s.prefs.places.get(s.prefs.selected).map(key) != Some(key(&place)) {
                return;
            }
            match result {
                Ok(v) => {
                    store.cache(&place, &v);
                    s.forecast = Some(v);
                    s.fetched = Some(Local::now());
                    s.offline = None;
                    s.air = air;
                    s.official = nws;
                }
                Err(e) => {
                    let since = s.fetched.map(|t| t.format("%H:%M").to_string());
                    s.offline = Some(match since {
                        Some(t) => format!("showing {t}'s forecast"),
                        None if s.forecast.is_some() => "showing the last forecast".into(),
                        None => e,
                    });
                }
            }
        }
        // A notification for each official alert not sent before (once, ever).
        let fresh = {
            let mut guard = lock(&sh);
            let s = &mut *guard;
            let mut fresh = Vec::new();
            for (title, text, _) in &s.official {
                let k = format!("{}|{title}", key(&place));
                if !s.prefs.notified.contains(&k) {
                    s.prefs.notified.push(k);
                    fresh.push((title.clone(), text.clone()));
                }
            }
            let over = s.prefs.notified.len().saturating_sub(100);
            s.prefs.notified.drain(..over);
            if !fresh.is_empty() {
                store.save(&s.prefs);
            }
            fresh
        };
        let name = place.name.clone();
        on_ui(&ui, move |ui| {
            ui.set_busy(false);
            render_overview(ui, &lock(&sh));
            for (title, text) in fresh {
                let _ = perox_ui::notify::show(&format!("{title} · {name}"), &text);
            }
        });
    });
}

/// Every saved place's current temperature and sky, in one call.
fn fetch_currents(ui: Weak<MainWindow>, sh: Sh) {
    let places = lock(&sh).prefs.places.clone();
    if places.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        let Ok(v) = api::get_json(&api::agent(), &api::currents_url(&places)) else {
            return;
        };
        let list: Vec<Value> = match v {
            Value::Array(a) => a,
            one => vec![one],
        };
        let cur: Vec<Option<(f64, i64, bool, i32)>> = list
            .iter()
            .map(|r| {
                let c = &r["current"];
                Some((
                    c["temperature_2m"].as_f64()?,
                    c["weather_code"].as_i64()?,
                    c["is_day"].as_i64() == Some(1),
                    r["utc_offset_seconds"].as_i64().unwrap_or(0) as i32,
                ))
            })
            .collect();
        {
            let mut s = lock(&sh);
            if s.prefs.places.len() == cur.len() {
                s.currents = cur;
            }
        }
        on_ui(&ui, move |ui| render_places(ui, &lock(&sh)));
    });
}

fn fetch_metars(ui: Weak<MainWindow>, sh: Sh) {
    let ids = lock(&sh).prefs.airports.clone();
    if ids.is_empty() {
        on_ui(&ui, move |ui| render_metars(ui, &lock(&sh)));
        return;
    }
    std::thread::spawn(move || {
        let agent = api::agent();
        let metars = api::get_json(&agent, &api::metar_url(&ids));
        let tafs = api::get_json(&agent, &api::taf_url(&ids)).ok();
        {
            let mut s = lock(&sh);
            match metars {
                Ok(Value::Array(a)) => s.metars = a,
                Ok(_) => s.metars.clear(),
                Err(e) => s.offline = Some(e),
            }
            if let Some(Value::Array(a)) = tafs {
                s.tafs = a;
            }
        }
        on_ui(&ui, move |ui| render_metars(ui, &lock(&sh)));
    });
}

fn fetch_history(ui: Weak<MainWindow>, sh: Sh) {
    let place = {
        let s = lock(&sh);
        match s.prefs.places.get(s.prefs.selected) {
            Some(p) if s.history.as_ref().map(|h| &h.0) != Some(&key(p)) => p.clone(),
            _ => return,
        }
    };
    std::thread::spawn(move || {
        let today = Local::now().date_naive();
        let from = format!("{}-01-01", today.year() - 20);
        let to = (today - chrono::Duration::days(6)).to_string();
        let result = api::get_json(&api::agent(), &api::archive_url(&place, &from, &to));
        if let Ok(v) = result {
            lock(&sh).history = Some((key(&place), v));
        }
        on_ui(&ui, move |ui| render_history(ui, &lock(&sh)));
    });
}

/// The radar for the selected place: the latest frame first, then the others.
fn fetch_radar(ui: Weak<MainWindow>, sh: Sh, seq: Arc<AtomicU64>) {
    let (place, zoom) = {
        let mut s = lock(&sh);
        let Some(p) = s.prefs.places.get(s.prefs.selected).cloned() else {
            return;
        };
        let z = s.prefs.radar_zoom.clamp(radar::MIN_ZOOM, radar::MAX_ZOOM);
        if s.radar_for == Some((key(&p), z)) && !s.radar.is_empty() {
            return;
        }
        s.radar_for = Some((key(&p), z));
        s.radar.clear();
        s.radar_index = 0;
        s.radar_note = "Loading the radar…".into();
        (p, z)
    };
    let me = seq.fetch_add(1, Ordering::SeqCst) + 1;
    on_ui(&ui, {
        let sh = sh.clone();
        move |ui| render_radar(ui, &lock(&sh))
    });
    std::thread::spawn(move || {
        let agent = api::agent();
        let fail = |why: String| {
            lock(&sh).radar_note = why;
            on_ui(&ui, {
                let sh = sh.clone();
                move |ui| render_radar(ui, &lock(&sh))
            });
        };
        let index = match api::get_json(&agent, api::RADAR_INDEX) {
            Ok(v) => api::parse_radar(&v),
            Err(e) => return fail(e),
        };
        let tiles = radar::tiles(place.lat, place.lon, zoom);
        let mut base = radar::blank();
        for (x, y, dx, dy) in &tiles {
            if let Ok(png) = api::get_bytes(&agent, &radar::base_url(*x, *y, zoom)) {
                radar::draw(&mut base, &png, *dx, *dy, 1.0, true);
            }
        }
        let (host, frames) = index;
        let n = frames.len();
        for (k, (time, path)) in frames.iter().rev().enumerate() {
            if seq.load(Ordering::SeqCst) != me {
                return; // a newer radar was asked for
            }
            let mut img = base.clone();
            for (x, y, dx, dy) in &tiles {
                if let Ok(png) =
                    api::get_bytes(&agent, &radar::radar_url(&host, path, *x, *y, zoom))
                {
                    radar::draw(&mut img, &png, *dx, *dy, 0.8, false);
                }
            }
            let buf =
                SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(img.as_raw(), radar::W, radar::H);
            {
                let mut s = lock(&sh);
                s.radar.insert(0, (*time, buf));
                // Keep showing the newest until all have come.
                s.radar_index = s.radar.len() - 1;
                s.radar_note = if k + 1 < n {
                    format!("Loading frames: {} of {n}", k + 1)
                } else {
                    String::new()
                };
            }
            on_ui(&ui, {
                let sh = sh.clone();
                move |ui| render_radar(ui, &lock(&sh))
            });
        }
        if n == 0 {
            fail("No radar frames right now".into());
        }
    });
}

// --- The app ---

struct App {
    sh: Sh,
    store: Store,
    search_timer: slint::Timer,
    search_seq: Arc<AtomicU64>,
    radar_seq: Arc<AtomicU64>,
    refresh_timer: slint::Timer,
}

impl App {
    fn save(&self) {
        self.store.save(&lock(&self.sh).prefs);
    }

    /// Shows the selected place: its cached forecast at once, then fresh data.
    fn select(&mut self, ui: &MainWindow) {
        {
            let mut s = lock(&self.sh);
            let place = s.prefs.places.get(s.prefs.selected).cloned();
            s.forecast = None;
            s.fetched = None;
            s.offline = None;
            s.air = None;
            s.official.clear();
            if let Some(p) = place
                && let Some((v, when)) = self.store.cached(&p)
            {
                s.forecast = Some(v);
                s.fetched = Some(chrono::DateTime::<Local>::from(when));
            }
            render_overview(ui, &s);
            render_places(ui, &s);
        }
        self.refresh_page(ui);
    }

    /// Fetches what the page on show needs.
    fn refresh_page(&mut self, ui: &MainWindow) {
        fetch_selected(ui.as_weak(), self.sh.clone(), self.store.clone());
        match ui.get_page() {
            1 => fetch_radar(ui.as_weak(), self.sh.clone(), self.radar_seq.clone()),
            2 => fetch_metars(ui.as_weak(), self.sh.clone()),
            3 => fetch_history(ui.as_weak(), self.sh.clone()),
            _ => {}
        }
    }

    /// Restarts the background refresh at the chosen interval (or stops it).
    fn schedule(&mut self, ui: &MainWindow) {
        let (on, minutes) = {
            let s = lock(&self.sh);
            (s.prefs.auto_refresh, s.prefs.minutes())
        };
        self.refresh_timer.stop();
        if on {
            let (weak, sh, store) = (ui.as_weak(), self.sh.clone(), self.store.clone());
            self.refresh_timer.start(
                slint::TimerMode::Repeated,
                Duration::from_secs(minutes * 60),
                move || {
                    fetch_selected(weak.clone(), sh.clone(), store.clone());
                    fetch_currents(weak.clone(), sh.clone());
                    fetch_metars(weak.clone(), sh.clone());
                },
            );
        }
    }

    fn toast(&self, ui: &MainWindow, msg: &str) {
        perox_ui::toast::show_long(ui, msg);
    }
}

impl MainWindowHandlers for App {
    fn place_clicked(&mut self, ui: &MainWindow, index: i32) {
        lock(&self.sh).prefs.selected = index.max(0) as usize;
        self.save();
        self.select(ui);
    }

    fn place_removed(&mut self, ui: &MainWindow, index: i32) {
        let name = {
            let mut s = lock(&self.sh);
            let i = index.max(0) as usize;
            if i >= s.prefs.places.len() {
                return;
            }
            let p = s.prefs.places.remove(i);
            if i < s.currents.len() {
                s.currents.remove(i);
            }
            if s.prefs.selected >= s.prefs.places.len() {
                s.prefs.selected = s.prefs.places.len().saturating_sub(1);
            }
            p.name
        };
        self.save();
        self.select(ui);
        self.toast(ui, &format!("Removed {name}"));
    }

    fn search_edited(&mut self, ui: &MainWindow, text: SharedString) {
        let text = text.trim().to_owned();
        self.search_timer.stop();
        if text.chars().count() < 2 {
            ui.set_results(model(Vec::new()));
            ui.set_searching(false);
            return;
        }
        let (weak, sh, seq) = (ui.as_weak(), self.sh.clone(), self.search_seq.clone());
        // Waits for a pause in typing.
        self.search_timer.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(350),
            move || {
                let me = seq.fetch_add(1, Ordering::SeqCst) + 1;
                if let Some(ui) = weak.upgrade() {
                    ui.set_searching(true);
                }
                let (weak, sh, seq, text) = (weak.clone(), sh.clone(), seq.clone(), text.clone());
                std::thread::spawn(move || {
                    let found = api::get_json(&api::agent(), &api::search_url(&text))
                        .map(|v| api::parse_search(&v));
                    if seq.load(Ordering::SeqCst) != me {
                        return;
                    }
                    let found = found.unwrap_or_default();
                    let lines: Vec<String> = found
                        .iter()
                        .map(|p| format!("{}, {}", p.name, p.region))
                        .collect();
                    lock(&sh).results = found;
                    on_ui(&weak, move |ui| {
                        ui.set_searching(false);
                        let lines: Vec<SharedString> = if lines.is_empty() {
                            Vec::new()
                        } else {
                            lines.into_iter().map(Into::into).collect()
                        };
                        ui.set_results(model(lines));
                    });
                });
            },
        );
    }

    fn result_clicked(&mut self, ui: &MainWindow, index: i32) {
        let added = {
            let mut s = lock(&self.sh);
            let Some(p) = s.results.get(index.max(0) as usize).cloned() else {
                return;
            };
            s.results.clear();
            let at = s.prefs.places.iter().position(|q| key(q) == key(&p));
            match at {
                Some(i) => {
                    s.prefs.selected = i;
                    None
                }
                None => {
                    s.prefs.places.push(p.clone());
                    s.currents.push(None);
                    s.prefs.selected = s.prefs.places.len() - 1;
                    Some(p.name)
                }
            }
        };
        ui.set_results(model(Vec::new()));
        self.save();
        self.select(ui);
        fetch_currents(ui.as_weak(), self.sh.clone());
        if let Some(name) = added {
            self.toast(ui, &format!("Added {name}"));
        }
    }

    fn refresh_clicked(&mut self, ui: &MainWindow) {
        {
            let mut s = lock(&self.sh);
            s.radar_for = None;
            s.history = None;
        }
        self.refresh_page(ui);
        fetch_currents(ui.as_weak(), self.sh.clone());
    }

    fn page_changed(&mut self, ui: &MainWindow, _page: i32) {
        self.refresh_page(ui);
        render_all(ui, &lock(&self.sh));
    }

    fn radar_zoom(&mut self, ui: &MainWindow, delta: i32) {
        {
            let mut s = lock(&self.sh);
            let z = (i32::from(s.prefs.radar_zoom) + delta)
                .clamp(i32::from(radar::MIN_ZOOM), i32::from(radar::MAX_ZOOM));
            if z == i32::from(s.prefs.radar_zoom) {
                return;
            }
            s.prefs.radar_zoom = z as u8;
        }
        self.save();
        fetch_radar(ui.as_weak(), self.sh.clone(), self.radar_seq.clone());
    }

    fn radar_play_toggled(&mut self, ui: &MainWindow) {
        let mut s = lock(&self.sh);
        s.radar_playing = !s.radar_playing;
        render_radar(ui, &s);
    }

    fn radar_scrubbed(&mut self, ui: &MainWindow, frame: i32) {
        let mut s = lock(&self.sh);
        s.radar_playing = false;
        s.radar_index = (frame.max(0) as usize).min(s.radar.len().saturating_sub(1));
        render_radar(ui, &s);
    }

    fn airport_added(&mut self, ui: &MainWindow, code: SharedString) {
        let code = code.trim().to_uppercase();
        if !(3..=4).contains(&code.len()) || !code.chars().all(|c| c.is_ascii_alphanumeric()) {
            return self.toast(ui, "An airport code is 4 letters, like KSFO, EGLL or LPPT");
        }
        {
            let mut s = lock(&self.sh);
            if s.prefs.airports.contains(&code) {
                return;
            }
            s.prefs.airports.insert(0, code);
        }
        self.save();
        fetch_metars(ui.as_weak(), self.sh.clone());
    }

    fn airport_removed(&mut self, ui: &MainWindow, index: i32) {
        {
            let mut s = lock(&self.sh);
            let i = index.max(0) as usize;
            if i < s.prefs.airports.len() {
                s.prefs.airports.remove(i);
            }
            render_metars(ui, &s);
        }
        self.save();
    }

    fn settings_changed(&mut self, ui: &MainWindow) {
        let alerts_were = {
            let mut s = lock(&self.sh);
            let was = s.prefs.official_alerts;
            s.prefs.unit_temp = ui.get_unit_temp();
            s.prefs.unit_wind = ui.get_unit_wind();
            s.prefs.unit_pressure = ui.get_unit_pressure();
            s.prefs.auto_refresh = ui.get_auto_refresh();
            s.prefs.refresh_every = ui.get_refresh_every();
            s.prefs.official_alerts = ui.get_official_alerts();
            render_all(ui, &s);
            was
        };
        self.save();
        self.schedule(ui);
        if !alerts_were && ui.get_official_alerts() {
            fetch_selected(ui.as_weak(), self.sh.clone(), self.store.clone());
        }
    }
}

use slint::Model;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let store = Store::new(perox_ui::data_dir("Weather"));
    let prefs = store.load();
    let ui = MainWindow::new()?;
    ui.set_unit_temp(prefs.unit_temp);
    ui.set_unit_wind(prefs.unit_wind);
    ui.set_unit_pressure(prefs.unit_pressure);
    ui.set_auto_refresh(prefs.auto_refresh);
    ui.set_refresh_every(prefs.refresh_every);
    ui.set_official_alerts(prefs.official_alerts);
    // The design shows sample rows; the app starts from its own.
    ui.set_alerts(model(Vec::new()));
    ui.set_metars(model(Vec::new()));
    ui.set_years(model(Vec::new()));
    let args: Vec<String> = std::env::args().collect();
    if let Some(name) = args
        .iter()
        .position(|a| a == "--page")
        .and_then(|i| args.get(i + 1))
    {
        let pages = ["overview", "radar", "airports", "history", "settings"];
        if let Some(p) = pages.iter().position(|p| p.eq_ignore_ascii_case(name)) {
            ui.set_page(p as i32);
        }
    }
    let currents = vec![None; prefs.places.len()];
    let sh: Sh = Arc::new(Mutex::new(Shared {
        prefs,
        currents,
        radar_playing: true,
        ..Shared::default()
    }));
    let mut app = App {
        sh: sh.clone(),
        store,
        search_timer: slint::Timer::default(),
        search_seq: Arc::new(AtomicU64::new(0)),
        radar_seq: Arc::new(AtomicU64::new(0)),
        refresh_timer: slint::Timer::default(),
    };
    app.select(&ui);
    fetch_currents(ui.as_weak(), sh.clone());
    app.schedule(&ui);
    // The clocks and "updated" line every 20 s; the radar's next frame every 0.6 s.
    let clock = slint::Timer::default();
    let (weak, s2) = (ui.as_weak(), sh.clone());
    clock.start(
        slint::TimerMode::Repeated,
        Duration::from_secs(20),
        move || {
            if let Some(ui) = weak.upgrade() {
                let s = lock(&s2);
                render_places(&ui, &s);
                ui.set_status(status(&s).into());
                if let Some(fc) = s.forecast.as_ref().and_then(wx::parse_forecast) {
                    let local = Utc::now() + chrono::Duration::seconds(i64::from(fc.offset));
                    if let Some(p) = s.prefs.places.get(s.prefs.selected) {
                        ui.set_local_time(
                            format!("{} · local time {}", p.name, local.format("%A %H:%M")).into(),
                        );
                    }
                }
            }
        },
    );
    let anim = slint::Timer::default();
    let (weak, s3) = (ui.as_weak(), sh.clone());
    anim.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(600),
        move || {
            let Some(ui) = weak.upgrade() else { return };
            if ui.get_page() != 1 {
                return;
            }
            let mut s = lock(&s3);
            if s.radar_playing && s.radar.len() > 1 && s.radar_note.is_empty() {
                s.radar_index = (s.radar_index + 1) % s.radar.len();
                render_radar(&ui, &s);
            }
        },
    );
    ui.connect(app);
    ui.run()?;
    Ok(())
}
