//! App Properties: the page (a tab beside the editors) where an app's identity is set
//! once for every platform: name, version, publisher, copyright, category, icon, and
//! what only Windows, macOS, Linux or Android uses. Stored in Cargo.toml through
//! [`Details`]; the icon also becomes the main form's window icon. ADR 0013.

use std::path::{Path, PathBuf};

use eframe::egui;
use perox_icons::Icon;
use serde_json::{Value, json};

use crate::app_details::Details;

/// The open page: the app's folder, the details as saved and as being edited.
pub struct Page {
    pub dir: PathBuf,
    pub saved: Details,
    pub edit: Details,
    /// The last problem (or what was done), shown under the header.
    pub message: String,
    preview: Option<Preview>,
}

struct Preview {
    path: PathBuf,
    modified: Option<std::time::SystemTime>,
    image: Result<egui::TextureHandle, String>,
}

impl std::fmt::Debug for Page {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Page")
            .field("dir", &self.dir)
            .field("dirty", &self.is_dirty())
            .finish_non_exhaustive()
    }
}

impl Page {
    pub fn open(dir: &Path) -> Result<Page, String> {
        let saved = Details::read(dir)?;
        Ok(Page {
            dir: dir.to_owned(),
            edit: saved.clone(),
            saved,
            message: String::new(),
            preview: None,
        })
    }

    pub fn is_dirty(&self) -> bool {
        self.edit != self.saved
    }

    /// After a save (here or by an agent): what's in Cargo.toml now.
    pub fn reload(&mut self) {
        if let Ok(d) = Details::read(&self.dir) {
            self.saved = d.clone();
            self.edit = d;
        }
    }

    fn icon_texture(
        &mut self,
        ctx: &egui::Context,
    ) -> Option<&Result<egui::TextureHandle, String>> {
        if self.edit.icon.is_empty() {
            self.preview = None;
            return None;
        }
        let path = self.dir.join(&self.edit.icon);
        let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let stale = self
            .preview
            .as_ref()
            .is_none_or(|p| p.path != path || p.modified != modified);
        if stale {
            let image = perox_package::icon::render(&path, 256).map(|img| {
                let c = egui::ColorImage::from_rgba_unmultiplied([256, 256], img.as_raw());
                ctx.load_texture("app-properties-icon", c, egui::TextureOptions::LINEAR)
            });
            self.preview = Some(Preview {
                path,
                modified,
                image,
            });
        }
        self.preview.as_ref().map(|p| &p.image)
    }
}

/// Where a made icon goes when the app has none (or has a made one already), and
/// writes it there from the app's name. Refuses to overwrite an icon someone drew.
pub fn generate_icon(dir: &Path, name: &str) -> Result<String, String> {
    let rel = perox_package::icon::DEFAULT_ICON;
    let path = dir.join(rel);
    if let Ok(old) = std::fs::read_to_string(&path)
        && !old.contains("Made by PeroxIDE")
    {
        return Err(format!(
            "{rel} is the app's own icon; move it away first to make one from the name."
        ));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    crate::atomic::write(&path, perox_package::icon::generate(name).as_bytes())
        .map_err(|e| format!("Couldn't write {rel}: {e}"))?;
    Ok(rel.to_owned())
}

/// The form the app opens with: the `Window` component exported from `ui/` named
/// MainWindow (PeroxIDE's templates), else the first `Window` found.
pub fn main_form(dir: &Path) -> Option<(PathBuf, String)> {
    let ui = dir.join("ui");
    let mut found: Vec<(PathBuf, String)> = Vec::new();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&ui)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "slint"))
        .collect();
    files.sort();
    for f in files {
        let Ok(src) = std::fs::read_to_string(&f) else {
            continue;
        };
        for line in src.lines() {
            let t = line.trim_start();
            if let Some(rest) = t.strip_prefix("export component ")
                && let Some((name, after)) = rest.split_once(char::is_whitespace)
                && after.trim_start().starts_with("inherits Window")
            {
                found.push((f.clone(), name.to_owned()));
            }
        }
    }
    found
        .iter()
        .find(|(_, n)| n == "MainWindow")
        .or(found.first())
        .cloned()
}

