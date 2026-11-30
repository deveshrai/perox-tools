# Dialogs and message boxes

There are two kinds: **message boxes**, the system's own small windows for a message or a question, and **dialogs** you design in `.slint` for anything more.

## Message boxes

One line each, and the answer on the next. The box is the system's own, and the app waits until it's answered.

```rust
{{#include ../../../examples/manual-samples/src/msgbox_samples.rs:confirm}}
```

| Function | Asks | Gives |
|---|---|---|
| `info`, `warning`, `error` | nothing (OK) | nothing |
| `confirm` | OK or Cancel | `true` for OK |
| `ask` | Yes or No | `true` for Yes |
| `ask_cancel` | Yes, No or Cancel | `Some(true)`, `Some(false)` or `None` |

For your own button labels, use `MessageBox`:

```rust
{{#include ../../../examples/manual-samples/src/msgbox_samples.rs:custom}}
```

Full details: [msgbox](../api/msgbox.md).

## Asking before quitting

To ask about unsaved changes when the window is closed, handle the window's close request:

```rust
{{#include ../../../examples/manual-samples/src/document_samples.rs:close}}
```

The [Document Editor template](../start/templates.md) does this, asking only when there are changes.

## Dialogs

**File › New Dialog…** makes a component that inherits `Dialog`, with OK and Cancel, and exports it from `app.slint`. Design it like any window; its buttons are `StandardButton`s, which take their label, icon and place from the system.

![A dialog in the element reference](../img/elements/dialog-light.png)

Show it with `exec`, and act on the button that closed it:

```rust
{{#include ../../../examples/manual-samples/src/dialog_samples.rs:settings}}
```

`exec` returns at once; the closure runs when the dialog closes. A dialog's own events (a field's edit, a checkbox) have their own handlers trait (`SettingsDialogHandlers`), connected with `dialog.connect(…)` like a window's.

Slint 1.19 can't make a window modal at the system level, so the main window stays usable while a dialog is open. For a question the app must wait for, use a message box.

Full details: [dialog](../api/dialog.md).

## The About box

Every template has an About dialog with Slint's `AboutSlint` in it, which Slint's licence asks for in apps under its free licence. Keep it, or credit Slint some other way: see [Slint's licensing](https://slint.dev/pricing).
