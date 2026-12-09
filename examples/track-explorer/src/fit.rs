//! FIT, the binary files Garmin, Wahoo, Coros and others record: just what a track
//! needs (the `record` messages' position, altitude, heart rate, cadence and power,
//! and the sport), read by a small decoder that follows the format's definitions and
//! skips everything else, developer fields included.

use crate::track::{Point, Sport, Track};

/// FIT counts seconds from 1989-12-31 00:00 UTC.
const EPOCH: f64 = 631_065_600.0;
const RECORD: u16 = 20;
const SESSION: u16 = 18;
const SPORT: u16 = 12;
const SEMICIRCLE: f64 = 180.0 / 2_147_483_648.0;

#[derive(Clone)]
struct Def {
    big: bool,
    global: u16,
    /// (field number, size, base type)
    fields: Vec<(u8, u8, u8)>,
    dev_size: usize,
}

fn value(bytes: &[u8], big: bool, base: u8) -> Option<i64> {
    let signed = matches!(base & 0x1f, 1 | 3 | 5 | 14);
    let size = match base & 0x1f {
        0 | 1 | 2 | 10 | 13 => 1,
        3 | 4 | 11 => 2,
        5 | 6 | 12 | 8 => 4,
        _ => return None,
    };
    let b = bytes.get(..size)?;
    let mut raw: u64 = 0;
    for i in 0..size {
        let byte = if big { b[i] } else { b[size - 1 - i] };
        raw = raw << 8 | byte as u64;
    }
    // Each base type's "no value".
    let invalid = match base & 0x1f {
        1 => 0x7f,
        3 => 0x7fff,
        5 => 0x7fff_ffff,
        10..=12 => 0,
        _ => (1u64 << (size * 8)) - 1,
    };
    if raw == invalid {
        return None;
    }
    Some(if signed {
        let shift = 64 - size * 8;
        ((raw << shift) as i64) >> shift
    } else {
        raw as i64
    })
}

fn sport_of(n: i64) -> Sport {
    match n {
        1 => Sport::Run,
        2 => Sport::Ride,
        11 => Sport::Walk,
        17 => Sport::Hike,
        _ => Sport::Other,
    }
}

pub fn is_fit(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[8..12] == b".FIT"
}

