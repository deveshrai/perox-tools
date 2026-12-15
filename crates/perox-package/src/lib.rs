//! Packaging apps built with PeroxIDE for people to install.
//!
//! | OS | Packages |
//! |---|---|
//! | macOS | `Name.app`, and a `.dmg` with it and a link to Applications |
//! | Linux | a `.deb` (Debian, Ubuntu…), and an AppImage when `appimagetool` is installed |
//! | Windows | an `.msi` when WiX (`wix`) is installed, and a `.zip` |
//!
//! What goes in comes from the project's `Cargo.toml`: the package's name, version and
//! description, and optionally:
//!
//! ```toml
//! [package.metadata.peroxide]
//! display-name = "Stock Dashboard"     # default: the package name in words
//! identifier = "com.example.stocks"    # default: dev.perox.<name>
//! publisher = "Example Ltd"
//! icon = "ui/images/app-icon.png"      # a square PNG, 512 px or more
//! ```
//!
//! Signing uses the publisher's certificates when the environment names them:
//! `PEROX_MACOS_SIGN_IDENTITY` (a Developer ID Application identity) and
//! `PEROX_MACOS_NOTARY_PROFILE` (a `notarytool` keychain profile) on macOS. Without them
//! the packages are unsigned: they work, after the OS asks the person once.

pub mod apk;
mod deb;
pub mod icon;
pub mod info;
pub mod macos;
pub mod windows;

use std::path::{Path, PathBuf};

pub use info::AppInfo;

/// A kind of package.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    MacApp,
    Dmg,
    Deb,
    AppImage,
    Msi,
    Zip,
    /// Android: an APK, signed with this computer's key for apps.
    Apk,
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Format::MacApp => "app",
            Format::Dmg => "dmg",
            Format::Deb => "deb",
            Format::AppImage => "appimage",
            Format::Msi => "msi",
            Format::Zip => "zip",
            Format::Apk => "apk",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.to_ascii_lowercase().as_str() {
            "app" => Format::MacApp,
            "dmg" => Format::Dmg,
            "deb" => Format::Deb,
            "appimage" => Format::AppImage,
            "msi" => Format::Msi,
            "zip" => Format::Zip,
            "apk" => Format::Apk,
            _ => return None,
        })
    }
}

/// Every file of the app's resources: (path inside the package, e.g. `sdk/perox-ui/
/// Cargo.toml`, with `/` separators; the file; whether it's executable).
pub fn resource_files(info: &AppInfo) -> Result<Vec<(String, PathBuf, bool)>, String> {
    fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, PathBuf, bool)>) -> Result<(), String> {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .map_err(|e| format!("Couldn't read {}: {e}", dir.display()))?
            .flatten()
            .collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let name = e.file_name().to_string_lossy().into_owned();
            let path = e.path();
            let r = format!("{rel}/{name}");
            // Follows links: a package holds plain files.
            let meta = std::fs::metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            if meta.is_dir() {
                walk(&path, &r, out)?;
            } else {
                #[cfg(unix)]
                let exec = {
                    use std::os::unix::fs::PermissionsExt;
                    meta.permissions().mode() & 0o111 != 0
                };
                #[cfg(not(unix))]
                let exec = path.extension().is_some_and(|x| x == "exe" || x == "dll");
                out.push((r, path, exec));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    for (name, dir) in &info.resources {
        if !dir.is_dir() {
            return Err(format!(
                "The resource `{name}` ({}) isn't there{}.",
                dir.display(),
                if info.before_package.is_empty() {
                    String::new()
                } else {
                    format!(": `{}` should have made it", info.before_package.join(" "))
                }
            ));
        }
        walk(dir, name, &mut out)?;
    }
    Ok(out)
}

/// Copies the resources into `dest` (`dest/<name>/…`), keeping executables executable.
pub fn copy_resources(info: &AppInfo, dest: &Path) -> Result<usize, String> {
    let files = resource_files(info)?;
    for (rel, src, exec) in &files {
        let to = dest.join(rel);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::copy(src, &to).map_err(|e| format!("Couldn't copy {}: {e}", src.display()))?;
        #[cfg(unix)]
        if *exec {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o755));
        }
        let _ = exec;
    }
    Ok(files.len())
}

/// Runs the app's `before-package` command, if it has one, logging what it prints.
pub fn before_package(info: &AppInfo, log: &mut dyn FnMut(&str)) -> Result<(), String> {
    hook(info, &info.before_package, &[], log)
}

/// Runs the app's `after-package` command, if it has one, with the made packages.
pub fn after_package(
    info: &AppInfo,
    made: &[PathBuf],
    log: &mut dyn FnMut(&str),
) -> Result<(), String> {
    // Absolute: the command runs in the project folder, not where `out` was given from.
    let made: Vec<PathBuf> = made
        .iter()
        .map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone()))
        .collect();
    hook(info, &info.after_package, &made, log)
}

