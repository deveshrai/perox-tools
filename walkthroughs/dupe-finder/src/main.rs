//! Dupe Finder: finds files with the same contents in one or more folders, and says
//! how much space the extra copies take. It only reports; it never deletes.
//!
//! ```text
//! dupe-finder ~/Pictures ~/Downloads
//! dupe-finder --min-size 1M --csv ~/Documents > dupes.csv
//! ```

use std::collections::HashMap;
use std::fs::File;
use std::hash::Hasher;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const HELP: &str = "\
Usage: dupe-finder [OPTIONS] FOLDER...

Finds files with the same contents in the folders (and the folders in them),
and says how much space the extra copies take. Nothing is changed or deleted.

Options:
  --min-size SIZE   Skip files smaller than SIZE (bytes, or with K, M or G: 100K, 5M).
                    Default 1: empty files are skipped.
  --hidden          Look in hidden files and folders too (names starting with a dot).
  --csv             Write the duplicates as CSV (group, size, path), for a spreadsheet.
  -h, --help        Show this.";

/// What to look for.
#[derive(Debug, Clone, PartialEq)]
struct Options {
    folders: Vec<PathBuf>,
    min_size: u64,
    hidden: bool,
    csv: bool,
}

/// Reads the command line (without the program's name).
fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        folders: Vec::new(),
        min_size: 1,
        hidden: false,
        csv: false,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--min-size" => {
                let v = it.next().ok_or("--min-size needs a size, such as 100K")?;
                o.min_size = parse_size(v)
                    .ok_or_else(|| format!("{v:?} isn't a size (try 500, 100K, 5M or 1G)"))?;
            }
            "--hidden" => o.hidden = true,
            "--csv" => o.csv = true,
            s if s.starts_with('-') => return Err(format!("unknown option {s} (see --help)")),
            folder => o.folders.push(PathBuf::from(folder)),
        }
    }
    if o.folders.is_empty() {
        return Err("give at least one folder to look in (see --help)".into());
    }
    Ok(o)
}

/// `500`, `100K`, `5M`, `1G` (also `kb`, `MB`…): bytes.
fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim().to_ascii_uppercase();
    let s = s.strip_suffix('B').unwrap_or(&s);
    let (num, mult) = match s.chars().last()? {
        'K' => (&s[..s.len() - 1], 1u64 << 10),
        'M' => (&s[..s.len() - 1], 1 << 20),
        'G' => (&s[..s.len() - 1], 1 << 30),
        _ => (s, 1),
    };
    let n: f64 = num.trim().parse().ok()?;
    (n >= 0.0 && n.is_finite()).then_some((n * mult as f64) as u64)
}

/// A size as people read it: `512 B`, `1.5 KB`, `3.2 MB`, `1.1 GB`.
fn human(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut v = bytes as f64 / 1024.0;
    let mut unit = 0;
    while v >= 1024.0 && unit < UNITS.len() - 1 {
        v /= 1024.0;
        unit += 1;
    }
    format!("{v:.1} {}", UNITS[unit])
}

/// Every file under `dir` with its size, skipping links (so nothing is counted twice)
/// and, unless `hidden`, names starting with a dot. Folders that can't be read are
/// reported on stderr and skipped.
fn files_in(dir: &Path, hidden: bool, out: &mut Vec<(PathBuf, u64)>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("skipped {}: {e}", dir.display());
            return;
        }
    };
    for entry in entries.flatten() {
        if !hidden && entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            files_in(&entry.path(), hidden, out);
        } else if kind.is_file()
            && let Ok(meta) = entry.metadata()
        {
            out.push((entry.path(), meta.len()));
        }
    }
}

/// A fingerprint of the file's contents (64-bit, not cryptographic: equal files
/// always match, and the rare unequal ones that also match are caught by `same`).
fn fingerprint(path: &Path) -> io::Result<u64> {
    let mut f = File::open(path)?;
    let mut h = std::hash::DefaultHasher::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(h.finish());
        }
        h.write(&buf[..n]);
    }
}

/// Whether two files have exactly the same bytes.
fn same(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut fa, mut fb) = (File::open(a)?, File::open(b)?);
    let (mut ba, mut bb) = (vec![0u8; 64 * 1024], vec![0u8; 64 * 1024]);
    loop {
        let na = read_full(&mut fa, &mut ba)?;
        let nb = read_full(&mut fb, &mut bb)?;
        if na != nb || ba[..na] != bb[..nb] {
            return Ok(false);
        }
        if na == 0 {
            return Ok(true);
        }
    }
}

