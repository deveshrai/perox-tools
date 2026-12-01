"""Rust from Zero, Part 6: Handling Mistakes.

Three mistakes on purpose, and what Rust gives us for each: a list used up by a for loop
(moving, and borrowing with &), a position past the end of a list (a panic, then Option
with get and match), and a word where a number goes (Result with match, asking again
instead of stopping). About eight minutes.

The program, as it is at the end:

    fn main() {
        let areas = vec![12.0, 15.75, 8.5];
        let mut total = 0.0;
        for area in &areas {
            total += area;
        }
        println!("{} rooms, {total} square metres.", areas.len());

        match areas.get(5) {
            Some(area) => println!("Room 5 is {area} square metres."),
            None => println!("There's no room 5."),
        }

        let width = ask("Width of the new room, in metres?");
        println!("Got it: {width} metres.");
    }

    fn ask(question: &str) -> f64 {
        loop {
            println!("{question}");
            let mut answer = String::new();
            std::io::stdin().read_line(&mut answer).unwrap();
            match answer.trim().parse() {
                Ok(number) => return number,
                Err(_) => println!("That's not a number. Try again."),
            }
        }
    }

Line numbers in the cues follow the file as it is at that moment.
"""

TITLE = "Rust from Zero"
PART = "Part 6 · Handling Mistakes"
NEXT = "Next: apps with windows, in PeroxIDE"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "careful_rooms — PeroxIDE"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Learn Rust from Zero, Part 6: Handling Mistakes (Beginner Programming Tutorial)",
    "summary": "Part 6 of a series that teaches programming with Rust from the very beginning. "
               "Three mistakes on purpose, and how Rust helps with each: a list used up by a loop (moving and borrowing), "
               "a position past the end of a list (Option, with get and match), and a word typed where a number goes "
               "(Result, with match, so the program asks again instead of stopping). "
               "We use PeroxIDE, a free Rust editor with everything Rust needs built in.",
    "tags": ["rust", "learn rust", "rust tutorial", "rust for beginners", "programming for beginners",
             "learn programming", "rust programming", "ownership", "borrowing", "option", "result", "match", "PeroxIDE"],
}

M = "src/main.rs"

SETUP = [
    ("view.zoom", {"factor": 1.15}),
]

