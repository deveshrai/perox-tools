//! CSV Peek: a look inside CSV files from the command line. What's in each column,
//! the first rows as a table, and the rows you want: filtered, sorted, some columns,
//! or as JSON for another program.
//!
//! ```text
//! csv-peek stats sales.csv
//! csv-peek filter sales.csv region = North | csv-peek sort - amount --desc | csv-peek head - 5
//! ```

use std::cmp::Ordering;
use std::io::{self, Read, Write};

const HELP: &str = "\
Usage: csv-peek COMMAND FILE [ARGS]

FILE is a CSV file, or - to read what's piped in. Its first row names the columns.
Commas, semicolons and tabs are all understood (whichever the first row uses).

Commands:
  stats  FILE                     Each column: how many filled, distinct values, and
                                  for numbers the smallest, largest, total and average
  head   FILE [N]                 The first N rows (default 10) as a table
  filter FILE COLUMN OP VALUE     The rows where COLUMN OP VALUE, as CSV.
                                  OP: = != < <= > >= contains
  sort   FILE COLUMN [--desc]     The rows sorted by COLUMN (numbers as numbers), as CSV
  select FILE COLUMN,COLUMN...    Only those columns, in that order, as CSV
  json   FILE                     The rows as a JSON array of objects

A COLUMN is its name, or its number counting from 1.
Commands that write CSV can be piped into another: csv-peek filter … | csv-peek head -";

