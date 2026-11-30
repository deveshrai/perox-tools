# Console programs

A console program has no window: it reads from the keyboard (or from arguments) and prints text. Command-line tools, scripts, servers and the first programs of anyone learning Rust are console programs.

**File › New App…** and pick **Console Program**. **Run** starts it in the **Terminal** panel, where you can type to it.

```rust
use std::io::{self, BufRead, Write};

fn main() {
    print!("What's your name? ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().lock().read_line(&mut line).is_ok() {
        println!("Hello, {}!", line.trim());
    }
}
```

## Arguments

`std::env::args()` lists what the program was started with. In the terminal panel, run it with arguments as you would from any shell:

```console
$ cargo run -- Ada
Hello, Ada!
```

For more than a couple of options, the [clap](https://docs.rs/clap) library parses arguments and writes `--help` for you.

## How PeroxIDE knows

A package that depends on a GUI library (`slint`, `perox-ui`, `eframe`, …) is a window app; anything else is a console program. To say so explicitly:

```toml
[package.metadata.peroxide]
kind = "console"
```

## Shipping

**Build › Package App…** makes a `.zip` of the program on macOS; a `.deb` and a `.zip` on Linux; and on Windows an `.msi` that puts it on the PATH, and a `.zip`. See [Packaging and shipping](packaging.md).