# Line 9 before it's replaced with a match (its last column, for editor.replace).
INDEXED = '    println!("Room 5 is {} square metres.", areas[5]);'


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
            "Last time, our program stopped when someone typed a word instead of a number. "
            "In this part, we'll make three mistakes on purpose, and see how Rust helps us handle each one."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.6), ("website", 7.4), ("at", 5.0), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.2)]},
    {"chapter": "A new program",
     "say": "A new console program, called careful rooms. And once more, our list of room areas, and a loop that adds them up. "
            "But this time, we'll leave out the ampersand.",
     "do": [("cmd", "project.new", {"path": "{WORK}/careful_rooms", "template": "console"}),
            ("cmd", "terminal.run", {"command": "PS1='MyComputer \\\\$ '; PROMPT='MyComputer %# '; clear"}),
            ("cmd", "view.show", {"panel": "problems"}),
            ("at", 2.6), ("clear", M), ("type", "fn main() {", 8), ("type", "\n", 4),
            ("type", "let areas = vec![12.0, 15.75, 8.5];", 12), ("type", "\nlet mut total = 0.0;", 12),
            ("type", "\nfor area in areas {", 10), ("type", "\n", 4), ("type", "total += area;", 10)]},
    {"chapter": "Moving and borrowing",
     "say": "After the loop, we print how many rooms there are, and the total. And run.",
     "do": [goto(6), ("at", 0.6), ("type", '\nprintln!("{} rooms, {total} square metres.", areas.len());', 20), ("at", 4.0),
            *run(0.3), ("cmd", "view.show", {"panel": "problems"})]},
    {"say": "Rust says: borrow of moved value, areas. Without the ampersand, the for loop takes the list, and uses it up, one area at a time. "
            "Rust calls that moving it. Once the loop is done, the list has gone, so there's nothing left to ask the length of.",
     "do": [("at", 1.4), ("point", "panel.problems", 3.4), ("at", 6.6), ("point", (4, 17, 22), 3.4)]},
    {"say": "And Rust suggests the fix: add an ampersand. With it, the loop borrows the list. It looks at each area, and gives the list back afterwards.",
     "do": [("at", 1.4), ("point", "panel.problems", 2.4), ("at", 4.0), goto(4, 17), ("type", "&", 3), ("point", (4, 17, 23), 3.0)]},
    {"say": "Every value in Rust has one owner, and you can lend it out, with an ampersand, without giving it away. "
            "It's how Rust keeps track of memory, without you having to. Let's run it.",
     "do": [("at", 10.6), *run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.7, 3.8, True), ("at", 1.4), ("hop",)],
     "say": "Three rooms, thirty six point two five square metres."},
    {"chapter": "Something that may not be there: Option",
     "say": "The second mistake. Let's ask for room five, with square brackets, as we learned in part five. "
            "But there are only three rooms. Let's run it, and see.",
     "do": [goto(7), ("at", 2.0), ("type", '\n\nprintln!("Room 5 is {} square metres.", areas[5]);', 14), ("at", 9.6), *run(1.2)]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.6, 5.2, True)],
     "say": "A panic: index out of bounds. The length is three, but the index is five. "
            "Rust stops, rather than make up a room that isn't there."},
    {"say": "Instead, we can ask the list politely, with get. areas dot get, five, doesn't panic. "
            "It gives back an Option: either Some, with the area inside, or None, when there's nothing there.",
     "do": [("cmd", "editor.replace", {"path": M, "start_line": 9, "start_column": 5, "end_line": 9,
                                       "end_column": len(INDEXED) + 1, "text": ""}),
            goto(9, 5), ("at", 4.4), ("type", "match areas.get(5) {", 9), ("type", "\n", 4), ("point", (9, 11, 23), 3.0)]},
    {"say": "And match handles both. Some area: print it. None: say there's no room five. "
            "Each case is called an arm, with an arrow, and a comma after it.",
     "do": [("at", 2.0), ("type", 'Some(area) => println!("Room 5 is {area} square metres."),', 13), ("point", (10, 9, 19), 2.0),
            ("at", 5.6), ("type", '\nNone => println!("There\'s no room 5."),', 12), ("point", (11, 9, 13), 2.4)]},
    {"say": "Let's run it again.",
     "do": [*run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.7, 4.4, True), ("at", 2.4), ("happy", 1.4)],
     "say": "There's no room five, it says. A sensible answer, and no panic. Rust made us think about the case where it isn't there."},
    {"chapter": "A result that may fail: Result",
     "say": "And the third mistake, from last time: a word where a number should go. "
            "Parse gives back a Result. It's like an Option, but for something that can fail: either Ok, with the number, or Err, short for error, with what went wrong.",
     "spoken": "And the third mistake, from last time: a word where a number should go. "
               "Parse gives back a Result. It's like an Option, but for something that can fail: either okay, with the number, or error, with what went wrong.",
     "do": [("at", 9.4), ("caption", "parse gives back  Ok(number)  or  Err(what went wrong)", 5.6)]},
    {"say": "Let's write ask again, below main, but carefully. Inside, a loop, so it can ask as many times as it needs.",
     "do": [goto(13), ("at", 1.4), ("type", "\n\nfn ask(question: &str) -> f64 {", 12), ("type", "\n", 4),
            ("at", 4.4), ("type", "loop {", 6), ("type", "\n", 4)]},
    {"say": "The question, and reading the answer, just as before.",
     "do": [("at", 0.2), ("type", 'println!("{question}");', 14), ("type", "\nlet mut answer = String::new();", 14),
            ("type", "\nstd::io::stdin().read_line(&mut answer).unwrap();", 16)]},
    {"say": "Then, instead of unwrap, a match on what parse gives back. "
            "If it's Ok, with a number: return it, which ends the loop, and the function. "
            "If it's an Err: say that's not a number, and the loop goes round, and asks again. The underscore means we don't need the details.",
     "spoken": "Then, instead of unwrap, a match on what parse gives back. "
               "If it's okay, with a number: return it, which ends the loop, and the function. "
               "If it's an error: say that's not a number, and the loop goes round, and asks again. The underscore means we don't need the details.",
     "do": [("at", 2.0), ("type", "\nmatch answer.trim().parse() {", 10), ("type", "\n", 4),
            ("at", 4.6), ("type", "Ok(number) => return number,", 10), ("point", (21, 13, 23), 2.4),
            ("at", 10.0), ("type", '\nErr(_) => println!("That\'s not a number. Try again."),', 14), ("point", (22, 13, 19), 2.6)]},
    {"say": "Now, in main, we ask for a width, and print it.",
     "do": [goto(12), ("at", 0.8), ("type", '\n\nlet width = ask("Width of the new room, in metres?");', 14),
            ("type", '\nprintln!("Got it: {width} metres.");', 14)]},
    {"say": "Let's run it, and type a word again.",
     "do": [*run(1.2), ("at", 2.6), answer("four")]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.6, 4.6, True)],
     "say": "That's not a number. Try again. And it asks again, instead of stopping. Now, a real number: four point five."},
    {"say": "And there it is: got it, four point five metres.",
     "do": [("at", 0.0), answer("4.5"), ("at", 0.6), ("zoom", "panel.terminal", 1.6, 3.4, True), ("at", 1.6), ("happy", 1.6)]},
    {"chapter": "Recap",
     "say": "Let's recap. A value has one owner. A for loop over a list moves it, unless we borrow it, with an ampersand, and then we can use it again. "
            "Option means a value might not be there: Some, or None. Result means something might fail: Ok, or Err. "
            "And match lets us handle every case, so our program does something sensible, instead of stopping.",
     "spoken": "Let's recap. A value has one owner. A for loop over a list moves it, unless we borrow it, with an ampersand, and then we can use it again. "
               "Option means a value might not be there: some, or none. Result means something might fail: okay, or error. "
               "And match lets us handle every case, so our program does something sensible, instead of stopping."},
    {"say": "That's the end of Rust from Zero. You can now write real programs, in Rust! "
            "Next, we'll make apps with windows and buttons, in PeroxIDE. If you haven't yet, download it, and follow along. See you there.",
     "do": [("at", 10.0), ("website", 4.4), ("at", 10.4), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.4), ("at", 13.6), ("wave", 3.0)],
     "pause": 1.5},
]
