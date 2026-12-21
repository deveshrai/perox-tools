//! The weather services, over HTTPS with JSON: Open-Meteo (forecasts, places, history,
//! air quality), NOAA's National Weather Service (official US alerts), aviationweather.gov
//! (airport METARs and TAFs) and RainViewer (radar). None needs a key.

use std::time::Duration;

use serde_json::Value;

const USER_AGENT: &str = "PeroxIDE Weather sample (https://github.com/deveshrai/perox-tools)";

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent(USER_AGENT)
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into()
}

fn host(url: &str) -> &str {
    url.split("://")
        .nth(1)
        .and_then(|r| r.split('/').next())
        .unwrap_or(url)
}

pub fn get_text(agent: &ureq::Agent, url: &str) -> Result<String, String> {
    agent
        .get(url)
        .call()
        .map_err(|e| format!("Couldn't reach {}: {e}", host(url)))?
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Couldn't read the answer from {}: {e}", host(url)))
}

pub fn get_json(agent: &ureq::Agent, url: &str) -> Result<Value, String> {
    let text = get_text(agent, url)?;
    serde_json::from_str(&text).map_err(|e| format!("{} sent something unexpected: {e}", host(url)))
}

pub fn get_bytes(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
    agent
        .get(url)
        .call()
        .map_err(|e| format!("Couldn't reach {}: {e}", host(url)))?
        .body_mut()
        .with_config()
        .limit(8 << 20)
        .read_to_vec()
        .map_err(|e| format!("Couldn't read the answer from {}: {e}", host(url)))
}

/// `%`-encodes a query value.
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

// --- Places ---

/// A place to show the weather for.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Place {
    pub name: String,
    /// `California, United States`.
    pub region: String,
    pub country_code: String,
    pub lat: f64,
    pub lon: f64,
}

pub fn search_url(text: &str) -> String {
    format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=8&language=en&format=json",
        encode(text.trim())
    )
}

pub fn parse_search(v: &Value) -> Vec<Place> {
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let s = |k: &str| r[k].as_str().unwrap_or("").to_owned();
            let region = [s("admin1"), s("country")]
                .into_iter()
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            Some(Place {
                name: r["name"].as_str()?.to_owned(),
                region,
                country_code: s("country_code"),
                lat: r["latitude"].as_f64()?,
                lon: r["longitude"].as_f64()?,
            })
        })
        .collect()
}

// --- Forecast ---

pub fn forecast_url(p: &Place) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,dew_point_2m,is_day,weather_code,wind_speed_10m,wind_direction_10m,wind_gusts_10m,pressure_msl,precipitation,visibility,uv_index\
         &hourly=temperature_2m,precipitation_probability,weather_code,is_day,pressure_msl\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,precipitation_sum,sunrise,sunset,uv_index_max,wind_speed_10m_max,wind_gusts_10m_max\
         &timezone=auto&forecast_days=8",
        p.lat, p.lon
    )
}

/// Current conditions for several places in one call (the sidebar).
pub fn currents_url(places: &[Place]) -> String {
    let lats: Vec<String> = places.iter().map(|p| format!("{:.4}", p.lat)).collect();
    let lons: Vec<String> = places.iter().map(|p| format!("{:.4}", p.lon)).collect();
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,is_day&timezone=auto",
        lats.join(","),
        lons.join(",")
    )
}

pub fn air_url(p: &Place) -> String {
    format!(
        "https://air-quality-api.open-meteo.com/v1/air-quality?latitude={:.4}&longitude={:.4}&current=us_aqi,pm2_5",
        p.lat, p.lon
    )
}

/// Daily highs and lows from `from` to `to` (`YYYY-MM-DD`), for history.
pub fn archive_url(p: &Place, from: &str, to: &str) -> String {
    format!(
        "https://archive-api.open-meteo.com/v1/archive?latitude={:.4}&longitude={:.4}&start_date={from}&end_date={to}&daily=temperature_2m_max,temperature_2m_min&timezone=auto",
        p.lat, p.lon
    )
}

/// Official alerts: the US only.
pub fn nws_url(p: &Place) -> Option<String> {
    (p.country_code == "US").then(|| {
        format!(
            "https://api.weather.gov/alerts/active?point={:.4},{:.4}",
            p.lat, p.lon
        )
    })
}

/// Official alerts as (title, detail, level 0–2).
pub fn parse_nws(v: &Value) -> Vec<(String, String, i32)> {
    v["features"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            let p = &f["properties"];
            let s = |k: &str| p[k].as_str().unwrap_or("").to_owned();
            let level = match s("severity").as_str() {
                "Extreme" | "Severe" => 2,
                "Moderate" => 1,
                _ => 0,
            };
            let detail = if s("headline").is_empty() {
                s("areaDesc")
            } else {
                s("headline")
            };
            (s("event"), detail, level)
        })
        .collect()
}

// --- Airports ---

pub fn metar_url(ids: &[String]) -> String {
    format!(
        "https://aviationweather.gov/api/data/metar?ids={}&format=json",
        encode(&ids.join(","))
    )
}

pub fn taf_url(ids: &[String]) -> String {
    format!(
        "https://aviationweather.gov/api/data/taf?ids={}&format=json",
        encode(&ids.join(","))
    )
}

// --- Radar ---

pub const RADAR_INDEX: &str = "https://api.rainviewer.com/public/weather-maps.json";

/// RainViewer's past radar frames: the tile host and each frame's (time, path).
pub fn parse_radar(v: &Value) -> (String, Vec<(i64, String)>) {
    let host = v["host"]
        .as_str()
        .unwrap_or("https://tilecache.rainviewer.com")
        .to_owned();
    let frames = v["radar"]["past"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| Some((f["time"].as_i64()?, f["path"].as_str()?.to_owned())))
        .collect();
    (host, frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Value {
        let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn places_alerts_and_urls() {
        let found = parse_search(&fixture("search.json"));
        assert!(found.len() >= 2);
        assert_eq!(found[0].name, "Lisbon");
        assert_eq!(found[0].region, "Lisbon District, Portugal");
        assert_eq!(found[0].country_code, "PT");
        assert!(nws_url(&found[0]).is_none());
        assert_eq!(encode("São Paulo"), "S%C3%A3o+Paulo");
        assert!(forecast_url(&found[0]).contains("latitude=38.7251"));
        let alerts = parse_nws(&serde_json::json!({ "features": [{ "properties": {
            "event": "Winter Storm Warning", "headline": "Heavy snow tonight", "severity": "Severe" } }] }));
        assert_eq!(
            alerts,
            vec![(
                "Winter Storm Warning".into(),
                "Heavy snow tonight".into(),
                2
            )]
        );
        let (host, frames) = parse_radar(
            &serde_json::json!({ "host": "https://h", "radar": { "past": [{ "time": 5, "path": "/v2/radar/x" }] } }),
        );
        assert_eq!((host.as_str(), frames.len()), ("https://h", 1));
    }
}
