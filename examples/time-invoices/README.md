# Time & Invoices

A PeroxIDE showcase sample for freelancers and small studios: track time against
clients' projects, turn it into invoices, send them as PDFs, and see what's unbilled,
outstanding and paid. Responsive: a dark sidebar on a desktop, a tab bar on a phone, from
the same source on Windows, macOS, Linux and Android.

![The dashboard](docs/dashboard.png)

- **Dashboard**: hours this week against a goal, unbilled time, what's outstanding (and
  overdue), what's been paid this year, earnings by month, the invoices waiting for
  payment and the latest time.
- **Time**: a timer (pick the project, say what you're doing, start; it keeps running if
  the app closes) and a timesheet by week, grouped by day. Add or edit time by hand in a
  sheet: `1:30`, `1.5`, `90m` and `1h 30m` all work.
- **Invoices**: *New invoice* gathers a client's unbilled time for a period into a draft,
  a line per project at its rate (a project's own, or the client's). Add lines, set the tax,
  a discount, the dates and notes, then *Mark as sent* and *Mark as paid*. Sent invoices
  past their due date show as overdue. Invoiced time isn't billed twice; deleting an
  invoice frees it again.
- **PDF, print, email**: *Save PDF* writes the invoice as a real PDF (selectable text in
  Noto Sans, any script, your logo, page numbers when it runs long; Letter for USD and CAD,
  A4 otherwise). *Print* opens the system's print dialog. *Email* opens your mail program
  with the message written and the PDF beside it to attach.
- **Clients and projects**: contact, address, currency, hourly rate, payment terms and tax
  per client; projects with their own rate and an hours budget. A client who's been
  invoiced is archived instead of deleted, so their invoices stay.
- **Several currencies**: each client is billed in theirs (USD, EUR, GBP, INR, CAD, AUD, JPY,
  CHF); the dashboard shows your currency first and the others beside it.
- **Settings**: your business details and logo (on every invoice), the invoice number
  format, default terms, tax, rate and weekly goal; *Export CSV* (time and invoices, for a
  spreadsheet or your accountant) and *Back up database*.
- **Your data stays on the device**, in SQLite (`~/Library/Application Support/Time &
  Invoices` on macOS, `%APPDATA%` on Windows, `~/.local/share` on Linux, the app's own
  storage on Android). The first start loads sample data; *Settings › Delete all data*
  (press it twice) starts fresh.

| | |
|---|---|
| ![Invoices](docs/invoices.png) | ![Time](docs/time.png) |
| ![Clients](docs/clients.png) | ![An invoice as a PDF](docs/invoice-pdf.png) |

On a phone (the designer's Compact size):

| | | | |
|---|---|---|---|
| ![Dashboard](docs/phone-dash.png) | ![Time](docs/phone-time.png) | ![Invoices](docs/phone-inv.png) | ![Clients](docs/phone-clients.png) |

## Run it

```sh
cargo run -p time-invoices                       # from the PeroxIDE repository
cargo run -p time-invoices -- --page invoices    # open on a page
cargo test -p time-invoices
```

Or open it in PeroxIDE (*File › Open Sample…* on any system, including Android) and press
Run. On Android, Run packages it as an app and installs it.

## How it's made

Every window and part was made in PeroxIDE's form designer, driven over MCP by an AI agent
(Claude Code); nothing in `ui/` was typed by hand. [BUILDING.md](BUILDING.md) is the record,
including what PeroxIDE gained along the way.

- `ui/main_window.slint`: the window: the navigation (AdaptiveNav), five pages, the sheet,
  the toast. Every size-dependent value is written `root.compact ? phone : desktop`, so the
  designer's Wide and Compact buttons show and edit both.
- `ui/parts/`: AdaptiveNav (from the palette's Responsive section), ActionButton, Card,
  StatTile, Pill, Chip, Field, EntryRow, InvoiceRow, ClientRow, LineRow, BarChart.
- `src/store.rs`: the SQLite store; `src/money.rs`: amounts, rates, percentages and
  durations; `src/invoice_pdf.rs`: the invoice as a PDF (perox-ui's `pdf`);
  `src/csvio.rs`: CSV export; `src/sample.rs`: the sample data; `src/main.rs`: the
  window's handlers.