fn hook(
    info: &AppInfo,
    cmd: &[String],
    extra: &[PathBuf],
    log: &mut dyn FnMut(&str),
) -> Result<(), String> {
    let Some((program, args)) = cmd.split_first() else {
        return Ok(());
    };
    log(&format!("Running {}", cmd.join(" ")));
    let out = perox_platform::command(program)
        .args(args)
        .args(extra)
        .current_dir(&info.project)
        .output()
        .map_err(|e| format!("Couldn't run {program}: {e}"))?;
    for line in String::from_utf8_lossy(&out.stdout)
        .lines()
        .chain(String::from_utf8_lossy(&out.stderr).lines())
    {
        log(line);
    }
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("`{}` failed.", cmd.join(" ")))
    }
}

/// What can be made on this computer, by default: each OS packages for itself. A
/// console program gets a zip of the program (a .deb on Linux), not an app bundle.
pub fn host_formats_for(info: &AppInfo) -> Vec<Format> {
    use perox_platform::Os;
    if !info.console {
        return host_formats();
    }
    match perox_platform::OS {
        Os::Linux => vec![Format::Deb, Format::Zip],
        Os::Windows if windows::wix_available() => vec![Format::Msi, Format::Zip],
        Os::Windows | Os::MacOs | Os::Android | Os::Ios | Os::Other => vec![Format::Zip],
    }
}

/// What a windowed app is packaged as on this computer, by default.
pub fn host_formats() -> Vec<Format> {
    use perox_platform::Os;
    match perox_platform::OS {
        Os::Android => vec![Format::Apk],
        // iPad apps: how they're built and installed is still to be decided.
        Os::MacOs | Os::Ios => vec![Format::MacApp, Format::Dmg],
        Os::Windows => {
            let mut f = vec![Format::Zip];
            if windows::wix_available() {
                f.insert(0, Format::Msi);
            }
            f
        }
        Os::Linux | Os::Other => {
            let mut f = vec![Format::Deb];
            if deb::appimagetool().is_some() {
                f.push(Format::AppImage);
            }
            f
        }
    }
}

/// Makes `formats` for `info` in `out` (created if needed), reporting each step to
/// `log`. Returns the files made.
pub fn package(
    info: &AppInfo,
    out: &Path,
    formats: &[Format],
    log: &mut dyn FnMut(&str),
) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(out).map_err(|e| format!("Couldn't make {}: {e}", out.display()))?;
    // An APK is made from the library built for Android, not the release build here.
    if formats.iter().any(|f| *f != Format::Apk) && !info.binary.is_file() {
        return Err(format!(
            "There's no release build at {}: build it first (cargo build --release).",
            info.binary.display()
        ));
    }
    before_package(info, log)?;
    // Missing resources stop it here, before anything is made.
    let n = resource_files(info)?.len();
    if n > 0 {
        log(&format!("{n} resource files to install with it"));
    }
    let mut made = Vec::new();
    let mut app: Option<PathBuf> = None;
    for f in formats {
        match f {
            Format::MacApp | Format::Dmg | Format::AppImage if info.console => {
                return Err(format!(
                    "{} is a console program: a .{} is for windowed apps. Make a zip{} instead.",
                    info.display_name,
                    f.name(),
                    if cfg!(target_os = "linux") {
                        " or a .deb"
                    } else {
                        ""
                    }
                ));
            }
            Format::MacApp | Format::Dmg => {
                let bundle = match &app {
                    Some(a) => a.clone(),
                    None => {
                        let a = macos::app_bundle(info, out, log)?;
                        macos::sign(&a, log)?;
                        app = Some(a.clone());
                        a
                    }
                };
                if *f == Format::MacApp {
                    made.push(bundle);
                } else {
                    made.push(macos::dmg(info, &bundle, out, log)?);
                }
            }
            Format::Deb => made.push(deb::deb(info, out, log)?),
            Format::AppImage => made.push(deb::appimage(info, out, log)?),
            Format::Msi => made.push(windows::msi(info, out, log)?),
            Format::Zip => made.push(windows::zip(info, out, log)?),
            Format::Apk if info.console => {
                return Err(format!(
                    "{} is a console program: an APK is for windowed apps.",
                    info.display_name
                ));
            }
            Format::Apk => {
                let lib = info.android_lib.clone().unwrap_or_else(|| {
                    let dir = info.binary.parent().unwrap_or(out);
                    dir.join(format!("lib{}.so", info.name.replace('-', "_")))
                });
                made.push(apk::package_app(info, &lib, out, false, log)?);
            }
        }
    }
    after_package(info, &made, log)?;
    Ok(made)
}
