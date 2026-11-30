A value picked by dragging along a track: volume, zoom, brightness, a position.

## Tips

- `changed(value)` fires as it's dragged; `released(value)` once, when it's let go: use that one for slow work.
- `value`, `minimum` and `maximum` are floats; set `step` for whole steps.
