//! Android APKs, made without the Android SDK's tools (aapt, apksigner, Java): the
//! manifest is encoded here, the zip written here and signed here, so the same code
//! packages apps on a desktop and on the Android device itself.

pub mod apksig;
pub mod arsc;
pub mod axml;

use std::io::Write;
use std::path::{Path, PathBuf};

use axml::{El, Val};

/// What goes into an APK.
#[derive(Debug, Clone)]
pub struct ApkSpec {
    /// `dev.perox.myapp`
    pub package: String,
    pub label: String,
    pub version_code: u32,
    pub version_name: String,
    pub min_sdk: u32,
    pub target_sdk: u32,
    /// The library NativeActivity loads (`libNAME.so` among `libs`).
    pub lib_name: String,
    /// `(abi, file)`: each goes in `lib/<abi>/` under its file name.
    pub libs: Vec<(String, PathBuf)>,
    /// `(path in the apk, file)`: assets and anything else.
    pub files: Vec<(String, PathBuf)>,
    /// `(path in the apk, folder)`: whole trees (PeroxIDE's bundle under `assets/bundle/`).
    pub trees: Vec<(String, PathBuf)>,
    pub debuggable: bool,
    /// `android.permission.*` names (`INTERNET`, ...).
    pub permissions: Vec<String>,
    /// Compiled Java (`classes.dex`), if the app has any: for apps, perox-ui's
    /// [`PEROX_UI_DEX`].
    pub dex: Option<Vec<u8>>,
    /// `(class, authority)`: content providers (not exported; they grant URI access).
    pub providers: Vec<(String, String)>,
    /// The launcher icon (a PNG or other image; scaled to 192 px).
    pub icon: Option<PathBuf>,
    /// `(class, theme)`: more activities (from `dex`; not exported).
    pub activities: Vec<(String, Option<u32>)>,
    /// The window's size in dp where apps get windows (Samsung DeX, desktop windowing):
    /// the main form's preferred size, as the app opens on a desktop system.
    pub window: Option<(u32, u32)>,
}

/// perox-ui's Java side (`dev.perox.ui.Native`: the system's message boxes, toasts and
/// notifications), compiled by `crates/perox-ui/java/build.sh`. Every app gets it.
pub const PEROX_UI_DEX: &[u8] = include_bytes!("perox-ui.dex");

/// The app's permissions, plus the ones perox-ui's own features need: notifications
/// (`perox_ui::notify`). Android only asks the user for it when the app first posts one.
fn app_permissions(asked: &[String]) -> Vec<String> {
    let mut all = asked.to_vec();
    if !all.iter().any(|a| a == "POST_NOTIFICATIONS") {
        all.push("POST_NOTIFICATIONS".into());
    }
    all
}

/// The manifest: one NativeActivity, resizable (windowed on tablets and desktops),
/// handling its own configuration changes (a resize or keyboard doesn't restart it).
pub fn manifest(s: &ApkSpec) -> El {
    let mut activity = El::new("activity")
        .a("name", Val::Str("android.app.NativeActivity".into()))
        .a("label", Val::Str(s.label.clone()))
        .a("exported", Val::Bool(true))
        .a("launchMode", Val::Int(2))
        .a("configChanges", Val::Hex(0x1ff0))
        .a("windowSoftInputMode", Val::Hex(0x10))
        .a("resizeableActivity", Val::Bool(true))
        .child(
            El::new("meta-data")
                .a("name", Val::Str("android.app.lib_name".into()))
                .a("value", Val::Str(s.lib_name.clone())),
        )
        .child(
            El::new("intent-filter")
                .child(El::new("action").a("name", Val::Str("android.intent.action.MAIN".into())))
                .child(
                    El::new("category")
                        .a("name", Val::Str("android.intent.category.LAUNCHER".into())),
                ),
        );
    if let Some((w, h)) = s.window {
        // center
        activity = activity.child(
            El::new("layout")
                .a("defaultWidth", Val::Dp(w))
                .a("defaultHeight", Val::Dp(h))
                .a("gravity", Val::Hex(0x11)),
        );
    }
    let mut app = El::new("application").a("label", Val::Str(s.label.clone()));
    if s.icon.is_some() {
        app = app.a("icon", Val::Ref(arsc::ICON_ID));
    }
    let app = app
        .a("hasCode", Val::Bool(s.dex.is_some()))
        .a("extractNativeLibs", Val::Bool(true))
        .a("resizeableActivity", Val::Bool(true));
    let app = if s.debuggable {
        app.a("debuggable", Val::Bool(true))
    } else {
        app
    };
    El::new("manifest")
        .plain("package", &s.package)
        .a("versionCode", Val::Int(s.version_code))
        .a("versionName", Val::Str(s.version_name.clone()))
        .child(
            El::new("uses-sdk")
                .a("minSdkVersion", Val::Int(s.min_sdk))
                .a("targetSdkVersion", Val::Int(s.target_sdk)),
        )
        .children(s.permissions.iter().map(|p| {
            El::new("uses-permission").a("name", Val::Str(format!("android.permission.{p}")))
        }))
        .child(
            El::new("uses-feature")
                .a("glEsVersion", Val::Hex(0x0003_0000))
                .a("required", Val::Bool(true)),
        )
        .child(
            app.child(activity)
                .children(s.activities.iter().map(|(class, theme)| {
                    let a = El::new("activity")
                        .a("name", Val::Str(class.clone()))
                        .a("exported", Val::Bool(false));
                    match theme {
                        Some(t) => a.a("theme", Val::Ref(*t)),
                        None => a,
                    }
                }))
                .children(s.providers.iter().map(|(class, auth)| {
                    El::new("provider")
                        .a("name", Val::Str(class.clone()))
                        .a("authorities", Val::Str(auth.clone()))
                        .a("exported", Val::Bool(false))
                        .a("grantUriPermissions", Val::Bool(true))
                })),
        )
}

