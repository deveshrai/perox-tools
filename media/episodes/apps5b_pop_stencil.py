"""Heavier Work, Part 2: An AI Model, in Rust.

The Pop Stencil sample (examples/pop-stencil): give it a photo, and a small AI model
(U2-Net-p, run in pure Rust with tract) finds the subject; the subject becomes pop art,
then stencils. Run: a labrador (CC0, Wikimedia Commons) opened, the subject found on
another thread, the pop art, the Electric palette, a 2 x 2 grid, the stencils. The code:
loading and running the model. The last episode of the app series.
Made off camera from the sample's files and built once (tract takes a while).

Click targets in the app (fractions of its 1280 x 820 window, from a frame of it):
Open a picture 0.125, 0.117; Electric 0.125, 0.265; 2 x 2 grid 0.178, 0.781; the view
tabs at y 0.052: Original 0.309, Subject 0.39, Pop art 0.471, Stencils 0.553.
"""
import os

TITLE = "Heavier Work"
PART = "Part 2 · An AI Model, in Rust"
NEXT = "Now, make something of your own"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "pop_stencil — PeroxIDE"
APP_TITLE = ["Pop Stencil"]
FORM = "ui/main_window.slint"
CODE = "src/main.rs"
MODEL = "src/model.rs"
PHOTO = "{WORK}/pop_stencil/photos/labrador.jpg"

SAY_AS = {"PeroxIDE": "peroxide", "U2-Net": "U squared net"}

YOUTUBE = {
    "title": "Rust GUI: An AI Model in Rust, Part 2 of Heavier Work (PeroxIDE Tutorial)",
    "summary": "Part 2 of a set of videos on apps that do heavy work, in Rust. Pop Stencil finds the subject of a "
               "photo with a small AI model run in pure Rust (tract), on its own thread, then turns it into pop art "
               "and stencils. The window was made in PeroxIDE's form designer. "
               "Photo: a labrador retriever by Dktue, CC0, Wikimedia Commons. "
               "We use PeroxIDE, a free Rust editor with a form designer built in.",
    "tags": ["rust", "rust gui", "rust tutorial", "slint", "ai", "onnx", "tract", "image processing",
             "pop art", "programming for beginners", "PeroxIDE"],
}

_HERE = os.path.dirname(os.path.abspath(__file__))
_SAMPLE = os.path.join(_HERE, "..", "..", "examples", "pop-stencil")
_SDK = "/Users/Shared/peroxide-src/crates"
_CARGO = f'''[package]
name = "pop_stencil"
version = "0.1.0"
edition = "2024"

[dependencies]
perox-ui = {{ path = "{_SDK}/perox-ui" }}
slint = "=1.19.0"
image = {{ version = "=0.25.10", default-features = false, features = ["png", "jpeg", "webp", "gif", "bmp"] }}
tract-onnx = "=0.23.11"
visioncortex = "=0.9.3"
ureq = "=3.5.2"
sha2 = "=0.10.9"

[build-dependencies]
perox-slint = {{ path = "{_SDK}/perox-slint", features = ["build"] }}

[profile.dev]
opt-level = 1

[profile.dev.package."*"]
opt-level = 2
'''


def _write(rel):
    return ("file.write", {"path": rel, "text": open(os.path.join(_SAMPLE, rel)).read()})


_FILES = ["ui/slint-project.json", "ui/app.slint", "ui/about_dialog.slint", "ui/main_window.slint",
          *[f"ui/parts/{p}" for p in sorted(os.listdir(os.path.join(_SAMPLE, "ui", "parts")))],
          "src/main.rs", "src/model.rs", "src/pop.rs", "src/svg.rs"]

