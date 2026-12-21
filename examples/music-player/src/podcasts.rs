//! Podcasts: reading a show's feed (RSS 2.0 with the iTunes tags every podcast host
//! writes), the shows someone follows with where they got to in each episode, and
//! downloading episodes to play offline.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

const USER_AGENT: &str = "PeroxIDE Music Player sample (https://github.com/deveshrai/perox-tools)";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Episode {
    pub guid: String,
    pub title: String,
    /// Seconds since 1970.
    pub published: i64,
    pub seconds: f64,
    pub summary: String,
    /// The audio's address.
    pub url: String,
    // Ours, kept across refreshes.
    pub position: f64,
    pub played: bool,
    pub file: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Show {
    /// The feed's address: what identifies the show.
    pub feed: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub image_url: String,
    pub image_file: Option<PathBuf>,
    /// Newest first.
    pub episodes: Vec<Episode>,
    pub refreshed: i64,
}

impl Show {
    pub fn new_episodes(&self) -> usize {
        self.episodes
            .iter()
            .filter(|e| !e.played && e.position < 1.0)
            .count()
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent(USER_AGENT)
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into()
}

/// A feed or a file: `https://…`, `file:///…`, or a path.
fn local(addr: &str) -> Option<PathBuf> {
    if let Some(p) = addr.strip_prefix("file://") {
        return Some(PathBuf::from(p.replace("%20", " ")));
    }
    (!addr.contains("://")).then(|| PathBuf::from(addr))
}

pub fn fetch_text(addr: &str) -> Result<String, String> {
    if let Some(p) = local(addr) {
        return std::fs::read_to_string(&p)
            .map_err(|e| format!("Couldn't read {}: {e}", p.display()));
    }
    agent()
        .get(addr)
        .call()
        .map_err(|e| format!("Couldn't reach the feed: {e}"))?
        .body_mut()
        .with_config()
        .limit(20 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| format!("Couldn't read the feed: {e}"))
}

/// `01:02:03`, `62:03`, `3723` → seconds.
fn duration(s: &str) -> f64 {
    let parts: Vec<f64> = s
        .trim()
        .split(':')
        .filter_map(|p| p.trim().parse().ok())
        .collect();
    parts.iter().fold(0.0, |acc, p| acc * 60.0 + p)
}

/// Drops HTML tags and decodes the common entities: show notes are often HTML.
pub fn plain(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#8217;", "\u{2019}");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Reads a feed's XML into a show (with no state of ours yet).
pub fn parse(feed: &str, xml: &str) -> Result<Show, String> {
    let doc =
        roxmltree::Document::parse(xml).map_err(|e| format!("That isn't a podcast feed ({e})"))?;
    let channel = doc
        .descendants()
        .find(|n| n.has_tag_name("channel"))
        .ok_or("That isn't a podcast feed (it has no channel)")?;
    let child = |n: roxmltree::Node, name: &str| {
        n.children()
            .find(|c| c.tag_name().name() == name && c.is_element())
            .and_then(|c| c.text())
            .map(|t| t.trim().to_owned())
            .unwrap_or_default()
    };
    let itunes = |n: roxmltree::Node, name: &str| {
        n.children()
            .find(|c| {
                c.is_element()
                    && c.tag_name().name() == name
                    && c.tag_name()
                        .namespace()
                        .is_some_and(|ns| ns.contains("itunes"))
            })
            .map(|c| {
                c.text()
                    .map(|t| t.trim().to_owned())
                    .or_else(|| c.attribute("href").map(str::to_owned))
                    .unwrap_or_default()
            })
            .unwrap_or_default()
    };
    let image = {
        let it = itunes(channel, "image");
        if it.is_empty() {
            channel
                .children()
                .find(|c| c.has_tag_name("image"))
                .map(|i| child(i, "url"))
                .unwrap_or_default()
        } else {
            it
        }
    };
    let mut episodes = Vec::new();
    for item in channel.children().filter(|c| c.has_tag_name("item")) {
        let Some(enc) = item.children().find(|c| c.has_tag_name("enclosure")) else {
            continue;
        };
        let url = enc.attribute("url").unwrap_or_default().to_owned();
        if url.is_empty() {
            continue;
        }
        let guid = Some(child(item, "guid"))
            .filter(|g| !g.is_empty())
            .unwrap_or_else(|| url.clone());
        let summary = {
            let s = itunes(item, "summary");
            let s = if s.is_empty() {
                child(item, "description")
            } else {
                s
            };
            plain(&s)
        };
        let published = chrono::DateTime::parse_from_rfc2822(&child(item, "pubDate"))
            .map(|d| d.timestamp())
            .unwrap_or(0);
        episodes.push(Episode {
            guid,
            title: plain(&child(item, "title")),
            published,
            seconds: duration(&itunes(item, "duration")),
            summary,
            url,
            ..Default::default()
        });
    }
    episodes.sort_by_key(|e| std::cmp::Reverse(e.published));
    let author = {
        let a = itunes(channel, "author");
        if a.is_empty() {
            child(channel, "managingEditor")
        } else {
            a
        }
    };
    let description = {
        let d = itunes(channel, "summary");
        plain(&if d.is_empty() {
            child(channel, "description")
        } else {
            d
        })
    };
    let title = plain(&child(channel, "title"));
    if title.is_empty() {
        return Err("That feed has no title: is it a podcast?".into());
    }
    Ok(Show {
        feed: feed.to_owned(),
        title,
        author,
        description,
        image_url: image,
        episodes,
        ..Default::default()
    })
}

/// A fresh copy of `old`'s feed, keeping what we knew: where each episode got to, what
/// was played and downloaded.
pub fn merge(old: &Show, mut new: Show) -> Show {
    for e in &mut new.episodes {
        if let Some(o) = old.episodes.iter().find(|o| o.guid == e.guid) {
            e.position = o.position;
            e.played = o.played;
            e.file = o.file.clone().filter(|f| f.is_file());
        }
    }
    new.image_file = old.image_file.clone().filter(|f| f.is_file());
    new
}

/// A file name for an address: short, stable, safe.
pub fn file_key(addr: &str) -> String {
    let h = addr.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100_0000_01b3)
    });
    format!("{h:016x}")
}

