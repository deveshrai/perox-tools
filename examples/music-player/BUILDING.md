# Building the Podcast & Music Player with PeroxIDE

How this sample was made: by an AI agent (Claude Code) driving PeroxIDE over its MCP server with the designer's own commands. The brief: a production-ready music and podcast player that is modern, dark and responsive, with every form made in the designer.

The UI is described in [`tests/sample-builder/player_parts.py`](../../tests/sample-builder/player_parts.py) and [`player_main.py`](../../tests/sample-builder/player_main.py), which only call designer commands (through [`builder.py`](../../tests/sample-builder/builder.py)). Against a fresh PeroxIDE they rebuild `ui/` in about 30 seconds: 8 parts, and 155 elements in the window.

## What PeroxIDE was missing, and got

- **Sound.** PeroxIDE apps couldn't play audio. `perox_ui::audio` (the `audio` feature) now can: a `Player` (open, play, pause, seek, skip, position, length, volume, finished) and `tags()` (title, artist, album, track, year, length, cover). It's built on rodio and symphonia and works on Windows, macOS, Linux and Android. Its tests include one that plays a file silently on a real output and checks pause, seek and the end. It has a page in the manual, as do `pdf` and `system`, which lacked one.
- **WAV tags.** RIFF INFO values end in a NUL byte, which the decoder keeps. `tags()` trims it.
- **Dark apps.** AdaptiveNav painted its content area and dividers in the style's light colours. It has `content-background` and `divider-color` now. The window sets `Palette.color-scheme = ColorScheme.dark` in its `init` so the standard widgets are dark too.

```
designer.set_property { widget: "nav", name: "content-background", value: "#0e0f13" }
designer.set_handler  { widget: "#", event: "init", code: "Palette.color-scheme = ColorScheme.dark;" }
```

## Layout notes

- The SeekBar part is a rail, a fill, a knob and a TouchArea. While a drag is in progress it shows the drag's place. It reports the new place once, on release, so the player seeks once.
- The Now Playing overlay sizes its cover from the window. Its layout has a fixed `x`, `y`, `width` and `height`, so it doesn't feed back into the window's size: Slint warned of that loop, which "may panic at runtime".
- In the mini player, the title takes the free width on a phone and a fixed 240 px on a desktop: two `if` blocks, as a width can't be "stretch" at one size and fixed at another.

## The code

```
file.write { path: "src/library.rs", … }    // the folder, tags, albums (tests)
file.write { path: "src/podcasts.rs", … }   // feeds, downloads (tests)
file.write { path: "src/sample.rs", … }     // generated music and a sample podcast (tests)
file.write { path: "src/main.rs", … }       // MainWindowHandlers: 29 methods
build.test {}                               // 6 passed
build.snapshot { args: ["--now"] }
```

Scanning, feed fetches and downloads run on threads and report back through a channel. A 250 ms `Timer` in the window drains it, moves the progress bar and starts the next track.
