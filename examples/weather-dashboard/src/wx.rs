//! The forecast as the window shows it: weather codes in words and icons, units, the
//! sky's colours, a one-line summary, and warnings worked out from the forecast.

use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike};
use serde_json::Value;

/// Units, as Settings picks them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Units {
    /// 0 °C, 1 °F.
    pub temp: i32,
    /// 0 km/h, 1 mph, 2 m/s, 3 kn.
    pub wind: i32,
    /// 0 hPa, 1 inHg.
    pub pressure: i32,
}

impl Units {
    pub fn t(&self, c: f64) -> String {
        let v = if self.temp == 1 {
            c * 9.0 / 5.0 + 32.0
        } else {
            c
        };
        format!("{:.0}°", v.round() + 0.0)
    }
    pub fn wind(&self, kmh: f64) -> String {
        match self.wind {
            1 => format!("{:.0} mph", kmh / 1.609_344),
            2 => format!("{:.0} m/s", kmh / 3.6),
            3 => format!("{:.0} kn", kmh / 1.852),
            _ => format!("{kmh:.0} km/h"),
        }
    }
    pub fn pressure(&self, hpa: f64) -> String {
        if self.pressure == 1 {
            format!("{:.2} inHg", hpa / 33.863_9)
        } else {
            format!("{hpa:.0} hPa")
        }
    }
}

/// A WMO weather code: the icon kind (see the WeatherIcon part) and words.
pub fn describe(code: i64, day: bool) -> (i32, &'static str) {
    match code {
        0 => (if day { 0 } else { 1 }, "Clear"),
        1 => (if day { 0 } else { 1 }, "Mostly clear"),
        2 => (if day { 2 } else { 3 }, "Partly cloudy"),
        3 => (4, "Cloudy"),
        45 | 48 => (5, "Fog"),
        51 | 53 | 55 => (6, "Drizzle"),
        56 | 57 => (10, "Freezing drizzle"),
        61 => (7, "Light rain"),
        63 => (7, "Rain"),
        65 => (7, "Heavy rain"),
        66 | 67 => (10, "Freezing rain"),
        71 => (8, "Light snow"),
        73 => (8, "Snow"),
        75 => (8, "Heavy snow"),
        77 => (8, "Snow grains"),
        80 => (7, "Showers"),
        81 => (7, "Rain showers"),
        82 => (7, "Violent showers"),
        85 | 86 => (8, "Snow showers"),
        95 => (9, "Thunderstorms"),
        96 | 99 => (9, "Thunderstorms with hail"),
        _ => (4, "Cloudy"),
    }
}

/// The sky's two colours (top, bottom) for a kind of weather.
pub fn sky(kind: i32) -> (u32, u32) {
    match kind {
        0 => (0x1d4ed8, 0x0c4a6e),
        1 => (0x111c44, 0x020617),
        2 => (0x1e40af, 0x334155),
        3 => (0x1e2a4a, 0x0b1220),
        5 => (0x475569, 0x1e293b),
        6 | 7 => (0x1e3a5f, 0x0f172a),
        8 | 10 => (0x475569, 0x1e3a8a),
        9 => (0x312e81, 0x0f172a),
        _ => (0x334155, 0x111827),
    }
}

pub fn compass(deg: f64) -> &'static str {
    const D: [&str; 16] = [
        "N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW",
        "NW", "NNW",
    ];
    D[((deg.rem_euclid(360.0) / 22.5).round() as usize) % 16]
}

pub fn uv_level(uv: f64) -> &'static str {
    match uv {
        u if u < 3.0 => "Low",
        u if u < 6.0 => "Moderate",
        u if u < 8.0 => "High",
        u if u < 11.0 => "Very high",
        _ => "Extreme",
    }
}

pub fn aqi_level(aqi: f64) -> &'static str {
    match aqi {
        a if a <= 50.0 => "Good",
        a if a <= 100.0 => "Moderate",
        a if a <= 150.0 => "Unhealthy for some",
        a if a <= 200.0 => "Unhealthy",
        a if a <= 300.0 => "Very unhealthy",
        _ => "Hazardous",
    }
}