/// Sets (or, for no icon, removes) `icon:` on the main form's window, so the running
/// app shows it in its title bar, taskbar and dock. The form changed, if it did.
pub fn sync_window_icon(dir: &Path, icon: &str) -> Result<Option<PathBuf>, String> {
    let Some((form, comp)) = main_form(dir) else {
        return Ok(None);
    };
    let src = std::fs::read_to_string(&form).map_err(|e| e.to_string())?;
    let edits = if icon.is_empty() {
        if perox_slint::edit::property_initial_value(&src, &comp, "icon").is_none()
            && !src.contains("icon:")
        {
            return Ok(None);
        }
        perox_slint::edit::remove_property(&src, &comp, &[], "icon")
    } else {
        let from = form.parent().unwrap_or(dir);
        let url = relative(from, &dir.join(icon));
        perox_slint::edit::set_property(&src, &comp, &[], "icon", &format!("@image-url({url:?})"))
    }
    .map_err(|e| {
        format!(
            "Couldn't set the window's icon in {}: {e:?}",
            form.display()
        )
    })?;
    let out = perox_slint::edit::apply(&src, &edits);
    if out == src {
        return Ok(None);
    }
    crate::atomic::write(&form, out.as_bytes()).map_err(|e| e.to_string())?;
    Ok(Some(form))
}

/// `to` relative to the folder `from`, with `/` (both inside the project).
fn relative(from: &Path, to: &Path) -> String {
    let a: Vec<_> = from.components().collect();
    let b: Vec<_> = to.components().collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<String> = vec!["..".into(); a.len() - common];
    parts.extend(
        b[common..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    parts.join("/")
}

/// Draws the page. What it can't do itself (save, choose a file) it asks for in
/// `actions`, as the other panes do.
pub fn ui(ui: &mut egui::Ui, page: &mut Page, actions: &mut Vec<(&'static str, Value)>) {
    let dir = page.dir.display().to_string();
    egui::ScrollArea::vertical()
        .id_salt("app-properties")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.set_max_width(760.0);
            header(ui, page, actions, &dir);
            ui.add_space(10.0);
            section(ui, "General", |ui| general(ui, &mut page.edit));
            section(ui, "Icon", |ui| icon(ui, page, actions, &dir));
            section(ui, "Windows", |ui| windows(ui, &page.edit));
            section(ui, "macOS", |ui| macos(ui, &mut page.edit));
            section(ui, "Linux", |ui| linux(ui, &page.edit));
            section(ui, "Android", |ui| android(ui, &mut page.edit));
        });
}

fn header(ui: &mut egui::Ui, page: &mut Page, actions: &mut Vec<(&'static str, Value)>, dir: &str) {
    let ctx = ui.ctx().clone();
    ui.horizontal(|ui| {
        match page.icon_texture(&ctx) {
            Some(Ok(t)) => {
                ui.add(egui::Image::new(t).fit_to_exact_size(egui::vec2(56.0, 56.0)));
            }
            _ => {
                ui.add(Icon::Image.sized(ui, 56.0));
            }
        }
        ui.vertical(|ui| {
            ui.heading(&page.edit.display_name);
            let folder = page
                .dir
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned());
            ui.weak(format!("Version {}  ·  {folder}", page.edit.version))
                .on_hover_text(dir);
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let dirty = page.is_dirty();
            let save = ui.add_enabled(dirty, egui::Button::new("Save"));
            crate::locate::note(ui.ctx(), "properties.save", save.rect);
            if save.clicked() {
                let mut args = page.edit.to_json();
                args["path"] = json!(dir);
                actions.push(("project.set_details", args));
            }
            let revert = ui.add_enabled(dirty, egui::Button::new("Revert"));
            if revert.clicked() {
                page.edit = page.saved.clone();
                page.message.clear();
            }
            if dirty {
                ui.weak("Not saved");
            }
        });
    });
    let problems = page.edit.problems();
    if !problems.is_empty() {
        for p in problems {
            ui.colored_label(ui.visuals().error_fg_color, p);
        }
    } else if !page.message.is_empty() {
        ui.weak(&page.message);
    }
}

fn section(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new(title).strong().size(15.0));
    ui.separator();
    egui::Grid::new(("app-properties", title))
        .num_columns(2)
        .spacing([16.0, 8.0])
        .min_col_width(140.0)
        .show(ui, body);
    ui.add_space(8.0);
}

