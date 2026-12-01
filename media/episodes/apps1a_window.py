"""Your First Window App, Part 1: A Window, Designed.

A window app from the Starter template: a tour of the designer (the window as it'll
look, the palette, the objects, the properties), running it (typing in it and clicking
its button), then changing it in the designer alone (a button's text, a label, the
greeting's size, the window's title) and running it again. Then the same form as text,
in the Source view. No code is written: the window is made and changed in the designer.
"""

TITLE = "Your First Window App"
PART = "Part 1 · A Window, Designed"
NEXT = "Next: Part 2 · Building the Word Counter"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "my_first_app — PeroxIDE"
# The app's title bar, run by run (the second run is after the title is changed).
APP_TITLE = ["My First App", "Hello There"]
FORM = "ui/main_window.slint"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Your First Window App in Rust, Part 1: A Window, Designed (PeroxIDE Tutorial)",
    "summary": "A new series: making apps with windows, buttons and text boxes in Rust, the easy way, by designing them. "
               "In Part 1 we make a window app from PeroxIDE's Starter template, take a tour of the form designer "
               "(the palette, the objects and the properties), run the app, then change it in the designer, "
               "without writing any code, and run it again. "
               "We use PeroxIDE, a free Rust editor with a form designer built in.",
    "tags": ["rust", "rust gui", "rust tutorial", "slint", "form designer", "gui designer", "window app",
             "programming for beginners", "rust desktop app", "PeroxIDE"],
}

SETUP = [
    # 1.0, not 1.15: the designer needs the room to show the whole form.
    ("view.zoom", {"factor": 1.0}),
]


def run(after=0.8):
    return [("mouse", "toolbar.build.run", True), ("keys", "⌘R"), ("cmd", "build.run"), ("wait_app", after)]


def stop():
    return [("mouse", "toolbar.build.stop", True), ("cmd", "build.stop")]


SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome to Your First Window App! I'm Rivet. "
            "In Rust from Zero, our programs talked to us in the terminal. Now, we'll make apps with windows: "
            "buttons, text boxes, and everything you see in the apps you use every day. "
            "And we'll make them the easy way: by designing them."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust, with a designer for windows built in. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.8), ("website", 9.0), ("at", 7.3), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.0)]},
    {"chapter": "A new window app",
     "say": "From the File menu, choose New App. This time, instead of a console program, we'll pick Starter: "
            "a window with a text box, and a button. It's the smallest window app there is, and a good place to begin.",
     "do": [("at", 0.0), ("mouse", "menu.File", True), ("point", "menu.File", 1.6),
            ("at", 1.4), ("cmd", "demo.new_app", {"template": "starter"})]},
    {"say": "We give it a folder, called my first app. And PeroxIDE makes the app, and opens its window, in the designer.",
     "do": [("at", 2.2), ("cmd", "demo.new_app", {"close": True}),
            ("cmd", "project.new", {"path": "{WORK}/my_first_app", "template": "starter"}),
            ("at", 5.0), ("point", "designer.window", 2.6)]},
    {"chapter": "The designer",
     "say": "This is the designer. In the middle is our window, just as it will look. "
            "On the left is the palette: everything we can put in a window. Buttons, text boxes, check boxes, "
            "and layouts, which arrange things neatly in rows and columns.",
     "do": [("at", 2.2), ("point", "designer.window", 2.6), ("at", 5.0), ("point", "designer.panel.palette", 4.8)]},
    {"say": "On the right, at the top, are the objects in our window, each one inside another. "
            "And below them, the properties of whatever is selected: its text, its size, its colour, and so on.",
     "do": [("at", 1.6), ("point", "designer.panel.objects", 3.4), ("at", 5.2), ("select", "greet"),
            ("at", 6.6), ("point", "designer.panel.properties", 4.0)]},
    {"chapter": "Running it",
     "say": "Let's see it run. The Run button, or Command R, builds the app, and opens its window. "
            "It takes a few seconds, the first time.",
     "do": [("at", 1.9), *run()]},
    {"say": "There it is: our app, in a window of its own. Let's type a name, and press Greet.",
     "do": [("at", 4.2), ("app_click_el", "#0.1.0"), ("app_type", "Ada", 6), ("app_click_el", "#0.1.1"),
            ("app_zoom_el", "#0.2", 1.8, 3.6, True)]},
    {"say": "Hello, Ada! A real window app. Now let's close it, and change a few things, without writing any code at all.",
     "do": [("at", 3.2), *stop()]},
    {"chapter": "Changing it",
     "say": "We'll start with the button. Click it in the designer, and the properties show its text. "
            "Let's change Greet, to Say hello.",
     "do": [("at", 1.9), ("select", "greet"), ("at", 3.6), ("point", "designer.prop.text", 2.2),
            ("at", 5.8), ("type_prop", "greet", "text", "Say hello", 9)]},
    {"say": "The question above it is a Text. Select it, and change its text too, to: Who's there?",
     "do": [("at", 2.3), ("select", "#0.0"), ("at", 4.2), ("type_prop", "#0.0", "text", "Who's there?", 10)]},
    {"say": "And let's make the greeting bigger. It's the empty Text under the box. Its font size: twenty eight pixels.",
     "do": [("at", 2.2), ("select", "#0.2"), ("at", 5.6), ("set_prop", "#0.2", "font-size", "28px")]},
    {"say": "Last, the window's title, shown in its title bar. Select the window itself, and type a new title: Hello There.",
     "do": [("at", 3.7), ("select", "#"), ("at", 6.3), ("type_prop", "#", "title", "Hello There", 9)]},
    {"chapter": "Running it again",
     "say": "Now, run it again, and see the changes.",
     "do": [("at", 0.6), *run()]},
    {"say": "A new title, a new question, and a new button. Let's try it once more: Sam, and Say hello.",
     "do": [("at", 1.0), ("app_point_el", "#0.0", 2.2), ("at", 3.8), ("app_click_el", "#0.1.0"), ("app_type", "Sam", 6),
            ("at", 6.6), ("app_click_el", "#0.1.1"), ("app_zoom_el", "#0.2", 1.8, 3.4, True)]},
    {"say": "Hello, Sam, in big letters. Every change we made in the designer is in the app.",
     "do": [("at", 0.3), ("happy", 1.4), ("at", 4.6), *stop()]},
    {"chapter": "The form as text",
     "say": "Behind the scenes, the designer writes our window down as text, in a file ending in dot slint. "
            "Here it is, in the Source view. You can edit it here too, but you never have to: the designer and the text always match.",
     "do": [("at", 5.4), ("mouse", "designer.tab.Source", True), ("cmd", "designer.view", {"path": FORM, "mode": "source"}),
            ("at", 7.4), ("point", "panel.editor", 3.4),
            ("at", 12.0), ("mouse", "designer.tab.Design", True), ("cmd", "designer.view", {"path": FORM, "mode": "design"})]},
    {"chapter": "Recap",
     "say": "Let's recap. A window app starts from New App. The designer shows the window as it will look, "
            "with the palette on the left, and the objects and their properties on the right. "
            "Select something, and change its properties. And Run opens the real window."},
    {"say": "In part two, we'll build a whole app, starting from an empty window: a word counter. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 6.7), ("website", 4.4), ("at", 7.1), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.4), ("at", 10.3), ("wave", 3.0)],
     "pause": 1.5},
]