/// A table: its column names and rows (every row as long as `header`).
#[derive(Debug, Clone, PartialEq)]
struct Table {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

/// The separator the first line uses most: comma, semicolon or tab.
fn sniff(text: &str) -> char {
    let first = text.lines().next().unwrap_or("");
    [',', ';', '\t']
        .into_iter()
        .max_by_key(|&c| first.matches(c).count())
        .filter(|&c| first.contains(c))
        .unwrap_or(',')
}

/// Splits CSV text into records: fields may be quoted ("a, b"), with "" for a quote
/// inside, and may then span lines. Blank lines are skipped.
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

/// The first record is the header; short rows are padded, long ones keep their extra
/// fields under made-up names.
fn table(text: &str) -> Result<Table, String> {
    let mut records = parse(text, sniff(text)).into_iter();
    let mut header = records.next().ok_or("the file is empty")?;
    let mut rows: Vec<Vec<String>> = records.collect();
    let width = rows
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        .max(header.len());
    for i in header.len()..width {
        header.push(format!("column {}", i + 1));
    }
    for r in &mut rows {
        r.resize(width, String::new());
    }
    Ok(Table { header, rows })
}

/// A column by name (any case) or number from 1.
fn column(t: &Table, name: &str) -> Result<usize, String> {
    if let Some(i) = t
        .header
        .iter()
        .position(|h| h.trim().eq_ignore_ascii_case(name.trim()))
    {
        return Ok(i);
    }
    match name.parse::<usize>() {
        Ok(n) if n >= 1 && n <= t.header.len() => Ok(n - 1),
        _ => Err(format!(
            "no column {name:?}; the columns are: {}",
            t.header.join(", ")
        )),
    }
}

/// A number as spreadsheets write them: `1234.5`, `1,234.50`, `$12`, `45%`, `-3`.
fn number(s: &str) -> Option<f64> {
    let t: String = s
        .trim()
        .chars()
        .filter(|c| !matches!(c, ',' | '$' | '€' | '£' | '%' | ' '))
        .collect();
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Orders two values: as numbers when both are, else as text (ignoring case).
fn compare(a: &str, b: &str) -> Ordering {
    match (number(a), number(b)) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        _ => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

/// Whether `value OP target` holds.
fn test(value: &str, op: &str, target: &str) -> Result<bool, String> {
    let ord = compare(value, target);
    Ok(match op {
        "=" | "==" => ord == Ordering::Equal,
        "!=" => ord != Ordering::Equal,
        "<" => ord == Ordering::Less,
        "<=" => ord != Ordering::Greater,
        ">" => ord == Ordering::Greater,
        ">=" => ord != Ordering::Less,
        "contains" => value.to_lowercase().contains(&target.to_lowercase()),
        _ => {
            return Err(format!(
                "{op:?} isn't an operator: use = != < <= > >= or contains"
            ));
        }
    })
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) || s.starts_with(' ') || s.ends_with(' ') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}

fn write_csv(out: &mut impl Write, header: &[String], rows: &[Vec<String>]) -> io::Result<()> {
    for r in std::iter::once(header).chain(rows.iter().map(Vec::as_slice)) {
        let line: Vec<String> = r.iter().map(|f| csv_field(f)).collect();
        writeln!(out, "{}", line.join(","))?;
    }
    Ok(())
}

fn json_string(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The rows as JSON objects; numbers stay numbers, empty fields are null.
fn to_json(t: &Table) -> String {
    let rows: Vec<String> = t
        .rows
        .iter()
        .map(|r| {
            let fields: Vec<String> = t
                .header
                .iter()
                .zip(r)
                .map(|(h, v)| {
                    let value = match (v.trim(), v.trim().parse::<f64>()) {
                        ("", _) => "null".to_owned(),
                        (s, Ok(n))
                            if n.is_finite()
                                && !s.starts_with('+')
                                && !(s.len() > 1 && s.starts_with('0') && !s.starts_with("0.")) =>
                        {
                            s.to_owned()
                        }
                        _ => json_string(v),
                    };
                    format!("{}: {value}", json_string(h))
                })
                .collect();
            format!("  {{{}}}", fields.join(", "))
        })
        .collect();
    format!("[\n{}\n]", rows.join(",\n"))
}

/// What's in each column, as lines of text.
fn stats(t: &Table) -> String {
    let mut out = format!("{} rows, {} columns\n\n", t.rows.len(), t.header.len());
    let name_w = t
        .header
        .iter()
        .map(|h| h.chars().count())
        .max()
        .unwrap_or(6)
        .max(6);
    for (i, h) in t.header.iter().enumerate() {
        let values: Vec<&str> = t
            .rows
            .iter()
            .map(|r| r[i].trim())
            .filter(|v| !v.is_empty())
            .collect();
        let mut distinct = values.clone();
        distinct.sort_unstable();
        distinct.dedup();
        let nums: Vec<f64> = values.iter().filter_map(|v| number(v)).collect();
        let mut line = format!(
            "{h:<name_w$}  {:>6} filled  {:>6} distinct",
            values.len(),
            distinct.len()
        );
        if !nums.is_empty() && nums.len() * 10 >= values.len() * 9 {
            let sum: f64 = nums.iter().sum();
            let min = nums.iter().copied().fold(f64::INFINITY, f64::min);
            let max = nums.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            line += &format!(
                "  numbers {} to {}, total {}, average {}",
                short(min),
                short(max),
                short(sum),
                short(sum / nums.len() as f64)
            );
        } else if let Some(top) = most_common(&values) {
            line += &format!("  most often {:?} ({}×)", top.0, top.1);
        }
        out += line.trim_end();
        out.push('\n');
    }
    out
}

/// A number without needless decimals: `12`, `12.5`, `0.33`.
fn short(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn most_common<'a>(values: &[&'a str]) -> Option<(&'a str, usize)> {
    let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
    for v in values {
        *counts.entry(v).or_default() += 1;
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0)))
        .filter(|(_, n)| *n > 1)
}