/// The key apps are signed with on this computer: `PEROX_ANDROID_KEY`, else
/// `~/.config/peroxide/android-apps.key`, made on first use. One key for every app: an
/// update installs over the last version only when both were signed with the same key.
pub fn app_key(log: &mut dyn FnMut(&str)) -> Result<apksig::Identity, String> {
    let path = match std::env::var_os("PEROX_ANDROID_KEY") {
        Some(p) => PathBuf::from(p),
        None => {
            let home = std::env::var_os("HOME").ok_or("no HOME")?;
            PathBuf::from(home).join(".config/peroxide/android-apps.key")
        }
    };
    if !path.is_file() {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let mut f = {
            let mut o = std::fs::OpenOptions::new();
            o.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                o.mode(0o600);
            }
            o.open(&path)
                .map_err(|e| format!("couldn't make {}: {e}", path.display()))?
        };
        f.write_all(&apksig::Identity::new_secret())
            .map_err(|e| e.to_string())?;
        log(&format!(
            "Made the signing key for apps: {} (keep it).",
            path.display()
        ));
    }
    let secret = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    apksig::Identity::from_secret(&secret, "PeroxIDE apps")
}

/// The main form's preferred size (`preferred-width: 1280px` on the component that
/// inherits Window, in a `.slint` file under `ui/`): Slint's logical pixels are dp.
pub fn window_size(project: &Path) -> Option<(u32, u32)> {
    let ui = project.join("ui");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&ui)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "slint"))
        .collect();
    // main_window.slint first.
    files.sort_by_key(|p| !p.ends_with("main_window.slint"));
    files.iter().find_map(|f| {
        let text = std::fs::read_to_string(f).ok()?;
        let body = &text[text.find("inherits Window")?..];
        let px = |name: &str| -> Option<u32> {
            let at = body.find(&format!("{name}:"))? + name.len() + 1;
            let v = body[at..].trim_start();
            let end = v.find("px")?;
            v[..end]
                .trim()
                .parse::<f32>()
                .ok()
                .map(|n| n.round() as u32)
        };
        Some((px("preferred-width")?, px("preferred-height")?))
    })
}

/// Packages an app's Android library (`lib<name>.so`, built for aarch64-linux-android)
/// as `<out>/<name>.apk`, with the app's Android settings (`AppInfo::android`).
pub fn package_app(
    info: &crate::AppInfo,
    so: &Path,
    out: &Path,
    debuggable: bool,
    log: &mut dyn FnMut(&str),
) -> Result<PathBuf, String> {
    let info = &info.with_icon(out, log);
    if !so.is_file() {
        return Err(format!(
            "{} wasn't built: does Cargo.toml have Android's [lib] section (apps made on Android do)?",
            so.display()
        ));
    }
    let lib = info.name.replace('-', "_");
    let id = app_key(log)?;
    let spec = ApkSpec {
        package: info.android.package.clone(),
        label: info.display_name.clone(),
        version_code: info.android.version_code,
        version_name: info.version.clone(),
        min_sdk: 30,
        target_sdk: 35,
        lib_name: lib.clone(),
        libs: vec![("arm64-v8a".into(), so.to_owned())],
        files: vec![],
        trees: vec![],
        debuggable,
        permissions: app_permissions(&info.android.permissions),
        dex: Some(PEROX_UI_DEX.to_vec()),
        // perox_ui::system::open and share hand the app's own files to other apps.
        providers: vec![(
            "dev.perox.ui.Files".into(),
            format!("{}.perox.files", info.android.package),
        )],
        icon: info.icon.clone(),
        activities: vec![],
        window: window_size(&info.project),
    };
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let apk = out.join(format!("{}.apk", info.name));
    log(&format!(
        "Packaging {} ({})…",
        info.display_name, spec.package
    ));
    let t = std::time::Instant::now();
    build(&spec, &id, &apk)?;
    let mb = std::fs::metadata(&apk).map_or(0, |m| m.len() >> 20);
    log(&format!(
        "{} ({mb} MB) in {:.1} s",
        apk.display(),
        t.elapsed().as_secs_f32()
    ));
    Ok(apk)
}

