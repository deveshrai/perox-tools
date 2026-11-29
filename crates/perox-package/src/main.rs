//! `perox-package`: Package App without the IDE, for release scripts and CI.
//!
//! ```text
//! perox-package <app folder> [--target-dir DIR] [--out DIR] [--formats app,dmg,deb,appimage,msi,zip]
//! ```
//!
//! The app's release build must already be in `<target-dir>/release` (default
//! `target`); the packages go to `--out` (default `<target-dir>/peroxide/package`).
//! Without `--formats`, what this OS makes for this kind of app.

use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let mut app = None;
    let mut target = PathBuf::from("target");
    let mut out = None;
    let mut formats = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--target-dir" => target = args.next().map(PathBuf::from).unwrap_or(target),
            "--out" => out = args.next().map(PathBuf::from),
            "--formats" => {
                for f in args
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .filter(|f| !f.is_empty())
                {
                    match perox_package::Format::parse(f) {
                        Some(f) => formats.push(f),
                        None => fail(&format!("unknown format `{f}`")),
                    }
                }
            }
            "-h" | "--help" => {
                println!(
                    "usage: perox-package <app folder> [--target-dir DIR] [--out DIR] [--formats a,b]"
                );
                return;
            }
            _ if app.is_none() => app = Some(PathBuf::from(a)),
            _ => fail(&format!("unexpected `{a}`")),
        }
    }
    let app = app.unwrap_or_else(|| fail("which app? perox-package <app folder>"));
    let info = perox_package::AppInfo::load(&app, &target).unwrap_or_else(|e| fail(&e));
    if formats.is_empty() {
        formats = perox_package::host_formats_for(&info);
    }
    let out = out.unwrap_or_else(|| target.join("peroxide").join("package"));
    match perox_package::package(&info, &out, &formats, &mut |l| println!("{l}")) {
        Ok(files) => {
            for f in files {
                println!("made: {}", f.display());
            }
        }
        Err(e) => fail(&e),
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("perox-package: {msg}");
    std::process::exit(1)
}
