//! macOS: `Name.app` (the executable, Info.plist, the icon) and a `.dmg` to drag it from.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::AppInfo;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The bundle's Info.plist.
pub fn info_plist(info: &AppInfo, has_icon: bool) -> String {
    let icon = if has_icon {
        "  <key>CFBundleIconFile</key><string>AppIcon</string>\n"
    } else {
        ""
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>{name}</string>
  <key>CFBundleDisplayName</key><string>{name}</string>
  <key>CFBundleIdentifier</key><string>{id}</string>
  <key>CFBundleExecutable</key><string>{exe}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>{version}</string>
  <key>CFBundleVersion</key><string>{version}</string>
  <key>LSMinimumSystemVersion</key><string>{min_os}</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>{copyright}</string>
{category}{icon}</dict>
</plist>
"#,
        name = esc(&info.display_name),
        id = esc(&info.macos.bundle_id),
        min_os = esc(&info.macos.minimum_system_version),
        copyright = esc(&info.copyright_line()),
        category = info
            .macos_category()
            .map(|c| format!("  <key>LSApplicationCategoryType</key><string>{c}</string>\n"))
            .unwrap_or_default(),
        exe = esc(&info.bin),
        version = esc(&info.version),
    )
}

/// Builds `out/Name.app`.
pub fn app_bundle(
    info: &AppInfo,
    out: &Path,
    log: &mut dyn FnMut(&str),
) -> Result<PathBuf, String> {
    let info = &info.with_icon(out, log);
    let app = out.join(format!("{}.app", info.display_name));
    let _ = std::fs::remove_dir_all(&app);
    let contents = app.join("Contents");
    let io = |e: std::io::Error| format!("Couldn't write the app bundle: {e}");
    std::fs::create_dir_all(contents.join("MacOS")).map_err(io)?;
    std::fs::create_dir_all(contents.join("Resources")).map_err(io)?;
    let exe = contents.join("MacOS").join(&info.bin);
    std::fs::copy(&info.binary, &exe).map_err(io)?;
    let has_icon = match &info.icon {
        Some(icon) => match crate::icon::icns(icon).and_then(|d| {
            std::fs::write(contents.join("Resources/AppIcon.icns"), d).map_err(|e| e.to_string())
        }) {
            Ok(()) => true,
            Err(e) => {
                log(&format!("No icon: {e}"));
                false
            }
        },
        None => false,
    };
    std::fs::write(contents.join("Info.plist"), info_plist(info, has_icon)).map_err(io)?;
    crate::copy_resources(info, &contents.join("Resources"))?;
    log(&format!("Made {}", app.display()));
    Ok(app)
}

fn run(cmd: &mut Command, what: &str) -> Result<(), String> {
    let o = cmd
        .output()
        .map_err(|e| format!("Couldn't run {what}: {e}"))?;
    if o.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{what} failed: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        ))
    }
}

/// Signs the bundle with `PEROX_MACOS_SIGN_IDENTITY` if it's set (hardened runtime, so it
/// can be notarized); otherwise ad hoc, which Apple Silicon needs to run it at all.
pub fn sign(app: &Path, log: &mut dyn FnMut(&str)) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Ok(());
    }
    let identity = std::env::var("PEROX_MACOS_SIGN_IDENTITY")
        .ok()
        .filter(|s| !s.is_empty());
    // Programs and libraries installed with the app (a toolchain, say): `--deep` doesn't
    // reach into Resources, and each must be signed for the app to be.
    let nested = nested_code(&app.join("Contents/Resources"));
    if !nested.is_empty() {
        let id = identity.clone().unwrap_or_else(|| "-".into());
        for chunk in nested.chunks(200) {
            let mut cmd = perox_platform::command("codesign");
            cmd.args(["--force", "--sign", &id]);
            if identity.is_some() {
                cmd.args(["--options", "runtime", "--timestamp"]);
            }
            run(cmd.args(chunk), "codesign")?;
        }
        log(&format!(
            "Signed {} programs and libraries inside it",
            nested.len()
        ));
    }
    match identity {
        Some(id) => {
            run(
                perox_platform::command("codesign")
                    .args([
                        "--force",
                        "--deep",
                        "--options",
                        "runtime",
                        "--timestamp",
                        "--sign",
                    ])
                    .arg(&id)
                    .arg(app),
                "codesign",
            )?;
            log(&format!("Signed as {id}"));
        }
        None => {
            run(
                perox_platform::command("codesign")
                    .args(["--force", "--deep", "--sign", "-"])
                    .arg(app),
                "codesign",
            )?;
            log(
                "Signed ad hoc (no PEROX_MACOS_SIGN_IDENTITY): people will be asked to allow it the first time",
            );
        }
    }
    Ok(())
}