/// Builds and signs the APK at `out`.
pub fn build(s: &ApkSpec, id: &apksig::Identity, out: &std::path::Path) -> Result<(), String> {
    use zip::write::SimpleFileOptions;
    let manifest = axml::encode(&manifest(s))?;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let deflate = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    let err = |e: zip::result::ZipError| e.to_string();
    zip.start_file("AndroidManifest.xml", deflate)
        .map_err(err)?;
    zip.write_all(&manifest).map_err(|e| e.to_string())?;
    if let Some(icon) = &s.icon {
        let png = crate::icon::png(&crate::icon::render(icon, 192)?)?;
        // Android 11+ wants the resource table uncompressed, on a 4-byte boundary.
        let stored = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .last_modified_time(zip::DateTime::default())
            .with_alignment(4);
        zip.start_file("resources.arsc", stored).map_err(err)?;
        zip.write_all(&arsc::icon_table(&s.package))
            .map_err(|e| e.to_string())?;
        zip.start_file(arsc::ICON_PATH, stored).map_err(err)?;
        zip.write_all(&png).map_err(|e| e.to_string())?;
    }
    if let Some(dex) = &s.dex {
        zip.start_file("classes.dex", deflate).map_err(err)?;
        zip.write_all(dex).map_err(|e| e.to_string())?;
    }
    let mut entries: Vec<(String, &PathBuf)> = s
        .libs
        .iter()
        .map(|(abi, p)| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            (format!("lib/{abi}/{name}"), p)
        })
        .collect();
    entries.extend(s.files.iter().map(|(n, p)| (n.clone(), p)));
    let mut tree_files: Vec<(String, PathBuf)> = Vec::new();
    for (prefix, dir) in &s.trees {
        walk(dir, dir, prefix, &mut tree_files)?;
    }
    tree_files.sort();
    entries.extend(tree_files.iter().map(|(n, p)| (n.clone(), p)));
    for (name, path) in entries {
        let bytes =
            std::fs::read(path).map_err(|e| format!("couldn't read {}: {e}", path.display()))?;
        // Executables stay executable once unpacked on the device.
        let mode = file_mode(path);
        zip.start_file(
            name,
            deflate
                .large_file(bytes.len() > u32::MAX as usize)
                .unix_permissions(mode),
        )
        .map_err(err)?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    let zip = zip.finish().map_err(err)?.into_inner();
    let apk = apksig::sign(&zip, id)?;
    std::fs::write(out, apk).map_err(|e| format!("couldn't write {}: {e}", out.display()))
}

/// Files under `dir`, as `prefix` + their path relative to `base` (`/` separators).
/// Symbolic links are followed; folders that can't be read are an error.
fn walk(
    base: &Path,
    dir: &Path,
    prefix: &str,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<(), String> {
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("couldn't read {}: {e}", dir.display()))?;
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(base, &p, prefix, out)?;
        } else if p.is_file() {
            let rel = p.strip_prefix(base).unwrap_or(&p);
            let rel: Vec<String> = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            out.push((format!("{}{}", prefix, rel.join("/")), p));
        }
    }
    Ok(())
}

#[cfg(unix)]
fn file_mode(p: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).map_or(0o644, |m| {
        if m.permissions().mode() & 0o111 != 0 {
            0o755
        } else {
            0o644
        }
    })
}

#[cfg(not(unix))]
fn file_mode(_: &Path) -> u32 {
    0o644
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manifest_encodes() {
        let s = ApkSpec {
            package: "dev.perox.test".into(),
            label: "Test".into(),
            version_code: 1,
            version_name: "1.0".into(),
            min_sdk: 30,
            target_sdk: 35,
            lib_name: "test".into(),
            libs: vec![],
            files: vec![],
            trees: vec![],
            debuggable: false,
            permissions: vec!["INTERNET".into()],
            dex: None,
            providers: vec![("dev.perox.test.Files".into(), "dev.perox.test.files".into())],
            icon: None,
            activities: vec![],
            window: Some((1280, 800)),
        };
        let b = axml::encode(&manifest(&s)).unwrap();
        assert_eq!(&b[..2], &[3, 0]);
        let text = String::from_utf16_lossy(
            &b.chunks(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect::<Vec<_>>(),
        );
        assert!(text.contains("android.permission.INTERNET"));
        assert_eq!(
            u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize,
            b.len()
        );
    }

    #[test]
    fn window_size_from_the_main_form() {
        let dir = std::env::temp_dir().join(format!("perox-winsize-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("ui")).unwrap();
        std::fs::write(
            dir.join("ui/about_dialog.slint"),
            "export component AboutDialog inherits Dialog { preferred-width: 300px; preferred-height: 200px; }",
        )
        .unwrap();
        std::fs::write(
            dir.join("ui/main_window.slint"),
            "import { Button } from \"std-widgets.slint\";\nexport component MainWindow inherits Window {\n    preferred-width: 1280px;\n    preferred-height: 800.4px;\n    title: \"x\";\n}\n",
        )
        .unwrap();
        assert_eq!(window_size(&dir), Some((1280, 800)));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(window_size(&dir), None);
    }
}
