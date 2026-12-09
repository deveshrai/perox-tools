# files

```rust
use perox_ui::files;
```

The system's own Open, Save and folder dialogs, shown over a window. Each returns the path chosen, or `None` if the person cancelled.

## Filters

```rust
pub type Filters<'a> = [(&'a str, &'a [&'a str])];
```

`Filters` is the file types to offer: a name and its extensions, without dots. Pass `&[]` for any file.

```rust
let types = [("Images", &["png", "jpg", "jpeg"][..]), ("All files", &["*"][..])];
```

## open

```rust
pub fn open(parent: &impl ComponentHandle, title: &str, filters: &Filters) -> Option<PathBuf>
```

Asks for a file to open.

```rust
{{#include ../../../examples/manual-samples/src/files_samples.rs:open}}
```

## save

```rust
pub fn save(parent: &impl ComponentHandle, title: &str, name: &str, filters: &Filters) -> Option<PathBuf>
```

Asks where to save, suggesting the file name `name`. The system asks before replacing a file that exists, so you don't have to.

```rust
{{#include ../../../examples/manual-samples/src/files_samples.rs:save}}
```

## folder

```rust
pub fn folder(parent: &impl ComponentHandle, title: &str) -> Option<PathBuf>
```

Asks for a folder.

```rust
{{#include ../../../examples/manual-samples/src/files_samples.rs:folder}}
```

The [Document Editor template](../start/templates.md) uses `open` and `save` with an unsaved-changes question; start there for an app that edits files.
