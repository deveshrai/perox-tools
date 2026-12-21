//! Sample activities, made by the app so they can be shared freely: a mountain hike, a
//! riverside run, a ride and a walk in real places, as the GPX and FIT files a watch or
//! a bike computer would write.

use std::path::{Path, PathBuf};

use crate::track::{Point, Sport, Track, distance};

/// A smooth loop (or out-and-back) through `way` (lat, lon), with points about
/// `spacing` metres apart.
fn path(way: &[(f64, f64)], spacing: f64) -> Vec<(f64, f64)> {
    // Catmull-Rom through the waypoints.
    let n = way.len();
    let mut out = Vec::new();
    for i in 0..n - 1 {
        let p0 = way[i.saturating_sub(1)];
        let (p1, p2) = (way[i], way[i + 1]);
        let p3 = way[(i + 2).min(n - 1)];
        let a = Point {
            lat: p1.0,
            lon: p1.1,
            ..Default::default()
        };
        let b = Point {
            lat: p2.0,
            lon: p2.1,
            ..Default::default()
        };
        let steps = (distance(&a, &b) / spacing).ceil().max(1.0) as usize;
        for s in 0..steps {
            let t = s as f64 / steps as f64;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f64, b: f64, c: f64, d: f64| {
                0.5 * (2.0 * b
                    + (-a + c) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                    + (-a + 3.0 * b - 3.0 * c + d) * t3)
            };
            out.push((f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1)));
        }
    }
    out.push(way[n - 1]);
    out
}

/// A little wobble, the same every time.
fn wobble(i: usize, k: f64) -> f64 {
    ((i as f64 * 0.37).sin() * 0.6 + (i as f64 * 1.13).sin() * 0.3 + (i as f64 * 2.71).sin() * 0.1)
        * k
}

/// What the device recorded besides position and height.
#[derive(Clone, Copy)]
struct Sensors {
    hr: bool,
    power: bool,
}

/// Walks a path at a speed that slows uphill, with heart rate that follows the effort.
fn activity(
    name: &str,
    sport: Sport,
    way: &[(f64, f64)],
    start: f64,
    flat_speed: f64,
    ele: impl Fn(f64) -> f64,
    sensors: Sensors,
) -> Track {
    let Sensors { hr, power } = sensors;
    let pts = path(way, 6.0);
    let total: f64 = pts
        .windows(2)
        .map(|w| {
            distance(
                &Point {
                    lat: w[0].0,
                    lon: w[0].1,
                    ..Default::default()
                },
                &Point {
                    lat: w[1].0,
                    lon: w[1].1,
                    ..Default::default()
                },
            )
        })
        .sum();
    let mut out = Vec::new();
    let (mut t, mut d, mut effort) = (start, 0.0, 0.3);
    let mut last_e = ele(0.0);
    for (i, &(lat, lon)) in pts.iter().enumerate() {
        if i > 0 {
            let p = Point {
                lat: pts[i - 1].0,
                lon: pts[i - 1].1,
                ..Default::default()
            };
            let step = distance(
                &p,
                &Point {
                    lat,
                    lon,
                    ..Default::default()
                },
            );
            d += step;
            let e = ele(d / total);
            let grade = ((e - last_e) / step.max(0.1)).clamp(-0.3, 0.3);
            last_e = e;
            let speed = (flat_speed
                * (1.0 - grade * if sport == Sport::Ride { 4.0 } else { 2.8 })
                * (1.0 + wobble(i / 25, 0.08)))
            .clamp(flat_speed * 0.4, flat_speed * 1.6);
            t += step / speed;
            // Effort follows the climb, slowly, as a heart does.
            effort += ((0.5 + grade * 3.0).clamp(0.2, 1.0) - effort) * 0.02;
        }
        let e = ele(d / total) + wobble(i / 8, 0.4);
        out.push(Point {
            lat,
            lon,
            ele: Some((e * 10.0).round() / 10.0),
            time: Some(t.round()),
            hr: hr.then(|| (88.0 + effort * 72.0 + wobble(i / 6 + 7, 3.0)).round() as u16),
            cadence: (sport == Sport::Run).then(|| (168.0 + wobble(i, 6.0)).round() as u16),
            power: power
                .then(|| (120.0 + effort * 180.0 + wobble(i, 25.0)).max(0.0).round() as u16),
        });
    }
    // Records every second or so, as watches do; ours are every 6 m: keep one a second.
    let mut thin: Vec<Point> = Vec::new();
    for p in out {
        if thin.last().and_then(|l| l.time) != p.time {
            thin.push(p);
        }
    }
    Track {
        name: name.into(),
        sport,
        points: thin,
    }
}