fn field(ui: &mut egui::Ui, label: &str, v: &mut String, hint: &str, help: &str) {
    ui.label(label).on_hover_text(help);
    let r = ui.add(
        egui::TextEdit::singleline(v)
            .hint_text(hint)
            .desired_width(420.0),
    );
    crate::locate::note(
        ui.ctx(),
        format!("properties.{}", label.to_lowercase().replace(' ', "_")),
        r.rect,
    );
    ui.end_row();
}

fn info(ui: &mut egui::Ui, label: &str, value: impl Into<egui::WidgetText>) {
    ui.label(label);
    ui.add(egui::Label::new(value).wrap());
    ui.end_row();
}

fn general(ui: &mut egui::Ui, d: &mut Details) {
    field(
        ui,
        "Name",
        &mut d.display_name,
        "Stock Dashboard",
        "What people see: in app lists, title bars and installers.",
    );
    field(
        ui,
        "Version",
        &mut d.version,
        "1.2.3",
        "Three numbers. Cargo.toml's [package] version.",
    );
    field(
        ui,
        "Description",
        &mut d.description,
        "One line about what it does",
        "Shown by installers and app lists.",
    );
    field(
        ui,
        "Publisher",
        &mut d.publisher,
        "Example Ltd",
        "Who makes it: the installer's manufacturer, the package's maintainer.",
    );
    let fallback = if d.publisher.is_empty() {
        "© 2026 Example Ltd".to_owned()
    } else {
        format!("© {}", d.publisher)
    };
    field(
        ui,
        "Copyright",
        &mut d.copyright,
        &fallback,
        "Shown in About boxes and the platforms' file info. Empty: © and the publisher.",
    );
    ui.label("Category")
        .on_hover_text("Where app lists file it (macOS's App Store category, Linux menus).");
    egui::ComboBox::from_id_salt("app-properties-category")
        .selected_text(if d.category.is_empty() {
            "None".to_owned()
        } else {
            pretty(&d.category)
        })
        .width(200.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut d.category, String::new(), "None");
            for (name, _, _) in perox_package::info::CATEGORIES {
                ui.selectable_value(&mut d.category, name.to_owned(), pretty(name));
            }
        });
    ui.end_row();
    field(
        ui,
        "Identifier",
        &mut d.identifier,
        "com.example.my-app",
        "Reverse-DNS id: macOS's bundle id and Linux's desktop file name unless set below.",
    );
}

