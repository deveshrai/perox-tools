"""Rust from Zero, Part 3: Structures.

Keeping values that belong together in one place: defining a struct, making one, reading
and changing its fields, printing it with Debug (a mistake on purpose: Rust suggests the
derive), and methods with `impl`. Rooms and their areas. About seven minutes.

The program, as it is at the end:

    #[derive(Debug)]
    struct Room {
        width: f64,
        height: f64,
    }

    impl Room {
        fn area(&self) -> f64 {
            self.width * self.height
        }
    }

    fn main() {
        let mut kitchen = Room { width: 4.0, height: 3.5 };
        kitchen.width = 4.5;
        println!("The kitchen is {} metres wide.", kitchen.width);
        println!("{kitchen:?}");
        println!("Kitchen: {} square metres", kitchen.area());

        let hall = Room { width: 2.0, height: 6.0 };
        println!("Hall: {} square metres", hall.area());
        println!("Total: {} square metres", kitchen.area() + hall.area());
    }

Line numbers in the cues follow the file as it is at that moment.
"""

TITLE = "Rust from Zero"
PART = "Part 3 · Structures"
NEXT = "Next: Part 4 · Decisions and Repetition"
DOWNLOAD = "deveshrai.github.io/perox-tools/download"
WINDOW_TITLE = "rooms — PeroxIDE"

SAY_AS = {"PeroxIDE": "peroxide"}

