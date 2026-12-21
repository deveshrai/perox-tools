# toast

```rust
use perox_ui::toast;
```

A short message that shows for a moment near the bottom of the window and goes by itself: "Saved", "Added London", "Copied". There's nothing to answer or click, and the app carries on. For something the person must read and acknowledge, use a [message box](msgbox.md); for something that should reach them when the app isn't in front, a [notification](notify.md).

| Function | Shows it for |
|---|---|
| `show(parent, text)` | About two seconds |
| `show_long(parent, text)` | About four seconds, for a longer message |

```rust
fn place_added(&mut self, ui: &MainWindow, name: &str) {
    perox_ui::toast::show(ui, &format!("Added {name}"));
}
```

`parent` is the window the toast belongs to (`&MainWindow`, anything that implements `slint::ComponentHandle`). A new toast replaces the one showing.

## On each system

| System | The toast |
|---|---|
| Android | The system's own toast |
| Windows, macOS, Linux | A small window of its own, centred over the bottom of the app's window, in the inverse of the system's colours (dark in light mode, light in dark mode), as Android's are. It doesn't take the keyboard. |

These desktops have no toast of their own, so `perox_ui` draws one that looks like it belongs. On Linux with Wayland, where apps can't place their windows, it appears where the desktop puts it.
