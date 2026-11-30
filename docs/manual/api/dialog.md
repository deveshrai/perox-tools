# dialog

```rust
use perox_ui::{dialog, DialogResult};
```

Dialogs you design: a component that `inherits Dialog`, with `StandardButton`s for its buttons. **File › New Dialog…** makes one with OK and Cancel.

```slint
{{#include ../../../examples/manual-samples/ui/settings_dialog.slint}}
```

Slint places the standard buttons in the order the system expects (OK on the right on macOS, on the left of Cancel on Windows) and gives them their labels.

## exec

The build gives every dialog an `exec` method (see [Generated code](generated.md#exec-for-dialogs)):

```rust
pub fn exec(
    &self,
    parent: Option<&slint::Window>,
    done: impl FnOnce(DialogResult) + 'static,
) -> Result<(), slint::PlatformError>
```

It shows the dialog centred over `parent` and returns straight away. When a standard button is pressed, or the dialog is closed from its title bar, the dialog hides and `done` runs once with the result. The dialog stays alive until then, so you can let your handle go.

```rust
{{#include ../../../examples/manual-samples/src/dialog_samples.rs:about}}
```

To read what was typed into a dialog, keep weak handles and read them in `done`:

```rust
{{#include ../../../examples/manual-samples/src/dialog_samples.rs:settings}}
```

Slint 1.19 can't make a window modal at the system level, so the parent stays usable while a dialog is open. For a question the app must wait for, use a [message box](msgbox.md).

## DialogResult

```rust
pub enum DialogResult {
    Ok, Cancel, Apply, Close, Reset, Help, Yes, No, Abort, Retry, Ignore,
    /// The window was closed from its title bar.
    Closed,
}
```

One per `StandardButton` `kind`, plus `Closed`.

| Method | Returns |
|---|---|
| `result.accepted()` | `true` for `Ok`, `Yes` and `Apply`: the changes should be kept |
| `DialogResult::from_kind("ok")` | The result for a `kind` name, or `None` |

## Lower level

`exec` is built from these, if you need a dialog shown some other way:

| Item | Does |
|---|---|
| `dialog::show_over(dialog: &slint::Window, parent: Option<&slint::Window>)` | Shows a window centred over another |
| `dialog::Finish::new(&dialog, done)` | A one-shot closer: `finish(result)` hides the dialog and calls `done`, the first time only |
| `finish.on_close_requested(window)` | Sends the title bar's close button to `finish(DialogResult::Closed)` |
