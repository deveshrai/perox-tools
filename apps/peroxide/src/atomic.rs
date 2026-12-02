//! Saving a file without ever leaving it half-written.
//!
//! `std::fs::write` truncates the file and then writes it: a crash, a power cut or a full
//! disk in between leaves it empty or cut short, and the work in it is gone. Here the new
//! text goes to a temporary file beside it, is flushed to the disk, and then replaces the
//! file in one step (a rename, which the OS does whole or not at all). If anything fails
//! before that, the file on disk is still the old one, untouched.
//!
//! The file keeps its permissions; saving through a symbolic link saves the file it
//! points to (the link stays a link).

use std::io::Write;
use std::path::{Path, PathBuf};

/// Writes `bytes` to `path` all at once (see the module's notes).
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_with(path, bytes, None)
}

/// As [`write`], and on Unix the file is readable by its owner only (settings hold the
/// MCP token).
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_with(path, bytes, Some(0o600))
}

fn write_with(path: &Path, bytes: &[u8], mode: Option<u32>) -> std::io::Result<()> {
    // Through a link, to the file it points to.
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let dir = target
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    // A read-only file stays read-only: a rename would replace it regardless, where
    // writing into it would have been refused.
    if std::fs::metadata(&target).is_ok_and(|m| m.permissions().readonly()) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "the file is read-only",
        ));
    }
    let temp = temp_name(dir, &name);
    let result = (|| {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        // A private file is private from the start: the token is never briefly readable.
        #[cfg(unix)]
        if let Some(mode) = mode {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(mode);
        }
        let mut f = options.open(&temp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        // The old file's permissions (an executable script stays executable).
        if mode.is_none()
            && let Ok(meta) = std::fs::metadata(&target)
        {
            std::fs::set_permissions(&temp, meta.permissions())?;
        }
        #[cfg(unix)]
        if let Some(mode) = mode {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(mode))?;
        }
        #[cfg(not(unix))]
        let _ = mode;
        std::fs::rename(&temp, &target)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// Is `name` one of these temporary files (`.name.<pid>.<n>.tmp`)?
pub fn is_temp(name: &str) -> bool {
    let Some(inner) = name.strip_prefix('.').and_then(|n| n.strip_suffix(".tmp")) else {
        return false;
    };
    let mut parts = inner.rsplitn(3, '.');
    let (Some(n), Some(pid), Some(_file)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    n.chars().all(|c| c.is_ascii_digit()) && pid.chars().all(|c| c.is_ascii_digit())
}

/// `.name.<pid>.<n>.tmp` beside the file: hidden, and different for every save.
fn temp_name(dir: &Path, name: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(".{name}.{}.{n}.tmp", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("perox-atomic-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn temporary_names_are_recognised() {
        let t = temp_name(Path::new("/p"), "main.rs");
        assert!(is_temp(&t.file_name().unwrap().to_string_lossy()));
        for not in ["main.rs", ".gitignore", ".env.tmp", "x.1.2.tmp", ".a.b.tmp"] {
            assert!(!is_temp(not), "{not}");
        }
    }

    #[test]
    fn writes_and_leaves_nothing_beside() {
        let d = temp_dir("w");
        let f = d.join("main.rs");
        std::fs::write(&f, "old").unwrap();
        write(&f, b"new").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "new");
        assert_eq!(
            std::fs::read_dir(&d).unwrap().count(),
            1,
            "no temporary file left"
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn keeps_permissions_and_links() {
        use std::os::unix::fs::PermissionsExt;
        let d = temp_dir("p");
        let f = d.join("run.sh");
        std::fs::write(&f, "old").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        let link = d.join("link.sh");
        std::os::unix::fs::symlink(&f, &link).unwrap();
        write(&link, b"new").unwrap();
        assert!(
            std::fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink(),
            "the link stays a link"
        );
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "new");
        assert_eq!(
            std::fs::metadata(&f).unwrap().permissions().mode() & 0o777,
            0o755
        );
        write_private(&f, b"secret").unwrap();
        assert_eq!(
            std::fs::metadata(&f).unwrap().permissions().mode() & 0o777,
            0o600
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_read_only_file_is_refused() {
        let d = temp_dir("ro");
        let f = d.join("a.txt");
        std::fs::write(&f, "old").unwrap();
        let mut perm = std::fs::metadata(&f).unwrap().permissions();
        perm.set_readonly(true);
        std::fs::set_permissions(&f, perm.clone()).unwrap();
        let e = write(&f, b"new").unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "old");
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        std::fs::set_permissions(&f, perm).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_failed_save_leaves_the_old_file() {
        let d = temp_dir("f");
        let f = d.join("a.txt");
        std::fs::write(&f, "old").unwrap();
        // A folder where the file's name should go: the rename can't replace it.
        let blocked = d.join("blocked");
        std::fs::create_dir_all(blocked.join("inside")).unwrap();
        assert!(write(&blocked, b"new").is_err());
        assert!(blocked.is_dir());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "old");
        assert_eq!(
            std::fs::read_dir(&d).unwrap().count(),
            2,
            "no temporary file left"
        );
        std::fs::remove_dir_all(&d).unwrap();
    }
}