/// One day of the forecast.
#[derive(Debug, Clone, PartialEq)]
pub struct Day {
    pub date: NaiveDate,
    pub code: i64,
    pub high: f64,
    pub low: f64,
    pub rain_chance: f64,
    pub rain_mm: f64,
    pub uv: f64,
    pub gusts: f64,
    pub sunrise: String,
    pub sunset: String,
}

/// The parts of Open-Meteo's forecast the window uses.
#[derive(Debug, Clone, PartialEq)]
pub struct Forecast {
    /// The place's clock: its time now, and its offset from UTC.
    pub time: NaiveDateTime,
    pub offset: i32,
    pub temp: f64,
    pub feels: f64,
    pub humidity: f64,
    pub dew: f64,
    pub day: bool,
    pub code: i64,
    pub wind: f64,
    pub wind_dir: f64,
    pub gusts: f64,
    pub pressure: f64,
    pub visibility: f64,
    pub uv: f64,
    /// Hourly, from the current hour: (time, temperature, rain chance, code, day).
    pub hours: Vec<(NaiveDateTime, f64, f64, i64, bool)>,
    pub pressure_in_3h: Option<f64>,
    pub days: Vec<Day>,
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn time(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").ok()
}

pub fn parse_forecast(v: &Value) -> Option<Forecast> {
    let c = &v["current"];
    let now = time(c["time"].as_str()?)?;
    let h = &v["hourly"];
    let times: Vec<NaiveDateTime> = h["time"]
        .as_array()?
        .iter()
        .filter_map(|t| t.as_str().and_then(time))
        .collect();
    let at = |k: &str, i: usize| f(&h[k][i]);
    let start = times
        .iter()
        .position(|t| t.hour() == now.hour() && t.date() == now.date())
        .unwrap_or(0);
    let hours = (start..times.len().min(start + 25))
        .map(|i| {
            (
                times[i],
                at("temperature_2m", i),
                at("precipitation_probability", i),
                h["weather_code"][i].as_i64().unwrap_or(3),
                h["is_day"][i].as_i64() == Some(1),
            )
        })
        .collect();
    let pressure_in_3h = (start + 3 < times.len()).then(|| at("pressure_msl", start + 3));
    let dl = &v["daily"];
    let days = dl["time"]
        .as_array()?
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let hm = |k: &str| {
                dl[k][i]
                    .as_str()
                    .and_then(time)
                    .map(|t| t.format("%H:%M").to_string())
                    .unwrap_or_default()
            };
            Some(Day {
                date: NaiveDate::parse_from_str(t.as_str()?, "%Y-%m-%d").ok()?,
                code: dl["weather_code"][i].as_i64().unwrap_or(3),
                high: f(&dl["temperature_2m_max"][i]),
                low: f(&dl["temperature_2m_min"][i]),
                rain_chance: f(&dl["precipitation_probability_max"][i]),
                rain_mm: f(&dl["precipitation_sum"][i]),
                uv: f(&dl["uv_index_max"][i]),
                gusts: f(&dl["wind_gusts_10m_max"][i]),
                sunrise: hm("sunrise"),
                sunset: hm("sunset"),
            })
        })
        .collect();
    Some(Forecast {
        time: now,
        offset: v["utc_offset_seconds"].as_i64().unwrap_or(0) as i32,
        temp: f(&c["temperature_2m"]),
        feels: f(&c["apparent_temperature"]),
        humidity: f(&c["relative_humidity_2m"]),
        dew: f(&c["dew_point_2m"]),
        day: c["is_day"].as_i64() == Some(1),
        code: c["weather_code"].as_i64().unwrap_or(3),
        wind: f(&c["wind_speed_10m"]),
        wind_dir: f(&c["wind_direction_10m"]),
        gusts: f(&c["wind_gusts_10m"]),
        pressure: f(&c["pressure_msl"]),
        visibility: f(&c["visibility"]),
        uv: f(&c["uv_index"]),
        hours,
        pressure_in_3h,
        days,
    })
}

