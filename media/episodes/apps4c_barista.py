"""Drawing and Graphics, Part 3: Animation.

The Barista sample (examples/barista): the touch panel of an espresso machine. Its parts
(a drink tile: a cup of Path layers, a name, a note, a price) and the window made in the
designer, with a Timer that ticks while something moves. Run: a large, strong mocha,
brewed, layer by layer; the code that works out each moment (tick); the steam made five
wisps instead of three, and a latte brewed to see it.
Made off camera from the sample's files and built once.

Click targets in the app (fractions of its 1240 x 881 window, from a frame of it):
drink tiles at y 0.436 (row 1 at 0.25): Latte x 0.468, Mocha 0.898; Large 0.887, 0.651;
the fifth bean 0.617, 0.702; Brew 0.193, 0.917.
"""
import os

TITLE = "Drawing and Graphics"
PART = "Part 3 · Animation"
NEXT = "Next: Heavier Work"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "barista — PeroxIDE"
APP_TITLE = ["Barista", "Barista"]
FORM = "ui/main_window.slint"
CODE = "src/main.rs"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Rust GUI: Animation, Part 3 of Drawing and Graphics (PeroxIDE Tutorial)",
    "summary": "Part 3 of a set of videos on drawing and graphics in Rust. The Barista sample, a coffee machine's "
               "touch panel: pick a drink, press Brew, and watch the cup fill, layer by layer. A Timer from the "
               "form designer's palette calls the Rust code thirty times a second, and the code works out every moment. "
               "We use PeroxIDE, a free Rust editor with a form designer built in.",
    "tags": ["rust", "rust gui", "rust tutorial", "slint", "animation", "timer", "vector paths",
             "programming for beginners", "PeroxIDE"],
}

_SAMPLE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "examples", "barista")
_SDK = "/Users/Shared/peroxide-src/crates"
_CARGO = f'''[package]
name = "barista"
version = "0.1.0"
edition = "2024"

[dependencies]
perox-ui = {{ path = "{_SDK}/perox-ui" }}
slint = "=1.19.0"

[build-dependencies]
perox-slint = {{ path = "{_SDK}/perox-slint", features = ["build"] }}

[profile.dev.package."*"]
opt-level = 2
'''


def _write(rel):
    return ("file.write", {"path": rel, "text": open(os.path.join(_SAMPLE, rel)).read()})


_FILES = ["ui/slint-project.json", "ui/app.slint", "ui/about_dialog.slint", "ui/main_window.slint",
          "ui/parts/card.slint", "ui/parts/drink_tile.slint", "ui/parts/gauge.slint", "ui/parts/segmented.slint",
          "src/main.rs", "src/cup.rs", "src/drinks.rs"]

SETUP = [
    ("view.zoom", {"factor": 1.0}),
    ("project.new", {"path": "{WORK}/barista", "template": "starter"}),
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


def goto(line):
    return ("cmd", "editor.goto_line", {"path": CODE, "line": line, "column": 1})


CUP = [0.02, 0.03, 0.37, 0.80]

SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome back to Drawing and Graphics! I'm Rivet. "
            "We've drawn with the mouse, and with maths. This time: animation."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust, with a designer for windows built in. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.8), ("website", 9.0), ("at", 7.3), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.0)]},
    {"chapter": "Barista",
     "say": "This is Barista, the touch panel of a coffee machine, and another of PeroxIDE's samples. "
            "The machine on the left, then the menu, and the options.",
     "do": [("at", 6.2), ("point", "designer.element.machine", 1.6), ("at", 7.8), ("point", "designer.element.menu_card", 1.0),
            ("at", 8.6), ("point", "designer.element.options", 2.0)]},
    {"say": "Each drink on the menu is a part, made in the designer: a cup, its name, a note, and its price. "
            "The cup is a few Path elements, one for each layer.",
     "do": [("at", 0.4), *show("ui/parts/drink_tile.slint"), ("at", 4.0), ("point", "designer.window", 3.4),
            ("at", 7.6), ("point", "designer.panel.objects", 3.4)]},
    {"say": "And here's what makes it move: a Timer, from the palette. While something is moving, it ticks thirty times a second, "
            "and calls the code.",
     "do": [("at", 0.4), *show(FORM), ("at", 2.0), ("select", "ticker"), ("at", 4.4), ("point", "designer.panel.properties", 4.4)]},
    {"chapter": "Brewing",
     "say": "Let's run it.",
     "do": [("at", 0.2), *run(1.0)]},
    {"say": "Let's have a mocha. Large, and strong. And Brew.",
     "do": [("at", 0.0), ("app_click", 0.898, 0.436), ("at", 1.4), ("app_click", 0.887, 0.651),
            ("at", 2.4), ("app_click", 0.617, 0.702), ("at", 3.6), ("app_click", 0.193, 0.917)]},
    {"say": "The beans grind, and then each layer pours in turn: chocolate, coffee, milk, and cream on top. "
            "The stream takes the colour of what's pouring, and the gauges go down.",
     "do": [("at", 0.0), ("app_zoom", CUP, 1.4, 11.0, False)]},
    {"say": "Done, and steaming. Let's close it, and look at the code.",
     "do": [("at", 2.1), *stop()]},
    {"chapter": "The code",
     "say": "In main dot r s, tick runs on each beat of the timer. It works out how far along the brew is, "
            "and makes each layer's shape for that moment, as drawing commands for its path.",
     "do": [("at", 0.4), ("cmd", "file.open", {"path": CODE}), goto(260), goto(207), ("at", 1.3), ("point", (207, 5, 46), 3.0),
            ("at", 4.5), goto(248), ("point", (248, 9, 55), 2.6), ("at", 7.2), goto(250), ("point", (250, 9, 87), 3.6)]},
    {"say": "The steam is three wavy lines, that sway as time goes by. Let's make it five.",
     "do": [("at", 0.4), goto(210), ("point", (210, 13, 31), 3.0),
            ("at", 5.5), ("cmd", "editor.replace", {"path": CODE, "start_line": 210, "start_column": 29,
                                                    "end_line": 210, "end_column": 30, "text": "5"}),
            ("cmd", "file.save", {"path": CODE})]},
    {"chapter": "Five wisps",
     "say": "Run it again, and brew a latte.",
     "do": [("at", 0.2), *run(1.0), ("app_click", 0.468, 0.436), ("app_click", 0.193, 0.917)]},
    {"say": "Grind, coffee, then the milk, filling the cup from the bottom up. And when it's done, five wisps of steam, swaying.",
     "do": [("at", 0.0), ("app_zoom", CUP, 1.4, 10.0, False)], "pause": 2.0},
    {"say": "One number changed, and the animation follows. Let's close it.",
     "do": [("at", 0.6), ("happy", 1.4), ("at", 3.4), *stop()]},
    {"chapter": "Recap",
     "say": "Let's recap. A Timer calls the code many times a second. Each time, the code works out where everything is, "
            "at that moment, and the window draws it. That's all an animation is."},
    {"say": "Next, a new set: Heavier Work, big jobs, done without freezing the window. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 6.8), ("website", 4.4), ("at", 7.2), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.4), ("at", 10.8), ("wave", 3.0)],
     "pause": 1.5},
]
