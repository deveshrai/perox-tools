# Console app: Tidy Folder

A command-line tool that sorts a messy folder (Downloads, a desktop) into folders by kind: Images, Documents, Audio, Video, Archives and so on, or into a folder for each month. It shows what it would do and changes nothing until you add `--apply`, and `--undo` puts everything back. About 30 minutes; no libraries beyond Rust's own.

```console
$ tidy-folder Downloads
IMG_2041.jpg               →  Images/IMG_2041.jpg
PeroxIDE-0.8.20.dmg        →  Installers/PeroxIDE-0.8.20.dmg
Screenshot 2026-12-01.png  →  Images/Screenshot 2026-12-01.png
budget.xlsx                →  Spreadsheets/budget.xlsx
holiday-mix.mp3            →  Audio/holiday-mix.mp3
main.rs                    →  Code/main.rs
notes                      →  Other/notes
site-backup.zip            →  Archives/site-backup.zip
talk.mp4                   →  Video/talk.mp4
tax-return-2025.pdf        →  Documents/tax-return-2025.pdf

10 files would move. Nothing has changed: add --apply to move them.
```

You'll learn to:
- make a program that changes files safe: a dry run first, never overwriting, and an undo;
- plan all the changes before making any;
- work out dates without a library;
- test moving files, then moving them back.

The finished program is in `walkthroughs/tidy-folder`.

## 1. Make the app

**File › New App…**, **Console Program**, folder `tidy-folder`. Replace `src/main.rs` with the parts below.

## 2. Rules for a program that moves your files

1. **Show first.** Without `--apply`, it only prints the plan.
2. **Never replace a file.** If `Images/photo.jpg` exists, the new one becomes `Images/photo (2).jpg`.
3. **Leave what isn't yours.** Folders, and hidden files (`.DS_Store`, `.git`), aren't touched.
4. **Make it undoable.** Every move is written down as it happens; `--undo` reverses them.

The code follows from these.

## 3. Kinds

```rust
const KINDS: &[(&str, &[&str])] = &[
    ("Images", &["jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "bmp", "tif", "tiff", "svg", "raw", "cr2", "nef", "arw", "dng"]),
    ("Documents", &["pdf", "doc", "docx", "odt", "rtf", "txt", "md", "pages", "epub"]),
    ("Spreadsheets", &["xls", "xlsx", "ods", "csv", "tsv", "numbers"]),
    // … Presentations, Audio, Video, Archives, Code, Installers
];

fn kind_of(name: &str) -> &'static str {
    let ext = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => ext.to_ascii_lowercase(),
        _ => return "Other",
    };
    KINDS
        .iter()
        .find(|(_, exts)| exts.contains(&ext.as_str()))
        .map_or("Other", |(kind, _)| kind)
}
```

A table in a `const` is easy to read and to change: add your own kinds there. `rsplit_once('.')` splits at the last dot, so `report.final.pdf` is a `pdf`; a name like `.bashrc` (nothing before the dot) has no extension.

## 4. Months, without a date library

`--by-month` sorts by when each file was last changed. The standard library gives that as a `SystemTime`, seconds since 1 January 1970, not as a year and month. Converting is a known calculation:

```rust
fn month_of(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (y, m, _) = civil_from_days(secs.div_euclid(86_400));
    format!("{y:04}-{m:02}")
}
```

`civil_from_days` (in the listing) is Howard Hinnant's algorithm, used inside C++'s and many other date libraries: exact for every day, leap years included, in a dozen lines. It works in UTC, so a file changed just before midnight on the last of the month may land in the next month; for sorting downloads, that's fine. The [chrono](https://docs.rs/chrono) library does time zones properly when they matter.

## 5. Planning every move first

```rust
#[derive(Debug, Clone, PartialEq)]
struct Move {
    from: PathBuf,
    to: PathBuf,
}

fn plan(folder: &Path, by_month: bool) -> io::Result<Vec<Move>> {
    let mut files: Vec<(String, SystemTime)> = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || !entry.file_type()?.is_file() {
            continue;
        }
        let modified = entry.metadata()?.modified().unwrap_or(UNIX_EPOCH);
        files.push((name, modified));
    }
    files.sort();
    let mut moves: Vec<Move> = Vec::new();
    for (name, modified) in files {
        let sub = if by_month { month_of(modified) } else { kind_of(&name).to_owned() };
        let dir = folder.join(sub);
        let taken: Vec<PathBuf> = moves.iter().map(|m| m.to.clone()).collect();
        let to = free_name(&dir, &name, &taken);
        moves.push(Move { from: folder.join(&name), to });
    }
    Ok(moves)
}
```

