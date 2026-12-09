//! A track and what can be worked out from it: distance, moving time, climb, speed,
//! splits, heart-rate zones, and the elevation profile.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub lat: f64,
    pub lon: f64,
    /// Metres above sea level.
    pub ele: Option<f64>,
    /// Seconds since 1970 (UTC).
    pub time: Option<f64>,
    pub hr: Option<u16>,
    pub cadence: Option<u16>,
    pub power: Option<u16>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sport {
    #[default]
    Other,
    Run,
    Ride,
    Hike,
    Walk,
}

impl Sport {
    pub fn guess(s: &str) -> Sport {
        let s = s.to_lowercase();
        if s.contains("run") {
            Sport::Run
        } else if s.contains("bik") || s.contains("cycl") || s.contains("ride") {
            Sport::Ride
        } else if s.contains("hik") || s.contains("trek") || s.contains("mountain") {
            Sport::Hike
        } else if s.contains("walk") {
            Sport::Walk
        } else {
            Sport::Other
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Sport::Run => "Run",
            Sport::Ride => "Ride",
            Sport::Hike => "Hike",
            Sport::Walk => "Walk",
            Sport::Other => "Activity",
        }
    }

    /// Below this speed (m/s) the clock counts as stopped.
    fn stopped_below(self) -> f64 {
        match self {
            Sport::Ride => 1.0,
            _ => 0.3,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub name: String,
    pub sport: Sport,
    pub points: Vec<Point>,
}

/// Great-circle distance in metres.
pub fn distance(a: &Point, b: &Point) -> f64 {
    let r = 6_371_008.8;
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let dp = p2 - p1;
    let dl = (b.lon - a.lon).to_radians();
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * r * h.sqrt().min(1.0).asin()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub distance: f64,
    /// Seconds from the first point to the last.
    pub elapsed: f64,
    /// Seconds moving.
    pub moving: f64,
    pub climb: f64,
    pub descent: f64,
    pub ele_min: Option<f64>,
    pub ele_max: Option<f64>,
    pub max_speed: f64,
    pub avg_hr: Option<f64>,
    pub max_hr: Option<u16>,
    pub avg_power: Option<f64>,
    pub start: Option<f64>,
}

impl Stats {
    /// Average moving speed, m/s.
    #[cfg(test)]
    pub fn speed(&self) -> f64 {
        if self.moving > 0.0 {
            self.distance / self.moving
        } else {
            0.0
        }
    }
}

/// Climb and descent, counting a change only once it passes `threshold` metres: GPS
/// and barometers jitter, and summing every wiggle doubles the climb on flat ground.
pub fn climb(eles: impl Iterator<Item = f64>, threshold: f64) -> (f64, f64) {
    let (mut up, mut down) = (0.0, 0.0);
    let mut anchor: Option<f64> = None;
    for e in eles {
        match anchor {
            None => anchor = Some(e),
            Some(a) if e - a >= threshold => {
                up += e - a;
                anchor = Some(e);
            }
            Some(a) if a - e >= threshold => {
                down += a - e;
                anchor = Some(e);
            }
            _ => {}
        }
    }
    (up, down)
}

impl Track {
    /// Distance from the start to each point, metres.
    pub fn cumulative(&self) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.points.len());
        let mut d = 0.0;
        for (i, p) in self.points.iter().enumerate() {
            if i > 0 {
                d += distance(&self.points[i - 1], p);
            }
            out.push(d);
        }
        out
    }

