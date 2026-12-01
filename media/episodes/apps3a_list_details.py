"""Data and Lists, Part 1: A List and Its Details.

The List and Details template: a searchable list of people on the left, the one picked
on the right, Add and Delete. We run it and use it, then add a phone number: its label
and box made in the designer (and joined to the code there: exposed, and its edited
event wired to the handler the other fields use), and the three lines of Rust that
keep it with each person.

Element paths in the cues follow the form as it is at that moment.
"""

TITLE = "Data and Lists"
PART = "Part 1 · A List and Its Details"
NEXT = "Next: Part 2 · Live Data from the Internet"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "contacts — PeroxIDE"
APP_TITLE = ["Contacts"]
FORM = "ui/main_window.slint"
CODE = "src/main.rs"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Rust GUI: A List and Its Details, Part 1 of Data and Lists (PeroxIDE Tutorial)",
    "summary": "A new set of videos on apps that work with data, in Rust. We start with PeroxIDE's List and Details "
               "template: a searchable list, the picked record's details, Add and Delete. Then we add a field: its "
               "label and box made in the form designer, and three lines of Rust to keep it. "
               "We use PeroxIDE, a free Rust editor with a form designer built in.",
    "tags": ["rust", "rust gui", "rust tutorial", "slint", "list view", "master detail", "form designer",
             "programming for beginners", "PeroxIDE"],
}

SETUP = [
    ("view.zoom", {"factor": 1.0}),
]

# The list's rows in the running app (fractions of its window): Ada, Grace, Alan.
# Arrow keys don't move the list's selection, so rows are clicked.


def run(after=0.8):
    return [("cmd", "file.save_all", {}), ("mouse", "toolbar.build.run", True), ("keys", "⌘R"), ("cmd", "build.run"), ("wait_app", after)]


def stop():
    return [("mouse", "toolbar.build.stop", True), ("cmd", "build.stop")]


def backspaces(n):
    return [("app_key", "Backspace")] * n


SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome to a new set of videos: Data and Lists! I'm Rivet. "
            "Most apps keep a list of things, and show the details of whichever one you pick. "
            "In this part, we'll make one, use it, and add a field of our own."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust, with a designer for windows built in. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.8), ("website", 9.0), ("at", 7.3), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.0)]},
    {"chapter": "List and Details",
     "say": "From the File menu, New App, and this time, the List and Details template. We'll call it contacts.",
     "do": [("at", 0.0), ("mouse", "menu.File", True), ("cmd", "demo.new_app", {"template": "records"}),
            ("at", 5.0), ("cmd", "demo.new_app", {"close": True}),
            ("cmd", "project.new", {"path": "{WORK}/contacts", "template": "records"})]},
    {"say": "On the left: a search box, the list, and Add and Delete buttons. On the right: the details of whoever is picked, "
            "in a group box, with a name, an email, and notes.",
     "do": [("at", 1.2), ("point", "designer.element.#0.0.0", 1.2), ("at", 2.3), ("point", "designer.element.#0.0.1", 1.0),
            ("at", 3.2), ("point", "designer.element.#0.0.2", 2.0), ("at", 6.8), ("point", "designer.element.#0.1", 5.4)]},
    {"chapter": "Using it",
     "say": "Let's run it. It starts with three people.",
     "do": [("at", 0.4), *run()]},
    {"say": "Click a name, and its details appear on the right. Let's pick Grace. "
            "The search box filters the list as we type: A L finds Alan.",
     "do": [("at", 3.2), ("app_click", 0.18, 0.235), ("at", 4.4), ("app_zoom_el", "#0.1", 1.5, 2.4, True),
            ("at", 7.2), ("app_click_el", "search_edit"), ("app_type", "al", 3)]},
    {"say": "Clear the search, and everyone's back. Add makes a new person, ready to fill in. And Delete removes them again.",
     "do": [("at", 0.0), *backspaces(2), ("at", 2.8), ("app_click_el", "add_button"),
            ("at", 4.6), ("app_click_el", "name_edit"), ("app_key", "End"), *backspaces(10), ("app_type", "Katherine", 9),
            ("at", 6.0), ("app_click_el", "delete_button")]},
    {"say": "That's a whole little app. Let's close it, and add a phone number to everyone.",
     "do": [("at", 2.0), *stop()]},
    {"chapter": "A new field, in the designer",
     "say": "In the designer, the details are a column, inside the group box. Under the email, we drag a Text, "
            "and give it the label: Phone.",
     "do": [("at", 1.2), ("point", "designer.element.#0.1.0", 2.6), ("at", 4.6), ("drag_widget", "Text", "#0.1.0", {"index": 4}),
            ("at", 7.4), ("type_prop", "#0.1.0.4", "text", "Phone", 8)]},
    {"say": "Under it, a LineEdit, for the number. We'll call it phone edit.",
     "do": [("at", 0.4), ("drag_widget", "LineEdit", "#0.1.0", {"index": 5, "id": "phone_edit"})]},
    {"say": "Rust needs to read and write it, so we expose its text, and name it phone, like the other fields. "
            "And when it's edited, it should call the same handler as the other fields: field edited.",
     "do": [("at", 1.4), ("expose", "phone_edit", "text", "phone"),
            ("at", 7.0), ("point", "designer.panel.properties", 4.4), ("at", 10.6),
            ("cmd", "designer.set_handler", {"path": FORM, "widget": "phone_edit", "event": "edited",
                                             "code": "root.field_edited();", "params": ["text"]})]},
    {"chapter": "Three lines of Rust",
     "say": "Now the code. Each person is a Person, with a name, an email and notes. We add a phone, a String.",
     "do": [("at", 0.3), ("mouse", "explorer.src/main.rs", True), ("cmd", "file.open", {"path": CODE}),
            ("at", 1.8), ("point", (12, 1, 14), 3.4), ("at", 6.2), ("cmd", "editor.goto_line", {"path": CODE, "line": 15, "column": 999}),
            ("type", "\nphone: String,", 8)]},
    {"say": "The three sample people are made here, so they get an empty phone to start.",
     "do": [("at", 1.6), ("cmd", "editor.goto_line", {"path": CODE, "line": 41, "column": 999}), ("type", "\nphone: String::new(),", 9)]},
    {"say": "When someone's picked, their phone goes into the box. And when it's edited, the box's text goes back into the person.",
     "do": [("at", 0.6), ("cmd", "editor.goto_line", {"path": CODE, "line": 96, "column": 999}), ("type", "\nui.set_phone(p.phone.into());", 10),
            ("at", 3.8), ("cmd", "editor.goto_line", {"path": CODE, "line": 132, "column": 999}), ("type", "\nphone: ui.get_phone().into(),", 10)]},
    {"chapter": "Trying it",
     "say": "Run it again.",
     "do": [*run()]},
    {"say": "Ada's picked. There's our new phone box. Let's give her a number.",
     "do": [("at", 1.4), ("app_point_el", "phone_edit", 2.0), ("at", 2.8), ("app_click_el", "phone_edit"), ("app_type", "555 0100", 7)]},
    {"say": "Now pick Grace, whose phone is empty, and back to Ada. Her number's still there: it's kept with her, in the list.",
     "do": [("at", 0.0), ("app_click", 0.18, 0.235), ("at", 2.0), ("app_click", 0.18, 0.148),
            ("at", 3.8), ("app_zoom_el", "#0.1", 1.5, 3.4, True), ("at", 5.6), ("happy", 1.4)]},
    {"say": "A field added in the designer, and three lines of Rust to keep it. Let's close it.",
     "do": [("at", 4.4), *stop()]},
    {"chapter": "Recap",
     "say": "Let's recap. A list view shows a list from the code, and tells the code which row is picked. "
            "A new field is a label and a box from the palette, exposed for Rust, with its edited event joined to a handler. "
            "And in Rust, a field in the struct, and a line each to show it and to keep it."},
    {"say": "In part two, we'll fetch live data from the internet, and draw it as a chart, without the window ever freezing. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 7.6), ("website", 4.4), ("at", 8.0), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.4), ("at", 11.0), ("wave", 3.0)],
     "pause": 1.5},
]
