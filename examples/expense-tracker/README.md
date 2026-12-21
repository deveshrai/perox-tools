# Expense Tracker

A PeroxIDE showcase sample: personal finance by month, in a modern light design with a
dark sidebar. The same source runs on Windows, macOS, Linux and Android tablets.

![The dashboard](docs/dashboard.png)

- **Dashboard**: the month's income, spending, net and savings rate, each against the month
  before; cash flow over six months; spending by category as a donut; the latest
  transactions; budgets with where each is heading.
- **Transactions**: every income and expense, with a category, tags, a note, a receipt and
  its own currency. Search by payee, note or tag; filter by type and category. Add or edit
  one in a sheet that slides in from the right, with a date picker.
- **Recurring**: rent, pay and subscriptions repeat weekly, monthly or yearly. They're
  posted on their due dates when the app opens (or with *Post due now*), and can be paused
  or removed. Setting *Repeat* on a transaction starts one.
- **Reports**: the month's category breakdown (a table bound to a SQL query in the form
  designer), a 12-month trend and the month's facts. Export the breakdown as CSV, or save
  the month as a self-contained HTML report to keep, print or send.
- **Budgets**: a monthly limit per category. The forecast adds each category's usual
  spending for the rest of the month (the average of the three before) to what's spent,
  plus the recurring payments and income still to come, so the first days of a month
  don't throw it off.
- **Currencies**: a base currency for totals, and exchange rates you set. Changing the base
  restates everything in it.
- **CSV import and export**: its own format (`date, type, amount, currency, category, payee,
  tags, note`), and also bank exports with other column names, negative amounts for
  spending and other date formats.
- **Your data stays on the device**, in SQLite (`~/Library/Application Support/Expense
  Tracker` on macOS, `%APPDATA%` on Windows, `~/.local/share` on Linux, the app's own
  storage on Android). The first start loads a year of sample data; *Settings › Delete all
  data* starts fresh (press it twice: no dialog, so it works the same everywhere).

| | |
|---|---|
| ![Transactions](docs/transactions.png) | ![Reports](docs/reports.png) |
| ![Budgets and the forecast](docs/budgets.png) | ![The sheet, in the designer](docs/designed-sheet.png) |

## Run it

```sh
cargo run -p expense-tracker                      # from the PeroxIDE repository
cargo run -p expense-tracker -- --page reports    # open on a page
cargo test -p expense-tracker
```

Or open it in PeroxIDE (*File › Open Sample…* on any system, including Android) and press
Run. On Android, Run packages it as an app and installs it.

## How it's made

Every window and part was made in PeroxIDE's form designer, driven over MCP by an AI agent
(Claude Code); nothing in `ui/` was typed by hand. [BUILDING.md](BUILDING.md) is the record,
including the tools PeroxIDE gained along the way.

- `ui/main_window.slint`: the window: sidebar, six pages, the sheet, the toast.
- `ui/parts/`: Card, NavItem, StatTile, TxRow, BudgetRow, RuleRow, LegendRow, Donut,
  FlowChart, Segmented, ActionButton.
- `src/store.rs`: the SQLite store (perox-ui's `Database`, with parameters for everything
  typed in); `src/money.rs`: amounts; `src/csvio.rs`: CSV; `src/charts.rs`: the donut's
  slices and the bars' scale; `src/report.rs`: the HTML report; `src/sample.rs`: the
  sample year; `src/main.rs`: the window's handlers.
