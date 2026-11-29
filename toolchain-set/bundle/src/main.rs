//! `cargo run -p perox-bundle [OUT]`: puts together what installs with PeroxIDE, in
//! `OUT` (default `target/bundle`). PeroxIDE's Package App runs it first
//! (`before-package` in apps/peroxide/Cargo.toml) and installs the folders with the IDE:
//!
//! - `sdk/`: the runtime crates new apps depend on (`perox-ui`, `perox-slint`), with a
//!   workspace manifest giving them what they inherit from this one.
//! - `toolchain/`: the Toolchain Set's Rust (rustc, cargo, std, rustfmt, clippy,
//!   rust-analyzer), copied from rustup's install of the pinned version.
//! - `crates/`: every crate a new app's build needs (cargo's downloaded `.crate` files
//!   and index entries) and the lockfile that pins them, so a new app builds without
//!   downloading anything. The IDE copies them into cargo's cache when it makes one.

use std::path::{Path, PathBuf};
use std::process::Command;

type Res<T> = Result<T, String>;
/// A step: the workspace root and the output folder.
type Step = fn(&Path, &Path) -> Res<()>;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = perox_build::canonical(&root);
    let out = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target/bundle"));
    // Absolute: the steps write paths into manifests elsewhere.
    let _ = std::fs::create_dir_all(&out);
    // Without Windows' `\\?\` prefix, which TOML paths and cargo don't take.
    let out = perox_build::canonical(&out);
    let steps: [(&str, Step); 3] = [("sdk", sdk), ("toolchain", toolchain), ("crates", crates)];
    for (name, step) in steps {
        println!("bundle: {name}…");
        if let Err(e) = step(&root, &out) {
            eprintln!("bundle: {name} failed: {e}");
            std::process::exit(1);
        }
    }
    println!("bundle: done, in {}", out.display());
}

fn io(what: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", what.display())
}

/// Copies `src` into `dst`, files and folders, links followed, skipping `skip` (names).
fn copy_tree(src: &Path, dst: &Path, skip: &[&str]) -> Res<u64> {
    std::fs::create_dir_all(dst).map_err(io(dst))?;
    let mut bytes = 0;
    for e in std::fs::read_dir(src).map_err(io(src))?.flatten() {
        let name = e.file_name();
        if skip.iter().any(|s| name == *s) {
            continue;
        }
        let (from, to) = (e.path(), dst.join(&name));
        if from.is_dir() {
            bytes += copy_tree(&from, &to, skip)?;
        } else {
            bytes += std::fs::copy(&from, &to).map_err(io(&from))?;
        }
    }
    Ok(bytes)
}

fn table(text: &str, what: &Path) -> Res<toml::Table> {
    text.parse().map_err(|e| format!("{}: {e}", what.display()))
}