/// The four sample activities, the last one `days_ago` before `now` (seconds).
pub fn tracks(now: f64) -> Vec<Track> {
    let day = 86_400.0;
    let morning = (now / day).floor() * day;
    let hike_way = [
        (46.5966, 7.9076),
        (46.5989, 7.9162),
        (46.6031, 7.9259),
        (46.6078, 7.9330),
        (46.6150, 7.9372),
        (46.6219, 7.9395),
        (46.6280, 7.9466),
        (46.6230, 7.9560),
        (46.6148, 7.9541),
        (46.6065, 7.9455),
        (46.5990, 7.9310),
        (46.5966, 7.9076),
    ];
    // The hike climbs ~900 m to a ridge and comes down another way.
    let hike = activity(
        "Lauterbrunnen ridge",
        Sport::Hike,
        &hike_way,
        morning - 2.0 * day + 8.0 * 3600.0,
        1.25,
        |f| 800.0 + 950.0 * (std::f64::consts::PI * f).sin().powf(1.4),
        Sensors {
            hr: true,
            power: false,
        },
    );
    let run_way = [
        (51.5007, -0.1246),
        (51.5033, -0.1196),
        (51.5076, -0.1223),
        (51.5101, -0.1180),
        (51.5081, -0.0983),
        (51.5045, -0.0865),
        (51.5055, -0.0754),
        (51.5028, -0.0870),
        (51.5065, -0.0990),
        (51.5053, -0.1100),
        (51.5007, -0.1246),
    ];
    let run = activity(
        "Thames bridges loop",
        Sport::Run,
        &run_way,
        morning - 5.0 * day + 7.0 * 3600.0,
        3.2,
        |f| 8.0 + 6.0 * (f * 9.0).sin(),
        Sensors {
            hr: true,
            power: false,
        },
    );
    let ride_way = [
        (41.9794, 2.8214),
        (41.9930, 2.8390),
        (42.0220, 2.8640),
        (42.0510, 2.8690),
        (42.0750, 2.8560),
        (42.0640, 2.8120),
        (42.0390, 2.7800),
        (42.0100, 2.7750),
        (41.9870, 2.7980),
        (41.9794, 2.8214),
    ];
    let ride = activity(
        "Girona hills",
        Sport::Ride,
        &ride_way,
        morning - 9.0 * day + 9.0 * 3600.0,
        8.3,
        |f| 90.0 + 260.0 * (std::f64::consts::PI * f * 2.0).sin().abs() * (1.0 - f * 0.3),
        Sensors {
            hr: true,
            power: true,
        },
    );
    let walk_way = [
        (38.7076, -9.1365),
        (38.7115, -9.1300),
        (38.7139, -9.1334),
        (38.7186, -9.1312),
        (38.7139, -9.1270),
        (38.7100, -9.1290),
        (38.7076, -9.1365),
    ];
    let walk = activity(
        "Alfama evening walk",
        Sport::Walk,
        &walk_way,
        morning - 14.0 * day + 18.0 * 3600.0,
        1.3,
        |f| 20.0 + 70.0 * (std::f64::consts::PI * f).sin(),
        Sensors {
            hr: false,
            power: false,
        },
    );
    vec![hike, run, ride, walk]
}

/// Writes them into `dir` as a watch would: the ride as FIT, the others as GPX.
pub fn write(dir: &Path, now: f64) -> std::io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut out = Vec::new();
    for t in tracks(now) {
        let stem = t.name.to_lowercase().replace(' ', "-");
        let (file, bytes) = if t.sport == Sport::Ride {
            (dir.join(format!("{stem}.fit")), crate::fit::write(&t))
        } else {
            (
                dir.join(format!("{stem}.gpx")),
                crate::gpx::write(&t).into_bytes(),
            )
        };
        std::fs::write(&file, bytes)?;
        out.push(file);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_look_like_the_real_thing() {
        let ts = tracks(1_765_000_000.0);
        assert_eq!(ts.len(), 4);
        let hike = ts[0].stats();
        assert!(
            (7_000.0..16_000.0).contains(&hike.distance),
            "{}",
            hike.distance
        );
        assert!((800.0..1_200.0).contains(&hike.climb), "{}", hike.climb);
        assert!(hike.moving > 3600.0 && hike.avg_hr.is_some());
        // A hiker's pace (12–25 min/km) and heart rate (120–160 on average).
        let pace = 1000.0 / hike.speed() / 60.0;
        assert!((12.0..25.0).contains(&pace), "{pace} min/km");
        assert!(
            (120.0..160.0).contains(&hike.avg_hr.unwrap_or(0.0)),
            "{:?}",
            hike.avg_hr
        );
        let run = ts[1].stats();
        assert!(
            (5_000.0..12_000.0).contains(&run.distance),
            "{}",
            run.distance
        );
        assert!(run.climb < 80.0, "{}", run.climb);
        let pace = 1000.0 / run.speed();
        assert!((240.0..420.0).contains(&pace), "{pace} s/km");
        assert!(ts[2].stats().avg_power.is_some());
        assert!(ts[3].points.iter().all(|p| p.hr.is_none()));
        // Written and read back as GPX and FIT.
        let dir = std::env::temp_dir().join(format!("gps-sample-{}", std::process::id()));
        let files = write(&dir, 1_765_000_000.0).unwrap();
        let ride = crate::fit::read(&std::fs::read(&files[2]).unwrap()).unwrap();
        assert_eq!(ride.sport, Sport::Ride);
        assert_eq!(ride.points.len(), ts[2].points.len());
        let walk = crate::gpx::read(&std::fs::read_to_string(&files[3]).unwrap()).unwrap();
        assert_eq!(walk[0].name, "Alfama evening walk");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
