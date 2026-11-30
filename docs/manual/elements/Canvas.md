An area that Rust draws into: a chart, a diagram, a drawing, a game board. In the palette it's a template: it drops an `Image` with the properties code needs, `<id>_image`, `<id>_width`, `<id>_height` and `<id>_resized()`.

## Tips

- Draw in the `<id>_resized` handler, which runs when the window opens and whenever the canvas changes size, and again whenever your data changes. See [Drawing in Rust](../guide/drawing.md).
- Put a [TouchArea](TouchArea.md) over it to follow the mouse.
