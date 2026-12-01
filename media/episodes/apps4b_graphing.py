"""Drawing and Graphics, Part 2: Graphs, in 2D and 3D.

The Graphing Calculator sample (examples/graphing-calculator): a calculator, a 2D graph
of up to three functions, and a 3D surface turned with the mouse. The window and its
parts (a key, a function field) made in the designer; the graph an Image the Rust code
paints with tiny-skia. Run: a calculation, a third function, zooming, the 3D surface
turned. Then the code: redraw, and the surface's 48 x 48 squares, drawn back to front.
Made off camera from the sample's files and built once.

Click targets in the app (fractions of its 1280 x 800 window, from a frame of it): the
expression box 0.17, 0.135; the third function field 0.895, 0.128; the 3D surface pill
0.455, 0.066; the plot's middle 0.66, 0.56.
"""
import os

TITLE = "Drawing and Graphics"
PART = "Part 2 · Graphs, in 2D and 3D"
NEXT = "Next: Part 3 · Animation"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "graphing_calculator — PeroxIDE"
APP_TITLE = ["Graphing Calculator"]
FORM = "ui/main_window.slint"
CODE = "src/main.rs"
PLOT3D = "src/plot3d.rs"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Rust GUI: Graphs in 2D and 3D, Part 2 of Drawing and Graphics (PeroxIDE Tutorial)",
    "summary": "Part 2 of a set of videos on drawing and graphics in Rust. The Graphing Calculator sample: a "
               "scientific calculator, a 2D graph of up to three functions, and a 3D surface you turn with the mouse, "
               "all painted by Rust code onto an Image made in PeroxIDE's form designer. "
               "We use PeroxIDE, a free Rust editor with a form designer built in.",
    "tags": ["rust", "rust gui", "rust tutorial", "slint", "graphing calculator", "3d", "tiny-skia",
             "plotting", "programming for beginners", "PeroxIDE"],
}

