# snapshot

```rust
use perox_ui::snapshot;
```

A picture of the running window: for documentation, bug reports, tests, and for agents that want to see what an app looks like.

## From outside the app

Start the app with `PEROX_SNAPSHOT=<file.png>` and the first window saves itself there once it has settled, then the app quits. PeroxIDE's `build.snapshot` command does this, which is how an agent sees your app.

| Variable | Default | Means |
|---|---|---|
| `PEROX_SNAPSHOT` | | Where to save the PNG. Unset: no snapshot |
| `PEROX_SNAPSHOT_DELAY` | `1500` | Milliseconds to wait first, so the window has settled |
| `PEROX_SNAPSHOT_QUIT` | `1` | `0` keeps the app running after the snapshot |

```console
$ PEROX_SNAPSHOT=window.png cargo run
snapshot: window.png
```

Nothing in your code is needed: the generated `connect` calls `snapshot::arm`, which does nothing when the variable isn't set.

## From the app

```rust
pub fn save(window: &slint::Window, path: &Path) -> Result<(), String>
pub fn arm<C: ComponentHandle + 'static>(ui: &C)
```

`save` writes what the window shows now as a PNG, making the folder if needed. `arm` schedules the snapshot described above (once per run); `connect` already calls it.

```rust
{{#include ../../../examples/manual-samples/src/snapshot_samples.rs:save}}
```
