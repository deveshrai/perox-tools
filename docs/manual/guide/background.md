# Slow work in the background

A handler runs on the UI thread, and while it runs the window can't redraw or respond. Anything that takes longer than a moment (scanning a folder, a download, a big file, a calculation) belongs on another thread. `perox_ui::background::run` does that, and reports progress back to the window.

```rust
{{#include ../../../examples/manual-samples/src/background_samples.rs:run}}
```

It takes three pieces:

1. **The work**, which runs on a new thread. It gets a `progress` to report with, and returns its result.
2. **Progress**, which runs on the UI thread each time the work reports: update a progress bar and a status line.
3. **Done**, which runs on the UI thread once, with the result.

The window stays responsive throughout. If it's closed before the work finishes, the progress and done steps are skipped.

## What the work can touch

The work runs on another thread, so it can't use the window or anything that belongs to it. Copy what it needs before it starts (a `String` can go to another thread; the window can't), and return plain data (numbers, strings, a `Table`, your own structs) for **done** to show.

## Showing progress

A [ProgressIndicator](../elements/ProgressIndicator.md) bound to a window property is the usual way:

```slint
import { ProgressIndicator, VerticalBox } from "std-widgets.slint";

export component Example inherits Window {
    in-out property <float> progress;
    in-out property <string> status;
    VerticalBox {
        ProgressIndicator { progress: root.progress; }
        Text { text: root.status; }
    }
}
```

When you can't tell how far along the work is, set `indeterminate: true`, or use a [Spinner](../elements/Spinner.md).

## Stopping work

To let someone stop it, share a flag that the work checks and a Stop button's handler sets. This one also copies the folder's name out of the window before the work starts:

```rust
{{#include ../../../examples/manual-samples/src/background_samples.rs:stop}}
```

The [Folder Report template](../start/templates.md) is a complete example. Full details: [background](../api/background.md).
