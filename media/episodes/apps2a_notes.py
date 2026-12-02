"""A Real Editor, Part 1: Menus and Files.

A new app from the Document Editor template: a menu bar (File, Help), a text area and a
status line. Run: a note written, saved with Save As (the system's dialog, drawn by the
video), New asking about unsaved changes, and Open. Then an Edit menu added in the
designer (the menu bar's Add menu, Add item), with Upper Case wired to two lines of Rust.

Click targets in the app (fractions of its 720 x 480 window; its menu bar is drawn in
the window while recording): File 0.027, 0.039; its items at x 0.1: New 0.127, Open
0.195, Save 0.26, Save As 0.328. With Edit added after File: Edit 0.085, 0.039, its
first item 0.16, 0.127.
"""

TITLE = "A Real Editor"
PART = "Part 1 · Menus and Files"
NEXT = "Next: Part 2 · JS Pad"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "notes — PeroxIDE"
APP_TITLE = ["Notes", "Notes"]
FORM = "ui/main_window.slint"
CODE = "src/main.rs"
NOTE = "{WORK}/notes/todo.txt"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Rust GUI: Menus and Files, Part 1 of A Real Editor (PeroxIDE Tutorial)",
    "summary": "Part 1 of a set of videos on apps that work with files, in Rust. A notes app from PeroxIDE's "
               "Document Editor template: a menu bar, Open and Save with the system's dialogs, a question before "
               "unsaved changes are lost. Then a menu of our own, made in the form designer, wired to Rust. "
               "We use PeroxIDE, a free Rust editor with a form designer built in.",
    "tags": ["rust", "rust gui", "rust tutorial", "slint", "menu bar", "file dialog", "text editor",
             "programming for beginners", "PeroxIDE"],
}

SETUP = [
    ("view.zoom", {"factor": 1.0}),
]


def run(after=0.8):
    return [("mouse", "toolbar.build.run", True), ("keys", "⌘R"), ("cmd", "build.run"), ("wait_app", after)]


def stop():
    return [("mouse", "toolbar.build.stop", True), ("cmd", "build.stop")]


FILE = (0.027, 0.039)
ITEM_X = 0.1
NEW, OPEN, SAVE_AS = 0.127, 0.195, 0.328

SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome to a new set: A Real Editor! I'm Rivet. "
            "In this set, we make apps that work with files: they open them, edit them, and save them. First, an app for notes."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust, with a designer for windows built in. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.8), ("website", 9.0), ("at", 7.3), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.0)]},
    {"chapter": "The Document Editor",
     "say": "File, New App, and the Document Editor template. We'll call it notes.",
     "do": [("at", 0.4), ("mouse", "menu.File", True), ("cmd", "demo.new_app", {"template": "document"}),
            ("at", 3.4), ("cmd", "demo.new_app", {"close": True}),
            ("cmd", "project.new", {"path": "{WORK}/notes", "template": "document"})]},
    {"say": "A big text area, and a status line under it. And a menu bar, with File and Help. "
            "The menu bar isn't drawn on the form: it's here, with the parts you don't see, and its menus are in the objects.",
     "do": [("at", 0.4), ("point", "designer.window", 3.0), ("at", 9.0), ("point", "designer.element.#0", 2.6),
            ("at", 11.8), ("point", "designer.panel.objects", 3.0)]},
    {"chapter": "Saving and opening",
     "say": "Let's run it.",
     "do": [("at", 0.2), *run(1.0)]},
    {"say": "A note: a little list. The status line counts the lines and the words as we type.",
     "do": [("at", 0.2), ("app_click", 0.5, 0.45), ("app_type", "Buy milk", 9), ("app_key", "Return"),
            ("app_type", "Call Ada", 9), ("at", 2.8), ("app_point", [0.0, 0.95, 0.25, 0.05], 2.6)]},
    {"say": "File, Save As. The app asks where to save it, and what to call it: to do, dot t x t. And Save.",
     "do": [("at", 0.0), ("app_click", *FILE), ("at", 1.0), ("app_click", ITEM_X, SAVE_AS),
            ("at", 5.0), ("app_save_as", NOTE, 7)]},
    {"say": "One more line. Then File, New. That line isn't saved, so it asks first: save the changes? We'll say yes.",
     "do": [("at", 0.0), ("app_key", "Return"), ("app_type", "Water the plants", 11),
            ("at", 1.7), ("app_click", *FILE), ("at", 2.4), ("app_click", ITEM_X, NEW),
            ("at", 8.4), ("app_answer", "Yes")]},
    {"say": "And File, Open, and there's our to do list. Open. Everything's there.",
     "do": [("at", 0.0), ("app_click", *FILE), ("at", 1.0), ("app_click", ITEM_X, OPEN),
            ("at", 1.8), ("app_open_file", NOTE)]},
    {"say": "That's opening, saving, and asking before anything's lost, from the template. Let's close it.",
     "do": [("at", 1.0), ("happy", 1.4), ("at", 4.9), *stop()]},
    {"chapter": "A menu of our own",
     "say": "Now, a menu of our own. Select the menu bar, and Add menu. Its title: Edit.",
     "do": [("at", 2.0), ("select", "#0"), ("at", 3.9), ("add_part", "Menu", "#0", {"index": 1, "id": "edit_menu"}),
            ("at", 6.4), ("type_prop", "edit_menu", "title", "Edit", 8)]},
    {"say": "Then Add item: Upper Case, to turn the whole note into capitals.",
     "do": [("at", 0.2), ("add_part", "MenuItem", "edit_menu", {"id": "upper_item"}),
            ("at", 2.0), ("type_prop", "upper_item", "title", "Upper Case", 10)]},
    {"say": "Double-click it, and its activated event gets a method in the Rust code. "
            "Two lines: the text, in capitals, and the status line updated.",
     "do": [("at", 0.4), ("handler", "upper_item", "activated"),
            ("at", 4.6), ("type", "ui.set_text(ui.get_text().to_uppercase().into());", 14),
            ("type", "\nself.show(ui);", 9), ("cmd", "file.save", {"path": CODE})]},
    {"chapter": "Upper case",
     "say": "Run it, and open our list again.",
     "do": [("at", 0.2), *run(1.0), ("app_click", *FILE), ("app_click", ITEM_X, OPEN), ("app_open_file", NOTE)]},
    {"say": "There's our new menu, Edit. And in it, Upper Case.",
     "do": [("at", 1.0), ("app_click", 0.085, 0.039), ("at", 2.8), ("app_click", 0.16, 0.127),
            ("at", 3.8), ("app_zoom", [0.0, 0.0, 0.5, 0.35], 1.5, 2.6, False)]},
    {"say": "A menu, an item, and two lines of Rust. Let's close it.",
     "do": [("at", 0.6), ("happy", 1.4), ("at", 3.9), *stop()]},
    {"chapter": "Recap",
     "say": "Let's recap. A menu bar holds menus, menus hold items, and each item's activated event runs your code. "
            "And opening and saving use the system's own dialogs, one line of Rust each."},
    {"say": "In part two: JS Pad, an editor that runs JavaScript, as you type it. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 6.2), ("website", 4.4), ("at", 6.6), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.4), ("at", 10.1), ("wave", 3.0)],
     "pause": 1.5},
]
