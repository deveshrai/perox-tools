//! PeroxIDE's own Open and Save window, where the system's can't be used: on Android
//! the system pickers hand out content URIs, not paths cargo and the editor can work
//! with. Desktops keep their native dialogs (see [`Request::ask`]).

use std::path::{Path, PathBuf};

use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// An existing file.
    OpenFile,
    /// An existing folder (a project).
    OpenFolder,
    /// A name for something new (a file, or a new app's folder).
    Save,
}

/// What to ask for.
#[derive(Debug, Clone)]
pub struct Request {
    pub kind: Kind,
    pub title: String,
    pub dir: Option<PathBuf>,
    /// The suggested name (Save).
    pub file_name: String,
    /// `(label, extensions)`: which files to show (OpenFile, Save).
    pub filters: Vec<(String, Vec<String>)>,
}

impl Request {
    pub fn new(kind: Kind, title: impl Into<String>) -> Self {
        Request {
            kind,
            title: title.into(),
            dir: None,
            file_name: String::new(),
            filters: Vec::new(),
        }
    }
    pub fn dir(mut self, d: impl Into<PathBuf>) -> Self {
        self.dir = Some(d.into());
        self
    }
    pub fn file_name(mut self, n: impl Into<String>) -> Self {
        self.file_name = n.into();
        self
    }
    pub fn filter(mut self, label: &str, exts: &[&str]) -> Self {
        self.filters
            .push((label.into(), exts.iter().map(|e| (*e).to_owned()).collect()));
        self
    }

    /// On a desktop: the native dialog, now. Elsewhere `None`, and the caller shows
    /// [`Browser`] (see `PeroxApp::pick`).
    pub fn ask_native(&self) -> Option<PathBuf> {
        if !native() {
            return None;
        }
        let mut d = rfd::FileDialog::new().set_title(&self.title);
        if let Some(dir) = &self.dir {
            d = d.set_directory(dir);
        }
        if !self.file_name.is_empty() {
            d = d.set_file_name(&self.file_name);
        }
        for (label, exts) in &self.filters {
            d = d.add_filter(label, exts);
        }
        match self.kind {
            Kind::OpenFile => d.pick_file(),
            Kind::OpenFolder => d.pick_folder(),
            Kind::Save => d.save_file(),
        }
    }
}

/// Whether the system's own dialogs are used.
pub fn native() -> bool {
    perox_platform::NATIVE_FILE_DIALOGS
}

/// The window, while it's open.
#[derive(Debug)]
pub struct Browser {
    pub req: Request,
    pub dir: PathBuf,
    pub name: String,
    pub new_folder: Option<String>,
    pub error: String,
    pub selected: Option<PathBuf>,
    /// Where its parts were drawn this frame (`files.name`, `files.ok`, `files.entry.<name>`
    /// …), for whoever locates things on screen (the IDE's view.locate).
    pub located: Vec<(String, egui::Rect)>,
}

/// Where a browser starts when nothing says otherwise: `~/Projects` (made if missing).
pub fn default_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
    let projects = home.join("Projects");
    let _ = std::fs::create_dir_all(&projects);
    projects
}

/// The phone's shared folders the browser offers (key, label, path): on Android, its
/// storage, Documents and Download, once PeroxIDE may read them ("All files access").
/// Elsewhere none: the system's own dialogs show them.
pub fn shared_places() -> Vec<(&'static str, &'static str, PathBuf)> {
    if !cfg!(target_os = "android") {
        return Vec::new();
    }
    let root = PathBuf::from("/storage/emulated/0");
    if std::fs::read_dir(&root).is_err() {
        return Vec::new();
    }
    [
        ("phone", "Phone", root.clone()),
        ("documents", "Documents", root.join("Documents")),
        ("download", "Download", root.join("Download")),
    ]
    .into_iter()
    .filter(|(_, _, p)| p.is_dir())
    .collect()
}

impl Browser {
    pub fn new(req: Request) -> Self {
        let dir = req
            .dir
            .clone()
            .filter(|d| d.is_dir())
            .unwrap_or_else(default_dir);
        Browser {
            name: req.file_name.clone(),
            req,
            dir,
            new_folder: None,
            error: String::new(),
            selected: None,
            located: Vec::new(),
        }
    }