The plan is a list of `Move`s, made before anything changes. The dry run prints it; `--apply` carries it out. The same code decides both, so what you saw is what happens.

`free_name` finds a name that isn't taken, on disk **or by an earlier move in the plan**: two `photo.jpg`s from different places mustn't both be planned as `Images/photo.jpg`.

```rust
fn free_name(dir: &Path, name: &str, taken: &[PathBuf]) -> PathBuf {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    let mut n = 1;
    loop {
        let candidate = if n == 1 { dir.join(name) } else { dir.join(format!("{stem} ({n}){ext}")) };
        if !candidate.exists() && !taken.contains(&candidate) {
            return candidate;
        }
        n += 1;
    }
}
```

## 6. Applying, and writing the undo list

```rust
fn apply(folder: &Path, moves: &[Move]) -> io::Result<usize> {
    let mut undo = String::new();
    let mut done = 0;
    let result = (|| {
        for m in moves {
            if let Some(dir) = m.to.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::rename(&m.from, &m.to)?;
            undo += &format!("{}\t{}\n", m.from.display(), m.to.display());
            done += 1;
        }
        Ok(())
    })();
    std::fs::write(folder.join(UNDO_FILE), &undo)?;
    result.map(|()| done)
}
```

- `rename` moves a file within a disk instantly, however big it is: only the folder entries change.
- The loop runs inside a closure, `(|| { … })()`, so that `?` leaves the closure, not the function. Whether all the moves succeed or one fails half-way, the undo list of what **did** move is still written.
- The list is a tab-separated file in the folder, `.tidy-undo.tsv`: hidden, and readable if you ever want to look.

## 7. Undo

`undo` reads the list from the end (the last move first), moves each file back, and skips one whose old place has been taken in the meantime rather than replace it. Then it removes the folders it made, with `remove_dir`, which only removes **empty** folders, so a folder that had other things in it stays.

```console
$ tidy-folder Downloads --apply
…
Moved 10 files. To put them back: tidy-folder Downloads --undo

$ tidy-folder Downloads --undo
Put 10 files back.
```

## 8. main

`main` reads the options (`--by-month`, `--apply`, `--undo` and one folder), then:
- with `--undo`, undoes and stops;
- otherwise makes the plan and prints it, lining up the arrows by padding the names to the longest (up to 50 characters);
- with `--apply`, carries it out; without, says that nothing has changed.

`fail(msg) -> !` prints a message and exits with code 2. Its return type `!` ("never returns") lets it stand in anywhere a value is expected: `let Some(folder) = folder else { fail("…") };`.

## 9. Run it

In the **Terminal** panel: `cargo run -- ~/Downloads` to see the plan, then `cargo run -- ~/Downloads --apply`. Try `--by-month` on a folder of photos.

## 10. Tests

The main test builds a small messy folder, including a name that's already taken, then plans, applies and undoes, checking each step:

```rust
#[test]
fn plans_moves_and_undoes_them() {
    let d = scratch("tidy");
    for f in ["photo.jpg", "song.mp3", "letter.pdf", "README", ".hidden.jpg"] {
        std::fs::write(d.join(f), f).unwrap();
    }
    // A name already taken in Images: the new one becomes "photo (2).jpg".
    std::fs::create_dir(d.join("Images")).unwrap();
    std::fs::write(d.join("Images/photo.jpg"), "older").unwrap();
    let moves = plan(&d, false).unwrap();
    // … the four moves, in name order, photo.jpg as "photo (2).jpg"
    assert_eq!(apply(&d, &moves).unwrap(), 4);
    assert_eq!(std::fs::read_to_string(d.join("Images/photo.jpg")).unwrap(), "older");
    assert!(d.join(".hidden.jpg").exists());
    assert_eq!(undo(&d).unwrap(), 4);
    assert!(!d.join("Audio").exists());
    assert!(d.join("Images/photo.jpg").exists());
}
```

It checks the old `photo.jpg` wasn't replaced, the hidden file wasn't moved, and that undo removed the `Audio` folder it made but kept `Images`, which was there before. Paths are compared with the system's separator, so the test passes on Windows too. Press **Test**: three tests pass.

## Ideas

- Read the kinds from a file in the folder (`.tidy.toml`), so each folder can have its own rules.
- `--older-than 30d`: only tidy what you haven't touched in a month.
- Moving between disks: `rename` fails across disks, so copy and then remove.

## The whole program

```rust
{{#include ../../../walkthroughs/tidy-folder/src/main.rs}}
```
