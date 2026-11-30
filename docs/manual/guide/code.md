# Windows and code

Each window has a handlers trait: a method for each of its callbacks. You implement the methods you need, and `connect` routes the window's events to them.

## Handling events

```rust
{{#include ../../../examples/manual-samples/src/main.rs:handlers}}
}
```

- **`&mut self`** is your state: anything the app keeps between events (an open file's path, a list of records, a count). Put it in the struct.
- **`ui: &MainWindow`** is the window: read its properties with `get_…`, change them with `set_…`.
- A callback's **parameters** follow (`text: SharedString` for `callback name_edited(text: string)`).
- A callback with a **return type** returns a value to the `.slint` code that called it.

Methods you don't write do nothing. The [generated code](../api/generated.md) page lists every type mapping.

## Wiring an event

The quickest way: **double-click** the element in the designer. For a button with the id `save`, PeroxIDE:

1. declares `callback save_clicked();` on the window;
2. sets the button's `clicked => { root.save_clicked(); }`;
3. writes `fn save_clicked(&mut self, ui: &MainWindow) { }` in `src/main.rs`, if it isn't there;
4. opens the editor on it.

Any event works the same way from the arrow beside it in the inspector: a `LineEdit`'s `edited(text)` becomes `fn name_edited(&mut self, ui: &MainWindow, text: SharedString)`.

## Reading and setting properties

```rust
let name = ui.get_name();                       // SharedString
ui.set_greeting(format!("Hello, {name}!").into());
ui.set_count(ui.get_count() + 1);               // i32
```

A window property bound to an element's (`<=> name_field.text`) reads and sets the element's value. In the designer, **Use from code** (`<>`) beside any property makes one for you, named `<id>_<property>`: a CheckBox `shout` gets `get_shout_checked()` and `set_shout_checked(…)`.

Text is a `slint::SharedString`: `.into()` makes one from a `String` or `&str`; `.as_str()` and `.to_string()` read it.

## Keeping state

Put what the app needs to remember in its struct, and give it `Default`, or a `new` that sets it up:

```rust
#[derive(Default)]
struct App {
    path: Option<std::path::PathBuf>,
    saved: String,
}
```

`connect` returns your handlers in an `Rc<RefCell<…>>`, so code outside the handlers (in `main`, after the window closes) can still reach the state:

```rust
{{#include ../../../examples/manual-samples/src/main.rs:main}}
```

## Lists and tables from Rust

A `StandardListView`, `StandardTableView` or `ComboBox` shows a **model**: a list Slint watches, so changing it changes the widget. Make one with `VecModel`, and keep it to change later:

```rust
{{#include ../../../examples/manual-samples/src/models_samples.rs:vec_model}}
```

For rows of text, [`perox_ui::data::Table`](../api/data.md) makes the models in one call. The [List and Details template](../start/templates.md) is a full example.

## Other windows

Open another window or dialog from a handler:

```rust
{{#include ../../../examples/manual-samples/src/dialog_samples.rs:about}}
```

A second main window: make it, connect its own handlers, `show()` it, and keep it alive (in your state) while it's open. Dialogs are covered in [Dialogs and message boxes](dialogs.md).

## Changing the window from elsewhere

Code that isn't a handler (a timer, another thread) gets at the window through a **weak handle**, which doesn't keep a closed window alive:

```rust
let weak = ui.as_weak();
// later, on the UI thread:
if let Some(ui) = weak.upgrade() {
    ui.set_status("Done".into());
}
```

From another thread, `weak.upgrade_in_event_loop(|ui| …)` runs the change on the UI thread. [`background::run`](../api/background.md) does this for you.
