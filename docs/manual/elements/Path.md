A shape drawn from SVG path data: lines, curves and fills. Use it for a sparkline, an arrow, a simple icon or a chart that Rust works out as a string.

## Tips

- `commands` is SVG path data (`M` move, `L` line, `C` curve, `Z` close). `viewbox-width` and `viewbox-height` set its coordinate space, which is scaled to the element's size.
- To draw from Rust, bind `commands` to a window property and set it: `commands` can't be exposed with `<=>` directly.
- For anything with many shapes, a [Canvas](Canvas.md) is easier.