SETUP = [
    ("view.zoom", {"factor": 1.0}),
    ("project.new", {"path": "{WORK}/pop_stencil", "template": "starter"}),
    ("file.write", {"path": "Cargo.toml", "text": _CARGO}),
    *[("copy_file", {"from": os.path.join(_HERE, "data", "photos", f), "to": "{WORK}/pop_stencil/photos/" + f})
      for f in ("boxer.jpg", "labrador.jpg")],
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


def goto(path, line):
    return ("cmd", "editor.goto_line", {"path": path, "line": line, "column": 1})


STAGE = [0.27, 0.09, 0.72, 0.89]

SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome back to Heavier Work! I'm Rivet. "
            "Last time, we kept a window working while it counted files. This time, the heavy work is an AI model."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust, with a designer for windows built in. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.8), ("website", 9.0), ("at", 7.3), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.0)]},
    {"chapter": "Pop Stencil",
     "say": "This is Pop Stencil, the last of PeroxIDE's samples. Give it a photo, and it finds the subject, "
            "turns it into pop art, and then into stencils you can cut and spray.",
     "do": [("at", 3.9), ("point", "designer.element.sidebar", 2.8), ("at", 6.9), ("point", "designer.element.stage", 3.4)]},
    {"say": "The sidebar is made of parts from the designer: a pop button, colour chips, sliders, and toggles.",
     "do": [("at", 3.2), ("point", "designer.element.open_button", 1.1), ("at", 4.3), ("point", "designer.element.chips", 0.9),
            ("at", 5.2), ("point", "designer.element.sens_row", 1.8)]},
    {"chapter": "Finding the subject",
     "say": "Let's run it, and open a picture: a labrador.",
     "do": [("at", 0.2), *run(1.0), ("app_click", 0.125, 0.117), ("app_open_file", PHOTO)]},
    {"say": "Finding the subject is the AI model's job. It runs on a thread of its own, so the window stays free while it thinks.",
     "do": [("at", 0.0), ("app_zoom", STAGE, 1.2, 3.0, False)]},
    {"say": "And there it is: the dog, cut out from the garden, in four tones, in the Marilyn colours.",
     "do": [("at", 0.0), ("app_zoom", STAGE, 1.25, 5.0, False)]},
    {"say": "Here's what the model found: the dog, with everything else dimmed.",
     "do": [("at", 0.0), ("app_click", 0.39, 0.052), ("at", 1.4), ("app_zoom", STAGE, 1.2, 2.6, False)]},
    {"say": "Back to the pop art, in the Electric colours. And a grid of four, like the famous prints.",
     "do": [("at", 0.0), ("app_click", 0.471, 0.052), ("at", 0.8), ("app_click", 0.125, 0.265),
            ("at", 2.6), ("app_click", 0.178, 0.781), ("at", 4.0), ("app_zoom", STAGE, 1.2, 3.0, False)]},
    {"say": "And the stencils: one sheet for each colour, in the order you'd spray them.",
     "do": [("at", 0.0), ("app_click", 0.553, 0.052), ("at", 1.6), ("app_zoom", STAGE, 1.2, 3.6, False)]},
    {"say": "Let's close it, and see the AI part.",
     "do": [("at", 0.0), ("happy", 1.2), ("at", 0.8), *stop()]},
    {"chapter": "The model",
     "say": "It's in model dot r s. The model is U2-Net, a small one, under five megabytes, downloaded the first time it's needed. "
            "tract, a library written in Rust, loads it.",
     "do": [("at", 0.6), ("cmd", "file.open", {"path": MODEL}), goto(MODEL, 140), goto(MODEL, 16), ("at", 2.2),
            ("point", (16, 1, 99), 3.4), ("at", 8.8), goto(MODEL, 104), ("point", (104, 9, 39), 3.0)]},
    {"say": "And mask runs it on a picture: in goes the photo, out comes how sure it is, for each pixel, that it's the subject.",
     "do": [("at", 0.2), goto(MODEL, 114), ("point", (114, 5, 70), 2.4), ("at", 2.5), goto(MODEL, 131), ("point", (131, 13, 38), 3.4)]},
    {"say": "In main dot r s, opening a picture is one background run, like last time's: the model on its own thread, "
            "and the result back to the window.",
     "do": [("at", 0.6), ("cmd", "file.open", {"path": CODE}), goto(CODE, 270), goto(CODE, 249), ("at", 1.8), goto(CODE, 249),
            ("point", (249, 5, 31), 3.6)]},
    {"chapter": "Recap",
     "say": "Let's recap. An AI model is a file, and a library like tract runs it, in Rust, with no Python and no server. "
            "Heavy work goes on its own thread, and the window never waits."},
    {"say": "And that's the end of the series! You've made windows, lists, live data, drawings, editors, and heavy work. "
            "Now, make something of your own. If you haven't yet, download PeroxIDE. Thanks for watching, and see you next time!",
     "do": [("at", 10.8), ("website", 4.4), ("at", 11.2), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.4), ("at", 13.7), ("wave", 3.0)],
     "pause": 1.5},
]
