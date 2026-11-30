# Data and SQLite

Lists, tables and combo boxes show **models**: lists of items that Slint watches. You can fill them from Rust, or bind them to a SQLite query in the designer.

## A table of text

`perox_ui::data::Table` holds column names and rows of text, and makes the model each widget wants:

```rust
{{#include ../../../examples/manual-samples/src/data_samples.rs:table}}
```

| Widget | Property | Method |
|---|---|---|
| `StandardTableView` | `rows`, `columns` | `rows_model()`, `columns_model()` |
| `StandardListView` | `model` | `list_model()` (the first column) |
| `ComboBox` | `model` | `strings_model()` (the first column) |

## SQLite

With the `sqlite` feature, `Database` runs SQL on a SQLite file and returns a `Table`:

```toml
[dependencies]
perox-ui = { version = "0.7", features = ["sqlite"] }
```

```rust
{{#include ../../../examples/manual-samples/src/data_samples.rs:database}}
```

`Database::open("sqlite:people.db")` creates the file if it isn't there. Binding a query in the designer adds the feature to `Cargo.toml` for you.

## Binding a table to a query

1. Select the table (or list, or combo box) and give it an id, `people`.
2. In the inspector's **Data** section, **Choose…** a SQLite file inside the project. The designer reads it to show real rows while you design; your app opens its own at run time.
3. Type the query, `SELECT name, role, city FROM people ORDER BY name`, and press **Bind**.

The table shows the rows at once, and its columns take the query's names.

![A table bound to a SQLite query in the designer](../../screenshots/data-bound-table.png)

In Rust, the window now has `load_people`, which runs the query and fills the table: `ui.load_people(&db)?` in the sample above.

The query is a window property (`people_query`), so you can change it from Rust (`ui.set_people_query(…)`) and load again, to filter or sort.

## Where the data lives

The design-time database is set in `ui/slint-project.json` (`metadata.peroxide.database`), relative to the crate. It's only for designing. Ship the app's own database as a [resource](packaging.md#shipping-files-with-the-app), or create it on first run in the user's data folder.

## Queries and safety

The SQL is passed to SQLite as written. That's right for queries you write, but don't build SQL from what someone typed: a name like `'); DROP TABLE people; --` would become part of the statement. Check the input first, or use sqlx (which `perox_ui` uses) directly with bound parameters.

Full details: [data](../api/data.md). The [List and Details template](../start/templates.md) is a records app to start from.
