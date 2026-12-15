# system

```rust
use perox_ui::system;
```

Handing things to the system: a file opened in the app the person uses for it, a web page or `mailto:` link opened in their browser or mail app, a file shared with another app, a file shown in its folder, a document printed.

```rust
pub fn open(target: impl AsRef<OsStr>) -> Result<(), String>
pub fn share(target: impl AsRef<OsStr>, title: &str) -> Result<(), String>
pub fn reveal(path: &Path) -> Result<(), String>
pub fn print(path: &Path) -> Result<(), String>
```

```rust
perox_ui::system::open("https://example.com")?;
perox_ui::system::open(&pdf_path)?;     // in the PDF viewer
perox_ui::system::share(&pdf_path, "Send the invoice")?; // Android's share sheet
perox_ui::system::reveal(&pdf_path)?;   // its folder, with it selected
perox_ui::system::print(&pdf_path)?;    // the system's print dialog
```

| System | open | share | reveal | print |
|---|---|---|---|---|
| Windows | The file's app (ShellExecute) | As `reveal` | Explorer, with the file selected | The app's print verb |
| macOS | `open` | As `reveal` | Finder, with the file selected | Preview's print dialog |
| Linux | `xdg-open` | As `reveal` | The folder | `lp` |
| Android | The file's app, through Android's chooser | Android's share sheet | The Downloads list | Not yet: an error says so |

On Android, `open` and `share` take a file in the app's own folders (where it keeps its data), a `content://` URI that [`files::save_to_downloads`](files.md#save_to_downloads) returned, or a link. Other apps can't read the app's folders, so the file is handed over through the app's own read-only provider, which the packager adds to every APK.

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

## share

```rust
pub fn share(target: impl AsRef<OsStr>, title: &str) -> Result<(), String>
```

Offers a file to other apps. On Android this is the share sheet, with `title` over it: the person sends it by mail or in a chat, or saves it to a cloud drive. A desktop has no share sheet, so it shows the file in its folder, as `reveal` does, and `title` isn't used.

```rust
let saved = perox_ui::files::save_to_downloads("invoice-42.pdf", &bytes)?;
perox_ui::system::share(&saved, "Send the invoice")?;
```

## reveal

```rust
pub fn reveal(path: &Path) -> Result<(), String>
```

Shows a file in the system's file manager: Finder and Explorer open its folder with the file selected; on Linux the folder opens (file managers there can't be asked to select one). Android has no folder view that selects a file, so it shows the Downloads list, where [`files::save_to_downloads`](files.md#save_to_downloads) puts files. Useful after saving or exporting: "Saved. Show in folder".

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

The functions return a sentence for the person, in English: `"{path} isn't there"` when `print` is given a file that doesn't exist, the system's reason when the helper (`open`, `explorer`, `xdg-open`, `lp`) couldn't be started, on Android the reason Android gave (no app can open that kind of file, say), and `"printing isn't available on Android yet"` from `print` there. Show it in a message box or a toast as it is.

## Threads

They start another program and return; they don't wait for it, so they're quick enough to call from a handler on the UI thread.
