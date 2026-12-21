//! Playing audio files, and reading their tags (the `audio` feature).
//!
//! ```no_run
//! # fn main() -> std::io::Result<()> {
//! let mut player = perox_ui::audio::Player::new();
//! player.open(std::path::Path::new("song.mp3"))?;
//! player.play();
//! let tags = perox_ui::audio::tags(std::path::Path::new("song.mp3"))?;
//! println!("{} by {}", tags.title, tags.artist);
//! # Ok(())
//! # }
//! ```
//!
//! MP3, AAC and M4A, FLAC, Ogg Vorbis and WAV play on every platform; decoding happens
//! on the audio thread, so the window stays responsive. Keep the `Player` in your app's
//! state: dropping it stops the sound. Poll `position()` and `finished()` from a Slint
//! `Timer` to move a progress bar and go on to the next track.

use std::fs::File;
use std::io::{BufReader, Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rodio::Source;

/// The file types this module can play, by extension.
pub const EXTENSIONS: &[&str] = &[
    "mp3", "m4a", "m4b", "aac", "mp4", "flac", "ogg", "oga", "wav",
];

/// Whether `path` has an extension this module plays.
pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

fn other(e: impl std::fmt::Display) -> Error {
    Error::other(e.to_string())
}

/// Plays one file at a time.
#[derive(Default)]
pub struct Player {
    // The output opens with the first file, so making a Player never fails.
    output: Option<rodio::MixerDeviceSink>,
    player: Option<rodio::Player>,
    path: Option<PathBuf>,
    duration: Option<Duration>,
    volume: f32,
    playing: bool,
}

impl std::fmt::Debug for Player {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Player")
            .field("path", &self.path)
            .field("playing", &self.is_playing())
            .field("position", &self.position())
            .field("duration", &self.duration)
            .finish()
    }
}

impl Player {
    pub fn new() -> Player {
        Player {
            volume: 1.0,
            ..Default::default()
        }
    }

    fn decoder(path: &Path) -> std::io::Result<rodio::Decoder<BufReader<File>>> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        let mut b = rodio::Decoder::builder()
            .with_data(BufReader::new(file))
            .with_byte_len(len)
            .with_seekable(true);
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            b = b.with_hint(&ext.to_lowercase());
        }
        b.build()
            .map_err(|e| Error::new(ErrorKind::InvalidData, e.to_string()))
    }

    /// Loads `path`, paused at its start (`play()` starts it). The file is checked first:
    /// a file that can't be decoded gives an error and leaves what was loaded.
    pub fn open(&mut self, path: &Path) -> std::io::Result<()> {
        let source = Self::decoder(path)?;
        if self.output.is_none() {
            let mut out = rodio::DeviceSinkBuilder::open_default_sink().map_err(other)?;
            out.log_on_drop(false);
            self.output = Some(out);
        }
        let Some(out) = &self.output else {
            unreachable!()
        };
        if let Some(p) = self.player.take() {
            p.stop();
        }
        let duration = source
            .total_duration()
            .or_else(|| tags(path).ok().and_then(|t| t.duration));
        let player = rodio::Player::connect_new(out.mixer());
        player.pause();
        player.set_volume(self.volume);
        player.append(source);
        self.player = Some(player);
        self.path = Some(path.to_owned());
        self.duration = duration;
        self.playing = false;
        Ok(())
    }

    /// The file that's loaded.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn play(&mut self) {
        if let Some(p) = &self.player {
            p.play();
            self.playing = true;
        }
    }

    pub fn pause(&mut self) {
        if let Some(p) = &self.player {
            p.pause();
        }
        self.playing = false;
    }

    /// Plays if paused, pauses if playing.
    pub fn toggle(&mut self) {
        if self.is_playing() {
            self.pause()
        } else {
            self.play()
        }
    }

    /// Playing (not paused, not finished).
    pub fn is_playing(&self) -> bool {
        self.playing && !self.finished()
    }

    /// The loaded file has played to its end.
    pub fn finished(&self) -> bool {
        self.player.as_ref().is_some_and(|p| p.empty())
    }

    /// Unloads the file.
    pub fn stop(&mut self) {
        if let Some(p) = self.player.take() {
            p.stop();
        }
        self.path = None;
        self.duration = None;
        self.playing = false;
    }

    /// Moves to `to` (clamped to the length). If the file has already ended, it's loaded
    /// again first.
    pub fn seek(&mut self, to: Duration) -> std::io::Result<()> {
        let to = match self.duration {
            Some(d) => to.min(d.saturating_sub(Duration::from_millis(200))),
            None => to,
        };
        if self.finished()
            && let Some(path) = self.path.clone()
        {
            let was = self.playing;
            self.open(&path)?;
            if was {
                self.play();
            }
        }
        match &self.player {
            Some(p) => p.try_seek(to).map_err(other),
            None => Ok(()),
        }
    }

    /// Moves by `seconds` (back when negative).
    pub fn skip(&mut self, seconds: i64) -> std::io::Result<()> {
        let now = self.position().as_secs_f64();
        self.seek(Duration::from_secs_f64((now + seconds as f64).max(0.0)))
    }

    /// Where it is in the file.
    pub fn position(&self) -> Duration {
        match (&self.player, self.duration) {
            (Some(p), Some(d)) if p.empty() => d,
            (Some(p), _) => p.get_pos(),
            _ => Duration::ZERO,
        }
    }

    /// The file's length, if it's known.
    pub fn duration(&self) -> Option<Duration> {
        self.duration
    }

    /// 0.0 (silent) to 1.0 (as recorded); more than 1.0 amplifies.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.max(0.0);
        if let Some(p) = &self.player {
            p.set_volume(self.volume);
        }
    }

    pub fn volume(&self) -> f32 {
        self.volume
    }
}

