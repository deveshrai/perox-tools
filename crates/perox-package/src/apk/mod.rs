//! Android APKs, made without the Android SDK's tools (aapt, apksigner, Java): the
//! manifest is encoded here, the zip written here and signed here, so the same code
//! packages apps on a desktop and on the Android device itself.

pub mod apksig;
pub mod axml;

use std::io::Write;
use std::path::PathBuf;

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
    pub debuggable: bool,
    /// `android.permission.*` names (`INTERNET`, ...).
    pub permissions: Vec<String>,
}

/// The manifest: one NativeActivity, resizable (windowed on tablets and desktops),
/// handling its own configuration changes (a resize or keyboard doesn't restart it).
pub fn manifest(s: &ApkSpec) -> El {
    let activity = El::new("activity")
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
    let mut app = El::new("application")
        .a("label", Val::Str(s.label.clone()))
        .a("hasCode", Val::Bool(false))
        .a("extractNativeLibs", Val::Bool(true))
        .a("resizeableActivity", Val::Bool(true));
    if s.debuggable {
        app = app.a("debuggable", Val::Bool(true));
    }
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
        .child(app.child(activity))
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
    let mut entries: Vec<(String, &PathBuf)> = s
        .libs
        .iter()
        .map(|(abi, p)| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            (format!("lib/{abi}/{name}"), p)
        })
        .collect();
    entries.extend(s.files.iter().map(|(n, p)| (n.clone(), p)));
    for (name, path) in entries {
        let bytes =
            std::fs::read(path).map_err(|e| format!("couldn't read {}: {e}", path.display()))?;
        zip.start_file(name, deflate.large_file(bytes.len() > u32::MAX as usize))
            .map_err(err)?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    let zip = zip.finish().map_err(err)?.into_inner();
    let apk = apksig::sign(&zip, id)?;
    std::fs::write(out, apk).map_err(|e| format!("couldn't write {}: {e}", out.display()))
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
            debuggable: false,
            permissions: vec!["INTERNET".into()],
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
}
