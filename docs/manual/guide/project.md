# How an app is made

A PeroxIDE app is an ordinary Rust package (a crate) with its windows in `.slint` files. Here is what each file does, and how they meet.

## The files

```text
greeter/
├── Cargo.toml              the app's name, version and libraries
├── build.rs                compiles ui/ into Rust before the app is compiled
├── .cargo/config.toml      shares compiled libraries with your other apps
├── src/
│   └── main.rs             your code: what happens when the window is used
└── ui/
    ├── slint-project.json  the UI's settings: main file, style, light or dark
    ├── app.slint           lists the windows Rust can see
    ├── main_window.slint   the main window
    ├── about_dialog.slint  the About dialog
    ├── images/             pictures the windows use
    └── fonts/              fonts they use
```

## From .slint to a running window

1. **`build.rs`** runs first, every build. `perox_slint::build::compile("ui")` compiles the `.slint` files with Slint's compiler into Rust code, and writes the glue PeroxIDE adds: a trait per window with a method per event, and the methods that connect them. See [perox_slint::build](../api/build.md).
2. **`perox_ui::include_ui!()`**, at the top of `main.rs`, brings that code into your program: the `MainWindow` type, its `MainWindowHandlers` trait, and the rest. See [Generated code](../api/generated.md).
3. **`main`** makes the window, connects your handlers to it and runs it until it's closed.

```rust
{{#include ../../../examples/manual-samples/src/main.rs:main}}
```

## A window, in .slint

A window is a component that inherits `Window`. It declares what Rust can see (properties and callbacks), then the elements it shows:

```slint
import { Button, LineEdit, VerticalBox } from "std-widgets.slint";

export component MainWindow inherits Window {
    title: "Greeter";
    in-out property <string> name <=> name_field.text;
    in-out property <string> greeting;
    callback greet_clicked();

    VerticalBox {
        name_field := LineEdit { placeholder-text: "Your name"; }
        Button {
            text: "Greet";
            clicked => { root.greet_clicked(); }
        }
        Text { text: root.greeting; }
    }
}
```

- `in-out property <string> greeting;` is a property Rust reads and sets: `ui.get_greeting()`, `ui.set_greeting(…)`.
- `<=> name_field.text` ties a property to an element's, so they're the same value.
- `callback greet_clicked();` is an event Rust handles; the button calls it.
- `name_field :=` gives an element an id, so others can refer to it.

The designer writes all of this as you work; you never have to. To learn the language itself, the [Slint documentation](https://docs.slint.dev) is the reference.

## The code, in Rust

`src/main.rs` implements the window's handlers trait. Each method is one callback:

```rust
{{#include ../../../examples/manual-samples/src/main.rs:handlers}}
}
```

`self` is your app's state, kept between events. `ui` is the window. [Windows and code](code.md) goes into this.

## Several windows

`ui/app.slint` exports every window and dialog the app uses; only those are visible to Rust:

```slint
export { MainWindow } from "main_window.slint";
export { AboutDialog } from "about_dialog.slint";
```

**File › New Window…** and **File › New Dialog…** make the file and add its export. Open another window from Rust with `OtherWindow::new()?`, `connect` its handlers, and `show()` it.

**File › New File…** makes any other file (a Rust module next to `main.rs`, a `.slint` file of structs) in the folder of the file you're editing, and opens it. A new Rust module also needs `mod name;` in `main.rs`.

## Building without PeroxIDE

Nothing here depends on PeroxIDE being there. `cargo build`, `cargo run` and `cargo test` work as for any Rust package, so the app builds on a server, in CI, or on a computer without PeroxIDE.