YOUTUBE = {
    "title": "Learn Rust from Zero, Part 3: Structures (Beginner Programming Tutorial)",
    "summary": "Part 3 of a series that teaches programming with Rust from the very beginning. "
               "You make your own type with a struct, to keep values that belong together in one place: "
               "define one, make one, read and change its fields, print it, and give it a method with impl. "
               "Along the way we make a mistake on purpose and let Rust tell us the fix. "
               "We use PeroxIDE, a free Rust editor with everything Rust needs built in.",
    "tags": ["rust", "learn rust", "rust tutorial", "rust for beginners", "programming for beginners",
             "learn programming", "rust programming", "struct", "structures", "methods", "impl", "PeroxIDE"],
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
            "So far, we've kept values in variables, and written functions that work with them. "
            "In this part, we'll make our own types, called structures, to keep values that belong together, in one place."},
    {"say": "If you're new here, everything is done in PeroxIDE, a free editor for Rust. "
            "The link to download it is on the screen, and in the description below.",
     "do": [("at", 1.6), ("website", 7.4), ("at", 5.0), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 4.2)]},
    {"chapter": "Why structures?",
     "say": "Let's say we're measuring the rooms in a house. Each room has a width and a height. "
            "With variables alone, we'd soon have kitchen width, kitchen height, hall width, hall height, and so on. "
            "It gets messy, and nothing says which values go together.",
     "do": [("at", 7.4), ("caption", "kitchen_width   kitchen_height   hall_width   hall_height   …", 6.0)]},
    {"say": "A structure fixes that. Let's start a new console program called rooms, and begin, again, with an empty file.",
     "do": [("cmd", "project.new", {"path": "{WORK}/rooms", "template": "console"}),
            ("cmd", "terminal.run", {"command": "PS1='MyComputer \\\\$ '; PROMPT='MyComputer %# '; clear"}),
            ("cmd", "view.show", {"panel": "problems"}),
            ("at", 4.0), ("point", "explorer.src/main.rs", 2.0),
            ("at", 6.2), ("clear", M)]},
    {"chapter": "Defining a structure",
     "say": "We write the word struct, then the name of our new type, Room, with a capital R. Then curly braces.",
     "do": [("at", 1.0), ("type", "struct ", 6), ("at", 3.7), ("type", "Room", 5), ("at", 6.4), ("type", " {", 4), ("type", "\n", 4), ("point", (1, 1, 12), 2.4)]},
    {"say": "Inside go its fields: the values every room has. Each field has a name, a colon, and a type, just like a parameter. "
            "Width is an f sixty four, a number with a decimal point. And so is height. A comma after each one.",
     "do": [("at", 9.0), ("type", "width: f64,", 6), ("at", 13.2), ("type", "\nheight: f64,", 6), ("point", (2, 5, 16), 2.4)]},
    {"say": "That's all a structure is: a new type, with a name, made of named values.",
     "do": [("at", 2.2), ("point", (1, 8, 12), 2.6)]},
    {"chapter": "Making one",
     "say": "Now, let's make a room. Below the structure, we write main, as always.",
     "do": [goto(4), ("at", 3.0), ("type", "\n\nfn main() {", 6), ("type", "\n", 4)]},
    {"say": "Then, let kitchen, equals, Room, and in curly braces, a value for each field: width four, height three point five.",
     "do": [("at", 0.8), ("type", "let kitchen = Room { width: 4.0, height: 3.5 };", 7), ("point", (7, 19, 51), 2.6)]},
    {"say": "Look at the grey type, just after kitchen. PeroxIDE shows it's a Room: our very own type.",
     "do": [("at", 1.2), ("point", (7, 9, 16), 4.0)]},
    {"chapter": "Reading a field",
     "say": "To get one value back out, we write the room's name, a dot, and the field. "
            "As soon as we type the dot, PeroxIDE lists the fields a room has.",
     "do": [("at", 1.0), ("type", '\nprintln!("The kitchen is {} metres wide.", kitchen.', 12),
            ("at", 6.6), ("point", (8, 48, 56), 2.6), ("wait", 0.6), ("type", "width);", 5)]},
    {"say": "Notice the empty curly braces. They can hold a variable's name, but not a dot, so we leave them empty, "
            "and put the value after a comma. Let's run it.",
     "do": [("at", 0.2), ("point", (8, 30, 32), 3.0), ("at", 8.9), *run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.7, 4.0, True), ("at", 1.6), ("hop",)],
     "say": "The kitchen is four metres wide."},
    {"chapter": "A mistake on purpose",
     "say": "Can we print the whole room at once? Let's try, with a colon and a question mark after its name, in the curly braces. "
            "That asks for a view of the value meant for programmers. And run.",
     "do": [("at", 3.0), ("type", '\nprintln!("{kitchen:?}");', 6), ("at", 10.8), *run(0.3),
            ("cmd", "view.show", {"panel": "problems"})]},
    {"say": "Rust stops us: Room doesn't implement Debug. In other words, Rust doesn't know how to show our room yet. "
            "But again, it tells us the fix: add, derive Debug, to Room.",
     "do": [("at", 1.6), ("point", "panel.problems", 3.4), ("at", 8.6), ("point", "panel.problems", 4.2)]},
    {"say": "So, just above struct, we type a hash, square brackets, and derive, Debug, in round brackets. "
            "That asks Rust to write the code for showing a room, for us.",
     "do": [goto(1, 1), ("at", 2.0), ("type", "#[derive(Debug)]", 5), ("type", "\n", 4), ("point", (1, 1, 17), 3.0)]},
    {"say": "Run it again.",
     "do": [*run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.7, 4.4, True), ("at", 2.0), ("happy", 1.4)],
     "say": "There's our room: its type, and every field, with its value."},
    {"chapter": "Changing a field",
     "say": "Say we measured again, and the kitchen is four and a half metres wide. Can we change the field? "
            "Just like any variable, only if it's mutable. So we add mut, after let.",
     "do": [("at", 9.9), goto(8, 9), ("type", "mut ", 4), ("point", (8, 9, 12), 2.4)]},
    {"say": "Then, on the next line, kitchen dot width, equals four point five.",
     "do": [goto(8), ("at", 1.9), ("type", "\nkitchen.width = 4.5;", 8), ("point", (9, 5, 25), 2.4)]},
    {"chapter": "Methods",
     "say": "Now, the area of a room is its width times its height. We could write a function for that. "
            "But it belongs with rooms, so we'll make it a method: a function that belongs to a type.",
     "do": [("at", 7.2), ("point", (2, 8, 12), 2.6)]},
    {"say": "Below the structure, we write impl, short for implementation, then Room, and curly braces. "
            "Everything inside belongs to Room.",
     "do": [goto(5), ("at", 1.0), ("type", "\n\nimpl Room {", 6), ("type", "\n", 4), ("at", 6.2), ("point", (7, 1, 10), 2.6)]},
    {"say": "Inside, a function called area. Its first parameter is special: self, with an ampersand. "
            "Self is the room the method is called on. Don't worry about the ampersand yet: it means area only looks at the room. "
            "And it returns an f sixty four.",
     "do": [("at", 0.6), ("type", "fn area(&self) -> f64 {", 7), ("type", "\n", 4),
            ("at", 5.2), ("point", (8, 13, 18), 4.0)]},
    {"say": "The answer is self dot width, times, self dot height. No semicolon, because it's the answer.",
     "do": [("at", 0.6), ("type", "self.width * self.height", 8), ("point", (9, 9, 33), 2.6)]},
    {"say": "To call a method, we write the room, a dot, and the method's name, with round brackets. Let's print the kitchen's area.",
     "do": [goto(17), ("at", 1.4), ("type", '\nprintln!("Kitchen: {} square metres", kitchen.area());', 12)]},
    {"say": "And run.",
     "do": [*run()]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.7, 5.0, True), ("at", 3.4), ("hop",)],
     "say": "The kitchen is now four and a half metres wide, the room shows the new width, and its area is fifteen point seven five square metres."},
    {"chapter": "Two rooms",
     "say": "And here's where structures pay off. Let's add a second room, the hall: two metres by six. "
            "Then print its area, and the total of both.",
     "do": [goto(18), ("at", 3.0), ("type", "\n\nlet hall = Room { width: 2.0, height: 6.0 };", 14),
            ("type", '\nprintln!("Hall: {} square metres", hall.area());', 16),
            ("type", '\nprintln!("Total: {} square metres", kitchen.area() + hall.area());', 18)]},
    {"say": "One structure, one method, and as many rooms as we like. Let's run it.",
     "do": [("at", 1.0), ("point", (21, 40, 51), 2.6), ("at", 4.3), *run(1.2)]},
    {"do": [("at", 0.2), ("zoom", "panel.terminal", 1.6, 5.0, True), ("at", 3.4), ("happy", 1.4)],
     "say": "The hall is twelve square metres, and together, the rooms make twenty seven point seven five."},
    {"chapter": "Recap",
     "say": "Let's recap. A structure is a type we make ourselves, with struct, and a name. It's made of fields, each with a name and a type. "
            "We make one with its name, and a value for each field, and reach a field with a dot. "
            "Derive Debug lets us print it. And a method is a function that belongs to the type. We write it in an impl block, and call it with a dot.",
     "spoken": "Let's recap. A structure is a type we make ourselves, with struct, and a name. It's made of fields, each with a name and a type. "
               "We make one with its name, and a value for each field, and reach a field with a dot. "
               "And derive debug lets us print it. A method is a function that belongs to the type. We write it in an imple block, and call it with a dot."},
    {"say": "In part four, we'll teach our programs to make decisions, and to repeat things, with if, and loops. "
            "If you haven't yet, download PeroxIDE, and follow along. See you there.",
     "do": [("at", 6.2), ("website", 4.6), ("at", 6.6), ("caption", "Download PeroxIDE free:  " + DOWNLOAD, 5.2), ("at", 10.0), ("wave", 3.0)],
     "pause": 1.5},
]
