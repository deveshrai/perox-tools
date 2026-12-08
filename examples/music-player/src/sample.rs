//! Sample content, made by the app itself so it can be shared freely: three short albums
//! of generated music (WAV files with tags and a cover picture each) and a podcast whose
//! feed and episodes are files.

use std::f32::consts::TAU;
use std::path::{Path, PathBuf};

const RATE: u32 = 16_000;

/// (album, artist, year, colour, songs: (title, seconds, root note, pattern)).
/// A sample song: its title, length in seconds, root note (MIDI) and the notes it plays.
type Song = (&'static str, u32, i32, &'static [i32]);
type SampleAlbum = (&'static str, &'static str, i32, u32, &'static [Song]);

pub const ALBUMS: &[SampleAlbum] = &[
    (
        "Night Drive",
        "Aurora Lane",
        2024,
        0x6366f1,
        &[
            ("Midnight Signal", 28, 57, &[0, 7, 12, 7, 3, 10, 15, 10]),
            ("Neon Rain", 24, 55, &[0, 3, 7, 10, 12, 10, 7, 3]),
            ("Overpass", 26, 53, &[0, 5, 9, 12, 9, 5, 0, -3]),
            ("Last Exit", 22, 50, &[0, 7, 10, 15, 14, 10, 7, 5]),
        ],
    ),
    (
        "Paper Boats",
        "The Linden Trio",
        2023,
        0x0ea5e9,
        &[
            ("Harbour Lights", 26, 60, &[0, 4, 7, 12, 7, 4, 2, 4]),
            ("Gulls", 20, 62, &[0, 2, 4, 7, 9, 7, 4, 2]),
            ("Slow Current", 30, 57, &[0, 4, 7, 11, 12, 11, 7, 4]),
        ],
    ),
    (
        "Low Tide",
        "Mara Okafor",
        2025,
        0x14b8a6,
        &[
            ("Salt", 24, 52, &[0, 3, 7, 3, 5, 8, 12, 8]),
            ("Driftwood", 28, 55, &[0, 5, 7, 12, 7, 5, 3, 5]),
            ("Morning Fog", 26, 50, &[0, 7, 12, 14, 12, 7, 3, 7]),
        ],
    ),
];

/// Every sample song: (album, title).
#[cfg(test)]
pub const SONGS: &[(&str, &str)] = &[
    ("Night Drive", "Midnight Signal"),
    ("Night Drive", "Neon Rain"),
    ("Night Drive", "Overpass"),
    ("Night Drive", "Last Exit"),
    ("Paper Boats", "Harbour Lights"),
    ("Paper Boats", "Gulls"),
    ("Paper Boats", "Slow Current"),
    ("Low Tide", "Salt"),
    ("Low Tide", "Driftwood"),
    ("Low Tide", "Morning Fog"),
];

fn note(n: i32) -> f32 {
    440.0 * 2f32.powf((n - 69) as f32 / 12.0)
}

/// A gentle tune: the pattern as soft plucked notes over a quiet drone.
fn tune(seconds: u32, root: i32, pattern: &[i32]) -> Vec<i16> {
    let n = (RATE * seconds) as usize;
    let step = RATE as usize * 3 / 8;
    let mut out = vec![0f32; n];
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let k = i / step;
        let within = (i % step) as f32 / RATE as f32;
        let f = note(root + 12 + pattern[k % pattern.len()]);
        let env = (-within * 5.0).exp() * (within * 200.0).min(1.0);
        let pluck = (TAU * f * t).sin() * 0.6 + (TAU * f * 2.0 * t).sin() * 0.15;
        let bass = (TAU * note(root - 12 + if (k / 8) % 2 == 1 { 5 } else { 0 }) * t).sin() * 0.18;
        let fade = (t / 1.5).min(1.0) * ((seconds as f32 - t) / 2.0).clamp(0.0, 1.0);
        *s = (pluck * env + bass) * fade * 0.5;
    }
    out.into_iter()
        .map(|v| (v.clamp(-1.0, 1.0) * 30_000.0) as i16)
        .collect()
}

/// A WAV file with RIFF INFO tags.
fn wav(samples: &[i16], tags: &[(&[u8; 4], &str)]) -> Vec<u8> {
    let mut info = Vec::new();
    info.extend_from_slice(b"INFO");
    for (id, value) in tags {
        let mut v = value.as_bytes().to_vec();
        v.push(0);
        info.extend_from_slice(*id);
        info.extend_from_slice(&(v.len() as u32).to_le_bytes());
        if v.len() % 2 == 1 {
            v.push(0);
        }
        info.extend_from_slice(&v);
    }
    let data_len = samples.len() as u32 * 2;
    let mut b = Vec::new();
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(4 + 24 + 8 + info.len() as u32 + 8 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"LIST");
    b.extend_from_slice(&(info.len() as u32).to_le_bytes());
    b.extend_from_slice(&info);
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    b
}

