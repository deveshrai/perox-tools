"""Heavier Work, Part 1: A Window That Never Freezes.

A new app from the Folder Report template: Choose Folder, a progress bar shown while
busy, a table of the folder's files by kind. Run: PeroxIDE's own source folder (about
630,000 files, with everything it has built) counted on another thread, the status line
ticking up, then the table. The code: perox_ui::background::run, its three parts. Then
the status line says which kind of file takes the most room (two lines of Rust).
"""

TITLE = "Heavier Work"
PART = "Part 1 · A Window That Never Freezes"
NEXT = "Next: Part 2 · An AI Model, in Rust"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "folder_report — PeroxIDE"
APP_TITLE = ["Folder Report", "Folder Report"]
FORM = "ui/main_window.slint"
CODE = "src/main.rs"
FOLDER = "/Users/Shared/peroxide-src"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Rust GUI: A Window That Never Freezes, Part 1 of Heavier Work (PeroxIDE Tutorial)",
    "summary": "Part 1 of a set of videos on apps that do heavy work, in Rust. A folder report from PeroxIDE's "
               "template counts six hundred thousand files on another thread, with progress, while its window stays "
               "responsive; then the answer goes back to the window. "
               "We use PeroxIDE, a free Rust editor with a form designer built in.",
    "tags": ["rust", "rust gui", "rust tutorial", "slint", "threads", "background work", "progress",
             "programming for beginners", "PeroxIDE"],
}

SETUP = [
    ("view.zoom", {"factor": 1.0}),
]


def run(after=0.8):
    return [("mouse", "toolbar.build.run", True), ("keys", "⌘R"), ("cmd", "build.run"), ("wait_app", after)]


def stop():
    return [("mouse", "toolbar.build.stop", True), ("cmd", "build.stop")]


def goto(line, col=1):
    return ("cmd", "editor.goto_line", {"path": CODE, "line": line, "column": col})


SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome to a new set: Heavier Work! I'm Rivet. "
            "Some jobs take a while, like counting half a million files, or running an AI model. "
            "Done the wrong way, the window freezes. This set is about doing them the right way."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust, with a designer for windows built in. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.8), ("website", 9.0), ("at", 7.3), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.0)]},
    {"chapter": "Folder Report",
     "say": "File, New App, and the Folder Report template. We'll call it folder report.",
     "do": [("at", 0.4), ("mouse", "menu.File", True), ("cmd", "demo.new_app", {"template": "folder-report"}),
            ("at", 3.4), ("cmd", "demo.new_app", {"close": True}),
            ("cmd", "project.new", {"path": "{WORK}/folder_report", "template": "folder-report"})]},
    {"say": "A button to choose a folder. A progress bar, shown only while it's busy. "
            "And a table, of what's in the folder, by kind of file.",
     "do": [("at", 0.0), ("point", "designer.element.choose_button", 1.8), ("at", 2.0), ("point", "designer.element.progress", 2.8),
            ("at", 5.2), ("point", "designer.element.table", 3.0)]},
    {"chapter": "Counting",
     "say": "Let's run it.",
     "do": [("at", 0.2), *run(1.0)]},
    {"say": "Choose Folder: the source code of PeroxIDE itself, with everything it has ever built.",
     "do": [("at", 0.2), ("app_click_el", "choose_button"), ("at", 1.5), ("app_open_file", FOLDER)]},
    {"say": "Hundreds of thousands of files. While they're counted, the status line ticks up, and the window keeps working.",
     "do": [("at", 0.0), ("app_zoom", [0.0, 0.88, 0.6, 0.12], 1.6, 9.0, False)], "pause": 5.5},
    {"say": "And here's the answer: every kind of file, how many, and how much room they take.",
     "do": [("at", 0.4), ("app_zoom_el", "table", 1.3, 4.0, False)]},
    {"say": "Let's close it, and see how.",
     "do": [("at", 0.4), *stop()]},
    {"chapter": "The code",
     "say": "It's one call: background run, from PeroxIDE's runtime. It takes three things. "
            "The work, which runs on a new thread, so the window's own thread is free.",
     "do": [("at", 0.4), ("cmd", "file.open", {"path": CODE}), goto(120), goto(85),
            ("at", 1.6), goto(87), ("point", (87, 9, 35), 3.0), ("at", 6.5), ("point", (89, 13, 30), 4.0)]},
    {"say": "What to do with each bit of progress. And what to do with the answer. "
            "Those two run back on the window's thread, so they can change the window.",
     "do": [("at", 0.0), goto(94), ("point", (94, 13, 67), 2.6), ("at", 2.8), goto(95), ("point", (95, 13, 39), 2.0),
            ("at", 4.9), goto(119), ("point", (119, 17, 88), 3.4)]},
    {"chapter": "One more thing",
     "say": "Let's have the status line say which kind of file uses the most room. The list is sorted, biggest first, "
            "so it's the first one.",
     "do": [("at", 4.8), goto(97), ("point", (97, 17, 71), 2.4),
            ("at", 7.3), goto(118, 999), ("type", "\nlet most = list.first().map_or(\"nothing\", |(kind, _)| kind.as_str());", 16)]},
    {"say": "And in the status line: mostly, and that kind.",
     "do": [("at", 0.2), ("cmd", "editor.replace", {"path": CODE, "start_line": 120, "start_column": 17,
                                                   "end_line": 120, "end_column": 88, "text": ""}),
            goto(120, 999), ("type", "ui.set_status(format!(\"{files} files, {} in all, mostly {most}\", size(total)).into());", 18),
            ("cmd", "file.save", {"path": CODE})]},
    {"say": "Run it, and choose the same folder.",
     "do": [("at", 0.2), *run(1.0), ("app_click_el", "choose_button"), ("app_open_file", FOLDER)]},
    {"say": "Counting them all takes a few seconds, and all the while, the window answers the mouse, and the progress bar runs.",
     "do": [("at", 0.6), ("app_point_el", "progress", 3.0), ("at", 4.0), ("app_move", 0.6, 0.5), ("app_move", 0.3, 0.6)], "pause": 5.5},
    {"say": "And when it's counted, the status line says what takes the most room.",
     "do": [("at", 0.0), ("app_zoom", [0.0, 0.88, 0.6, 0.12], 1.6, 6.0, False), ("at", 6.4), ("happy", 1.4)], "pause": 1.0},
    {"say": "Let's close it.",
     "do": [("at", 0.2), *stop()]},
    {"chapter": "Recap",
     "say": "Let's recap. Slow work goes on a thread of its own, so the window never freezes. "
            "Progress and the answer come back to the window's thread. And background run does all of it, in one call."},
    {"say": "In part two: Pop Stencil, which runs an AI model inside the app, to find the subject of a photo, and turn it into pop art. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 9.2), ("website", 4.4), ("at", 9.6), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.4), ("at", 12.7), ("wave", 3.0)],
     "pause": 1.5},
]
