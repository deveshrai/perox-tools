//! The IDE's full version, `0.8.5p`: the workspace's version and the build letter
//! (`[workspace.metadata.peroxide] build` in the workspace Cargo.toml), as PEROX_VERSION.
//! Shown in the title bar and About, and given by `app.info`, so a window says which
//! build it is.
fn main() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    println!("cargo:rerun-if-changed={}", manifest.display());
    let text = std::fs::read_to_string(&manifest).unwrap_or_default();
    let mut section = "";
    let mut letter = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = line;
        } else if section == "[workspace.metadata.peroxide]"
            && let Some(v) = line.strip_prefix("build")
        {
            letter = v
                .trim_start()
                .trim_start_matches('=')
                .trim()
                .trim_matches('"')
                .to_owned();
        }
    }
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    println!("cargo:rustc-env=PEROX_VERSION={version}{letter}");
}