/// Mach-O files under `dir`: executables and dynamic libraries (by their first bytes).
fn nested_code(dir: &Path) -> Vec<PathBuf> {
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(d) else {
            return;
        };
        for e in entries.flatten() {
            let p = e.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.is_dir() {
                walk(&p, out);
            } else if meta.is_file() && meta.len() >= 4 {
                let mut magic = [0u8; 4];
                if std::fs::File::open(&p)
                    .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut magic))
                    .is_ok()
                    && matches!(
                        u32::from_be_bytes(magic),
                        0xfeedfacf | 0xcffaedfe | 0xfeedface | 0xcefaedfe | 0xcafebabe | 0xbebafeca
                    )
                {
                    out.push(p);
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, &mut out);
    out
}

/// A compressed disk image with the app and a link to Applications; notarized and
/// stapled when `PEROX_MACOS_NOTARY_PROFILE` is set.
pub fn dmg(
    info: &AppInfo,
    app: &Path,
    out: &Path,
    log: &mut dyn FnMut(&str),
) -> Result<PathBuf, String> {
    let stage = out.join("dmg-stage");
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
    let name = app.file_name().ok_or("no app name")?;
    run(
        perox_platform::command("cp")
            .arg("-R")
            .arg(app)
            .arg(stage.join(name)),
        "cp",
    )?;
    #[cfg(unix)]
    std::os::unix::fs::symlink("/Applications", stage.join("Applications"))
        .map_err(|e| e.to_string())?;
    let file = out.join(format!("{}.dmg", info.file_stem()));
    let _ = std::fs::remove_file(&file);
    run(
        perox_platform::command("hdiutil")
            .args(["create", "-quiet", "-volname"])
            .arg(&info.display_name)
            .arg("-srcfolder")
            .arg(&stage)
            .args(["-ov", "-format", "UDZO"])
            .arg(&file),
        "hdiutil",
    )?;
    let _ = std::fs::remove_dir_all(&stage);
    if let Some(profile) = std::env::var("PEROX_MACOS_NOTARY_PROFILE")
        .ok()
        .filter(|s| !s.is_empty())
    {
        log("Notarizing (this takes a few minutes)…");
        run(
            perox_platform::command("xcrun")
                .args(["notarytool", "submit", "--wait", "--keychain-profile"])
                .arg(&profile)
                .arg(&file),
            "notarytool",
        )?;
        run(
            perox_platform::command("xcrun")
                .args(["stapler", "staple"])
                .arg(&file),
            "stapler",
        )?;
        log("Notarized and stapled");
    }
    log(&format!("Made {}", file.display()));
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plist_names_the_app() {
        let dir = std::env::temp_dir().join(format!("perox-pkg-mac-{}", std::process::id()));
        let i = crate::info::sample(&dir);
        let p = info_plist(&i, false);
        assert!(p.contains("<key>CFBundleExecutable</key><string>stock-dashboard</string>"));
        assert!(p.contains("<string>Stock Dashboard</string>"));
        assert!(p.contains("<string>1.2.3</string>"));
        assert!(!p.contains("CFBundleIconFile"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn makes_a_bundle_and_a_disk_image() {
        let dir = std::env::temp_dir().join(format!("perox-pkg-mac2-{}", std::process::id()));
        let i = crate::info::sample(&dir);
        let mut lines = Vec::new();
        let made = crate::package(
            &i,
            &dir.join("out"),
            &[crate::Format::MacApp, crate::Format::Dmg],
            &mut |l| lines.push(l.to_owned()),
        )
        .unwrap();
        assert!(made[0].join("Contents/MacOS/stock-dashboard").is_file());
        assert!(made[0].join("Contents/Info.plist").is_file());
        assert!(
            made[1].ends_with("stock-dashboard-1.2.3.dmg") && made[1].is_file(),
            "{lines:?}"
        );
    }
}
