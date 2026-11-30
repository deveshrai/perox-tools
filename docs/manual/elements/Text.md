Text that's shown, not edited: labels, headings, messages, values. Set its font, size, weight and colour, and how it wraps.

## Tips

- `wrap: word-wrap` wraps long text onto as many lines as it needs; give the Text a width (or put it in a layout) so it knows where to wrap.
- `overflow: elide` ends text that doesn't fit with "…".
- To show a window property, bind it: `text: root.status;`. Then `ui.set_status(…)` in Rust changes what it says.
