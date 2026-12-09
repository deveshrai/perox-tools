# Console app: Dupe Finder

A command-line tool that finds files with the same contents (the photo saved three times, the download fetched twice) and says how much space the extra copies take. It only reports: deciding what to delete stays with you. About 30 minutes; no libraries beyond Rust's own.

```console
$ dupe-finder Photos Backup Downloads
3 copies of 2.3 MB each:
  Backup/Photos/beach.jpg
  Downloads/IMG_2041.jpg
  Photos/2025/beach.jpg

2 copies of 830.1 KB each:
  Backup/Photos/dog.jpg
  Photos/2025/dog.jpg

2 copies of 117.2 KB each:
  Downloads/invoice-march (1).pdf
  Downloads/invoice-march.pdf

3 sets of duplicates in 9 files. The extra copies take 5.5 MB.
```

You'll learn to:
- read a command line by hand, with options and good error messages;
- walk folders recursively, and read files in pieces so a 4 GB video doesn't need 4 GB of memory;
- make a slow job fast by doing the cheap checks first;
- test code that works on files, with a throwaway folder.

The finished program is in `walkthroughs/dupe-finder`.

## 1. Make the app

1. **File › New App…**, pick **Console Program**, press **Choose Folder and Create…** and name the folder `dupe-finder`.
2. PeroxIDE opens `src/main.rs`: a small program that greets you. Press **Run**: it starts in the **Terminal** panel and asks your name. That's the shape of every console program: read, work, print.

You'll replace all of `main.rs`, in the parts below.

## 2. The plan

Comparing every file with every other is far too slow: 10,000 files make 50 million pairs. Instead, three steps, each cheaper than the next is costly:

1. **Group by size.** Files of different sizes can't be the same, and the size is known without opening the file. Most sizes are unique, so most files are never read.
2. **Fingerprint** each file in a group of the same size: read it once and boil it down to a 64-bit number. Different fingerprints, different files.
3. **Compare byte by byte** files whose fingerprints match, to be certain: two different files can, very rarely, share a fingerprint.

## 3. The command line

At the top, a help text and what the options say:

```rust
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

#[derive(Debug, Clone, PartialEq)]
struct Options {
    folders: Vec<PathBuf>,
    min_size: u64,
    hidden: bool,
    csv: bool,
}
```

`parse_args` walks the arguments once. An option that takes a value (`--min-size 5M`) takes the next one with `it.next()`; anything that doesn't start with `-` is a folder; anything else is a mistake, reported with what to do about it:

```rust
fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut o = Options { folders: Vec::new(), min_size: 1, hidden: false, csv: false };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--min-size" => {
                let v = it.next().ok_or("--min-size needs a size, such as 100K")?;
                o.min_size = parse_size(v).ok_or_else(|| format!("{v:?} isn't a size (try 500, 100K, 5M or 1G)"))?;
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
```

Two small helpers turn sizes into numbers and back: `parse_size("5M")` is 5,242,880 bytes, and `human(5_767_168)` is `5.5 MB`. They're in the full listing below.

For a tool with many options and subcommands, the [clap](https://docs.rs/clap) library does this for you; for four options, a `match` is shorter than learning it.

## 4. Walking the folders

```rust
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
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            files_in(&entry.path(), hidden, out);
        } else if kind.is_file()
            && let Ok(meta) = entry.metadata()
        {
            out.push((entry.path(), meta.len()));
        }
    }
}
```

- It calls itself for each folder inside: that's how it reaches every level.
- `file_type()` doesn't follow links, so a link to a folder isn't walked (it could lead round in a circle) and a link to a file isn't counted as a second copy.
- A folder it can't read (no permission) is reported on **stderr** with `eprintln!` and skipped. Messages go to stderr and results to stdout, so `dupe-finder … > list.txt` saves only the results.

## 5. Fingerprints, read in pieces

```rust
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
```

The file goes through a 64 KB buffer, so memory stays small whatever the file's size. `DefaultHasher` is the hash Rust's own `HashMap` uses: quick, and the same for the same bytes every time. It isn't meant to resist someone crafting collisions on purpose, which is why step 3 checks.

`same(a, b)` reads both files side by side in 64 KB pieces and stops at the first difference. Note `read_full` in the listing: a plain `read` may return fewer bytes than asked for, even mid-file, so it keeps reading until the buffer is full or the file ends.

## 6. Putting it together

```rust
fn find_duplicates(files: Vec<(PathBuf, u64)>, min_size: u64) -> Vec<(u64, Vec<PathBuf>)> {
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
            while candidates.len() >= 2 {
                let first = candidates.remove(0);
                let (alike, rest): (Vec<_>, Vec<_>) =
                    candidates.into_iter().partition(|p| same(&first, p).unwrap_or(false));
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
```

`entry(key).or_default().push(…)` is the usual way to group with a `HashMap`: it makes the list the first time a key is seen. The groups are sorted by wasted space (the size times the copies beyond the first), so the biggest savings come first.

## 7. main

```rust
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
    // … walk each folder, find the duplicates, print them (see the listing)
}
```

`std::process::exit(2)` ends the program with a non-zero **exit code**, which scripts and shells read as "it failed". Starting the message with the program's name is the convention: in a script's output, you know who's complaining.

## 8. Run it

In the **Terminal** panel:

```console
$ cargo run -- ~/Pictures ~/Downloads
$ cargo run -- --min-size 1M --csv ~/Documents > dupes.csv
$ cargo run -- --help
```

Everything after `--` goes to your program rather than to cargo. The CSV opens in any spreadsheet:

```text
group,size,path
1,2400000,Backup/Photos/beach.jpg
1,2400000,Downloads/IMG_2041.jpg
1,2400000,Photos/2025/beach.jpg
```

Built in release mode (`cargo run --release -- …`), it goes through tens of thousands of files in seconds; most of the time is the disk.

## 9. Tests

Code that works on files is tested on files: each test makes a folder of its own in the system's temporary folder, fills it, and removes it at the end.

```rust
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
    assert_eq!(groups[0].1, vec![d.join("a.txt"), d.join("sub/copy of a.txt")]);
    // …
}
```

`b.txt` is the important case: the same size as `a.txt` and different bytes, so it must pass step 1, fail step 2 and stay out. Press **Test**: four tests pass.

## 10. Ship it

**Build › Package App…** makes, for a console program, a `.zip` of the program on macOS, a `.deb` and `.zip` on Linux, and on Windows an `.msi` that puts it on the PATH (see [Packaging](../guide/packaging.md)). Or, for yourself, `cargo install --path .` puts it in `~/.cargo/bin`.

## Ideas

- `--move-to FOLDER`: move every copy but the first into a folder to look through and empty yourself. Safer than deleting.
- Show progress on stderr for big folders (`eprint!("\r{n} files…")`).
- Read the files in a group on several threads with `std::thread::scope`: faster on SSDs.

## The whole program

```rust
{{#include ../../../walkthroughs/dupe-finder/src/main.rs}}
```
