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

## open

```rust
pub fn open(target: impl AsRef<OsStr>) -> Result<(), String>
```

Opens a file in the app the system has for its kind (a PDF in the PDF viewer, a `.csv` in the spreadsheet), or a URL in the person's browser (`https:`) or mail program (`mailto:person@example.com?subject=Invoice`). It takes a path, a `&str` or a `String`. It returns as soon as the other app has been asked; it doesn't wait for it.

```rust
fn help_clicked(&mut self, ui: &MainWindow) {
    if let Err(e) = perox_ui::system::open("https://example.com/help") {
        perox_ui::msgbox::error(ui, "Couldn't open the help", &e);
    }
}
```

## reveal

```rust
pub fn reveal(path: &Path) -> Result<(), String>
```

Shows a file in the system's file manager: Finder and Explorer open its folder with the file selected; on Linux the folder opens (file managers there can't be asked to select one). Useful after saving or exporting: "Saved. Show in folder".

## print

```rust
pub fn print(path: &Path) -> Result<(), String>
```

Prints a document (a PDF, a picture). Where the system has a print dialog, the person picks the printer and copies there:

| | |
|---|---|
| macOS | Preview opens with its print dialog |
| Windows | The app registered to print that kind of file does it (for a PDF, usually Edge, which shows its print dialog) |
| Linux | Sent straight to the default printer with `lp` |

Print a PDF you made with [`pdf`](pdf.md): save it to a temporary file, then `print` it.

## Errors

The functions return a sentence for the person, in English: `"{path} isn't there"` when `print` is given a file that doesn't exist, the system's reason when the helper (`open`, `explorer`, `xdg-open`, `lp`) couldn't be started, and on Android `"… isn't available on Android yet"`. Show it in a message box or a toast as it is.

## Threads

They start another program and return; they don't wait for it, so they're quick enough to call from a handler on the UI thread.
