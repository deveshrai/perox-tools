//! What building apps needs on this computer, whether it's there, and how to get what
//! isn't: Tools › Set Up in the IDE, `setup.status` / `setup.install` over MCP.
//!
//! What can be shipped comes with the IDE (the Toolchain Set's Rust, the runtime SDK,
//! the crates new apps use: see `perox-bundle`). What can't (the system's C compiler and
//! linker, which Apple's and Microsoft's licences keep us from shipping, and on Linux
//! the system libraries Slint draws with) is installed by the OS's own installer.

use perox_platform::Os;
use std::path::{Path, PathBuf};

use crate::tools;

/// One thing builds need.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub id: &'static str,
    pub title: &'static str,
    /// Without it nothing builds (else some features don't work: the debugger, say).
    pub required: bool,
    pub ok: bool,
    /// Where it was found, or what's missing.
    pub detail: String,
    /// How to get it, when it's missing.
    pub fix: Option<Fix>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Fix {
    /// Copy the crates installed with the IDE into cargo's cache (no download).
    SeedCrates,
    /// Start a program that shows its own installer (Apple's command line tools).
    Open { program: String, args: Vec<String> },
    /// A command line for the terminal panel, where it can ask for a password.
    Terminal(String),
}

impl Fix {
    /// What it does, for people.
    pub fn describe(&self) -> String {
        match self {
            Fix::SeedCrates => {
                "Copies the crates installed with PeroxIDE into cargo's cache.".into()
            }
            Fix::Open { program, args } => format!("Runs {program} {}", args.join(" ")),
            Fix::Terminal(line) => format!("In the terminal: {line}"),
        }
    }
}

fn runs(program: &str, args: &[&str]) -> Option<String> {
    let o = perox_platform::command(program).args(args).output().ok()?;
    o.status
        .success()
        .then(|| String::from_utf8_lossy(&o.stdout).trim().to_owned())
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").to_owned()
}

/// The Linux distribution's package manager: (install command, package names for a C
/// toolchain, for Slint's libraries and perox-ui's sound, for LLDB).
fn linux_packages() -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    let has = |p: &str| runs("sh", &["-c", &format!("command -v {p}")]).is_some();
    if has("apt-get") {
        Some((
            "sudo apt-get install -y",
            "build-essential pkg-config",
            "libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libasound2-dev",
            "lldb",
        ))
    } else if has("dnf") {
        Some((
            "sudo dnf install -y",
            "gcc gcc-c++ make pkgconf-pkg-config",
            "fontconfig-devel libxkbcommon-devel libxkbcommon-x11-devel wayland-devel alsa-lib-devel",
            "lldb",
        ))
    } else if has("pacman") {
        Some((
            "sudo pacman -S --needed --noconfirm",
            "base-devel",
            "fontconfig libxkbcommon libxkbcommon-x11 wayland alsa-lib",
            "lldb",
        ))
    } else if has("zypper") {
        Some((
            "sudo zypper install -y",
            "gcc gcc-c++ make pkg-config",
            "fontconfig-devel libxkbcommon-devel libxkbcommon-x11-devel wayland-devel alsa-devel",
            "lldb",
        ))
    } else {
        None
    }
}

/// Where MSVC's C++ build tools are, if installed (Windows).
fn msvc() -> Option<String> {
    let pf =
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
    let vswhere = PathBuf::from(pf).join(r"Microsoft Visual Studio\Installer\vswhere.exe");
    let out = runs(
        &vswhere.to_string_lossy(),
        &[
            "-latest",
            "-products",
            "*",
            "-requires",
            "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
            "-property",
            "installationPath",
        ],
    )?;
    (!out.is_empty()).then_some(out)
}

/// The crates installed with the IDE (`crates/`), if any.
pub fn bundled_crates() -> Option<PathBuf> {
    tools::bundled("crates").filter(|d| d.join("gui.lock").is_file())
}

/// cargo's home (`CARGO_HOME`, else `~/.cargo`).
pub fn cargo_home() -> Option<PathBuf> {
    std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os(perox_platform::HOME_VAR).map(|h| PathBuf::from(h).join(".cargo"))
        })
}

/// Files under `from` missing under `to` (relative paths).
fn missing(from: &Path, to: &Path) -> Vec<PathBuf> {
    fn walk(base: &Path, dir: &Path, to: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, to, out);
            } else if let Ok(rel) = p.strip_prefix(base)
                && !to.join(rel).exists()
            {
                out.push(rel.to_path_buf());
            }
        }
    }
    let mut out = Vec::new();
    for part in ["cache", "index"] {
        walk(from, &from.join(part), to, &mut out);
    }
    out
}

