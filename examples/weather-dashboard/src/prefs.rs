//! What the app remembers between runs, in its data folder: saved places, airports and
//! settings (`settings.json`), and each place's last forecast (`cache/`), so it opens with
//! something to show even offline.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::api::Place;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Prefs {
    pub places: Vec<Place>,
    pub selected: usize,
    pub airports: Vec<String>,
    pub unit_temp: i32,
    pub unit_wind: i32,
    pub unit_pressure: i32,
    pub auto_refresh: bool,
    /// 0 every 10 min, 1 15, 2 30, 3 hourly.
    pub refresh_every: i32,
    pub official_alerts: bool,
    pub radar_zoom: u8,
    /// Official alerts already sent as notifications (`<place>|<title>`), newest last.
    pub notified: Vec<String>,
}

impl Default for Prefs {
    fn default() -> Self {
        let p = |name: &str, region: &str, cc: &str, lat: f64, lon: f64| Place {
            name: name.into(),
            region: region.into(),
            country_code: cc.into(),
            lat,
            lon,
        };
        Prefs {
            places: vec![
                p(
                    "San Francisco",
                    "California, United States",
                    "US",
                    37.7749,
                    -122.4194,
                ),
                p("London", "England, United Kingdom", "GB", 51.5085, -0.1257),
                p("Tokyo", "Japan", "JP", 35.6895, 139.6917),
            ],
            selected: 0,
            airports: vec!["KSFO".into(), "EGLL".into()],
            unit_temp: 0,
            unit_wind: 0,
            unit_pressure: 0,
            auto_refresh: true,
            refresh_every: 1,
            official_alerts: true,
            radar_zoom: 6,
            notified: Vec::new(),
        }
    }
}

impl Prefs {
    pub fn minutes(&self) -> u64 {
        [10, 15, 30, 60][self.refresh_every.clamp(0, 3) as usize]
    }
}

#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(dir.join("cache"));
        Store { dir }
    }

    pub fn load(&self) -> Prefs {
        std::fs::read_to_string(self.dir.join("settings.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, p: &Prefs) {
        if let Ok(t) = serde_json::to_string_pretty(p) {
            let tmp = self.dir.join("settings.json.tmp");
            if std::fs::write(&tmp, t).is_ok() {
                let _ = std::fs::rename(tmp, self.dir.join("settings.json"));
            }
        }
    }

    fn cache_file(&self, p: &Place) -> PathBuf {
        self.dir
            .join("cache")
            .join(format!("{:.3}_{:.3}.json", p.lat, p.lon))
    }

    /// The last forecast fetched for `p` (Open-Meteo's JSON), and when.
    pub fn cached(&self, p: &Place) -> Option<(serde_json::Value, std::time::SystemTime)> {
        let f = self.cache_file(p);
        let when = std::fs::metadata(&f).and_then(|m| m.modified()).ok()?;
        let v = serde_json::from_str(&std::fs::read_to_string(f).ok()?).ok()?;
        Some((v, when))
    }

    pub fn cache(&self, p: &Place, v: &serde_json::Value) {
        let _ = std::fs::write(self.cache_file(p), v.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_and_forgives() {
        let dir = std::env::temp_dir().join(format!("weather-prefs-{}", std::process::id()));
        let s = Store::new(dir.clone());
        assert_eq!(s.load(), Prefs::default());
        let mut p = Prefs {
            unit_temp: 1,
            ..Prefs::default()
        };
        p.airports.push("LPPT".into());
        s.save(&p);
        assert_eq!(s.load(), p);
        // A damaged file falls back to the defaults.
        std::fs::write(dir.join("settings.json"), "{ nope").unwrap();
        assert_eq!(s.load(), Prefs::default());
        // Unknown and missing fields are fine.
        std::fs::write(
            dir.join("settings.json"),
            r#"{"unit_wind": 2, "future": true}"#,
        )
        .unwrap();
        assert_eq!(s.load().unit_wind, 2);
        assert_eq!(s.load().places.len(), 3);
        let place = &p.places[0];
        s.cache(place, &serde_json::json!({ "x": 1 }));
        assert_eq!(s.cached(place).unwrap().0["x"], 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
