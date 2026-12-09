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
| `db.query_with(sql, &[params]) -> Result<Table, Error>` | `query`, with a value for each `?` in the SQL, in order |
| `db.execute_with(sql, &[params]) -> Result<u64, Error>` | `execute`, with values for its `?`s |
| `db.insert_with(sql, &[params]) -> Result<i64, Error>` | Runs an `INSERT` with values for its `?`s and returns the new row's id (SQLite's `rowid`) |

Values come back as text: `NULL` is empty, numbers are written out, a blob is `<n bytes>`. A query that returns no rows still has its column names.

```rust
{{#include ../../../examples/manual-samples/src/data_samples.rs:database}}
```

`Error` is `sqlx::Error`; `e.to_string()` gives SQLite's message.

Each call waits for its result on the UI thread. Keep queries there quick (they usually are), or run a long one with [`background::run`](background.md) and show the `Table` in `done`.

## Values from people: `?` and Param

Never paste what someone typed into the SQL text: a name like `O'Brien` breaks the statement, and a crafted one can change what it does (SQL injection). Put a `?` where the value goes and pass the value separately; SQLite then treats it only as a value.

```rust
let name = ui.get_name_text().to_string();
let id = db.insert_with(
    "INSERT INTO people (name, age) VALUES (?, ?)",
    &[name.as_str().into(), 42.into()],
)?;
let rows = db.query_with("SELECT * FROM people WHERE name = ?", &[name.into()])?;
db.execute_with("DELETE FROM people WHERE id = ?", &[id.into()])?;
```

```rust
pub enum Param {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
}
```

Values become `Param`s with `.into()`: `&str`, `String` and `&String` are `Text`; `i32` and `i64` are `Int`; `f64` is `Real`; a `bool` is `Int` 0 or 1. For anything else, convert first (`n as i64`, `x as f64`) or write the variant (`Param::Null` for no value). The `?`s are filled in order.

`query` and `execute` without `_with` pass the SQL as written: use them for statements you wrote yourself.

## Tables bound to queries

In the designer, select a table, list or combo box and fill in its **Data** section: a database file to show data from while you design, and the SQL. The window gets an `<id>_query` property and a [`load_<id>`](generated.md#load-for-bound-tables) method, and the canvas shows the query's rows as you work.

![A table bound to a query, with its rows shown in the designer](../../screenshots/data-bound-table.png)

At run time, open the app's own database and load it:

```rust
let db = Database::open("sqlite:people.db")?;
ui.load_people(&db)?;
```

The [List and Details template](../start/templates.md) is a complete records app.
