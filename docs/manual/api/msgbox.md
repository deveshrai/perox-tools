# msgbox

```rust
use perox_ui::msgbox;
```

The operating system's own message box: an alert sheet on macOS, a task dialog on Windows, a GTK dialog on Linux, an AlertDialog on Android. It is truly modal and blocks until it's answered, so the answer is on the next line.

On Android the buttons follow Android's order: the answer that goes ahead (OK, Yes, Save) on the right, Cancel beside it, and with three buttons the middle answer (No, Don't Save) on the left. Back answers Cancel (No for Yes/No, OK when it's the only button), and so does the app leaving the screen while the box is open.

## The one-line functions

| Function | Buttons | Returns |
|---|---|---|
| `info(parent, title, text)` | OK | nothing |
| `warning(parent, title, text)` | OK | nothing |
| `error(parent, title, text)` | OK | nothing |
| `confirm(parent, title, text)` | OK, Cancel | `true` for OK |
| `ask(parent, title, text)` | Yes, No | `true` for Yes |
| `ask_cancel(parent, title, text)` | Yes, No, Cancel | `Some(true)` Yes, `Some(false)` No, `None` Cancel |

`parent` is any window (`&MainWindow`, anything that implements `slint::ComponentHandle`); the box appears over it. `title` and `text` are `&str`.

```rust
{{#include ../../../examples/manual-samples/src/msgbox_samples.rs:one_liners}}
```

### confirm

```rust
pub fn confirm(parent: &impl ComponentHandle, title: &str, text: &str) -> bool
```

A warning with OK and Cancel. Use it before something that can't be undone.

```rust
{{#include ../../../examples/manual-samples/src/msgbox_samples.rs:confirm}}
```

### ask_cancel

```rust
pub fn ask_cancel(parent: &impl ComponentHandle, title: &str, text: &str) -> Option<bool>
```

Yes, No and Cancel: the question to ask before closing a document with unsaved changes.

```rust
{{#include ../../../examples/manual-samples/src/msgbox_samples.rs:ask_cancel}}
```

## MessageBox, for your own buttons

```rust
pub struct MessageBox {
    pub title: String,
    pub text: String,
    pub level: Level,
    pub buttons: Buttons,
}
```

| Method | Does |
|---|---|
| `MessageBox::new(title, text)` | A box with an OK button, at the information level |
| `.level(Level)` | `Level::Info`, `Level::Warning` or `Level::Error`: sets the icon |
| `.buttons(Buttons)` | `Ok`, `OkCancel`, `YesNo`, `YesNoCancel`, or `Custom(vec![…])` with one to three labels |
| `.show(Option<&slint::Window>) -> Answer` | Shows it, over the window if given, and waits |

`Answer` is `Ok`, `Cancel`, `Yes`, `No`, or `Custom(label)` for a custom button.

```rust
{{#include ../../../examples/manual-samples/src/msgbox_samples.rs:custom}}
```

With three custom labels the buttons stand in for Yes, No and Cancel; with two, OK and Cancel. Closing the box without choosing gives the last label.

## In the editor

Type `msgbox`, `msgwarn`, `msgerror`, `msgconfirm` or `msgask` in a Rust file and press Tab: the editor writes the call, with the title and text ready to type over.
