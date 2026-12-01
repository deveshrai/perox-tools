"""Your First Window App, Part 2: Building the Word Counter.

The Starter's window, emptied in the designer (its question, its name box and Greet
button, its greeting), and the one piece of code that used them removed; then the Word
Counter's window built from the palette: a prompt, a text area, a row with a check box,
a spacer and a Clear button beside About, and the result in bold, with their properties
set. Run: the window works, and Part 3 makes it count. The window is made in the
designer; the only code touched is the old Greet button's handler, taken out.

Element paths in the cues follow the form as it is at that moment.
"""

TITLE = "Your First Window App"
PART = "Part 2 · Building the Word Counter"
NEXT = "Next: Part 3 · Making It Work"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "word_counter — PeroxIDE"
APP_TITLE = ["Word Counter"]
FORM = "ui/main_window.slint"
CODE = "src/main.rs"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Your First Window App in Rust, Part 2: Building a Word Counter in the Designer (PeroxIDE Tutorial)",
    "summary": "Part 2 of a series on making apps with windows in Rust. We empty the Starter's window and build a "
               "word counter from the palette in PeroxIDE's form designer: a text area, a check box, buttons, and "
               "the result, arranged with layouts and set up in the properties. Then we run it. "
               "We use PeroxIDE, a free Rust editor with a form designer built in.",
    "tags": ["rust", "rust gui", "rust tutorial", "slint", "form designer", "gui designer", "layouts",
             "window app", "programming for beginners", "PeroxIDE"],
}

SETUP = [
    # 1.0, not 1.15: the designer needs the room to show the whole form.
    ("view.zoom", {"factor": 1.0}),
]


def run(after=0.8):
    return [("mouse", "toolbar.build.run", True), ("keys", "⌘R"), ("cmd", "build.run"), ("wait_app", after)]


def stop():
    return [("mouse", "toolbar.build.stop", True), ("cmd", "build.stop")]


def remove_decl(name):
    return ("cmd", "designer.remove_declaration", {"path": FORM, "name": name})


SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome back to Your First Window App! I'm Rivet. "
            "Last time, we made a window app, and changed it in the designer. "
            "This time, we'll build a whole app ourselves, starting from an empty window: a word counter."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust, with a designer for windows built in. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.8), ("website", 9.0), ("at", 7.3), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.0)]},
    {"chapter": "Emptying the window",
     "say": "We start, as before, with a new Starter app, called word counter. Then we'll take out what we don't need.",
     "do": [("at", 1.0), ("mouse", "menu.File", True), ("cmd", "demo.new_app", {"template": "starter"}),
            ("at", 3.4), ("cmd", "demo.new_app", {"close": True}),
            ("cmd", "project.new", {"path": "{WORK}/word_counter", "template": "starter"})]},
    {"say": "The question goes. Select it, and press Delete. The name box is next, but the window itself is joined to it: "
            "its name setting is the box's text. So first, we take that off, in the window's properties.",
     "do": [("at", 1.8), ("delete", "#0.0"), ("at", 6.0), ("select", "#"), ("at", 11.6), ("point", "designer.panel.properties", 3.4),
            ("at", 13.0), ("cmd", "designer.set_property", {"path": FORM, "widget": "#", "name": "forward-focus", "value": None}),
            remove_decl("name")]},
    {"say": "Now the row, with the name box and the Greet button. Deleting the row takes everything in it. "
            "Then the greeting, and the two settings it used: the greeting itself, and the Greet event. Only the About button is left.",
     "do": [("at", 3.0), ("delete", "#0.0"), ("at", 5.6), ("delete", "#0.0"),
            ("at", 8.2), ("select", "#"), ("at", 9.7), remove_decl("greeting"), ("at", 11.0), remove_decl("greet_clicked"),
            ("at", 12.6), ("point", "designer.element.#0", 2.0)]},
    {"chapter": "One line of tidying in the code",
     "say": "The starter's code also had a few lines for the Greet button. It's in main dot r s. "
            "There it is: greet clicked. With the button gone, it has to go too. It's the only code we'll touch today.",
     "do": [("at", 3.0), ("mouse", "explorer.src/main.rs", True), ("cmd", "file.open", {"path": CODE}),
            ("at", 6.0), ("point", (12, 5, 51), 3.0),
            ("at", 9.2), ("cmd", "editor.replace", {"path": CODE, "start_line": 12, "start_column": 1,
                                                    "end_line": 22, "end_column": 1, "text": ""}),
            ("cmd", "file.save", {"path": CODE})]},
    {"say": "Back to our window.",
     "do": [("cmd", "file.open", {"path": FORM}), ("cmd", "designer.view", {"path": FORM, "mode": "design"})]},
    {"chapter": "Building the window",
     "say": "Now, the fun part. From the palette, we drag a Text, to the top of the window. It'll tell people what to do. "
            "Its text: Paste or type some text.",
     "do": [("at", 2.2), ("drag_widget", "Text", "#0", {"index": 0}),
            ("at", 8.8), ("type_prop", "#0.0", "text", "Paste or type some text:", 14)]},
    {"say": "Under it, a TextEdit: a box for several lines of text. We'll call it input. "
            "And a hint that shows while it's empty, in its placeholder text: Text to count.",
     "do": [("at", 0.2), ("drag_widget", "TextEdit", "#0", {"index": 1, "id": "input"}),
            ("at", 9.4), ("type_prop", "input", "placeholder-text", "Text to count", 12)]},
    {"say": "The text box should fill the window. The layout around everything is set to pack things at the top. "
            "We'll take that setting off, and the layout stretches the text box, to fill the room.",
     "do": [("at", 2.4), ("select", "#0"), ("at", 6.2), ("set_prop", "#0", "alignment", None),
            ("at", 8.8), ("set_prop", "#", "preferred-height", "320px")]},
    {"chapter": "A row of controls",
     "say": "The About button sits in a row of its own. Into that row, we drag a CheckBox, at the start. "
            "We'll call it ignore numbers, and its text: Ignore numbers.",
     "do": [("at", 3.0), ("drag_widget", "CheckBox", "#0.2", {"index": 0, "id": "ignore_numbers"}),
            ("at", 9.0), ("type_prop", "ignore_numbers", "text", "Ignore numbers", 12)]},
    {"say": "And at the end of the row, a Button, called clear, with the text, Clear.",
     "do": [("at", 0.2), ("drag_widget", "Button", "#0.2", {"index": 2, "id": "clear"}),
            ("at", 2.4), ("type_prop", "clear", "text", "Clear", 8)]},
    {"say": "The row packs everything at its end, check box included. We'll take that off too, "
            "and put an empty Rectangle between the check box and the buttons. "
            "An empty rectangle stretches, and pushes the buttons over to the right.",
     "do": [("at", 3.4), ("set_prop", "#0.2", "alignment", None),
            ("at", 5.6), ("drag_widget", "Rectangle", "#0.2", {"index": 1})]},
    {"chapter": "The result",
     "say": "Last, at the bottom, a Text for the result. We'll call it result. For now it says: zero words. "
            "And to make it stand out, a bold font weight: seven hundred.",
     "do": [("at", 0.4), ("drag_widget", "Text", "#0", {"index": 3, "id": "result"}),
            ("at", 5.8), ("type_prop", "result", "text", "0 words", 10),
            ("at", 11.4), ("set_prop", "result", "font-weight", "700")]},
    {"say": "Last of all, the title in the window's title bar: Word Counter.",
     "do": [("at", 2.4), ("type_prop", "#", "title", "Word Counter", 12)]},
    {"say": "Here's our window, and in the objects, how it's built: a vertical layout, with the prompt, the text box, "
            "the row of controls, and the result, one under another.",
     "do": [("at", 0.0), ("point", "designer.window", 1.6), ("at", 1.6), ("point", "designer.panel.objects", 7.4)]},
    {"chapter": "Running it",
     "say": "Let's run it.",
     "do": [*run()]},
    {"say": "Our word counter. Let's type a few words. The text box takes them, and the check box ticks. "
            "It doesn't count yet: that's for part three.",
     "do": [("at", 1.4), ("app_click_el", "input"), ("app_type", "Rust makes windows easy", 12),
            ("at", 5.2), ("app_click_el", "ignore_numbers", "left"), ("at", 7.2), ("app_point_el", "result", 3.0)]},
    {"say": "Every piece of this window came from the palette, and every setting from the properties. Let's close it.",
     "do": [("at", 2.6), ("happy", 1.4), ("at", 5.4), *stop()]},
    {"chapter": "Recap",
     "say": "Let's recap. Delete takes things out of a window, and dragging from the palette puts them in. "
            "Layouts arrange what's inside them, in a column or a row, and an empty rectangle makes space. "
            "And each element's properties set its text, its look, and its name."},
    {"say": "In part three, we'll make it work: connecting the text box and the buttons to Rust code, so it counts the words. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 6.8), ("website", 4.4), ("at", 7.2), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.4), ("at", 10.8), ("wave", 3.0)],
     "pause": 1.5},
]
