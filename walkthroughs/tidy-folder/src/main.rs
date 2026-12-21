//! Tidy Folder: sorts a messy folder (Downloads, a desktop) into folders by kind:
//! Images, Documents, Audio, Video, Archives… or by month. It only shows what it
//! would do until you add --apply, and --undo puts everything back.
//!
//! ```text
//! tidy-folder ~/Downloads             # what would move where
//! tidy-folder ~/Downloads --apply     # move them
//! tidy-folder ~/Downloads --undo      # put them back
//! ```

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const HELP: &str = "\
Usage: tidy-folder FOLDER [--by-month] [--apply | --undo]

Sorts the files in FOLDER (not the folders in it) into folders by kind:
Images, Documents, Spreadsheets, Presentations, Audio, Video, Archives,
Code, Installers and Other.

  --by-month   Into a folder for each month instead (2026-12), by when the
               file was last changed
  --apply      Move the files. Without it, only shows what would move where
  --undo       Puts back what the last --apply moved (from FOLDER/.tidy-undo.tsv)
  -h, --help   Show this

Hidden files (names starting with a dot) are left alone. A file never
replaces another: if the name is taken, it becomes \"name (2).ext\".";

/// The kinds, and the extensions that belong to each.
const KINDS: &[(&str, &[&str])] = &[
    (
        "Images",
        &[
            "jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "bmp", "tif", "tiff", "svg",
            "raw", "cr2", "nef", "arw", "dng",
        ],
    ),
    (
        "Documents",
        &[
            "pdf", "doc", "docx", "odt", "rtf", "txt", "md", "pages", "epub",
        ],
    ),
    (
        "Spreadsheets",
        &["xls", "xlsx", "ods", "csv", "tsv", "numbers"],
    ),
    ("Presentations", &["ppt", "pptx", "odp", "key"]),
    (
        "Audio",
        &[
            "mp3", "m4a", "aac", "flac", "ogg", "oga", "wav", "opus", "aiff",
        ],
    ),
    ("Video", &["mp4", "mov", "mkv", "avi", "webm", "m4v", "wmv"]),
    (
        "Archives",
        &["zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst"],
    ),
    (
        "Code",
        &[
            "rs", "py", "js", "ts", "html", "css", "json", "toml", "yaml", "yml", "sh", "c", "cpp",
            "h", "java", "go", "ipynb",
        ],
    ),
    (
        "Installers",
        &["dmg", "pkg", "exe", "msi", "deb", "rpm", "apk", "appimage"],
    ),
];

const UNDO_FILE: &str = ".tidy-undo.tsv";

/// The folder a file goes in, by its extension (any case).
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

/// `2026-12` for a time: the month in UTC.
fn month_of(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (y, m, _) = civil_from_days(secs.div_euclid(86_400));
    format!("{y:04}-{m:02}")
}

/// Year, month and day for days since 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// A move: from `from` to `to`, both inside the folder.
#[derive(Debug, Clone, PartialEq)]
struct Move {
    from: PathBuf,
    to: PathBuf,
}