/// What a file says about itself.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tags {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub genre: String,
    pub year: Option<i32>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub duration: Option<Duration>,
    /// The cover picture's bytes (a JPEG or PNG), and its media type.
    pub cover: Option<(Vec<u8>, String)>,
}

impl Tags {
    /// The cover as an image for Slint, if there is one and it decodes.
    pub fn cover_image(&self) -> Option<slint::Image> {
        let (bytes, _) = self.cover.as_ref()?;
        let img = image::load_from_memory(bytes).ok()?;
        // Big covers are made smaller: a list doesn't need 3000 px.
        let img = if img.width() > 600 || img.height() > 600 {
            img.thumbnail(600, 600)
        } else {
            img
        };
        let rgba = img.to_rgba8();
        let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
            rgba.as_raw(),
            rgba.width(),
            rgba.height(),
        );
        Some(slint::Image::from_rgba8(buffer))
    }
}

/// A number from `3`, `3/12`, `2024-05-01`.
fn leading_number<T: std::str::FromStr>(s: &str) -> Option<T> {
    let digits: String = s
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn apply(t: &mut Tags, rev: &symphonia::core::meta::MetadataRevision) {
    use symphonia::core::meta::{StandardTagKey as K, StandardVisualKey};
    for tag in rev.tags() {
        let v = tag.value.to_string();
        // RIFF INFO values end in a NUL, which the decoder keeps.
        let v = v.trim_matches(|c: char| c.is_whitespace() || c == '\0');
        if v.is_empty() {
            continue;
        }
        let set = |field: &mut String| {
            if field.is_empty() {
                *field = v.to_owned();
            }
        };
        match tag.std_key {
            Some(K::TrackTitle) => set(&mut t.title),
            Some(K::Artist) => set(&mut t.artist),
            Some(K::Album) => set(&mut t.album),
            Some(K::AlbumArtist) => set(&mut t.album_artist),
            Some(K::Genre) => set(&mut t.genre),
            Some(K::Date) | Some(K::ReleaseDate) | Some(K::OriginalDate) => {
                t.year = t.year.or_else(|| leading_number(v));
            }
            Some(K::TrackNumber) => t.track = t.track.or_else(|| leading_number(v)),
            Some(K::DiscNumber) => t.disc = t.disc.or_else(|| leading_number(v)),
            _ => {}
        }
    }
    let front = rev
        .visuals()
        .iter()
        .find(|v| v.usage == Some(StandardVisualKey::FrontCover))
        .or_else(|| rev.visuals().first());
    if t.cover.is_none()
        && let Some(v) = front
    {
        t.cover = Some((v.data.to_vec(), v.media_type.clone()));
    }
}

/// Reads a file's tags (ID3, MP4, Vorbis comments, FLAC) and its length. Missing tags are
/// empty; `title` falls back to the file name.
pub fn tags(path: &Path) -> std::io::Result<Tags> {
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let file = File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let mut probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| Error::new(ErrorKind::InvalidData, e.to_string()))?;
    let mut t = Tags::default();
    // Container metadata first (MP4, FLAC, Ogg), then what came before it (ID3).
    if let Some(rev) = probed.format.metadata().current() {
        apply(&mut t, rev);
    }
    if let Some(mut m) = probed.metadata.get()
        && let Some(rev) = m.skip_to_latest()
    {
        apply(&mut t, rev);
    }
    if let Some(track) = probed.format.default_track() {
        let p = &track.codec_params;
        if let (Some(n), Some(tb)) = (p.n_frames, p.time_base) {
            let time = tb.calc_time(n);
            t.duration = Some(Duration::from_secs_f64(time.seconds as f64 + time.frac));
        } else if let (Some(n), Some(rate)) = (p.n_frames, p.sample_rate) {
            t.duration = Some(Duration::from_secs_f64(n as f64 / rate as f64));
        }
    }
    if t.title.is_empty() {
        t.title = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
    }
    Ok(t)
}

