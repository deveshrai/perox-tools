# Drawing in Rust

For a chart, a diagram, a game board or anything else the widgets don't draw, draw it in Rust and show it in the window. There are three ways, from simplest:

| Way | Good for |
|---|---|
| A [Path](../elements/Path.md) in `.slint` | Lines and shapes from SVG path data: a sparkline, an icon |
| A [Canvas](../elements/Canvas.md), drawn in Rust with tiny-skia | Charts, diagrams, anything with many shapes or computed from data |
| Pixels you compute, shown in an `Image` | Image processing, generated pictures |

## A canvas

Drop a **Canvas** from the palette and give it a name, `plot`. The designer adds what code needs: `plot_image` (what it shows), `plot_width` and `plot_height` (its size in points), and `plot_resized()`, called whenever its size changes, including when the window first opens.

In the handler, make a `Canvas` the size of the element, draw, and hand the picture back:

```rust
{{#include ../../../examples/manual-samples/src/canvas_samples.rs:chart}}
```

Draw in points: `c.transform()` scales them to the screen's pixels, so the drawing is sharp on a Retina display too. [tiny-skia](https://docs.rs/tiny-skia) draws paths, strokes, fills and gradients, antialiased.

Redraw when the size changes, and when the data does: call the same function from the handler that changes the data.

## Following the mouse

Put a [TouchArea](../elements/TouchArea.md) over the canvas. Its `moved` and `pointer-event` events, with `mouse-x` and `mouse-y`, say where the pointer is. The [Drawing template](../start/templates.md) keeps a list of strokes from these and redraws them.

## Pixels

When you compute the colour of each pixel yourself, `perox_ui::canvas::rgba` turns the bytes into an image:

```rust
{{#include ../../../examples/manual-samples/src/canvas_samples.rs:rgba}}
```

## Saving the picture

A tiny-skia pixmap saves as a PNG with `c.pixmap.save_png(path)`. To save what the whole window shows, use [`snapshot::save`](../api/snapshot.md).

Full details: [canvas](../api/canvas.md). The [Dashboard template](../start/templates.md) draws a chart that follows a range picker.
