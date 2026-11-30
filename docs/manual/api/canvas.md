# canvas

```rust
use perox_ui::canvas::{Canvas, tiny_skia};
```

Drawing in Rust: charts, diagrams, anything the widgets don't draw. You draw with [tiny-skia](https://docs.rs/tiny-skia) (paths, strokes, fills, gradients, text from your own glyphs) into a pixmap, and show it in an `Image`.

The designer's **Canvas** palette item drops that `Image`, named for you, with the properties code needs: for a canvas named `plot`, `plot_image` (what it shows), `plot_width` and `plot_height` (its size), and a `plot_resized()` callback whenever the size changes. See the [Canvas element](../elements/Canvas.md).

## Canvas

```rust
pub struct Canvas {
    pub pixmap: tiny_skia::Pixmap,
    /// Physical pixels per point.
    pub scale: f32,
}
```

| Method | Does |
|---|---|
| `Canvas::new(window, width, height)` | A pixmap for `width` × `height` points at the window's scale (2 on a Retina screen), at least 1 × 1 |
| `Canvas::with_scale(width, height, scale)` | The same, at a scale you choose (for tests and saved pictures) |
| `c.size()` | Width and height in points |
| `c.transform()` | Maps points to the pixmap's pixels: pass it to every draw call, then think in points |
| `c.image()` | The picture, as a `slint::Image` for `<id>_image` |

```rust
{{#include ../../../examples/manual-samples/src/canvas_samples.rs:chart}}
```

Redraw in `<id>_resized` and whenever the data changes. A canvas the size of a window redraws in a few milliseconds.

## Pictures from pixels

```rust
pub fn rgba(width: u32, height: u32, pixels: &[u8]) -> slint::Image
pub fn image(pixmap: &tiny_skia::Pixmap) -> slint::Image
```

`rgba` takes straight (not premultiplied) RGBA bytes, four per pixel, row by row: what an `image::RgbaImage` holds, or what you compute yourself. `image` takes a tiny-skia pixmap (premultiplied).

```rust
{{#include ../../../examples/manual-samples/src/canvas_samples.rs:rgba}}
```

The [Dashboard template](../start/templates.md) draws its chart this way, and the [Drawing template](../start/templates.md) draws what the mouse does.
