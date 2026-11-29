//! {{TITLE}}: a console program. Press Run in PeroxIDE and it starts in the terminal
//! panel, where you can type to it. From a shell: `cargo run -- --help`.

use std::io::{self, BufRead, Write};

/// What the program says to `name`.
fn greeting(name: &str) -> String {
    match name.trim() {
        "" => "Hello, world!".to_owned(),
        n => format!("Hello, {n}!"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("Usage: {{NAME}} [NAME]\n\nGreets NAME, or asks for it.");
        return;
    }
    if !args.is_empty() {
        println!("{}", greeting(&args.join(" ")));
        return;
    }
    print!("What's your name? ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().lock().read_line(&mut line).is_ok() {
        println!("{}", greeting(&line));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greets() {
        assert_eq!(greeting("  Ada\n"), "Hello, Ada!");
        assert_eq!(greeting(""), "Hello, world!");
    }
}
