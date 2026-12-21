//! An app's details: what people see (name, icon, publisher, version) and how it's
//! packaged (identifier; on Android its package id, version code and permissions).
//! Read from Cargo.toml (perox-package's AppInfo) and written back into it in place,
//! keeping its formatting and comments: `[package]` version and description,
//! `[package.metadata.peroxide]` and its `android` table.

use std::path::Path;

use serde_json::{Value, json};

/// The details as fields, for the window and for agents.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Details {
    pub display_name: String,
    pub version: String,
    pub description: String,
    pub identifier: String,
    pub publisher: String,
    /// `© 2026 Example Ltd`; empty: `©` and the publisher.
    pub copyright: String,
    /// One of perox_package::info::CATEGORIES' names; empty for none.
    pub category: String,
    /// Relative to the project (e.g. `ui/images/app-icon.svg`); empty for none.
    pub icon: String,
    /// macOS's bundle id when it isn't the identifier; empty: the identifier.
    pub macos_bundle_id: String,
    /// The oldest macOS the app runs on (`12.0`).
    pub macos_minimum_system_version: String,
    pub android_package: String,
    pub android_version_code: u32,
    /// Comma-separated in the window: `INTERNET, CAMERA`.
    pub android_permissions: Vec<String>,
}

impl Details {
    pub fn read(project: &Path) -> Result<Self, String> {
        let i = perox_package::AppInfo::load(project, &project.join("target"))?;
        let icon = i
            .icon
            .as_ref()
            .and_then(|p| p.strip_prefix(project).ok())
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        Ok(Details {
            display_name: i.display_name,
            version: i.version,
            description: i.description,
            identifier: i.identifier.clone(),
            publisher: i.publisher,
            copyright: i.copyright,
            category: i.category,
            icon,
            macos_bundle_id: if i.macos.bundle_id == i.identifier {
                String::new()
            } else {
                i.macos.bundle_id
            },
            macos_minimum_system_version: i.macos.minimum_system_version,
            android_package: i.android.package,
            android_version_code: i.android.version_code,
            android_permissions: i.android.permissions,
        })
    }

    pub fn to_json(&self) -> Value {
        json!({
            "display_name": self.display_name,
            "version": self.version,
            "description": self.description,
            "identifier": self.identifier,
            "publisher": self.publisher,
            "copyright": self.copyright,
            "category": self.category,
            "icon": self.icon,
            "macos": {
                "bundle_id": self.macos_bundle_id,
                "minimum_system_version": self.macos_minimum_system_version,
            },
            "android": {
                "package": self.android_package,
                "version_code": self.android_version_code,
                "permissions": self.android_permissions,
            }
        })
    }

    /// Takes the fields `v` names (same shape as [`Details::to_json`]).
    pub fn apply_json(&mut self, v: &Value) -> Result<(), String> {
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
        if let Some(x) = s("display_name") {
            self.display_name = x;
        }
        if let Some(x) = s("version") {
            self.version = x;
        }
        if let Some(x) = s("description") {
            self.description = x;
        }
        if let Some(x) = s("identifier") {
            self.identifier = x;
        }
        if let Some(x) = s("publisher") {
            self.publisher = x;
        }
        if let Some(x) = s("icon") {
            self.icon = x;
        }
        if let Some(x) = s("copyright") {
            self.copyright = x;
        }
        if let Some(x) = s("category") {
            self.category = x;
        }
        if let Some(m) = v.get("macos") {
            if let Some(x) = m.get("bundle_id").and_then(Value::as_str) {
                self.macos_bundle_id = x.to_owned();
            }
            if let Some(x) = m.get("minimum_system_version").and_then(Value::as_str) {
                self.macos_minimum_system_version = x.to_owned();
            }
        }
        if let Some(a) = v.get("android") {
            if let Some(x) = a.get("package").and_then(Value::as_str) {
                self.android_package = x.to_owned();
            }
            if let Some(x) = a.get("version_code") {
                let n = x
                    .as_u64()
                    .ok_or("version_code must be a whole number, 1 or more")?;
                self.android_version_code =
                    u32::try_from(n).map_err(|_| "version_code is too big")?;
            }
            if let Some(x) = a.get("permissions").and_then(Value::as_array) {
                self.android_permissions = x
                    .iter()
                    .filter_map(|p| p.as_str().map(str::to_owned))
                    .collect();
            }
        }
        Ok(())
    }

    /// What the packagers use for `project` when Cargo.toml says nothing: the name
    /// from the package name, the identifier from it too.
    fn defaults(project: &Path) -> Details {
        let name = std::fs::read_to_string(project.join("Cargo.toml"))
            .ok()
            .and_then(|t| t.parse::<toml_edit::DocumentMut>().ok())
            .and_then(|d| d["package"]["name"].as_str().map(str::to_owned))
            .unwrap_or_default();
        Details {
            display_name: perox_package::info::words(&name),
            identifier: format!("dev.perox.{}", name.replace('_', "-")),
            ..Details::default()
        }
    }

