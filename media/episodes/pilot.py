"""The pilot of the new format: about a minute from Part 1, to judge the look, the voice
and the narrator before the whole series is made this way."""

TITLE = "Rust from Zero"
PART = "Part 1 · Your First Program"
NEXT = "Next: Part 2 · Functions"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "hello — PeroxIDE"
SAY_AS = {"PeroxIDE": "peroxide"}

M = "src/main.rs"

SETUP = [
    ("view.zoom", {"factor": 1.15}),
]

SEGMENTS = [
    {"say": "Hello, and welcome to Rust from Zero! I'm Rivet, and I'm going to show you how to write your very first program in Rust.",
     "do": [("wave", 2.6)]},
    {"say": "Let's start a new program. Up here, in the File menu, choose New App, and pick a console program.",
     "do": [("at", 1.4), ("point", "menu.File", 3.2), ("at", 4.6),
            ("cmd", "project.new", {"path": "{WORK}/hello", "template": "console"}),
            ("cmd", "terminal.run", {"command": "PS1='MyComputer \\\\$ '; PROMPT='MyComputer %# '; clear"}),
            ("cmd", "view.show", {"panel": "problems"})]},
    {"say": "Here's our project. This file, main dot r s, is where our program lives.",
     "do": [("at", 1.0), ("point", "explorer.src/main.rs", 3.4)]},
    {"say": "Let's clear it, and write the simplest Rust program there is.",
     "do": [("at", 1.5), ("clear", M)]},
    {"say": "Every Rust program starts in a function called main.",
     "do": [("at", 0.8), ("type", "fn main() {", 6), ("type", "\n", 4), ("point", (1, 1, 10), 2.0)]},
    {"say": "Inside it, we print a message: Hello, world!",
     "do": [("at", 0.6), ("type", 'println!("Hello, world!");', 10), ("point", (2, 5, 31), 2.4)]},
    {"say": "Now, the moment of truth. Press Run.",
     "do": [("at", 1.2), ("point", "toolbar.build.run", 2.2), ("at", 2.4), ("keys", "⌘R"), ("cmd", "build.run"),
            ("wait_build", 0.6)]},
    {"say": "And there it is, in the terminal: Hello, world! That's your first Rust program. Well done!",
     "do": [("at", 0.3), ("zoom", "panel.terminal", 1.7, 5.0, True), ("at", 5.8), ("hop",), ("happy", 1.6)],
     "pause": 1.2},
]