/// Reads a FIT activity.
pub fn read(bytes: &[u8]) -> Result<Track, String> {
    if !is_fit(bytes) {
        return Err("It isn't a FIT file.".into());
    }
    let header = bytes[0] as usize;
    let size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let end = (header + size).min(bytes.len());
    let mut defs: [Option<Def>; 16] = Default::default();
    let mut at = header;
    let mut last_time: Option<u32> = None;
    let mut track = Track::default();
    let cut = || "The FIT file stops part-way through a message.".to_owned();
    while at < end {
        let h = bytes[at];
        at += 1;
        if h & 0x80 == 0 && h & 0x40 != 0 {
            // A definition.
            let dev = h & 0x20 != 0;
            let rest = bytes.get(at..at + 5).ok_or_else(cut)?;
            let big = rest[1] == 1;
            let global = if big {
                u16::from_be_bytes([rest[2], rest[3]])
            } else {
                u16::from_le_bytes([rest[2], rest[3]])
            };
            let n = rest[4] as usize;
            at += 5;
            let f = bytes.get(at..at + n * 3).ok_or_else(cut)?;
            let fields = f.chunks(3).map(|c| (c[0], c[1], c[2])).collect();
            at += n * 3;
            let mut dev_size = 0;
            if dev {
                let nd = *bytes.get(at).ok_or_else(cut)? as usize;
                at += 1;
                let d = bytes.get(at..at + nd * 3).ok_or_else(cut)?;
                dev_size = d.chunks(3).map(|c| c[1] as usize).sum();
                at += nd * 3;
            }
            defs[(h & 0x0f) as usize] = Some(Def {
                big,
                global,
                fields,
                dev_size,
            });
            continue;
        }
        // A data message, maybe with a compressed time in its header.
        let (local, offset) = if h & 0x80 != 0 {
            ((h >> 5) & 0x03, Some(h & 0x1f))
        } else {
            (h & 0x0f, None)
        };
        let def = defs[local as usize]
            .clone()
            .ok_or("The FIT file uses a message it never defined.")?;
        let mut time = offset.and_then(|o| {
            let last = last_time?;
            let mut t = (last & !0x1f) | o as u32;
            if (o as u32) < (last & 0x1f) {
                t += 0x20;
            }
            Some(t)
        });
        let mut p = Point::default();
        let (mut lat, mut lon) = (None, None);
        let mut alt = None;
        for &(num, size, base) in &def.fields {
            let b = bytes.get(at..at + size as usize).ok_or_else(cut)?;
            at += size as usize;
            let v = value(b, def.big, base);
            match (def.global, num) {
                (_, 253) => {
                    if let Some(v) = v {
                        time = Some(v as u32);
                    }
                }
                (RECORD, 0) => lat = v,
                (RECORD, 1) => lon = v,
                (RECORD, 2) if alt.is_none() => alt = v.map(|a| a as f64 / 5.0 - 500.0),
                (RECORD, 78) => alt = v.map(|a| a as f64 / 5.0 - 500.0).or(alt),
                (RECORD, 3) => p.hr = v.map(|x| x as u16),
                (RECORD, 4) => p.cadence = v.map(|x| x as u16),
                (RECORD, 7) => p.power = v.map(|x| x as u16),
                (SESSION | SPORT, 5) if def.global == SESSION => {
                    if let Some(s) = v {
                        track.sport = sport_of(s);
                    }
                }
                (SPORT, 0) => {
                    if let Some(s) = v {
                        track.sport = sport_of(s);
                    }
                }
                _ => {}
            }
        }
        at += def.dev_size;
        if time.is_some() {
            last_time = time;
        }
        if def.global == RECORD
            && let (Some(la), Some(lo)) = (lat, lon)
        {
            p.lat = la as f64 * SEMICIRCLE;
            p.lon = lo as f64 * SEMICIRCLE;
            p.ele = alt;
            p.time = time.map(|t| t as f64 + EPOCH);
            track.points.push(p);
        }
    }
    if track.points.is_empty() {
        return Err("The FIT file has no positions in it (an indoor workout?).".into());
    }
    Ok(track)
}

/// FIT's CRC-16.
pub fn crc(bytes: &[u8]) -> u16 {
    const T: [u16; 16] = [
        0x0000, 0xCC01, 0xD801, 0x1400, 0xF001, 0x3C00, 0x2800, 0xE401, 0xA001, 0x6C00, 0x7800,
        0xB401, 0x5000, 0x9C01, 0x8801, 0x4400,
    ];
    let mut c = 0u16;
    for &b in bytes {
        let t = T[(c & 0xf) as usize];
        c = (c >> 4) & 0x0fff;
        c = c ^ t ^ T[(b & 0xf) as usize];
        let t = T[(c & 0xf) as usize];
        c = (c >> 4) & 0x0fff;
        c = c ^ t ^ T[((b >> 4) & 0xf) as usize];
    }
    c
}

