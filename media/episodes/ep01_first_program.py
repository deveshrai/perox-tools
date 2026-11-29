"""Rust from Zero, Part 1: Your First Program.

For someone who has never programmed: what Rust is, making a program in PeroxIDE, the
shape of a Rust program (`fn main`, braces, statements), printing, running, and variables
(`let`, `mut`, types). About eight minutes.
"""

TITLE = "Rust from Zero"
PART = "Part 1 · Your First Program"
NEXT = "Next: Part 2 · Functions"

M = "src/main.rs"

SETUP = [
    ("view.zoom", {"factor": 1.15}),
]

SEGMENTS = [
    {"say": "Hello, and welcome to Rust from Zero. Over five short videos, we'll go from never having written a line of code, to writing real programs in Rust. "
            "In this first part, we'll write a program, run it, and look at how a Rust program is put together. You don't need to know anything about programming to follow along."},
    {"say": "First, a word about Rust. Rust is a programming language: a way of writing instructions for a computer, precisely enough that it can follow them. "
            "It's fast, it's careful, and it catches a great many mistakes before your program ever runs. That makes it a very good language to learn with, because it tells you, clearly, when something isn't right."},
    {"say": "We'll write our programs in PeroxIDE. It's an editor made for Rust, and everything Rust needs comes installed with it, so there's nothing else to set up. "
            "Here it is, just opened."},
    {"say": "Let's start a new program. From the File menu, choose New App. PeroxIDE offers a few kinds of app to start from. "
            "Most of them have windows, with buttons and text boxes, and we'll come to those later in the series. For now, we'll pick the simplest: a console program. "
            "That's a program that writes text, and reads what you type.",
     "do": [("at", 2.0), ("caption", "File  ›  New App…", 4), ("cmd", "demo.new_app", {"template": "starter"}),
            ("at", 9.0), ("cmd", "demo.new_app", {"template": "console"}), ("at", 14.0),
            ("caption", "Console Program", 3)]},
    {"say": "We give it a folder, and PeroxIDE makes the program, and opens it. On the left is our project: the files that make up the program. In the middle is the main file, called main dot r s. "
            "The R S stands for Rust: every Rust file ends that way.",
     "do": [("cmd", "demo.new_app", {"close": True}),
            ("cmd", "project.new", {"path": "{WORK}/hello", "template": "console"}),
            ("wait", 1.0), ("caption", "src/main.rs", 4),
            # A short, neutral prompt in the terminal (not the recording machine's).
            ("cmd", "terminal.run", {"command": "PS1='\\W \\$ '; PROMPT='%1~ %# '; clear"}),
            ("cmd", "view.show", {"panel": "problems"})]},
    {"say": "The new program already does a little, but we'll begin with the simplest Rust program there is, and build it up ourselves. So let's clear it, and start from an empty file.",
     "do": [("at", 5.0), ("clear", M)]},
    {"say": "Every Rust program starts in the same place: a function called main. A function is a named set of instructions. "
            "We write f n, for function, then its name, main, then a pair of round brackets, and then a curly brace.",
     "do": [("at", 4.5), ("type", "fn main() {", 6)]},
    {"say": "Notice that PeroxIDE added the closing brace for us. Everything between these two braces is the body of main: the instructions the program follows, from top to bottom.",
     "do": [("at", 1.5), ("type", "\n", 4)]},
    {"say": "Our first instruction will print a message. We write print line, with an exclamation mark, then, in brackets and double quotes, the text we want to show: Hello, world. And we end the instruction with a semicolon.",
     "do": [("at", 2.0), ("type", 'println!("Hello, world!");', 9)]},
    {"say": "The exclamation mark tells us print line is a macro, a special kind of function. Don't worry about the difference yet. The text in double quotes is called a string. "
            "And the semicolon marks the end of a statement, much like a full stop at the end of a sentence."},
    {"say": "Now let's run it. The Run button, or Command R, builds the program, and starts it. The first build takes a moment, while Rust turns our text into a program the computer can run. That step is called compiling.",
     "do": [("at", 2.5), ("keys", "⌘R"), ("cmd", "build.run"), ("wait_build", 1.0)]},
    {"say": "And there it is, in the terminal at the bottom: Hello, world. That's your first Rust program. Every program you'll ever write in Rust starts from this same shape: a main function, with instructions inside it."},
    {"say": "Next, variables. A variable is a name for a value, so we can keep it, and use it again. In Rust, we make one with the word let. Let's add a line: let name equal Ada, in quotes.",
     "do": [("cmd", "editor.goto_line", {"line": 2, "column": 999}), ("type", "\n\n", 4), ("at", 7.5),
            ("type", 'let name = "Ada";', 9)]},
    {"say": "Now we can use it. In print line, curly braces around a variable's name put its value into the text. So hello, curly braces, name, prints hello, Ada.",
     "do": [("at", 2.0), ("type", '\nprintln!("Hello, {name}!");', 9)]},
    {"say": "Let's run it again.",
     "do": [("keys", "⌘R"), ("cmd", "build.run"), ("wait_build", 1.0)]},
    {"say": "There's the new line. Hello, Ada. Rust was quicker this time, because it only had to compile what changed."},
    {"say": "Here's something Rust does differently from many languages. Let's make a variable called count, set it to one, and then try to change it, by adding one to it.",
     "do": [("at", 3.0), ("type", "\n\nlet count = 1;\ncount = count + 1;\n", 9), ("type", 'println!("Count is {count}");', 10)]},
    {"say": "When we run this, Rust refuses. It says it cannot assign twice to an immutable variable. In Rust, a variable can't be changed after it's set, unless we say so. "
            "That's on purpose: it means a value can't change behind your back, and it makes programs much easier to reason about.",
     "do": [("keys", "⌘R"), ("cmd", "build.run"), ("wait_build", 0.3), ("cmd", "view.show", {"panel": "problems"})]},
    {"say": "To allow a variable to change, we add the word mut, short for mutable, after let. Let's do that, and run it again.",
     "do": [("at", 3.0), ("cmd", "editor.goto_line", {"line": 7, "column": 9}), ("type", "mut ", 5), ("at", 6.0),
            ("keys", "⌘R"), ("cmd", "build.run"), ("wait_build", 1.0)]},
    {"say": "Now it works. Count is two. A good habit is to leave variables unchangeable, and only add mut when you really need it. Rust will even remind you, if you add it when you don't."},
    {"say": "Every value in Rust has a type, which says what kind of value it is. Most of the time, Rust works the type out for itself. But we can also write it down. "
            "Let's add three more variables: an age, which is a whole number, a height in metres, which has a decimal point, and whether we like Rust, which is either true or false.",
     "do": [("cmd", "editor.goto_line", {"line": 9, "column": 999}), ("at", 8.0),
            ("type", "\n\nlet age: u32 = 36;\nlet height = 1.68;\nlet likes_rust = true;\n", 10)]},
    {"say": "For age, we wrote the type ourselves, after a colon: u thirty two, a whole number that can't be negative. Height is a number with a decimal point, which Rust calls a float. "
            "And likes rust is a boolean: true, or false. Let's print them all.",
     "do": [("at", 9.0), ("type", 'println!("{name} is {age}, {height} m tall. Likes Rust: {likes_rust}");', 12)]},
    {"say": "And run.",
     "do": [("keys", "⌘R"), ("cmd", "build.run"), ("wait_build", 1.2)]},
    {"say": "Ada is thirty six, one point six eight metres tall, and she likes Rust. Our program now keeps values, prints them, and changes one of them."},
    {"say": "Let's recap. A Rust program starts in a function called main. Instructions inside it run from top to bottom, and each ends with a semicolon. "
            "Print line shows text, and curly braces put a value into it. Let makes a variable, which can't change unless we add mut. And every value has a type, which Rust usually works out for us."},
    {"say": "In part two, we'll write our own functions: how to give a set of instructions a name, hand it values, and get an answer back. See you there.",
     "pause": 1.5},
]
