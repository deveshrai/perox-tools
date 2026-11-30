A push button. Its `clicked` event is what you handle in Rust: double-click it in the designer to write the handler.

## Tips

- `primary: true` gives the default action its look (usually one per window or dialog).
- `checkable: true` makes it a toggle that stays down; read `checked` to know its state.
- In a dialog, use a [StandardButton](StandardButton.md) for OK, Cancel and the like: it gets the system's label and place.
- To share one command between a button and a menu item, give both the same [action](../guide/menus.md#actions).
