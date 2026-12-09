# Console app: CSV Peek

A command-line tool for CSV files, the format every spreadsheet, bank and shop exports. See what's in each column, the first rows as a table, and get just the rows you want: filtered, sorted, some of the columns, or as JSON for another program. Commands can be chained with pipes. About 40 minutes; no libraries beyond Rust's own.

```console
$ csv-peek stats sales.csv
8 rows, 5 columns

date          8 filled       6 distinct  most often "2026-01-05" (2×)
region        8 filled       4 distinct  most often "North" (3×)
product       8 filled       4 distinct  most often "Widget" (4×)
units         8 filled       8 distinct  numbers 4 to 120, total 274, average 34.25
amount        8 filled       8 distinct  numbers 45 to 1200, total 2091.9, average 261.49

$ csv-peek filter sales.csv product = widget | csv-peek sort - amount --desc | csv-peek head - 3
date        region  product  units  amount
──────────  ──────  ───────  ─────  ────────
2026-01-05  North   Widget     120  1,200.00
2026-01-15  East    Widget      25    251.00
2026-01-04  North   Widget      12    120.50
… and 1 more row
```

You'll learn to:
- parse a real file format by hand, with its awkward cases;
- design a tool with subcommands, and make tools that pipe into each other;
- match on slices to check a command's arguments;
- write JSON without a library, correctly.

The finished program is in `walkthroughs/csv-peek`.

## 1. Make the app

**File › New App…**, **Console Program**, folder `csv-peek`. Replace `src/main.rs` with the parts below.

## 2. What CSV really is

"Values separated by commas" is the easy part. Files from real programs also have:

| In the file | Means |
|---|---|
| `"Gadget, large"` | A value with a comma in it, quoted |
| `"The ""Best"" Thing"` | A quote inside a quoted value is doubled |
| `"two`⏎`lines"` | A quoted value can run over lines |
| `1;2;3` | Semicolons: Excel in countries that write `1,5` for one and a half |
| Tabs | "TSV", from databases and copy-paste |
| `\r\n` | Windows line ends |
| `\u{feff}` at the start | A byte-order mark, from Excel's "CSV UTF-8" |

Splitting lines on `,` gets all but the first wrong. So the parser reads a character at a time, remembering whether it's inside quotes.

## 3. The parser

```rust
fn parse(text: &str, sep: char) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut records = Vec::new();
    let mut record = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    field.push('"');
                    chars.next();
                }
                '"' => quoted = false,
                _ => field.push(c),
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => quoted = true,
            c if c == sep => record.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => {
                record.push(std::mem::take(&mut field));
                if !(record.len() == 1 && record[0].is_empty()) {
                    records.push(std::mem::take(&mut record));
                }
                record.clear();
            }
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }
    records
}
```

- Inside quotes, everything is part of the value, newlines included, until a quote that isn't doubled. `peekable()` lets it look at the next character without taking it, to tell `""` from `"`.
- `std::mem::take` hands over the finished field and leaves an empty one in its place, with no copying.
- A line with nothing on it is skipped, and the last line counts even without a newline after it.

Which separator? `sniff` counts commas, semicolons and tabs in the first line and takes the most common. `table` then makes the first record the header and pads short rows, so every row has a value for every column and the rest of the program never has to check.

## 4. Numbers as spreadsheets write them

```rust
fn number(s: &str) -> Option<f64> {
    let t: String = s.trim().chars().filter(|c| !matches!(c, ',' | '$' | '€' | '£' | '%' | ' ')).collect();
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn compare(a: &str, b: &str) -> Ordering {
    match (number(a), number(b)) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        _ => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}
```

`1,200.00`, `$12` and `45%` are all numbers to a person. `compare` sorts numbers as numbers (so `9` comes before `10`, unlike text) and everything else as text ignoring case. `filter` and `sort` both use it, so `amount > 100` and `region = north` both do what you'd expect.

## 5. Subcommands, checked with slice patterns

