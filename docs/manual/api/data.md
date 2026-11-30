# data

```rust
use perox_ui::data::{Table, Database};
```

Rows of text for list and table widgets, and SQLite queries that produce them.

## Table

```rust
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}
```

A query result, a CSV, anything tabular, as text.

| Method | Returns | For |
|---|---|---|
| `Table::new(columns, rows)` | a `Table` | |
| `t.len()`, `t.is_empty()` | the number of rows | |
| `t.rows_model()` | `ModelRc<ModelRc<StandardListViewItem>>` | a `StandardTableView`'s `rows` |
| `t.columns_model()` | `ModelRc<TableColumn>` | a `StandardTableView`'s `columns`, titled with the column names |
| `t.list_model()` | `ModelRc<StandardListViewItem>` | a `StandardListView`'s `model` (the first column) |
| `t.strings_model()` | `ModelRc<SharedString>` | a `ComboBox`'s `model` (the first column) |

```rust
{{#include ../../../examples/manual-samples/src/data_samples.rs:table}}
```

## Database

Needs the `sqlite` feature: `perox-ui = { version = "0.7", features = ["sqlite"] }`.

```rust
pub struct Database { … }
```

| Method | Does |
|---|---|
| `Database::open(url) -> Result<Database, Error>` | Opens `sqlite:file.db` (created if missing) or `sqlite::memory:` |
| `db.query(sql) -> Result<Table, Error>` | Runs a query and returns its rows as text |
| `db.execute(sql) -> Result<u64, Error>` | Runs a statement that changes data (`INSERT`, `UPDATE`, `CREATE TABLE`…) and returns the rows changed |

Values come back as text: `NULL` is empty, numbers are written out, a blob is `<n bytes>`. A query that returns no rows still has its column names.

```rust
{{#include ../../../examples/manual-samples/src/data_samples.rs:database}}
```

`Error` is `sqlx::Error`; `e.to_string()` gives SQLite's message.

Each call waits for its result on the UI thread. Keep queries there quick (they usually are), or run a long one with [`background::run`](background.md) and show the `Table` in `done`.

The SQL is passed to SQLite as written. Use it for queries you write, not ones built from what someone typed; for those, check the input or use sqlx's bound parameters directly.

## Tables bound to queries

In the designer, select a table, list or combo box and fill in its **Data** section: a database file to show data from while you design, and the SQL. The window gets an `<id>_query` property and a [`load_<id>`](generated.md#load-for-bound-tables) method, and the canvas shows the query's rows as you work.

![A table bound to a query, with its rows shown in the designer](../../screenshots/data-bound-table.png)

At run time, open the app's own database and load it:

```rust
let db = Database::open("sqlite:people.db")?;
ui.load_people(&db)?;
```

The [List and Details template](../start/templates.md) is a complete records app.
