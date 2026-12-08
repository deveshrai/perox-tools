# Building Time & Invoices with PeroxIDE

How this sample was made: by an AI agent (Claude Code) driving PeroxIDE over its MCP
server, with the IDE's own commands, the ones its palette, inspector and menus run. The
brief: a production-ready time-tracking and invoicing app for freelancers, modern and good
looking, responsive from a phone to a desktop, with PDF invoices and printing, every form
made in the designer.

The whole UI is described in two scripts that only call designer commands:
[`tests/sample-builder/time_invoices_parts.py`](../../tests/sample-builder/time_invoices_parts.py)
and [`time_invoices_main.py`](../../tests/sample-builder/time_invoices_main.py), on top of
[`builder.py`](../../tests/sample-builder/builder.py). Run against a fresh PeroxIDE, they
make `ui/` again from nothing in about a minute and a half (12 parts, 327 elements in the
window).

## 1. Project and look

```
project.new         { path: "…/time-invoices", template: "empty" }
designer.app_style  { path: "ui/main_window.slint", style: "fluent", color_scheme: "light" }
```

## 2. The parts (New Component)

Twelve parts, each `form.new { kind: "component" }`, emptied, then built with the
designer's commands. For example the invoice row, its data type and its look:

```
designer.declare_struct   { path: "ui/parts/invoice_row.slint", name: "InvoiceItem",
                            fields: [["id","int"], ["number","string"], ["client","string"], …] }
designer.declare_property { name: "item", type: "InvoiceItem", default: "{ … a sample row … }" }
designer.declare_callback { name: "clicked", params: [["id","int"]] }
designer.add_widget       { parent: "#", kind: "TouchArea", id: "inv_area" }
designer.set_handler      { widget: "inv_area", event: "clicked", code: "root.clicked(root.item.id);" }
designer.add_widget       { parent: "#0.1.1", kind: "Pill", props: { text: "root.item.status", tint: "root.item.tint" } }
designer.set_property     { widget: "#", name: "background",
                            value: "root.item.selected ? #eef2ff : inv_area.has-hover ? #f6f7fb : transparent" }
```

The navigation is the palette's ready-made **AdaptiveNav** (`designer.add_widget { kind:
"AdaptiveNav" }`): it copies `parts/adaptive_nav.slint` into the project, a sidebar on a wide
window and a tab bar on a narrow one, styled here with its colour properties and the app's
icon.

## 3. The window

- 18 struct fields for the invoice as it prints, ~100 properties and 42 callbacks the
  window shares with Rust;
- 27 Lucide icons from the icon library (`designer.add_icon`);
- a page per navigation entry (`if nav.current == N`), each a ScrollView with a heading
  and its actions;
- per-size values throughout (`padding: root.compact ? 14px : 28px`), and the list and its
  details shown by size (`if !root.compact || !root.inv_open`), so on a phone the details
  open over the list with a back button;
- the sheet for editing (centred on a desktop, at the bottom on a phone), the toast, a
  timer that ticks the running clock, and the date picker.

The defaults are realistic rows, so the designer shows the app as it runs, at both sizes,
before any code exists:

![The dashboard in the designer, at the Compact size](docs/phone-dash.png)

## 4. The code

```
file.write { path: "src/money.rs", … }        // amounts, rates, percentages, durations (tests)
file.write { path: "src/store.rs", … }        // SQLite: clients, projects, time, invoices (tests)
file.write { path: "src/invoice_pdf.rs", … }  // the invoice as a PDF (tests)
file.write { path: "src/csvio.rs", … }        // CSV export (tests)
file.write { path: "src/sample.rs", … }       // sample data (tests)
file.write { path: "src/main.rs", … }         // MainWindowHandlers: 42 methods
build.test {}                                 // 11 passed
build.snapshot { args: ["--page", "invoices"] }   // each page, running, with real data
```

## 5. Look, fix, look again

- **"All time" found nothing.** Dates are kept as text, and chrono's `NaiveDate::MAX` is
  written `+262142-12-31`, which sorts before `2026-…`. A test of the CSV export caught it;
  the store now has its own first and last day.
- **Figures cut off.** The tiles sized themselves to their text, so a sum in two
  currencies (`$5,810.45 + €706`) was elided. The tiles share the row equally now, with your
  currency as the figure and the others in the line under it.
- **A grid kept a column it no longer used.** On a phone the dashboard's chart and the
  invoices waiting were placed in one column, but the grid still kept room for the second
  one the wide layout uses. They span both columns there now (`colspan: root.compact ? 2 : 1`).
- **Hidden buttons still took room.** `visible: false` keeps an element's place in a
  layout, so a row of actions had gaps. Buttons that come and go are `if` elements.
- **Cards stretched what was in them** to the height of their row; their content starts at
  the top now.

## Tools added for this

| Gap | Now |
|---|---|
| No way to make a PDF | `perox_ui::pdf`: pages of text (real, selectable fonts: Noto Sans built in, any TrueType added, only the characters used kept), lines, rounded boxes, pictures with transparency and links; text measuring and wrapping |
| No way to hand a file to the system | `perox_ui::system`: `open` (a file in its app, a web or `mailto:` link), `reveal` (in the file manager), `print` (the system's print dialog) |
| Apps had to pin the `image` crate perox-ui uses | `perox_ui::image` re-exports it |
| AdaptiveNav had the style's colours only | `sidebar-background`, `sidebar-foreground`, `selected-background`, `selected-foreground`, `accent`, `logo` and `subtitle` |
| `designer.set_handler` with a Rust method lost a part's event parameters (AdaptiveNav's `page-changed(index)`) | It reads them from the part's declaration, as the inspector does |
| Removing an element left its `std-widgets.slint` import behind | Imports nothing uses any more are dropped |
| Building a form from a description | `tests/sample-builder/builder.py`: a tree of elements, built with designer commands; a property that uses an element added later is set once that's there |
