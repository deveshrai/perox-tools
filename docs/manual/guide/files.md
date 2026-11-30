# Opening and saving files

`perox_ui::files` shows the system's own Open, Save and folder dialogs. Each returns a `PathBuf`, or `None` if the person cancelled; reading and writing are then ordinary Rust (`std::fs`).

## Open

```rust
{{#include ../../../examples/manual-samples/src/files_samples.rs:open}}
```

The list of types is pairs of a name and its extensions, without dots. The first is chosen at the start.

## Save

```rust
{{#include ../../../examples/manual-samples/src/files_samples.rs:save}}
```

The third argument is the name to suggest. The system asks before replacing an existing file.

## Choose a folder

```rust
{{#include ../../../examples/manual-samples/src/files_samples.rs:folder}}
```

## Save, and Save As

An app that edits documents keeps the path of the open one, so **Save** writes there and only **Save As** asks:

```rust
{{#include ../../../examples/manual-samples/src/document_samples.rs:save}}
```

The [Document Editor template](../start/templates.md) has New, Open, Save and Save As, with the unsaved-changes question, ready to build on.

## Big files

Reading a big file can take a moment. Do it with [`background::run`](background.md) so the window keeps responding, and show the result when it's done.

Full details: [files](../api/files.md).