/// Downloads `addr` to `to`, calling `progress(fraction)` as it goes; a partial file is
/// removed. Runs on a background thread.
pub fn download(addr: &str, to: &Path, mut progress: impl FnMut(f32)) -> Result<(), String> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let part = to.with_extension("part");
    let result = (|| -> Result<(), String> {
        if let Some(p) = local(addr) {
            std::fs::copy(&p, &part).map_err(|e| format!("Couldn't copy it: {e}"))?;
            progress(1.0);
            return Ok(());
        }
        let mut resp = agent()
            .get(addr)
            .call()
            .map_err(|e| format!("Couldn't download it: {e}"))?;
        let total = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());
        let mut reader = resp
            .body_mut()
            .with_config()
            .limit(4 * 1024 * 1024 * 1024)
            .reader();
        let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 256 * 1024];
        let mut got = 0u64;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| format!("The download stopped: {e}"))?;
            if n == 0 {
                break;
            }
            std::io::Write::write_all(&mut file, &buf[..n]).map_err(|e| e.to_string())?;
            got += n as u64;
            if let Some(t) = total {
                progress((got as f32 / t as f32).min(1.0));
            }
        }
        Ok(())
    })();
    match result {
        Ok(()) => std::fs::rename(&part, to).map_err(|e| e.to_string()),
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

/// The extension an episode's file gets, from its address.
pub fn extension(url: &str) -> &'static str {
    let path = url.split(['?', '#']).next().unwrap_or(url).to_lowercase();
    for ext in ["m4a", "mp4", "aac", "ogg", "oga", "flac", "wav"] {
        if path.ends_with(&format!(".{ext}")) {
            return match ext {
                "m4a" => "m4a",
                "mp4" => "mp4",
                "aac" => "aac",
                "ogg" => "ogg",
                "oga" => "oga",
                "flac" => "flac",
                _ => "wav",
            };
        }
    }
    "mp3"
}

