//! The resources sample.

use std::path::PathBuf;

// ANCHOR: find
/// Where a resource shipped with the app is (`[package.metadata.peroxide.resources]`):
/// beside the program (Windows, zip), in Contents/Resources (macOS) or in
/// /usr/lib/<package> (Linux). While developing, the crate's own folder.
pub fn resource(name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let package = env!("CARGO_PKG_NAME");
    [
        dir.join(name),
        dir.join("../Resources").join(name),
        dir.join("../lib").join(package).join(name),
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("data")
            .join(name),
    ]
    .into_iter()
    .find(|p| p.exists())
}
// ANCHOR_END: find