/// The first `n` rows as an aligned table, long values shortened.
fn head(t: &Table, n: usize) -> String {
    const MAX: usize = 30;
    let cut = |s: &str| -> String {
        let s = s.replace(['\n', '\r'], " ");
        if s.chars().count() > MAX {
            s.chars().take(MAX - 1).collect::<String>() + "…"
        } else {
            s
        }
    };
    let rows: Vec<Vec<String>> = std::iter::once(&t.header)
        .chain(t.rows.iter().take(n))
        .map(|r| r.iter().map(|f| cut(f)).collect())
        .collect();
    let widths: Vec<usize> = (0..t.header.len())
        .map(|i| rows.iter().map(|r| r[i].chars().count()).max().unwrap_or(0))
        .collect();
    let numeric: Vec<bool> = (0..t.header.len())
        .map(|i| {
            t.rows
                .iter()
                .take(n)
                .all(|r| r[i].trim().is_empty() || number(&r[i]).is_some())
        })
        .collect();
    let mut out = String::new();
    for (k, r) in rows.iter().enumerate() {
        let cells: Vec<String> = r
            .iter()
            .enumerate()
            .map(|(i, f)| {
                if numeric[i] && k > 0 {
                    format!("{f:>w$}", w = widths[i])
                } else {
                    format!("{f:<w$}", w = widths[i])
                }
            })
            .collect();
        out += cells.join("  ").trim_end();
        out.push('\n');
        if k == 0 {
            let rule: Vec<String> = widths.iter().map(|w| "─".repeat(*w)).collect();
            out += &rule.join("  ");
            out.push('\n');
        }
    }
    if t.rows.len() > n {
        let more = t.rows.len() - n;
        out += &format!(
            "… and {more} more {}\n",
            if more == 1 { "row" } else { "rows" }
        );
    }
    out
}

