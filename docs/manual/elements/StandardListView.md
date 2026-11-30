A scrolling list of text items, one selected at a time: files, people, messages.

## Tips

- Its `model` is a list of `StandardListViewItem` (`{ text: "…" }`). Fill it from Rust with a `VecModel` (see [Windows and code](../guide/code.md#lists-and-tables-from-rust)), from a [Table](../api/data.md), or bind it to a SQLite query.
- `current-item-changed(current-item)` fires when the selection changes, with its index (-1: none).
- The [List and Details template](../start/templates.md) keeps a list and a form in step.
