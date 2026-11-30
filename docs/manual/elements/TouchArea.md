An invisible area that responds to the mouse and touch: clicks, double-clicks, hovering, dragging. Put it over something to make it clickable, or over a canvas to draw with the mouse.

## Tips

- It fills its parent by default. Its `pressed`, `has-hover`, `mouse-x` and `mouse-y` say what the pointer is doing, for bindings like the colour above.
- `pointer-event(event)` gives every press, release and move, with the button; handle it in `.slint` or wire it yourself, as it passes a Slint struct.
- `mouse-cursor: pointer` shows a hand over it.