/// A cover: a gradient with circles, in the album's colour.
fn cover(path: &Path, color: u32, seed: u32) -> std::io::Result<()> {
    let size = 480u32;
    let (r, g, b) = (
        (color >> 16) as f32,
        ((color >> 8) & 0xff) as f32,
        (color & 0xff) as f32,
    );
    let img = perox_ui::image::RgbImage::from_fn(size, size, |x, y| {
        let (fx, fy) = (x as f32 / size as f32, y as f32 / size as f32);
        let mut k = 1.0 - (fx + fy) * 0.35;
        for i in 0..3 {
            let cx = 0.3 + 0.2 * ((seed + i) % 3) as f32;
            let cy = 0.35 + 0.15 * i as f32;
            let rad = 0.16 + 0.07 * i as f32;
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            if (d - rad).abs() < 0.008 {
                k += 0.5;
            } else if d < rad {
                k += 0.08;
            }
        }
        let c = |v: f32| (v * k).clamp(0.0, 255.0) as u8;
        perox_ui::image::Rgb([c(r), c(g), c(b)])
    });
    img.save(path).map_err(std::io::Error::other)
}

/// Writes the sample albums into `dir` (an `Artist/Album/` folder each).
pub fn write_music(dir: &Path) -> std::io::Result<()> {
    for (ai, (album, artist, year, color, songs)) in ALBUMS.iter().enumerate() {
        let folder = dir.join(artist).join(album);
        std::fs::create_dir_all(&folder)?;
        cover(&folder.join("cover.png"), *color, ai as u32)?;
        for (i, (title, secs, root, pattern)) in songs.iter().enumerate() {
            let track = (i + 1).to_string();
            let file = folder.join(format!("{:02} {title}.wav", i + 1));
            let bytes = wav(
                &tune(*secs, *root, pattern),
                &[
                    (b"INAM", title),
                    (b"IART", artist),
                    (b"IPRD", album),
                    (b"IPRT", &track),
                    (b"ICRD", &year.to_string()),
                    (b"IGNR", "Ambient"),
                ],
            );
            std::fs::write(file, bytes)?;
        }
    }
    Ok(())
}

/// Writes the sample podcast into `dir`: its episodes, artwork and feed. Returns the feed.
pub fn write_podcast(dir: &Path, today: chrono::NaiveDate) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    cover(&dir.join("artwork.png"), 0xf43f5e, 7)?;
    let episodes = [
        (
            "Ep. 3: Shipping small",
            "Why the smallest useful release beats the big launch, and how to plan one you can ship this week.",
            0,
            34,
            57,
        ),
        (
            "Ep. 2: Naming things",
            "The second hardest problem in computing, with examples from real code and a checklist for your next variable.",
            7,
            30,
            60,
        ),
        (
            "Ep. 1: Hello, world",
            "Who we are, why we started a show about making software slowly, and what's coming up.",
            14,
            26,
            55,
        ),
    ];
    let mut items = String::new();
    for (i, (title, about, days_ago, secs, root)) in episodes.iter().enumerate() {
        let file = dir.join(format!("episode-{}.wav", 3 - i));
        std::fs::write(
            &file,
            wav(
                &tune(*secs, *root, &[0, 4, 7, 4]),
                &[(b"INAM", title), (b"IART", "Small Batch")],
            ),
        )?;
        let date = today - chrono::Days::new(*days_ago);
        let pub_date = date
            .and_hms_opt(8, 0, 0)
            .map(|d| d.and_utc().to_rfc2822())
            .unwrap_or_default();
        items.push_str(&format!(
            "  <item>\n    <title>{title}</title>\n    <guid>small-batch-{n}</guid>\n    <pubDate>{pub_date}</pubDate>\n    <itunes:duration>{secs}</itunes:duration>\n    <description>{about}</description>\n    <enclosure url=\"file://{url}\" type=\"audio/wav\"/>\n  </item>\n",
            n = 3 - i,
            url = file.display().to_string().replace(' ', "%20"),
        ));
    }
    let feed = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\" xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\">\n<channel>\n  <title>Small Batch</title>\n  <itunes:author>Dana &amp; Lee</itunes:author>\n  <description>A weekly show about making software slowly, and well. A sample feed: its episodes are files the app made.</description>\n  <itunes:image href=\"file://{art}\"/>\n{items}</channel>\n</rss>\n",
        art = dir
            .join("artwork.png")
            .display()
            .to_string()
            .replace(' ', "%20"),
    );
    let path = dir.join("feed.xml");
    std::fs::write(&path, feed)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_files_read_back() {
        let dir = std::env::temp_dir().join(format!("sample-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write_music(&dir).unwrap();
        let song = dir.join("Aurora Lane/Night Drive/01 Midnight Signal.wav");
        let t = perox_ui::audio::tags(&song).unwrap();
        assert_eq!(
            (t.title.as_str(), t.artist.as_str(), t.album.as_str()),
            ("Midnight Signal", "Aurora Lane", "Night Drive")
        );
        assert_eq!((t.track, t.year), (Some(1), Some(2024)));
        assert_eq!(t.duration.map(|d| d.as_secs()), Some(28));
        assert_eq!(SONGS.len(), ALBUMS.iter().map(|a| a.4.len()).sum::<usize>());
        let feed = write_podcast(
            &dir.join("pod"),
            chrono::NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(),
        )
        .unwrap();
        let show = crate::podcasts::parse("f", &std::fs::read_to_string(feed).unwrap()).unwrap();
        assert_eq!(show.episodes.len(), 3);
        assert_eq!(show.episodes[0].title, "Ep. 3: Shipping small");
        assert!(show.image_url.starts_with("file://"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