/// The runtime crates and a workspace manifest with the fields and dependency versions
/// they inherit.
fn sdk(root: &Path, out: &Path) -> Res<()> {
    let dir = out.join("sdk");
    let _ = std::fs::remove_dir_all(&dir);
    let ws_path = root.join("Cargo.toml");
    let ws = table(
        &std::fs::read_to_string(&ws_path).map_err(io(&ws_path))?,
        &ws_path,
    )?;
    let ws = ws
        .get("workspace")
        .and_then(|w| w.as_table())
        .ok_or("no [workspace]")?;
    let all_deps = ws
        .get("dependencies")
        .and_then(|d| d.as_table())
        .cloned()
        .unwrap_or_default();
    let mut deps = toml::Table::new();
    let crates = ["perox-ui", "perox-slint"];
    for c in crates {
        let src = root.join("crates").join(c);
        for part in ["Cargo.toml", "README.md"] {
            if src.join(part).is_file() {
                std::fs::create_dir_all(dir.join(c)).map_err(io(&dir))?;
                std::fs::copy(src.join(part), dir.join(c).join(part)).map_err(io(&src))?;
            }
        }
        copy_tree(&src.join("src"), &dir.join(c).join("src"), &[])?;
        // Every dependency it takes from the workspace, in every section.
        let m = src.join("Cargo.toml");
        let manifest = table(&std::fs::read_to_string(&m).map_err(io(&m))?, &m)?;
        let mut sections = vec![];
        for key in ["dependencies", "build-dependencies", "dev-dependencies"] {
            sections.extend(manifest.get(key).and_then(|d| d.as_table()).cloned());
        }
        if let Some(t) = manifest.get("target").and_then(|t| t.as_table()) {
            for v in t.values() {
                for key in ["dependencies", "build-dependencies", "dev-dependencies"] {
                    sections.extend(v.get(key).and_then(|d| d.as_table()).cloned());
                }
            }
        }
        for s in sections {
            for (name, spec) in s {
                let inherited = spec.get("workspace").and_then(|w| w.as_bool()) == Some(true);
                if inherited {
                    let v = all_deps.get(&name).ok_or(format!(
                        "{c} inherits `{name}`, which the workspace doesn't have"
                    ))?;
                    if v.get("path").is_some() {
                        return Err(format!(
                            "{c} depends on `{name}` by path: the SDK can't carry it"
                        ));
                    }
                    deps.insert(name, v.clone());
                }
            }
        }
    }
    let mut manifest = toml::Table::new();
    let mut w = toml::Table::new();
    w.insert("resolver".into(), "3".into());
    w.insert(
        "members".into(),
        toml::Value::Array(crates.iter().map(|c| (*c).into()).collect()),
    );
    // The SDK is MIT OR Apache-2.0, whatever the IDE's workspace says.
    let mut package = ws
        .get("package")
        .and_then(|p| p.as_table())
        .cloned()
        .unwrap_or_default();
    package.insert("license".into(), "MIT OR Apache-2.0".into());
    w.insert("package".into(), toml::Value::Table(package));
    w.insert("dependencies".into(), toml::Value::Table(deps));
    if let Some(l) = ws.get("lints") {
        w.insert("lints".into(), l.clone());
    }
    manifest.insert("workspace".into(), toml::Value::Table(w));
    let text = format!(
        "# The PeroxIDE runtime crates new apps depend on (MIT OR Apache-2.0), as installed\n# with the IDE. Made by perox-bundle from the PeroxIDE workspace.\n{}",
        toml::to_string(&manifest).map_err(|e| e.to_string())?
    );
    std::fs::write(dir.join("Cargo.toml"), text).map_err(io(&dir))?;
    for l in ["LICENSE-MIT", "LICENSE-APACHE"] {
        std::fs::copy(root.join(l), dir.join(l)).map_err(io(&root.join(l)))?;
    }
    // It must build where it's going: check it resolves on its own.
    let ok = Command::new(perox_build::tools::cargo().ok_or("no cargo")?)
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(&dir)
        .envs(perox_build::tools::env())
        .output()
        .map_err(|e| e.to_string())?;
    if !ok.status.success() {
        return Err(format!(
            "the SDK doesn't resolve: {}",
            String::from_utf8_lossy(&ok.stderr)
        ));
    }
    println!("  sdk: {}", crates.join(", "));
    Ok(())
}

/// rustup's install of the pinned Rust, minus its documentation.
fn toolchain(_root: &Path, out: &Path) -> Res<()> {
    let dir = out.join("toolchain");
    let _ = std::fs::remove_dir_all(&dir);
    let v = perox_build::tools::RUST_VERSION;
    let rustc = Command::new("rustup")
        .args(["which", "--toolchain", v, "rustc"])
        .output()
        .map_err(|e| {
            format!("rustup isn't installed (it's where the toolchain is copied from): {e}")
        })?;
    if !rustc.status.success() {
        return Err(format!(
            "Rust {v} isn't installed: rustup toolchain install {v}"
        ));
    }
    let rustc = PathBuf::from(String::from_utf8_lossy(&rustc.stdout).trim());
    let src = rustc
        .parent()
        .and_then(Path::parent)
        .ok_or("odd rustup layout")?;
    // Every component the set lists.
    for c in ["rustfmt", "clippy-driver", "rust-analyzer", "cargo"] {
        let exe = if cfg!(windows) {
            format!("{c}.exe")
        } else {
            c.to_owned()
        };
        if !src.join("bin").join(&exe).is_file() {
            return Err(format!(
                "{c} is missing from Rust {v}: rustup component add --toolchain {v} {c}"
            ));
        }
    }
    if !src.join("lib/rustlib/src").is_dir() {
        return Err(format!(
            "rust-src is missing: rustup component add --toolchain {v} rust-src"
        ));
    }
    let bytes = copy_tree(src, &dir, &["doc", "man"])?;
    println!("  toolchain: Rust {v}, {} MB", bytes / 1_000_000);
    Ok(())
}

