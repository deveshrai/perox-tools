//! The demo home: a simulated house that sends readings as an MQTT broker would, and
//! obeys its switches, so the app can be tried without one.

use crate::link::Event;

pub struct Home {
    t: f64,
    seed: u64,
    porch: bool,
    dimmer: f64,
    door_open: bool,
    freezer: f64,
}

impl Home {
    pub fn new() -> Home {
        Home {
            t: 0.0,
            seed: 0x2545_f491_4f6c_dd1d,
            porch: true,
            dimmer: 60.0,
            door_open: false,
            freezer: -18.0,
        }
    }

    fn noise(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % 10_000) as f64 / 10_000.0 - 0.5
    }

    fn msg(topic: &str, payload: String, retain: bool) -> Event {
        Event::Message {
            topic: topic.into(),
            payload: payload.into_bytes(),
            retain,
            qos: 0,
        }
    }

    /// Everything as it is now, the way a broker sends retained messages to a new client.
    pub fn retained(&mut self) -> Vec<Event> {
        let mut v = self.step(0.0);
        v.push(Self::msg(
            "home/porch/light",
            if self.porch { "ON" } else { "OFF" }.into(),
            true,
        ));
        v.push(Self::msg(
            "home/kitchen/dimmer",
            format!("{:.0}", self.dimmer),
            true,
        ));
        v.push(Self::msg(
            "home/front/door",
            if self.door_open { "open" } else { "closed" }.into(),
            true,
        ));
        v
    }

    /// The readings `dt` seconds on.
    pub fn step(&mut self, dt: f64) -> Vec<Event> {
        self.t += dt;
        let t = self.t;
        let temp = 21.0 + 1.2 * (t / 90.0).sin() + self.noise() * 0.2;
        let hum = 48.0 + 6.0 * (t / 140.0).cos() + self.noise();
        let bed_temp = 19.0 + 0.8 * (t / 120.0).sin();
        let solar = (1800.0 + 1200.0 * (t / 200.0).sin() + self.noise() * 150.0).max(0.0);
        let power = 650.0
            + 400.0 * (t / 45.0).sin().abs()
            + if self.porch { 12.0 } else { 0.0 }
            + self.dimmer * 0.6
            + self.noise() * 80.0;
        // Now and then the freezer door is left open for a while.
        let warming = (t / 300.0).sin() > 0.93;
        self.freezer = if warming {
            (self.freezer + dt * 0.25).min(-4.0)
        } else {
            (self.freezer - dt * 0.1).max(-18.5)
        };
        let mut v = vec![
            Self::msg("home/living/temperature", format!("{temp:.1}"), true),
            Self::msg(
                "home/bedroom/climate",
                format!(r#"{{"temperature":{bed_temp:.1},"humidity":{hum:.0}}}"#),
                true,
            ),
            Self::msg("home/energy/power", format!("{power:.0}"), false),
            Self::msg(
                "home/solar",
                format!(
                    r#"{{"watts":{solar:.0},"today_kwh":{:.1}}}"#,
                    6.0 + t / 600.0
                ),
                false,
            ),
            Self::msg(
                "home/kitchen/freezer",
                format!("{:.1}", self.freezer + self.noise() * 0.2),
                true,
            ),
        ];
        // The front door opens and closes once in a while.
        if dt > 0.0 && self.noise() > 0.47 {
            self.door_open = !self.door_open;
            v.push(Self::msg(
                "home/front/door",
                if self.door_open { "open" } else { "closed" }.into(),
                true,
            ));
        }
        v
    }

    /// A message sent to the home: switches and the dimmer answer with their new state.
    pub fn receive(&mut self, topic: &str, payload: &str) -> Vec<Event> {
        match topic {
            "home/porch/light/set" | "home/porch/light" => {
                self.porch = payload.trim().eq_ignore_ascii_case("ON");
                vec![Self::msg(
                    "home/porch/light",
                    if self.porch { "ON" } else { "OFF" }.into(),
                    true,
                )]
            }
            "home/kitchen/dimmer/set" | "home/kitchen/dimmer" => {
                if let Ok(v) = payload.trim().parse::<f64>() {
                    self.dimmer = v.clamp(0.0, 100.0);
                }
                vec![Self::msg(
                    "home/kitchen/dimmer",
                    format!("{:.0}", self.dimmer),
                    true,
                )]
            }
            _ => vec![Self::msg(topic, payload.to_owned(), false)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_answers() {
        let mut h = Home::new();
        let first = h.retained();
        assert!(first.len() >= 8);
        let topics: Vec<String> = first
            .iter()
            .filter_map(|e| match e {
                Event::Message { topic, .. } => Some(topic.clone()),
                _ => None,
            })
            .collect();
        for t in crate::dash::demo_tiles() {
            assert!(topics.contains(&t.topic), "{} gets no messages", t.topic);
        }
        let back = h.receive("home/porch/light/set", "OFF");
        assert_eq!(
            back,
            vec![Event::Message {
                topic: "home/porch/light".into(),
                payload: b"OFF".to_vec(),
                retain: true,
                qos: 0
            }]
        );
        let dim = h.receive("home/kitchen/dimmer/set", "150");
        assert!(matches!(&dim[0], Event::Message { payload, .. } if payload == b"100"));
        for _ in 0..1000 {
            h.step(2.0);
        }
        assert!(h.freezer <= -4.0 && h.freezer >= -18.5);
    }
}
