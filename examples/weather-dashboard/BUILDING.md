# Building Weather with PeroxIDE

How this sample was made: by an AI agent (Claude Code) driving PeroxIDE over MCP, with the
IDE's own commands. The brief: current conditions, a 7-day forecast, saved cities,
weather alerts, JSON APIs and background refresh, with the stretch goals of a radar view,
airport weather and historical comparisons. It had to look modern, and every form had to
be made in the designer.

It came second, after [Expense Tracker](../expense-tracker/BUILDING.md), and used the tools
added there: the icon library (38 Lucide icons), `designer.declare_struct` for the rows,
`add_widget { header }` for lists in ListViews, and two-way bindings for the settings.

## 1. The parts

`form.new { kind: "component" }` for each, then the designer's commands.

**WeatherIcon** maps a kind of weather (0–11) to an icon and a colour. The twelve icons
came from the library, and the form chooses among them:

```
designer.add_icon   { path: "ui/parts/weather_icon.slint", name: "cloud-lightning" }   … twelve
designer.add_widget { parent: "#", kind: "Image", id: "glyph",
                      props: { source: "root.kind == 0 ? @image-url(\"images/sun.svg\") : (root.kind == 1 ? …)",
                               colorize: "root.kind == 0 ? #fbbf24 : (…)" } }
```

**DayRow** draws a day's range on the week's scale: a track, a gradient bar from `lo` to
`hi` (fractions), and a dot for now, `if root.day.now >= 0`. **MetarCard** lays out the
decoded report in a `GridLayout` (`row`, `col` on each Text). The others: **Panel** (a
frosted card with `@children`), **CityRow**, **HourCell**, **Tile**, **AlertRow**,
**Tabs**, **YearBar**.

## 2. The window

The sidebar (search, its results as a `for`, the saved places in a ListView, the status
line and a refresh button) and the main area. The main area's background is
`@linear-gradient(170deg, root.sky_top 0%, root.sky_bottom 100%)`, with both colours set by
the code for the weather. Its five pages each sit in `if root.page == N`, picked with the
Tabs part bound both ways to `root.page`:

- **Overview**: the hero, the alerts (a ListView, so long official alerts scroll), the
  hourly panel (a `Path` line over a strip of HourCells) and the week beside a 2 × 3 grid of
  Tiles;
- **Radar**: an `Image` the code fills, a pin, zoom buttons, the attribution, and play and
  a Slider below;
- **Airports**, **History** (a `for` of YearBars and two `Path` lines) and **Settings**
  (Tabs as segmented controls, Switches).

The lists' defaults are sample rows, so the designer showed each page as it would run
before any code existed (below).

![In the designer](docs/designed-form.png)

## 3. The code

```
file.write { path: "tests/fixtures/…" }   // saved answers from the services, for the tests
file.write { path: "src/api.rs", … }      // URLs and parsing (tests)
file.write { path: "src/wx.rs", … }       // codes, units, summary, warnings, lines (tests)
file.write { path: "src/radar.rs", … }    // tiles, darkening, compositing (tests)
file.write { path: "src/prefs.rs", … }    // settings and cache (tests)
file.write { path: "src/main.rs", … }     // handlers, threads, timers
build.build {}                            // built the first time
build.test {}                             // 5 passed, after one wrong expectation in a test
build.snapshot { args: ["--page", "radar"], delay_ms: 45000 }   // each page, live
```

Network calls run on threads. What they fetch goes into one `Arc<Mutex<Shared>>`, and the
window is drawn from it on the UI thread (`upgrade_in_event_loop`), since Slint's values
can't cross threads. Each search and radar load carries a number, so a slow answer is
dropped once a newer one has started. Three `slint::Timer`s run the background work: the
refresh, the clocks, and the radar's frames.

## 4. Look, fix, look again

- The radar map came back covered in "API KEY REQUIRED": CARTO's dark map tiles now need a
  key. The map is now OpenStreetMap's, darkened in the code (brightness inverted and
  dimmed, tinted slate), with OpenStreetMap's attribution.
- Two long NOAA alerts made the top row tall enough to push the page off the window. The
  row now has a fixed height, and the alerts are in a ListView.
- The page was a little taller than the window: the big temperature went from 104 to 76
  points, and the day rows and panel spacing were tightened.
- The TAF line read "TAF TAF KSFO …"; visibility read "4.97 mi" (8000 m); both fixed.

No new gaps in PeroxIDE turned up this time; the ones Expense Tracker found had already
been fixed.