/// Copies the bundled crates (and their index entries) into cargo's cache, skipping
/// what's there. Returns how many files it copied.
pub fn seed_crates() -> Result<usize, String> {
    let (Some(from), Some(home)) = (bundled_crates(), cargo_home()) else {
        return Ok(0);
    };
    let to = home.join("registry");
    let files = missing(&from, &to);
    for rel in &files {
        let dest = to.join(rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::copy(from.join(rel), &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    }
    Ok(files.len())
}

/// The lockfile pinning the bundled crates, for a new GUI app called `name`.
pub fn gui_lock(name: &str) -> Option<String> {
    let lock = std::fs::read_to_string(bundled_crates()?.join("gui.lock")).ok()?;
    Some(lock.replace("{{NAME}}", name))
}

/// Everything, checked now (a second or so: it runs `cargo --version` and the like).
pub fn checks() -> Vec<Check> {
    let mut out = Vec::new();
    let linux = linux_packages();

    // Rust.
    let cargo = tools::cargo();
    let version = cargo.as_ref().and_then(|c| {
        let mut cmd = perox_platform::command(c);
        cmd.arg("--version").envs(tools::env());
        let o = cmd.output().ok()?;
        o.status
            .success()
            .then(|| first_line(&String::from_utf8_lossy(&o.stdout)))
    });
    let source = if tools::toolchain_dir().is_some() {
        "installed with PeroxIDE"
    } else if cargo
        .as_ref()
        .is_some_and(|c| c.components().any(|p| p.as_os_str() == ".rustup"))
    {
        "from rustup"
    } else {
        "from PATH"
    };
    out.push(Check {
        id: "rust",
        title: "Rust (compiler, cargo, rustfmt, clippy)",
        required: true,
        ok: version.is_some(),
        detail: match &version {
            Some(v) => format!("{v}, {source}"),
            None => format!("Rust {} isn't installed", tools::RUST_VERSION),
        },
        // On Android the toolchain comes inside the app: nothing to install by hand.
        fix: (version.is_none() && !cfg!(target_os = "android")).then(|| {
            Fix::Terminal(if cfg!(windows) {
                format!(
                    "winget install --id Rustlang.Rustup -e; rustup toolchain install {v} --component rust-src rust-analyzer clippy rustfmt",
                    v = tools::RUST_VERSION
                )
            } else {
                format!(
                    "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain {v} --component rust-src rust-analyzer clippy rustfmt",
                    v = tools::RUST_VERSION
                )
            })
        }),
    });
    let ra = tools::rust_analyzer();
    out.push(Check {
        id: "rust-analyzer",
        title: "rust-analyzer (completion, errors as you type)",
        required: false,
        ok: ra.is_some(),
        detail: ra.map_or_else(|| "not found".into(), |p| p.display().to_string()),
        fix: None,
    });

    // The C compiler and linker.
    let (ok, detail, fix) = match perox_platform::OS {
        Os::Android => {
        // Android: clang (cc) and perox-ld with rust-lld, installed with PeroxIDE.
        let dir = tools::toolchain_dir();
        let has = |b: &str| {
            dir.as_ref()
                .is_some_and(|d| d.join("bin").join(b).is_file())
        };
        match (has("cc"), has("perox-ld")) {
            (true, true) => (
                true,
                runs("cc", &["--version"]).map_or_else(
                    || "clang and perox-ld, installed with PeroxIDE".into(),
                    |v| format!("{}, and perox-ld, installed with PeroxIDE", first_line(&v)),
                ),
                None,
            ),
            (cc, ld) => (
                false,
                format!(
                    "PeroxIDE's toolchain is incomplete: {} missing",
                    [
                        (!cc).then_some("the C compiler (cc)"),
                        (!ld).then_some("the linker (perox-ld)"),
                    ]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" and ")
                ),
                None,
            ),
        }
    }
        Os::MacOs => {
        match runs("xcode-select", &["-p"]) {
            Some(p) => (true, format!("Xcode command line tools in {p}"), None),
            None => (
                false,
                "Apple's command line tools (the linker) aren't installed".into(),
                Some(Fix::Open {
                    program: "xcode-select".into(),
                    args: vec!["--install".into()],
                }),
            ),
        }
    }
        Os::Windows => {
        match msvc() {
            Some(p) => (true, format!("MSVC build tools in {p}"), None),
            None => (
                false,
                "Microsoft's C++ build tools (the linker) aren't installed".into(),
                Some(Fix::Terminal(
                    "winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override \"--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended\"".into(),
                )),
            ),
        }
    }
        Os::Linux | Os::Ios | Os::Other => {
        match runs("cc", &["--version"]) {
            Some(v) => (true, first_line(&v), None),
            None => (
                false,
                "no C compiler (cc)".into(),
                linux.map(|(install, c, _, _)| Fix::Terminal(format!("{install} {c}"))),
            ),
        }
    }
    };
    out.push(Check {
        id: "c-toolchain",
        title: "C compiler and linker",
        required: true,
        ok,
        detail,
        fix,
    });

    // Linux: what Slint draws and types with, and what perox-ui plays sound with.
    if cfg!(target_os = "linux") {
        let ok = runs(
            "pkg-config",
            &["--exists", "fontconfig", "xkbcommon", "alsa"],
        )
        .is_some();
        out.push(Check {
            id: "linux-libs",
            title: "Window, font and sound libraries (fontconfig, xkbcommon, Wayland, ALSA)",
            required: true,
            ok,
            detail: if ok {
                "found".into()
            } else {
                "fontconfig, xkbcommon or ALSA development files are missing".into()
            },
            fix: (!ok)
                .then_some(linux)
                .flatten()
                .map(|(install, _, libs, _)| Fix::Terminal(format!("{install} {libs}"))),
        });
    }

    // The debugger.
    let dap = tools::toolchain_dir()
        .map(|d| d.join("bin").join(perox_platform::exe("lldb-dap")))
        .filter(|p| p.is_file())
        .or_else(perox_dap_path);
    out.push(Check {
        id: "debugger",
        title: "Debugger (lldb-dap)",
        required: false,
        ok: dap.is_some(),
        detail: dap
            .as_ref()
            .map_or_else(|| "not found".into(), |p| p.display().to_string()),
        fix: match perox_platform::OS {
            Os::MacOs => Some(Fix::Open {
                program: "xcode-select".into(),
                args: vec!["--install".into()],
            }),
            Os::Windows => Some(Fix::Terminal("winget install --id LLVM.LLVM -e".into())),
            Os::Linux => {
                linux.map(|(install, _, _, lldb)| Fix::Terminal(format!("{install} {lldb}")))
            }
            // It comes with PeroxIDE there: nothing to install.
            Os::Android | Os::Ios | Os::Other => None,
        }
        .filter(|_| dap.is_none()),
    });

    // The crates new apps use, installed with the IDE.
    if let (Some(from), Some(home)) = (bundled_crates(), cargo_home()) {
        let left = missing(&from, &home.join("registry")).len();
        out.push(Check {
            id: "crates",
            title: "Crates for new apps (Slint and the rest), for building offline",
            required: false,
            ok: left == 0,
            detail: if left == 0 {
                "in cargo's cache".into()
            } else {
                format!("{left} files to copy from PeroxIDE into cargo's cache")
            },
            fix: (left > 0).then_some(Fix::SeedCrates),
        });
    }
    out
}

/// lldb-dap where the system has one (Xcode's, LLVM's), without the IDE's settings.
fn perox_dap_path() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        return runs("xcrun", &["-f", "lldb-dap"])
            .map(PathBuf::from)
            .filter(|p| p.is_file());
    }
    let name = &perox_platform::exe("lldb-dap");
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if cfg!(windows) {
        dirs.push(PathBuf::from(r"C:\Program Files\LLVM\bin"));
    }
    dirs.into_iter().map(|d| d.join(name)).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_name_what_they_need() {
        let c = checks();
        assert!(c.iter().any(|c| c.id == "rust" && c.required));
        assert!(c.iter().any(|c| c.id == "c-toolchain" && c.required));
        // A missing thing comes with a way to get it, or says why not.
        for x in &c {
            if !x.ok {
                assert!(!x.detail.is_empty(), "{x:?}");
            }
        }
    }

    #[test]
    fn copies_only_whats_missing() {
        let base = std::env::temp_dir().join(format!("perox-seed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (from, to) = (base.join("from"), base.join("to"));
        std::fs::create_dir_all(from.join("cache/idx")).unwrap();
        std::fs::create_dir_all(from.join("index/idx/.cache/3/a")).unwrap();
        std::fs::create_dir_all(to.join("cache/idx")).unwrap();
        std::fs::write(from.join("cache/idx/a-1.crate"), "a").unwrap();
        std::fs::write(from.join("cache/idx/b-1.crate"), "b").unwrap();
        std::fs::write(from.join("index/idx/.cache/3/a/abc"), "i").unwrap();
        std::fs::write(to.join("cache/idx/a-1.crate"), "a").unwrap();
        let mut m = missing(&from, &to);
        m.sort();
        assert_eq!(
            m,
            [
                PathBuf::from("cache/idx/b-1.crate"),
                PathBuf::from("index/idx/.cache/3/a/abc")
            ]
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// Target features to build with on this CPU, from `/proc/cpuinfo` (Android): rustc's
/// baseline for aarch64 Android is plain ARMv8-A, so crates whose inline assembly uses
/// half-precision NEON (gemm, under candle and other ML crates) don't assemble without
/// `+fp16`. Only what the CPU reports is turned on, so the programs run here.
pub fn cpu_rustflags(cpuinfo: &str) -> Option<String> {
    let features: Vec<&str> = cpuinfo
        .lines()
        .find(|l| l.starts_with("Features"))?
        .split_once(':')?
        .1
        .split_whitespace()
        .collect();
    let has = |f: &str| features.contains(&f);
    (has("fphp") && has("asimdhp")).then(|| "-C target-feature=+fp16".to_owned())
}

#[cfg(test)]
mod cpu_tests {
    #[test]
    fn fp16_only_where_the_cpu_has_it() {
        let modern = "processor\t: 0\nFeatures\t: fp asimd evtstrm aes fphp asimdhp cpuid\n";
        assert_eq!(
            super::cpu_rustflags(modern).as_deref(),
            Some("-C target-feature=+fp16")
        );
        let a53 = "processor\t: 0\nFeatures\t: fp asimd evtstrm aes pmull sha1 sha2 crc32 cpuid\n";
        assert_eq!(super::cpu_rustflags(a53), None);
        assert_eq!(super::cpu_rustflags(""), None);
    }
}