pub fn day_name(d: NaiveDate, today: NaiveDate) -> String {
    match (d - today).num_days() {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        _ => d.format("%a").to_string(),
    }
}

fn wet(code: i64) -> Option<&'static str> {
    match code {
        51..=67 | 80..=82 => Some("Rain"),
        71..=77 | 85 | 86 => Some("Snow"),
        95..=99 => Some("Storms"),
        _ => None,
    }
}

/// A sentence about what's coming: now, the next day, and the first wet day.
pub fn summary(fc: &Forecast, u: &Units) -> String {
    let (_, now) = describe(fc.code, fc.day);
    let mut s = format!("{now} now");
    if let Some(next) = fc.days.get(if fc.time.hour() >= 15 { 1 } else { 0 }) {
        let (_, words) = describe(next.code, true);
        let when = if fc.time.hour() >= 15 {
            "Tomorrow"
        } else {
            "Today"
        };
        s.push_str(&format!(
            ". {when}: {}, high {}",
            words.to_lowercase(),
            u.t(next.high)
        ));
    }
    if let Some(d) = fc
        .days
        .iter()
        .take(7)
        .find(|d| d.rain_chance >= 60.0 && wet(d.code).is_some())
    {
        let what = wet(d.code).unwrap_or("Rain");
        let when = match (d.date - fc.time.date()).num_days() {
            0 => "today".to_owned(),
            1 => "tomorrow".to_owned(),
            _ => format!("on {}", d.date.format("%A")),
        };
        s.push_str(&format!(". {what} likely {when}"));
    }
    s.push('.');
    s
}

/// Warnings from the forecast (anywhere in the world): (title, detail, level 0–2).
pub fn derived_alerts(fc: &Forecast, u: &Units) -> Vec<(String, String, i32)> {
    let today = fc.time.date();
    let mut out = Vec::new();
    for d in fc.days.iter().take(7) {
        let when = day_name(d.date, today);
        let on = if when == "Today" || when == "Tomorrow" {
            when.to_lowercase()
        } else {
            format!("on {}", d.date.format("%A"))
        };
        if d.code >= 95 {
            out.push((
                format!("Thunderstorms {on}"),
                format!(
                    "{}% chance; lightning, downpours and gusts possible.",
                    d.rain_chance
                ),
                2,
            ));
        }
        if d.high >= 35.0 {
            out.push((
                format!("Extreme heat {on}"),
                format!(
                    "A high of {}: drink water and keep out of the midday sun.",
                    u.t(d.high)
                ),
                2,
            ));
        } else if d.high >= 32.0 {
            out.push((
                format!("Heat {on}"),
                format!("A high of {}.", u.t(d.high)),
                1,
            ));
        }
        if d.low <= -10.0 {
            out.push((
                format!("Severe cold {on}"),
                format!("Down to {}.", u.t(d.low)),
                2,
            ));
        } else if d.low <= 0.0 {
            out.push((
                format!("Frost {on}"),
                format!("Down to {}: ice on roads and plants at risk.", u.t(d.low)),
                1,
            ));
        }
        if d.gusts >= 75.0 {
            out.push((
                format!("Damaging wind {on}"),
                format!("Gusts up to {}.", u.wind(d.gusts)),
                2,
            ));
        } else if d.gusts >= 55.0 {
            out.push((
                format!("Strong wind {on}"),
                format!("Gusts up to {}.", u.wind(d.gusts)),
                1,
            ));
        }
        if d.rain_mm >= 20.0 && d.code < 95 {
            let what = if matches!(wet(d.code), Some("Snow")) {
                "Heavy snow"
            } else {
                "Heavy rain"
            };
            out.push((
                format!("{what} {on}"),
                format!("About {:.0} mm; {}% chance.", d.rain_mm, d.rain_chance),
                1,
            ));
        }
        if d.uv >= 8.0 && (d.date - today).num_days() <= 1 {
            out.push((
                format!("Very high UV {on}"),
                format!("UV index {:.0}: sunscreen and shade at midday.", d.uv),
                1,
            ));
        }
    }
    out.truncate(4);
    out
}

