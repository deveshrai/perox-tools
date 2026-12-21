Takes the keyboard: put it around a part of the form (or the whole of it) and its `key-pressed` sees the keys typed while it has the focus. Use it for shortcuts like the arrow keys in a viewer, or Escape to close a panel.

## Tips

- `key-pressed` answers whether it used the key: write its code in the event's box, calling your own callbacks, and end with `return accept;` or `return reject;`. Wiring it straight to a Rust method isn't possible, because Rust can't answer for it.
- `event.text` is the key: compare with `Key.LeftArrow`, `Key.Escape`, `Key.Return` or a letter (`"f"`). `event.modifiers.control` and `event.modifiers.shift` tell which modifier keys were held.
- It needs the focus to see keys: give it with `init => { self.focus(); }`, or set `focus-on-click`.
