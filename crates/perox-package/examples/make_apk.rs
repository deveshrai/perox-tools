//! `make_apk <libperoxide.so> <out.apk> <key file>`: packages PeroxIDE for Android with
//! perox-package's own APK code. The key file is made on first use.
use perox_package::apk::{ApkSpec, apksig::Identity, build};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (lib, out, key) = (&a[1], &a[2], std::path::Path::new(&a[3]));
    if !key.exists() {
        std::fs::write(key, Identity::new_secret()).unwrap();
    }
    let id = Identity::from_secret(&std::fs::read(key).unwrap(), "PeroxIDE development").unwrap();
    let mut libs = vec![("arm64-v8a".to_string(), lib.into())];
    for extra in a.iter().skip(4) {
        libs.push(("arm64-v8a".into(), extra.into()));
    }
    let spec = ApkSpec {
        package: env_or("PACKAGE", "dev.perox.peroxide"),
        label: env_or("LABEL", "PeroxIDE"),
        version_code: env_or("VERSION_CODE", "1").parse().unwrap_or(1),
        version_name: env_or("VERSION_NAME", "0.8.1"),
        min_sdk: 30,
        // Android 17. It used to be 28 (Android 9), the last that let an app start
        // programs from its data folder; Play Protect now blocks installing an app that
        // old. libperox_exec.so (android/exec) starts the toolchain instead.
        target_sdk: std::env::var("TARGET_SDK")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(37),
        lib_name: env_or("LIB_NAME", "peroxide"),
        libs,
        files: vec![],
        // `BUNDLE=<folder>`: its toolchain/, sdk/, crates/ go in as assets/bundle/.
        trees: std::env::var_os("BUNDLE")
            .map(|b| vec![("assets/bundle/".to_string(), b.into())])
            .unwrap_or_default(),
        debuggable: true,
        // MANAGE_EXTERNAL_STORAGE: the phone's shared storage (Documents, Download), once
        // the person turns on "All files access" (Settings › Phone storage).
        permissions: vec![
            "INTERNET".into(),
            "REQUEST_INSTALL_PACKAGES".into(),
            "MANAGE_EXTERNAL_STORAGE".into(),
        ],
        // DEX=<classes.dex>: PeroxIDE's ApkProvider (android/java), which hands the APKs
        // it builds to Android's installer.
        dex: std::env::var_os("DEX").map(|p| std::fs::read(p).expect("DEX: couldn't read it")),
        icon: std::env::var_os("ICON").map(Into::into),
        // With ApkProvider: ExportActivity, which saves APKs where the person chooses
        // (Theme.Translucent.NoTitleBar: no window of its own).
        activities: if std::env::var_os("DEX").is_some() {
            vec![(
                "dev.perox.peroxide.ExportActivity".into(),
                Some(0x0103_0010),
            )]
        } else {
            vec![]
        },
        providers: if std::env::var_os("DEX").is_some() {
            vec![(
                "dev.perox.peroxide.ApkProvider".into(),
                "dev.perox.peroxide.apks".into(),
            )]
        } else {
            vec![]
        },
        // An IDE wants room: its window where apps get windows (DeX, desktop windowing).
        window: Some((1280, 800)),
    };
    build(&spec, &id, std::path::Path::new(out)).unwrap();
    println!("{out}");
}

fn env_or(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.into())
}