/// A line through `values` across a 1000 × 100 view box (top 10, bottom 90).
pub fn line(values: &[f64]) -> String {
    if values.len() < 2 {
        return String::new();
    }
    let (lo, hi) = values
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    let span = (hi - lo).max(1.0);
    values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = i as f64 * 1000.0 / (values.len() - 1) as f64;
            let y = 90.0 - (v - lo) / span * 80.0;
            format!("{} {x:.0} {y:.1}", if i == 0 { "M" } else { "L" })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Two lines on one scale (the last 30 days against usual).
pub fn lines(a: &[f64], b: &[f64]) -> (String, String) {
    let all: Vec<f64> = a.iter().chain(b).copied().collect();
    let (lo, hi) = all
        .iter()
        .fold((f64::MAX, f64::MIN), |(x, y), v| (x.min(*v), y.max(*v)));
    let span = (hi - lo).max(1.0);
    let draw = |vals: &[f64]| {
        vals.iter()
            .enumerate()
            .map(|(i, v)| {
                let x = i as f64 * 1000.0 / (vals.len().max(2) - 1) as f64;
                format!(
                    "{} {x:.0} {:.1}",
                    if i == 0 { "M" } else { "L" },
                    90.0 - (v - lo) / span * 80.0
                )
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    (draw(a), draw(b))
}

/// The same calendar day in another year (Feb 29 → Feb 28).
pub fn same_day(d: NaiveDate, year: i32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, d.month(), d.day())
        .or_else(|| NaiveDate::from_ymd_opt(year, d.month(), 28))
        .unwrap_or(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forecast() -> Forecast {
        let path = format!(
            "{}/tests/fixtures/forecast.json",
            env!("CARGO_MANIFEST_DIR")
        );
        parse_forecast(&serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap())
            .unwrap()
    }

    #[test]
    fn reads_the_forecast() {
        let fc = forecast();
        assert!(fc.days.len() >= 7);
        assert!(fc.hours.len() >= 24);
        assert_eq!(fc.hours[0].0.hour(), fc.time.hour());
        assert!(fc.days.iter().all(|d| d.high >= d.low));
        assert!(!fc.days[0].sunrise.is_empty());
        let s = summary(&fc, &Units::default());
        assert!(s.ends_with('.') && s.contains("now"), "{s}");
    }

    #[test]
    fn units_words_and_warnings() {
        let u = Units {
            temp: 1,
            wind: 3,
            pressure: 1,
        };
        assert_eq!(u.t(100.0), "212°");
        assert_eq!(Units::default().t(-0.4), "0°");
        assert_eq!(u.wind(18.52), "10 kn");
        assert_eq!(u.pressure(1013.25), "29.92 inHg");
        assert_eq!(describe(0, false), (1, "Clear"));
        assert_eq!(describe(95, true).0, 9);
        assert_eq!(compass(350.0), "N");
        assert_eq!(compass(225.0), "SW");
        let mut fc = forecast();
        fc.days[1].high = 36.0;
        fc.days[2].gusts = 80.0;
        fc.days[3].code = 95;
        let alerts = derived_alerts(&fc, &Units::default());
        assert!(
            alerts
                .iter()
                .any(|a| a.0.starts_with("Extreme heat tomorrow")),
            "{alerts:?}"
        );
        assert!(
            alerts
                .iter()
                .any(|a| a.0.starts_with("Damaging wind") && a.2 == 2)
        );
        assert!(alerts.iter().any(|a| a.0.starts_with("Thunderstorms")));
        assert!(line(&[1.0, 2.0, 3.0]).starts_with("M 0 90.0"));
        assert_eq!(
            same_day(NaiveDate::from_ymd_opt(2024, 2, 29).unwrap(), 2023).day(),
            28
        );
    }
}
