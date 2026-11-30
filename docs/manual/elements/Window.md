A window of the app: the main window, or another one it opens. Every form PeroxIDE makes with **File › New Window…** is a component that inherits Window.

## Tips

- `preferred-width` and `preferred-height` are its size when it opens; `min-width` and `min-height` stop it being made too small.
- `title` is the title bar's text. `default-font-family` and `default-font-size` apply to all its text.
- Rust sees only what it declares: `in`, `out` and `in-out` properties, and callbacks. See [Generated code](../api/generated.md).
