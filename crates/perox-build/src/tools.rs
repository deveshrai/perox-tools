//! Finding the toolchain's programs. Order: `PEROXIDE_TOOLCHAIN/bin`, the Toolchain Set
//! installed with the IDE (see [`bundled`]), rustup's pinned toolchain, then `PATH`.

use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

/// The Rust version of the Toolchain Set (toolchain-set/set.toml).
pub const RUST_VERSION: &str = "1.100.0";

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    }
}

/// A folder installed with the IDE: in `PEROXIDE_BUNDLE` (Android), beside its executable, in a macOS bundle's
/// `Contents/Resources`, or in `/usr/lib/peroxide` (Linux packages, the AppImage).
pub fn bundled(name: &str) -> Option<PathBuf> {
    // Android: the bundle is unpacked into the app's storage (PEROXIDE_BUNDLE).
    if let Some(b) = std::env::var_os("PEROXIDE_BUNDLE").map(PathBuf::from)
        && b.join(name).is_dir()
    {
        return Some(b.join(name));
    }
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    [
        exe_dir.join(name),
        exe_dir.join("../Resources").join(name),
        exe_dir.join("../lib/peroxide").join(name),
    ]
    .into_iter()
    .find(|d| d.is_dir())
    .map(|d| crate::canonical(&d))
}

/// The toolchain's folder (with `bin/cargo` in it), if one was set or installed with
/// the IDE.
pub fn toolchain_dir() -> Option<PathBuf> {
    // Found once and kept; not found is looked for again (on Android the toolchain is
    // unpacked while the IDE is already running).
    static P: OnceLock<PathBuf> = OnceLock::new();
    if let Some(p) = P.get() {
        return Some(p.clone());
    }
    let found = find_toolchain();
    if let Some(p) = &found {
        let _ = P.set(p.clone());
    }
    found
}

fn find_toolchain() -> Option<PathBuf> {
    let has_cargo = |d: &std::path::Path| d.join("bin").join(exe("cargo")).is_file();
    std::env::var_os("PEROXIDE_TOOLCHAIN")
        .map(PathBuf::from)
        .filter(|d| has_cargo(d))
        .or_else(|| {
            let d = bundled("toolchain").filter(|d| has_cargo(d))?;
            // Downloaded apps carry the quarantine flag onto every file in them, and
            // macOS may refuse to run a flagged program the IDE starts (cargo, rustc).
            // The person has already chosen to open the app; its own tools follow.
            if cfg!(target_os = "macos") {
                let _ = Command::new("xattr")
                    .args(["-dr", "com.apple.quarantine"])
                    .arg(&d)
                    .output();
            }
            Some(d)
        })
}

fn locate(name: &str) -> Option<PathBuf> {
    if let Some(dir) = toolchain_dir() {
        let p = dir.join("bin").join(exe(name));
        if p.exists() {
            return Some(p);
        }
    }
    if let Ok(out) = Command::new("rustup")
        .args(["which", "--toolchain", RUST_VERSION, name])
        .output()
        && out.status.success()
    {
        let p = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
        if p.exists() {
            return Some(p);
        }
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(exe(name)))
        .find(|p| p.exists())
}

/// `cargo`, cached.
pub fn cargo() -> Option<PathBuf> {
    static P: OnceLock<PathBuf> = OnceLock::new();
    found_once(&P, "cargo")
}

/// `rust-analyzer`, cached.
pub fn rust_analyzer() -> Option<PathBuf> {
    static P: OnceLock<PathBuf> = OnceLock::new();
    found_once(&P, "rust-analyzer")
}

/// Kept once found; looked for again while it isn't.
fn found_once(cell: &OnceLock<PathBuf>, name: &str) -> Option<PathBuf> {
    if let Some(p) = cell.get() {
        return Some(p.clone());
    }
    let p = locate(name)?;
    let _ = cell.set(p.clone());
    Some(p)
}

/// Environment for every tool the IDE starts (cargo, rust-analyzer, and through them
/// rustc and rustfmt), so they all use the pinned toolchain, never whatever the user's
/// rustup default happens to be.
pub fn env() -> Vec<(String, String)> {
    if let Some(dir) = toolchain_dir() {
        let bin = dir.join("bin");
        let mut paths = vec![bin.clone()];
        if let Some(old) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&old));
        }
        let path = std::env::join_paths(paths)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        // rustc and rustdoc by path too: a rustup proxy further along PATH mustn't pick
        // another version.
        let tool = |n: &str| bin.join(exe(n)).to_string_lossy().into_owned();
        return vec![
            ("PATH".into(), path),
            ("RUSTC".into(), tool("rustc")),
            ("RUSTDOC".into(), tool("rustdoc")),
        ];
    }
    if cargo().is_some_and(|c| c.components().any(|p| p.as_os_str() == ".rustup")) {
        return vec![("RUSTUP_TOOLCHAIN".into(), RUST_VERSION.into())];
    }
    Vec::new()
}

/// The folder holding the runtime crates new apps depend on (`perox-ui`,
/// `perox-slint`). Order: `PEROXIDE_SDK`; the `sdk` folder installed with the IDE (see
/// [`bundled`]); this source tree's `crates/` (development builds).
pub fn sdk_dir() -> Option<PathBuf> {
    let has_runtime = |d: &std::path::Path| d.join("perox-ui").join("Cargo.toml").exists();
    if let Some(d) = std::env::var_os("PEROXIDE_SDK").map(PathBuf::from)
        && has_runtime(&d)
    {
        return Some(d);
    }
    if let Some(d) = bundled("sdk").filter(|d| has_runtime(d)) {
        return Some(d);
    }
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    has_runtime(&dev).then(|| crate::canonical(&dev))
}

#[cfg(test)]
mod tests {
    #[test]
    fn pins_the_toolchain_under_rustup() {
        // On a developer machine cargo comes from ~/.rustup; the env must pin the version.
        if let Some(c) = super::cargo()
            && c.components().any(|p| p.as_os_str() == ".rustup")
        {
            assert!(
                super::env().contains(&("RUSTUP_TOOLCHAIN".into(), super::RUST_VERSION.into()))
            );
        }
    }
}
