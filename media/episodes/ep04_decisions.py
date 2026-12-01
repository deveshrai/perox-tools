"""Rust from Zero, Part 4: Decisions and Repetition.

Making decisions with if, else if and else, comparing with > and == (a mistake on
purpose: = in an if, and Rust's suggestion), then repeating with while, for over a range,
and loop with break. About eight minutes.

The program, as it is at the end:

    fn main() {
        let temperature = 18;
        if temperature > 20 {
            println!("It's warm.");
        } else if temperature > 10 {
            println!("It's mild.");
        } else {
            println!("It's cold.");
        }
        if temperature == 18 {
            println!("Exactly eighteen!");
        }

        let mut seconds = 3;
        while seconds > 0 {
            println!("{seconds}...");
            seconds -= 1;
        }
        println!("Lift off!");

        for n in 1..=5 {
            println!("{n} times 3 is {}", n * 3);
        }

        let mut tries = 0;
        loop {
            tries += 1;
            if tries == 3 {
                break;
            }
        }
        println!("Stopped after {tries} tries.");
    }

Line numbers in the cues follow the file as it is at that moment.
"""

TITLE = "Rust from Zero"
PART = "Part 4 · Decisions and Repetition"
NEXT = "Next: Part 5 · Lists and a Little Program"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "decisions — PeroxIDE"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Learn Rust from Zero, Part 4: Decisions and Repetition (Beginner Programming Tutorial)",
    "summary": "Part 4 of a series that teaches programming with Rust from the very beginning. "
               "Your programs make decisions with if, else if and else, and repeat things with while, for and loop. "
               "Along the way we make a mistake on purpose, a single equals sign in an if, and let Rust tell us the fix. "
               "We use PeroxIDE, a free Rust editor with everything Rust needs built in.",
    "tags": ["rust", "learn rust", "rust tutorial", "rust for beginners", "programming for beginners",
             "learn programming", "rust programming", "if else", "loops", "for loop", "while loop", "PeroxIDE"],
}

M = "src/main.rs"

SETUP = [
    ("view.zoom", {"factor": 1.15}),
]


def run(after=1.0):
    return [("keys", "⌘R"), ("cmd", "build.run"), ("wait_build", after)]


def goto(line, column=999):
    return ("cmd", "editor.goto_line", {"line": line, "column": column})


SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome back to Rust from Zero! I'm Rivet. "
            "So far, our programs have run every instruction, once, from top to bottom. "
            "In this part, they'll make decisions, and repeat things."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.6), ("website", 7.4), ("at", 5.0), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.2)]},
    {"chapter": "A new program",
     "say": "Let's make a new console program called decisions, and start, as always, with an empty file, and main.",
     "do": [("cmd", "project.new", {"path": "{WORK}/decisions", "template": "console"}),
            ("cmd", "terminal.run", {"command": "PS1='MyComputer \\\\$ '; PROMPT='MyComputer %# '; clear"}),
            ("cmd", "view.show", {"panel": "problems"}),
            ("at", 3.0), ("point", "explorer.src/main.rs", 2.0),
            ("at", 4.6), ("clear", M), ("type", "fn main() {", 8), ("type", "\n", 4)]},
    {"chapter": "if",
     "say": "We'll start with a temperature: let temperature equal eighteen. "
            "Now, a decision. We write if, then a condition, then curly braces. "
            "If temperature is greater than twenty, print, it's warm.",
     "do": [("at", 1.8), ("type", "let temperature = 18;", 8), ("type", "\n", 4),
            ("at", 7.4), ("type", "if ", 4), ("at", 11.3), ("type", "temperature > 20 {", 8), ("type", "\n", 4),
            ("type", 'println!("It\'s warm.");', 10)]},
    {"say": "The condition is a question with a yes or no answer: is temperature greater than twenty? "
            "In Rust, that answer is a boolean, true or false, like the one we met in part one. "
            "If it's true, the instructions in the braces run. If it's false, they're skipped.",
     "do": [("at", 3.6), ("point", (3, 8, 24), 3.4)]},
    {"chapter": "else",
     "say": "We can also say what to do otherwise, with else. After the closing brace, else, and another pair of braces. "
            "Print, it's cold.",
     "do": [("at", 5.6), goto(5, 6), ("type", " else {", 6), ("type", "\n", 4), ("point", (5, 7, 11), 2.2),
            ("at", 8.6), ("type", 'println!("It\'s cold.");', 10)]},
    {"say": "Let's run it.",
     "do": [*run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.7, 4.6, True)],
     "say": "It's cold. Eighteen isn't greater than twenty, so the else part ran. "
            "But eighteen degrees isn't really cold, is it?"},
    {"chapter": "else if",
     "say": "We can ask more than one question, with else if. Between the two, we add, else if temperature is greater than ten, "
            "print, it's mild. Rust asks each question in turn, and runs the first one that's true.",
     "do": [("at", 4.4), goto(5, 6), ("type", " else if temperature > 10 {", 8), ("type", "\n", 4),
            ("type", 'println!("It\'s mild.");', 10), ("at", 11.0), ("point", (5, 7, 31), 2.6)]},
    {"say": "Run it again.",
     "do": [*run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.7, 4.0, True), ("at", 1.2), ("hop",)],
     "say": "It's mild. Much better."},
    {"chapter": "A mistake on purpose",
     "say": "Now, let's check for exactly eighteen. Here's a mistake almost everyone makes: "
            "if temperature equals eighteen, with a single equals sign. Print, exactly eighteen. And run.",
     "do": [goto(9), ("at", 5.9), ("type", "\nif temperature = 18 {", 8), ("type", "\n", 4),
            ("at", 10.0), ("type", 'println!("Exactly eighteen!");', 11), ("at", 13.0), *run(0.3),
            ("cmd", "view.show", {"panel": "problems"})]},
    {"say": "Mismatched types: Rust expected a boolean. A single equals sign doesn't ask a question. It sets a value, like let does. "
            "To ask whether two things are equal, we use two equals signs. And Rust says so: you might have meant to compare for equality.",
     "do": [("at", 0.4), ("point", "panel.problems", 3.6), ("at", 16.4), ("point", "panel.problems", 3.0)]},
    {"say": "So, we add the second equals sign. Now it's a question, and the answer is true.",
     "do": [("at", 1.1), goto(10, 20), ("type", "=", 3), ("point", (10, 8, 25), 2.6),
            ("cmd", "build.build"), ("cmd", "view.show", {"panel": "problems"}), ("wait_build", 0.2)]},
    {"chapter": "while",
     "say": "Now, repeating. The simplest way is while: it repeats its instructions, for as long as a condition is true. "
            "Let's count down to a launch. let mut seconds equal three. While seconds is greater than zero.",
     "do": [goto(12), ("at", 10.8), ("type", "\n\nlet mut seconds = 3;", 8), ("at", 13.1), ("type", "\nwhile seconds > 0 {", 8), ("type", "\n", 4)]},
    {"say": "Inside, print the seconds. Then take one away: seconds, minus equals, one. "
            "That's a short way to write: seconds equals seconds minus one.",
     "do": [("at", 0.9), ("type", 'println!("{seconds}...");', 10), ("at", 4.8), ("type", "\nseconds -= 1;", 6),
            ("at", 7.4), ("point", (17, 9, 22), 3.5)]},
    {"say": "And when the loop is done, print, lift off. Let's run it.",
     "do": [goto(18), ("at", 1.4), ("type", '\nprintln!("Lift off!");', 10), ("at", 4.0), *run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.6, 5.6, True), ("at", 2.0), ("hop",)],
     "say": "Three, two, one, lift off! Each time round, seconds went down by one, and when it reached zero, "
            "the condition was false, and the loop stopped. And above it, exactly eighteen."},
    {"chapter": "for",
     "say": "When we know how many times to repeat, there's for. For n in one, dot dot equals, five. "
            "That's a range: every whole number from one up to five, and five included.",
     "do": [goto(19), ("at", 3.6), ("type", "\n\nfor n in 1..=5 {", 6), ("type", "\n", 4), ("at", 7.0), ("point", (21, 14, 19), 3.0)]},
    {"say": "Each time round, n is the next number. Let's print the three times table: n, times three, is, n star three. "
            "A star is how we write times.",
     "do": [("at", 6.2), ("type", 'println!("{n} times 3 is {}", n * 3);', 10), ("at", 10.3), ("point", (22, 39, 44), 2.4)]},
    {"say": "And run.",
     "do": [*run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.6, 4.6, True), ("at", 2.6), ("happy", 1.4)],
     "say": "One times three is three, up to five times three is fifteen. Five lines, from three lines of code."},
    {"chapter": "loop and break",
     "say": "Last, there's loop. It repeats forever, until we tell it to stop, with break. "
            "Let's count some tries. let mut tries equal zero. Then loop, and braces.",
     "do": [goto(23), ("at", 9.0), ("type", "\n\nlet mut tries = 0;", 8), ("at", 11.3), ("type", "\nloop {", 6), ("type", "\n", 4)]},
    {"say": "Inside, add one to tries. Then a decision: if tries is equal to three, break. That's the way out.",
     "do": [("at", 1.0), ("type", "tries += 1;", 8), ("at", 4.4), ("type", "\nif tries == 3 {", 8), ("type", "\n", 4),
            ("type", "break;", 5), ("at", 7.3), ("point", (29, 13, 19), 2.6)]},
    {"say": "After the loop, print how many tries it took. And run.",
     "do": [goto(31), ("at", 1.4), ("type", '\nprintln!("Stopped after {tries} tries.");', 16), ("at", 4.1), *run(1.2)]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.6, 4.4, True), ("at", 2.2), ("happy", 1.4)],
     "say": "Stopped after three tries. Without the break, it would have gone on forever."},
    {"chapter": "Recap",
     "say": "Let's recap. if runs instructions only when a condition is true. else if asks another question, and else catches everything else. "
            "To compare, we use greater than, less than, and two equals signs for equal. "
            "while repeats while a condition is true, for repeats over a range, and loop repeats until break."},
    {"say": "In part five, we'll keep lists of values, read what someone types, and put everything together, in a little program. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 9.0), ("website", 4.4), ("at", 9.4), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.6), ("at", 12.0), ("wave", 3.0)],
     "pause": 1.5},
]
