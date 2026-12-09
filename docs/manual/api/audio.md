# audio

```rust
use perox_ui::audio;
```

Playing music and podcasts, and reading what audio files say about themselves: title, artist, album, track number, year, length and cover picture. MP3, AAC and M4A, FLAC, Ogg Vorbis and WAV, on every platform.

Needs the `audio` feature: `perox-ui = { version = "0.8", features = ["audio"] }`. It uses rodio (cpal for the sound output, symphonia for decoding).

## Playing

| Item | What it does |
|---|---|
| `Player::new() -> Player` | A player with nothing loaded. The sound output opens with the first file, so this never fails |
| `open(&mut self, path) -> io::Result<()>` | Loads a file, paused at its start. A file that can't be decoded gives an error and leaves what was loaded |
| `play`, `pause`, `toggle`, `stop` | Start, pause, either, unload |
| `is_playing() -> bool`, `finished() -> bool` | Playing now; played to its end |
| `seek(Duration)`, `skip(seconds: i64)` | Move to a place, or by seconds (back when negative). After the end, a seek loads the file again |
| `position() -> Duration`, `duration() -> Option<Duration>` | Where it is, and how long the file is |
| `set_volume(f32)`, `volume() -> f32` | 0.0 is silent, 1.0 as recorded |

Keep the `Player` in your app's state: dropping it stops the sound. Decoding runs on the audio thread, so the window stays responsive. Poll from a Slint `Timer` to move a progress bar and go on to the next track:

```rust
fn tick(&mut self, ui: &MainWindow) {
    if self.player.finished() && self.was_playing {
        self.next(ui);
    }
    let pos = self.player.position().as_secs_f32();
    let len = self.player.duration().map_or(0.0, |d| d.as_secs_f32());
    ui.set_progress(if len > 0.0 { pos / len } else { 0.0 });
    ui.set_time(perox_ui::audio::clock(self.player.position()).into());   // "1:07"
}
```

## Tags

```rust
pub fn tags(path: &Path) -> io::Result<Tags>
```

`Tags` has `title`, `artist`, `album`, `album_artist`, `genre`, `year`, `track`, `disc`, `duration` and `cover` (the picture's bytes and media type). `cover_image()` gives the cover as a Slint `Image`, made smaller when it's large. Tags come from ID3, MP4 atoms, Vorbis comments, FLAC and WAV INFO chunks. A file without a title gets its file name.

`EXTENSIONS` lists the file types it plays, by extension: `mp3`, `m4a`, `m4b`, `aac`, `mp4`, `flac`, `ogg`, `oga` and `wav` (for an Open dialog's filter: `&[("Audio", EXTENSIONS)]`). `is_audio(path)` says whether a file has an extension this module plays, and `clock(duration)` writes `3:07` or `1:02:45`.

The Music Player sample builds a whole player on this: albums from a folder, podcasts, a queue.
