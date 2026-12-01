"""Your First Window App, Part 3: Making It Work.

The Word Counter from Part 2, made to count. In the designer: the text box's text, the
check box's tick and the result's text exposed to Rust (the <> beside each property);
double-clicking the text box, the check box and Clear wires each event to a Rust method
and opens it. In Rust: each handler calls `update`, which counts with `count_words` (a
for loop over the words, skipping numbers when asked: Rust from Zero's `for`, `if`,
`continue` and `parse`). Run: it counts as we type, skips numbers, and Clear empties it.
The window is only ever changed in the designer; the code is the app's behaviour.
"""
import os

TITLE = "Your First Window App"
PART = "Part 3 · Making It Work"
NEXT = "Next: A Real Editor"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "word_counter — PeroxIDE"
APP_TITLE = ["Word Counter"]
FORM = "ui/main_window.slint"
CODE = "src/main.rs"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Your First Window App in Rust, Part 3: Making the Word Counter Work (PeroxIDE Tutorial)",
    "summary": "Part 3 of a series on making apps with windows in Rust. The word counter we designed in Part 2 "
               "comes to life: we expose its text box and result to Rust, double-click its controls to connect "
               "them to Rust methods, and write the code that counts the words. Then it counts as we type. "
               "We use PeroxIDE, a free Rust editor with a form designer built in.",
    "tags": ["rust", "rust gui", "rust tutorial", "slint", "form designer", "event handlers", "callbacks",
             "window app", "programming for beginners", "PeroxIDE"],
}

# Where Part 2 left the app (made off camera, before recording).
_HERE = os.path.dirname(os.path.abspath(__file__))
_FORM_TEXT = open(f"{_HERE}/data/word_counter_1b/main_window.slint").read()
_CODE_TEXT = open(f"{_HERE}/data/word_counter_1b/main.rs").read()

SETUP = [
    # 1.0, not 1.15: the designer needs the room to show the whole form.
    ("view.zoom", {"factor": 1.0}),
    ("project.new", {"path": "{WORK}/word_counter", "template": "starter"}),
    ("file.write", {"path": FORM, "text": _FORM_TEXT}),
    ("file.write", {"path": CODE, "text": _CODE_TEXT}),
    ("file.save_all", {}),
    ("file.open", {"path": FORM}),
    ("designer.view", {"path": FORM, "mode": "design"}),
]


def run(after=0.8):
    return [("cmd", "file.save_all", {}), ("mouse", "toolbar.build.run", True), ("keys", "⌘R"), ("cmd", "build.run"), ("wait_app", after)]


def stop():
    return [("mouse", "toolbar.build.stop", True), ("cmd", "build.stop")]


def to_form():
    return [("cmd", "file.open", {"path": FORM}), ("cmd", "designer.view", {"path": FORM, "mode": "design"})]


SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome back to Your First Window App! I'm Rivet. "
            "Last time, we built a word counter's window in the designer. It looks right, but it doesn't count yet. "
            "In this part, we'll connect it to Rust, and make it work."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust, with a designer for windows built in. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.8), ("website", 9.0), ("at", 7.3), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.0)]},
    {"chapter": "What the code needs",
     "say": "Here's our window from last time. To count, the Rust code needs three things: "
            "to read the text in the box, to know whether the check box is ticked, and to write the result.",
     "do": [("at", 0.0), ("point", "designer.window", 2.4), ("at", 5.4), ("point", "designer.element.#0.1", 2.0),
            ("at", 7.5), ("point", "designer.element.#0.2.0", 2.0), ("at", 9.6), ("point", "designer.element.#0.3", 2.4)]},
    {"chapter": "Exposing properties",
     "say": "So we expose them: that makes a property readable and writable from Rust. "
            "Select the text box, and click the little angle brackets, beside its text.",
     "do": [("at", 6.0), ("expose", "input", "text")]},
    {"say": "Now Rust can use input text. The same for the check box's checked property, and the result's text.",
     "do": [("at", 2.0), ("expose", "ignore_numbers", "checked"), ("at", 4.0), ("expose", "result", "text")]},
    {"chapter": "Connecting events",
     "say": "Next, events. When the text changes, we want to count. Double-click the text box: "
            "PeroxIDE connects its edited event to a new Rust method, and takes us to it.",
     "do": [("at", 5.4), ("handler", "input", "edited")]},
    {"say": "This method runs every time the text changes. Inside, we'll call a method of our own, called update: "
            "self dot update, ui. We'll write update in a moment.",
     "do": [("at", 7.8), ("type", "self.update(ui);", 8)]},
    {"say": "The check box should count again too, when it's ticked. Back to the window, and double-click it: "
            "its toggled event. And the same line, self dot update.",
     "do": [("at", 3.6), *to_form(), ("at", 4.2), ("handler", "ignore_numbers", "toggled"),
            ("at", 9.0), ("type", "self.update(ui);", 8)]},
    {"say": "And Clear: double-click it, for its clicked event. Clear sets the text to an empty string, and updates.",
     "do": [("at", 0.2), *to_form(), ("at", 0.8), ("handler", "clear", "clicked"),
            ("at", 4.0), ("type", 'ui.set_input_text("".into());', 9), ("type", "\nself.update(ui);", 9)]},
    {"chapter": "Counting",
     "say": "Now, update. Above the handlers, we add an impl block for our App, with one method. "
            "It counts the words in the text, and writes the result.",
     "spoken": "Now, update. Above the handlers, we add an imple block for our App, with one method. "
               "It counts the words in the text, and writes the result.",
     "do": [("at", 2.6), ("cmd", "editor.goto_line", {"path": CODE, "line": 10, "column": 1}),
            ("type", "\nimpl App {", 7), ("type", "\n", 4), ("type", "fn update(&self, ui: &MainWindow) {", 9), ("type", "\n", 4)]},
    {"say": "Let words equal count words, given the text, and whether to skip numbers. "
            "Then set result text, to the number, and the word words. Into turns our text into the kind the window uses.",
     "do": [("at", 0.0), ("type", "let words = count_words(&ui.get_input_text(), ui.get_ignore_numbers_checked());", 14),
            ("at", 6.2), ("type", '\nui.set_result_text(format!("{words} words").into());', 13)]},
    {"say": "Last, count words itself, at the end of the file. It's Rust from Zero all over again: "
            "a count starting at zero, and a for loop over the words. If we're skipping numbers, and the word is a number, "
            "continue skips to the next word. Otherwise, add one.",
     "do": [("at", 0.9), ("cmd", "editor.goto_line", {"path": CODE, "line": 9999, "column": 999}),
            ("type", "\n\nfn count_words(text: &str, skip_numbers: bool) -> usize {", 11), ("type", "\n", 4),
            ("type", "let mut count = 0;", 9), ("type", "\nfor word in text.split_whitespace() {", 10), ("type", "\n", 4),
            ("type", "if skip_numbers && word.parse::<f64>().is_ok() {", 12), ("type", "\n", 4),
            ("type", "continue;", 8), ("out",), ("type", "\ncount += 1;", 8), ("out",), ("type", "\ncount", 6)]},
    {"chapter": "Running it",
     "say": "That's everything. Let's run it.",
     "do": [("at", 1.0), *run()]},
    {"say": "Let's type: Rust makes windows easy. Four words, counted as we type.",
     "do": [("at", 0.0), ("app_click_el", "input"), ("app_type", "Rust makes windows easy", 12),
            ("app_zoom_el", "result", 1.8, 3.0, True)]},
    {"say": "Now a number: in twenty twenty six. Six words. Tick ignore numbers, and it's five.",
     "do": [("at", 1.2), ("app_type", " in 2026", 8), ("at", 4.4), ("app_click_el", "ignore_numbers", "left"),
            ("app_zoom_el", "result", 1.8, 2.6, True)]},
    {"say": "And Clear empties the box: zero words.",
     "do": [("at", 0.0), ("app_click_el", "clear"), ("app_zoom_el", "result", 1.8, 2.6, True), ("at", 2.4), ("happy", 1.4)]},
    {"say": "A working app: designed in the designer, and brought to life with a little Rust. Let's close it.",
     "do": [("at", 5.8), *stop()]},
    {"chapter": "Recap",
     "say": "Let's recap. Exposing a property, with the angle brackets, lets Rust read and write it. "
            "Double-clicking an element connects its event to a Rust method, and opens it. "
            "And in those methods, ordinary Rust does the work."},
    {"say": "Next, a new set: A Real Editor. We'll make an app with menus, that opens and saves files. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 8.3), ("website", 4.4), ("at", 8.7), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.4), ("at", 12.2), ("wave", 3.0)],
     "pause": 1.5},
]
