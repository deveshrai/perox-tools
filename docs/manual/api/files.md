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

## save_to_downloads

```rust
pub fn save_to_downloads(name: &str, bytes: &[u8]) -> Result<String, String>
```

Saves `bytes` as a new file called `name` in the person's Downloads folder, without asking where: the place people look for something an app made (a PDF, an export). It returns where the file went, to pass to [`system::open`](system.md#open), [`system::share`](system.md#share) or [`system::reveal`](system.md#reveal).

| System | Where | Returns |
|---|---|---|
| Windows, macOS | `Downloads` in the person's home folder | The path |
| Linux | The desktop's Downloads folder (`XDG_DOWNLOAD_DIR`), else `~/Downloads` | The path |
| Android | Downloads, through Android's MediaStore: no permission needed, and it shows in Files › Downloads | A `content://` URI |

A file of that name already there isn't replaced: the new one is numbered, `report (2).pdf`.

```rust
fn export_clicked(&mut self, ui: &MainWindow) {
    let bytes = self.make_pdf();
    match perox_ui::files::save_to_downloads("report.pdf", &bytes) {
        Ok(saved) => { let _ = perox_ui::system::open(&saved); }
        Err(e) => perox_ui::msgbox::error(ui, "Couldn't save the report", &e),
    }
}
```

