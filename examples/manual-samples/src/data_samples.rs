//! The data samples.

use perox_ui::data::{Database, Table};

use crate::MainWindow;

// ANCHOR: table
#[allow(dead_code)]
pub fn show_table(ui: &MainWindow) {
    let t = Table::new(
        vec!["Name".into(), "Born".into()],
        vec![
            vec!["Ada Lovelace".into(), "1815".into()],
            vec!["Grace Hopper".into(), "1906".into()],
        ],
    );
    // A StandardTableView takes rows (and columns); a list or combo box the first column.
    ui.set_people_rows(t.rows_model());
}
// ANCHOR_END: table

// ANCHOR: database
pub fn load(ui: &MainWindow) -> Result<(), perox_ui::data::Error> {
    let db = Database::open("sqlite::memory:")?; // or "sqlite:people.db"
    db.execute("CREATE TABLE people (name TEXT, born INTEGER)")?;
    db.execute("INSERT INTO people VALUES ('Ada Lovelace', 1815), ('Grace Hopper', 1906)")?;

    let t = db.query("SELECT name, born FROM people")?;
    assert_eq!(t.columns, ["name", "born"]);
    assert_eq!(t.rows[0], ["Ada Lovelace", "1815"]);

    // The table bound to people_query, filled in one call:
    let rows = ui.load_people(&db)?;
    ui.set_status(format!("{rows} people").into());
    Ok(())
}
// ANCHOR_END: database
