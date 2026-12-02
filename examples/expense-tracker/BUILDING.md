# Building Expense Tracker with PeroxIDE

How this sample was made: by an AI agent (Claude Code) driving PeroxIDE over its MCP
server, with the IDE's own commands, the ones its menus and designer run. The brief was the
first of a set of showcase apps: income and expenses, categories and tags, recurring
transactions, monthly reports, charts, CSV import and export, SQLite storage, and the
stretch goals of several currencies and a budget forecast. It had to look modern and be
complete, with every form made in the designer.

The calls are shown shortened; paths are relative to the project.

## 1. Project and look

```
project.new         { path: "…/expense-tracker", template: "starter" }
designer.app_style  { path: "ui/main_window.slint", style: "fluent", color_scheme: "light" }
```

## 2. The parts (New Component)

Eleven parts, each `form.new { kind: "component" }` and then the designer's commands:
**Card** (a white rounded panel with a title, a subtitle and an action link, `@children`
inside), **NavItem**, **StatTile**, **TxRow**, **BudgetRow**, **RuleRow**, **LegendRow**,
**Donut**, **FlowChart**, **Segmented** and **ActionButton**. For example, the transaction
row's data type and its look:

```
designer.declare_struct   { path: "ui/parts/tx_row.slint", name: "Tx",
                            fields: [["id","int"], ["day","string"], ["payee","string"], ["detail","string"],
                                     ["initial","string"], ["color","color"], ["amount","string"],
                                     ["income","bool"], ["recurring","bool"], ["receipt","bool"]] }
designer.declare_property { name: "tx", type: "Tx", default: "{ … a sample row … }" }
designer.add_widget       { parent: "row", kind: "Rectangle", id: "avatar",
                            props: { background: "root.tx.color.transparentize(85%)", border-radius: "12px", … } }
designer.add_icon         { name: "repeat" }        // → @image-url("images/repeat.svg")
designer.add_widget       { parent: "row", kind: "Image", header: "if root.tx.recurring",
                            props: { source: "@image-url(\"images/repeat.svg\")", colorize: "#9ca3af" } }
```

The donut is one `Path` per slice, repeated: `add_widget { kind: "Path", header: "for s in
root.slices", props: { commands: "s.path", fill: "s.color" } }`. The Rust code computes each
slice's annulus. The cash-flow chart is a `for` of paired bars, their heights fractions of a
rounded-up top.

![The window in the designer, with design-time data](docs/designed-form.png)

## 3. The window

The template's widgets and declarations were removed, then:

- the structs the window shares with Rust (`Fact`, `Rate`, `CategoryRow`), and 60
  properties and 27 callbacks;
- 25 Lucide icons from the new icon library (`designer.add_icon`);
- the sidebar (brand, six NavItems, the month's net), the header (title, month switcher, the
  Add button), and six pages, each `if root.page == N`;
- the Reports table, bound to SQL in the designer:
  `designer.bind_query { widget: "report", sql: "SELECT c.name AS Category, …" }`, which
  generates `MainWindow::load_report(&db)`; the code sets `report_query` for the month and
  calls it;
- the sheet: a scrim and a panel `if root.editing`, its fields bound both ways to the
  window's `edit_*` properties (`text: "<=> root.edit_amount"`), and the date picker;
- a toast.

The lists' defaults are realistic rows, so the designer shows the app as it runs (the
screenshot above), and every page was checked in the designer before any code existed.

## 4. The code

```
file.write { path: "src/store.rs", … }    // SQLite: schema, queries, rules, currencies (tests)
file.write { path: "src/money.rs", … }    // formatting and parsing amounts (tests)
file.write { path: "src/csvio.rs", … }    // CSV in and out, bank exports too (tests)
file.write { path: "src/charts.rs", … }   // donut slices, chart tops (tests)
file.write { path: "src/report.rs", … }   // the HTML report (tests)
file.write { path: "src/sample.rs", … }   // a year of sample data
file.write { path: "src/main.rs", … }     // MainWindowHandlers: 27 methods
build.build {}                            // built the first time
build.test {}                             // 6 passed
build.snapshot { args: ["--page", "reports"] }   // each page, running, with real data
```

## 5. Look, fix, look again

`build.snapshot` showed the running app; what it found:

- Early in a month the forecast multiplied a few days' spending by 30 ("heading over:
  about $1,942" on December 3rd). It now adds each category's usual spending (the three
  months before) for the rest of the month.
- The projected net left out recurring income still to come (pay on the 28th), and
  "left to spend per day" counted spending in categories without a budget. Both fixed.
- The dashboard ran off the bottom of the window: Slint layouts keep room for elements with
  `visible: false`, so hiding rows past the third didn't help. The code now passes three.
- The quiet buttons had a hard line under them: a drop shadow's offset without its blur.
- A budget without a limit read "$1,450 of no limit"; now "$1,450 spent".

## Tools added for this

| Gap | Now |
|---|---|
| No icons for apps: only files people brought | An icon library in PeroxIDE: all of Lucide 0.460.0 (1,539 icons, ISC). `designer.icons` searches it by name and tag, `designer.add_icon` puts one beside the form, and the inspector's image field has *Choose an icon…*, a searchable picker |
| A struct (a list's row type) had to be typed into the Source view | `designer.declare_struct`; using it in another form's property imports it |
| A `for` row couldn't go in a ListView: adding the element, then its header, broke the form in between | `designer.add_widget { header: "for t in root.items" }`: one change |
| *Use from code* and *Bind to Query* failed for an element on a page (`if root.page == 3`): the window can't reach an id inside an `if` | There, the window's property is declared and the element binds to it, both ways (`<=> root.x`) |
| perox-ui's `Database` only ran finished SQL, so storing what people type meant pasting it into SQL | `query_with`, `execute_with` and `insert_with` (which returns the new row's id) take values for `?`s |
| Apps had no place for their files that works on every system | `perox_ui::data_dir("Expense Tracker")`: the usual folder per system, and the app's own storage on Android |

Found and kept in mind: the designer refuses an edit that would break the form, so an
element's properties that use a later element (a TouchArea's `has-hover`) are set once
that element exists; a `PopupWindow` (the date picker) can't be inside an `if`, so it sits
at the window's top level and the sheet opens it; and message boxes go through the system,
which an Android app doesn't have, so *Delete all data* asks for a second press instead.
