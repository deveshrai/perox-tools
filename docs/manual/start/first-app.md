# Your first app

In about ten minutes: a window that greets you by name, made in the designer, with its code in Rust.

## Make the app

1. **File › New App…**.
2. Pick **Starter**, press **Choose Folder and Create…**, and name the new folder `greeter`. The folder's name becomes the app's name.

PeroxIDE makes the app and opens its window in the designer.

![The New App window, with the templates](../../screenshots/templates.png)

## Look around

The **Explorer**, on the left, has the app's files:

| File | What it is |
|---|---|
| `ui/main_window.slint` | The main window: what it shows and the events it has |
| `ui/about_dialog.slint` | The About dialog |
| `src/main.rs` | The Rust code: what happens when you use the window |
| `build.rs` | Compiles the `ui/` files into Rust, and writes the glue to your code |
| `Cargo.toml` | The app's name, version and the libraries it uses |

The designer has the **palette** of widgets on the left, the **canvas** in the middle and, on the right, the **object tree** and the **inspector** for the selected element.

## Run it

Press **Run** (<kbd>⌘R</kbd> on macOS, <kbd>Ctrl+R</kbd> elsewhere). The first build takes a moment; after that, builds take a second or two. Type your name and press **Greet**.

## Change the window

1. Drag a **CheckBox** from the palette and drop it under the text field.
2. In the inspector, set its **text** to `Shout`.
3. Give it an id: **Name**, at the top of the inspector, `shout`.
4. Click the **Use from code** button (`<>`) beside **checked**. That makes `shout_checked` a property Rust can read and set.

Press **Design / Source** to see the `.slint` text the designer wrote. Edit either; both stay in step, and <kbd>⌘Z</kbd> undoes either.

## Change the code

Double-click the **Greet** button. PeroxIDE opens `src/main.rs` at its handler:

```rust
fn greet_clicked(&mut self, ui: &MainWindow) {
    let name = ui.get_name();
    let name = if name.trim().is_empty() { "world" } else { name.trim() };
    ui.set_greeting(format!("Hello, {name}!").into());
}
```

Make it shout when the box is ticked:

```rust
fn greet_clicked(&mut self, ui: &MainWindow) {
    let name = ui.get_name();
    let name = if name.trim().is_empty() { "world" } else { name.trim() };
    let mut greeting = format!("Hello, {name}!");
    if ui.get_shout_checked() {
        greeting = greeting.to_uppercase();
    }
    ui.set_greeting(greeting.into());
}
```

As you type, the editor completes names (`ui.get_` lists every property), shows types in grey, and underlines mistakes. Run it again.

## What happened

- The window declares a `callback greet_clicked();` and the button calls it when clicked.
- The build turns every callback into a method of a trait, `MainWindowHandlers`, and your `App` implements it.
- `ui.get_…` and `ui.set_…` read and write the window's properties.

[Windows and code](../guide/code.md) explains this properly. To share the app, see [Packaging and shipping](../guide/packaging.md).

Next, build complete apps step by step: [Walkthroughs](../walkthroughs/index.md).