/// Writes a track as a FIT activity (records and a session). For the sample files and
/// the tests.
pub fn write(t: &Track) -> Vec<u8> {
    let mut data = Vec::new();
    // Local 0: record = timestamp, lat, long, altitude, heart rate, cadence, power.
    data.extend([0x40, 0, 0]);
    data.extend(RECORD.to_le_bytes());
    data.extend([
        7, 253, 4, 0x86, 0, 4, 0x85, 1, 4, 0x85, 2, 2, 0x84, 3, 1, 0x02, 4, 1, 0x02, 7, 2, 0x84,
    ]);
    for p in &t.points {
        data.push(0x00);
        let ts = p.time.map_or(u32::MAX, |x| (x - EPOCH).max(0.0) as u32);
        data.extend(ts.to_le_bytes());
        data.extend(((p.lat / SEMICIRCLE).round() as i32).to_le_bytes());
        data.extend(((p.lon / SEMICIRCLE).round() as i32).to_le_bytes());
        data.extend(
            p.ele
                .map_or(u16::MAX, |e| {
                    ((e + 500.0) * 5.0).round().clamp(0.0, 65534.0) as u16
                })
                .to_le_bytes(),
        );
        data.push(p.hr.map_or(0xff, |h| h.min(254) as u8));
        data.push(p.cadence.map_or(0xff, |c| c.min(254) as u8));
        data.extend(p.power.map_or(u16::MAX, |w| w.min(65534)).to_le_bytes());
    }
    // Local 1: session = sport.
    data.extend([0x41, 0, 0]);
    data.extend(SESSION.to_le_bytes());
    data.extend([1, 5, 1, 0x00, 0x01]);
    data.push(match t.sport {
        Sport::Run => 1,
        Sport::Ride => 2,
        Sport::Walk => 11,
        Sport::Hike => 17,
        Sport::Other => 0,
    });
    let mut out = vec![14, 0x20];
    out.extend(2195u16.to_le_bytes());
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(b".FIT");
    let hc = crc(&out);
    out.extend(hc.to_le_bytes());
    out.extend(&data);
    let c = crc(&out);
    out.extend(c.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_track_goes_through_fit() {
        let t = Track {
            name: String::new(),
            sport: Sport::Ride,
            points: (0..20)
                .map(|i| Point {
                    lat: 46.5 + i as f64 * 1e-4,
                    lon: 7.9 - i as f64 * 1e-4,
                    ele: Some(1200.0 + i as f64),
                    time: Some(1_717_525_325.0 + i as f64),
                    hr: if i == 3 { None } else { Some(120 + i) },
                    cadence: Some(80),
                    power: Some(200),
                })
                .collect(),
        };
        let bytes = write(&t);
        assert_eq!(crc(&bytes), 0, "a file with its CRC checks to 0");
        let back = read(&bytes).unwrap();
        assert_eq!(back.sport, Sport::Ride);
        assert_eq!(back.points.len(), 20);
        let (a, b) = (&t.points[7], &back.points[7]);
        assert!((a.lat - b.lat).abs() < 1e-6 && (a.lon - b.lon).abs() < 1e-6);
        assert_eq!(
            (b.ele, b.time, b.hr, b.power),
            (Some(1207.0), Some(1_717_525_332.0), Some(127), Some(200))
        );
        assert_eq!(back.points[3].hr, None);
        assert!(read(b"not a fit file at all").is_err());
        assert!(read(&bytes[..40]).is_err());
    }

    #[test]
    fn compressed_times_and_developer_fields() {
        // A definition with one developer field (2 bytes), then a record with a full
        // time, then one with a compressed time 3 seconds on.
        let mut data = vec![0x60, 0, 0];
        data.extend(RECORD.to_le_bytes());
        data.extend([3, 253, 4, 0x86, 0, 4, 0x85, 1, 4, 0x85, 1, 9, 2, 0]);
        let rec = |d: &mut Vec<u8>, h: u8, ts: u32| {
            d.push(h);
            d.extend(ts.to_le_bytes());
            d.extend(1_000_000i32.to_le_bytes());
            d.extend(2_000_000i32.to_le_bytes());
            d.extend([7, 7]);
        };
        rec(&mut data, 0x00, 1000);
        // A record with a compressed time has no timestamp field, so it has a definition
        // of its own (local 1); its header: compressed, local 1, (1000 + 3) & 31.
        let mut data3 = vec![0x41, 0, 0];
        data3.extend(RECORD.to_le_bytes());
        data3.extend([2, 0, 4, 0x85, 1, 4, 0x85]);
        data3.push(0x80 | (1 << 5) | ((1003 & 0x1f) as u8));
        data3.extend(1_000_000i32.to_le_bytes());
        data3.extend(2_000_000i32.to_le_bytes());
        data.extend(data3);
        let mut f = vec![12, 0x20, 0, 0];
        f.extend((data.len() as u32).to_le_bytes());
        f.extend(b".FIT");
        f.extend(&data);
        let t = read(&f).unwrap();
        assert_eq!(t.points.len(), 2);
        assert_eq!(t.points[0].time, Some(1000.0 + EPOCH));
        assert_eq!(t.points[1].time, Some(1003.0 + EPOCH));
        assert!((t.points[0].lat - 1_000_000.0 * SEMICIRCLE).abs() < 1e-12);
    }
}