/// `name.ext`, else `name (2).ext`, `name (3).ext`… whichever isn't taken (on disk
/// or by an earlier move in this plan).
fn free_name(dir: &Path, name: &str, taken: &[PathBuf]) -> PathBuf {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    let mut n = 1;
    loop {
        let candidate = if n == 1 {
            dir.join(name)
        } else {
            dir.join(format!("{stem} ({n}){ext}"))
        };
        if !candidate.exists() && !taken.contains(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// What would move where: every visible file directly in `folder`, sorted by name.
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
        let sub = if by_month {
            month_of(modified)
        } else {
            kind_of(&name).to_owned()
        };
        let dir = folder.join(sub);
        let taken: Vec<PathBuf> = moves.iter().map(|m| m.to.clone()).collect();
        let to = free_name(&dir, &name, &taken);
        moves.push(Move {
            from: folder.join(&name),
            to,
        });
    }
    Ok(moves)
}

/// Makes the moves, and writes the undo list as it goes (so a stop half-way can still
/// be undone). Returns how many moved.
fn apply(folder: &Path, moves: &[Move]) -> io::Result<usize> {
    let mut undo = String::new();
    let mut done = 0;
    let result = (|| {
        for m in moves {
            if let Some(dir) = m.to.parent() {
                std::fs::create_dir_all(dir)?;
            }
            // rename never replaces here: free_name chose a name that isn't there.
            std::fs::rename(&m.from, &m.to)?;
            undo += &format!("{}\t{}\n", m.from.display(), m.to.display());
            done += 1;
        }
        Ok(())
    })();
    std::fs::write(folder.join(UNDO_FILE), &undo)?;
    result.map(|()| done)
}

/// Puts back what the last `apply` moved, newest first, and removes the folders it
/// made if they're empty. Returns how many went back.
fn undo(folder: &Path) -> Result<usize, String> {
    let list = folder.join(UNDO_FILE);
    let text = std::fs::read_to_string(&list)
        .map_err(|_| format!("nothing to undo in {}", folder.display()))?;
    let mut back = 0;
    let mut dirs = Vec::new();
    for line in text.lines().rev() {
        let Some((from, to)) = line.split_once('\t') else {
            continue;
        };
        let (from, to) = (PathBuf::from(from), PathBuf::from(to));
        if from.exists() {
            eprintln!("left {}: {} is there again", to.display(), from.display());
            continue;
        }
        match std::fs::rename(&to, &from) {
            Ok(()) => back += 1,
            Err(e) => eprintln!("couldn't put back {}: {e}", to.display()),
        }
        if let Some(d) = to.parent() {
            dirs.push(d.to_path_buf());
        }
    }
    dirs.sort();
    dirs.dedup();
    for d in dirs {
        let _ = std::fs::remove_dir(d); // only when empty
    }
    let _ = std::fs::remove_file(list);
    Ok(back)
}

/// A path for showing, relative to the folder.
fn short(folder: &Path, p: &Path) -> String {
    p.strip_prefix(folder).unwrap_or(p).display().to_string()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{HELP}");
        return;
    }
    let mut folder = None;
    let (mut by_month, mut do_apply, mut do_undo) = (false, false, false);
    for a in &args {
        match a.as_str() {
            "--by-month" => by_month = true,
            "--apply" => do_apply = true,
            "--undo" => do_undo = true,
            s if s.starts_with('-') => fail(&format!("unknown option {s} (see --help)")),
            f if folder.is_none() => folder = Some(PathBuf::from(f)),
            _ => fail("give one folder (see --help)"),
        }
    }
    let Some(folder) = folder else {
        fail("give the folder to tidy (see --help)")
    };
    if !folder.is_dir() {
        fail(&format!("{} isn't a folder", folder.display()));
    }
    if do_undo {
        match undo(&folder) {
            Ok(n) => println!("Put {n} files back."),
            Err(e) => fail(&e),
        }
        return;
    }
    let moves = plan(&folder, by_month)
        .unwrap_or_else(|e| fail(&format!("couldn't read {}: {e}", folder.display())));
    if moves.is_empty() {
        println!(
            "Nothing to tidy: no files directly in {}.",
            folder.display()
        );
        return;
    }
    let width = moves
        .iter()
        .map(|m| short(&folder, &m.from).chars().count())
        .max()
        .unwrap_or(0)
        .min(50);
    for m in &moves {
        println!(
            "{:<width$}  →  {}",
            short(&folder, &m.from),
            short(&folder, &m.to)
        );
    }
    if do_apply {
        match apply(&folder, &moves) {
            Ok(n) => println!(
                "\nMoved {n} files. To put them back: tidy-folder {} --undo",
                folder.display()
            ),
            Err(e) => fail(&format!(
                "stopped: {e}. What moved can be put back with --undo"
            )),
        }
    } else {
        println!(
            "\n{} files would move. Nothing has changed: add --apply to move them.",
            moves.len()
        );
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("tidy-folder: {msg}");
    std::process::exit(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("tidy-folder-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn kinds() {
        assert_eq!(kind_of("Holiday.JPG"), "Images");
        assert_eq!(kind_of("report.final.pdf"), "Documents");
        assert_eq!(kind_of("PeroxIDE.dmg"), "Installers");
        assert_eq!(kind_of("notes"), "Other");
        assert_eq!(kind_of(".bashrc"), "Other");
    }

    #[test]
    fn months() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_431), (2025, 12, 9));
        assert_eq!(
            month_of(UNIX_EPOCH + std::time::Duration::from_secs(1_798_761_600)),
            "2027-01"
        );
    }

    #[test]
    fn plans_moves_and_undoes_them() {
        let d = scratch("tidy");
        for f in [
            "photo.jpg",
            "song.mp3",
            "letter.pdf",
            "README",
            ".hidden.jpg",
        ] {
            std::fs::write(d.join(f), f).unwrap();
        }
        // A name already taken in Images: the new one becomes "photo (2).jpg".
        std::fs::create_dir(d.join("Images")).unwrap();
        std::fs::write(d.join("Images/photo.jpg"), "older").unwrap();
        let moves = plan(&d, false).unwrap();
        let to: Vec<String> = moves.iter().map(|m| short(&d, &m.to)).collect();
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(
            to,
            [
                "Other/README".replace('/', &sep.to_string()),
                "Documents/letter.pdf".replace('/', &sep.to_string()),
                "Images/photo (2).jpg".replace('/', &sep.to_string()),
                "Audio/song.mp3".replace('/', &sep.to_string()),
            ]
        );
        assert_eq!(apply(&d, &moves).unwrap(), 4);
        assert_eq!(
            std::fs::read_to_string(d.join("Images/photo (2).jpg")).unwrap(),
            "photo.jpg"
        );
        assert_eq!(
            std::fs::read_to_string(d.join("Images/photo.jpg")).unwrap(),
            "older"
        );
        assert!(d.join(".hidden.jpg").exists());
        assert_eq!(undo(&d).unwrap(), 4);
        assert!(d.join("photo.jpg").exists() && d.join("README").exists());
        // Folders it made and emptied are gone; the one that was there stays.
        assert!(!d.join("Audio").exists());
        assert!(d.join("Images/photo.jpg").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
