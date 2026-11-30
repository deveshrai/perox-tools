"""Rust from Zero, Part 1: Your First Program.

For someone who has never programmed: what Rust is, making a program in PeroxIDE, the
shape of a Rust program (`fn main`, braces, statements), printing, running, and variables
(`let`, `mut`, types). About eight minutes.

Punctuation sets the pauses (record.py: a full stop is a breath, a comma a short one), so
it's placed for the ear, the way a calm teacher would speak.
"""

TITLE = "Rust from Zero"
PART = "Part 1 · Your First Program"
NEXT = "Next: Part 2 · Functions"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "hello — PeroxIDE"

# How words are said (subtitles keep the written form).
SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Learn Rust from Zero, Part 1: Your First Program (Beginner Programming Tutorial)",
    "summary": "Never written a line of code? This series teaches programming with Rust from the very beginning. "
               "In Part 1 you write your first Rust program, run it, and learn how a program is put together: "
               "the main function, printing text, variables, mutability and types. "
               "We use PeroxIDE, a free Rust editor with everything Rust needs built in.",
    "tags": ["rust", "learn rust", "rust tutorial", "rust for beginners", "programming for beginners",
             "learn programming", "rust programming", "first program", "variables", "PeroxIDE"],
}

M = "src/main.rs"

SETUP = [
    ("view.zoom", {"factor": 1.15}),
]

SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome to Rust from Zero! I'm Rivet. Over five short videos, we'll go from never having written a line of code, to writing real programs in Rust. "
            "In this first part, we'll write a program, run it, and look at how a Rust program is put together. You don't need to know anything about programming to follow along."},
    {"chapter": "What is Rust?",
     "say": "First, a word about Rust. Rust is a programming language: a way of writing instructions for a computer, precisely enough that it can follow them. "
            "It's fast, it's careful, and it catches a great many mistakes before your program ever runs. "
            "That makes it a very good language to learn with, because it tells you, clearly, when something isn't right."},
    {"chapter": "Getting PeroxIDE",
     "say": "We'll write our programs in PeroxIDE: Perox-I-D-E, or peroxide… you know, a chemical that causes rusting. "
            "It's an editor made for Rust, and everything Rust needs comes installed with it, so there's nothing else to set up. "
            "It's free, for Mac, Windows and Linux. The link to download it is on the screen, and in the description below. "
            "Here it is, just opened.",
     "spoken": "We'll write our programs in Perox I D E. Or, peroxide… you know, a chemical that causes rusting. "
               "It's an editor made for Rust, and everything Rust needs comes installed with it, so there's nothing else to set up. "
               "It's free, for Mac, Windows and Linux. The link to download it is on the screen, and in the description below. "
               "Here it is, just opened.",
     "do": [("at", 7.2), ("website", 13.6), ("at", 13.9), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 6.4)]},
    {"chapter": "A new program",
     "say": "Let's start a new program. From the File menu, choose New App. PeroxIDE offers a few kinds of app to start from. "
            "Most of them have windows, with buttons and text boxes, and we'll come to those later in the series. "
            "For now, we'll pick the simplest: a console program. That's a program that writes text, and reads what you type.",
     "do": [("at", 1.6), ("point", "menu.File", 2.4), ("cmd", "demo.new_app", {"template": "starter"}),
            ("at", 10.0), ("cmd", "demo.new_app", {"template": "console"})]},
    {"say": "We give it a folder, and PeroxIDE makes the program, and opens it. "
            "On the left is our project: the files that make up the program. In the middle is the main file, called main dot r s. "
            "The R S stands for Rust: every Rust file ends that way.",
     "do": [("cmd", "demo.new_app", {"close": True}),
            ("cmd", "project.new", {"path": "{WORK}/hello", "template": "console"}),
            # A short, neutral prompt in the terminal: "MyComputer %".
            ("cmd", "terminal.run", {"command": "PS1='MyComputer \\\\$ '; PROMPT='MyComputer %# '; clear"}),
            ("cmd", "view.show", {"panel": "problems"}),
            ("at", 3.8), ("point", "panel.explorer", 3.0), ("at", 7.4), ("point", "explorer.src/main.rs", 3.6)]},
    {"say": "The new program already does a little. But we'll begin with the simplest Rust program there is, and build it up ourselves. "
            "So, let's clear it, and start from an empty file.",
     "do": [("at", 6.0), ("clear", M)]},
    {"chapter": "The main function",
     "say": "Every Rust program starts in the same place: a function called main. A function is a named set of instructions. "
            "We write f n, for function. Then its name, main. Then a pair of round brackets, and then, a curly brace.",
     "do": [("at", 5.5), ("type", "fn main() {", 5), ("point", (1, 1, 12), 2.5)]},
    {"say": "Notice that PeroxIDE added the closing brace for us. "
            "Everything between these two braces is the body of main: the instructions the program follows, from top to bottom.",
     "do": [("at", 0.6), ("type", "\n", 4), ("point", (3, 1, 2), 2.6)]},
    {"chapter": "Printing text",
     "say": "Our first instruction will print a message. We write print line, with an exclamation mark. "
            "Then, in brackets and double quotes, the text we want to show: Hello, world. And we end the instruction with a semicolon.",
     "do": [("at", 2.5), ("type", 'println!("Hello, world!");', 8), ("point", (2, 5, 31), 3.0)]},
    {"say": "The exclamation mark tells us that print line is a macro, a special kind of function. Don't worry about the difference yet. "
            "The text in double quotes is called a string. And the semicolon marks the end of a statement, much like a full stop at the end of a sentence."},
    {"chapter": "Running it",
     "say": "Now, let's run it. The Run button, or Command R, builds the program, and starts it. "
            "The first build takes a moment, while Rust turns our text into a program the computer can run. That step is called compiling.",
     "do": [("at", 0.8), ("point", "toolbar.build.run", 2.6), ("at", 3.4), ("keys", "⌘R"), ("cmd", "build.run"), ("wait_build", 1.0)]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.7, 5.5, True), ("at", 3.2), ("hop",), ("happy", 1.4)],
     "say": "And there it is, in the terminal at the bottom: Hello, world. That's your first Rust program. "
            "Every program you'll ever write in Rust starts from this same shape: a main function, with instructions inside it."},
    {"chapter": "Variables",
     "say": "Next, variables. A variable is a name for a value, so we can keep it, and use it again. In Rust, we make one with the word let. "
            "Let's add a line: let name equal Ada, in quotes.",
     "do": [("cmd", "editor.goto_line", {"line": 2, "column": 999}), ("type", "\n\n", 4), ("at", 8.5),
            ("type", 'let name = "Ada";', 8), ("point", (4, 5, 22), 2.4)]},
    {"say": "You might notice something appear in grey, just after the name: a colon, and the letters ampersand s t r. We didn't type that. "
            "It's PeroxIDE, showing us the type that Rust has worked out for our variable. Don't worry about it for now. We'll come back to types in a moment.",
     "do": [("at", 0.8), ("point", (4, 13, 14), 6.5), ("caption", "Shown by PeroxIDE, not typed: the type Rust worked out", 7)]},
    {"say": "Now, we can use our variable. In print line, curly braces around a variable's name put its value into the text. "
            "So, hello, curly braces, name, prints: hello, Ada.",
     "do": [("at", 2.5), ("type", '\nprintln!("Hello, {name}!");', 8), ("point", (5, 22, 28), 2.6)]},
    {"say": "Let's run it again.",
     "do": [("keys", "⌘R"), ("cmd", "build.run"), ("wait_build", 1.0)]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.6, 4.0)],
     "say": "There's the new line: Hello, Ada. Rust was quicker this time, because it only had to compile what changed."},
    {"chapter": "Changing a variable: mut",
     "say": "Here's something Rust does differently from many languages. Let's make a variable called count, and set it to one. "
            "Then, we'll try to change it, by adding one to it.",
     "do": [("at", 3.5), ("type", "\n\nlet count = 1;\ncount = count + 1;\n", 8), ("type", 'println!("Count is {count}");', 9)]},
    {"say": "When we run this, Rust refuses. It says: cannot assign twice to an immutable variable. "
            "In Rust, a variable can't be changed after it's set, unless we say so. That's on purpose. "
            "It means a value can't change behind your back, and it makes programs much easier to reason about.",
     "do": [("keys", "⌘R"), ("cmd", "build.run"), ("wait_build", 0.3), ("cmd", "view.show", {"panel": "problems"}),
            ("at", 1.6), ("point", "panel.problems", 3.2)]},
    {"say": "To allow a variable to change, we add the word mut, short for mutable, just after let. Let's do that, and run it again.",
     "do": [("at", 3.5), ("cmd", "editor.goto_line", {"line": 7, "column": 9}), ("type", "mut ", 4), ("point", (7, 9, 12), 2.2), ("at", 7.0),
            ("keys", "⌘R"), ("cmd", "build.run"), ("wait_build", 1.0)]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.6, 3.6, True), ("at", 1.0), ("hop",)],
     "say": "Now it works: count is two. A good habit is to leave variables unchangeable, and only add mut when you really need it. "
            "Rust will even remind you, if you add it when you don't."},
    {"chapter": "Types",
     "say": "Every value in Rust has a type, which says what kind of value it is. That's what PeroxIDE was showing us, in grey. "
            "Most of the time, Rust works the type out for itself, but we can also write it down. "
            "Let's add three more variables: an age, which is a whole number. A height in metres, which has a decimal point. "
            "And whether we like Rust, which is either true, or false.",
     "do": [("cmd", "editor.goto_line", {"line": 9, "column": 999}), ("at", 11.0),
            ("type", "\n\nlet age: u32 = 36;\nlet height = 1.68;\nlet likes_rust = true;\n", 9)]},
    {"say": "For age, we wrote the type ourselves, after a colon: u thirty two, a whole number that can't be negative. "
            "Height is a number with a decimal point, which Rust calls a float. And likes rust is a boolean: true, or false. "
            "Let's print them all.",
     "do": [("at", 0.3), ("point", (11, 14, 17), 3.0), ("at", 4.4), ("point", (12, 9, 15), 2.4), ("at", 7.0), ("point", (13, 9, 19), 2.4),
            ("at", 10.0), ("type", 'println!("{name} is {age}, {height} m tall. Likes Rust: {likes_rust}");', 11)]},
    {"say": "And run.",
     "do": [("keys", "⌘R"), ("cmd", "build.run"), ("wait_build", 1.2)]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.6, 4.5, True), ("at", 3.6), ("happy", 1.4)],
     "say": "Ada is thirty six, one point six eight metres tall, and she likes Rust. "
            "Our program now keeps values, prints them, and changes one of them."},
    {"chapter": "Recap",
     "say": "Let's recap. A Rust program starts in a function called main. Instructions inside it run from top to bottom, and each one ends with a semicolon. "
            "Print line shows text, and curly braces put a value into it. Let makes a variable, which can't change, unless we add mut. "
            "And every value has a type, which Rust usually works out for us."},
    {"say": "In part two, we'll write our own functions: how to give a set of instructions a name, hand it values, and get an answer back. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 7.9), ("website", 4.6), ("at", 8.2), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 5.8), ("at", 12.3), ("wave", 3.0)],
     "pause": 1.5},
]
