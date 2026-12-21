# clipboard

```rust
use perox_ui::clipboard;
```

The system clipboard's text, for an app's own Copy and Paste buttons. Text fields already copy and paste with the usual keys and menus; this is for everything else, such as a "Copy link" button or a "Paste from clipboard" one.

```rust
pub fn text() -> Option<String>
pub fn set_text(text: &str) -> Result<(), String>
```

```rust
fn copy_link_clicked(&mut self, ui: &MainWindow) {
    if perox_ui::clipboard::set_text(&ui.get_link()).is_ok() {
        perox_ui::toast::show(ui, "Link copied");
    }
}

fn paste_clicked(&mut self, ui: &MainWindow) {
    if let Some(text) = perox_ui::clipboard::text() {
        ui.set_link(text.into());
    }
}
```

`text` is `None` when the clipboard holds no text (a picture, or nothing). On Android an app can read the clipboard only while it's in front, which it is when a button of its own is pressed.