    pub fn stats(&self) -> Stats {
        let mut s = Stats::default();
        let pts = &self.points;
        if pts.is_empty() {
            return s;
        }
        let stopped = self.sport.stopped_below();
        let (mut hr_sum, mut hr_time, mut pw_sum, mut pw_time) = (0.0, 0.0, 0.0, 0.0);
        for w in pts.windows(2) {
            let d = distance(&w[0], &w[1]);
            s.distance += d;
            if let (Some(t0), Some(t1)) = (w[0].time, w[1].time) {
                let dt = t1 - t0;
                if dt > 0.0 {
                    let v = d / dt;
                    // A pause longer than a minute isn't moving, however far it says.
                    if v >= stopped && dt < 60.0 {
                        s.moving += dt;
                    }
                    if dt <= 30.0 && v < 120.0 {
                        s.max_speed = s.max_speed.max(v);
                    }
                    if let Some(h) = w[1].hr {
                        hr_sum += h as f64 * dt;
                        hr_time += dt;
                    }
                    if let Some(p) = w[1].power {
                        pw_sum += p as f64 * dt;
                        pw_time += dt;
                    }
                }
            }
        }
        // Without times (a planned route), there's no time to show.
        s.start = pts.iter().find_map(|p| p.time);
        if let (Some(a), Some(b)) = (s.start, pts.iter().rev().find_map(|p| p.time)) {
            s.elapsed = (b - a).max(0.0);
        }
        let eles: Vec<f64> = pts.iter().filter_map(|p| p.ele).collect();
        (s.climb, s.descent) = climb(eles.iter().copied(), 3.0);
        s.ele_min = eles.iter().copied().reduce(f64::min);
        s.ele_max = eles.iter().copied().reduce(f64::max);
        s.max_hr = pts.iter().filter_map(|p| p.hr).max();
        s.avg_hr = (hr_time > 0.0).then(|| hr_sum / hr_time);
        s.avg_power = (pw_time > 0.0).then(|| pw_sum / pw_time);
        s
    }

    /// Time and climb for each whole `every` metres (a kilometre, a mile), and the rest.
    pub fn splits(&self, every: f64) -> Vec<Split> {
        let cum = self.cumulative();
        let mut out = Vec::new();
        let mut start = 0;
        let mut next = every;
        for i in 1..self.points.len() {
            let last = i + 1 == self.points.len();
            if cum[i] >= next || last {
                let seg = &self.points[start..=i];
                let time = match (
                    seg.first().and_then(|p| p.time),
                    seg.last().and_then(|p| p.time),
                ) {
                    (Some(a), Some(b)) => Some(b - a),
                    _ => None,
                };
                let (up, down) = climb(seg.iter().filter_map(|p| p.ele), 1.0);
                let hr: Vec<f64> = seg.iter().filter_map(|p| p.hr.map(f64::from)).collect();
                out.push(Split {
                    distance: cum[i] - cum[start],
                    time,
                    climb: up,
                    descent: down,
                    hr: (!hr.is_empty()).then(|| hr.iter().sum::<f64>() / hr.len() as f64),
                });
                start = i;
                next += every;
                // Skip any whole splits a long gap jumped over.
                while cum[i] >= next {
                    next += every;
                }
            }
        }
        // A last scrap under 5 % of a split isn't worth a row of its own.
        if out.len() > 1 && out.last().is_some_and(|s| s.distance < every * 0.05) {
            let s = out.pop().unwrap_or_default();
            if let Some(l) = out.last_mut() {
                l.distance += s.distance;
                l.time = l.time.zip(s.time).map(|(a, b)| a + b).or(l.time);
                l.climb += s.climb;
                l.descent += s.descent;
            }
        }
        out
    }

    /// Seconds spent in each heart-rate zone; `bounds` are the zones' lower limits
    /// (beats per minute) from zone 2 up: four numbers give five zones.
    pub fn zones(&self, bounds: &[u16]) -> Vec<f64> {
        let mut out = vec![0.0; bounds.len() + 1];
        for w in self.points.windows(2) {
            if let (Some(t0), Some(t1), Some(h)) = (w[0].time, w[1].time, w[1].hr) {
                let dt = t1 - t0;
                if dt > 0.0 && dt < 60.0 {
                    let z = bounds.iter().filter(|&&b| h >= b).count();
                    out[z] += dt;
                }
            }
        }
        out
    }

