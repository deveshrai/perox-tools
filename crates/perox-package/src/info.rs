//! What a package says about the app: from the project's `Cargo.toml`.

use std::path::{Path, PathBuf};

/// The app being packaged.
#[derive(Debug, Clone, PartialEq)]
pub struct AppInfo {
    /// The Cargo package name (`stock-dashboard`).
    pub name: String,
    /// The executable's name (`stock-dashboard`, `.exe` added on Windows).
    pub bin: String,
    /// What people see: `Stock Dashboard`.
    pub display_name: String,
    pub version: String,
    pub description: String,
    /// Reverse-DNS id (macOS bundle id, Linux desktop file name): `dev.perox.stock-dashboard`.
    pub identifier: String,
    pub publisher: String,
    /// `© 2026 Example Ltd`: shown in About boxes and the platforms' file info. Empty:
    /// `©` and the publisher, where there is one.
    pub copyright: String,
    /// Where app lists file it (one of [`CATEGORIES`]); empty for none.
    pub category: String,
    /// A square SVG or PNG, if the project has one (`icon`, else
    /// `ui/images/app-icon.svg` or one of the other usual places).
    pub icon: Option<PathBuf>,
    /// macOS: `[package.metadata.peroxide.macos]`.
    pub macos: MacosInfo,
    /// The release build to package.
    pub binary: PathBuf,
    /// The project folder.
    pub project: PathBuf,
    /// A console (command-line) program, not a windowed app: Run starts it in the
    /// terminal, and it's packaged as a program, not an app bundle.
    /// `[package.metadata.peroxide] kind = "console"` (or `"gui"`) says so; otherwise
    /// an app without a GUI toolkit among its dependencies is a console program.
    pub console: bool,
    /// Folders installed with the app, by the name it finds them under: macOS
    /// `Contents/Resources/<name>`, beside the executable on Windows, and
    /// `/usr/lib/<package>/<name>` on Linux. `[package.metadata.peroxide.resources]`:
    /// `sdk = "target/bundle/sdk"` (relative to the project).
    pub resources: Vec<(String, PathBuf)>,
    /// A command run in the project folder after the release build and before
    /// packaging (`before-package = ["cargo", "run", "-p", "make-bundle"]`), to put the
    /// resources together.
    pub before_package: Vec<String>,
    /// A command run in the project folder after the packages are made, with their paths
    /// added to its arguments (`after-package = ["cargo", "run", "-p", "check-it", "--"]`):
    /// to check what was made, say that an installed copy works. Packaging fails if it does.
    pub after_package: Vec<String>,
    /// Android: `[package.metadata.peroxide.android]`.
    pub android: AndroidInfo,
    /// The app's library built for Android, when it was built somewhere other than
    /// beside [`AppInfo::binary`] (a desktop's cross-build for Android).
    pub android_lib: Option<PathBuf>,
}

/// What only macOS uses.
#[derive(Debug, Clone, PartialEq)]
pub struct MacosInfo {
    /// The bundle id: `bundle-id`, else the identifier.
    pub bundle_id: String,
    /// The oldest macOS it runs on: `minimum-system-version`, else 12.0.
    pub minimum_system_version: String,
}

/// The categories App Properties offers, with what macOS (`LSApplicationCategoryType`)
/// and Linux (`.desktop` `Categories`) call each.
pub const CATEGORIES: [(&str, &str, &str); 18] = [
    ("business", "public.app-category.business", "Office;"),
    (
        "developer-tools",
        "public.app-category.developer-tools",
        "Development;",
    ),
    ("education", "public.app-category.education", "Education;"),
    (
        "entertainment",
        "public.app-category.entertainment",
        "AudioVideo;",
    ),
    ("finance", "public.app-category.finance", "Office;Finance;"),
    ("games", "public.app-category.games", "Game;"),
    (
        "graphics-design",
        "public.app-category.graphics-design",
        "Graphics;",
    ),
    (
        "health-fitness",
        "public.app-category.healthcare-fitness",
        "Utility;",
    ),
    ("lifestyle", "public.app-category.lifestyle", "Utility;"),
    ("music", "public.app-category.music", "AudioVideo;Audio;"),
    ("news", "public.app-category.news", "Network;News;"),
    (
        "photography",
        "public.app-category.photography",
        "Graphics;Photography;",
    ),
    (
        "productivity",
        "public.app-category.productivity",
        "Office;",
    ),
    ("reference", "public.app-category.reference", "Education;"),
    (
        "social-networking",
        "public.app-category.social-networking",
        "Network;Chat;",
    ),
    ("utilities", "public.app-category.utilities", "Utility;"),
    ("video", "public.app-category.video", "AudioVideo;Video;"),
    ("weather", "public.app-category.weather", "Utility;"),
];

