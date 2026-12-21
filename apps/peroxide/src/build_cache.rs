//! Tidying the apps' shared build folder ([`perox_build::cache`]) after each build and
//! when the IDE starts, on its own thread. On Android, PeroxIDE with its toolchain and
//! caches also stays within [`perox_build::cache::ANDROID_LIMIT`]: the least recently
//! used builds go first, then the oldest built APKs.
use perox_build::cache::{self, Trimmed};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static BUSY: AtomicBool = AtomicBool::new(false);

/// Tidies on another thread, unless that's already happening.
pub fn tidy_in_background() {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("build-cache".into())
        .spawn(|| {
            let _ = tidy();
            BUSY.store(false, Ordering::SeqCst);
        });
}

/// Waits (a little) for a tidy going on to finish: a build started meanwhile would write
/// into folders it may be removing.
pub fn wait_idle() {
    for _ in 0..300 {
        if !BUSY.load(Ordering::SeqCst) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// What the IDE and its caches take now, and the limit (Android), in bytes.
pub fn usage() -> (u64, Option<u64>) {
    let root = cache::root().map(|r| cache::size(&r)).unwrap_or(0);
    if cfg!(target_os = "android") {
        let extra: u64 = apks().iter().map(|p| cache::size(p)).sum();
        (fixed() + root + extra, Some(cache::ANDROID_LIMIT))
    } else {
        (root, None)
    }
}

/// Tidies now (on the calling thread).
pub fn tidy() -> Trimmed {
    let Some(root) = cache::root() else {
        return Trimmed::default();
    };
    let mut t = cache::prune_stale(&root);
    if cfg!(target_os = "android") {
        let budget = cache::ANDROID_LIMIT.saturating_sub(fixed());
        let more = cache::trim_to(&root, budget, &apks());
        t.folders += more.folders;
        t.bytes += more.bytes;
    }
    t
}

fn home() -> Option<PathBuf> {
    std::env::var_os(perox_platform::HOME_VAR).map(PathBuf::from)
}

/// What PeroxIDE itself takes on Android: its APK and what it unpacks from it (the
/// toolchain, the SDK, the crates and their sources).
fn fixed() -> u64 {
    let Some(home) = home() else {
        return 0;
    };
    let unpacked: u64 = ["toolchain", "sdk", "crates", "samples", ".cargo/registry"]
        .iter()
        .map(|d| cache::size(&home.join(d)))
        .sum();
    unpacked + own_apk().map(|p| cache::size(&p)).unwrap_or(0)
}

/// The installed APK (Android maps it into the process).
fn own_apk() -> Option<PathBuf> {
    let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
    maps.lines()
        .filter_map(|l| l.split_whitespace().last())
        .find(|p| p.ends_with("/base.apk"))
        .map(PathBuf::from)
}

/// The apps built for installing (`~/apks`): each can be built again.
fn apks() -> Vec<PathBuf> {
    let Some(home) = home() else {
        return Vec::new();
    };
    std::fs::read_dir(home.join("apks"))
        .map(|r| r.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}