/// Fills `buf` as far as the file goes (a plain `read` may return less).
fn read_full(f: &mut File, buf: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

/// Files with the same contents: each group's size and its paths (sorted), the groups
/// with the most wasted space first.
fn find_duplicates(files: Vec<(PathBuf, u64)>, min_size: u64) -> Vec<(u64, Vec<PathBuf>)> {
    // Only files of the same size can be the same, and most sizes are unique: this
    // first step means most files are never read.
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for (path, size) in files {
        if size >= min_size {
            by_size.entry(size).or_default().push(path);
        }
    }
    let mut groups = Vec::new();
    for (size, paths) in by_size {
        if paths.len() < 2 {
            continue;
        }
        let mut by_print: HashMap<u64, Vec<PathBuf>> = HashMap::new();
        for p in paths {
            match fingerprint(&p) {
                Ok(f) => by_print.entry(f).or_default().push(p),
                Err(e) => eprintln!("skipped {}: {e}", p.display()),
            }
        }
        for (_, mut candidates) in by_print {
            candidates.sort();
            // Byte by byte against the first, in case two fingerprints matched by chance.
            while candidates.len() >= 2 {
                let first = candidates.remove(0);
                let (alike, rest): (Vec<_>, Vec<_>) = candidates
                    .into_iter()
                    .partition(|p| same(&first, p).unwrap_or(false));
                if !alike.is_empty() {
                    let mut g = vec![first];
                    g.extend(alike);
                    groups.push((size, g));
                }
                candidates = rest;
            }
        }
    }
    groups.sort_by(|a, b| {
        let waste = |g: &(u64, Vec<PathBuf>)| g.0 * (g.1.len() as u64 - 1);
        waste(b).cmp(&waste(a)).then_with(|| a.1.cmp(&b.1))
    });
    groups
}

/// A CSV field, quoted when it must be.
fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{HELP}");
        return;
    }
    let o = match parse_args(&args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("dupe-finder: {e}");
            std::process::exit(2);
        }
    };
    let mut files = Vec::new();
    for folder in &o.folders {
        if !folder.is_dir() {
            eprintln!("dupe-finder: {} isn't a folder", folder.display());
            std::process::exit(2);
        }
        files_in(folder, o.hidden, &mut files);
    }
    let looked_at = files.len();
    let groups = find_duplicates(files, o.min_size);
    if o.csv {
        println!("group,size,path");
        for (i, (size, paths)) in groups.iter().enumerate() {
            for p in paths {
                println!("{},{size},{}", i + 1, csv_field(&p.display().to_string()));
            }
        }
        return;
    }
    let mut wasted = 0;
    for (size, paths) in &groups {
        wasted += size * (paths.len() as u64 - 1);
        println!("{} copies of {} each:", paths.len(), human(*size));
        for p in paths {
            println!("  {}", p.display());
        }
        println!();
    }
    match groups.len() {
        0 => println!("No duplicates in {looked_at} files."),
        n => println!(
            "{n} sets of duplicates in {looked_at} files. The extra copies take {}.",
            human(wasted)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh, empty folder for a test.
    fn scratch(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("dupe-finder-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size("500"), Some(500));
        assert_eq!(parse_size("100K"), Some(102_400));
        assert_eq!(parse_size("1.5mb"), Some(1_572_864));
        assert_eq!(parse_size("lots"), None);
        assert_eq!(human(512), "512 B");
        assert_eq!(human(1536), "1.5 KB");
        assert_eq!(human(3 << 30), "3.0 GB");
    }

    #[test]
    fn arguments() {
        let a = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        let o = parse_args(&a("--min-size 1K --csv one two")).unwrap();
        assert_eq!((o.min_size, o.csv, o.folders.len()), (1024, true, 2));
        assert!(parse_args(&a("--csv")).is_err());
        assert!(parse_args(&a("--fast x")).is_err());
    }

    #[test]
    fn finds_the_same_files_and_only_those() {
        let d = scratch("find");
        std::fs::create_dir(d.join("sub")).unwrap();
        std::fs::write(d.join("a.txt"), "hello world").unwrap();
        std::fs::write(d.join("sub/copy of a.txt"), "hello world").unwrap();
        // The same size, other bytes: not a duplicate.
        std::fs::write(d.join("b.txt"), "hello there").unwrap();
        std::fs::write(d.join("empty1"), "").unwrap();
        std::fs::write(d.join("empty2"), "").unwrap();
        std::fs::write(d.join(".hidden"), "hello world").unwrap();
        let mut files = Vec::new();
        files_in(&d, false, &mut files);
        let groups = find_duplicates(files, 1);
        assert_eq!(groups.len(), 1, "{groups:?}");
        assert_eq!(groups[0].0, 11);
        assert_eq!(
            groups[0].1,
            vec![d.join("a.txt"), d.join("sub/copy of a.txt")]
        );
        // With hidden files, the hidden copy joins the group.
        let mut files = Vec::new();
        files_in(&d, true, &mut files);
        assert_eq!(find_duplicates(files, 1)[0].1.len(), 3);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn csv_quoting() {
        assert_eq!(csv_field("plain"), "plain");
        assert_eq!(csv_field("a, b"), "\"a, b\"");
        assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
    }
}
