"""Rust from Zero, Part 5: Lists and a Little Program.

Keeping many values in a list (a Vec): making one with vec!, adding with push,
reading by index (from zero) and len, going through it with for. Then reading what
someone types (stdin, a String, parse), a little floor-area program that puts the
series together, and a mistake on purpose at run time: a word where a number goes, and
what unwrap does about it. About eight minutes.

The program, as it is at the end:

    fn main() {
        let mut areas = vec![12.0, 15.75];
        areas.push(8.5);
        println!("{areas:?}");
        println!("The first is {}, and there are {}.", areas[0], areas.len());

        let width = ask("Width of the new room, in metres?");
        let height = ask("And its height?");
        areas.push(width * height);

        let mut total = 0.0;
        for area in &areas {
            total += area;
        }
        println!("{} rooms, {total} square metres in all.", areas.len());
    }

    fn ask(question: &str) -> f64 {
        println!("{question}");
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer).unwrap();
        answer.trim().parse().unwrap()
    }

Line numbers in the cues follow the file as it is at that moment.
"""

TITLE = "Rust from Zero"
PART = "Part 5 · Lists and a Little Program"
NEXT = "Next: Part 6 · Handling Mistakes"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "floor_plan — PeroxIDE"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Learn Rust from Zero, Part 5: Lists and a Little Program (Beginner Programming Tutorial)",
    "summary": "Part 5 of a series that teaches programming with Rust from the very beginning. "
               "You keep many values in a list (a Vec), add to it, read from it and go through it with a loop, "
               "then read what someone types and put the whole series together in a little floor-area program. "
               "Along the way we type a word where a number should go, and see what Rust does. "
               "We use PeroxIDE, a free Rust editor with everything Rust needs built in.",
    "tags": ["rust", "learn rust", "rust tutorial", "rust for beginners", "programming for beginners",
             "learn programming", "rust programming", "vec", "lists", "user input", "stdin", "PeroxIDE"],
}

M = "src/main.rs"

SETUP = [
    ("view.zoom", {"factor": 1.15}),
]


def run(after=1.0):
    return [("keys", "⌘R"), ("cmd", "build.run"), ("wait_build", after)]


def goto(line, column=999):
    return ("cmd", "editor.goto_line", {"line": line, "column": column})


def answer(text):
    """Types an answer into the running program, in the terminal."""
    return ("cmd", "terminal.run", {"command": text})