fn pretty(category: &str) -> String {
    category
        .split('-')
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn icon(ui: &mut egui::Ui, page: &mut Page, actions: &mut Vec<(&'static str, Value)>, dir: &str) {
    let ctx = ui.ctx().clone();
    ui.label("Picture");
    ui.vertical(|ui| {
        match page.icon_texture(&ctx).cloned() {
            Some(Ok(t)) => {
                ui.horizontal(|ui| {
                    for px in [128.0, 64.0, 32.0, 16.0] {
                        ui.add(egui::Image::new(&t).fit_to_exact_size(egui::vec2(px, px)))
                            .on_hover_text(format!("{px} points"));
                    }
                });
            }
            Some(Err(e)) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            None => {
                ui.weak("None yet: packages get one made from the name. Make it now to see it and use it as the window's icon.");
            }
        }
        ui.horizontal(|ui| {
            let choose = ui.button("Choose…").on_hover_text("A square SVG (best: sharp at every size) or a PNG of 512 px or more");
            crate::locate::note(ui.ctx(), "properties.icon_choose", choose.rect);
            if choose.clicked() {
                actions.push(("project.choose_icon", json!({ "path": dir })));
            }
            let make = ui
                .button("Make from the Name")
                .on_hover_text("Its first letter on a colour from the name, as ui/images/app-icon.svg");
            crate::locate::note(ui.ctx(), "properties.icon_generate", make.rect);
            if make.clicked() {
                match generate_icon(&page.dir, &page.edit.display_name) {
                    Ok(rel) => {
                        page.edit.icon = rel;
                        page.preview = None;
                        page.message = "Made an icon from the name: Save to use it.".into();
                    }
                    Err(e) => page.message = e,
                }
            }
            if !page.edit.icon.is_empty() && ui.button("Remove").clicked() {
                page.edit.icon.clear();
            }
        });
    });
    ui.end_row();
    field(
        ui,
        "File",
        &mut page.edit.icon,
        perox_package::icon::DEFAULT_ICON,
        "In the project. It's also the main form's window icon (title bar, taskbar, dock).",
    );
}

fn windows(ui: &mut egui::Ui, d: &Details) {
    info(
        ui,
        "Installer",
        format!("{} {} (.msi), or a .zip", d.display_name, d.version),
    );
    info(
        ui,
        "Manufacturer",
        if d.publisher.is_empty() {
            "(the publisher: not set)".to_owned()
        } else {
            d.publisher.clone()
        },
    );
    info(
        ui,
        "Icon",
        "The .exe, its Start menu shortcut and the installer: 16 to 256 px",
    );
}

fn macos(ui: &mut egui::Ui, d: &mut Details) {
    let id = d.identifier.clone();
    field(
        ui,
        "Bundle id",
        &mut d.macos_bundle_id,
        &id,
        "Only if macOS should use another id than the identifier.",
    );
    field(
        ui,
        "Oldest macOS",
        &mut d.macos_minimum_system_version,
        "12.0",
        "The oldest version the app runs on.",
    );
    info(ui, "Icon", "AppIcon.icns in the .app: 16 to 1024 px");
}

fn linux(ui: &mut egui::Ui, d: &Details) {
    let categories = perox_package::info::CATEGORIES
        .iter()
        .find(|c| c.0 == d.category)
        .map_or("Utility;", |c| c.2);
    info(
        ui,
        "Menu categories",
        categories.trim_end_matches(';').replace(';', ", "),
    );
    info(ui, "Desktop file", format!("{}.desktop", d.identifier));
    info(
        ui,
        "Icon",
        "hicolor 48 to 512 px, and the SVG itself when it is one",
    );
}

fn android(ui: &mut egui::Ui, d: &mut Details) {
    field(
        ui,
        "Package id",
        &mut d.android_package,
        "com.example.my_app",
        "Android's application id. An installed app is updated only by an APK with the same one.",
    );
    ui.label("Version code")
        .on_hover_text("Must go up with each release that installs over the last.");
    ui.add(egui::DragValue::new(&mut d.android_version_code).range(1..=2_100_000_000));
    ui.end_row();
    let mut perms = d.android_permissions.join(", ");
    ui.label("Permissions")
        .on_hover_text("android.permission names, comma-separated: INTERNET, CAMERA");
    if ui
        .add(
            egui::TextEdit::singleline(&mut perms)
                .hint_text("INTERNET, CAMERA")
                .desired_width(420.0),
        )
        .changed()
    {
        d.android_permissions = perms
            .split(',')
            .map(|p| p.trim().to_owned())
            .filter(|p| !p.is_empty())
            .collect();
    }
    ui.end_row();
    info(ui, "Icon", "The launcher icon, 192 px");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_for_the_form() {
        assert_eq!(
            relative(Path::new("/p/ui"), Path::new("/p/ui/images/app-icon.svg")),
            "images/app-icon.svg"
        );
        assert_eq!(
            relative(Path::new("/p/ui"), Path::new("/p/icon.png")),
            "../icon.png"
        );
    }

    #[test]
    fn the_window_icon_follows_the_app_icon() {
        let dir = std::env::temp_dir().join(format!("perox-props-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("ui")).unwrap();
        std::fs::write(
            dir.join("ui/main_window.slint"),
            "export component MainWindow inherits Window {\n    title: \"Kite\";\n}\n",
        )
        .unwrap();
        assert_eq!(main_form(&dir).unwrap().1, "MainWindow");
        let rel = generate_icon(&dir, "Kite").unwrap();
        assert!(sync_window_icon(&dir, &rel).unwrap().is_some());
        let src = std::fs::read_to_string(dir.join("ui/main_window.slint")).unwrap();
        assert!(
            src.contains("icon: @image-url(\"images/app-icon.svg\");"),
            "{src}"
        );
        // Again: nothing to change.
        assert!(sync_window_icon(&dir, &rel).unwrap().is_none());
        // No icon: the property goes.
        assert!(sync_window_icon(&dir, "").unwrap().is_some());
        let src = std::fs::read_to_string(dir.join("ui/main_window.slint")).unwrap();
        assert!(!src.contains("icon"), "{src}");
        // A drawn icon isn't replaced by a made one.
        std::fs::write(dir.join(&rel), "<svg/>").unwrap();
        assert!(generate_icon(&dir, "Kite").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
