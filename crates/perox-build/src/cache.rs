//! Keeping the apps' shared build folder (`$CARGO_HOME/build/peroxide-apps`, and the
//! analyzer's beside it) from growing without end.
//!
//! cargo gives every build of a package its own folder (`<profile>/build/<pkg>/<hash>`),
//! and a new one whenever anything about the build changes (an SDK update, other
//! features, another compiler), and never removes the old ones. Nor its incremental
//! data (`<profile>/incremental/<crate>-<hash>`). After many updates that's tens of
//! gigabytes of builds nothing uses.
//!
//! [`prune_stale`] keeps each package's few newest folders and each crate's newest
//! incremental data. [`trim_to`] then removes the least recently used builds, oldest
//! first, until the folder fits a size (on Android, where PeroxIDE and its caches stay
//! within 8 GB). Both hold cargo's own lock on each profile while they work, so a build
//! never loses files under it: a build started meanwhile waits, and a profile that's
//! building is left alone.
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// How many folders of one package's builds stay (a package has several live ones: its
/// build script, the script's run, the library, the host's copy when cross-building).
pub const KEEP_UNITS: usize = 4;
/// How many incremental folders of one crate stay (an app's library and program share a
/// crate name).
pub const KEEP_INCREMENTAL: usize = 2;

/// On Android, the most PeroxIDE, its toolchain and its caches take, together.
pub const ANDROID_LIMIT: u64 = 8 << 30;

/// How many crates cargo may compile at once with `total_kb` of RAM and `cores` on
/// Android, which stops an app whose memory (with the programs it starts) passes about
/// half the RAM: that half, less 1.5 GB for the IDE and rust-analyzer, at 1.25 GB per
/// compiler (a big crate takes over a GB). At least 1, at most one per core.
pub fn jobs_for_memory(total_kb: u64, cores: usize) -> usize {
    const GB: u64 = 1 << 20; // in kB
    let budget = (total_kb / 2).saturating_sub(GB * 3 / 2);
    let jobs = usize::try_from(budget / (GB * 5 / 4)).unwrap_or(1);
    jobs.clamp(1, cores.max(1))
}

/// The shared build folder (`$CARGO_HOME/build`), holding `peroxide-apps` and
/// `peroxide-apps-analyzer`.
pub fn root() -> Option<PathBuf> {
    crate::setup::cargo_home().map(|h| h.join("build"))
}

/// What a tidy-up removed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Trimmed {
    pub folders: usize,
    pub bytes: u64,
}

impl Trimmed {
    fn add(&mut self, other: Trimmed) {
        self.folders += other.folders;
        self.bytes += other.bytes;
    }
}

/// A build that can go: a unit's folder or a crate's incremental data.
#[derive(Debug)]
struct Unit {
    path: PathBuf,
    used: SystemTime,
}

/// A profile folder (`debug`, `release`, `<target>/debug`, …) with cargo's lock on it,
/// held until dropped.
struct Profile {
    dir: PathBuf,
    _lock: File,
}

/// The profiles under `root` that aren't building now, locked.
fn profiles(root: &Path) -> Vec<Profile> {
    let mut found = Vec::new();
    // root/<peroxide-apps…>/<profile> and root/<peroxide-apps…>/<target>/<profile>.
    let mut look = |dir: &Path| {
        if dir.join("build").is_dir() || dir.join("incremental").is_dir() {
            let lock = File::options()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join(".cargo-lock"));
            if let Ok(lock) = lock
                && lock.try_lock().is_ok()
            {
                found.push(Profile {
                    dir: dir.to_owned(),
                    _lock: lock,
                });
            }
        }
    };
    for a in children(root) {
        for b in children(&a) {
            look(&b);
            for c in children(&b) {
                look(&c);
            }
        }
    }
    found
}

fn children(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .map(|e| e.path())
                .collect()
        })
        .unwrap_or_default()
}

/// When a build folder was last written: the newest of it and what's in it, two levels
/// down (cargo rewrites a unit's files, not always the folder).
fn last_used(dir: &Path) -> SystemTime {
    let time = |p: &Path| {
        fs::metadata(p)
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH)
    };
    let mut newest = time(dir);
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        newest = newest.max(time(&e.path()));
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            for f in fs::read_dir(e.path()).into_iter().flatten().flatten() {
                newest = newest.max(time(&f.path()));
            }
        }
    }
    newest
}

