//! GPX 1.0 and 1.1: tracks (and routes, when there's no track), with heart rate, cadence
//! and power from the extensions Garmin, Strava and others write.

use crate::track::{Point, Sport, Track};

fn number(n: roxmltree::Node, name: &str) -> Option<f64> {
    n.attribute(name)?.trim().parse().ok()
}

fn child_text<'a>(n: roxmltree::Node<'a, 'a>, name: &str) -> Option<&'a str> {
    n.children()
        .find(|c| c.tag_name().name() == name)
        .and_then(|c| c.text())
        .map(str::trim)
}

/// `2024-06-04T18:22:05Z`, with or without fractions or an offset.
pub fn parse_time(s: &str) -> Option<f64> {
    chrono::DateTime::parse_from_rfc3339(s.trim())
        .ok()
        .map(|d| d.timestamp_micros() as f64 / 1e6)
        .or_else(|| {
            chrono::NaiveDateTime::parse_from_str(s.trim(), "%Y-%m-%dT%H:%M:%S%.f")
                .ok()
                .map(|d| d.and_utc().timestamp_micros() as f64 / 1e6)
        })
}

fn point(n: roxmltree::Node) -> Option<Point> {
    let lat = number(n, "lat")?;
    let lon = number(n, "lon")?;
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return None;
    }
    let mut p = Point {
        lat,
        lon,
        ..Default::default()
    };
    p.ele = child_text(n, "ele").and_then(|t| t.parse().ok());
    p.time = child_text(n, "time").and_then(parse_time);
    // Extensions: any element named hr / heartrate, cad / cadence, power / watts.
    for d in n.descendants() {
        let v = || {
            d.text()
                .and_then(|t| t.trim().parse::<f64>().ok())
                .map(|x| x.round() as u16)
        };
        match d.tag_name().name().to_ascii_lowercase().as_str() {
            "hr" | "heartrate" => p.hr = v(),
            "cad" | "cadence" => p.cadence = v(),
            "power" | "watts" => p.power = v(),
            _ => {}
        }
    }
    Some(p)
}

/// Reads a GPX file: one `Track` for each `<trk>` (its segments joined), or for each
/// `<rte>` when there are no tracks.
pub fn read(text: &str) -> Result<Vec<Track>, String> {
    let doc = roxmltree::Document::parse(text).map_err(|e| format!("It isn't GPX: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "gpx" {
        return Err("It isn't GPX: it doesn't start with <gpx>.".into());
    }
    let file_name = root
        .children()
        .find(|c| c.tag_name().name() == "metadata")
        .and_then(|m| child_text(m, "name"))
        .map(str::to_owned);
    let mut out = Vec::new();
    for (kind, pt) in [("trk", "trkpt"), ("rte", "rtept")] {
        for t in root.children().filter(|c| c.tag_name().name() == kind) {
            let points: Vec<Point> = t
                .descendants()
                .filter(|d| d.tag_name().name() == pt)
                .filter_map(point)
                .collect();
            if points.is_empty() {
                continue;
            }
            let name = child_text(t, "name")
                .map(str::to_owned)
                .or_else(|| file_name.clone())
                .unwrap_or_default();
            let sport = child_text(t, "type")
                .map(Sport::guess)
                .unwrap_or_else(|| Sport::guess(&name));
            out.push(Track {
                name,
                sport,
                points,
            });
        }
        if !out.is_empty() {
            break;
        }
    }
    if out.is_empty() {
        return Err("The GPX file has no track or route in it.".into());
    }
    Ok(out)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Writes a track as GPX 1.1, heart rate and cadence as Garmin's extension.
pub fn write(t: &Track) -> String {
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gpx version=\"1.1\" creator=\"Track Explorer\" xmlns=\"http://www.topografix.com/GPX/1/1\" xmlns:gpxtpx=\"http://www.garmin.com/xmlschemas/TrackPointExtension/v1\">\n",
    );
    s += &format!(
        "  <trk>\n    <name>{}</name>\n    <type>{}</type>\n    <trkseg>\n",
        escape(&t.name),
        t.sport.name().to_lowercase()
    );
    for p in &t.points {
        s += &format!("      <trkpt lat=\"{:.7}\" lon=\"{:.7}\">", p.lat, p.lon);
        if let Some(e) = p.ele {
            s += &format!("<ele>{e:.1}</ele>");
        }
        if let Some(t) = p
            .time
            .and_then(|t| chrono::DateTime::from_timestamp(t.floor() as i64, 0))
        {
            s += &format!("<time>{}</time>", t.format("%Y-%m-%dT%H:%M:%SZ"));
        }
        if p.hr.is_some() || p.cadence.is_some() {
            s += "<extensions><gpxtpx:TrackPointExtension>";
            if let Some(h) = p.hr {
                s += &format!("<gpxtpx:hr>{h}</gpxtpx:hr>");
            }
            if let Some(c) = p.cadence {
                s += &format!("<gpxtpx:cad>{c}</gpxtpx:cad>");
            }
            s += "</gpxtpx:TrackPointExtension></extensions>";
        }
        s += "</trkpt>\n";
    }
    s += "    </trkseg>\n  </trk>\n</gpx>\n";
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_tracks_routes_and_extensions() {
        let g = r#"<?xml version="1.0"?>
<gpx version="1.1" xmlns="http://www.topografix.com/GPX/1/1" xmlns:gpxtpx="http://www.garmin.com/xmlschemas/TrackPointExtension/v1">
 <metadata><name>Sunday</name></metadata>
 <trk><type>running</type><trkseg>
  <trkpt lat="51.5" lon="-0.1"><ele>12.5</ele><time>2024-06-04T18:22:05Z</time>
   <extensions><gpxtpx:TrackPointExtension><gpxtpx:hr>141</gpxtpx:hr><gpxtpx:cad>88</gpxtpx:cad></gpxtpx:TrackPointExtension></extensions></trkpt>
  <trkpt lat="51.501" lon="-0.1"><time>2024-06-04T18:22:10.500+00:00</time></trkpt>
  <trkpt lat="999" lon="0"/>
 </trkseg></trk>
</gpx>"#;
        let t = read(g).unwrap();
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].name, "Sunday");
        assert_eq!(t[0].sport, Sport::Run);
        assert_eq!(t[0].points.len(), 2, "the point off the globe is dropped");
        let p = t[0].points[0];
        assert_eq!((p.ele, p.hr, p.cadence), (Some(12.5), Some(141), Some(88)));
        assert_eq!(p.time, Some(1_717_525_325.0));
        assert_eq!(t[0].points[1].time, Some(1_717_525_330.5));
        // A route, when there's no track.
        let r = read(r#"<gpx><rte><name>Plan</name><rtept lat="1" lon="2"/><rtept lat="1.1" lon="2"/></rte></gpx>"#).unwrap();
        assert_eq!((r[0].name.as_str(), r[0].points.len()), ("Plan", 2));
        assert!(read("<kml/>").is_err());
        assert!(read("<gpx></gpx>").unwrap_err().contains("no track"));
        // Written and read back.
        let back = read(&write(&t[0])).unwrap();
        assert_eq!(back[0].points[0].hr, Some(141));
        assert_eq!(back[0].sport, Sport::Run);
    }
}
