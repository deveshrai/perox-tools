# Performance

How fast PeroxIDE is, how it's measured, and what's left to do. Numbers are from a
release build on an Apple-silicon Mac, with the PeroxIDE repository open.

## Measuring

- **View → Show Performance Overlay**: the last frame's time, the slowest in the last
  second, and frames per second, live in the corner.
- **`perf.stats`** (MCP): frames in a window of time, frames per second, frame times
  (mean, p50, p95, max), the slowest frame since a reset, resident memory, **what asked
  for the frames** (egui's repaint causes, by file and line), and where the designer's
  time went (named scopes).
- **`perf.bench`** (MCP): forces 120 frames in a row, so `perf.stats` then says what
  drawing the window as it is costs.

## Budgets

| | Budget |
|---|---|
| Idle (nothing happening) | 0 frames a second |
| A frame while typing, scrolling, dragging | under 16 ms (60 fps) |
| A designer edit | under 100 ms to show |

## Found and fixed (2026-11-29)

| What | Before | After |
|---|---|---|
| **Idle redraws.** The status bar's busy spinner (shown while rust-analyzer indexes, which on a large workspace lasts a long time) asked for a frame every frame; every rust-analyzer message woke the window at once; the designer asked for 10 frames a second in case the form had a spinner. | 151 frames a second, 6 ms each, doing nothing | 0 when idle; 10 a second while something is busy |
| **The designer canvas** asked the Slint interpreter where every element was drawn, on every frame. Now kept until the preview redraws. | 11–34 ms a frame | about 1 ms |
| A whole frame with a form open in the designer | 22–34 ms | about 2 ms |
| A frame in the code editor (2,700-line file) | 1 ms | 1 ms |
| A frame while typing | | 0.2 ms |

## Memory (2026-11-29)

Measured with `footprint` (macOS's own measure of what a process costs), release build.

| What | Before | After |
|---|---|---|
| **Designer edits leaked the form.** The preview shows each build in a Slint window, and a shown window keeps its component alive until it's hidden; nothing hid it, so every edit kept the old form for good. | 14 MB more per edit, even for a one-button form (650 MB after 40 edits) | none (a test checks the old build is gone) |
| **Every open form kept a live preview**: the running form, its picture at screen resolution, and a copy of the picture's pixels kept only for tests. | the six sample forms open: 459 MB | 280 MB: only forms on screen hold one; a hidden one is freed after 5 s and rebuilt (about 50 ms) when shown |
| **rust-analyzer ran whenever a project was open**, designer or not. It costs 140–390 MB on a std-only project, and about 2 GB on one using big libraries (Pop Stencil: tract, Slint, image). | always | only while a Rust file is open and the IDE is in use: stopped 90 s after the last Rust file closes, or after 10 minutes in the background with no agent calling; started again (a few seconds) when needed |

What rust-analyzer needs while you work in Rust is set by the libraries the project
uses, and can't be cut much from outside it. Turning off its up-front indexing
(`cachePriming`) was measured: the memory came back as soon as a Rust file was open,
and the first completion took 9 s instead of 0.3 s, so it stays on.

`perf.stats` reports `memory_mb` (the IDE), `helpers_mb` (rust-analyzer and the other
programs it started, by name), and `forms_open` / `form_previews_live`; the Performance
Overlay shows the IDE's and the helpers' memory. `PEROXIDE_RA_OPTIONS` (JSON) is merged
over the rust-analyzer options, for measuring others.

## Start-up and a new app (2026-11-29)

| | |
|---|---|
| Start to first frame, no project | 80–105 ms (71 MB) |
| Start to first frame, reopening a project with a form | 96–114 ms (113 MB) |
| New App → add a button → wire its handler → write code | 0.1 s each, over MCP |
| The first app's first build and run (debug, Slint compiled from scratch) | 49 s |
| Its tests | 13 s |
| Its first Package App (release build from scratch, then .app and .dmg) | about 60 s |
| Any later new app, sharing the compiled libraries: first build and run | 10–19 s |
| … and its first Package App | 9 s |

`perf.stats` reports `startup_ms`. Builds measured with the Mac awake: with the screen
locked it can pause, and a build then looks many times slower than it is.

## Still to do

- **GPU textures after closing a form** (to check with the screen unlocked): opening and
  closing a form 6 times left about 66 Metal textures each time (the palette's icons
  and the preview), 18 MB a time, though egui had freed them. Measured with the screen
  locked, when frames aren't presented, which may be why they weren't reclaimed.

- **A designer edit still compiles the form on the UI thread**: one frame of 30–50 ms
  (Slint's interpreter can't compile on another thread). Typing in a field now waits for
  a 150 ms pause; setting a changed value on the running preview, instead of
  recompiling, would remove the rest. An edit made over MCP compiles once more, to
  refuse one that would break the form.
- **Scripted scenarios in CI**: idle, typing, scrolling, designer edits, against the
  budgets above, so slowdowns are caught when they're made.
- **Mouse-driven scenarios** (dragging in the designer, resizing panels, scrolling the
  file tree) need the mouse driven from outside; not yet measured.