/// The size of everything under `p`, in bytes (links not followed).
pub fn size(p: &Path) -> u64 {
    let Ok(m) = fs::symlink_metadata(p) else {
        return 0;
    };
    if !m.is_dir() {
        return m.len();
    }
    fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| size(&e.path()))
        .sum()
}

fn remove(p: &Path) -> Trimmed {
    let bytes = size(p);
    match fs::remove_dir_all(p) {
        Ok(()) => Trimmed { folders: 1, bytes },
        Err(_) => Trimmed::default(),
    }
}

/// Every unit in a profile, by package (or crate) name.
fn groups(profile: &Path) -> Vec<(bool, Vec<Unit>)> {
    let mut out = Vec::new();
    for pkg in children(&profile.join("build")) {
        let units = children(&pkg)
            .into_iter()
            .map(|path| Unit {
                used: last_used(&path),
                path,
            })
            .collect();
        out.push((false, units));
    }
    let mut by_crate: std::collections::BTreeMap<String, Vec<Unit>> = Default::default();
    for path in children(&profile.join("incremental")) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let krate = name.rsplit_once('-').map_or(&*name, |(k, _)| k).to_owned();
        by_crate.entry(krate).or_default().push(Unit {
            used: last_used(&path),
            path,
        });
    }
    out.extend(by_crate.into_values().map(|u| (true, u)));
    out
}

/// How long a build folder is left alone after it was last written: cargo locks the
/// project's own `target` folder, not the shared one, so a build going on can't be
/// seen there, except by its folders being written.
pub const MIN_AGE: std::time::Duration = std::time::Duration::from_secs(600);

/// Removes each package's builds beyond its [`KEEP_UNITS`] newest, and each crate's
/// incremental data beyond its [`KEEP_INCREMENTAL`] newest, that haven't been written in
/// [`MIN_AGE`].
pub fn prune_stale(root: &Path) -> Trimmed {
    let mut t = Trimmed::default();
    let now = SystemTime::now();
    let idle = |u: &Unit| now.duration_since(u.used).is_ok_and(|d| d >= MIN_AGE);
    for p in profiles(root) {
        for (incremental, mut units) in groups(&p.dir) {
            let keep = if incremental {
                KEEP_INCREMENTAL
            } else {
                KEEP_UNITS
            };
            units.sort_by_key(|a| std::cmp::Reverse(a.used));
            for u in units.iter().skip(keep).filter(|u| idle(u)) {
                t.add(remove(&u.path));
            }
        }
    }
    t
}

/// Removes the least recently used builds under `root`, and then the oldest of `extra`
/// (other folders or files that can go, like built APKs), until `root` and `extra`
/// together take at most `budget` bytes.
pub fn trim_to(root: &Path, budget: u64, extra: &[PathBuf]) -> Trimmed {
    let mut t = Trimmed::default();
    let profiles = profiles(root);
    let mut total = size(root) + extra.iter().map(|p| size(p)).sum::<u64>();
    if total <= budget {
        return t;
    }
    let mut units: Vec<Unit> = profiles
        .iter()
        .flat_map(|p| groups(&p.dir))
        .flat_map(|(_, u)| u)
        .collect();
    units.extend(extra.iter().map(|p| Unit {
        used: last_used(p),
        path: p.clone(),
    }));
    units.sort_by_key(|a| a.used);
    for u in units {
        if total <= budget {
            break;
        }
        let r = if u.path.is_dir() {
            remove(&u.path)
        } else {
            let bytes = size(&u.path);
            match fs::remove_file(&u.path) {
                Ok(()) => Trimmed { folders: 1, bytes },
                Err(_) => Trimmed::default(),
            }
        };
        total = total.saturating_sub(r.bytes);
        t.add(r);
    }
    drop(profiles);
    t
}

#[cfg(test)]
mod tests {

    #[test]
    fn jobs_fit_the_memory() {
        // A Pixel 9 (12 GB, 8 cores): 3. Small phones: 1. Plenty: one per core.
        assert_eq!(jobs_for_memory(11_848_804, 8), 3);
        assert_eq!(jobs_for_memory(4 << 20, 8), 1);
        assert_eq!(jobs_for_memory(64 << 20, 8), 8);
    }

