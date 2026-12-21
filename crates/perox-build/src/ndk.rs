//! Building an app for Android on a desktop (macOS, Windows, Linux): the Android NDK's
//! compilers and linker for `aarch64-linux-android`, found where Android Studio or the
//! command-line tools put them.

use std::path::{Path, PathBuf};

/// What an app is built for when it's packaged for Android.
pub const TARGET: &str = "aarch64-linux-android";

/// The Android API level the compilers are for (Android 11, the oldest PeroxIDE apps run on).
const API: u32 = 30;

/// The oldest NDK whose C++ library has what the prebuilt Skia needs: with NDK 29 the
/// app's library fails to load (`cannot locate symbol "_ZNSt6__ndk113__hash_memoryEPKvm"`).
pub const MIN_NDK: u32 = 30;

/// An installed Android NDK.
#[derive(Debug, Clone, PartialEq)]
pub struct Ndk {
    pub dir: PathBuf,
    /// `30.0.16248370`.
    pub version: String,
}

/// Where Android's SDK usually is: `ANDROID_HOME`, `ANDROID_SDK_ROOT`, else where
/// Android Studio puts it on this system.
fn sdk_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    if cfg!(target_os = "macos") {
        dirs.extend(home.map(|h| h.join("Library/Android/sdk")));
    } else if cfg!(windows) {
        dirs.extend(
            std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Android\\Sdk")),
        );
    } else {
        dirs.extend(home.map(|h| h.join("Android/Sdk")));
    }
    dirs
}

/// The NDKs in `ANDROID_NDK_HOME` and in the SDK folders' `ndk/` (and old `ndk-bundle`).
fn candidates() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::env::var_os("ANDROID_NDK_HOME")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    for sdk in sdk_dirs() {
        if let Ok(rd) = std::fs::read_dir(sdk.join("ndk")) {
            out.extend(rd.flatten().map(|e| e.path()));
        }
        out.push(sdk.join("ndk-bundle"));
    }
    out
}

/// `Pkg.Revision` from an NDK's `source.properties`.
fn version_of(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("source.properties")).ok()?;
    text.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == "Pkg.Revision").then(|| v.trim().to_owned())
    })
}

