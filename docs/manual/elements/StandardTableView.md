A table with column headers and rows of text, which scrolls, selects a row, and can sort by a column.

## Tips

- `columns` is a list of `{ title: "…" }`; `rows` a list of rows, each a list of `{ text: "…" }`.
- Fill it from Rust with a [Table](../api/data.md) (`rows_model()`, `columns_model()`), or bind it to a SQLite query in the **Data** section: see [Data and SQLite](../guide/data.md).
- `sort-ascending(column)` and `sort-descending(column)` fire when a header is clicked; sort the rows in Rust and set them again.
