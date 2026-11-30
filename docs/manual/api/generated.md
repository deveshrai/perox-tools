# Generated code

When `build.rs` compiles the UI, PeroxIDE's build step also writes the glue between each window and your Rust code. `perox_ui::include_ui!()` brings both in. This page lists everything that glue contains.

## include_ui!

```rust
perox_ui::include_ui!();
```

Put it once, at the top of `src/main.rs`. It brings in:

- every component that `ui/app.slint` exports (`MainWindow`, `AboutDialog`, …), made by Slint, with `new()`, `run()`, `show()`, `hide()`, `window()` and a `get_`/`set_` pair for each property;
- for each one with callbacks, a **handlers trait** and a `connect` method;
- for each dialog, an `exec` method;
- for each table, list or combo box bound to a query, a `load_<id>` method.

Only what `app.slint` exports is visible to Rust. **File › New Window…** and **New Dialog…** add the export for you.

## Properties: get_ and set_

Each property a component declares becomes a getter and a setter. Names use underscores in Rust: `in-out property <string> user-name` is `get_user_name()` and `set_user_name(…)`.

```slint
{{#include ../../../examples/manual-samples/ui/main_window.slint:window}}
}
```

```rust
let name: slint::SharedString = ui.get_name();
ui.set_greeting(format!("Hello, {name}!").into());
ui.set_count(ui.get_count() + 1);
```

| `.slint` type | Rust type |
|---|---|
| `string` | `slint::SharedString` (`.into()` from a `String` or `&str`; `.as_str()` to read) |
| `int` | `i32` |
| `float`, `length`, `angle`, `percent` | `f32` |
| `duration` | `i64` (milliseconds) |
| `bool` | `bool` |
| `color` | `slint::Color` |
| `brush` | `slint::Brush` |
| `image` | `slint::Image` |
| `[string]`, `[[StandardListViewItem]]`, … | `slint::ModelRc<…>` (see [data](data.md)) |

Only `in`, `out` and `in-out` properties are visible to Rust. To use a property of an element inside the window, expose it: in the designer, tick **Use from code** beside the property, which declares `in-out property <type> <id>_<property> <=> <id>.<property>;`.

## The handlers trait

For a component `MainWindow`, the build writes `MainWindowHandlers`: one method per `callback`, each with an empty default. You implement the ones you need:

```rust
{{#include ../../../examples/manual-samples/src/main.rs:handlers}}
}
```

Every method gets `&mut self` (your state) and `ui: &MainWindow` (the window), then the callback's parameters. A callback that returns a value (`callback format_price(pence: int) -> string;`) returns it from the method.

Parameters and return values map as in the table above. A callback that takes another type (a Slint struct, say) isn't part of the trait: the build leaves a comment naming it, and you wire it yourself with `ui.on_<callback>(…)`.

Names follow Rust: `callback save-clicked()` is `fn save_clicked`, and a name that's a Rust keyword gets an underscore (`type` → `type_`).

## connect

```rust
pub fn connect<H: MainWindowHandlers>(&self, handlers: H) -> Rc<RefCell<H>>
```

Routes every callback of the window to `handlers`, and returns them shared, so you can still reach your state after the window closes:

```rust
{{#include ../../../examples/manual-samples/src/main.rs:main}}
```

`connect` also arms [`snapshot`](snapshot.md), which does nothing unless the app was started to take one.

One handler runs at a time. While one is busy (waiting on a message box, say), other callbacks of that window are skipped, not queued, and a callback that returns a value returns its default. Inside a handler, use `&mut self` rather than the `Rc` that `connect` returned: borrowing that would find it busy.

## exec, for dialogs

A component that `inherits Dialog` gets:

```rust
pub fn exec(
    &self,
    parent: Option<&slint::Window>,
    done: impl FnOnce(perox_ui::DialogResult) + 'static,
) -> Result<(), slint::PlatformError>
```

It shows the dialog centred over `parent` and calls `done` once, with the `StandardButton` that closed it, or `DialogResult::Closed` for the title bar's close button. See [dialog](dialog.md).

## load_, for bound tables

A `StandardTableView`, `StandardListView` or `ComboBox` with the id `people` is bound to a query when the window declares `<id>_query` and exposes its data (`people_rows` for a table, `people_model` for a list or combo box). The designer's **Data** section does this for you:

```slint
{{#include ../../../examples/manual-samples/ui/main_window.slint:bound_table}}
```

The window then has:

```rust
pub fn load_people(&self, db: &perox_ui::data::Database) -> Result<usize, perox_ui::data::Error>
```

It runs the query on `db`, fills the widget and returns the number of rows. See [data](data.md).