    use super::*;
    use std::time::Duration;

    fn unit(dir: &Path, bytes: usize, age_secs: u64) {
        fs::create_dir_all(dir).unwrap();
        let f = dir.join("out.rlib");
        fs::write(&f, vec![0u8; bytes]).unwrap();
        let t = SystemTime::now() - Duration::from_secs(age_secs);
        for p in [&f, dir] {
            open_for_times(p).unwrap().set_modified(t).unwrap();
        }
    }

    /// A file or folder opened so its times can be set (Windows opens a folder only with
    /// FILE_FLAG_BACKUP_SEMANTICS).
    fn open_for_times(p: &Path) -> std::io::Result<File> {
        let mut o = File::options();
        o.write(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            o.custom_flags(0x0200_0000);
        }
        o.open(p).or_else(|_| File::open(p))
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("perox-cache-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn stale_builds_go_newest_stay() {
        let root = temp("stale");
        let build = root.join("peroxide-apps/debug/build/app");
        for (i, age) in [610, 620, 630, 640, 650, 660].into_iter().enumerate() {
            unit(&build.join(format!("h{i}")), 100, age);
        }
        let inc = root.join("peroxide-apps/debug/incremental");
        for (i, age) in [605, 615, 625].into_iter().enumerate() {
            unit(&inc.join(format!("my_app-{i}abc")), 50, age);
        }
        let t = prune_stale(&root);
        assert_eq!(t.folders, 3, "{t:?}");
        assert_eq!(t.bytes, 250);
        for i in 0..4 {
            assert!(
                build.join(format!("h{i}")).exists(),
                "h{i} is among the newest"
            );
        }
        assert!(!build.join("h4").exists() && !build.join("h5").exists());
        assert!(inc.join("my_app-0abc").exists() && !inc.join("my_app-2abc").exists());
        let _ = fs::remove_dir_all(&root);
    }

    /// A build going on writes into its folders: however many newer ones there are,
    /// they stay until they've been left alone a while (the Windows Run failure: the tidy
    /// after Test removed what the Run's build was writing).
    #[test]
    fn folders_written_lately_stay() {
        let root = temp("recent");
        let build = root.join("peroxide-apps/debug/build/app");
        for (i, age) in [10, 20, 30, 40, 50, 60, 700].into_iter().enumerate() {
            unit(&build.join(format!("h{i}")), 100, age);
        }
        let t = prune_stale(&root);
        assert_eq!(t.folders, 1, "only the one left alone long enough: {t:?}");
        assert!(build.join("h4").exists() && build.join("h5").exists());
        assert!(!build.join("h6").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn trimming_takes_the_oldest_first_until_it_fits() {
        let root = temp("trim");
        let build = root.join("peroxide-apps/aarch64-linux-android/debug/build");
        unit(&build.join("a/old"), 1000, 300);
        unit(&build.join("b/mid"), 1000, 200);
        unit(&build.join("c/new"), 1000, 100);
        let apks = temp("trim-apks");
        unit(&apks, 500, 250);
        let t = trim_to(&root, 2200, std::slice::from_ref(&apks));
        assert!(!build.join("a/old").exists());
        assert!(!apks.exists(), "older than b and c");
        assert!(build.join("b/mid").exists() && build.join("c/new").exists());
        assert_eq!(t.folders, 2, "{t:?}");
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&apks);
    }

    #[test]
    fn a_profile_that_is_building_is_left_alone() {
        let root = temp("locked");
        let profile = root.join("peroxide-apps/debug");
        for (i, age) in [610, 620, 630, 640, 650, 660].into_iter().enumerate() {
            unit(&profile.join(format!("build/app/h{i}")), 10, age);
        }
        let held = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(profile.join(".cargo-lock"))
            .unwrap();
        held.lock().unwrap();
        assert_eq!(prune_stale(&root), Trimmed::default());
        drop(held);
        // A process another test starts at this moment inherits the lock's handle until
        // it execs, so the lock can stay held for an instant: try for a while.
        let mut folders = 0;
        for _ in 0..100 {
            folders += prune_stale(&root).folders;
            if folders >= 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(folders, 2);
        let _ = fs::remove_dir_all(&root);
    }
}
