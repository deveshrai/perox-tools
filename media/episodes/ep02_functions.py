"""Rust from Zero, Part 2: Functions.

Writing our own functions: naming a set of instructions, calling it, handing it values
(parameters), and getting an answer back (return values, and why the last line has no
semicolon). A mistake on purpose, and a small temperature converter. About eight minutes.

The program, as it is at the end:

    fn main() {
        greet("Ada");
        greet("Sam");

        let total = add(2, 3);
        println!("2 + 3 = {total}");

        let warm = to_fahrenheit(20.0);
        println!("20 degrees Celsius is {warm} Fahrenheit");
    }

    fn greet(name: &str) {
        println!("Hello, {name}! Nice to meet you.");
    }

    fn add(a: i32, b: i32) -> i32 {
        a + b
    }

    fn to_fahrenheit(celsius: f64) -> f64 {
        celsius * 9.0 / 5.0 + 32.0
    }

Line numbers in the cues follow the file as it is at that moment.
"""

TITLE = "Rust from Zero"
PART = "Part 2 · Functions"
NEXT = "Next: Part 3 · Structures"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "functions — PeroxIDE"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Learn Rust from Zero, Part 2: Functions (Beginner Programming Tutorial)",
    "summary": "Part 2 of a series that teaches programming with Rust from the very beginning. "
               "You write your own functions: give a set of instructions a name, hand it values with parameters, "
               "and get an answer back with a return value. Along the way we make a mistake on purpose, read what Rust says, "
               "fix it, and build a small temperature converter. "
               "We use PeroxIDE, a free Rust editor with everything Rust needs built in.",
    "tags": ["rust", "learn rust", "rust tutorial", "rust for beginners", "programming for beginners",
             "learn programming", "rust programming", "functions", "parameters", "return values", "PeroxIDE"],
}

M = "src/main.rs"

SETUP = [
    ("view.zoom", {"factor": 1.15}),
]


def blank_line(n):
    """Makes line `n` an empty, indented line in main and puts the cursor at its end (an
    empty line may lose its indent when the cursor leaves it)."""
    return [("cmd", "editor.replace", {"path": M, "start_line": n, "start_column": 1,
                                       "end_line": n + 1, "end_column": 1, "text": "    \n"}),
            ("cmd", "editor.goto_line", {"line": n, "column": 5})]


def run(after=1.0):
    return [("keys", "⌘R"), ("cmd", "build.run"), ("wait_build", after)]


SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello again, and welcome back to Rust from Zero! I'm Rivet. "
            "Last time, we wrote our first program, ran it, and kept values in variables. "
            "In this part, we'll write our own functions. They're how programs are built: small, named pieces, that each do one job."},
    {"say": "If you're just joining us, everything here is done in PeroxIDE, a free editor for Rust. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 2.0), ("website", 8.2), ("at", 5.6), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.6)]},
    {"chapter": "A new program",
     "say": "Let's make a new console program, just like last time, and call it functions. "
            "And again, we'll clear the starting code, and begin with an empty file.",
     "do": [("cmd", "project.new", {"path": "{WORK}/functions", "template": "console"}),
            ("cmd", "terminal.run", {"command": "PS1='MyComputer \\\\$ '; PROMPT='MyComputer %# '; clear"}),
            ("cmd", "view.show", {"panel": "problems"}),
            ("at", 6.0), ("point", "explorer.src/main.rs", 2.4),
            ("at", 7.4), ("clear", M)]},
    {"chapter": "Recap: main",
     "say": "Remember, every Rust program starts in a function called main. f n, main, round brackets, and a curly brace. "
            "So main is already a function. It's the one Rust calls for us, when the program starts. Now, let's write one of our own.",
     "do": [("at", 4.8), ("type", "fn main() {", 5), ("type", "\n", 4), ("at", 8.8), ("point", (1, 1, 12), 2.8)]},
    {"chapter": "Your own function",
     "say": "Below main, we'll write a function called greet. The same shape: f n, the name greet, round brackets, and braces. "
            "Inside, one instruction: print line, hello, nice to meet you.",
     "do": [("cmd", "editor.goto_line", {"line": 3, "column": 999}), ("at", 4.4),
            ("type", "\n\nfn greet() {", 7), ("type", "\n", 4), ("point", (5, 4, 9), 2.2),
            ("at", 12.4), ("type", 'println!("Hello! Nice to meet you.");', 9)]},
    {"say": "If we ran the program now, nothing would happen. Writing a function doesn't run it. "
            "It only gives the instructions a name. To run them, we call the function, from main: its name, then round brackets, and a semicolon.",
     "do": [("at", 10.2), *blank_line(2), ("type", "greet();", 5), ("point", (2, 5, 13), 2.8)]},
    {"say": "And because it has a name, we can call it as often as we like. Let's call it twice, and run.",
     "do": [("at", 1.8), ("type", "\ngreet();", 5), ("at", 4.6), *run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.7, 4.6, True), ("at", 0.9), ("hop",)],
     "say": "There it is, twice. Rust started in main, and each time it met greet, it went off, ran greet's instructions, and came back."},
    {"chapter": "Parameters",
     "say": "Our greeting is a bit general. It would be nicer if it knew who it was greeting. "
            "We can hand a function a value when we call it. The function names that value, in its round brackets. "
            "That's called a parameter.",
     "do": [("at", 11.0), ("point", (6, 9, 11), 2.6)]},
    {"say": "Let's give greet a parameter called name. After it, a colon, and its type. For text like this, the type is ampersand s t r: "
            "the same type PeroxIDE showed us in grey, last time.",
     "do": [("at", 0.6), ("cmd", "editor.goto_line", {"line": 6, "column": 10}), ("type", "name: &str", 6),
            ("point", (6, 10, 14), 2.0), ("at", 7.6), ("point", (6, 16, 20), 3.8)]},
    {"say": "Now greet can use name, just like a variable. Let's put it into the greeting, with curly braces.",
     "do": [("at", 3.6), ("cmd", "editor.goto_line", {"line": 7, "column": 20}), ("type", ", {name}", 6),
            ("point", (7, 15, 28), 2.4)]},
    {"say": "And when we call greet, we put the value between the round brackets. Ada, in the first call, and Sam, in the second. "
            "The grey labels are PeroxIDE again, reminding us which parameter each value goes to.",
     "do": [("at", 4.2), ("cmd", "editor.goto_line", {"line": 2, "column": 11}), ("type", '"Ada"', 6),
            ("at", 5.9), ("cmd", "editor.goto_line", {"line": 3, "column": 11}), ("type", '"Sam"', 6),
            ("at", 8.3), ("point", (2, 11, 16), 3.6)]},
    {"say": "Let's run it.",
     "do": [*run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.7, 4.4, True), ("at", 2.6), ("happy", 1.4)],
     "say": "Hello, Ada. Hello, Sam. One function, and different results, depending on what we hand it."},
    {"chapter": "Returning a value",
     "say": "Functions can also give an answer back. Let's write one that adds two numbers. "
            "We'll call it add, and give it two parameters, a and b, separated by a comma. Both are i thirty two, a whole number.",
     "do": [("cmd", "editor.goto_line", {"line": 8, "column": 999}), ("at", 6.0),
            ("type", "\n\nfn add(a: i32, b: i32)", 7)]},
    {"say": "Then, to say the function gives an answer, we write an arrow, a dash and a greater than sign, and the type of the answer. "
            "Another i thirty two.",
     "do": [("at", 2.8), ("type", " -> i32 {", 4), ("type", "\n", 4), ("at", 5.6), ("point", (10, 24, 30), 3.0)]},
    {"say": "Inside, just a plus b. And notice: there's no semicolon at the end of this line. "
            "In Rust, the last line of a function, without a semicolon, is its answer. We say the function returns it.",
     "do": [("at", 0.8), ("type", "a + b", 5), ("at", 3.8), ("point", (11, 5, 10), 3.6)]},
    {"say": "Now, in main, we keep the answer in a variable. let total, equals, add, two, three. And print it.",
     "do": [("cmd", "editor.goto_line", {"line": 3, "column": 999}), ("at", 3.6),
            ("type", "\n\nlet total = add(2, 3);", 7), ("at", 7.9), ("type", '\nprintln!("2 + 3 = {total}");', 10)]},
    {"say": "And run.",
     "do": [*run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.7, 4.0, True), ("at", 1.0), ("hop",)],
     "say": "Two plus three is five. Add worked out the answer, and handed it back to main."},
    {"chapter": "A mistake on purpose",
     "say": "Now, let's make a mistake on purpose, because it's one everyone makes. "
            "We'll add a semicolon after a plus b, out of habit. And run.",
     "do": [("at", 5.6), ("cmd", "editor.goto_line", {"line": 14, "column": 10}), ("type", ";", 3),
            ("point", (14, 5, 11), 2.6), ("at", 8.7), *run(0.3), ("cmd", "view.show", {"panel": "problems"})]},
    {"say": "Rust refuses, with mismatched types. It expected an i thirty two, but the function gives back nothing. "
            "The semicolon turned our answer into an ordinary instruction, so there's no answer left to return. "
            "And look: Rust even suggests the fix. Remove this semicolon.",
     "do": [("at", 0.6), ("point", "panel.problems", 3.4), ("at", 14.4), ("point", "panel.problems", 4.0)]},
    {"say": "So, let's take it away, and everything's fine again. Don't worry when Rust stops you like this. "
            "It's catching mistakes before your program runs, and it usually tells you exactly what to do.",
     "do": [("at", 1.0), ("cmd", "editor.replace", {"path": M, "start_line": 14, "start_column": 10,
                                                    "end_line": 14, "end_column": 11, "text": ""}),
            ("point", (14, 5, 10), 2.4), ("cmd", "build.build"), ("cmd", "view.show", {"panel": "problems"}),
            ("wait_build", 0.2)]},
    {"chapter": "A temperature converter",
     "say": "Let's finish with something useful: a function that turns degrees Celsius into Fahrenheit. "
            "It takes one parameter, celsius. Its type is f sixty four: a number with a decimal point. And it returns another f sixty four.",
     "do": [("cmd", "editor.goto_line", {"line": 15, "column": 999}), ("at", 6.3),
            ("type", "\n\nfn to_fahrenheit(celsius: f64) -> f64 {", 12), ("type", "\n", 4), ("point", (17, 18, 30), 2.6)]},
    {"say": "To convert, we multiply by nine, divide by five, and add thirty two. "
            "Again, no semicolon, because that's the answer.",
     "do": [("at", 0.4), ("type", "celsius * 9.0 / 5.0 + 32.0", 9), ("at", 5.8), ("point", (18, 5, 31), 2.4)]},
    {"say": "Then, in main, we'll convert twenty degrees, keep the answer in a variable called warm, and print it.",
     "do": [("cmd", "editor.goto_line", {"line": 6, "column": 999}), ("at", 1.1),
            ("type", "\n\nlet warm = to_fahrenheit(20.0);", 10), ("at", 4.9),
            ("type", '\nprintln!("20 degrees Celsius is {warm} Fahrenheit");', 15)]},
    {"say": "And run it.",
     "do": [*run(1.2)]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.6, 5.0, True), ("at", 3.4), ("happy", 1.4)],
     "say": "Twenty degrees Celsius is sixty eight Fahrenheit. A warm day. "
            "Main called three different functions, and each one did one small job."},
    {"chapter": "Recap",
     "say": "Let's recap. A function is a named set of instructions, written with f n. Writing one doesn't run it: we call it, by its name and round brackets. "
            "Parameters hand it values, each with a name and a type. And an arrow, and a type, mean it returns an answer: "
            "the last line, without a semicolon."},
    {"say": "In part three, we'll make our own types, called structures, to keep values that belong together in one place. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 7.0), ("website", 4.8), ("at", 7.4), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 5.6), ("at", 11.6), ("wave", 3.0)],
     "pause": 1.5},
]
