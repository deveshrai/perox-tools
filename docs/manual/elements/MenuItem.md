One command in a menu. Its `activated` event is what you handle in Rust.

## Tips

- `shortcut` takes a key combination (`@keys(Control + S)`; `Control` is ⌘ on macOS). In the inspector, press **Press a shortcut…** and then the keys. Shortcuts work on menu bar items only.
- `checkable: true` makes it toggle its `checked` state each time it's chosen.
- Give it an [action](../guide/menus.md#actions) to share its handler and enabled state with a toolbar button.