    /// What's wrong with them, if anything (checked before writing).
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.display_name.trim().is_empty() {
            out.push("The name can't be empty.".into());
        }
        let v: Vec<&str> = self.version.split('.').collect();
        if v.len() != 3 || v.iter().any(|p| p.parse::<u64>().is_err()) {
            out.push(format!(
                "The version must be three numbers, like 1.2.3 (it's {:?}).",
                self.version
            ));
        }
        let id_ok = self.identifier.split('.').count() >= 2
            && self
                .identifier
                .split('.')
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
        if !id_ok {
            out.push(format!(
                "The identifier must look like com.example.my-app: two or more parts of letters, digits and - (it's {:?}).",
                self.identifier
            ));
        }
        let pkg_ok = self.android_package.split('.').count() >= 2
            && self.android_package.split('.').all(|p| {
                p.starts_with(|c: char| c.is_ascii_alphabetic())
                    && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            });
        if !pkg_ok {
            out.push(format!(
                "The Android package id must look like com.example.my_app: two or more parts, each starting with a letter, of letters, digits and _ (it's {:?}).",
                self.android_package
            ));
        }
        if !self.category.is_empty()
            && !perox_package::info::CATEGORIES
                .iter()
                .any(|c| c.0 == self.category)
        {
            out.push(format!(
                "{:?} isn't a category: one of {}.",
                self.category,
                perox_package::info::CATEGORIES
                    .iter()
                    .map(|c| c.0)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let bundle_ok = self.macos_bundle_id.is_empty()
            || self.macos_bundle_id.split('.').count() >= 2
                && self.macos_bundle_id.split('.').all(|p| {
                    !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                });
        if !bundle_ok {
            out.push(format!(
                "The macOS bundle id must look like com.example.my-app (it's {:?}).",
                self.macos_bundle_id
            ));
        }
        let os = &self.macos_minimum_system_version;
        if os.split('.').count() > 3 || os.split('.').any(|p| p.parse::<u32>().is_err()) {
            out.push(format!(
                "The oldest macOS is a version like 12.0 (it's {os:?})."
            ));
        }
        if self.icon.contains("..") || Path::new(&self.icon).is_absolute() {
            out.push(format!(
                "The icon must be a file in the project (it's {:?}).",
                self.icon
            ));
        }
        if self.android_version_code == 0 {
            out.push("The Android version code must be 1 or more.".into());
        }
        out
    }

    /// Writes them into `project/Cargo.toml`, keeping everything else as it is.
    pub fn write(&self, project: &Path) -> Result<(), String> {
        let problems = self.problems();
        if !problems.is_empty() {
            return Err(problems.join(" "));
        }
        let path = project.join("Cargo.toml");
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
        let mut doc: toml_edit::DocumentMut = text
            .parse()
            .map_err(|e| format!("{} isn't valid TOML: {e}", path.display()))?;
        let pkg = doc["package"]
            .as_table_mut()
            .ok_or("Cargo.toml has no [package]")?;
        // A version inherited from a workspace stays inherited unless it's changed.
        let inherited = pkg.get("version").and_then(|v| v.as_table_like()).is_some();
        let current = Details::read(project).ok();
        if !inherited || current.as_ref().is_some_and(|c| c.version != self.version) {
            pkg["version"] = toml_edit::value(&self.version);
        }
        if !self.description.is_empty() || pkg.contains_key("description") {
            pkg["description"] = toml_edit::value(&self.description);
        }
        let meta = pkg
            .entry("metadata")
            .or_insert(toml_edit::table())
            .as_table_mut()
            .ok_or("[package.metadata] isn't a table")?;
        meta.set_implicit(true);
        let perox = meta
            .entry("peroxide")
            .or_insert(toml_edit::table())
            .as_table_mut()
            .ok_or("[package.metadata.peroxide] isn't a table")?;
        // What the packagers would work out anyway is written only if the file already
        // says it: Cargo.toml keeps what was chosen, not every default.
        let defaults = Details::defaults(project);
        let keep = |t: &toml_edit::Table, key: &str, same: bool| t.contains_key(key) || !same;
        if keep(
            perox,
            "display-name",
            self.display_name == defaults.display_name,
        ) {
            perox["display-name"] = toml_edit::value(&self.display_name);
        }
        if keep(perox, "identifier", self.identifier == defaults.identifier) {
            perox["identifier"] = toml_edit::value(&self.identifier);
        }
        if self.publisher.is_empty() {
            perox.remove("publisher");
        } else {
            perox["publisher"] = toml_edit::value(&self.publisher);
        }
        // The usual place needs no key; anywhere else does.
        if self.icon.is_empty() || self.icon == perox_package::icon::DEFAULT_ICON {
            perox.remove("icon");
        } else {
            perox["icon"] = toml_edit::value(&self.icon);
        }
        for (key, v) in [("copyright", &self.copyright), ("category", &self.category)] {
            if v.is_empty() {
                perox.remove(key);
            } else {
                perox[key] = toml_edit::value(v.as_str());
            }
        }
        // macOS's table only when something differs from the defaults.
        let custom_os = self.macos_minimum_system_version != "12.0";
        if self.macos_bundle_id.is_empty() && !custom_os {
            perox.remove("macos");
        } else {
            let macos = perox
                .entry("macos")
                .or_insert(toml_edit::table())
                .as_table_mut()
                .ok_or("[package.metadata.peroxide.macos] isn't a table")?;
            if self.macos_bundle_id.is_empty() {
                macos.remove("bundle-id");
            } else {
                macos["bundle-id"] = toml_edit::value(&self.macos_bundle_id);
            }
            if custom_os {
                macos["minimum-system-version"] =
                    toml_edit::value(&self.macos_minimum_system_version);
            } else {
                macos.remove("minimum-system-version");
            }
        }
        let package_default =
            self.android_package == perox_package::info::android_package_id(&self.identifier);
        let code_default =
            self.android_version_code == perox_package::info::version_code(&self.version);
        let any_android = !package_default || !code_default || !self.android_permissions.is_empty();
        if any_android || perox.contains_key("android") {
            let android = perox
                .entry("android")
                .or_insert(toml_edit::table())
                .as_table_mut()
                .ok_or("[package.metadata.peroxide.android] isn't a table")?;
            if keep(android, "package", package_default) {
                android["package"] = toml_edit::value(&self.android_package);
            }
            if keep(android, "version-code", code_default) {
                android["version-code"] = toml_edit::value(i64::from(self.android_version_code));
            }
            if keep(android, "permissions", self.android_permissions.is_empty()) {
                let mut perms = toml_edit::Array::new();
                for p in &self.android_permissions {
                    perms.push(p.as_str());
                }
                android["permissions"] = toml_edit::value(perms);
            }
        }
        if perox.is_empty() {
            meta.remove("peroxide");
        }
        crate::atomic::write(&path, doc.to_string().as_bytes())
            .map_err(|e| format!("Couldn't save {}: {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_add_nothing_to_the_manifest() {
        let dir = std::env::temp_dir().join(format!("perox-details-d-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let original = "[package]\nname = \"kite\"\nversion = \"0.1.0\"\n";
        std::fs::write(dir.join("Cargo.toml"), original).unwrap();
        let mut d = Details::read(&dir).unwrap();
        d.icon = perox_package::icon::DEFAULT_ICON.into();
        d.write(&dir).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("Cargo.toml")).unwrap(),
            original
        );
        // A choice is written, and only it.
        d.category = "weather".into();
        d.write(&dir).unwrap();
        let text = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        assert!(text.contains("category = \"weather\""), "{text}");
        assert!(
            !text.contains("identifier") && !text.contains("android"),
            "{text}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn details_round_trip_and_keep_the_rest_of_the_manifest() {
        let dir = std::env::temp_dir().join(format!("perox-details-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let original = "[package]\nname = \"stock-dashboard\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n# My dependencies.\n[dependencies]\nslint = \"=1.19.0\"\n";
        std::fs::write(dir.join("Cargo.toml"), original).unwrap();
        let mut d = Details::read(&dir).unwrap();
        assert_eq!(d.display_name, "Stock Dashboard");
        assert_eq!(d.android_package, "dev.perox.stock_dashboard");
        assert_eq!(d.android_version_code, 1_000);
        d.apply_json(&json!({
            "display_name": "Stocks",
            "version": "1.2.0",
            "publisher": "Example Ltd",
            "android": { "package": "com.example.stocks", "permissions": ["INTERNET"] }
        }))
        .unwrap();
        d.android_version_code = 7;
        d.write(&dir).unwrap();
        let text = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        assert!(
            text.contains("# My dependencies."),
            "comments kept:\n{text}"
        );
        assert!(text.contains("slint = \"=1.19.0\""));
        let back = Details::read(&dir).unwrap();
        assert_eq!(back.display_name, "Stocks");
        assert_eq!(back.version, "1.2.0");
        assert_eq!(back.publisher, "Example Ltd");
        assert_eq!(back.android_package, "com.example.stocks");
        assert_eq!(back.android_version_code, 7);
        assert_eq!(back.android_permissions, ["INTERNET"]);
        // Bad values are refused, and the file is left alone.
        let mut bad = back.clone();
        bad.android_package = "stocks".into();
        bad.version = "one".into();
        bad.identifier = "../../etc/passwd".into();
        assert_eq!(bad.problems().len(), 3);
        assert!(
            bad.clone()
                .apply_json(&json!({"android": {"version_code": 1.5}}))
                .is_err()
        );
        assert!(bad.write(&dir).is_err());
        assert_eq!(Details::read(&dir).unwrap(), back);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