fn numbers(v: &str) -> Vec<u64> {
    v.split(['.', '-'])
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

fn major(v: &str) -> u32 {
    numbers(v).first().copied().unwrap_or(0) as u32
}

/// The newest of `found` (`(dir, version)`), if it's new enough.
fn pick(found: Vec<(PathBuf, String)>) -> Result<Ndk, String> {
    let newest = found
        .into_iter()
        .max_by(|a, b| numbers(&a.1).cmp(&numbers(&b.1)))
        .ok_or_else(|| {
            format!(
                "The Android NDK isn't installed, so the app can't be built for Android. Install NDK {MIN_NDK} or newer: in Android Studio, Settings › Languages & Frameworks › Android SDK › SDK Tools › NDK (Side by side), or with sdkmanager \"ndk;<version>\". PeroxIDE looks in ANDROID_NDK_HOME and in the SDK's ndk folder (ANDROID_HOME)."
            )
        })?;
    if major(&newest.1) < MIN_NDK {
        return Err(format!(
            "The newest Android NDK installed is {} (in {}); apps need NDK {MIN_NDK} or newer (older ones lack a C++ library function the app's graphics library uses, so it wouldn't start). Install a newer NDK with Android Studio's SDK Manager (SDK Tools › NDK).",
            newest.1,
            newest.0.display()
        ));
    }
    Ok(Ndk {
        dir: newest.0,
        version: newest.1,
    })
}

/// The newest NDK installed on this computer; an error that says how to get one when
/// there's none, or it's too old.
pub fn find() -> Result<Ndk, String> {
    let found: Vec<(PathBuf, String)> = candidates()
        .into_iter()
        .filter_map(|d| Some((d.clone(), version_of(&d)?)))
        .collect();
    pick(found)
}

impl Ndk {
    /// The NDK's LLVM programs for this computer.
    fn bin(&self) -> PathBuf {
        let host = if cfg!(target_os = "macos") {
            "darwin-x86_64" // a universal build, despite its name
        } else if cfg!(windows) {
            "windows-x86_64"
        } else {
            "linux-x86_64"
        };
        self.dir
            .join("toolchains/llvm/prebuilt")
            .join(host)
            .join("bin")
    }

    /// The NDK's compiler for the target (a `.cmd` wrapper on Windows).
    fn clang(&self, cxx: bool) -> PathBuf {
        let plus = if cxx { "++" } else { "" };
        let ext = if cfg!(windows) { ".cmd" } else { "" };
        self.bin()
            .join(format!("aarch64-linux-android{API}-clang{plus}{ext}"))
    }

    fn tool(&self, name: &str) -> PathBuf {
        self.bin()
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    }

    /// The environment cargo builds for [`TARGET`] with: the NDK's C and C++ compilers,
    /// archiver and linker. rustc's own stripping is left out (its rust-objcopy
    /// doesn't start from some toolchains); [`Ndk::strip`] does it afterwards.
    pub fn env(&self) -> Result<Vec<(String, String)>, String> {
        let cc = self.clang(false);
        if !cc.is_file() {
            return Err(format!(
                "NDK {} in {} has no compiler for this computer ({} is missing): reinstall it.",
                self.version,
                self.dir.display(),
                cc.display()
            ));
        }
        let s = |p: PathBuf| p.to_string_lossy().into_owned();
        Ok(vec![
            ("ANDROID_NDK_HOME".into(), s(self.dir.clone())),
            ("CC_aarch64_linux_android".into(), s(cc.clone())),
            ("CXX_aarch64_linux_android".into(), s(self.clang(true))),
            ("AR_aarch64_linux_android".into(), s(self.tool("llvm-ar"))),
            ("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER".into(), s(cc)),
            ("CARGO_PROFILE_RELEASE_STRIP".into(), "none".into()),
        ])
    }

    /// Strips a built library's debug information and local symbols, in place.
    pub fn strip(&self, lib: &Path) -> Result<(), String> {
        let out = std::process::Command::new(self.tool("llvm-strip"))
            .arg("--strip-unneeded")
            .arg(lib)
            .output()
            .map_err(|e| format!("couldn't run the NDK's llvm-strip: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!(
                "llvm-strip failed on {}: {}",
                lib.display(),
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        }
    }
}

/// Whether Rust's standard library for [`TARGET`] is installed with the toolchain apps
/// build with; an error that says how to add it when it isn't.
pub fn target_installed() -> Result<(), String> {
    if let Some(dir) = crate::tools::toolchain_dir() {
        if dir.join("lib/rustlib").join(TARGET).is_dir() {
            return Ok(());
        }
        return Err(format!(
            "The Rust toolchain installed with PeroxIDE has no {TARGET} library. Reinstall PeroxIDE."
        ));
    }
    let v = crate::tools::RUST_VERSION;
    let out = std::process::Command::new("rustup")
        .args(["target", "list", "--installed", "--toolchain", v])
        .output();
    match out {
        Ok(o)
            if String::from_utf8_lossy(&o.stdout)
                .lines()
                .any(|l| l.trim() == TARGET) =>
        {
            Ok(())
        }
        _ => Err(format!(
            "Rust's library for Android isn't installed: rustup target add --toolchain {v} {TARGET}"
        )),
    }
}

/// Where cargo put the app's Android library `lib<name>.so` after a release build for
/// [`TARGET`]: `target/aarch64-linux-android/release` of the app's folder or of a folder
/// above it (up to `root`, the project), as in a workspace; the newest if several have
/// one.
pub fn built_library(app: &Path, root: &Path, name: &str) -> Option<PathBuf> {
    let file = format!("lib{}.so", name.replace('-', "_"));
    app.ancestors()
        .take_while(|d| d.starts_with(root))
        .map(|d| d.join("target").join(TARGET).join("release").join(&file))
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p)))
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_ndk_is_used_and_an_old_one_is_refused() {
        let ndk = |v: &str| (PathBuf::from(format!("/sdk/ndk/{v}")), v.to_owned());
        let got = pick(vec![
            ndk("27.3.13750724"),
            ndk("30.0.16248370"),
            ndk("29.0.14206865"),
        ])
        .unwrap();
        assert_eq!(got.version, "30.0.16248370");
        let old = pick(vec![ndk("29.0.14206865")]).unwrap_err();
        assert!(
            old.contains("29.0.14206865") && old.contains("NDK 30"),
            "{old}"
        );
        assert!(pick(Vec::new()).unwrap_err().contains("isn't installed"));
    }

    #[test]
    fn the_version_is_read_from_source_properties() {
        let dir = std::env::temp_dir().join(format!("perox-ndk-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("source.properties"),
            "Pkg.Desc = Android NDK\nPkg.Revision = 30.0.16248370\n",
        )
        .unwrap();
        assert_eq!(version_of(&dir).as_deref(), Some("30.0.16248370"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_library_is_found_in_the_app_or_its_workspace() {
        let root = std::env::temp_dir().join(format!("perox-ndk-lib-{}", std::process::id()));
        let app = root.join("apps/kite");
        let lib = root
            .join("target")
            .join(TARGET)
            .join("release/libkite_app.so");
        std::fs::create_dir_all(lib.parent().unwrap()).unwrap();
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(&lib, b"elf").unwrap();
        assert_eq!(built_library(&app, &root, "kite-app"), Some(lib));
        assert_eq!(built_library(&app, &app, "kite-app"), None);
        let _ = std::fs::remove_dir_all(root);
    }
}
