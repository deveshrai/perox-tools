# system

```rust
use perox_ui::system;
```

Handing things to the system: a file opened in the app the person uses for it, a web page or `mailto:` link opened in their browser or mail app, a file shown in its folder, a document printed.

```rust
pub fn open(target: impl AsRef<OsStr>) -> Result<(), String>
pub fn reveal(path: &Path) -> Result<(), String>
pub fn print(path: &Path) -> Result<(), String>
```

```rust
perox_ui::system::open("https://example.com")?;
perox_ui::system::open(&pdf_path)?;     // in the PDF viewer
perox_ui::system::reveal(&pdf_path)?;   // its folder, with it selected
perox_ui::system::print(&pdf_path)?;    // the system's print dialog
```

| System | open | reveal | print |
|---|---|---|---|
| Windows | The file's app (ShellExecute) | Explorer, with the file selected | The app's print verb |
| macOS | `open` | Finder, with the file selected | Preview's print dialog |
| Linux | `xdg-open` | The folder | `lp` |
| Android | Not yet: an error says so | Not yet | Not yet |