impl AppInfo {
    /// The copyright line to show: `copyright`, else `© <publisher>`, else empty.
    pub fn copyright_line(&self) -> String {
        if !self.copyright.is_empty() {
            self.copyright.clone()
        } else if !self.publisher.is_empty() {
            format!("© {}", self.publisher)
        } else {
            String::new()
        }
    }

    /// This info with an icon: its own, else one made from its name (written as
    /// `dir/app-icon.svg`, so the app doesn't get the platform's blank icon), which
    /// `log` is told.
    pub fn with_icon(&self, dir: &Path, log: &mut dyn FnMut(&str)) -> AppInfo {
        let mut info = self.clone();
        if info.icon.is_none() {
            log(&format!(
                "Warning: the app has no icon (none in App Properties, and no {}), so it gets one made from its name.",
                crate::icon::DEFAULT_ICON
            ));
            let path = dir.join("app-icon.svg");
            let made = std::fs::create_dir_all(dir)
                .and_then(|()| std::fs::write(&path, crate::icon::generate(&self.display_name)));
            if made.is_ok() {
                info.icon = Some(path);
            }
        }
        info
    }

    /// macOS's name for the category, if there is one.
    pub fn macos_category(&self) -> Option<&'static str> {
        CATEGORIES
            .iter()
            .find(|c| c.0 == self.category)
            .map(|c| c.1)
    }

    /// The `.desktop` file's `Categories`.
    pub fn linux_categories(&self) -> &'static str {
        CATEGORIES
            .iter()
            .find(|c| c.0 == self.category)
            .map_or("Utility;", |c| c.2)
    }
}

/// How an app is packaged for Android.
#[derive(Debug, Clone, PartialEq)]
pub struct AndroidInfo {
    /// The application id (`dev.perox.stock_dashboard`): `package`, else the identifier
    /// made valid for Android (letters, digits and `_`, each part starting with a
    /// letter). An installed app is updated only by an APK with the same id.
    pub package: String,
    /// Must go up with each release that's to install over the last: `version-code`,
    /// else from the version (1.2.3 -> 1002003).
    pub version_code: u32,
    /// `android.permission.*` names the app asks for (`INTERNET`, `CAMERA`, ...).
    pub permissions: Vec<String>,
}

/// `dev.perox.stock-dashboard` -> `dev.perox.stock_dashboard`: what Android accepts.
pub fn android_package_id(identifier: &str) -> String {
    let parts: Vec<String> = identifier
        .split('.')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut s: String = p
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            if !s.starts_with(|c: char| c.is_ascii_alphabetic()) {
                s.insert(0, 'a');
            }
            s
        })
        .collect();
    match parts.len() {
        0 => "dev.perox.app".into(),
        1 => format!("dev.perox.{}", parts[0]),
        _ => parts.join("."),
    }
}

/// 1.2.3 -> 1002003 (each part up to 999).
pub fn version_code(version: &str) -> u32 {
    let mut n = [0u32; 3];
    for (i, p) in version.split(['.', '-', '+']).take(3).enumerate() {
        n[i] = p
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .unwrap_or(0)
            .min(999);
    }
    (n[0] * 1_000_000 + n[1] * 1_000 + n[2]).max(1)
}

/// Dependencies that make a program windowed.
const GUI_CRATES: [&str; 9] = [
    "slint", "perox-ui", "eframe", "egui", "winit", "iced", "gtk", "gtk4", "tauri",
];

