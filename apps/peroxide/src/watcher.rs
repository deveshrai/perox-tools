//! Watches the project folder: files changed by other programs reload in their editors,
//! and the Explorer refreshes when files are added or removed.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use notify::{EventKind, RecursiveMode, Watcher as _};

pub struct Watcher {
    watcher: Arc<Mutex<notify::RecommendedWatcher>>,
    /// The project's top-level folders being watched (all but `target` and `.git`).
    watched: Arc<Mutex<BTreeSet<PathBuf>>>,
    root: PathBuf,
    rx: Receiver<notify::Result<notify::Event>>,
    changed: BTreeSet<PathBuf>,
    structure_changed: bool,
    /// Wait for a quiet moment before acting (editors and git write in bursts).
    quiet_since: Option<Instant>,
    ctx: egui::Context,
}

impl std::fmt::Debug for Watcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Watcher").finish_non_exhaustive()
    }
}

/// What changed since the last call to [`Watcher::poll`].
#[derive(Debug, Default)]
pub struct Changes {
    /// Files whose contents changed.
    pub files: BTreeSet<PathBuf>,
    /// Files or folders were added, removed or renamed.
    pub structure: bool,
}

const SETTLE: Duration = Duration::from_millis(250);

fn ignored(path: &Path, root: &Path) -> bool {
    // A save's own temporary file (crate::atomic): there for an instant, never a change.
    if path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(crate::atomic::is_temp)
    {
        return true;
    }
    path.strip_prefix(root).ok().is_some_and(|rel| {
        rel.components()
            .next()
            .is_some_and(|c| c.as_os_str() == "target" || c.as_os_str() == ".git")
    })
}

impl Watcher {
    pub fn new(root: &Path, ctx: egui::Context) -> Option<Self> {
        let (tx, rx) = mpsc::channel();
        let root_owned = root.to_owned();
        let wake = ctx.clone();
        let mut watcher = notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
            let relevant = ev
                .as_ref()
                .map_or(true, |e| e.paths.iter().any(|p| !ignored(p, &root_owned)));
            if relevant {
                let _ = tx.send(ev);
                wake.request_repaint();
            }
        })
        .ok()?;
        // The project folder itself; its folders (each a walk of all it holds) on another
        // thread: on a phone's shared storage that walk takes seconds, and Android closes
        // an app that doesn't answer for 5.
        watcher.watch(root, RecursiveMode::NonRecursive).ok()?;
        let w = Self {
            watcher: Arc::new(Mutex::new(watcher)),
            watched: Arc::default(),
            root: root.to_owned(),
            rx,
            changed: BTreeSet::new(),
            structure_changed: false,
            quiet_since: None,
            ctx,
        };
        w.watch_new_folders();
        Some(w)
    }

    /// Watches the project's top-level folders not watched yet (all of each), on another
    /// thread. `target` (builds) and `.git` aren't: their changes are never wanted, and
    /// a build's `target` holds tens of thousands of folders.
    fn watch_new_folders(&self) {
        let (watcher, watched, root) = (
            Arc::clone(&self.watcher),
            Arc::clone(&self.watched),
            self.root.clone(),
        );
        let _ = std::thread::Builder::new()
            .name("watch-folders".into())
            .spawn(move || {
                let dirs = std::fs::read_dir(&root)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                    .map(|e| e.path())
                    .filter(|p| !ignored(&p.join("x"), &root));
                for dir in dirs {
                    let new = watched
                        .lock()
                        .map(|mut w| w.insert(dir.clone()))
                        .unwrap_or(false);
                    if new && let Ok(mut w) = watcher.lock() {
                        let _ = w.watch(&dir, RecursiveMode::Recursive);
                    }
                }
            });
    }

    /// Collects events; returns them once things have been quiet for a moment.
    pub fn poll(&mut self, root: &Path) -> Option<Changes> {
        for ev in self.rx.try_iter().flatten() {
            // Reading a file is no change (Linux and Android report it).
            if matches!(ev.kind, EventKind::Access(_)) {
                continue;
            }
            self.quiet_since = Some(Instant::now());
            match ev.kind {
                EventKind::Create(_) | EventKind::Remove(_) => self.structure_changed = true,
                EventKind::Modify(notify::event::ModifyKind::Name(_)) => {
                    self.structure_changed = true
                }
                _ => {}
            }
            for p in ev.paths {
                if !ignored(&p, root) {
                    self.changed.insert(p);
                }
            }
        }
        let since = self.quiet_since?;
        if since.elapsed() < SETTLE {
            // Come back when it's been quiet long enough, even if nothing else happens.
            self.ctx.request_repaint_after(SETTLE - since.elapsed());
            return None;
        }
        self.quiet_since = None;
        if self.structure_changed {
            // A folder made at the top (a new crate, `docs`): watch it too.
            self.watch_new_folders();
        }
        Some(Changes {
            files: std::mem::take(&mut self.changed),
            structure: std::mem::take(&mut self.structure_changed),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sees_a_file_written_by_another_program() {
        let dir = std::env::temp_dir().join(format!("perox-watch-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let file = dir.join("src/a.rs");
        std::fs::write(&file, "one").unwrap();
        let root = perox_build::canonical(&dir);
        let mut w = Watcher::new(&root, egui::Context::default()).expect("watcher");
        std::thread::sleep(Duration::from_millis(300));
        std::fs::write(root.join("src/a.rs"), "two").unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut seen = None;
        while Instant::now() < deadline && seen.is_none() {
            std::thread::sleep(Duration::from_millis(100));
            seen = w.poll(&root);
        }
        let _ = std::fs::remove_dir_all(&dir);
        let changes = seen.expect("an event within 5 s");
        assert!(
            changes.files.contains(&root.join("src/a.rs")),
            "{:?}",
            changes.files
        );
    }

    /// A folder made at the top after the project opened is watched too.
    #[test]
    fn sees_a_file_in_a_new_folder() {
        let dir = std::env::temp_dir().join(format!("perox-watch-new-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let root = perox_build::canonical(&dir);
        let mut w = Watcher::new(&root, egui::Context::default()).expect("watcher");
        std::thread::sleep(Duration::from_millis(300));
        std::fs::create_dir_all(root.join("docs")).unwrap();
        let mut poll = |what: &str| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(100));
                if let Some(c) = w.poll(&root) {
                    return c;
                }
            }
            panic!("no event for {what} within 5 s");
        };
        assert!(poll("the new folder").structure);
        std::thread::sleep(Duration::from_millis(300));
        std::fs::write(root.join("docs/a.md"), "one").unwrap();
        let changes = poll("a file in it");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            changes.files.contains(&root.join("docs/a.md")),
            "{:?}",
            changes.files
        );
    }

    #[test]
    fn ignores_build_output_and_git() {
        let root = Path::new("/p");
        assert!(ignored(Path::new("/p/target/debug/x"), root));
        assert!(ignored(Path::new("/p/.git/index"), root));
        assert!(!ignored(Path::new("/p/src/target.rs"), root));
    }
}
