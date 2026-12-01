"""Data and Lists, Part 3: The Same App, Restyled.

The Stock Dashboard sample (examples/stock-dashboard): Stock Viewer's data, redesigned
the way Slint apps usually look. Its four parts, each a component made in the designer
(a card, a stat tile, a row of pills, a watchlist row), and the window built from them;
then running it: the watchlist with live prices, NVIDIA, a year's chart, Microsoft.
Made off camera from the sample's files and built once.

Click targets in the app (fractions of its 1180 x 848 window, from a frame of it):
watchlist rows at x 0.11, y 0.184 (AAPL), 0.252 (MSFT), 0.321 (NVDA); the 1Y pill at
0.392, 0.153.
"""
import os

TITLE = "Data and Lists"
PART = "Part 3 · The Same App, Restyled"
NEXT = "Next: Drawing and Graphics"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "stock_dashboard — PeroxIDE"
APP_TITLE = ["Stock Dashboard"]
FORM = "ui/main_window.slint"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Rust GUI: The Same App, Restyled, Part 3 of Data and Lists (PeroxIDE Tutorial)",
    "summary": "Part 3 of a set of videos on apps that work with data, in Rust. Stock Dashboard is Stock Viewer "
               "redesigned: dark, with rounded cards, a watchlist and a filled chart. It's built from four parts, "
               "each a component made in PeroxIDE's form designer and dropped onto the window from the palette. "
               "We use PeroxIDE, a free Rust editor with a form designer built in.",
    "tags": ["rust", "rust gui", "rust tutorial", "slint", "components", "dark theme", "dashboard",
             "programming for beginners", "PeroxIDE"],
}

_SAMPLE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "examples", "stock-dashboard")
_SDK = "/Users/Shared/peroxide-src/crates"
_CARGO = f'''[package]
name = "stock_dashboard"
version = "0.1.0"
edition = "2024"

[dependencies]
perox-ui = {{ path = "{_SDK}/perox-ui" }}
slint = "=1.19.0"
serde_json = "1"
ureq = "=3.5.2"
webbrowser = "=1.2.7"

[build-dependencies]
perox-slint = {{ path = "{_SDK}/perox-slint", features = ["build"] }}

[profile.dev.package."*"]
opt-level = 2
'''


def _write(rel):
    return ("file.write", {"path": rel, "text": open(os.path.join(_SAMPLE, rel)).read()})


_FILES = ["ui/slint-project.json", "ui/app.slint", "ui/about_dialog.slint", "ui/main_window.slint",
          "ui/parts/card.slint", "ui/parts/stat_tile.slint", "ui/parts/segmented.slint", "ui/parts/watch_row.slint",
          "ui/images/chart-candlestick.svg", "ui/images/external-link.svg",
          "src/main.rs", "src/data.rs", "src/chart.rs", "src/format.rs"]

SETUP = [
    ("view.zoom", {"factor": 1.0}),
    ("project.new", {"path": "{WORK}/stock_dashboard", "template": "starter"}),
    ("file.write", {"path": "Cargo.toml", "text": _CARGO}),
    *[_write(f) for f in _FILES],
    ("file.save_all", {}),
    ("build.build", {}),
    ("wait_build", {}),
    ("file.open", {"path": FORM}),
    ("designer.view", {"path": FORM, "mode": "design"}),
]


def run(after=0.8):
    return [("mouse", "toolbar.build.run", True), ("keys", "⌘R"), ("cmd", "build.run"), ("wait_app", after)]


def stop():
    return [("mouse", "toolbar.build.stop", True), ("cmd", "build.stop")]


def show(path):
    return [("cmd", "file.open", {"path": path}), ("cmd", "designer.view", {"path": path, "mode": "design"})]


SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome back to Data and Lists! I'm Rivet. "
            "Last time, we fetched live share prices with Stock Viewer. "
            "This time: the same data, in a new look."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust, with a designer for windows built in. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.8), ("website", 9.0), ("at", 7.3), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.0)]},
    {"chapter": "Stock Dashboard",
     "say": "This is Stock Dashboard, another of PeroxIDE's samples. It's Stock Viewer, redesigned the way apps often look today: "
            "dark, with rounded cards, a watchlist down the side, and a filled chart.",
     "do": [("at", 0.6), ("point", "designer.window", 4.0), ("at", 8.9), ("point", "designer.window", 4.6)]},
    {"chapter": "Made of parts",
     "say": "It's built from four parts, and each one is a component: a little window of its own, made in the designer, "
            "that other forms can use. Here's a tile, for one number: a label, and a value, on a rounded panel.",
     "do": [("at", 8.4), *show("ui/parts/stat_tile.slint"), ("at", 10.2), ("point", "designer.window", 4.0)]},
    {"say": "A row of the watchlist: the ticker, the company, the price, and the day's change, in green or red.",
     "do": [("at", 0.2), *show("ui/parts/watch_row.slint"), ("at", 1.0), ("point", "designer.window", 5.0)]},
    {"say": "And once a component is made, it shows up in the palette, and goes onto a window like any other element. "
            "The window is cards, tiles, and rows, laid out together.",
     "do": [("at", 0.4), *show(FORM), ("at", 2.6), ("point", "designer.panel.palette", 3.2), ("at", 6.5), ("point", "designer.window", 3.6)]},
    {"chapter": "Running it",
     "say": "Let's run it. The watchlist fetches every price as it starts.",
     "do": [("at", 0.4), *run(3.0)]},
    {"say": "Apple first. Let's pick NVIDIA, and then a year's chart.",
     "do": [("at", 0.4), ("app_zoom", [0.0, 0.14, 0.24, 0.6], 1.5, 3.0, False), ("at", 2.2), ("app_click", 0.11, 0.321),
            ("at", 3.6), ("app_click", 0.392, 0.153)]},
    {"say": "The chart redraws for the year, with the area under the line filled. And Microsoft.",
     "do": [("at", 0.2), ("app_zoom", [0.23, 0.17, 0.75, 0.35], 1.4, 3.2, True), ("at", 3.9), ("app_click", 0.11, 0.252)]},
    {"say": "Same data, same code to fetch it, and a whole new look, made of parts from the designer. Let's close it.",
     "do": [("at", 2.6), ("happy", 1.4), ("at", 6.1), *stop()]},
    {"chapter": "Recap",
     "say": "Let's recap. A component is a part you make once in the designer, and use anywhere, from the palette. "
            "And a good-looking window is mostly a few well-made parts, put together."},
    {"say": "Next, a new set: Drawing and Graphics. We'll draw with the mouse, graph some functions, and animate. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 8.0), ("website", 4.4), ("at", 8.4), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.4), ("at", 12.2), ("wave", 3.0)],
     "pause": 1.5},
]