pub fn load(path: &Path) -> Vec<Show> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, shows: &[Show]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(
        &tmp,
        serde_json::to_string_pretty(shows).map_err(std::io::Error::other)?,
    )?;
    std::fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
<channel>
  <title>Small Batch</title>
  <description>&lt;p&gt;A show about &amp;amp; making software.&lt;/p&gt;</description>
  <itunes:author>Dana &amp; Lee</itunes:author>
  <itunes:image href="https://example.com/art.jpg"/>
  <item>
    <title>Ep. 1: Hello</title>
    <guid>ep-1</guid>
    <pubDate>Tue, 01 Dec 2026 08:00:00 +0000</pubDate>
    <itunes:duration>45:30</itunes:duration>
    <description><![CDATA[<p>The <b>first</b> one.</p>]]></description>
    <enclosure url="https://example.com/1.mp3" length="100" type="audio/mpeg"/>
  </item>
  <item>
    <title>Ep. 2: Again</title>
    <pubDate>Tue, 08 Dec 2026 08:00:00 +0000</pubDate>
    <itunes:duration>3725</itunes:duration>
    <enclosure url="https://example.com/2.m4a?x=1" type="audio/x-m4a"/>
  </item>
  <item><title>No audio</title></item>
</channel>
</rss>"#;

    #[test]
    fn a_feed_is_read() {
        let s = parse("https://example.com/feed", FEED).unwrap();
        assert_eq!(
            (s.title.as_str(), s.author.as_str()),
            ("Small Batch", "Dana & Lee")
        );
        assert_eq!(s.image_url, "https://example.com/art.jpg");
        assert_eq!(s.description, "A show about & making software.");
        assert_eq!(s.episodes.len(), 2);
        // Newest first; a missing guid is the audio's address.
        assert_eq!(s.episodes[0].guid, "https://example.com/2.m4a?x=1");
        assert_eq!(s.episodes[0].seconds, 3725.0);
        assert_eq!(s.episodes[1].seconds, 2730.0);
        assert_eq!(s.episodes[1].summary, "The first one.");
        assert_eq!(extension(&s.episodes[0].url), "m4a");
        assert_eq!(extension(&s.episodes[1].url), "mp3");
        assert!(parse("x", "<html><body>no</body></html>").is_err());
        assert!(parse("x", "not xml").is_err());
    }

    #[test]
    fn a_refresh_keeps_where_you_got_to() {
        let mut old = parse("f", FEED).unwrap();
        old.episodes[1].position = 600.0;
        old.episodes[0].played = true;
        let new = merge(&old, parse("f", FEED).unwrap());
        assert_eq!(new.episodes[1].position, 600.0);
        assert!(new.episodes[0].played);
        assert_eq!(new.new_episodes(), 0);
        assert_eq!(file_key("a"), file_key("a"));
        assert_ne!(file_key("a"), file_key("b"));
    }

    #[test]
    fn local_files_download() {
        let dir = std::env::temp_dir().join(format!("pod-dl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src file.mp3");
        std::fs::write(&src, b"abc").unwrap();
        let mut seen = 0.0;
        download(
            &format!("file://{}", src.display()).replace(' ', "%20"),
            &dir.join("out.mp3"),
            |p| seen = p,
        )
        .unwrap();
        assert_eq!(std::fs::read(dir.join("out.mp3")).unwrap(), b"abc");
        assert_eq!(seen, 1.0);
        assert!(download("/nonexistent/x.mp3", &dir.join("bad.mp3"), |_| {}).is_err());
        assert!(!dir.join("bad.part").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