/// `3:07`, `1:02:45`.
pub fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A WAV file of `seconds` of quiet tone.
    fn wav(path: &Path, seconds: u32) {
        wav_tagged(path, seconds, None);
    }

    /// The same, with a RIFF INFO title (NUL-terminated, as the format has it).
    fn wav_tagged(path: &Path, seconds: u32, title: Option<&str>) {
        let mut info = Vec::new();
        if let Some(t) = title {
            let mut v = t.as_bytes().to_vec();
            v.push(0);
            info.extend_from_slice(b"INFO");
            info.extend_from_slice(b"INAM");
            info.extend_from_slice(&(v.len() as u32).to_le_bytes());
            if v.len() % 2 == 1 {
                v.push(0);
            }
            info.extend_from_slice(&v);
        }
        let rate = 8000u32;
        let n = rate * seconds;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(
            &(36 + n * 2
                + if info.is_empty() {
                    0
                } else {
                    8 + info.len() as u32
                })
            .to_le_bytes(),
        );
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * 2).to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        if !info.is_empty() {
            b.extend_from_slice(b"LIST");
            b.extend_from_slice(&(info.len() as u32).to_le_bytes());
            b.extend_from_slice(&info);
        }
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(n * 2).to_le_bytes());
        for i in 0..n {
            let v = ((i as f32 * 0.05).sin() * 100.0) as i16;
            b.extend_from_slice(&v.to_le_bytes());
        }
        std::fs::write(path, b).unwrap();
    }

    #[test]
    fn tags_and_length_of_a_file() {
        let p = std::env::temp_dir().join(format!("perox-audio-{}.wav", std::process::id()));
        wav(&p, 3);
        let t = tags(&p).unwrap();
        assert_eq!(t.duration.map(|d| d.as_secs()), Some(3));
        assert!(t.title.starts_with("perox-audio-"));
        assert!(is_audio(&p) && !is_audio(Path::new("a.txt")));
        assert!(tags(Path::new("/nonexistent.mp3")).is_err());
        wav_tagged(&p, 1, Some("Night Song"));
        assert_eq!(tags(&p).unwrap().title, "Night Song");
        std::fs::write(&p, b"not audio").unwrap();
        assert!(tags(&p).is_err());
        let _ = std::fs::remove_file(&p);
        assert_eq!(clock(Duration::from_secs(187)), "3:07");
        assert_eq!(clock(Duration::from_secs(3765)), "1:02:45");
        assert_eq!(leading_number::<u32>("3/12"), Some(3));
        assert_eq!(leading_number::<i32>("2024-05-01"), Some(2024));
    }

    /// Needs a sound output; silent (volume 0). `cargo test -p perox-ui --features audio
    /// -- --ignored playback`.
    #[test]
    #[ignore]
    fn playback() {
        let p = std::env::temp_dir().join(format!("perox-play-{}.wav", std::process::id()));
        wav(&p, 2);
        let mut player = Player::new();
        player.set_volume(0.0);
        player.open(&p).unwrap();
        assert!(!player.is_playing());
        assert_eq!(player.duration().map(|d| d.as_secs()), Some(2));
        player.play();
        std::thread::sleep(Duration::from_millis(600));
        let at = player.position();
        assert!(at > Duration::from_millis(300), "{at:?}");
        player.pause();
        std::thread::sleep(Duration::from_millis(300));
        assert!(player.position() - at < Duration::from_millis(100));
        player.seek(Duration::from_millis(1700)).unwrap();
        player.play();
        std::thread::sleep(Duration::from_millis(800));
        assert!(player.finished() && !player.is_playing());
        // Seeking after the end loads the file again.
        player.seek(Duration::ZERO).unwrap();
        assert!(!player.finished());
        let _ = std::fs::remove_file(&p);
    }
}