/// `stock-dashboard` → `Stock Dashboard`.
pub fn words(name: &str) -> String {
    name.split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `[workspace.package].<key>` from the nearest workspace manifest above `project`.
fn workspace_value(project: &Path, key: &str) -> Option<String> {
    project.ancestors().skip(1).find_map(|dir| {
        let text = std::fs::read_to_string(dir.join("Cargo.toml")).ok()?;
        let doc: toml::Table = text.parse().ok()?;
        let ws = doc.get("workspace")?;
        Some(ws.get("package")?.get(key)?.as_str()?.to_owned())
    })
}

impl AppInfo {
    /// Reads `project/Cargo.toml`; the release build is looked for in `target_dir`
    /// (`target/release/<bin>`).
    pub fn load(project: &Path, target_dir: &Path) -> Result<Self, String> {
        let manifest = project.join("Cargo.toml");
        let text = std::fs::read_to_string(&manifest)
            .map_err(|e| format!("Couldn't read {}: {e}", manifest.display()))?;
        let doc: toml::Table = text
            .parse()
            .map_err(|e| format!("{} isn't valid TOML: {e}", manifest.display()))?;
        let pkg = doc
            .get("package")
            .and_then(|p| p.as_table())
            .ok_or("Cargo.toml has no [package]: open the app's own folder")?;
        let s = |t: &toml::Table, k: &str| t.get(k).and_then(|v| v.as_str()).map(str::to_owned);
        let name = s(pkg, "name").ok_or("[package] has no name")?;
        // `version.workspace = true`: from the workspace's [workspace.package].
        let inherited = |k: &str| workspace_value(project, k);
        let version = s(pkg, "version")
            .or_else(|| inherited("version"))
            .unwrap_or_else(|| "0.1.0".into());
        let description = s(pkg, "description")
            .or_else(|| inherited("description"))
            .unwrap_or_default();
        let meta = pkg
            .get("metadata")
            .and_then(|m| m.get("peroxide"))
            .and_then(|p| p.as_table())
            .cloned()
            .unwrap_or_default();
        let bin = doc
            .get("bin")
            .and_then(|b| b.as_array())
            .and_then(|a| a.first())
            .and_then(|b| b.get("name"))
            .and_then(|n| n.as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| name.clone());
        let exe = perox_platform::exe(&bin);
        let icon = s(&meta, "icon")
            .map(|i| project.join(i))
            .or_else(|| {
                // The usual places, if it isn't named.
                [
                    crate::icon::DEFAULT_ICON,
                    "ui/images/app-icon.png",
                    "icon.png",
                    "assets/icon.png",
                ]
                .iter()
                .map(|p| project.join(p))
                .find(|p| p.is_file())
            })
            .filter(|p| p.is_file());
        let windowed = doc
            .get("dependencies")
            .and_then(|d| d.as_table())
            .is_some_and(|d| GUI_CRATES.iter().any(|k| d.contains_key(*k)));
        let console = match s(&meta, "kind").as_deref() {
            Some("console") => true,
            Some(_) => false,
            None => !windowed,
        };
        let resources = meta
            .get("resources")
            .and_then(|r| r.as_table())
            .map(|t| {
                t.iter()
                    .filter_map(|(k, v)| Some((k.clone(), project.join(v.as_str()?))))
                    .collect()
            })
            .unwrap_or_default();
        let before_package = meta
            .get("before-package")
            .and_then(|b| b.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let after_package = meta
            .get("after-package")
            .and_then(|b| b.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let identifier = s(&meta, "identifier")
            .unwrap_or_else(|| format!("dev.perox.{}", name.replace('_', "-")));
        let am = meta
            .get("android")
            .and_then(|a| a.as_table())
            .cloned()
            .unwrap_or_default();
        let android = AndroidInfo {
            package: s(&am, "package").unwrap_or_else(|| android_package_id(&identifier)),
            version_code: am
                .get("version-code")
                .and_then(|v| v.as_integer())
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or_else(|| version_code(&version)),
            permissions: am
                .get("permissions")
                .and_then(|p| p.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default(),
        };
        let mm = meta
            .get("macos")
            .and_then(|a| a.as_table())
            .cloned()
            .unwrap_or_default();
        let macos = MacosInfo {
            bundle_id: s(&mm, "bundle-id").unwrap_or_else(|| identifier.clone()),
            minimum_system_version: s(&mm, "minimum-system-version")
                .unwrap_or_else(|| "12.0".into()),
        };
        Ok(Self {
            android,
            android_lib: None,
            macos,
            copyright: s(&meta, "copyright").unwrap_or_default(),
            category: s(&meta, "category").unwrap_or_default(),
            resources,
            before_package,
            after_package,
            console,
            display_name: s(&meta, "display-name").unwrap_or_else(|| words(&name)),
            identifier,
            publisher: s(&meta, "publisher").unwrap_or_default(),
            icon,
            binary: target_dir.join("release").join(exe),
            project: project.to_owned(),
            name,
            bin,
            version,
            description,
        })
    }

    /// `stock-dashboard-0.1.0`: the base of package file names.
    pub fn file_stem(&self) -> String {
        format!("{}-{}", self.name, self.version)
    }
}

#[cfg(test)]
pub(crate) fn sample(dir: &Path) -> AppInfo {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir.join("target/release")).unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"stock-dashboard\"\nversion = \"1.2.3\"\ndescription = \"Stocks at a glance\"\n\n[dependencies]\nslint = \"1\"\n\n[package.metadata.peroxide]\npublisher = \"Example Ltd\"\n",
    )
    .unwrap();
    let exe = &perox_platform::exe("stock-dashboard");
    std::fs::write(
        dir.join("target/release").join(exe),
        b"\x7fELF pretend binary",
    )
    .unwrap();
    AppInfo::load(dir, &dir.join("target")).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_ids_and_version_codes() {
        assert_eq!(
            android_package_id("dev.perox.stock-dashboard"),
            "dev.perox.stock_dashboard"
        );
        assert_eq!(android_package_id("com.example.2048"), "com.example.a2048");
        assert_eq!(android_package_id("solo"), "dev.perox.solo");
        assert_eq!(version_code("1.2.3"), 1_002_003);
        assert_eq!(version_code("0.1.0"), 1_000);
        assert_eq!(version_code("0.0.0"), 1);
        assert_eq!(version_code("2.0.0-beta.1"), 2_000_000);
    }

    #[test]
    fn reads_the_manifest() {
        let dir = std::env::temp_dir().join(format!("perox-pkg-info-{}", std::process::id()));
        let i = sample(&dir);
        assert_eq!(i.name, "stock-dashboard");
        assert_eq!(i.display_name, "Stock Dashboard");
        assert_eq!(i.version, "1.2.3");
        assert_eq!(i.identifier, "dev.perox.stock-dashboard");
        assert_eq!(i.publisher, "Example Ltd");
        assert_eq!(i.file_stem(), "stock-dashboard-1.2.3");
        assert!(i.binary.is_file());
        assert_eq!(i.icon, None);
        assert_eq!(words("my_cool-app"), "My Cool App");
        // Slint among its dependencies: a windowed app.
        assert!(!i.console);

        // A workspace member that inherits its version.
        let ws = dir.join("ws");
        std::fs::create_dir_all(ws.join("app")).unwrap();
        std::fs::write(
            ws.join("Cargo.toml"),
            "[workspace]\nmembers = [\"app\"]\n[workspace.package]\nversion = \"4.5.6\"\n",
        )
        .unwrap();
        std::fs::write(
            ws.join("app/Cargo.toml"),
            "[package]\nname = \"app\"\nversion.workspace = true\n",
        )
        .unwrap();
        assert_eq!(
            AppInfo::load(&ws.join("app"), &ws.join("target"))
                .unwrap()
                .version,
            "4.5.6"
        );
    }

    #[test]
    fn copyright_category_macos_and_an_svg_icon() {
        let dir = std::env::temp_dir().join(format!("perox-pkg-props-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("ui/images")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"kite\"\nversion = \"1.0.0\"\n\n[package.metadata.peroxide]\npublisher = \"Example Ltd\"\ncategory = \"weather\"\n\n[package.metadata.peroxide.macos]\nbundle-id = \"com.example.kite-mac\"\nminimum-system-version = \"14.0\"\n",
        )
        .unwrap();
        let i = AppInfo::load(&dir, &dir.join("target")).unwrap();
        assert_eq!(i.copyright_line(), "© Example Ltd");
        assert_eq!(i.macos_category(), Some("public.app-category.weather"));
        assert_eq!(i.linux_categories(), "Utility;");
        assert_eq!(i.macos.bundle_id, "com.example.kite-mac");
        assert_eq!(i.macos.minimum_system_version, "14.0");
        assert_eq!(i.icon, None);
        // The usual place for an SVG icon is found without naming it.
        std::fs::write(
            dir.join(crate::icon::DEFAULT_ICON),
            crate::icon::generate("Kite"),
        )
        .unwrap();
        let i = AppInfo::load(&dir, &dir.join("target")).unwrap();
        assert_eq!(i.icon, Some(dir.join("ui/images/app-icon.svg")));
        let plist = crate::macos::info_plist(&i, true);
        assert!(plist.contains("com.example.kite-mac") && plist.contains("<string>14.0</string>"));
        assert!(plist.contains("public.app-category.weather") && plist.contains("© Example Ltd"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn console_or_windowed() {
        let dir = std::env::temp_dir().join(format!("perox-pkg-kind-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let kind = |manifest: &str| {
            std::fs::write(dir.join("Cargo.toml"), manifest).unwrap();
            AppInfo::load(&dir, &dir.join("target")).unwrap().console
        };
        let pkg = "[package]\nname = \"x\"\n";
        assert!(kind(pkg));
        assert!(kind(&format!("{pkg}[dependencies]\nserde = \"1\"\n")));
        assert!(!kind(&format!("{pkg}[dependencies]\nslint = \"1\"\n")));
        assert!(!kind(&format!(
            "{pkg}[dependencies]\nperox-ui = {{ path = \"x\" }}\n"
        )));
        // Said outright, either way.
        assert!(!kind(&format!(
            "{pkg}[package.metadata.peroxide]\nkind = \"gui\"\n"
        )));
        assert!(kind(&format!(
            "{pkg}[dependencies]\nslint = \"1\"\n[package.metadata.peroxide]\nkind = \"console\"\n"
        )));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
