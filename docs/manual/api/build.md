# perox_slint::build

```rust
// build.rs
fn main() {
    perox_slint::build::compile("ui");
}
```

The build step of a window app. `perox-slint` is a build dependency, with its `build` feature:

```toml
[build-dependencies]
perox-slint = { version = "0.7", features = ["build"] }
```

## compile

```rust
pub fn compile(path: impl AsRef<Path>)
```

Compiles the UI with Slint's own compiler and writes the [generated code](generated.md) to `$OUT_DIR/perox_handlers.rs`, which `include_ui!()` brings in. `path` is a `.slint` file, or a folder with a `slint-project.json`.

It also:

- builds with the style and colour scheme set in `slint-project.json` (see [Styles](../guide/styles.md)), for the operating system being built for;
- bundles the translations in `ui/translations/`, if there are any (see [Translations](../guide/translations.md));
- tells cargo to rebuild when any of these change.

A Slint error stops the build with the file, line and message, which PeroxIDE shows in **Problems**.

## main_file

```rust
pub fn main_file(path: &Path) -> PathBuf
```

The main `.slint` file for `path`: the file itself; for a folder, the `main` named in its `slint-project.json`, else `app.slint`, else its first `.slint` file. `compile` uses it to find the windows Rust can see.
