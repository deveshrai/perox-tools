"""Drawing and Graphics, Part 1: A Canvas to Draw On.

A new app from the Drawing template: a row of colour swatches, a brush slider and
buttons, over a canvas (an Image the Rust code paints, with a TouchArea for the mouse).
Run it and draw; then add a "Straight lines" check box in the designer, expose its
checked property, and three lines of Rust make each stroke straight while it's ticked.

Click targets in the app (fractions of its 820 x 560 window, from a frame of it):
swatches at y 0.039, x 0.027 black, 0.071 blue, 0.115 green, 0.159 yellow, 0.202 red,
0.246 purple; the brush slider's knob at 0.354, 0.043 (track to 0.5); Undo at 0.776,
0.043; the canvas from 0.01 to 0.99 across, 0.086 to 0.985 down. The check box goes in
after the slider.
"""
import math

TITLE = "Drawing and Graphics"
PART = "Part 1 · A Canvas to Draw On"
NEXT = "Next: Part 2 · Graphs, in 2D and 3D"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "sketch_pad — PeroxIDE"
APP_TITLE = ["Sketch Pad", "Sketch Pad"]
FORM = "ui/main_window.slint"
CODE = "src/main.rs"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Rust GUI: A Canvas to Draw On, Part 1 of Drawing and Graphics (PeroxIDE Tutorial)",
    "summary": "Part 1 of a set of videos on drawing and graphics in Rust. We make a sketch pad from PeroxIDE's "
               "Drawing template, draw on it with the mouse, then add a Straight lines option: a check box from the "
               "form designer's palette, and three lines of Rust. "
               "We use PeroxIDE, a free Rust editor with a form designer built in.",
    "tags": ["rust", "rust gui", "rust tutorial", "slint", "drawing", "canvas", "tiny-skia", "mouse",
             "programming for beginners", "PeroxIDE"],
}

SETUP = [
    ("view.zoom", {"factor": 1.0}),
]


def run(after=0.8):
    return [("mouse", "toolbar.build.run", True), ("keys", "⌘R"), ("cmd", "build.run"), ("wait_app", after)]


def stop():
    return [("mouse", "toolbar.build.stop", True), ("cmd", "build.stop")]


def wave(x0, x1, y, amp, n=28):
    return [(x0 + (x1 - x0) * i / n, y + amp * math.sin(i / n * 2.5 * math.pi)) for i in range(n + 1)]


def circle(cx, cy, r, n=30):
    ry = r * 820 / 560          # round on screen
    return [(cx + r * math.cos(-math.pi / 2 + 2 * math.pi * i / n), cy + ry * math.sin(-math.pi / 2 + 2 * math.pi * i / n))
            for i in range(n + 1)]


def wobbly(a, b, n=14, w=0.025):
    """A hand-drawn, wobbly line from a to b."""
    pts = []
    for i in range(n + 1):
        t = i / n
        off = w * math.sin(t * 3 * math.pi) if 0 < i < n else 0.0
        pts.append((a[0] + (b[0] - a[0]) * t + off * 0.6, a[1] + (b[1] - a[1]) * t + off))
    return pts


A, B, C = (0.20, 0.88), (0.36, 0.52), (0.52, 0.88)

SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome to a new set: Drawing and Graphics! I'm Rivet. "
            "In this set, we draw: with the mouse, with maths, and with animation. First, an app you draw on with the mouse."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust, with a designer for windows built in. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.8), ("website", 9.0), ("at", 7.3), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.0)]},
    {"chapter": "The Drawing template",
     "say": "File, New App, and this time, the Drawing template. We'll call it sketch pad.",
     "do": [("at", 0.4), ("mouse", "menu.File", True), ("cmd", "demo.new_app", {"template": "drawing"}),
            ("at", 3.6), ("cmd", "demo.new_app", {"close": True}),
            ("cmd", "project.new", {"path": "{WORK}/sketch_pad", "template": "drawing"})]},
    {"say": "At the top, a row: six colour swatches, a slider for the brush size, then Undo, Clear, and Save. "
            "Under it, the canvas: an image that the Rust code draws, with a touch area on it, for the mouse.",
     "do": [("at", 0.4), ("point", "designer.element.#0.0", 7.0), ("at", 8.6), ("point", "designer.element.#0.1", 5.0)]},
    {"chapter": "Drawing",
     "say": "Let's run it, and draw.",
     "do": [("at", 0.2), *run(1.0)]},
    {"say": "A wave, in blue. Then red, a bigger brush, and a sun.",
     "do": [("at", 0.2), ("app_drag", wave(0.08, 0.55, 0.45, 0.12), 1.6),
            ("at", 2.3), ("app_click", 0.202, 0.039), ("at", 3.3), ("app_drag", [(0.354, 0.043), (0.40, 0.043), (0.44, 0.043)], 0.8),
            ("at", 4.6), ("app_drag", circle(0.78, 0.34, 0.08), 2.0)]},
    {"say": "Undo takes away the last stroke. And back again, in purple.",
     "do": [("at", 0.0), ("app_click", 0.776, 0.043), ("at", 2.6), ("app_click", 0.246, 0.039),
            ("at", 3.6), ("app_drag", circle(0.78, 0.34, 0.08), 2.0)]},
    {"say": "Lines by hand are never quite straight. Let's add a setting for that. We'll close it.",
     "do": [("at", 0.0), ("app_drag", wobbly(A, B), 1.4), ("at", 5.6), *stop()]},
    {"chapter": "Straight lines",
     "say": "From the palette, a CheckBox, into the top row, after the slider. We'll call it straight, and its text: Straight lines.",
     "do": [("at", 0.6), ("drag_widget", "CheckBox", "#0.0", {"index": 3, "id": "straight"}),
            ("at", 7.2), ("type_prop", "straight", "text", "Straight lines", 12)]},
    {"say": "Its checked property, exposed to the code, as straight.",
     "do": [("at", 0.6), ("expose", "straight", "checked", "straight")]},
    {"say": "In main dot r s, stroke to adds a point each time the mouse moves. When straight is ticked, "
            "a stroke keeps only its first point, and the newest one: a straight line between them.",
     "do": [("at", 0.6), ("mouse", "explorer.src/main.rs", True), ("cmd", "file.open", {"path": CODE}),
            ("cmd", "editor.goto_line", {"path": CODE, "line": 88, "column": 1}), ("at", 1.2), ("point", (88, 5, 63), 3.0),
            ("at", 5.0), ("cmd", "editor.goto_line", {"path": CODE, "line": 89, "column": 999}),
            ("type", "\nif ui.get_straight() {", 10), ("type", "\n", 4), ("type", "s.points.truncate(1);", 9),
            ("cmd", "file.save", {"path": CODE})]},
    {"chapter": "Running it",
     "say": "Let's run it again.",
     "do": [("at", 0.2), *run(1.0)]},
    {"say": "Tick Straight lines, and draw a triangle, by hand, wobbles and all. Every side comes out straight.",
     "do": [("at", 0.0), ("app_click_el", "straight", "left"), ("at", 1.0), ("app_click", 0.115, 0.039),
            ("at", 1.6), ("app_drag", wobbly(A, B), 0.9), ("app_drag", wobbly(B, C), 0.9), ("app_drag", wobbly(C, A), 0.9)]},
    {"say": "Take the tick off, and we're back to drawing freely.",
     "do": [("at", 0.0), ("app_click_el", "straight", "left"), ("at", 1.2), ("app_drag", wave(0.58, 0.95, 0.75, 0.08), 2.0)]},
    {"say": "A new setting: one check box from the palette, and three lines of Rust. Let's close it.",
     "do": [("at", 1.0), ("happy", 1.4), ("at", 5.1), *stop()]},
    {"chapter": "Recap",
     "say": "Let's recap. The canvas is an image, painted by the Rust code, with a touch area for the mouse. "
            "Each stroke is a list of points, added as the mouse moves. And changing how the list grows changes what you draw."},
    {"say": "In part two: graphs, in 2D and 3D, with the Graphing Calculator. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 5.8), ("website", 4.4), ("at", 6.2), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.4), ("at", 10.0), ("wave", 3.0)],
     "pause": 1.5},
]
