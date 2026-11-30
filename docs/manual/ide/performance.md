# Performance

PeroxIDE opens in about a tenth of a second (80 to 115 ms to the first frame), and draws only when something changes, so an idle window costs nothing.

## The performance overlay

**View › Show Performance Overlay** shows, in a corner:

- how long frames take to draw, and how many there have been;
- the IDE's memory, and its helpers' (rust-analyzer, the debugger, a running build) separately.

## Memory

| Part | Typical | Notes |
|---|---|---|
| PeroxIDE itself | 70 to 120 MB at start | More with forms open in the designer: each form on screen holds a live preview |
| A form in the designer | tens of MB while on screen | Let go 5 seconds after its tab is hidden, and built again (about 50 ms) when it's shown |
| rust-analyzer | 140 to 390 MB for a small project; about 2 GB for one with big libraries | It starts when a Rust file is opened, and stops 90 seconds after the last one closes, or after 10 minutes in the background |

rust-analyzer is usually most of the memory while you code. It needs it to know every type in your project and its libraries; closing the Rust files (designing only) frees it.

## Builds

The first build of a new app compiles Slint and the other libraries once. Apps made with **File › New App** share those compiled libraries, so after the first app, a new one builds in seconds, and later builds of any app take a second or two.

If builds are slow, check that the app isn't building in release mode by accident, and that antivirus software isn't scanning the build folder (Windows Defender is the usual cause on Windows).