/// The crates a new GUI app (any template) builds with, from cargo's cache after a
/// `cargo fetch` for every platform, and the lockfile that pins them.
fn crates(root: &Path, out: &Path) -> Res<()> {
    let dir = out.join("crates");
    let _ = std::fs::remove_dir_all(&dir);
    let work = out.join("lock-work");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(work.join("src")).map_err(io(&work))?;
    let sdk = out.join("sdk");
    let path = |c: &str| sdk.join(c).display().to_string().replace('\\', "/");
    // The templates' dependencies (apps/peroxide/src/templates.rs), with the SDK's
    // optional features too, so an app that turns them on is covered.
    std::fs::write(
        work.join("Cargo.toml"),
        format!(
            "[workspace]\n\n[package]\nname = \"{{{{NAME}}}}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nperox-ui = {{ path = \"{ui}\", features = [\"sqlite\"] }}\nslint = \"=1.19.0\"\n\n[build-dependencies]\nperox-slint = {{ path = \"{sl}\", features = [\"build\"] }}\n",
            ui = path("perox-ui"),
            sl = path("perox-slint"),
        ),
    )
    .map_err(io(&work))?;
    std::fs::write(work.join("src/main.rs"), "fn main() {}\n").map_err(io(&work))?;
    let cargo = perox_build::tools::cargo().ok_or("no cargo")?;
    let run = |args: &[&str]| -> Res<()> {
        let o = Command::new(&cargo)
            .args(args)
            .current_dir(&work)
            .envs(perox_build::tools::env())
            .output()
            .map_err(|e| e.to_string())?;
        if o.status.success() {
            Ok(())
        } else {
            Err(format!(
                "cargo {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&o.stderr)
            ))
        }
    };
    // `{{NAME}}` isn't a valid package name: lock as `app`, then put the placeholder back.
    let manifest = std::fs::read_to_string(work.join("Cargo.toml")).map_err(io(&work))?;
    std::fs::write(
        work.join("Cargo.toml"),
        manifest.replace("{{NAME}}", "peroxide-template-app"),
    )
    .map_err(io(&work))?;
    run(&["generate-lockfile"])?;
    run(&["fetch"])?;
    let lock = std::fs::read_to_string(work.join("Cargo.lock")).map_err(io(&work))?;
    std::fs::create_dir_all(&dir).map_err(io(&dir))?;
    std::fs::write(
        dir.join("gui.lock"),
        lock.replace("peroxide-template-app", "{{NAME}}"),
    )
    .map_err(io(&dir))?;
    // The .crate files and index entries cargo keeps for crates.io.
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cargo")))
        .ok_or("no CARGO_HOME")?;
    let registry = home.join("registry");
    let index_dir = std::fs::read_dir(registry.join("cache"))
        .map_err(io(&registry))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|n| n.starts_with("index.crates.io-"))
        .ok_or("no crates.io cache")?;
    let mut n = 0;
    let mut bytes = 0;
    let mut name = String::new();
    for line in lock.lines() {
        if let Some(v) = line.strip_prefix("name = \"") {
            name = v.trim_end_matches('"').to_owned();
        } else if let Some(v) = line.strip_prefix("version = \"") {
            let version = v.trim_end_matches('"');
            let file = format!("{name}-{version}.crate");
            let from = registry.join("cache").join(&index_dir).join(&file);
            if from.is_file() {
                let to = dir.join("cache").join(&index_dir).join(&file);
                std::fs::create_dir_all(to.parent().unwrap_or(&dir)).map_err(io(&dir))?;
                bytes += std::fs::copy(&from, &to).map_err(io(&from))?;
                n += 1;
                // Its index entry (sparse index cache layout: by name length).
                let lower = name.to_lowercase();
                let rel = match lower.len() {
                    1 => format!("1/{lower}"),
                    2 => format!("2/{lower}"),
                    3 => format!("3/{}/{lower}", &lower[..1]),
                    _ => format!("{}/{}/{lower}", &lower[..2], &lower[2..4]),
                };
                let idx = registry
                    .join("index")
                    .join(&index_dir)
                    .join(".cache")
                    .join(&rel);
                if idx.is_file() {
                    let to = dir.join("index").join(&index_dir).join(".cache").join(&rel);
                    std::fs::create_dir_all(to.parent().unwrap_or(&dir)).map_err(io(&dir))?;
                    std::fs::copy(&idx, &to).map_err(io(&idx))?;
                }
            }
        }
    }
    // The index's own settings: without them cargo won't use the cached entries offline.
    let config = registry.join("index").join(&index_dir).join("config.json");
    if config.is_file() {
        std::fs::copy(
            &config,
            dir.join("index").join(&index_dir).join("config.json"),
        )
        .map_err(io(&config))?;
    }
    let _ = std::fs::remove_dir_all(&work);
    let _ = root;
    println!("  crates: {n}, {} MB", bytes / 1_000_000);
    Ok(())
}
