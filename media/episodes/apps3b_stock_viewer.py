"""Data and Lists, Part 2: Live Data from the Internet.

The Stock Viewer sample (examples/stock-viewer): a tour of its window in the designer,
running it (Apple, then Microsoft: the quote, a chart of closing prices, the daily
history), then how it fetches without the window freezing (a thread, and
upgrade_in_event_loop to hand the result back), and how the chart is drawn (a Path
element, its commands made in chart.rs). Made off camera from the sample's files, into
the neutral work folder, and built once so the build on camera is quick.
"""
import os

TITLE = "Data and Lists"
PART = "Part 2 · Live Data from the Internet"
NEXT = "Next: Part 3 · The Same App, Restyled"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "stock_viewer — PeroxIDE"
APP_TITLE = ["Stock Viewer"]
FORM = "ui/main_window.slint"
CODE = "src/main.rs"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Rust GUI: Live Data from the Internet, Part 2 of Data and Lists (PeroxIDE Tutorial)",
    "summary": "Part 2 of a set of videos on apps that work with data, in Rust. We look at Stock Viewer, one of "
               "PeroxIDE's sample apps: it looks up a stock's quote and history on the internet and draws a chart. "
               "We see its window in the form designer, use it, and look at how it fetches data on a thread, so the "
               "window never freezes, and how the chart is drawn. "
               "We use PeroxIDE, a free Rust editor with a form designer built in.",
    "tags": ["rust", "rust gui", "rust tutorial", "slint", "threads", "http", "charts", "stock viewer",
             "programming for beginners", "PeroxIDE"],
}

_SAMPLE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "examples", "stock-viewer")
_SDK = "/Users/Shared/peroxide-src/crates"
_CARGO = f'''[package]
name = "stock_viewer"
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


SETUP = [
    ("view.zoom", {"factor": 1.0}),
    ("project.new", {"path": "{WORK}/stock_viewer", "template": "starter"}),
    ("file.write", {"path": "Cargo.toml", "text": _CARGO}),
    _write("ui/main_window.slint"), _write("ui/app.slint"), _write("ui/about_dialog.slint"),
    _write("src/main.rs"), _write("src/data.rs"), _write("src/chart.rs"), _write("src/format.rs"),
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


SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome back to Data and Lists! I'm Rivet. "
            "Last time, our list was kept in the program. This time, the data comes live, from the internet. "
            "And while it's on its way, the window mustn't freeze."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust, with a designer for windows built in. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.8), ("website", 9.0), ("at", 7.3), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.0)]},
    {"chapter": "Stock Viewer",
     "say": "This is Stock Viewer, one of the sample apps that come with PeroxIDE. It looks up a company's shares. "
            "Its window was made in the designer, just like ours: a box for the ticker, a range, a Look Up button, and a spinner.",
     "do": [("at", 0.6), ("point", "designer.window", 3.4), ("at", 10.8), ("point", "designer.element.#0.0", 3.6)]},
    {"say": "Under them, the quote, and the company. Then a chart of closing prices, the daily history in a table, and some links.",
     "do": [("at", 0.0), ("point", "designer.element.#0.2", 2.8), ("at", 3.2), ("point", "designer.element.#0.3", 1.8),
            ("at", 5.2), ("point", "designer.element.#0.4", 3.0)]},
    {"chapter": "Looking up a stock",
     "say": "Let's run it, and look up Apple. Its ticker is A A P L.",
     "do": [("at", 1.0), *run()]},
    {"say": "Into the box, A A P L, and Enter.",
     "do": [("at", 0.0), ("app_click_el", "ticker_edit"), ("app_type", "AAPL", 5), ("at", 2.2), ("app_key", "Return")]},
    {"say": "While it fetches, the spinner turns, and the window keeps working. And here it is: the price, today's change, "
            "a chart of the last six months, and the history, day by day.",
     "do": [("at", 0.4), ("app_point_el", "busy", 1.6), ("at", 5.8), ("app_zoom_el", "quote_box", 1.5, 2.4, True),
            ("at", 8.4), ("app_zoom_el", "chart_box", 1.4, 2.0, True), ("at", 10.4), ("app_point_el", "history_box", 2.4)]},
    {"say": "Let's try another: Microsoft, M S F T.",
     "do": [("at", 0.0), ("app_click_el", "ticker_edit"), ("app_key", "End"), *[("app_key", "Backspace")] * 4,
            ("app_type", "MSFT", 5), ("app_key", "Return"), ("at", 4.6), ("app_zoom_el", "chart_box", 1.4, 3.0, True)]},
    {"say": "Live data, in a window that never froze. Let's close it, and see how that works.",
     "do": [("at", 0.4), ("happy", 1.4), ("at", 3.5), *stop()]},
    {"chapter": "Fetching without freezing",
     "say": "The window has one thread: one line of work, which draws it, and answers clicks. "
            "If that thread waited for the internet, the window would freeze. So look up starts a second thread.",
     "do": [("at", 1.0), ("mouse", "explorer.src/main.rs", True), ("cmd", "file.open", {"path": CODE}),
            ("cmd", "editor.goto_line", {"path": CODE, "line": 60, "column": 1}),
            ("cmd", "editor.goto_line", {"path": CODE, "line": 38, "column": 1}), ("at", 9.6), ("point", (38, 5, 47), 1.6),
            ("at", 11.0), ("cmd", "editor.goto_line", {"path": CODE, "line": 49, "column": 1}), ("point", (49, 9, 34), 3.0)]},
    {"say": "On that thread, fetch goes to the internet, and waits. When the answer comes, upgrade in event loop "
            "hands it back to the window's own thread, which shows it.",
     "do": [("at", 1.0), ("cmd", "editor.goto_line", {"path": CODE, "line": 50, "column": 1}), ("point", (50, 13, 49), 3.0),
            ("at", 5.4), ("cmd", "editor.goto_line", {"path": CODE, "line": 57, "column": 1}), ("point", (57, 13, 62), 4.0)]},
    {"chapter": "Drawing the chart",
     "say": "And the chart? It's a Path element, from the palette, inside a rectangle. "
            "The code in chart dot r s turns the prices into drawing commands for it: a line through every closing price.",
     "do": [("at", 0.6), *[("cmd", "file.open", {"path": FORM}), ("cmd", "designer.view", {"path": FORM, "mode": "design"})],
            ("at", 1.8), ("select", "chart_line"), ("at", 6.6), ("cmd", "file.open", {"path": "src/chart.rs"}),
            ("at", 7.4), ("point", (10, 1, 50), 4.6)]},
    {"chapter": "Recap",
     "say": "Let's recap. Fetching from the internet takes time, so it runs on a thread of its own. "
            "When it's done, upgrade in event loop gives the result back to the window. "
            "And a Path element can draw anything, from commands the code makes."},
    {"say": "In part three, we'll see the same app, restyled: dark, with rounded cards, a sidebar, and a filled chart. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 8.4), ("website", 4.4), ("at", 8.8), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.4), ("at", 12.4), ("wave", 3.0)],
     "pause": 1.5},
]
