# background

```rust
use perox_ui::background;
```

Work that takes a while (scanning a folder, a download, a big file) on another thread, so the window keeps responding, with progress shown as it goes.

## run

```rust
pub fn run<C, T>(
    ui: &C,
    work: impl FnOnce(&Progress) -> T + Send + 'static,
    progress: impl Fn(&C, f32, &str) + Send + Sync + Clone + 'static,
    done: impl FnOnce(&C, T) + Send + 'static,
)
where
    C: ComponentHandle + 'static,
    T: Send + 'static,
```

| Argument | Runs on | Does |
|---|---|---|
| `ui` | | The window to report to |
| `work` | a new thread | The work. It gets a `&Progress` to report with, and returns the result |
| `progress` | the UI thread | Called with the window, the fraction done (0 to 1) and a note, each time `work` reports |
| `done` | the UI thread | Called once with the window and what `work` returned |

`run` returns at once. If the window has closed by the time the work reports or finishes, the callbacks are skipped.

```rust
{{#include ../../../examples/manual-samples/src/background_samples.rs:run}}
```

`work` runs off the UI thread, so it can't touch the window. Give it what it needs before it starts (copy the text out of a field, say), and return what the window should show.

## Progress

```rust
impl Progress {
    pub fn report(&self, fraction: f32, note: &str);
    pub fn silent() -> Progress;
}
```

`Progress::silent()` is progress that goes nowhere: for calling the same work function directly, in a test or a command-line tool, without a window.

`report` sends how far the work has got (clamped to 0–1) and what it's doing. Reports are cheap, but each one redraws the window, so a few per second is plenty.

The [Folder Report template](../start/templates.md) is a complete app built on `run`, with a progress bar.