    fn shown(&self, p: &Path, is_dir: bool) -> bool {
        if is_dir || self.req.kind == Kind::OpenFolder || self.req.filters.is_empty() {
            return is_dir || self.req.kind != Kind::OpenFolder;
        }
        let ext = p
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        self.req
            .filters
            .iter()
            .any(|(_, exts)| exts.iter().any(|e| *e == ext || e == "*"))
    }

    /// Draws the window. `Some(Some(path))` when something was chosen, `Some(None)`
    /// when cancelled, `None` while it's still open.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Option<PathBuf>> {
        let mut result = None;
        let mut open = true;
        let mut go: Option<PathBuf> = None;
        self.located.clear();
        let mut at: Vec<(String, egui::Rect)> = Vec::new();
        egui::Window::new(self.req.title.clone())
            .id(egui::Id::unique("perox-file-browser"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([720.0, 480.0])
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                // Where: home, Projects, and each folder up to here.
                ui.horizontal_wrapped(|ui| {
                    let home = std::env::var_os("HOME").map(PathBuf::from);
                    if let Some(h) = &home {
                        let r = ui.button("Home");
                        at.push(("files.home".into(), r.rect));
                        if r.clicked() {
                            go = Some(h.clone());
                        }
                    }
                    let r = ui.button("Projects");
                    at.push(("files.projects".into(), r.rect));
                    if r.clicked() {
                        go = Some(default_dir());
                    }
                    // Android: the phone's shared storage, when PeroxIDE may use it
                    // (Settings › Phone storage).
                    for (key, label, p) in shared_places() {
                        let r = ui.button(label);
                        at.push((format!("files.{key}"), r.rect));
                        if r.clicked() {
                            go = Some(p);
                        }
                    }
                    ui.separator();
                    let mut acc = PathBuf::new();
                    for c in self.dir.components() {
                        acc.push(c);
                        let label = c.as_os_str().to_string_lossy();
                        let label = if label == "/" { "/".into() } else { label };
                        if ui.small_button(label.as_ref()).clicked() {
                            go = Some(acc.clone());
                        }
                    }
                });
                ui.separator();
                let mut entries: Vec<(PathBuf, bool)> = std::fs::read_dir(&self.dir)
                    .map(|rd| {
                        rd.flatten()
                            .map(|e| {
                                let p = e.path();
                                let d = p.is_dir();
                                (p, d)
                            })
                            .filter(|(p, _)| {
                                !p.file_name()
                                    .is_some_and(|n| n.to_string_lossy().starts_with('.'))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                entries.retain(|(p, d)| self.shown(p, *d));
                entries.sort_by_key(|(p, d)| {
                    (
                        !*d,
                        p.file_name().map(|n| n.to_string_lossy().to_lowercase()),
                    )
                });
                egui::ScrollArea::vertical()
                    .max_height(ui.available_height() - 90.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(parent) = self.dir.parent()
                            && ui.selectable_label(false, "..").double_clicked()
                        {
                            go = Some(parent.to_owned());
                        }
                        for (p, is_dir) in &entries {
                            let name = p
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            let label = if *is_dir {
                                format!("{name}/")
                            } else {
                                name.clone()
                            };
                            let sel = self.selected.as_deref() == Some(p.as_path());
                            let r = ui.selectable_label(sel, label);
                            at.push((format!("files.entry.{name}"), r.rect));
                            if r.clicked() {
                                self.selected = Some(p.clone());
                                if !*is_dir && self.req.kind == Kind::Save {
                                    self.name = name.clone();
                                }
                            }
                            if r.double_clicked() {
                                if *is_dir {
                                    go = Some(p.clone());
                                } else if self.req.kind == Kind::OpenFile {
                                    result = Some(Some(p.clone()));
                                }
                            }
                        }
                        if entries.is_empty() {
                            ui.weak("(empty)");
                        }
                    });
                ui.separator();
                if self.req.kind == Kind::Save {
                    ui.horizontal(|ui| {
                        ui.label("Name:");
                        let r =
                            ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(320.0));
                        at.push(("files.name".into(), r.rect));
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            result = self.save_choice();
                        }
                    });
                }
                if let Some(nf) = &mut self.new_folder {
                    let mut done = false;
                    ui.horizontal(|ui| {
                        ui.label("New folder:");
                        ui.text_edit_singleline(nf);
                        if ui.button("Create").clicked() {
                            done = true;
                        }
                    });
                    if done {
                        let p = self.dir.join(nf.trim());
                        match std::fs::create_dir(&p) {
                            Ok(()) => go = Some(p),
                            Err(e) => self.error = format!("Couldn't make {}: {e}", p.display()),
                        }
                        self.new_folder = None;
                    }
                }
                if !self.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &self.error);
                }
                ui.horizontal(|ui| {
                    let r = ui.button("New Folder");
                    at.push(("files.new-folder".into(), r.rect));
                    if r.clicked() {
                        self.new_folder = Some(String::new());
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (label, enabled) = match self.req.kind {
                            Kind::OpenFile => {
                                ("Open", self.selected.as_ref().is_some_and(|p| p.is_file()))
                            }
                            Kind::OpenFolder => ("Open This Folder", true),
                            Kind::Save => ("Save", !self.name.trim().is_empty()),
                        };
                        let ok = ui.add_enabled(enabled, egui::Button::new(label));
                        at.push(("files.ok".into(), ok.rect));
                        if ok.clicked() {
                            result = match self.req.kind {
                                Kind::OpenFile => self.selected.clone().map(Some),
                                Kind::OpenFolder => Some(Some(
                                    self.selected
                                        .clone()
                                        .filter(|p| p.is_dir())
                                        .unwrap_or_else(|| self.dir.clone()),
                                )),
                                Kind::Save => self.save_choice(),
                            };
                        }
                        let r = ui.button("Cancel");
                        at.push(("files.cancel".into(), r.rect));
                        if r.clicked() {
                            result = Some(None);
                        }
                    });
                });
            });
        self.located = at;
        if let Some(d) = go {
            self.dir = d;
            self.selected = None;
            self.error.clear();
        }
        if !open {
            result = Some(None);
        }
        result
    }

    fn save_choice(&mut self) -> Option<Option<PathBuf>> {
        let name = self.name.trim();
        if name.is_empty() || name.contains('/') {
            self.error = "Type a name (no `/`).".into();
            return None;
        }
        // A file save gets the filter's extension when none was typed.
        let mut name = name.to_owned();
        if let Some((_, exts)) = self.req.filters.first()
            && let Some(ext) = exts.first()
            && Path::new(&name).extension().is_none()
        {
            name = format!("{name}.{ext}");
        }
        Some(Some(self.dir.join(name)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_gets_the_filters_extension() {
        let mut b = Browser::new(
            Request::new(Kind::Save, "t")
                .dir(std::env::temp_dir())
                .filter("Slint", &["slint"]),
        );
        b.name = "settings_dialog".into();
        let got = b.save_choice().unwrap().unwrap();
        assert_eq!(got.extension().unwrap(), "slint");
        b.name = "a/b".into();
        assert!(b.save_choice().is_none());
    }

    #[test]
    fn its_parts_are_located() {
        let dir = std::env::temp_dir().join(format!("perox-browser-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("apps")).unwrap();
        let mut b = Browser::new(Request::new(Kind::Save, "New app").dir(&dir).file_name("x"));
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 900.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            b.show(ui.ctx());
        });
        out.textures_delta.clear();
        let keys: Vec<&str> = b.located.iter().map(|(k, _)| k.as_str()).collect();
        for k in [
            "files.name",
            "files.ok",
            "files.cancel",
            "files.new-folder",
            "files.entry.apps",
        ] {
            assert!(keys.contains(&k), "{k} in {keys:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn folders_only_when_picking_a_folder() {
        let b = Browser::new(Request::new(Kind::OpenFolder, "t").dir(std::env::temp_dir()));
        assert!(b.shown(Path::new("/x"), true));
        assert!(!b.shown(Path::new("/x.rs"), false));
        let f = Browser::new(Request::new(Kind::OpenFile, "t").filter("Rust", &["rs"]));
        assert!(f.shown(Path::new("/a.rs"), false));
        assert!(!f.shown(Path::new("/a.txt"), false));
    }
}
