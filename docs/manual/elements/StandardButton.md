A button whose label, icon and place come from the system: OK, Cancel, Apply, Yes, No and the rest. In a [Dialog](Dialog.md), Slint arranges them in the system's order, and `exec` reports which one closed it.

## Tips

- Set only its `kind`; the label is translated and styled for you.
- In a dialog you don't need to handle its `clicked`: the generated `exec` does. See [dialog](../api/dialog.md).