_SAMPLE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "examples", "graphing-calculator")
_SDK = "/Users/Shared/peroxide-src/crates"
_CARGO = f'''[package]
name = "graphing_calculator"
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
          "ui/parts/card.slint", "ui/parts/fn_field.slint", "ui/parts/key.slint", "ui/parts/segmented.slint",
          "src/main.rs", "src/expr.rs", "src/plot2d.rs", "src/plot3d.rs"]

SETUP = [
    ("view.zoom", {"factor": 1.0}),
    ("project.new", {"path": "{WORK}/graphing_calculator", "template": "starter"}),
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


def drag_x(x0, x1, y, n=12):
    return [(x0 + (x1 - x0) * i / n, y) for i in range(n + 1)]


SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome back to Drawing and Graphics! I'm Rivet. "
            "Last time, we drew with the mouse. This time, the code draws: graphs, in 2D and 3D."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust, with a designer for windows built in. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.8), ("website", 9.0), ("at", 7.3), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.0)]},
    {"chapter": "Graphing Calculator",
     "say": "This is Graphing Calculator, another of PeroxIDE's samples. A calculator on the left, "
            "and on the right, a graph of up to three functions.",
     "do": [("at", 3.9), ("point", "designer.element.calc", 2.0), ("at", 6.0), ("point", "designer.element.graph", 3.0)]},
    {"say": "The graph is an Image element, like our sketch pad's canvas. The Rust code paints it, "
            "and a touch area on top takes the mouse.",
     "do": [("at", 0.6), ("point", "designer.element.plot", 4.0), ("at", 6.1), ("select", "plot_touch")]},
    {"say": "Each key is a part, made in the designer: its colours come from its role, digit, operator, or function.",
     "do": [("at", 0.4), *show("ui/parts/key.slint"), ("at", 1.4), ("point", "designer.window", 5.0)]},
    {"chapter": "Running it",
     "say": "Let's run it.",
     "do": [("at", 0.2), *show(FORM), *run(1.0)]},
    {"say": "First, a sum: five factorial, over two pi. And Enter.",
     "do": [("at", 0.6), ("app_click", 0.17, 0.135), ("app_type", "5!/(2π)", 4), ("at", 5.3), ("app_key", "Return"),
            ("at", 5.6), ("app_zoom", [0.01, 0.03, 0.25, 0.17], 1.5, 2.0, False)]},
    {"say": "Now a third function: x cubed, over ten. The green curve draws as we type.",
     "do": [("at", 0.4), ("app_click", 0.895, 0.128), ("app_type", "x^3/10", 4),
            ("at", 5.0), ("app_zoom", [0.27, 0.15, 0.99, 0.97], 1.2, 2.4, False)]},
    {"say": "Scroll to zoom out, and drag to look around.",
     "do": [("at", 0.0), ("app_scroll", 0.66, 0.56, -120), ("at", 1.5),
            ("app_drag", drag_x(0.62, 0.74, 0.6), 1.2)]},
    {"chapter": "In 3D",
     "say": "And now, the 3D surface: z, a function of x and y. Drag to turn it.",
     "do": [("at", 1.2), ("app_click", 0.455, 0.066), ("at", 5.2), ("app_drag", drag_x(0.56, 0.76, 0.62, 16), 1.8)]},
    {"say": "Every frame of that is painted by Rust. Let's close it, and see how.",
     "do": [("at", 0.0), ("app_drag", drag_x(0.74, 0.62, 0.5, 12), 1.4), ("at", 3.2), *stop()]},
    {"chapter": "The code",
     "say": "In main dot r s, redraw makes a canvas the size of the graph. In 2D, it parses each function, and draws them. "
            "In 3D, it draws the surface.",
     "do": [("at", 0.4), ("cmd", "file.open", {"path": CODE}), ("cmd", "editor.goto_line", {"path": CODE, "line": 100, "column": 1}),
            ("cmd", "editor.goto_line", {"path": CODE, "line": 68, "column": 1}),
            ("at", 2.2), ("cmd", "editor.goto_line", {"path": CODE, "line": 73, "column": 1}), ("point", (73, 9, 57), 3.0), ("at", 5.5), ("cmd", "editor.goto_line", {"path": CODE, "line": 85, "column": 1}), ("point", (85, 25, 58), 2.2), ("at", 7.8), ("cmd", "editor.goto_line", {"path": CODE, "line": 92, "column": 1}), ("point", (92, 13, 81), 1.6), ("at", 9.4), ("cmd", "editor.goto_line", {"path": CODE, "line": 95, "column": 1}), ("point", (95, 17, 91), 2.6)]},
    {"say": "The surface, in plot three d dot r s, is forty-eight by forty-eight little squares, each one lit, and coloured by its height. "
            "They're sorted, and painted from the back to the front, so the nearer ones cover the ones behind.",
     "do": [("at", 0.4), ("cmd", "file.open", {"path": PLOT3D}), ("cmd", "editor.goto_line", {"path": PLOT3D, "line": 1, "column": 1}),
            ("at", 2.6), ("cmd", "editor.goto_line", {"path": PLOT3D, "line": 45, "column": 1}), ("point", (45, 1, 17), 3.0), ("at", 8.0), ("cmd", "editor.goto_line", {"path": PLOT3D, "line": 250, "column": 1}),
            ("point", (250, 5, 48), 4.0)]},
    {"chapter": "Recap",
     "say": "Let's recap. A graph is an image the code paints: a few hundred lines, with a drawing library. "
            "Redraw it whenever something changes, and the mouse can pan it, zoom it, and turn it."},
    {"say": "In part three: animation, with Barista, a coffee machine whose cups fill as it brews. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 6.4), ("website", 4.4), ("at", 6.8), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.4), ("at", 10.4), ("wave", 3.0)],
     "pause": 1.5},
]