```rust
fn run(args: &[String], out: &mut impl Write) -> Result<(), String> {
    let (cmd, file) = match args {
        [cmd, file, ..] => (cmd.as_str(), file.as_str()),
        _ => return Err("give a command and a file (see --help)".into()),
    };
    let rest = &args[2..];
    let t = table(&read_input(file)?)?;
    let io = |e: io::Error| e.to_string();
    match (cmd, rest) {
        ("stats", []) => write!(out, "{}", stats(&t)).map_err(io),
        ("head", []) => write!(out, "{}", head(&t, 10)).map_err(io),
        ("head", [n]) => { /* parse n, then head(&t, n) */ }
        ("filter", [col, op, value]) => { /* keep rows where test(row[col], op, value) */ }
        ("sort", [col]) | ("sort", [col, _]) => { /* sort by compare, maybe reversed */ }
        ("select", [cols]) => { /* only those columns */ }
        ("json", []) => writeln!(out, "{}", to_json(&t)).map_err(io),
        ("stats" | "head" | "filter" | "sort" | "select" | "json", _) => {
            Err(format!("wrong arguments for {cmd} (see --help)"))
        }
        _ => Err(format!("{cmd:?} isn't a command: stats, head, filter, sort, select or json")),
    }
}
```

Matching on `(cmd, rest)` checks the command and how many arguments it got in one go: `("filter", [col, op, value])` only matches with exactly three, and names them. Wrong counts fall through to a clear message.

`run` writes to `out`, any `Write`, rather than straight to the screen. `main` passes stdout; the tests pass a `Vec<u8>` and look at what was written.

A column can be named (`amount`, any case) or numbered from 1 (`5`). A name that isn't there lists the ones that are:

```console
$ csv-peek filter sales.csv price > 100
csv-peek: no column "price"; the columns are: date, region, product, units, amount
```

## 6. Pipes

`filter`, `sort` and `select` write CSV, and every command reads `-` as "what's piped in", so they chain:

```console
$ csv-peek filter sales.csv product = widget | csv-peek sort - amount --desc | csv-peek head - 3
```

```rust
fn read_input(file: &str) -> Result<String, String> {
    if file == "-" {
        let mut s = String::new();
        io::stdin().read_to_string(&mut s).map_err(|e| format!("couldn't read what was piped in: {e}"))?;
        Ok(s)
    } else {
        let bytes = std::fs::read(file).map_err(|e| format!("couldn't read {file}: {e}"))?;
        Ok(String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
    }
}
```

A file that isn't UTF-8 (older Excel on Windows saves in Windows-1252) is read anyway, with the odd characters shown as `�`, rather than refused.

In `main`, output goes through a `BufWriter`, which writes in large blocks instead of a line at a time, much faster for big files. When the program reading the pipe stops early (`| head`), writing fails; that's not worth an error message, so the final `flush` ignores it.

## 7. The other commands

All in the listing below; each is short:
- **head** pads each column to its widest value, right-aligns columns of numbers, and shortens values over 30 characters with `…`.
- **stats** counts filled and distinct values per column. When nine in ten values are numbers, it gives the smallest, largest, total and average; otherwise the most common value.
- **json** writes each row as an object, numbers as numbers, empty values as `null`. Values like `01234` (a zip code) stay text, so the leading zero isn't lost. `json_string` escapes quotes, backslashes and control characters, as JSON requires.

```console
$ csv-peek filter sales.csv region = East | csv-peek json -
[
  {"date": "2026-01-07", "region": "East", "product": "Sprocket", "units": 30, "amount": 45.00},
  {"date": "2026-01-15", "region": "East", "product": "Widget", "units": 25, "amount": 251.00}
]
```

## 8. Run it

In the **Terminal** panel, `cargo run -- stats sales.csv`, and so on. For the pipes, build it once and use the program directly:

```console
$ cargo build --release
$ target/release/csv-peek filter sales.csv amount '>' 100
```

Quote `>` and `<` in a shell, or it takes them as "write to a file".

## 9. Tests

The tests feed in a small CSV with every awkward case: a quoted comma, doubled quotes, a number written `"1,200"`. They then check the parser, the number reading, each command's exact output, and that mistakes give helpful messages:

```rust
#[test]
fn reads_quotes_and_separators() {
    let t = table(SALES).unwrap();
    assert_eq!(t.rows[1][2], "Gadget, large");
    assert_eq!(t.rows[3][2], "The \"Best\" Thing");
    let t = table("a;b\r\n1;\"two\nlines\"\r\n\r\n3;4").unwrap();
    assert_eq!(t.rows, vec![vec!["1".to_string(), "two\nlines".into()], vec!["3".into(), "4".into()]]);
    let t = table("\u{feff}name\tage\nAda\t36\n").unwrap();
    assert_eq!(t.header, ["name", "age"]);
}
```

Press **Test**: five tests pass.

## Ideas

- `count FILE COLUMN`: how many rows have each value, like a pivot table.
- `--sep ';'` to write semicolons for Excel in Europe.
- For files of gigabytes, read and handle one record at a time instead of the whole file.

## The whole program

```rust
{{#include ../../../walkthroughs/csv-peek/src/main.rs}}
```