SEGMENTS = [
    {"chapter": "Welcome",
     "do": [("wave", 3.0)],
     "say": "Hello, and welcome back to Rust from Zero! I'm Rivet. "
            "In this part, we'll keep lists of values, read what someone types, and put everything we've learned so far together, in a little program."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.6), ("website", 7.4), ("at", 5.0), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.2)]},
    {"chapter": "A new program",
     "say": "We're back with rooms and their areas. Let's make a new console program called floor plan, and start with an empty main.",
     "do": [("cmd", "project.new", {"path": "{WORK}/floor_plan", "template": "console"}),
            ("cmd", "terminal.run", {"command": "PS1='MyComputer \\\\$ '; PROMPT='MyComputer %# '; clear"}),
            ("cmd", "view.show", {"panel": "problems"}),
            ("at", 4.3), ("point", "explorer.src/main.rs", 1.8),
            ("at", 6.0), ("clear", M), ("type", "fn main() {", 8), ("type", "\n", 4)]},
    {"chapter": "A list: Vec",
     "say": "So far, each variable has held one value. To keep many, we use a list, which Rust calls a vec, short for vector. "
            "let mut areas equal vec, an exclamation mark, and in square brackets, the values, with commas between: twelve, and fifteen point seven five.",
     "do": [("at", 9.2), ("type", "let mut areas = vec![12.0, 15.75];", 6), ("at", 15.8), ("point", (2, 21, 38), 2.6)]},
    {"say": "Because it's mutable, the list can grow. areas dot push, eight point five, adds a value at the end. "
            "And, as with our room in part three, colon question mark prints the whole list.",
     "do": [("at", 3.0), ("type", "\nareas.push(8.5);", 8), ("point", (3, 5, 20), 2.4),
            ("at", 9.0), ("type", '\nprintln!("{areas:?}");', 9)]},
    {"say": "Let's run it.",
     "do": [*run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.7, 4.2, True), ("at", 1.4), ("hop",)],
     "say": "There's our list: twelve, fifteen point seven five, and eight point five, in the order we put them in."},
    {"chapter": "Reading from a list",
     "say": "To get one value out, we put its position in square brackets, after the list's name. "
            "But here's a surprise: positions start at zero. So areas, zero, is the first. "
            "And areas dot len, short for length, says how many there are.",
     "do": [goto(4), ("at", 1.0), ("type", '\nprintln!("The first is {}, and there are {}.", areas[0], areas.len());', 12),
            ("at", 10.0), ("point", (5, 52, 60), 2.6), ("at", 13.4), ("point", (5, 62, 73), 2.4)]},
    {"say": "Run it again.",
     "do": [*run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.7, 4.0, True)],
     "say": "The first is twelve, and there are three. Counting from zero takes a little getting used to, but every list in Rust works that way."},
    {"chapter": "Going through a list",
     "say": "Now, the total. We start with a total of zero, and then, with a for loop, we go through the list, one area at a time. "
            "For area in, ampersand areas.",
     "do": [goto(5), ("at", 2.6), ("type", "\n\nlet mut total = 0.0;", 8), ("at", 8.8), ("type", "\nfor area in &areas {", 8), ("type", "\n", 4),
            ("point", (8, 17, 23), 2.4)]},
    {"say": "The ampersand means the loop only looks at the list, and leaves it for us to use afterwards. "
            "Each time round, we add the area to the total: total, plus equals, area.",
     "do": [("at", 9.0), ("type", "total += area;", 8), ("point", (9, 9, 23), 2.2)]},
    {"say": "After the loop, we print how many rooms, and the total. Let's run it.",
     "do": [goto(10), ("at", 1.2), ("type", '\nprintln!("{} rooms, {total} square metres in all.", areas.len());', 20), ("at", 4.6), *run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.7, 4.4, True), ("at", 2.6), ("happy", 1.4)],
     "say": "Three rooms, thirty six point two five square metres in all."},
    {"chapter": "Reading what someone types",
     "say": "Our list is fixed in the program. Let's let the person using it add a room of their own. "
            "For that, we'll write a function, below main, called ask. It shows a question, and returns the number the person types.",
     "do": [goto(12), ("at", 7.8), ("type", "\n\nfn ask(question: &str) -> f64 {", 9), ("type", "\n", 4),
            ("at", 12.8), ("point", (14, 24, 30), 2.4)]},
    {"say": "First, print the question. Then, a String called answer, for the text that's typed. "
            "A String is text the program can change, and String colon colon new makes an empty one.",
     "do": [("at", 1.2), ("type", 'println!("{question}");', 10), ("at", 3.4), ("type", "\nlet mut answer = String::new();", 10)]},
    {"say": "This next line reads what the person types, up to the Enter key, into answer. "
            "It's a mouthful, but you'll write it the same way every time.",
     "do": [("at", 0.6), ("type", "\nstd::io::stdin().read_line(&mut answer).unwrap();", 12), ("at", 5.4), ("point", (17, 22, 44), 3.0)]},
    {"say": "Last, trim takes off the Enter key at the end, and parse turns the text into a number. That's the answer, so no semicolon.",
     "do": [("at", 0.4), ("type", "\nanswer.trim().parse().unwrap()", 10), ("at", 6.0), ("point", (18, 5, 26), 2.6)]},
    {"chapter": "The little program",
     "say": "Now, back in main, after the first lines, we ask for a new room's width, and its height, "
            "and push its area, width times height, onto the list.",
     "do": [goto(5), ("at", 2.6), ("type", '\n\nlet width = ask("Width of the new room, in metres?");', 13),
            ("type", '\nlet height = ask("And its height?");', 13), ("type", "\nareas.push(width * height);", 10),
            ("point", (9, 5, 31), 2.6)]},
    {"say": "Let's run it. This time, the program waits for us, in the terminal.",
     "do": [*run(1.2), ("at", 3.2), ("point", "panel.terminal", 2.4)]},
    {"say": "Four metres wide. And two and a half high.",
     "do": [("at", 0.3), answer("4"), ("at", 1.9), answer("2.5")]},
    {"do": [("at", 0.4), ("zoom", "panel.terminal", 1.6, 5.4, True), ("at", 3.8), ("happy", 1.6)],
     "say": "Four rooms now, forty six point two five square metres in all: our ten square metre room is on the list. "
            "Variables, functions, decisions, loops, and a list, all in one little program."},
    {"chapter": "A mistake on purpose",
     "say": "One last mistake on purpose. Let's run it again, and this time, type a word, where a number should go.",
     "do": [("at", 2.6), *run(1.2), ("at", 6.4), answer("four")]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.6, 6.0, True)],
     "say": "Rust stops the program, with what it calls a panic. Parse couldn't make a number out of four, the word. "
            "And unwrap means: I'm sure this worked, and if it didn't, stop. Stopping is better than carrying on with nonsense. "
            "In part six, we'll make it ask again instead."},
    {"chapter": "Recap",
     "say": "Let's recap. A vec is a list of values: vec, exclamation mark, square brackets. push adds to it, square brackets read from it, counting from zero, and len says how many. "
            "A for loop goes through a list. And read line, trim, and parse turn what someone types into a number."},
    {"say": "You've gone from your very first line of code to a program that talks to the person using it. "
            "In part six, we'll handle mistakes like that one, so the program asks again, instead of stopping. If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 11.0), ("website", 4.4), ("at", 11.4), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.6), ("at", 15.4), ("wave", 3.0)],
     "pause": 1.5},
]
