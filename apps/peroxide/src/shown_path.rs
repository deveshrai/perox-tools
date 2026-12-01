//! How a file's path is shown in lists (Problems, References, the call stack,
//! breakpoints): short, and without the user's home folder.
//!
//! - In the project: relative to it (`src/main.rs`).
//! - In Rust's own library (a note or a frame in std): from the crate
//!   (`std/src/macros.rs`), not `~/.rustup/toolchains/<toolchain>/lib/rustlib/src/rust/library/…`.
//! - In a downloaded crate: from the crate's folder (`serde-1.0.228/src/de.rs`), not
//!   `~/.cargo/registry/src/<index>/…`.
//! - Anywhere else in the home folder: `~/…`.

use std::path::{Component, Path};

pub fn shown(path: &Path, root: Option<&Path>) -> String {
    if let Some(rel) = root.and_then(|r| path.strip_prefix(r).ok()) {
        return rel.display().to_string();
    }
    let parts: Vec<&str> = path
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect();
    // …/lib/rustlib/src/rust/library/std/src/macros.rs → std/src/macros.rs
    if let Some(i) = parts.windows(2).position(|w| w == ["rust", "library"]) {
        return parts[i + 2..].join("/");
    }
    // …/registry/src/<index>/serde-1.0.228/src/de.rs → serde-1.0.228/src/de.rs
    if let Some(i) = parts.windows(2).position(|w| w == ["registry", "src"])
        && parts.len() > i + 3
    {
        return parts[i + 3..].join("/");
    }
    // …/git/checkouts/<repo>/<rev>/src/x.rs → <repo>/src/x.rs
    if let Some(i) = parts.windows(2).position(|w| w == ["git", "checkouts"])
        && parts.len() > i + 3
    {
        return std::iter::once(parts[i + 2])
            .chain(parts[i + 4..].iter().copied())
            .collect::<Vec<_>>()
            .join("/");
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
        && let Ok(rel) = path.strip_prefix(&home)
    {
        return format!("~/{}", rel.display());
    }
    path.display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_short_and_name_no_one() {
        let root = Path::new("/work/rooms");
        assert_eq!(
            shown(Path::new("/work/rooms/src/main.rs"), Some(root)),
            "src/main.rs"
        );
        assert_eq!(
            shown(
                Path::new(
                    "/Users/someone/.rustup/toolchains/1.100.0-aarch64-apple-darwin/lib/rustlib/src/rust/library/std/src/macros.rs"
                ),
                Some(root)
            ),
            "std/src/macros.rs"
        );
        assert_eq!(
            shown(
                Path::new(
                    "/Users/someone/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/serde-1.0.228/src/de.rs"
                ),
                Some(root)
            ),
            "serde-1.0.228/src/de.rs"
        );
        assert_eq!(
            shown(
                Path::new(
                    "/Users/someone/.cargo/git/checkouts/slint-1a2b/3c4d5e6/internal/core/lib.rs"
                ),
                None
            ),
            "slint-1a2b/internal/core/lib.rs"
        );
        assert_eq!(
            shown(Path::new("/opt/elsewhere/x.rs"), None),
            "/opt/elsewhere/x.rs"
        );
        if let Some(home) = std::env::var_os("HOME") {
            let p = Path::new(&home).join("notes/x.rs");
            assert_eq!(shown(&p, None), "~/notes/x.rs");
        }
    }
}
