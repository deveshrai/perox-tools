# Podcast & Music Player

A PeroxIDE showcase sample: a music and podcast player, dark and responsive. Your music folder becomes albums and songs with their cover art. You follow podcasts by their feed, download episodes to play offline, and each one resumes where you stopped.

![An album](docs/album-1.png)

- **Music from a folder**, and the folders inside it: MP3, M4A, FLAC, Ogg and WAV. Tags give titles, artists, albums and track order. Covers come from inside the files or from a `cover.jpg` beside them. Tags are cached, so a large library opens quickly, and reading happens in the background.
- **Albums** as a grid of covers, each with its songs; **Songs** as one list you can search by title, artist or album.
- **Podcasts**: paste a feed address to follow a show. Episodes list newest first, with their notes. Download one to hear it offline, or press play and it downloads first. It remembers how far you got, marks episodes played when they end, and shows how many are left to hear. Refresh looks for new episodes.
- **Playing**: a mini player under every page, and Now Playing with a big cover and the queue. Shuffle, repeat (the list or one song), previous and next for music; back 15 s and forward 30 s for podcasts. Drag the bar to seek. Volume, and a sleep timer: 15, 30 or 60 minutes, or the end of this one.
- **Picks up where you left off**: the queue, the song and the place in it come back when the app opens again.
- **On a phone**: one column of albums, the mini player above the tab bar, and Now Playing full screen.

| | |
|---|---|
| ![Now playing](docs/now.png) | ![A podcast](docs/show-1.png) |
| ![Songs](docs/songs.png) | ![Podcasts](docs/podcasts.png) |

On a phone:

| | | |
|---|---|---|
| ![Albums](docs/phone-albums.png) | ![Now playing](docs/phone-now.png) | ![A podcast](docs/phone-show.png) |

## Run it

```sh
cargo run -p music-player                    # from the PeroxIDE repository
cargo run -p music-player -- --page songs    # open on a page: albums, songs, podcasts, settings
cargo run -p music-player -- --album 1       # an album; --show 1 a podcast; --now Now Playing
cargo test -p music-player
```

Or open it in PeroxIDE (*File › Open Sample…*) and press Run. On its first run it makes its own sample content, so it can be shared freely: three short albums of generated music (tagged WAV files with covers) and a sample podcast whose feed and episodes are files. Choose your own music folder in Settings, and paste any podcast's feed address to follow it.

## How it's made

Every window and part was made in PeroxIDE's form designer, driven over MCP by an AI agent (Claude Code). Nothing in `ui/` was typed by hand. [BUILDING.md](BUILDING.md) is the record.

- `ui/main_window.slint`: the navigation (AdaptiveNav), four pages, an album and a show over their pages, the mini player, Now Playing, the toast.
- `ui/parts/`: Cover, AlbumTile, TrackRow, EpisodeRow, SeekBar, RoundButton, Chip, ActionButton, AdaptiveNav.
- `src/library.rs`: the folder, its tags (cached) and its albums (tested).
- `src/podcasts.rs`: feeds, what you've heard, downloads (tested).
- `src/sample.rs`: the sample music and podcast (tested).
- `src/main.rs`: the window's handlers, the queue and the background work.
- Playing and tags come from `perox_ui::audio`, added to PeroxIDE for this sample.
