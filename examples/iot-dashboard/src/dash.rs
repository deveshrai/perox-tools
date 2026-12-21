//! The dashboard: tiles bound to topics, what each shows, its recent history, and when a
//! reading is past a limit.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// What a tile shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Kind {
    #[default]
    Value,
    Gauge,
    Switch,
    Slider,
    Text,
}

impl Kind {
    pub fn index(self) -> i32 {
        self as i32
    }

    pub fn from_index(i: i32) -> Kind {
        match i {
            1 => Kind::Gauge,
            2 => Kind::Switch,
            3 => Kind::Slider,
            4 => Kind::Text,
            _ => Kind::Value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tile {
    pub kind: Kind,
    pub title: String,
    pub topic: String,
    /// For JSON messages: `temperature`, `sensor.temp`, `values.0`.
    pub field: String,
    pub unit: String,
    pub low: f64,
    pub high: f64,
    /// Where a switch or slider sends (empty: `topic`).
    pub command: String,
    pub on: String,
    pub off: String,
    pub alert_above: Option<f64>,
    pub alert_below: Option<f64>,
    pub color: u32,
}

impl Default for Tile {
    fn default() -> Self {
        Tile {
            kind: Kind::Value,
            title: String::new(),
            topic: String::new(),
            field: String::new(),
            unit: String::new(),
            low: 0.0,
            high: 100.0,
            command: String::new(),
            on: "ON".into(),
            off: "OFF".into(),
            alert_above: None,
            alert_below: None,
            color: 0x0284c7,
        }
    }
}

impl Tile {
    pub fn command_topic(&self) -> &str {
        if self.command.trim().is_empty() {
            &self.topic
        } else {
            self.command.trim()
        }
    }

    /// The text of the message this tile shows: the field, or all of it.
    pub fn pick(&self, payload: &str) -> Option<String> {
        if self.field.trim().is_empty() {
            return Some(payload.trim().to_owned());
        }
        let json: serde_json::Value = serde_json::from_str(payload).ok()?;
        let mut v = &json;
        for part in self.field.trim().split('.') {
            v = match v {
                serde_json::Value::Array(a) => a.get(part.parse::<usize>().ok()?)?,
                other => other.get(part)?,
            };
        }
        Some(match v {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        })
    }

    /// For a switch: whether `value` means on (its On payload, `true`, `1`, `on`).
    pub fn is_on(&self, value: &str) -> bool {
        let v = value.trim();
        v.eq_ignore_ascii_case(self.on.trim())
            || ["true", "1", "on", "open"]
                .iter()
                .any(|x| v.eq_ignore_ascii_case(x))
    }

    /// The reading as a fraction of low..high.
    pub fn level(&self, x: f64) -> f64 {
        if self.high > self.low {
            ((x - self.low) / (self.high - self.low)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The limit a reading is past, as words: `above 30`.
    pub fn alert(&self, x: f64) -> Option<String> {
        match (self.alert_above, self.alert_below) {
            (Some(a), _) if x > a => Some(format!("above {}", number(a))),
            (_, Some(b)) if x < b => Some(format!("below {}", number(b))),
            _ => None,
        }
    }
}

/// A number from a message: `21.4`, ` 21,4 `, `"21.4"`, `21.4 °C`, `true`.
pub fn parse_number(s: &str) -> Option<f64> {
    let t = s.trim().trim_matches('"');
    match t.to_ascii_lowercase().as_str() {
        "true" | "on" => return Some(1.0),
        "false" | "off" => return Some(0.0),
        _ => {}
    }
    let num: String = t
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | ',' | 'e' | 'E'))
        .collect();
    num.replace(',', ".")
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite())
}

/// `21.4`, `1200`, `0.05`: few digits, no trailing zeros.
pub fn number(x: f64) -> String {
    let s = if x.abs() >= 100.0 {
        format!("{x:.0}")
    } else if x.abs() >= 10.0 {
        format!("{x:.1}")
    } else {
        format!("{x:.2}")
    };
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    }
}

/// The last readings of a topic, for the sparkline.
#[derive(Debug, Clone, Default)]
pub struct History {
    pub points: VecDeque<f64>,
}

impl History {
    pub const LEN: usize = 60;

    pub fn push(&mut self, x: f64) {
        if self.points.len() == Self::LEN {
            self.points.pop_front();
        }
        self.points.push_back(x);
    }

    /// An SVG path in a 100 by 25 box: the readings left to right, low at the bottom.
    /// The height covers at least `min_span`, so noise in a steady reading stays small.
    pub fn spark(&self, min_span: f64) -> String {
        let n = self.points.len();
        if n < 2 {
            return String::new();
        }
        let (lo, hi) = self
            .points
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
        let span = (hi - lo).max(min_span).max(1e-9);
        // A steady reading sits in the middle.
        let lo = lo - (span - (hi - lo)) / 2.0;
        let mut out = String::new();
        for (i, x) in self.points.iter().enumerate() {
            let px = i as f64 * 100.0 / (n - 1) as f64;
            let py = 23.0 - (x - lo) / span * 21.0;
            out.push_str(&format!(
                "{} {px:.1} {py:.1} ",
                if i == 0 { "M" } else { "L" }
            ));
        }
        out.trim_end().to_owned()
    }
}

/// A gauge's arc, in the 100 by 55 box: from the left end round to `level` (0..1).
pub fn arc(level: f64) -> String {
    let level = level.clamp(0.0, 1.0);
    if level <= 0.001 {
        return String::new();
    }
    let a = std::f64::consts::PI * (1.0 - level);
    let (x, y) = (50.0 + 40.0 * a.cos(), 50.0 - 40.0 * a.sin());
    format!("M 10 50 A 40 40 0 0 1 {x:.2} {y:.2}")
}

/// Whether a topic filter (`home/+/temp`, `home/#`) matches a topic.
pub fn matches(filter: &str, topic: &str) -> bool {
    let mut f = filter.split('/');
    let mut t = topic.split('/');
    loop {
        match (f.next(), t.next()) {
            (Some("#"), _) => return true,
            (Some("+"), Some(_)) => {}
            (Some(a), Some(b)) if a == b => {}
            (None, None) => return true,
            _ => return false,
        }
    }
}

/// The tiles the demo home starts with.
pub fn demo_tiles() -> Vec<Tile> {
    let t = |kind, title: &str, topic: &str, field: &str, unit: &str, low, high, color| Tile {
        kind,
        title: title.into(),
        topic: topic.into(),
        field: field.into(),
        unit: unit.into(),
        low,
        high,
        color,
        ..Default::default()
    };
    vec![
        Tile {
            alert_above: Some(26.0),
            ..t(
                Kind::Value,
                "Living room",
                "home/living/temperature",
                "",
                "°C",
                10.0,
                35.0,
                0x0284c7,
            )
        },
        t(
            Kind::Gauge,
            "Bedroom humidity",
            "home/bedroom/climate",
            "humidity",
            "%",
            0.0,
            100.0,
            0x14b8a6,
        ),
        t(
            Kind::Value,
            "Power use",
            "home/energy/power",
            "",
            "W",
            0.0,
            4000.0,
            0xf59e0b,
        ),
        t(
            Kind::Gauge,
            "Solar",
            "home/solar",
            "watts",
            "W",
            0.0,
            3500.0,
            0x22c55e,
        ),
        Tile {
            command: "home/porch/light/set".into(),
            ..t(
                Kind::Switch,
                "Porch light",
                "home/porch/light",
                "",
                "",
                0.0,
                1.0,
                0xf59e0b,
            )
        },
        Tile {
            command: "home/kitchen/dimmer/set".into(),
            ..t(
                Kind::Slider,
                "Kitchen dimmer",
                "home/kitchen/dimmer",
                "",
                "%",
                0.0,
                100.0,
                0x8b5cf6,
            )
        },
        Tile {
            alert_above: Some(-12.0),
            ..t(
                Kind::Value,
                "Freezer",
                "home/kitchen/freezer",
                "",
                "°C",
                -25.0,
                0.0,
                0x06b6d4,
            )
        },
        t(
            Kind::Text,
            "Front door",
            "home/front/door",
            "",
            "",
            0.0,
            1.0,
            0x64748b,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readings_come_out_of_messages() {
        let t = Tile {
            field: "sensor.temp".into(),
            ..Default::default()
        };
        assert_eq!(
            t.pick(r#"{"sensor":{"temp":21.5}}"#).as_deref(),
            Some("21.5")
        );
        assert_eq!(t.pick("21.5"), None);
        let arr = Tile {
            field: "values.1".into(),
            ..Default::default()
        };
        assert_eq!(arr.pick(r#"{"values":[1,2,3]}"#).as_deref(), Some("2"));
        let whole = Tile::default();
        assert_eq!(whole.pick(" open \n").as_deref(), Some("open"));
        assert_eq!(parse_number("21,4 °C"), Some(21.4));
        assert_eq!(parse_number("\"-3.5\""), Some(-3.5));
        assert_eq!(parse_number("ON"), Some(1.0));
        assert_eq!(parse_number("hello"), None);
        assert!(whole.is_on("ON") && whole.is_on("true") && !whole.is_on("OFF"));
        assert_eq!(number(21.40), "21.4");
        assert_eq!(number(1234.6), "1235");
        assert_eq!(number(0.050), "0.05");
    }

    #[test]
    fn limits_levels_and_pictures() {
        let t = Tile {
            low: 10.0,
            high: 30.0,
            alert_above: Some(26.0),
            alert_below: Some(12.0),
            ..Default::default()
        };
        assert_eq!(t.level(20.0), 0.5);
        assert_eq!(t.level(99.0), 1.0);
        assert_eq!(t.alert(27.0).as_deref(), Some("above 26"));
        assert_eq!(t.alert(11.0).as_deref(), Some("below 12"));
        assert_eq!(t.alert(20.0), None);
        let mut h = History::default();
        assert_eq!(h.spark(0.0), "");
        for i in 0..70 {
            h.push(i as f64);
        }
        assert_eq!(h.points.len(), History::LEN);
        let s = h.spark(0.0);
        assert!(
            s.starts_with("M 0.0 23.0") && s.ends_with("L 100.0 2.0"),
            "{s}"
        );
        let mut flat = History::default();
        flat.push(5.0);
        flat.push(5.1);
        let f = flat.spark(10.0);
        assert!(
            f.contains("12.") && !f.contains(" 2.0"),
            "noise stays near the middle: {f}"
        );
        assert_eq!(arc(0.0), "");
        assert_eq!(arc(1.0), "M 10 50 A 40 40 0 0 1 90.00 50.00");
        assert_eq!(arc(0.5), "M 10 50 A 40 40 0 0 1 50.00 10.00");
    }

    #[test]
    fn topic_filters() {
        assert!(matches("home/#", "home/living/temperature"));
        assert!(matches("home/+/temperature", "home/living/temperature"));
        assert!(!matches("home/+/temperature", "home/living/humidity"));
        assert!(matches("a/b", "a/b") && !matches("a/b", "a/b/c") && !matches("a/b/c", "a/b"));
        assert!(matches("#", "anything/at/all"));
    }
}