fn read_input(file: &str) -> Result<String, String> {
    if file == "-" {
        let mut s = String::new();
        io::stdin()
            .read_to_string(&mut s)
            .map_err(|e| format!("couldn't read what was piped in: {e}"))?;
        Ok(s)
    } else {
        let bytes = std::fs::read(file).map_err(|e| format!("couldn't read {file}: {e}"))?;
        // Spreadsheets on Windows often save in Windows-1252: show what can be shown.
        Ok(String::from_utf8(bytes)
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
    }
}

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
        ("head", [n]) => {
            let n = n
                .parse()
                .map_err(|_| format!("{n:?} isn't a number of rows"))?;
            write!(out, "{}", head(&t, n)).map_err(io)
        }
        ("filter", [col, op, value]) => {
            let c = column(&t, col)?;
            let mut rows = Vec::new();
            for r in &t.rows {
                if test(&r[c], op, value)? {
                    rows.push(r.clone());
                }
            }
            write_csv(out, &t.header, &rows).map_err(io)
        }
        ("sort", [col]) | ("sort", [col, _]) => {
            let desc = match rest.get(1).map(String::as_str) {
                None => false,
                Some("--desc") => true,
                Some(other) => return Err(format!("{other:?}: did you mean --desc?")),
            };
            let c = column(&t, col)?;
            let mut rows = t.rows.clone();
            // Stable: rows that compare equal keep their order.
            rows.sort_by(|a, b| {
                let o = compare(&a[c], &b[c]);
                if desc { o.reverse() } else { o }
            });
            write_csv(out, &t.header, &rows).map_err(io)
        }
        ("select", [cols]) => {
            let idx: Vec<usize> = cols
                .split(',')
                .map(|c| column(&t, c))
                .collect::<Result<_, _>>()?;
            let header: Vec<String> = idx.iter().map(|&i| t.header[i].clone()).collect();
            let rows: Vec<Vec<String>> = t
                .rows
                .iter()
                .map(|r| idx.iter().map(|&i| r[i].clone()).collect())
                .collect();
            write_csv(out, &header, &rows).map_err(io)
        }
        ("json", []) => writeln!(out, "{}", to_json(&t)).map_err(io),
        ("stats" | "head" | "filter" | "sort" | "select" | "json", _) => {
            Err(format!("wrong arguments for {cmd} (see --help)"))
        }
        _ => Err(format!(
            "{cmd:?} isn't a command: stats, head, filter, sort, select or json"
        )),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{HELP}");
        return;
    }
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    if let Err(e) = run(&args, &mut out) {
        drop(out);
        eprintln!("csv-peek: {e}");
        std::process::exit(2);
    }
    // A closed pipe (`| head`) isn't worth an error.
    let _ = out.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    const SALES: &str = "date,region,product,amount\n\
        2026-01-04,North,Widget,120.50\n\
        2026-01-05,South,\"Gadget, large\",80\n\
        2026-01-05,North,Widget,\"1,200\"\n\
        2026-01-07,East,\"The \"\"Best\"\" Thing\",15\n";

    fn run_str(args: &str, file: &str) -> String {
        let path = std::env::temp_dir().join(format!(
            "csv-peek-test-{}-{}.csv",
            std::process::id(),
            args.len()
        ));
        std::fs::write(&path, file).unwrap();
        let mut a: Vec<String> = args.split_whitespace().map(String::from).collect();
        a.insert(1, path.display().to_string());
        let mut out = Vec::new();
        run(&a, &mut out).unwrap();
        let _ = std::fs::remove_file(path);
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn reads_quotes_and_separators() {
        let t = table(SALES).unwrap();
        assert_eq!(t.header, ["date", "region", "product", "amount"]);
        assert_eq!(t.rows.len(), 4);
        assert_eq!(t.rows[1][2], "Gadget, large");
        assert_eq!(t.rows[3][2], "The \"Best\" Thing");
        let t = table("a;b\r\n1;\"two\nlines\"\r\n\r\n3;4").unwrap();
        assert_eq!(
            t.rows,
            vec![
                vec!["1".to_string(), "two\nlines".into()],
                vec!["3".into(), "4".into()]
            ]
        );
        let t = table("\u{feff}name\tage\nAda\t36\n").unwrap();
        assert_eq!(t.header, ["name", "age"]);
    }

    #[test]
    fn numbers_as_spreadsheets_write_them() {
        assert_eq!(number("1,200"), Some(1200.0));
        assert_eq!(number(" $12.50 "), Some(12.5));
        assert_eq!(number("45%"), Some(45.0));
        assert_eq!(number("Widget"), None);
        assert_eq!(compare("9", "10"), Ordering::Less);
        assert_eq!(compare("apple", "Banana"), Ordering::Less);
    }

    #[test]
    fn filter_sort_select() {
        assert_eq!(
            run_str("filter region = north", SALES),
            "date,region,product,amount\n2026-01-04,North,Widget,120.50\n2026-01-05,North,Widget,\"1,200\"\n"
        );
        let sorted = run_str("sort amount --desc", SALES);
        let amounts: Vec<&str> = sorted
            .lines()
            .skip(1)
            .map(|l| l.rsplit(',').next().unwrap())
            .collect();
        assert_eq!(amounts, ["200\"", "120.50", "80", "15"]);
        assert_eq!(
            run_str("select amount,1", SALES).lines().next(),
            Some("amount,date")
        );
        assert_eq!(run_str("filter amount > 100", SALES).lines().count(), 3);
    }

    #[test]
    fn json_and_stats() {
        let j = run_str("json", "name,age,zip\nAda,36,01234\n\"Bo \"\"B\"\"\",,\n");
        assert!(
            j.contains("{\"name\": \"Ada\", \"age\": 36, \"zip\": \"01234\"}"),
            "{j}"
        );
        assert!(
            j.contains("{\"name\": \"Bo \\\"B\\\"\", \"age\": null, \"zip\": null}"),
            "{j}"
        );
        let s = run_str("stats", SALES);
        assert!(s.starts_with("4 rows, 4 columns"), "{s}");
        assert!(
            s.contains("numbers 15 to 1200, total 1415.5, average 353.88"),
            "{s}"
        );
        assert!(s.contains("most often \"North\" (2×)"), "{s}");
    }

    #[test]
    fn mistakes_say_what_to_do() {
        let t = table(SALES).unwrap();
        assert!(
            column(&t, "price")
                .unwrap_err()
                .contains("date, region, product, amount")
        );
        assert_eq!(column(&t, "AMOUNT"), Ok(3));
        assert!(test("1", "~", "2").is_err());
    }
}
