# Timers

A **Timer** runs something at an interval: a clock, an auto-save, polling for a change. Drop one from the palette's **Not drawn** section; it appears in the component tray under the canvas.

```slint
{{#include ../elements/Timer.slint}}
```

| Property | Means |
|---|---|
| `interval` | Time between triggers: `500ms`, `1s`, `5min` |
| `running` | Whether it's going (`true`). Bind it to a property to start and stop it |

Its `triggered` event can run `.slint` code, as above, or a Rust handler: double-click it in the tray.

## From Rust

A `slint::Timer` does the same in Rust. It runs as long as it's alive, so keep it in your state, or in `main` for the life of the window:

```rust
{{#include ../../../examples/manual-samples/src/main.rs:timer}}
```

`slint::Timer::single_shot(duration, || …)` runs something once, after a delay.

Timers run on the UI thread, between events, so their handlers can use the window freely; keep them quick, as with any handler.