    /// The bounding box: (south, west, north, east).
    pub fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        let mut it = self.points.iter();
        let f = it.next()?;
        Some(it.fold((f.lat, f.lon, f.lat, f.lon), |(s, w, n, e), p| {
            (s.min(p.lat), w.min(p.lon), n.max(p.lat), e.max(p.lon))
        }))
    }

    /// Speed at each point, m/s, smoothed over about `window` seconds.
    pub fn speeds(&self, window: f64) -> Vec<f64> {
        let n = self.points.len();
        let cum = self.cumulative();
        let mut out = vec![0.0; n];
        let mut lo = 0;
        let mut hi = 0;
        for i in 0..n {
            let Some(t) = self.points[i].time else {
                continue;
            };
            while lo < i && self.points[lo].time.is_some_and(|x| x < t - window / 2.0) {
                lo += 1;
            }
            hi = hi.max(i);
            while hi + 1 < n
                && self.points[hi + 1]
                    .time
                    .is_some_and(|x| x <= t + window / 2.0)
            {
                hi += 1;
            }
            // At least the neighbours, however far apart the points are.
            let (lo, hi) = (lo.min(i.saturating_sub(1)), hi.max((i + 1).min(n - 1)));
            if let (Some(a), Some(b)) = (self.points[lo].time, self.points[hi].time)
                && b > a
            {
                out[i] = (cum[hi] - cum[lo]) / (b - a);
            }
        }
        out
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Split {
    pub distance: f64,
    pub time: Option<f64>,
    pub climb: f64,
    pub descent: f64,
    pub hr: Option<f64>,
}

/// `1:05:09` or `5:09`.
pub fn clock(secs: f64) -> String {
    let s = secs.max(0.0).round() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(lat: f64, lon: f64, ele: f64, time: f64, hr: u16) -> Point {
        Point {
            lat,
            lon,
            ele: Some(ele),
            time: Some(time),
            hr: Some(hr),
            ..Default::default()
        }
    }

    #[test]
    fn distance_climb_and_time() {
        // One degree of latitude is about 111.2 km.
        let a = pt(0.0, 0.0, 0.0, 0.0, 100);
        let b = pt(1.0, 0.0, 0.0, 0.0, 100);
        assert!((distance(&a, &b) - 111_195.0).abs() < 20.0);
        // Jitter of ±1 m on flat ground is no climb; a real 10 m rise is.
        assert_eq!(
            climb([100.0, 101.0, 99.5, 100.5, 100.0].into_iter(), 3.0),
            (0.0, 0.0)
        );
        assert_eq!(
            climb([100.0, 104.0, 110.0, 105.0].into_iter(), 3.0),
            (10.0, 5.0)
        );
        // 0.0001° of latitude is 11.1 m: 10 points a second apart, then a 5-minute stop.
        let mut pts: Vec<Point> = (0..10)
            .map(|i| pt(i as f64 * 0.0001, 0.0, 100.0 + i as f64, i as f64, 120 + i))
            .collect();
        pts.push(pt(0.0009, 0.0, 109.0, 309.0, 100));
        let t = Track {
            name: "t".into(),
            sport: Sport::Run,
            points: pts,
        };
        let s = t.stats();
        assert!((s.distance - 100.07).abs() < 0.5, "{}", s.distance);
        assert_eq!(s.elapsed, 309.0);
        assert_eq!(s.moving, 9.0);
        assert_eq!(s.max_hr, Some(129));
        assert_eq!(clock(s.elapsed), "5:09");
        assert_eq!(clock(3909.0), "1:05:09");
    }

    #[test]
    fn splits_and_zones() {
        // 2.5 km north in 25 points of 0.1 km, 30 s each.
        let step = 100.0 / 111_195.0;
        let pts: Vec<Point> = (0..=25)
            .map(|i| {
                pt(
                    i as f64 * step,
                    0.0,
                    100.0 + i as f64 * 2.0,
                    i as f64 * 30.0,
                    140 + i as u16,
                )
            })
            .collect();
        let t = Track {
            points: pts,
            ..Default::default()
        };
        let sp = t.splits(1000.0);
        assert_eq!(sp.len(), 3);
        assert!((sp[0].distance - 1000.0).abs() < 1.0);
        assert_eq!(sp[0].time, Some(300.0));
        assert!((sp[0].climb - 20.0).abs() < 0.1);
        assert!((sp[2].distance - 500.0).abs() < 1.0);
        // Zones from 150, 160: below 150, 150–159, 160 and up.
        let z = t.zones(&[150, 160]);
        assert_eq!(z, vec![9.0 * 30.0, 10.0 * 30.0, 6.0 * 30.0]);
        let v = t.speeds(60.0);
        assert!((v[10] - 100.0 / 30.0).abs() < 0.05, "{}", v[10]);
    }
}
