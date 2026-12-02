"""A Real Editor, Part 2: JS Pad.

The JS Pad sample (examples/js-pad): a small JavaScript editor with colours, and a
console that runs the code with Boa, a JavaScript engine written in Rust. How colours get
into a text box (they don't: a see-through TextInput over the same text drawn in coloured
pieces); the engine's console. Run: the greeting example, a line added and run, the
console's input line using the file's function, Save As.
Made off camera from the sample's files and built once.

Click targets in the app (fractions of its 1100 x 760 window, menus drawn in the window):
Run 0.97, 0.084; below the last line of code 0.4, 0.58; the console's input line 0.5,
0.935; File 0.018, 0.025, its Save As 0.055, 0.207.
"""
import os

TITLE = "A Real Editor"
PART = "Part 2 · JS Pad"
NEXT = "Next: Data and Lists"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "js_pad — PeroxIDE"
APP_TITLE = ["JS Pad"]
FORM = "ui/main_window.slint"
ENGINE = "src/engine.rs"
JS = "src/js.rs"

SAY_AS = {"PeroxIDE": "peroxide", "JS Pad": "J S Pad", "JavaScript": "Java Script"}

YOUTUBE = {
    "title": "Rust GUI: JS Pad, a JavaScript Editor, Part 2 of A Real Editor (PeroxIDE Tutorial)",
    "summary": "Part 2 of a set of videos on apps that work with files, in Rust. JS Pad, a small JavaScript editor "
               "with syntax colours and a console that runs the code with Boa, a JavaScript engine written in Rust. "
               "How colours get into a text box, and how a Rust app runs JavaScript. "
               "We use PeroxIDE, a free Rust editor with a form designer built in.",
    "tags": ["rust", "rust gui", "rust tutorial", "slint", "javascript", "boa", "code editor",
             "syntax highlighting", "programming for beginners", "PeroxIDE"],
}

_SAMPLE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "examples", "js-pad")
_SDK = "/Users/Shared/peroxide-src/crates"
_CARGO = f'''[package]
name = "js_pad"
version = "0.1.0"
edition = "2024"

[dependencies]
perox-ui = {{ path = "{_SDK}/perox-ui" }}
slint = "=1.19.0"
boa_engine = "=0.22.0"

[build-dependencies]
perox-slint = {{ path = "{_SDK}/perox-slint", features = ["build"] }}

[profile.dev.package."*"]
opt-level = 2
'''


def _write(rel):
    return ("file.write", {"path": rel, "text": open(os.path.join(_SAMPLE, rel)).read()})


_FILES = ["ui/slint-project.json", "ui/app.slint", "ui/about_dialog.slint", "ui/main_window.slint",
          "ui/fonts/OFL.txt", "src/main.rs", "src/engine.rs", "src/examples.rs", "src/js.rs"]

