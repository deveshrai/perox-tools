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

## Still to do

- **Designer edits recompile the preview on the UI thread**: one frame of about 55 ms per
  edit (Stock Dashboard's form). Typing in an inspector field compiles on every key.
  Wait for a pause (about 150 ms) before compiling, and when only a value changed, set it
  on the running preview instead of recompiling.
- **Memory**: 230–360 MB with forms open, before rust-analyzer. Drop the preview of a
  form that isn't showing; measure what else is held.
- **Start-up**: measure time to the first frame and to a usable editor.
- **Scripted scenarios in CI**: idle, typing, scrolling, designer edits, against the
  budgets above, so slowdowns are caught when they're made.
- **Mouse-driven scenarios** (dragging in the designer, resizing panels, scrolling the
  file tree) need the mouse driven from outside; not yet measured.