SETUP = [
    ("view.zoom", {"factor": 1.0}),
    ("project.new", {"path": "{WORK}/js_pad", "template": "starter"}),
    ("file.write", {"path": "Cargo.toml", "text": _CARGO}),
    ("copy_file", {"from": os.path.join(_SAMPLE, "ui/fonts/JetBrainsMonoNL-Regular.ttf"),
                   "to": "{WORK}/js_pad/ui/fonts/JetBrainsMonoNL-Regular.ttf"}),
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


SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome back to A Real Editor! I'm Rivet. "
            "Last time, we made a notes app, with menus, opening, and saving. This time: an editor for code, that runs it."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust, with a designer for windows built in. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.8), ("website", 9.0), ("at", 7.3), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.0)]},
    {"chapter": "JS Pad",
     "say": "This is JS Pad, another of PeroxIDE's samples: a little JavaScript editor, with colours, "
            "and a console underneath that runs your code.",
     "do": [("at", 4.4), ("point", "designer.element.editor_box", 2.6), ("at", 7.3), ("point", "designer.element.console_box", 2.6)]},
    {"say": "A text box can't colour its words, so the editor is two layers. On top, a text input, whose own text is see-through: "
            "it does the typing, selecting, and copying. Under it, the same text, drawn as coloured pieces, one Text for each.",
     "do": [("at", 4.0), ("select", "code"), ("at", 6.8), ("point", "designer.panel.properties", 4.0),
            ("at", 11.6), ("cmd", "designer.view", {"path": FORM, "mode": "source"}), goto(FORM, 215),
            ("at", 12.6), goto(FORM, 215), ("point", (215, 21, 55), 3.6)]},
    {"chapter": "Running JavaScript",
     "say": "Let's run it.",
     "do": [("at", 0.2), ("cmd", "designer.view", {"path": FORM, "mode": "design"}), *run(1.2)]},
    {"say": "It starts with a little example, that greets three people. Run.",
     "do": [("at", 0.4), ("app_point", [0.04, 0.12, 0.6, 0.38], 2.6), ("at", 3.4), ("app_click", 0.97, 0.084),
            ("at", 4.6), ("app_zoom", [0.0, 0.66, 0.6, 0.3], 1.4, 2.4, False)]},
    {"say": "Let's add a line: the squares of one, two, and three. The colours come in as we type. And Run again.",
     "do": [("at", 0.0), ("app_click", 0.4, 0.58), ("app_type", "console.log([1, 2, 3].map(n => n * n));", 14),
            ("at", 7.2), ("app_click", 0.97, 0.084)]},
    {"say": "The console's input line runs JavaScript too, with everything the file made. Greet, Rivet.",
     "do": [("at", 3.6), ("app_click", 0.5, 0.935), ("app_type", 'greet("Rivet")', 9), ("app_key", "Return"),
            ("at", 6.6), ("app_zoom", [0.0, 0.66, 0.6, 0.3], 1.4, 2.4, False)]},
    {"say": "And File, Save As: squares dot j s.",
     "do": [("at", 0.0), ("app_click", 0.018, 0.025), ("at", 0.9), ("app_click", 0.055, 0.207),
            ("at", 1.6), ("app_save_as", "{WORK}/js_pad/squares.js", 8)]},
    {"say": "Let's close it, and see how a Rust app runs JavaScript.",
     "do": [("at", 0.0), ("happy", 1.2), ("at", 1.3), *stop()]},
    {"chapter": "The engine",
     "say": "It's Boa, a JavaScript engine written in Rust, from crates dot I O. In engine dot r s, "
            "a new engine makes a context, and gives it a console, whose log, info, warn, and error write to the panel.",
     "do": [("at", 5.0), ("cmd", "file.open", {"path": ENGINE}), goto(ENGINE, 140), goto(ENGINE, 101),
            ("at", 7.4), goto(ENGINE, 101), ("point", (101, 9, 42), 2.2), ("at", 9.8), goto(ENGINE, 127), ("point", (127, 9, 87), 3.8)]},
    {"say": "And run hands it the file. That's all it takes to put a language inside your app.",
     "do": [("at", 0.2), goto(ENGINE, 133), ("point", (133, 5, 52), 3.0)]},
    {"say": "The colours come from js dot r s: it splits the code into words, numbers, strings, and comments, each with its colour.",
     "do": [("at", 0.4), ("cmd", "file.open", {"path": JS}), goto(JS, 70), goto(JS, 55), ("at", 3.1), goto(JS, 55), ("point", (55, 1, 29), 1.6),
            ("at", 4.6), goto(JS, 391), ("point", (391, 1, 41), 3.0)]},
    {"chapter": "Recap",
     "say": "Let's recap. To colour text you're typing, draw it yourself, under a see-through text input. "
            "And a library like Boa runs JavaScript inside a Rust app, with a few lines to give it a console."},
    {"say": "Next, a new set: Data and Lists, with apps that show lists of things, and live data from the internet. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 8.1), ("website", 4.4), ("at", 8.5), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.4), ("at", 12.6), ("wave", 3.0)],
     "pause": 1.5},
]
