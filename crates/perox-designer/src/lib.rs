//! PeroxIDE's form designer for `.slint` files (ADR 0011).
//!
//! The `.slint` text is the only state: every gesture (drop an element, drag it
//! elsewhere, change a property, wire a callback) becomes a minimal [`TextEdit`] that the
//! IDE applies to the open document. So undo, the Source view, git diffs and agents all
//! see the same thing, and hand-written formatting and comments survive.
//!
//! The canvas is drawn by Slint itself ([`preview`]), so what you see is what runs.

// Android's thread_local! expands differently (emulated TLS), and clippy asks for a
// `const` initializer that is already there.
#![cfg_attr(target_os = "android", allow(clippy::missing_const_for_thread_local))]

pub mod actions;
pub mod brush;
pub mod canvas;
pub mod catalog;
pub mod chrome;
pub mod components;
pub mod data;
pub mod drop;
pub mod file_browser;
pub mod free;
pub mod icons;
pub mod keys;
pub mod preview;
pub mod prof;
pub mod ready;
pub mod resources;
pub mod responsive;
pub mod sidebar;
pub mod taborder;
pub mod translations;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align, Color32, DragAndDrop, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    Vec2, vec2,
};
use perox_icons::Icon;
use perox_slint::edit::{self, EditError, TextEdit};
use perox_slint::{Component, Document, Element, Value};

use catalog::{PropKind, PropSpec};

/// The palette's "Children go here": `@children` in a component.
const CHILDREN_SLOT: &str = "@children";

/// Colours of Slint's `Palette` (std-widgets): they follow the style and colour scheme.
const PALETTE_COLORS: &[&str] = &[
    "background",
    "foreground",
    "alternate-background",
    "alternate-foreground",
    "control-background",
    "control-foreground",
    "accent-background",
    "accent-foreground",
    "selection-background",
    "selection-foreground",
    "border",
];

/// A base form: the component and its file.
type Base = (Component, PathBuf);

const DEFAULT_SIZE: Vec2 = Vec2::new(480.0, 320.0);
/// How much a small part (a component, not a window) is enlarged at most on the canvas.
const MAX_PART_ZOOM: f32 = 3.0;
const CANVAS_MARGIN: f32 = 24.0;
const LABEL_WIDTH: f32 = 112.0;
/// The units a length can be written in.
const LENGTH_UNITS: &[&str] = &["px", "%", "phx", "rem", "cm", "mm", "in", "pt"];

/// What the IDE should do after a frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Apply these edits to the document (one undo step).
    Edit(Vec<TextEdit>),
    /// Show the handler `method` of `<form>Handlers` in the code-behind, adding it (with
    /// these Rust parameters) if it's missing.
    OpenHandler {
        /// The component, e.g. `MainWindow` (the trait is `MainWindowHandlers`).
        form: String,
        method: String,
        /// `(name, Rust type)`.
        params: Vec<(String, String)>,
    },
    Undo,
    Redo,
    /// An element was renamed, and these declarations of `form` with it (Slint names,
    /// `(old, new)`): the code-behind's uses should follow (the handler methods,
    /// `get_`/`set_`, `on_`/`invoke_`, a 3D View's `_view()`).
    Renamed {
        form: String,
        callbacks: Vec<(String, String)>,
        properties: Vec<(String, String)>,
    },
}

/// What's being dragged.
#[derive(Debug, Clone)]
enum Drag {
    /// A new element of this kind (a palette entry, or a project component).
    New(String),
    Move(Vec<usize>),
}

type DefCache = (
    u64,
    Option<std::time::Instant>,
    std::collections::HashMap<String, Option<perox_slint::Component>>,
);

#[derive(Debug, Default)]
pub struct Designer {
    /// The parsed source, and its hash.
    doc: Document,
    doc_key: u64,
    /// Project components' definitions by kind, for the source with this hash, read at
    /// this time (a component's own file can change too: kept a second at most). The
    /// inspector asks for them for every property of a component, every frame; read
    /// afresh each time they took a big form's frames to 150 ms.
    defs: std::cell::RefCell<DefCache>,
    /// The component being designed (default: the file's main one).
    pub component: Option<String>,
    pub preview: preview::Preview,
    /// How long an edit that only changes values waits for a pause before the preview
    /// compiles it again (0: at once). The IDE sets it; typing in a field otherwise
    /// compiled the form on every key.
    pub edit_debounce: std::time::Duration,
    /// The frame (egui pass) the designer was last drawn in, and when it was last seen
    /// to be showing (see [`Designer::release_if_hidden`]).
    shown_pass: u64,
    last_shown: Option<std::time::Instant>,
    /// Widget style for the preview (default: this OS's native style).
    pub style: Option<String>,
    /// Preview in the dark colour scheme (default: like the IDE's theme).
    pub dark: Option<bool>,
    /// The selected element's path (`[]` is the root): the primary selection.
    pub selected: Option<Vec<usize>>,
    /// A popup (a drop-down's list, a menu) was open as this frame started.
    popup_open: bool,
    /// More selected elements (Shift- or Cmd-click), besides `selected`.
    pub multi: Vec<Vec<usize>>,
    /// `selected` as of the last frame: a change not made by a modifier-click starts a
    /// new single selection.
    last_selected: Option<Vec<usize>>,
    keep_multi: bool,
    /// What Copy put on the clipboard (`.slint` element source).
    clipboard: String,
    /// Window size while the corner handle is being dragged.
    resize: Option<Vec2>,
    resize_from: Option<Vec2>,
    /// Properties being dragged (inspector numbers, resize handles): previewed live,
    /// written on release. `(path, name, expression)`.
    live: Vec<(Vec<usize>, String, String)>,
    /// Where in the element the pointer grabbed it (free placement keeps that offset).
    grab: Vec2,
    /// The canvas's scale: below 1 when the form is shrunk to fit the room there (a
    /// form wider than the canvas showed only in part), above 1 for a small part enlarged. Screen = form units × zoom.
    pub view_zoom: f32,
    /// How far the form is moved in from the canvas's top-left corner, to the middle.
    canvas_spare: Vec2,
    /// An element being resized by its handles: path, which sides move, start rect
    /// (relative to its parent).
    widget_resize: Option<(Vec<usize>, [i8; 2], Rect)>,
    /// Snap free placement to the grid. On unless turned off.
    snap_off: bool,
    /// The form's breakpoint, when it's responsive (see `responsive`).
    breakpoint: Option<responsive::Breakpoint>,
    /// The window size being previewed and edited for.
    size: responsive::Size,
    /// Inspector text fields while they're being edited.
    buffers: HashMap<String, String>,
    palette_filter: String,
    /// The inspector key of a shortcut field waiting for a key press.
    recording: Option<String>,
    /// A property being bound to an expression (its row's bind button): its editor is
    /// an expression field until one is written.
    binding: Option<(Vec<usize>, String)>,
    /// An inspector field to give the keyboard to when it's next drawn.
    focus_next: Option<String>,
    /// The `.slint` file being designed (images and fonts are relative to its folder).
    file: PathBuf,
    /// Images in the form's folder, and when they were listed.
    images: Option<(std::time::Instant, Vec<String>)>,
    /// Extra properties for the element a palette drag will add (an image's `source`).
    drag_extra: Vec<(String, String)>,
    /// An import to add along with the property edit being applied: a font file
    /// (`(None, "fonts/X.ttf")`) or a name (`(Some("Palette"), "std-widgets.slint")`).
    pending_import: Option<(Option<String>, String)>,
    /// PeroxIDE's own Open window (Android), open for an inspector field: its key
    /// (`[path]/property`, or `#database`), what it's for (`images`, `fonts`,
    /// `database`), and the window.
    resource_pick: Option<(String, String, file_browser::Browser)>,
    /// Its answer, for the field with that key to take on its next frame.
    resource_answer: Option<(String, std::path::PathBuf)>,
    /// The icon library's window, open for an inspector field: its key and the search.
    icon_pick: Option<(String, String)>,
    /// The icon chosen there (its path beside the form), for that field's next frame.
    icon_answer: Option<(String, String)>,
    /// The Translations window.
    pub translations: translations::Editor,
    /// The component the designed one inherits, if it's one of ours, and when it was
    /// looked up.
    base: Option<(std::time::Instant, u64, Option<Base>)>,
    /// Bound queries' results, for showing data while designing.
    data_cache: data::Cache,
    /// What the last Run in the Data section gave.
    data_status: Option<String>,
    /// Project and library components for the palette, and when they were listed.
    offers: Option<(std::time::Instant, Vec<components::Offer>)>,
    /// Number the focusable widgets in tab order on the canvas.
    pub show_tab_order: bool,
    /// Preview the form in this language (`None`: as written).
    pub preview_lang: Option<String>,
    /// The app's style settings, and when they were read.
    app_ui: Option<(std::time::Instant, perox_slint::project::UiSettings)>,
    /// The last edit that couldn't be made.
    pub error: Option<String>,
    /// Where things were drawn last frame (for tests and agents).
    pub layout: DrawnLayout,
    /// A property row to scroll into view in the inspector, once (designer.reveal_property).
    pub reveal_prop: Option<String>,
    /// Where each element is in the preview (relative to the form's top left), and what
    /// that was worked out for: asking the interpreter for every element on every frame
    /// took most of the designer's frame time.
    element_rects: Option<(u64, ElementRects)>,
}

/// Each element's path and where it was drawn.
type ElementRects = Vec<(Vec<usize>, Rect)>;

/// Screen rects from the last frame.
#[derive(Debug, Default, Clone)]
pub struct DrawnLayout {
    /// Every element on the canvas that's showing, parents first.
    pub elements: Vec<(Vec<usize>, Rect)>,
    pub palette: Vec<(&'static str, Rect)>,
    /// Non-visual elements in the component tray.
    pub tray: Vec<(Vec<usize>, Rect)>,
    /// The project's images in the palette (paths relative to the form).
    pub images: Vec<(String, Rect)>,
    /// Project and library components in the palette.
    pub components: Vec<(String, Rect)>,
    /// The window frame, title bar included.
    pub window: Option<Rect>,
    /// The selected element's property rows in the inspector, by property name.
    pub props: Vec<(String, Rect)>,
    /// The inspector's fields: a property's value editor (by its name), its "use from
    /// code" toggle (`expose.<name>`) and reset button (`reset.<name>`), the Name
    /// (`#id`), Repeat / if (`#header`), Action (`#action`) and New action
    /// (`#new-action`) fields, and each declared property's remove button
    /// (`#decl-remove.<name>`).
    pub fields: Vec<(String, Rect)>,
    /// A drop-down's choices while it's open (in `fields` too once the inspector is
    /// drawn): kept apart, as they're in a popup, not clipped by the inspector.
    pub choices: Vec<(String, Rect)>,
    /// The panels: palette, objects, properties, and the canvas between them.
    pub panels: Vec<(&'static str, Rect)>,
    /// The Objects tree's rows that are showing, by element path.
    pub objects: Vec<(Vec<usize>, Rect)>,
    /// The inspector's buttons that add a part (Add menu, Add item…), by the kind added.
    pub adds: Vec<(&'static str, Rect)>,
    /// The toolbar's size buttons: `size.wide`, `size.compact`, or `size.make` (Make
    /// responsive) on a form that isn't.
    pub sizes: Vec<(String, Rect)>,
    /// The selection the Objects tree last scrolled to.
    tree_shown: Option<Vec<usize>>,
}

fn hash(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

impl Designer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Frees the live preview once the designer hasn't been drawn for `after` (its tab
    /// is behind another, or the file shows as text): each one holds a running copy of
    /// the form and its picture, tens of megabytes. Drawing it again rebuilds it. Returns
    /// how long until it would be freed, if it's still held and not yet due.
    /// `pass` is the current egui pass: drawn in the one before, it's still showing
    /// (however long the IDE sat idle in between).
    pub fn release_if_hidden(
        &mut self,
        pass: u64,
        after: std::time::Duration,
    ) -> Option<std::time::Duration> {
        if !self.preview.is_built() {
            return None;
        }
        if self.shown_pass + 1 >= pass {
            self.last_shown = Some(std::time::Instant::now());
            return Some(after);
        }
        let hidden = self.last_shown.map_or(after, |t| t.elapsed());
        if hidden >= after {
            self.preview.release();
            self.element_rects = None;
            None
        } else {
            Some(after - hidden)
        }
    }

    /// The document as the designer last saw it.
    pub fn document(&self) -> &Document {
        &self.doc
    }

    /// The component being designed.
    pub fn current(&self) -> Option<&Component> {
        match &self.component {
            Some(name) => self.doc.component(name),
            None => self.doc.main_component().map(|i| &self.doc.components[i]),
        }
    }

    /// Its name.
    pub fn component_name(&self) -> String {
        self.current().map(|c| c.name.clone()).unwrap_or_default()
    }

    fn element(&self, path: &[usize]) -> Option<&Element> {
        self.current()?.at(path)
    }

    /// The style the preview uses: picked in the toolbar, else the app's, else this OS's.
    pub fn style(&self) -> String {
        self.style
            .clone()
            .or_else(|| self.app_ui().style)
            .unwrap_or_else(|| preview::native_style().into())
    }

    /// The app's style and colour scheme (`slint-project.json`), as last read.
    pub fn app_ui(&self) -> perox_slint::project::UiSettings {
        self.app_ui
            .as_ref()
            .map(|(_, s)| s.clone())
            .unwrap_or_default()
    }

    /// Re-reads the app's style settings every few seconds (they can change on disk).
    fn refresh_app_ui(&mut self) {
        let fresh = self
            .app_ui
            .as_ref()
            .is_some_and(|(t, _)| t.elapsed() < std::time::Duration::from_secs(3));
        if !fresh {
            let s = perox_slint::project::settings_for(&self.form_dir());
            self.app_ui = Some((std::time::Instant::now(), s));
        }
    }

    /// Sets the app's style and colour scheme in `slint-project.json` (made next to the
    /// form if there's none), and previews them.
    pub fn set_app_ui(&mut self, s: &perox_slint::project::UiSettings) -> std::io::Result<PathBuf> {
        let file = perox_slint::project::find(&self.form_dir())
            .unwrap_or_else(|| self.form_dir().join(perox_slint::project::FILE_NAME));
        let old = std::fs::read_to_string(&file).unwrap_or_default();
        std::fs::write(&file, perox_slint::project::write(&old, s))?;
        self.app_ui = Some((std::time::Instant::now(), s.clone()));
        self.style = None;
        self.dark = None;
        Ok(file)
    }

    /// Dark preview: toggled in the toolbar, else the app's fixed scheme, else the IDE's.
    fn preview_dark(&self, ide_dark: bool) -> bool {
        self.dark
            .unwrap_or_else(|| match self.app_ui().color_scheme.as_deref() {
                Some("dark") => true,
                Some("light") => false,
                _ => ide_dark,
            })
    }

    fn sync(&mut self, source: &str) {
        let key = hash(source);
        if key != self.doc_key {
            self.doc = perox_slint::parse(source);
            self.doc_key = key;
        }
        if let Some(name) = &self.component
            && self.doc.component(name).is_none()
        {
            self.component = None;
        }
        if let Some(sel) = &self.selected
            && self.element(sel).is_none()
        {
            self.selected = None;
        }
        self.breakpoint = self
            .current()
            .and_then(|c| responsive::breakpoint(source, c));
    }

    /// The form's breakpoint, when it's responsive.
    /// Opens an inspector section that holds the property to reveal (designer.reveal_property).
    fn reveals(&self, props: &[PropSpec]) -> Option<bool> {
        let name = self.reveal_prop.as_deref()?;
        props.iter().any(|p| p.name == name).then_some(true)
    }

    pub fn breakpoint(&self) -> Option<&responsive::Breakpoint> {
        self.breakpoint.as_ref()
    }

    /// The size being previewed and edited for (always wide for a form that isn't
    /// responsive).
    pub fn size(&self) -> responsive::Size {
        if self.breakpoint.is_some() {
            self.size
        } else {
            responsive::Size::Wide
        }
    }

    /// Previews and edits for one size (no effect on a form that isn't responsive).
    pub fn set_size(&mut self, size: responsive::Size) {
        if self.breakpoint.is_some() {
            self.size = size;
        }
    }

    fn sizes_ui(&mut self, ui: &mut egui::Ui, source: &str, actions: &mut Vec<Action>) {
        use responsive::Size;
        self.layout.sizes.clear();
        match self.breakpoint.clone() {
            Some(bp) => {
                let at = match bp.below {
                    Some(b) => format!("{} px", b),
                    None => "the size the form using it says".into(),
                };
                for (size, icon, tip) in [
                    (
                        Size::Wide,
                        Icon::Monitor,
                        format!(
                            "Wide: the form at {at} and up. Changes here apply to every size, unless changed for compact."
                        ),
                    ),
                    (
                        Size::Compact,
                        Icon::Smartphone,
                        format!(
                            "Compact: the form below {at} (root.{}). Changes here apply only there.",
                            bp.prop
                        ),
                    ),
                ] {
                    let on = self.size() == size;
                    let r = ui
                        .add(
                            egui::Button::image(if on { icon.image(ui) } else { icon.faded(ui) })
                                .selected(on),
                        )
                        .on_hover_text(tip);
                    self.layout
                        .sizes
                        .push((format!("size.{size:?}").to_lowercase(), r.rect));
                    if r.clicked() {
                        self.size = size;
                    }
                }
            }
            None => {
                let r = ui
                    .add(egui::Button::image(Icon::Smartphone.faded(ui)))
                    .on_hover_text("Make responsive: design how the form looks below 720 px wide (a phone, a narrow window) as well");
                self.layout.sizes.push(("size.make".into(), r.rect));
                if r.clicked()
                    && let Some(c) = self.current()
                {
                    let name = c.name.clone();
                    let value = responsive::declaration_value(responsive::DEFAULT_BELOW);
                    self.apply(
                        actions,
                        edit::declare_property(
                            source,
                            &name,
                            "out",
                            responsive::PROP,
                            "bool",
                            Some(&value),
                        ),
                    );
                    self.size = Size::Compact;
                }
            }
        }
    }

    /// Draw the whole designer (palette, canvas, tree, inspector) for `source`, the text
    /// of the `.slint` file at `path` (used to resolve its imports).
    /// A project or library component's definition (cached: see `defs`).
    fn definition(&self, source: &str, kind: &str) -> Option<perox_slint::Component> {
        let mut cache = self.defs.borrow_mut();
        let fresh = cache.0 == self.doc_key
            && cache
                .1
                .is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(1));
        if !fresh {
            *cache = (
                self.doc_key,
                Some(std::time::Instant::now()),
                Default::default(),
            );
        }
        cache
            .2
            .entry(kind.to_owned())
            .or_insert_with(|| components::definition(&self.file, source, kind))
            .clone()
    }

    pub fn show(&mut self, ui: &mut egui::Ui, source: &str, path: &Path) -> Vec<Action> {
        let _whole = prof::scope("designer (all)");
        self.last_shown = Some(std::time::Instant::now());
        // As the frame starts: a drop-down open now closes on this frame's Escape.
        self.popup_open = ui.ctx().any_popup_open() || egui::Popup::is_any_open(ui.ctx());
        if let Some((key, _, b)) = &mut self.resource_pick
            && let Some(answer) = b.show(ui.ctx())
        {
            let key = key.clone();
            self.resource_pick = None;
            if let Some(file) = answer {
                self.resource_answer = Some((key, file));
            }
        }
        self.icon_window(ui.ctx());
        self.shown_pass = ui.ctx().cumulative_pass_nr();
        {
            let _s = prof::scope("sync (parse when changed)");
            self.sync(source);
        }
        if self.file != path {
            self.file = path.to_owned();
            self.images = None;
            self.app_ui = None;
        }
        self.refresh_app_ui();
        if DragAndDrop::payload::<Drag>(ui.ctx()).is_none() {
            self.drag_extra.clear();
        }
        let mut actions = Vec::new();
        let base = ui.scope_id().with("designer");

        // The widgets library and the Objects/properties sidebar each collapse to a
        // strip (sidebar.rs); their open widths are kept under their own ids.
        let ctx = ui.ctx().clone();
        // A side panel can be dragged wider, but not over the canvas: a row wider than
        // the panel (a long value, a field sized to the room left) would widen it a
        // little every frame until the form was squeezed out.
        let widest = (ui.available_width() * 0.55).max(sidebar::STRIP + 120.0);
        if sidebar::collapsed(&ctx, sidebar::WIDGETS) {
            egui::Panel::left(base.with("palette-collapsed"))
                .resizable(false)
                .exact_size(sidebar::STRIP)
                .show(ui, |ui| sidebar::strip(ui, sidebar::WIDGETS, true));
        } else {
            egui::Panel::left(base.with("palette"))
                .resizable(true)
                .default_size(160.0)
                .max_size(widest)
                .show(ui, |ui| {
                    let _s = prof::scope("palette");
                    ui.horizontal(|ui| {
                        ui.weak("Widgets");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            sidebar::collapse_button(ui, sidebar::WIDGETS, true)
                        });
                    });
                    self.palette(ui, source, &mut actions)
                });
        }
        if sidebar::collapsed(&ctx, sidebar::OBJECTS) {
            egui::Panel::right(base.with("inspector-collapsed"))
                .resizable(false)
                .exact_size(sidebar::STRIP)
                .show(ui, |ui| sidebar::strip(ui, sidebar::OBJECTS, false));
        } else {
            egui::Panel::right(base.with("inspector"))
                .resizable(true)
                .default_size(300.0)
                .max_size(widest)
                .show(ui, |ui| {
                    // Scroll bars beside the rows, not over them: a floating bar covered
                    // the reset buttons at the rows' right ends.
                    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.strong("Objects");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            sidebar::collapse_button(ui, sidebar::OBJECTS, false)
                        });
                    });
                    // Up and down only: a row too long for the panel is cut short
                    // (tree_node). One that didn't fit widened the panel to its limit,
                    // squeezing the canvas; scrolling sideways slid the shallow rows out
                    // of sight.
                    egui::ScrollArea::vertical()
                        .id_salt("objects")
                        .max_height(ui.available_height() * 0.45)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let _s = prof::scope("object tree");
                            self.object_tree(ui, source, &mut actions)
                        });
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("inspector")
                        .auto_shrink(false)
                        .show(ui, |ui| {
                            let _s = prof::scope("inspector");
                            self.inspector(ui, source, &mut actions);
                            // Where each field can be clicked: its part in sight (a row
                            // wider than the panel has its last button cut off). One
                            // scrolled out of sight below is a line just under the panel,
                            // so a reader knows to scroll down to it, not up; one above is
                            // left out (looked for upwards).
                            let clip = ui.clip_rect();
                            self.layout.fields.retain_mut(|(_, r)| {
                                let seen = r.intersect(clip);
                                if seen.width() >= 0.0 && seen.height() > 0.0 {
                                    *r = seen;
                                    true
                                } else if r.top() >= clip.bottom() {
                                    let x = r.x_range().intersection(clip.x_range());
                                    *r = Rect::from_x_y_ranges(
                                        x,
                                        egui::Rangef::point(clip.bottom() + 2.0),
                                    );
                                    true
                                } else {
                                    false
                                }
                            });
                            let choices = std::mem::take(&mut self.layout.choices);
                            self.layout.fields.extend(choices);
                        });
                });
        }
        egui::CentralPanel::default().show(ui, |ui| {
            {
                let _s = prof::scope("toolbar + tray");
                self.toolbar(ui, source, &mut actions);
                self.tray(ui, base);
            }
            let _s = prof::scope("canvas (all)");
            self.canvas(ui, source, path, &mut actions);
        });
        self.translations.show(ui.ctx());
        self.keyboard(ui, source, &mut actions);
        self.drag_preview(ui);
        if self.selected != self.last_selected && !self.keep_multi {
            self.multi.clear();
        }
        self.keep_multi = false;
        self.last_selected = self.selected.clone();
        actions
    }

    /// Everything selected, primary first, without elements whose parent is also
    /// selected.
    pub fn selection(&self) -> Vec<Vec<usize>> {
        let mut all: Vec<Vec<usize>> = self.selected.iter().cloned().collect();
        for p in &self.multi {
            if !all.contains(p) && self.element(p).is_some() {
                all.push(p.clone());
            }
        }
        let snapshot = all.clone();
        all.retain(|p| !snapshot.iter().any(|q| q != p && p.starts_with(q)));
        all
    }

    /// Shift/Cmd-click: add `p` to the selection, or take it out.
    fn toggle(&mut self, p: Vec<usize>) {
        self.keep_multi = true;
        if self.selected.as_ref() == Some(&p) {
            self.selected = if self.multi.is_empty() {
                None
            } else {
                Some(self.multi.remove(0))
            };
        } else if let Some(i) = self.multi.iter().position(|q| *q == p) {
            self.multi.remove(i);
        } else if let Some(old) = self.selected.replace(p) {
            self.multi.insert(0, old);
        }
    }

    fn apply(
        &mut self,
        actions: &mut Vec<Action>,
        result: Result<Vec<TextEdit>, EditError>,
    ) -> bool {
        match result {
            Ok(edits) if edits.is_empty() => false,
            Ok(edits) => {
                self.error = None;
                actions.push(Action::Edit(edits));
                true
            }
            Err(e) => {
                self.error = Some(e.to_string());
                false
            }
        }
    }

    /// Apply a multi-step result (the final text) as one edit.
    fn apply_text(
        &mut self,
        actions: &mut Vec<Action>,
        source: &str,
        result: Result<String, EditError>,
    ) -> bool {
        let edits = result.map(|new| edit::diff(source, &new));
        self.apply(actions, edits)
    }

    // ---- palette ----

    fn palette(&mut self, ui: &mut egui::Ui, source: &str, actions: &mut Vec<Action>) {
        self.layout.panels.retain(|(n, _)| *n != "palette");
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.palette_filter)
                .hint_text("Filter")
                .desired_width(f32::INFINITY),
        );
        let filter = self.palette_filter.to_lowercase();
        self.layout.palette.clear();
        self.layout.components.clear();
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                // The list's visible part (not the filter above it), for view.locate.
                let seen = ui.clip_rect();
                self.layout.panels.push(("palette", seen));
                for (title, group) in [
                    ("Layouts", catalog::Group::Layout),
                    ("Containers", catalog::Group::Container),
                    ("Widgets", catalog::Group::Widget),
                    ("Menus", catalog::Group::Menu),
                    ("Non-visual", catalog::Group::NonVisual),
                ] {
                    ui.add_space(6.0);
                    ui.label(RichText::new(title).small().weak());
                    for k in catalog::KINDS.iter().filter(|k| k.group == group) {
                        if !filter.is_empty() && !k.name.to_lowercase().contains(&filter) {
                            continue;
                        }
                        let r = palette_row(ui, k.icon, k.name);
                        // Where it can be grabbed: its part in sight, when that's most.
                        let shown = seen.intersect(r.rect);
                        if shown.is_positive() && shown.height() >= r.rect.height() * 0.5 {
                            self.layout.palette.push((k.name, shown));
                        }
                        if r.drag_started() {
                            DragAndDrop::set_payload(ui.ctx(), Drag::New(k.name.to_owned()));
                        }
                        if r.double_clicked() {
                            self.insert_at_selection(source, k.name, actions);
                        }
                        r.on_hover_text(
                            "Drag onto the form, or double-click to add to the selection",
                        );
                    }
                }
                let own_nav = self.component_offers(source).iter().any(ready::is_own_nav);
                ui.add_space(6.0);
                ui.label(RichText::new("Responsive").small().weak()).on_hover_text(
                    "Ready-made pieces that change with the window's width",
                );
                for (name, icon, help) in [
                    (
                        ready::NAV,
                        Icon::PanelLeftOpen,
                        "Navigation: a sidebar on a wide window, a tab bar or menu on a narrow one. Adds parts/adaptive_nav.slint to the project.",
                    ),
                    (
                        ready::MASTER_DETAIL,
                        Icon::Columns3,
                        "A list beside its details; on a narrow window one at a time, with Back",
                    ),
                ] {
                    if !filter.is_empty() && !name.to_lowercase().contains(&filter) {
                        continue;
                    }
                    // The project has its own of that name: it's under This project.
                    if name == ready::NAV && own_nav {
                        continue;
                    }
                    let r = palette_row(ui, icon, name);
                    let shown = seen.intersect(r.rect);
                    if shown.is_positive() && shown.height() >= r.rect.height() * 0.5 {
                        self.layout.palette.push((name, shown));
                    }
                    if r.drag_started() {
                        DragAndDrop::set_payload(ui.ctx(), Drag::New(name.to_owned()));
                    }
                    if r.double_clicked() {
                        self.insert_at_selection(source, name, actions);
                    }
                    r.on_hover_text(help);
                }
                // Designing a component (not a window): where forms' elements go.
                if self.current().is_some_and(|c| !c.is_window() && c.children_slot().is_none())
                    && (filter.is_empty() || "children".contains(&filter))
                {
                    ui.add_space(6.0);
                    ui.label(RichText::new("This component").small().weak());
                    let r = palette_row(ui, Icon::SquareDashed, "Children go here");
                    self.layout.palette.push((CHILDREN_SLOT, r.rect));
                    if r.drag_started() {
                        DragAndDrop::set_payload(ui.ctx(), Drag::New(CHILDREN_SLOT.to_owned()));
                    }
                    if r.double_clicked() {
                        self.insert_at_selection(source, CHILDREN_SLOT, actions);
                    }
                    r.on_hover_text("@children: where the elements a form puts inside this component go");
                }
                let offers = self.component_offers(source);
                let mut group = String::new();
                // The navigation's under Responsive already (unless it's the project's own).
                for o in offers
                    .into_iter()
                    .filter(|o| o.name != ready::NAV || ready::is_own_nav(o))
                {
                    if !filter.is_empty() && !o.name.to_lowercase().contains(&filter) {
                        continue;
                    }
                    if o.group != group {
                        group = o.group.clone();
                        ui.add_space(6.0);
                        let title = if group == "Project" {
                            "This project".to_owned()
                        } else {
                            format!("Library @{group}")
                        };
                        ui.label(RichText::new(title).small().weak()).on_hover_text(
                            "Components written in .slint: this project's own, and its libraries (library-paths in ui/slint-project.json)",
                        );
                    }
                    let r = palette_row(ui, Icon::Puzzle, &o.name);
                    self.layout.components.push((o.name.clone(), r.rect));
                    if r.drag_started() {
                        DragAndDrop::set_payload(ui.ctx(), Drag::New(o.name.clone()));
                    }
                    if r.double_clicked() {
                        self.insert_at_selection(source, &o.name, actions);
                    }
                    r.on_hover_text(match &o.from {
                        Some(f) => format!("import {{ {} }} from \"{f}\";", o.name),
                        None => "In this file".to_owned(),
                    });
                }
                let images = self.project_images();
                self.layout.images.clear();
                if !images.is_empty() {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Images").small().weak())
                        .on_hover_text("Images in this form's folder. Drag one onto the form.");
                    for rel in images {
                        let name = rel.rsplit('/').next().unwrap_or(&rel).to_owned();
                        if !filter.is_empty() && !name.to_lowercase().contains(&filter) {
                            continue;
                        }
                        let r = palette_row(ui, Icon::FileImage, &name);
                        self.layout.images.push((rel.clone(), r.rect));
                        if r.drag_started() {
                            DragAndDrop::set_payload(ui.ctx(), Drag::New("Image".to_owned()));
                            self.drag_extra = vec![("source".into(), resources::image_url(&rel))];
                        }
                        if r.double_clicked() {
                            self.drag_extra = vec![("source".into(), resources::image_url(&rel))];
                            self.insert_at_selection(source, "Image", actions);
                        }
                        r.on_hover_ui(|ui| {
                            ui.label(&rel);
                            let full = self.form_dir().join(&rel);
                            ui.add(
                                egui::Image::new(format!("file://{}", full.display()))
                                    .max_size(vec2(160.0, 120.0)),
                            );
                        });
                    }
                }
            });
    }

    /// The project's and its libraries' components, listed again every few seconds.
    fn component_offers(&mut self, source: &str) -> Vec<components::Offer> {
        let fresh = self
            .offers
            .as_ref()
            .is_some_and(|(t, _)| t.elapsed() < std::time::Duration::from_secs(3));
        if !fresh {
            let dir = self.form_dir();
            let list = if dir.as_os_str().is_empty() {
                Vec::new()
            } else {
                let (ui, _) = translations::location(&dir);
                components::offers(&self.file, source, &self.component_name(), &ui)
            };
            catalog::set_custom_containers(
                list.iter()
                    .filter_map(|o| Some((o.name.clone(), o.slot.clone()?)))
                    .collect(),
            );
            self.offers = Some((std::time::Instant::now(), list));
        }
        self.offers
            .as_ref()
            .map(|(_, l)| l.clone())
            .unwrap_or_default()
    }

    /// The folder of the `.slint` file being designed.
    fn form_dir(&self) -> PathBuf {
        self.file
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default()
    }

    /// Images in the form's folder, listed again every few seconds.
    fn project_images(&mut self) -> Vec<String> {
        let fresh = self
            .images
            .as_ref()
            .is_some_and(|(t, _)| t.elapsed() < std::time::Duration::from_secs(3));
        if !fresh {
            let dir = self.form_dir();
            let list = if dir.as_os_str().is_empty() {
                Vec::new()
            } else {
                resources::images(&dir)
            };
            self.images = Some((std::time::Instant::now(), list));
        }
        self.images
            .as_ref()
            .map(|(_, l)| l.clone())
            .unwrap_or_default()
    }

    /// Double-click in the palette: into the selected container, else after the selected
    /// element, else into the root's single layout.
    fn insert_at_selection(&mut self, source: &str, kind: &str, actions: &mut Vec<Action>) {
        if catalog::is_non_visual(kind) {
            self.add(source, kind, &[], usize::MAX, &[], actions);
            return;
        }
        let Some(c) = self.current() else { return };
        let mut sel = self.selected.clone().unwrap_or_default();
        let visual: Vec<usize> = (0..c.root.children.len())
            .filter(|&i| catalog::has_geometry(&c.root.children[i].kind))
            .collect();
        if sel.is_empty()
            && visual.len() == 1
            && catalog::accepts(&c.root.children[visual[0]].kind, kind)
        {
            sel = vec![visual[0]];
        }
        let (parent, index) = match c.at(&sel) {
            Some(el) if catalog::accepts(&el.kind, kind) => (sel.clone(), el.children.len()),
            Some(_) if !sel.is_empty() => {
                let mut parent = sel.clone();
                let last = parent.pop().unwrap_or(0);
                (parent, last + 1)
            }
            _ => return,
        };
        if c.at(&parent)
            .is_some_and(|p| catalog::accepts(&p.kind, kind))
        {
            self.add(source, kind, &parent, index, &[], actions);
        } else {
            self.error = Some(format!("A {kind} can't go there"));
        }
    }

    /// Adds a new element (with the catalog's defaults plus `extra`), importing its type
    /// if needed, and selects it.
    fn add(
        &mut self,
        source: &str,
        kind: &str,
        parent: &[usize],
        index: usize,
        extra: &[(String, String)],
        actions: &mut Vec<Action>,
    ) {
        let own = kind == ready::NAV && self.component_offers(source).iter().any(ready::is_own_nav);
        let Some(c) = self.current() else { return };
        let comp = c.name.clone();
        if kind == CHILDREN_SLOT {
            let r = edit::add_children_slot(source, &comp, parent, index);
            self.apply(actions, r);
            return;
        }
        if ready::is_ready(kind) && !own {
            self.add_ready(source, kind, parent, index, actions);
            return;
        }
        // Non-visual elements live at the top of the root: the menu bar first, then
        // timers, before anything drawn.
        let (parent, index) = if catalog::is_non_visual(kind) {
            if kind == "MenuBar"
                && (c.root.kind != "Window" || c.root.children.iter().any(|e| e.kind == "MenuBar"))
            {
                self.error = Some(if c.root.kind == "Window" {
                    "This window already has a menu bar".into()
                } else {
                    "Only a Window can have a menu bar".into()
                });
                return;
            }
            let lead = c
                .root
                .children
                .iter()
                .take_while(|e| catalog::is_non_visual(&e.kind))
                .count();
            (&[][..], if kind == "MenuBar" { 0 } else { lead })
        } else {
            (parent, index)
        };
        let mut props = catalog::defaults(kind);
        props.extend_from_slice(extra);
        if kind == "Image" {
            props.extend(self.drag_extra.iter().cloned());
        }
        // Into a row or column, a widget with no size of its own starts at one, along the
        // layout: else it's squeezed to nothing there, out of sight and out of reach.
        if let Some(p) = c.at(parent)
            && matches!(
                p.kind.as_str(),
                "VerticalBox"
                    | "HorizontalBox"
                    | "VerticalLayout"
                    | "HorizontalLayout"
                    | "FlexboxLayout"
            )
            && !props.iter().any(|(k, _)| k == "source")
            && let Some((w, h)) = catalog::layout_default_size(kind)
        {
            props.push(if catalog::is_horizontal(&p.kind) {
                ("preferred-width".into(), format!("{w}px"))
            } else {
                ("preferred-height".into(), format!("{h}px"))
            });
        }
        let template_kind = kind;
        let (kind, id) = match catalog::template(kind) {
            Some((real, name)) => (
                real,
                Some(if c.find(name).is_none() {
                    name.to_owned()
                } else {
                    unique_id(c, name)
                }),
            ),
            None => (
                kind,
                catalog::wants_id(kind).then(|| unique_id(c, &catalog::snake(kind))),
            ),
        };
        let count = c.at(parent).map_or(0, |p| p.children.len());
        let import_from = self
            .offers
            .as_ref()
            .and_then(|(_, l)| l.iter().find(|o| o.name == kind))
            .and_then(|o| o.from.clone());
        let canvas = template_kind == "Canvas";
        let view3d = template_kind == "View3D";
        let mut work = source.to_owned();
        let result = free::step(
            &mut work,
            edit::add_element(source, &comp, parent, index, kind, id.as_deref(), &props),
        )
        .and_then(|()| {
            free::import(&mut work, kind);
            if let Some(from) = &import_from {
                let e = edit::ensure_import(&work, kind, from);
                work = edit::apply(&work, &e);
            }
            match (&id, canvas, view3d) {
                (Some(id), true, _) => canvas::wire(&work, &comp, id),
                (Some(id), _, true) => canvas::wire_view3d(&work, &comp, id),
                _ => Ok(work),
            }
        });
        if self.apply_text(actions, source, result) {
            let mut path = parent.to_vec();
            path.push(index.min(count));
            self.selected = Some(path);
        }
    }

    /// Adds a ready-made responsive piece (see [`ready`]) and selects it.
    fn add_ready(
        &mut self,
        source: &str,
        kind: &str,
        parent: &[usize],
        index: usize,
        actions: &mut Vec<Action>,
    ) {
        let dir = self.form_dir();
        let comp = self.component_name();
        let bp = self.breakpoint.clone();
        match ready::add(source, &comp, parent, index, kind, &dir, bp.as_ref()) {
            Ok((work, path)) => {
                if self.apply_text(actions, source, Ok(work)) {
                    self.selected = Some(path);
                    // List the new part in the palette.
                    self.offers = None;
                }
            }
            Err(e) => self.error = Some(e),
        }
    }

    // ---- toolbar and keys ----

    fn toolbar(&mut self, ui: &mut egui::Ui, source: &str, actions: &mut Vec<Action>) {
        ui.horizontal_wrapped(|ui| {
            if icon_button(ui, Icon::Undo2, "Undo (Cmd+Z)").clicked() {
                actions.push(Action::Undo);
            }
            if icon_button(ui, Icon::Redo2, "Redo (Shift+Cmd+Z)").clicked() {
                actions.push(Action::Redo);
            }
            ui.separator();
            let can_delete = self.selected.as_ref().is_some_and(|s| !s.is_empty());
            if ui
                .add_enabled_ui(can_delete, |ui| icon_button(ui, Icon::Trash2, "Delete (Del)"))
                .inner
                .clicked()
            {
                self.delete_selected(source, actions);
            }
            ui.separator();
            let sel = self.selected.clone().unwrap_or_default();
            let (can_break, can_lay_out) = self
                .current()
                .map(|c| (free::can_break(c, &sel), free::can_lay_out(c, &sel)))
                .unwrap_or_default();
            if ui
                .add_enabled_ui(can_break, |ui| {
                    icon_button(ui, Icon::Ungroup, "Break layout: place the children freely, where they are")
                })
                .inner
                .clicked()
            {
                self.relayout(source, None, actions);
            }
            for (dir, icon, tip) in [
                (free::Direction::Vertical, Icon::Rows3, "Lay out vertically"),
                (free::Direction::Horizontal, Icon::Columns3, "Lay out horizontally"),
                (free::Direction::Grid, Icon::Grid3x3, "Lay out in a grid"),
            ] {
                if ui
                    .add_enabled_ui(can_lay_out, |ui| icon_button(ui, icon, tip))
                    .inner
                    .clicked()
                {
                    self.relayout(source, Some(dir), actions);
                }
            }
            let snap = egui::Button::image(Icon::Magnet.image(ui))
                .selected(!self.snap_off)
                .frame(false);
            if ui
                .add(snap)
                .on_hover_text("Snap free placement to the grid (8 px)")
                .clicked()
            {
                self.snap_off = !self.snap_off;
            }
            ui.separator();
            let selection = self.selection();
            let can_align = selection.len() >= 2
                && self
                    .current()
                    .is_some_and(|c| free::common_free_parent(c, &selection).is_some());
            for (how, icon, tip, min) in [
                (free::Arrange::Left, Icon::AlignStartVertical, "Align left edges (to the first selected)", 2),
                (free::Arrange::CenterH, Icon::AlignCenterVertical, "Align centres horizontally", 2),
                (free::Arrange::Right, Icon::AlignEndVertical, "Align right edges", 2),
                (free::Arrange::Top, Icon::AlignStartHorizontal, "Align top edges", 2),
                (free::Arrange::CenterV, Icon::AlignCenterHorizontal, "Align centres vertically", 2),
                (free::Arrange::Bottom, Icon::AlignEndHorizontal, "Align bottom edges", 2),
                (free::Arrange::DistributeH, Icon::AlignHorizontalDistributeCenter, "Space evenly across", 3),
                (free::Arrange::DistributeV, Icon::AlignVerticalDistributeCenter, "Space evenly down", 3),
            ] {
                let enabled = can_align && selection.len() >= min;
                let tip = format!("{tip}. Shift-click to select several freely placed elements.");
                if ui
                    .add_enabled_ui(enabled, |ui| icon_button(ui, icon, &tip))
                    .inner
                    .clicked()
                {
                    let rects = self.layout.elements.clone();
                    let comp = self.component_name();
                    let result = free::arrange(source, &comp, free::Drawn { rects: &rects }, &selection, how);
                    self.keep_multi = true;
                    self.apply_text(actions, source, result);
                }
            }
            ui.separator();
            // Style and component pickers.
            let style = self.style();
            egui::ComboBox::from_id_salt("designer_style")
                .selected_text(&style)
                .width(90.0)
                .show_ui(ui, |ui| {
                    for s in preview::STYLES {
                        let label = if *s == preview::native_style() {
                            format!("{s} (native)")
                        } else {
                            (*s).to_owned()
                        };
                        if ui.selectable_label(style == *s, label).clicked() {
                            self.style = Some((*s).to_owned());
                        }
                    }
                })
                .response
                .on_hover_text("Widget style for the preview (try others here). What the app uses is set in App Style.");
            let dark = self.preview_dark(ui.visuals().dark_mode);
            let (icon, tip) = if dark {
                (Icon::Moon, "Previewing the dark scheme. Click for light.")
            } else {
                (Icon::Sun, "Previewing the light scheme. Click for dark.")
            };
            if icon_button(ui, icon, tip).clicked() {
                self.dark = Some(!dark);
            }
            self.sizes_ui(ui, source, actions);
            let r = ui
                .add(
                    egui::Button::image(if self.show_tab_order {
                        Icon::Keyboard.image(ui)
                    } else {
                        Icon::Keyboard.faded(ui)
                    })
                    .selected(self.show_tab_order),
                )
                .on_hover_text("Tab order: number the widgets in the order Tab moves through them");
            if r.clicked() {
                self.show_tab_order = !self.show_tab_order;
            }
            self.app_style_menu(ui);
            self.language_menu(ui, source, actions);
            let names: Vec<String> = self.doc.components.iter().map(|c| c.name.clone()).collect();
            if names.len() > 1 {
                let current = self.component_name();
                egui::ComboBox::from_id_salt("designer_component")
                    .selected_text(&current)
                    .show_ui(ui, |ui| {
                        for n in &names {
                            if ui.selectable_label(*n == current, n).clicked() {
                                self.component = Some(n.clone());
                                self.selected = None;
                            }
                        }
                    });
            }
            if let Some(e) = &self.error {
                ui.separator();
                ui.add(Icon::TriangleAlert.image(ui));
                ui.colored_label(ui.visuals().warn_fg_color, e);
            } else if let Some(err) = self
                .doc
                .errors
                .first()
                .map(|e| e.message.clone())
                .or_else(|| self.preview.diagnostics.first().cloned())
            {
                ui.separator();
                ui.add(Icon::CircleX.image(ui));
                ui.colored_label(ui.visuals().error_fg_color, format!("{err} (fix it in Source)"));
            }
        });
        ui.add_space(2.0);
    }

    fn delete_selected(&mut self, source: &str, actions: &mut Vec<Action>) {
        let mut paths: Vec<Vec<usize>> = self
            .selection()
            .into_iter()
            .filter(|p| !p.is_empty())
            .collect();
        let Some(first) = paths.first().cloned() else {
            return;
        };
        // Later and deeper first, so earlier paths stay valid.
        paths.sort();
        paths.reverse();
        let comp = self.component_name();
        let mut work = source.to_owned();
        let result = (|| {
            for p in &paths {
                let s = work.clone();
                work = canvas::remove(&s, &comp, p)?;
            }
            Ok(work)
        })();
        if self.apply_text(actions, source, result) {
            let mut parent = first;
            parent.pop();
            self.selected = Some(parent);
            self.multi.clear();
        }
    }

    /// The selection's source, one element after another: what Copy puts on the
    /// clipboard.
    fn copy_selection(&self, source: &str) -> Option<String> {
        let paths: Vec<Vec<usize>> = self
            .selection()
            .into_iter()
            .filter(|p| !p.is_empty())
            .collect();
        let c = self.current()?;
        let blocks: Vec<String> = paths
            .iter()
            .filter_map(|p| c.at(p))
            .map(|el| edit::element_block(source, el))
            .collect();
        (!blocks.is_empty()).then(|| blocks.join("\n"))
    }

    /// Pastes `.slint` elements: into the selected container, else after the selected
    /// element. Ids that already exist get new ones; freely placed copies move 16 px so
    /// they don't hide the originals. Text that isn't elements is ignored.
    pub fn paste(&mut self, source: &str, text: &str) -> Vec<Action> {
        self.sync(source);
        let mut actions = Vec::new();
        let Some(c) = self.current().cloned() else {
            return actions;
        };
        // Is it elements? Parse it inside a throwaway component.
        let probe = perox_slint::parse(&format!("component PeroxPaste {{\n{text}\n}}"));
        let Some(pc) = probe.components.first().filter(|_| probe.errors.is_empty()) else {
            return actions;
        };
        let pasted = pc.root.children.clone();
        if pasted.is_empty() {
            return actions;
        }
        let sel = self.selected.clone().unwrap_or_default();
        let fits = |el: &Element| pasted.iter().all(|p| catalog::accepts(&el.kind, &p.kind));
        let (parent, index) = match c.at(&sel) {
            Some(el) if fits(el) => (sel.clone(), usize::MAX),
            _ if !sel.is_empty() => {
                let mut parent = sel.clone();
                let i = parent.pop().unwrap_or(0);
                (parent, i + 1)
            }
            _ => {
                self.error = Some("Select where to paste".into());
                return actions;
            }
        };
        let Some(target) = c.at(&parent).cloned() else {
            return actions;
        };
        // New ids for clashes (and for repeats within the paste).
        let mut block = text.trim().to_owned();
        let mut taken: Vec<String> = Vec::new();
        c.root
            .walk(&mut Vec::new(), &mut |el, _| taken.extend(el.id.clone()));
        let mut renames: Vec<(String, String)> = Vec::new();
        pc.root.walk(&mut Vec::new(), &mut |el, _| {
            if let Some(id) = &el.id
                && taken.contains(id)
            {
                let base = id.trim_end_matches(|ch: char| ch.is_ascii_digit());
                let new = (1..)
                    .map(|n| format!("{base}{n}"))
                    .find(|n| !taken.contains(n))
                    .unwrap_or_default();
                taken.push(new.clone());
                renames.push((id.clone(), new));
            }
        });
        for (old, new) in &renames {
            block = replace_word(&block, old, new);
        }
        let comp = c.name.clone();
        let count = target.children.len();
        let first = if index == usize::MAX {
            count
        } else {
            index.min(count)
        };
        let mut work = source.to_owned();
        let result = (|| {
            free::step(
                &mut work,
                edit::insert_source(source, &comp, &parent, index, &block),
            )?;
            let doc = perox_slint::parse(&work);
            let nc = doc
                .component(&comp)
                .ok_or(EditError::NoSuchElement)?
                .clone();
            for k in 0..pasted.len() {
                let mut p = parent.clone();
                p.push(first + k);
                if let Some(el) = nc.at(&p) {
                    let mut kinds = Vec::new();
                    el.walk(&mut Vec::new(), &mut |e, _| kinds.push(e.kind.clone()));
                    for kind in kinds {
                        free::import(&mut work, &kind);
                    }
                    if catalog::is_free(&target.kind)
                        && let (Some(x), Some(y)) = (el.num_prop("x"), el.num_prop("y"))
                    {
                        free::set_position(
                            &mut work,
                            &comp,
                            &p,
                            Pos2::new(x as f32 + 16.0, y as f32 + 16.0),
                        )?;
                    }
                }
            }
            Ok(work)
        })();
        if self.apply_text(&mut actions, source, result) {
            let mut p = parent.clone();
            p.push(first);
            self.selected = Some(p);
            self.multi = (1..pasted.len())
                .map(|k| {
                    let mut q = parent.clone();
                    q.push(first + k);
                    q
                })
                .collect();
            self.keep_multi = true;
        }
        actions
    }

    fn keyboard(&mut self, ui: &mut egui::Ui, source: &str, actions: &mut Vec<Action>) {
        // Only when no text field has the keyboard, and no drop-down is open (its
        // Escape closes it, and mustn't also select the parent).
        if ui.memory(|m| m.focused().is_some()) || self.popup_open {
            return;
        }
        // Clipboard: egui turns Cmd+C/X/V into these events.
        let (copy, cut, paste) = ui.input(|i| {
            let mut out = (false, false, None);
            for e in &i.events {
                match e {
                    egui::Event::Copy => out.0 = true,
                    egui::Event::Cut => out.1 = true,
                    egui::Event::Paste(t) => out.2 = Some(t.clone()),
                    _ => {}
                }
            }
            out
        });
        let duplicate = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::D));
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::A)) {
            self.select_all();
            return;
        }
        if copy || cut || duplicate {
            if let Some(text) = self.copy_selection(source) {
                ui.ctx().copy_text(text.clone());
                self.clipboard = text;
                if cut {
                    self.delete_selected(source, actions);
                } else if duplicate {
                    let text = self.clipboard.clone();
                    actions.extend(self.paste(source, &text));
                }
            }
            return;
        }
        if let Some(text) = paste {
            actions.extend(self.paste(source, &text));
            return;
        }
        let (delete, escape, undo, redo) = ui.input_mut(|i| {
            let cmd = egui::Modifiers::COMMAND;
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                    || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                i.consume_key(cmd, egui::Key::Z),
                i.consume_key(cmd | egui::Modifiers::SHIFT, egui::Key::Z),
            )
        });
        if delete {
            self.delete_selected(source, actions);
        }
        self.nudge(ui, source, actions);
        if escape && let Some(sel) = &mut self.selected {
            sel.pop();
        }
        if undo {
            actions.push(Action::Undo);
        }
        if redo {
            actions.push(Action::Redo);
        }
    }

    /// Select All: every element beside the selected one (in the same parent), or the
    /// form's top-level elements when nothing (or the form itself) is selected.
    pub fn select_all(&mut self) {
        let parent = match &self.selected {
            Some(p) if !p.is_empty() => p[..p.len() - 1].to_vec(),
            _ => Vec::new(),
        };
        let Some(n) = self
            .current()
            .and_then(|c| c.at(&parent))
            .map(|e| e.children.len())
        else {
            return;
        };
        let paths: Vec<Vec<usize>> = (0..n)
            .map(|i| {
                let mut q = parent.clone();
                q.push(i);
                q
            })
            .collect();
        if let Some((first, rest)) = paths.split_first() {
            self.selected = Some(first.clone());
            self.multi = rest.to_vec();
            self.keep_multi = true;
        }
    }

    /// Arrow keys move a freely placed element 1 px (a grid step with Shift).
    fn nudge(&mut self, ui: &mut egui::Ui, source: &str, actions: &mut Vec<Action>) {
        let Some(path) = self.selected.clone().filter(|p| self.in_free_parent(p)) else {
            return;
        };
        let mut d = Vec2::ZERO;
        ui.input_mut(|i| {
            for (key, dir) in [
                (egui::Key::ArrowLeft, vec2(-1.0, 0.0)),
                (egui::Key::ArrowRight, vec2(1.0, 0.0)),
                (egui::Key::ArrowUp, vec2(0.0, -1.0)),
                (egui::Key::ArrowDown, vec2(0.0, 1.0)),
            ] {
                if i.consume_key(egui::Modifiers::NONE, key) {
                    d += dir;
                }
                if i.consume_key(egui::Modifiers::SHIFT, key) {
                    d += dir * free::GRID;
                }
            }
        });
        if d == Vec2::ZERO {
            return;
        }
        // Start from where it is on screen (x/y may be unset or an expression).
        let (Some(rect), Some(parent)) = (
            self.drawn_rect(&path),
            path.split_last().and_then(|(_, p)| self.drawn_rect(p)),
        ) else {
            return;
        };
        let at = (rect.min - parent.min + d).max(Vec2::ZERO).to_pos2();
        let comp = self.component_name();
        let mut work = source.to_owned();
        let result = free::set_position(&mut work, &comp, &path, at).map(|()| work);
        self.apply_text(actions, source, result);
    }

    fn drag_preview(&self, ui: &egui::Ui) {
        let Some(drag) = DragAndDrop::payload::<Drag>(ui.ctx()) else {
            return;
        };
        let Some(pos) = ui.ctx().pointer_interact_pos() else {
            return;
        };
        let kind = match &*drag {
            Drag::New(k) => k.clone(),
            Drag::Move(p) => self.element(p).map_or_else(String::new, |e| e.kind.clone()),
        };
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            Id::unique("designer_drag"),
        ));
        let galley = painter.layout_no_wrap(
            kind.clone(),
            egui::TextStyle::Body.resolve(ui.style()),
            ui.visuals().strong_text_color(),
        );
        let rect = Rect::from_min_size(pos + vec2(14.0, 10.0), galley.size() + vec2(30.0, 8.0));
        painter.rect(
            rect,
            4.0,
            ui.visuals().window_fill,
            ui.visuals().window_stroke,
            StrokeKind::Outside,
        );
        let icon_rect =
            Rect::from_min_size(rect.min + vec2(6.0, 4.0), Vec2::splat(galley.size().y));
        egui::Image::new(catalog::icon(&kind).source(ui.visuals().dark_mode))
            .paint_at(ui, icon_rect);
        painter.galley(rect.min + vec2(24.0, 4.0), galley, Color32::WHITE);
    }

    // ---- canvas ----

    /// The source with live (being-dragged) values applied, for the preview.
    /// The component the designed one inherits (`inherits MainWindow`) and its file,
    /// when it's a component in this file or an imported one, not a built-in.
    pub fn base(&mut self) -> Option<(Component, PathBuf)> {
        let key = hash(&format!("{}|{}", self.doc_key, self.component_name()));
        let fresh = self
            .base
            .as_ref()
            .is_some_and(|(t, k, _)| *k == key && t.elapsed() < std::time::Duration::from_secs(3));
        if !fresh {
            let found = self.find_base();
            self.base = Some((std::time::Instant::now(), key, found));
        }
        self.base.as_ref().and_then(|(_, _, b)| b.clone())
    }

    fn find_base(&self) -> Option<(Component, PathBuf)> {
        let c = self.current()?;
        let name = &c.root.kind;
        if let Some(b) = self.doc.component(name).filter(|b| b.name != c.name) {
            return Some((b.clone(), self.file.clone()));
        }
        let import = self
            .doc
            .imports
            .iter()
            .find(|i| i.names.iter().any(|n| n == name))?;
        if import.from.ends_with("std-widgets.slint") {
            return None;
        }
        let file = self.form_dir().join(&import.from);
        let src = std::fs::read_to_string(&file).ok()?;
        let doc = perox_slint::parse(&src);
        Some((doc.component(name)?.clone(), file))
    }

    /// The app's design-time database file, if one is set.
    fn database_file(&self) -> Option<PathBuf> {
        let db = self.app_ui().database?;
        Some(data::crate_root(&self.form_dir())?.join(db))
    }

    /// Results of the component's bound queries, as the preview shows them.
    fn design_data(&mut self, source: &str) -> Vec<(String, String, Vec<Vec<String>>)> {
        let comp = self.component_name();
        let Some(db) = self.database_file() else {
            return Vec::new();
        };
        data::design_rows(&mut self.data_cache, &db, source, &comp)
    }

    /// The Data section of a list, table or combo box: the database, the query, Run and
    /// Bind.
    fn data_rows(
        &mut self,
        ui: &mut egui::Ui,
        c: &Component,
        el: &Element,
        path: &[usize],
        source: &str,
        actions: &mut Vec<Action>,
    ) {
        let bound = el.id.as_deref().and_then(|id| {
            perox_slint::data::bindings(c, Some(source))
                .into_iter()
                .find(|b| b.id == id)
        });
        ui.horizontal(|ui| {
            label_cell(ui, RichText::new("Database"))
                .on_hover_text("A SQLite file the designer reads to show data while you design");
            let shown = self
                .app_ui()
                .database
                .clone()
                .unwrap_or_else(|| "none".into());
            ui.label(RichText::new(shown).monospace());
            let chosen = if ui.button("Choose…").clicked()
                && let Some(root) = data::crate_root(&self.form_dir())
            {
                let req = file_browser::Request::new(
                    file_browser::Kind::OpenFile,
                    "A SQLite database to show while designing",
                )
                .filter("SQLite", &["db", "sqlite", "sqlite3"])
                .dir(&root);
                self.pick_file("#database", "database", req)
            } else {
                self.answer_for("#database")
            };
            if let Some(file) = chosen
                && let Some(root) = data::crate_root(&self.form_dir())
            {
                match resources::relative(&root, &file) {
                    Some(rel) => {
                        let mut s = self.app_ui();
                        s.database = Some(rel);
                        if let Err(e) = self.set_app_ui(&s) {
                            self.error = Some(e.to_string());
                        }
                    }
                    None => self.error = Some("Pick a database inside the project".into()),
                }
            }
        });
        let key = format!("{path:?}/#sql");
        let initial = bound
            .as_ref()
            .and_then(|b| b.sql.clone())
            .unwrap_or_default();
        let buf = self.buffers.entry(key.clone()).or_insert(initial);
        ui.add(
            egui::TextEdit::multiline(buf)
                .code_editor()
                .desired_rows(3)
                .desired_width(ui.available_width())
                .hint_text("SELECT name, email FROM people"),
        );
        let sql = buf.trim().to_owned();
        ui.horizontal(|ui| {
            let can = !sql.is_empty();
            let run = ui.add_enabled(can, egui::Button::new("Run"));
            let bind = ui
                .add_enabled(can, egui::Button::new(if bound.is_some() { "Update" } else { "Bind" }))
                .on_hover_text("Show this query's rows here: adds a load_<name>(&db) method to the window for your code");
            let result = (run.clicked() || bind.clicked())
                .then(|| match self.database_file() {
                    Some(db) => self.data_cache.run(&db, &sql),
                    None => Err("Choose a database first".into()),
                });
            if let Some(r) = &result {
                self.data_status = Some(match r {
                    Ok(t) => format!("{} rows: {}", t.len(), t.columns.join(", ")),
                    Err(e) => e.clone(),
                });
            }
            if bind.clicked() {
                let cols = result.as_ref().and_then(|r| r.as_ref().ok()).map(|t| t.columns.clone());
                let r = data::bind(source, &c.name, path, &sql, cols.as_deref());
                if self.apply_text(actions, source, r) {
                    self.buffers.remove(&key);
                    self.enable_sqlite();
                }
            }
        });
        if let Some(s) = &self.data_status {
            ui.weak(s);
        }
        if let Some(b) = &bound {
            ui.weak(format!(
                "In code: ui.load_{}(&db) fills it (perox_ui::data::Database).",
                b.id.replace('-', "_")
            ));
        }
    }

    /// Turns on perox-ui's `sqlite` feature in the project's Cargo.toml.
    fn enable_sqlite(&mut self) {
        let Some(root) = data::crate_root(&self.form_dir()) else {
            return;
        };
        let file = root.join("Cargo.toml");
        if let Ok(text) = std::fs::read_to_string(&file)
            && let Some(new) = data::with_sqlite_feature(&text)
            && let Err(e) = std::fs::write(&file, new)
        {
            self.error = Some(format!("Couldn't update Cargo.toml: {e}"));
        }
    }

    /// The language menu: preview in a translation, open the Translations window, make
    /// the form's text translatable.
    fn language_menu(&mut self, ui: &mut egui::Ui, source: &str, actions: &mut Vec<Action>) {
        let label = self
            .preview_lang
            .clone()
            .unwrap_or_else(|| "As written".into());
        let r = ui.menu_button(label, |ui| {
            let (dir, _) = translations::location(&self.form_dir());
            let langs = perox_slint::i18n::languages(&dir);
            ui.label(RichText::new("Preview in").small().weak());
            if ui
                .radio(self.preview_lang.is_none(), "The text as written")
                .clicked()
            {
                self.preview_lang = None;
            }
            for l in &langs {
                if ui
                    .radio(self.preview_lang.as_deref() == Some(l.as_str()), l)
                    .clicked()
                {
                    self.preview_lang = Some(l.clone());
                }
            }
            ui.separator();
            if ui.button("Translations…").clicked() {
                self.translations.open(&self.form_dir());
                ui.close();
            }
            if ui
                .button("Make all text translatable")
                .on_hover_text("Wraps every text, title and placeholder in this form in @tr(…)")
                .clicked()
            {
                let comp = self.component_name();
                match translations::make_translatable(source, &comp) {
                    Ok((text, n)) => {
                        self.apply_text(actions, source, Ok(text));
                        self.error = (n == 0).then(|| "No plain text left to translate".into());
                    }
                    Err(e) => self.error = Some(e.to_string()),
                }
                ui.close();
            }
        });
        r.response
            .on_hover_text("Languages: preview a translation, edit translations");
    }

    /// The App Style menu: the style and colour scheme the app is built with.
    fn app_style_menu(&mut self, ui: &mut egui::Ui) {
        let current = self.app_ui();
        let r = ui.menu_button(
            RichText::new(format!(
                "App: {}{}",
                current.style.as_deref().unwrap_or("OS style"),
                current
                    .color_scheme
                    .as_deref()
                    .map(|c| format!(", {c}"))
                    .unwrap_or_default()
            )),
            |ui| {
                let mut next = current.clone();
                ui.label(RichText::new("Style").small().weak());
                if ui
                    .radio(
                        next.style.is_none(),
                        "The OS's own (Cupertino on macOS, Fluent elsewhere)",
                    )
                    .clicked()
                {
                    next.style = None;
                }
                for st in perox_slint::project::STYLES {
                    if ui.radio(next.style.as_deref() == Some(*st), *st).clicked() {
                        next.style = Some((*st).to_owned());
                    }
                }
                ui.separator();
                ui.label(RichText::new("Colours").small().weak());
                if ui
                    .radio(
                        next.color_scheme.is_none(),
                        "Follow the system (light or dark)",
                    )
                    .clicked()
                {
                    next.color_scheme = None;
                }
                for c in perox_slint::project::COLOR_SCHEMES {
                    if ui
                        .radio(
                            next.color_scheme.as_deref() == Some(*c),
                            format!("Always {c}"),
                        )
                        .clicked()
                    {
                        next.color_scheme = Some((*c).to_owned());
                    }
                }
                if next != current {
                    match self.set_app_ui(&next) {
                        Ok(_) => self.error = None,
                        Err(e) => self.error = Some(format!("Couldn't save the app style: {e}")),
                    }
                }
            },
        );
        r.response.on_hover_text(
            "The style and colours the app is built with (ui/slint-project.json). Rebuild to see it in the running app.",
        );
    }

    /// Asks for an image or font file and brings it into the form's folder (`sub`:
    /// `images` or `fonts`). Returns its path relative to the form.
    /// A font just copied in: its family as the value, its import to add with it.
    fn use_font(&mut self, rel: String) -> Option<String> {
        match resources::font_family(&self.form_dir().join(&rel)) {
            Some(family) => {
                self.pending_import = Some((None, rel));
                Some(perox_slint::syntax::quote(&family))
            }
            None => {
                self.error = Some(format!("{rel} isn't a font file Slint can read"));
                None
            }
        }
    }

    /// A file for the field `key`: the system's dialog now, or (Android) PeroxIDE's own
    /// window, whose answer the field takes on a later frame ([`Self::answer_for`]).
    fn pick_file(
        &mut self,
        key: &str,
        what: &str,
        req: file_browser::Request,
    ) -> Option<std::path::PathBuf> {
        if file_browser::native() {
            return req.ask_native();
        }
        self.resource_pick = Some((
            key.to_owned(),
            what.to_owned(),
            file_browser::Browser::new(req),
        ));
        None
    }

    /// The icon library (Lucide), searchable, while a field asked for an icon: a click
    /// puts the icon beside the form and gives the field its `@image-url`.
    fn icon_window(&mut self, ctx: &egui::Context) {
        let Some((key, mut query)) = self.icon_pick.take() else {
            return;
        };
        let mut open = true;
        let mut chosen = None;
        egui::Window::new("Icons")
            .id(egui::Id::unique("perox-designer-icons"))
            .open(&mut open)
            .default_size([460.0, 420.0])
            .collapsible(false)
            .show(ctx, |ui| {
                let ink = ui.visuals().text_color();
                ui.horizontal(|ui| {
                    ui.label("Search");
                    ui.add(
                        egui::TextEdit::singleline(&mut query)
                            .hint_text("wallet, money, chevron left…")
                            .desired_width(240.0),
                    )
                    .request_focus();
                });
                let found = icons::search(&query, 400);
                ui.label(
                    egui::RichText::new(format!(
                        "{} of Lucide {}'s icons (ISC licence). Recolour one with `colorize`.",
                        found.len(),
                        icons::VERSION
                    ))
                    .small()
                    .weak(),
                );
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for icon in &found {
                            let svg = icon.svg("#ffffff", 2.0).into_bytes();
                            let img = egui::Image::from_bytes(
                                format!("bytes://lucide/{}.svg", icon.name),
                                svg,
                            )
                            .tint(ink)
                            .fit_to_exact_size(egui::vec2(24.0, 24.0));
                            let r = ui
                                .add(egui::Button::image(img).min_size(egui::vec2(40.0, 40.0)))
                                .on_hover_text(icon.name);
                            if r.clicked() {
                                chosen = Some(*icon);
                            }
                        }
                    });
                });
            });
        if let Some(icon) = chosen {
            match icons::add_to(&icon, &self.form_dir()) {
                Ok(rel) => {
                    self.images = None;
                    self.icon_answer = Some((key, rel));
                }
                Err(e) => self.error = Some(format!("Couldn't add the icon: {e}")),
            }
        } else if open {
            self.icon_pick = Some((key, query));
        }
    }

    /// The file PeroxIDE's own window chose for the field `key`, once.
    fn answer_for(&mut self, key: &str) -> Option<std::path::PathBuf> {
        match &self.resource_answer {
            Some((k, _)) if k == key => self.resource_answer.take().map(|(_, f)| f),
            _ => None,
        }
    }

    fn choose_resource(&mut self, sub: &str, key: &str) -> Option<String> {
        let dir = self.form_dir();
        let exts = if sub == "fonts" {
            resources::FONT_EXTENSIONS
        } else {
            resources::IMAGE_EXTENSIONS
        };
        let req = file_browser::Request::new(
            file_browser::Kind::OpenFile,
            if sub == "fonts" {
                "Add a font"
            } else {
                "Choose an image"
            },
        )
        .filter(if sub == "fonts" { "Fonts" } else { "Images" }, exts)
        .dir(&dir);
        let file = self.pick_file(key, sub, req)?;
        self.import_resource(sub, &file)
    }

    /// Copies `file` into the project's `sub` folder; its path there.
    fn import_resource(&mut self, sub: &str, file: &Path) -> Option<String> {
        let dir = self.form_dir();
        match resources::import_file(file, &dir, sub) {
            Ok(rel) => {
                self.images = None;
                Some(rel)
            }
            Err(e) => {
                self.error = Some(format!("Couldn't copy {}: {e}", file.display()));
                None
            }
        }
    }

    /// The component tray: elements not drawn on the form (timers, the menu bar), as
    /// chips to select. Shown when there are any, or while one is being dragged in.
    fn tray(&mut self, ui: &mut egui::Ui, base: Id) {
        self.layout.tray.clear();
        let Some(c) = self.current().cloned() else {
            return;
        };
        let mut items: Vec<(Vec<usize>, String, String)> = Vec::new();
        c.root.walk(&mut Vec::new(), &mut |el, p| {
            if catalog::is_non_visual(&el.kind) {
                items.push((
                    p.to_vec(),
                    el.kind.clone(),
                    el.id.clone().unwrap_or_default(),
                ));
            }
        });
        let incoming = DragAndDrop::payload::<Drag>(ui.ctx()).and_then(|d| match &*d {
            Drag::New(k) if catalog::is_non_visual(k) => Some(k.clone()),
            _ => None,
        });
        if items.is_empty() && incoming.is_none() {
            return;
        }
        egui::Panel::bottom(base.with("tray"))
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Components").small().weak())
                        .on_hover_text("Parts of the form that aren't drawn on it");
                    for (path, kind, id) in &items {
                        let selected = self.selected.as_deref() == Some(path.as_slice());
                        let label = if id.is_empty() {
                            kind.clone()
                        } else {
                            id.clone()
                        };
                        let r = ui
                            .add(
                                egui::Button::image_and_text(catalog::icon(kind).image(ui), label)
                                    .selected(selected),
                            )
                            .on_hover_text(kind.as_str());
                        self.layout.tray.push((path.clone(), r.rect));
                        if r.clicked() {
                            self.selected = Some(path.clone());
                            self.error = None;
                        }
                    }
                    if let Some(k) = incoming {
                        ui.label(RichText::new(format!("Drop to add a {k}")).italics().weak());
                    }
                });
                ui.add_space(3.0);
            });
    }

    fn shown_source(&self, source: &str) -> String {
        let comp = self.component_name();
        let mut work = source.to_owned();
        for (path, name, value) in &self.live {
            let s = work.clone();
            if let Ok(e) = edit::set_property(&s, &comp, path, name, value) {
                work = edit::apply(&s, &e);
            }
        }
        work
    }

    /// The window's size: being resized, else from its properties, else its natural
    /// size; at the width for the size being designed for, on a responsive form.
    fn window_size(&self) -> Vec2 {
        let s = self.form_size();
        match &self.breakpoint {
            // Dragging the corner shows the form at the width being dragged to.
            Some(_) if self.resize.is_some() => s,
            Some(bp) => vec2(responsive::preview_width(self.size(), bp, s.x), s.y),
            None => s,
        }
    }

    #[doc(hidden)]
    pub fn window_size_for_tests(&self) -> Vec2 {
        self.window_size()
    }

    fn form_size(&self) -> Vec2 {
        if let Some(s) = self.resize {
            return s;
        }
        let from_props = self.current().and_then(|c| {
            let get = |a: &str, b: &str| c.root.num_prop(a).or_else(|| c.root.num_prop(b));
            Some(vec2(
                get("width", "preferred-width")? as f32,
                get("height", "preferred-height")? as f32,
            ))
        });
        let natural = self.preview.preferred_size();
        match (from_props, natural) {
            (Some(s), _) => s,
            (None, Some(n)) => {
                // Only one of them set: take it, the other from the layout.
                let c = self.current();
                let w = c.and_then(|c| {
                    c.root
                        .num_prop("width")
                        .or_else(|| c.root.num_prop("preferred-width"))
                });
                let h = c.and_then(|c| {
                    c.root
                        .num_prop("height")
                        .or_else(|| c.root.num_prop("preferred-height"))
                });
                vec2(w.map_or(n.x, |w| w as f32), h.map_or(n.y, |h| h as f32))
            }
            (None, None) => DEFAULT_SIZE,
        }
    }

    fn canvas(&mut self, ui: &mut egui::Ui, source: &str, path: &Path, actions: &mut Vec<Action>) {
        let setup = prof::scope("canvas: setup");
        let Some(c) = self.current().cloned() else {
            ui.weak("This file has no component to design. Add `export component Name inherits Window { }`.");
            return;
        };
        // The preview is built from the source plus live values; element offsets come
        // from that same text.
        let shown = self.shown_source(source);
        let shown_doc = if self.live.is_empty() {
            self.doc.clone()
        } else {
            perox_slint::parse(&shown)
        };
        let path = if path.as_os_str().is_empty() {
            PathBuf::from("form.slint")
        } else {
            path.to_owned()
        };
        let style = self.style();
        let dark = self.preview_dark(ui.visuals().dark_mode);
        self.preview.design_data = self.design_data(&shown);
        self.preview.library_paths = components::library_paths(&self.form_dir());
        self.preview.language = self.preview_lang.as_ref().map(|l| {
            let (dir, domain) = translations::location(&self.form_dir());
            (dir.join(perox_slint::i18n::DIR), domain, l.clone())
        });
        drop(setup);
        {
            let _s = prof::scope("canvas: preview.update");
            // Only value changes wait for a pause: the elements are the same, so where the
            // last build drew them still says where each one is.
            let delay = if !self.edit_debounce.is_zero()
                && self.preview.built_source() != shown
                && Self::same_shape(&perox_slint::parse(self.preview.built_source()), &shown_doc)
            {
                self.edit_debounce
            } else {
                std::time::Duration::ZERO
            };
            if let Some(left) = self
                .preview
                .update_after(&shown, &path, &c.name, &style, dark, delay)
            {
                ui.ctx().request_repaint_after(left);
            }
        }
        // While a newer source waits, element offsets come from the one the picture was
        // built from.
        let (shown, shown_doc) = if self.preview.is_stale() {
            let built = self.preview.built_source().to_owned();
            let doc = perox_slint::parse(&built);
            (built, doc)
        } else {
            (shown, shown_doc)
        };
        let _paint = prof::scope("canvas: layout + paint");

        let size = self.window_size();
        // A form inheriting a window is a window too.
        let base_kind = self.base().map(|(b, _)| b.root.kind);
        let is_window = c.is_window()
            || base_kind
                .as_deref()
                .is_some_and(|k| matches!(k, "Window" | "Dialog"));
        let title = c.root.str_prop("title").unwrap_or("").to_owned();
        let chrome = chrome::Chrome::current();
        let bar = if is_window { chrome.bar_height() } else { 0.0 };
        // A form bigger than the room is shrunk to fit (to 40% at least; past that, the
        // canvas scrolls), so all of it shows. A small part (a component, not a window) is
        // enlarged, up to three times, so it can be seen and worked on; it's drawn at that
        // size, so it stays sharp. Its own size doesn't change.
        let room = ui.available_size() - vec2(2.0 * CANVAS_MARGIN, 2.0 * CANVAS_MARGIN + bar);
        let largest = if is_window { 1.0 } else { MAX_PART_ZOOM };
        let zoom = (room.x / size.x.max(1.0))
            .min(room.y / size.y.max(1.0))
            .clamp(0.4, largest);
        self.view_zoom = zoom;
        let shown_size = size * zoom;
        self.layout.panels.push((
            "canvas",
            Rect::from_min_size(ui.cursor().min, ui.available_size()),
        ));
        let total = shown_size + vec2(2.0 * CANVAS_MARGIN, 2.0 * CANVAS_MARGIN + bar);
        // The form sits in the middle of the room it has (more of it when a sidebar is
        // collapsed); in a corner, the room freed would all be on one side. Measured out
        // here, so it doesn't change with the scroll bars. Kept while a button is down:
        // the form doesn't move under a drag (a selection can widen the properties).
        if !ui.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            self.canvas_spare = ((ui.available_size() - total) / 2.0)
                .max(Vec2::ZERO)
                .floor();
        }
        let spare = self.canvas_spare;
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            let (outer, _) = ui.allocate_exact_size(total + spare, Sense::hover());
            let window = Rect::from_min_size(
                outer.min + Vec2::splat(CANVAS_MARGIN) + spare,
                shown_size + vec2(0.0, bar),
            );
            let content = Rect::from_min_size(window.min + vec2(0.0, bar), shown_size);
            let selected =
                (self.selected.as_deref() == Some(&[])).then(|| ui.visuals().selection.bg_fill);
            chrome::paint(
                ui.painter(),
                window,
                &title,
                is_window,
                selected,
                chrome,
                self.preview_dark(ui.visuals().dark_mode),
            );

            let scale = ui.ctx().pixels_per_point() * zoom.max(1.0);
            let tex_scope = prof::scope("canvas: preview texture");
            let tex = self.preview.texture(ui.ctx(), size, scale).cloned();
            drop(tex_scope);
            if let Some(tex) = tex {
                ui.painter().image(
                    tex.id(),
                    content,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                ui.painter()
                    .rect_filled(content, 0.0, ui.visuals().extreme_bg_color);
            }

            // Where each element was drawn.
            let shown_c = shown_doc
                .component(&c.name)
                .cloned()
                .unwrap_or_else(|| c.clone());
            let rects_scope = prof::scope("canvas: element rects");
            let key = hash(&format!(
                "{}|{}|{:?}|{}",
                self.preview.generation,
                hash(&shown),
                size,
                scale
            ));
            if self.element_rects.as_ref().is_none_or(|(k, _)| *k != key) {
                let mut found = Vec::new();
                shown_c.root.walk(&mut Vec::new(), &mut |el, p| {
                    if p.is_empty() || !catalog::has_geometry(&el.kind) {
                        return;
                    }
                    if let Some(r) = self.preview.rect_at_offset(el.kind_span.start) {
                        found.push((p.to_vec(), r));
                    }
                });
                self.element_rects = Some((key, found));
            }
            let mut rects: Vec<(Vec<usize>, Rect)> = vec![(Vec::new(), content)];
            if let Some((_, found)) = &self.element_rects {
                rects.extend(found.iter().map(|(p, r)| {
                    (
                        p.clone(),
                        Rect::from_min_size(content.min + r.min.to_vec2() * zoom, r.size() * zoom),
                    )
                }));
            }
            drop(rects_scope);
            self.layout.elements = rects.clone();
            self.layout.window = Some(window);
            let _overlay = prof::scope("canvas: overlays + pointer");

            self.overlays(ui, content, &c, &rects);
            if self.show_tab_order {
                tab_badges(ui, &c, &rects);
            }
            // Double-click: the element's main event (a button's `clicked`), in Rust.
            if let Some(p) = self.pointer(ui, content, &rects)
                && let Some(kind) = c.at(&p).map(|el| el.kind.clone())
                && let Some(ev) = catalog::events(&kind).first()
            {
                actions.extend(self.go_to_handler(source, &p, ev.name));
            }
            self.drop_onto(ui, content, &rects, source, actions);
            self.resize_widget(ui, source, actions);
            // The compact preview is a phone's width: the form's own size is set at wide.
            if self.size() == responsive::Size::Wide {
                self.resize_handle(ui, window, size, source, actions);
            }
        });
        // Keep a spinner or an indeterminate progress bar moving, if the form has one
        // (and only then: this would otherwise redraw ten times a second for nothing).
        let mut moving = false;
        c.root.walk(&mut Vec::new(), &mut |el, _| {
            moving |= el.kind == "Spinner"
                || (el.kind == "ProgressIndicator" && el.prop("indeterminate").is_some());
        });
        if moving && self.preview.is_ready() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Whether two documents have the same elements (kinds and ids, in the same places):
    /// only values differ.
    fn same_shape(a: &Document, b: &Document) -> bool {
        fn shape(el: &perox_slint::Element, out: &mut Vec<String>) {
            out.push(format!(
                "{}:{}:{}",
                el.kind,
                el.id.as_deref().unwrap_or(""),
                el.children.len()
            ));
            for c in &el.children {
                shape(c, out);
            }
        }
        let s = |d: &Document| {
            let mut out = Vec::new();
            for c in &d.components {
                out.push(c.name.clone());
                shape(&c.root, &mut out);
            }
            out
        };
        !a.components.is_empty() && s(a) == s(b)
    }

    /// Selection, hover, layout outlines and the free-placement grid.
    fn overlays(&self, ui: &egui::Ui, content: Rect, c: &Component, rects: &[(Vec<usize>, Rect)]) {
        let accent = ui.visuals().selection.bg_fill;
        let painter = ui.painter().with_clip_rect(content.expand(4.0));
        for (p, r) in rects {
            let Some(el) = c.at(p) else { continue };
            // A window filled by one layout isn't placing anything freely.
            let filled = el.children.len() == 1 && catalog::is_layout(&el.children[0].kind);
            if catalog::is_free(&el.kind)
                && !filled
                && self.selected.as_deref() == Some(p.as_slice())
            {
                grid_dots(&painter, *r, accent.gamma_multiply(0.35));
            }
            if catalog::is_layout(&el.kind) && el.kind != "GroupBox" {
                painter.rect_stroke(
                    *r,
                    0.0,
                    Stroke::new(1.0, accent.gamma_multiply(0.25)),
                    StrokeKind::Inside,
                );
            }
        }
        // Text that's empty here (bound to code, or blank): a faint dashed box with what
        // it shows, so it can be found and selected.
        for (p, r) in rects {
            let Some(el) = c.at(p) else { continue };
            if el.kind != "Text" {
                continue;
            }
            // A binding may already show a value (a property's default): its name goes
            // at the right end then, clear of that text.
            let (hint, bound) = match el.prop("text") {
                Some(Value::Str(t)) if !t.is_empty() => continue,
                Some(Value::Str(_)) | None => ("(empty text)".to_owned(), false),
                Some(v) => (v.to_source(), true),
            };
            let box_ = if r.height() < 4.0 {
                Rect::from_min_size(r.min, vec2(r.width().max(60.0), 16.0))
            } else {
                *r
            };
            let faint = ui.visuals().weak_text_color().gamma_multiply(0.7);
            let pts = [
                box_.left_top(),
                box_.right_top(),
                box_.right_bottom(),
                box_.left_bottom(),
                box_.left_top(),
            ];
            painter.extend(egui::Shape::dashed_line(
                &pts,
                Stroke::new(1.0, faint),
                3.0,
                3.0,
            ));
            let (at, align) = if bound {
                (
                    box_.right_center() - vec2(4.0, 0.0),
                    egui::Align2::RIGHT_CENTER,
                )
            } else {
                (
                    box_.left_center() + vec2(4.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                )
            };
            painter.text(at, align, hint, egui::FontId::proportional(11.0), faint);
        }
        if let Some(hover) = ui
            .ctx()
            .pointer_hover_pos()
            .filter(|p| content.contains(*p))
            .and_then(|p| hit(rects, p, None))
            .and_then(|p| rects.iter().find(|(q, _)| *q == p))
            && !hover.0.is_empty()
        {
            painter.rect_stroke(
                hover.1,
                0.0,
                Stroke::new(1.0, accent.gamma_multiply(0.6)),
                StrokeKind::Outside,
            );
        }
        for (i, sel) in self.selection().iter().enumerate() {
            if sel.is_empty() {
                continue;
            }
            if let Some((_, r)) = rects.iter().find(|(p, _)| p == sel) {
                // The primary selection is solid; the others lighter.
                let c = if i == 0 {
                    accent
                } else {
                    accent.gamma_multiply(0.6)
                };
                painter.rect_stroke(*r, 0.0, Stroke::new(2.0, c), StrokeKind::Outside);
            }
        }
    }

    /// Click to select; drag a non-root element to move it. Returns the element
    /// double-clicked, if one was (its handler opens, as in other RAD tools).
    fn pointer(
        &mut self,
        ui: &mut egui::Ui,
        content: Rect,
        rects: &[(Vec<usize>, Rect)],
    ) -> Option<Vec<usize>> {
        let r = ui.interact(
            content,
            ui.scope_id().with("canvas"),
            Sense::click_and_drag(),
        );
        let double = r
            .double_clicked()
            .then(|| r.interact_pointer_pos().and_then(|p| hit(rects, p, None)))
            .flatten()
            .filter(|p| !p.is_empty());
        if r.clicked()
            && let Some(p) = r.interact_pointer_pos().and_then(|p| hit(rects, p, None))
        {
            let m = ui.input(|i| i.modifiers);
            if (m.shift || m.command) && !p.is_empty() {
                self.toggle(p);
            } else {
                self.selected = Some(p);
            }
            self.error = None;
        }
        if r.drag_started()
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
            && let Some(p) = hit(rects, origin, None).filter(|p| !p.is_empty())
        {
            if let Some(rect) = self.drawn_rect(&p) {
                self.grab = origin - rect.min;
            }
            self.selected = Some(p.clone());
            DragAndDrop::set_payload(ui.ctx(), Drag::Move(p));
        }
        double
    }

    fn drop_onto(
        &mut self,
        ui: &mut egui::Ui,
        content: Rect,
        rects: &[(Vec<usize>, Rect)],
        source: &str,
        actions: &mut Vec<Action>,
    ) {
        let Some(drag) = DragAndDrop::payload::<Drag>(ui.ctx()) else {
            return;
        };
        // Where the drag is: with a finger, the frame it lifts the pointer is "gone"
        // (no hover position), so it's the interaction position that says where it
        // was dropped.
        let Some(pointer) = ui
            .ctx()
            .pointer_interact_pos()
            .filter(|p| content.contains(*p))
        else {
            return;
        };
        let Some(c) = self.current().cloned() else {
            return;
        };
        if let Drag::New(k) = &*drag
            && catalog::is_non_visual(k)
        {
            // Not placed anywhere in particular: it joins the tray.
            ui.painter().rect_stroke(
                content,
                2.0,
                Stroke::new(2.0, ui.visuals().selection.bg_fill),
                StrokeKind::Inside,
            );
            if ui.input(|i| i.pointer.any_released()) {
                let k = k.clone();
                DragAndDrop::clear_payload(ui.ctx());
                self.add(source, &k, &[], usize::MAX, &[], actions);
            }
            return;
        }
        let (kind, moving) = match &*drag {
            Drag::New(k) => (k.clone(), None),
            Drag::Move(p) => match c.at(p) {
                Some(el) => (el.kind.clone(), Some(p.clone())),
                None => return,
            },
        };
        let Some(target) = drop::target(&c, rects, pointer, &kind, moving.as_deref()) else {
            return;
        };
        let accent = ui.visuals().selection.bg_fill;
        if target.free {
            self.drop_free(ui, pointer, &kind, moving, &target, source, actions);
            return;
        }
        ui.painter()
            .line_segment(target.line, Stroke::new(3.0, accent));
        if let Some(r) = rects
            .iter()
            .find(|(p, _)| *p == target.parent)
            .map(|(_, r)| *r)
        {
            ui.painter().rect_stroke(
                r,
                2.0,
                Stroke::new(1.0, accent.gamma_multiply(0.5)),
                StrokeKind::Inside,
            );
        }
        if !ui.input(|i| i.pointer.any_released()) {
            return;
        }
        DragAndDrop::clear_payload(ui.ctx());
        match moving {
            None => self.add(source, &kind, &target.parent, target.index, &[], actions),
            Some(from) => {
                if drop::is_noop(&from, &target.parent, target.index) {
                    return;
                }
                // Into a layout: a position means nothing there.
                let new_path = drop::moved_path(&from, &target.parent, target.index);
                let comp = c.name.clone();
                let mut work = source.to_owned();
                let result = free::step(
                    &mut work,
                    edit::move_element(source, &comp, &from, &target.parent, target.index),
                )
                .and_then(|()| free::strip(&mut work, &comp, &new_path, free::GEOMETRY))
                .map(|()| work);
                if self.apply_text(actions, source, result) {
                    self.selected = Some(new_path);
                }
            }
        }
    }

    /// The canvas's scale (1 until it's first drawn).
    fn zoom(&self) -> f32 {
        if self.view_zoom > 0.0 {
            self.view_zoom
        } else {
            1.0
        }
    }

    fn drawn_rect(&self, path: &[usize]) -> Option<Rect> {
        self.layout
            .elements
            .iter()
            .find(|(p, _)| p == path)
            .map(|(_, r)| *r)
    }

    fn snap(&self, v: f32) -> f32 {
        free::snap(v, !self.snap_off)
    }

    /// Is the element at `path` placed freely (its parent isn't a layout)?
    fn in_free_parent(&self, path: &[usize]) -> bool {
        let Some((_, parent)) = path.split_last() else {
            return false;
        };
        self.element(parent)
            .is_some_and(|p| catalog::is_free(&p.kind))
    }

    /// Dropping into a free container: a ghost where it will land, then `x`, `y`.
    #[allow(clippy::too_many_arguments)]
    fn drop_free(
        &mut self,
        ui: &mut egui::Ui,
        pointer: Pos2,
        kind: &str,
        moving: Option<Vec<usize>>,
        target: &drop::Target,
        source: &str,
        actions: &mut Vec<Action>,
    ) {
        let Some(origin) = self.drawn_rect(&target.parent) else {
            return;
        };
        // Form units, from screen ones (the canvas may be shrunk to fit).
        let z = self.zoom();
        let size = match &moving {
            Some(p) => self
                .drawn_rect(p)
                .map_or(vec2(80.0, 24.0), |r| r.size() / z),
            None => catalog::free_default_size(kind)
                .map_or(vec2(80.0, 24.0), |(w, h)| vec2(w as f32, h as f32)),
        };
        let grab = if moving.is_some() {
            self.grab
        } else {
            Vec2::ZERO
        };
        let rel = (pointer - grab - origin.min) / z;
        let at = Pos2::new(self.snap(rel.x), self.snap(rel.y));
        let accent = ui.visuals().selection.bg_fill;
        let ghost = Rect::from_min_size(origin.min + at.to_vec2() * z, size * z);
        ui.painter().rect(
            ghost,
            2.0,
            accent.gamma_multiply(0.15),
            Stroke::new(1.5, accent),
            StrokeKind::Inside,
        );
        ui.painter().text(
            ghost.left_top() + vec2(0.0, -2.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{}, {}", at.x, at.y),
            egui::TextStyle::Small.resolve(ui.style()),
            accent,
        );
        if !ui.input(|i| i.pointer.any_released()) {
            return;
        }
        DragAndDrop::clear_payload(ui.ctx());
        let parent = target.parent.clone();
        let comp = self.component_name();
        match moving {
            None => {
                let mut extra = vec![
                    ("x".to_owned(), free::px(at.x)),
                    ("y".to_owned(), free::px(at.y)),
                ];
                if let Some((w, h)) = catalog::free_default_size(kind) {
                    extra.push(("width".into(), free::px(w as f32)));
                    extra.push(("height".into(), free::px(h as f32)));
                }
                self.add(source, kind, &parent, usize::MAX, &extra, actions);
            }
            Some(from) => {
                let same_parent = from
                    .split_last()
                    .is_some_and(|(_, p)| p == parent.as_slice());
                let mut work = source.to_owned();
                let new_path = if same_parent {
                    from.clone()
                } else {
                    drop::moved_path(&from, &parent, target.index)
                };
                let result = (|| {
                    if !same_parent {
                        free::step(
                            &mut work,
                            edit::move_element(source, &comp, &from, &parent, target.index),
                        )?;
                        free::strip(&mut work, &comp, &new_path, free::LAYOUT_CHILD)?;
                    }
                    free::set_position(&mut work, &comp, &new_path, at)?;
                    Ok(work)
                })();
                if self.apply_text(actions, source, result) {
                    self.selected = Some(new_path);
                }
            }
        }
    }

    /// Eight handles around a freely placed selection; dragging one resizes it.
    fn resize_widget(&mut self, ui: &mut egui::Ui, source: &str, actions: &mut Vec<Action>) {
        let Some(path) = self.selected.clone().filter(|p| self.in_free_parent(p)) else {
            return;
        };
        let (Some(rect), Some(parent)) = (
            self.drawn_rect(&path),
            path.split_last().and_then(|(_, p)| self.drawn_rect(p)),
        ) else {
            return;
        };
        let accent = ui.visuals().selection.bg_fill;
        for sx in [-1i8, 0, 1] {
            for sy in [-1i8, 0, 1] {
                if sx == 0 && sy == 0 {
                    continue;
                }
                let at = Pos2::new(
                    [rect.left(), rect.center().x, rect.right()][(sx + 1) as usize],
                    [rect.top(), rect.center().y, rect.bottom()][(sy + 1) as usize],
                );
                let handle = Rect::from_center_size(at, Vec2::splat(7.0));
                let id = ui.scope_id().with(("resize_widget", sx, sy));
                let r = ui.interact(handle.expand(2.0), id, Sense::drag());
                ui.painter().rect(
                    handle,
                    1.0,
                    ui.visuals().panel_fill,
                    Stroke::new(1.0, accent),
                    StrokeKind::Inside,
                );
                if r.hovered() || r.dragged() {
                    ui.ctx().set_cursor_icon(match (sx, sy) {
                        (0, _) => egui::CursorIcon::ResizeVertical,
                        (_, 0) => egui::CursorIcon::ResizeHorizontal,
                        (-1, -1) | (1, 1) => egui::CursorIcon::ResizeNwSe,
                        _ => egui::CursorIcon::ResizeNeSw,
                    });
                }
                if r.drag_started() {
                    // In form units (the canvas may be shrunk to fit).
                    let z = self.zoom();
                    let start = Rect::from_min_size(
                        ((rect.min - parent.min) / z).to_pos2(),
                        rect.size() / z,
                    );
                    self.widget_resize = Some((path.clone(), [sx, sy], start));
                }
                if r.dragged()
                    && let Some((p, [sx, sy], start)) = self.widget_resize.clone()
                    && let (Some(o), Some(now)) = (
                        ui.input(|i| i.pointer.press_origin()),
                        r.interact_pointer_pos(),
                    )
                {
                    let d = (now - o) / self.zoom();
                    let mut nr = start;
                    if sx < 0 {
                        nr.min.x = self.snap(start.min.x + d.x).min(start.max.x - 8.0);
                    } else if sx > 0 {
                        nr.max.x = self.snap(start.max.x + d.x).max(start.min.x + 8.0);
                    }
                    if sy < 0 {
                        nr.min.y = self.snap(start.min.y + d.y).min(start.max.y - 8.0);
                    } else if sy > 0 {
                        nr.max.y = self.snap(start.max.y + d.y).max(start.min.y + 8.0);
                    }
                    self.live = vec![
                        (p.clone(), "x".into(), free::px(nr.min.x)),
                        (p.clone(), "y".into(), free::px(nr.min.y)),
                        (p.clone(), "width".into(), free::px(nr.width())),
                        (p, "height".into(), free::px(nr.height())),
                    ];
                }
                if r.drag_stopped()
                    && let Some((p, _, _)) = self.widget_resize.take()
                {
                    let get = |name: &str| {
                        self.live
                            .iter()
                            .find(|(_, n, _)| n == name)
                            .and_then(|(_, _, v)| Value::parse(v).as_f64())
                            .unwrap_or(0.0) as f32
                    };
                    let nr = Rect::from_min_size(
                        Pos2::new(get("x"), get("y")),
                        vec2(get("width"), get("height")),
                    );
                    self.live.clear();
                    let comp = self.component_name();
                    let mut work = source.to_owned();
                    let result = free::set_geometry(&mut work, &comp, &p, nr).map(|()| work);
                    self.apply_text(actions, source, result);
                }
            }
        }
    }

    /// Break Layout, or Lay Out Vertically / Horizontally / in a Grid, on the selection.
    fn relayout(&mut self, source: &str, dir: Option<free::Direction>, actions: &mut Vec<Action>) {
        let path = self.selected.clone().unwrap_or_default();
        let rects = self.layout.elements.clone();
        let drawn = free::Drawn { rects: &rects };
        let comp = self.component_name();
        let result = match dir {
            None => free::break_layout(source, &comp, drawn, &path),
            Some(d) => free::lay_out(source, &comp, drawn, &path, d),
        };
        if self.apply_text(actions, source, result) {
            self.selected = Some(path);
        }
    }

    fn resize_handle(
        &mut self,
        ui: &mut egui::Ui,
        window: Rect,
        size: Vec2,
        source: &str,
        actions: &mut Vec<Action>,
    ) {
        let handle = Rect::from_center_size(window.right_bottom(), Vec2::splat(14.0));
        let r = ui.interact(handle, ui.scope_id().with("resize_window"), Sense::drag());
        let color = if r.hovered() || r.dragged() {
            ui.visuals().selection.bg_fill
        } else {
            ui.visuals().weak_text_color()
        };
        for i in 1..=3 {
            let d = i as f32 * 4.0;
            ui.painter().line_segment(
                [
                    window.right_bottom() - vec2(d, 1.0),
                    window.right_bottom() - vec2(1.0, d),
                ],
                Stroke::new(1.0, color),
            );
        }
        if r.hovered() || r.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
        }
        if r.drag_started() {
            self.resize_from = Some(size);
        }
        if r.dragged()
            && let (Some(start), Some(origin), Some(now)) = (
                self.resize_from,
                ui.input(|i| i.pointer.press_origin()),
                r.interact_pointer_pos(),
            )
        {
            let new = (start + (now - origin) / self.zoom()).max(vec2(120.0, 80.0));
            self.resize = Some(new.round());
        }
        if r.drag_stopped()
            && let Some(s) = self.resize.take()
            && let Some(c) = self.current()
        {
            // Fixed size if the form has one, else the preferred (initial) size.
            let (wn, hn) = if c.root.prop("width").is_some() || c.root.prop("height").is_some() {
                ("width", "height")
            } else {
                ("preferred-width", "preferred-height")
            };
            let comp = c.name.clone();
            let mut work = source.to_owned();
            let result = (|| {
                let s1 = work.clone();
                free::step(
                    &mut work,
                    edit::set_property(&s1, &comp, &[], wn, &free::px(s.x)),
                )?;
                let s2 = work.clone();
                free::step(
                    &mut work,
                    edit::set_property(&s2, &comp, &[], hn, &free::px(s.y)),
                )?;
                Ok(work)
            })();
            self.apply_text(actions, source, result);
        }
    }

    // ---- object tree ----

    fn object_tree(&mut self, ui: &mut egui::Ui, source: &str, actions: &mut Vec<Action>) {
        self.layout.panels.retain(|(n, _)| *n != "objects");
        self.layout.panels.push(("objects", ui.clip_rect()));
        let Some(c) = self.current().cloned() else {
            ui.weak("No component");
            return;
        };
        if let Some((base, file)) = self.base() {
            let file = file
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default();
            egui::CollapsingHeader::new(
                RichText::new(format!("Inherited from {}", base.name)).weak(),
            )
            .id_salt("inherited")
            .default_open(false)
            .show(ui, |ui| {
                ui.weak(format!("Edit these in {file}"));
                for child in &base.root.children {
                    inherited_node(ui, child);
                }
            });
        }
        let mut path = Vec::new();
        let mut clicked = None;
        self.layout.objects.clear();
        // A selection made elsewhere (on the canvas, by an Add button, by a command)
        // scrolls the tree to its row, once.
        let reveal = (self.layout.tree_shown != self.selected)
            .then(|| self.selected.clone())
            .flatten();
        self.layout.tree_shown = self.selected.clone();
        tree_node(
            ui,
            &c.root,
            &c.name,
            &mut path,
            self.selected.as_deref(),
            &mut clicked,
            &mut self.layout.objects,
            reveal.as_deref(),
        );
        if let Some(p) = clicked {
            self.selected = Some(p);
            self.error = None;
        }
        self.tree_drop(ui, &c, source, actions);
    }

    /// A widget from the palette dropped on a row of the Objects tree: into that element
    /// when it takes children, else after it in its parent. (On the canvas, a child
    /// that fills its parent, like a layout in a card, leaves nowhere to drop into the
    /// parent itself.)
    fn tree_drop(
        &mut self,
        ui: &egui::Ui,
        c: &perox_slint::syntax::Component,
        source: &str,
        actions: &mut Vec<Action>,
    ) {
        let Some(drag) = DragAndDrop::payload::<Drag>(ui.ctx()) else {
            return;
        };
        let (kind, moving) = match &*drag {
            Drag::New(k) => (k.clone(), None),
            Drag::Move(p) => match c.at(p) {
                Some(e) => (e.kind.clone(), Some(p.clone())),
                None => return,
            },
        };
        let kind = &kind;
        if catalog::is_non_visual(kind) {
            return; // the tray takes those
        }
        // Where the finger (or pointer) is, even in the frame it lifts: a touch ends its
        // hover as it lifts, so the hover position is gone just when the drop happens.
        let Some(pos) = ui.input(|i| i.pointer.interact_pos()) else {
            return;
        };
        let Some((path, row)) = self
            .layout
            .objects
            .iter()
            .find(|(_, r)| r.contains(pos))
            .cloned()
        else {
            return;
        };
        let Some(el) = c.at(&path) else {
            return;
        };
        let kind_of = |p: &[usize]| c.at(p).map(|e| e.kind.clone()).unwrap_or_default();
        let target = if catalog::accepts(&el.kind, kind) {
            Some((path.clone(), usize::MAX, true))
        } else if let Some((last, parent)) = path.split_last()
            && catalog::accepts(&kind_of(parent), kind)
        {
            Some((parent.to_vec(), last + 1, false))
        } else {
            None
        };
        let Some((parent, index, into)) = target else {
            return;
        };
        // Not into itself or what's inside it.
        if let Some(from) = &moving
            && parent.starts_with(from)
        {
            return;
        }
        let accent = ui.visuals().selection.bg_fill;
        let painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::unique("designer_tree_drop"),
        ));
        if into {
            painter.rect_stroke(row, 3.0, Stroke::new(2.0, accent), StrokeKind::Inside);
        } else {
            painter.hline(row.x_range(), row.bottom(), Stroke::new(2.0, accent));
        }
        if !ui.input(|i| i.pointer.any_released()) {
            return;
        }
        let kind = kind.clone();
        DragAndDrop::clear_payload(ui.ctx());
        let Some(from) = moving else {
            self.add(source, &kind, &parent, index, &[], actions);
            return;
        };
        if drop::is_noop(&from, &parent, index) {
            return;
        }
        let new_path = drop::moved_path(&from, &parent, index);
        let comp = c.name.clone();
        let mut work = source.to_owned();
        let mut result = free::step(
            &mut work,
            edit::move_element(source, &comp, &from, &parent, index),
        );
        // Into a layout: a position means nothing there.
        if catalog::is_layout(&kind_of(&parent)) {
            result = result.and_then(|()| free::strip(&mut work, &comp, &new_path, free::GEOMETRY));
        }
        if self.apply_text(actions, source, result.map(|()| work)) {
            self.selected = Some(new_path);
        }
    }

    // ---- inspector ----

    fn inspector(&mut self, ui: &mut egui::Ui, source: &str, actions: &mut Vec<Action>) {
        self.layout.props.clear();
        self.layout.fields.clear();
        self.layout.choices.clear();
        self.layout.panels.retain(|(n, _)| *n != "properties");
        self.layout.panels.push(("properties", ui.clip_rect()));
        let Some(path) = self.selected.clone() else {
            ui.weak("Select an element to edit it.");
            return;
        };
        let Some(c) = self.current().cloned() else {
            return;
        };
        let Some(el) = c.at(&path).cloned() else {
            return;
        };
        let base_kind = if path.is_empty() {
            self.base().map(|(b, _)| b.root.kind)
        } else {
            None
        };
        let spec = catalog::kind(&el.kind).or_else(|| base_kind.as_deref().and_then(catalog::kind));
        // A project or library component: its own `in` properties.
        let custom: Vec<PropSpec> = if spec.is_none() && !path.is_empty() {
            self.definition(source, &el.kind)
                .map(|d| {
                    d.properties
                        .iter()
                        .filter(|p| matches!(p.visibility.as_str(), "in" | "in-out"))
                        .map(|p| PropSpec {
                            name: p.name.clone().into(),
                            kind: match p.ty.as_deref() {
                                Some("string") => PropKind::Text,
                                Some("length") => PropKind::Length,
                                Some("int") => PropKind::Int,
                                Some("float") => PropKind::Float,
                                Some("bool") => PropKind::Bool,
                                Some("color" | "brush") => PropKind::Color,
                                Some("image") => PropKind::Image,
                                _ => PropKind::Source,
                            },
                            help: "Declared by the component",
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let parent_kind = path
            .split_last()
            .and_then(|(_, p)| c.at(p))
            .map(|p| p.kind.clone());

        ui.horizontal(|ui| {
            ui.add(catalog::icon(&el.kind).image(ui));
            ui.strong(&el.kind);
            if path.is_empty() {
                ui.weak(format!("component {}", c.name));
            }
        });
        if !path.is_empty() {
            ui.horizontal(|ui| {
                label_cell(ui, RichText::new("Name"))
                    .on_hover_text("The id other elements use (`name.text`)");
                let current = el.id.clone().unwrap_or_default();
                if let Some(new) = self.text_field(ui, &format!("{path:?}/#id"), &current, false) {
                    let id = new.trim();
                    let id = (!id.is_empty()).then_some(id);
                    match canvas::rename(source, &c.name, &path, id) {
                        Ok(r) => {
                            let follow = !r.callbacks.is_empty() || !r.properties.is_empty();
                            if self.apply_text(actions, source, Ok(r.text)) && follow {
                                actions.push(Action::Renamed {
                                    form: c.name.clone(),
                                    callbacks: r.callbacks,
                                    properties: r.properties,
                                });
                            }
                        }
                        Err(e) => {
                            self.apply(actions, Err(e));
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                label_cell(ui, RichText::new("Repeat / if")).on_hover_text(
                    "`for item in root.items` makes one per item; `if root.show` shows it only then. Empty: always one.",
                );
                let current = el.header.clone().unwrap_or_default();
                if let Some(new) = self.text_field(ui, &format!("{path:?}/#header"), &current, false) {
                    let h = new.trim();
                    let r = edit::set_header(source, &c.name, &path, (!h.is_empty()).then_some(h));
                    if r.is_err() {
                        self.error = Some("Write `for item in model` or `if condition`".into());
                    } else {
                        self.apply(actions, r);
                    }
                }
            });
            if let Some(bp) = self.breakpoint.clone()
                && let Some(at) = responsive::show_at(el.header.as_deref(), &bp, false)
            {
                use responsive::ShowAt;
                ui.horizontal(|ui| {
                    label_cell(ui, RichText::new("Show at")).on_hover_text(
                        "The window sizes it's there at: compact is below the form's breakpoint (a phone, a narrow window)",
                    );
                    for (to, label) in [
                        (ShowAt::All, "All sizes"),
                        (ShowAt::WideOnly, "Wide"),
                        (ShowAt::CompactOnly, "Compact"),
                    ] {
                        let r = ui.selectable_label(at == to, label);
                        self.layout
                            .fields
                            .push((format!("showat.{to:?}").to_lowercase(), r.rect));
                        if r.clicked() && at != to {
                            let h = responsive::header_for(to, &bp);
                            self.apply(
                                actions,
                                edit::set_header(source, &c.name, &path, h.as_deref()),
                            );
                        }
                    }
                });
            }
        }

        self.menu_buttons(ui, &el, &path, source, actions);
        self.action_rows(ui, &c, &el, &path, source, actions);
        if taborder::focusable(&el.kind) {
            let list = taborder::order(&c);
            if let Some(i) = list.iter().position(|p| *p == path) {
                ui.horizontal(|ui| {
                    label_cell(ui, RichText::new("Tab order")).on_hover_text(
                        "Where Tab brings this widget: the order of the .slint file",
                    );
                    ui.label(format!("{} of {}", i + 1, list.len()));
                    for (up, icon, tip) in [
                        (true, Icon::ArrowUp, "Earlier in the tab order"),
                        (false, Icon::ArrowDown, "Later in the tab order"),
                    ] {
                        if small_icon_button(ui, icon, tip).clicked() {
                            match taborder::step(source, &c.name, &path, up) {
                                Ok((text, new)) => {
                                    if self.apply_text(actions, source, Ok(text)) {
                                        self.selected = Some(new);
                                        self.show_tab_order = true;
                                    }
                                }
                                Err(e) => self.error = Some(e),
                            }
                        }
                    }
                });
            }
        }
        if perox_slint::data::target(&el.kind).is_some() {
            let r = egui::CollapsingHeader::new("Data")
                .default_open(true)
                .show(ui, |ui| self.data_rows(ui, &c, &el, &path, source, actions));
            self.note_section("Data", &r);
        }
        let known: Vec<PropSpec> = spec.map(|k| k.props.to_vec()).unwrap_or(custom);
        ui.add_space(4.0);
        if !known.is_empty() {
            let r = egui::CollapsingHeader::new("Properties")
                .default_open(true)
                .open(self.reveals(&known))
                .show(ui, |ui| {
                    self.prop_rows(ui, &c.name, &el, &path, &known, source, actions)
                });
            self.note_section("Properties", &r);
        }
        let geometry = catalog::has_geometry(&el.kind);
        let free_child = geometry && self.in_free_parent(&path);
        let mut layout: Vec<PropSpec> = Vec::new();
        if free_child {
            layout.extend_from_slice(catalog::FREE_CHILD);
        }
        // A part's own root (a component that isn't a window) sizes the part: how big it
        // wants to be, and how it stretches in the layouts it's placed in.
        let part_root = path.is_empty() && !c.is_window();
        if (!path.is_empty() || part_root) && geometry {
            layout.extend_from_slice(catalog::COMMON);
        }
        if geometry && (part_root || parent_kind.as_deref().is_some_and(catalog::is_layout)) {
            layout.extend_from_slice(catalog::LAYOUT_CHILD);
        }
        // A box layout places its children along it only: across it, a child can be
        // placed itself (a badge centred in its row: `y: (parent.height - self.height) / 2`).
        if geometry && !free_child {
            match parent_kind.as_deref() {
                Some(k)
                    if catalog::is_layout(k) && !catalog::is_grid(k) && k != "FlexboxLayout" =>
                {
                    let cross = if catalog::is_horizontal(k) { "y" } else { "x" };
                    layout.extend(
                        catalog::FREE_CHILD
                            .iter()
                            .filter(|p| p.name == cross)
                            .cloned(),
                    );
                }
                _ => {}
            }
        }
        if geometry && parent_kind.as_deref().is_some_and(catalog::is_grid) {
            layout.extend_from_slice(catalog::GRID_CHILD);
        }
        if geometry && parent_kind.as_deref() == Some("FlexboxLayout") {
            layout.extend_from_slice(catalog::FLEX_CHILD);
        }
        // Once only: a part that declares its own `enabled` has it in Properties.
        layout.retain(|l| !known.iter().any(|k| k.name == l.name));
        if !layout.is_empty() {
            let r = egui::CollapsingHeader::new("Size and layout")
                .default_open(free_child || part_root)
                .open(self.reveals(&layout))
                .show(ui, |ui| {
                    self.prop_rows(ui, &c.name, &el, &path, &layout, source, actions)
                });
            self.note_section("Size and layout", &r);
        }
        // What a screen reader says it is: elements people use (a Rectangle made into a
        // button), not layouts, which aren't drawn.
        let access: Vec<PropSpec> = if geometry && !catalog::is_layout(&el.kind) {
            catalog::ACCESSIBILITY
                .iter()
                .filter(|a| !known.iter().any(|k| k.name == a.name))
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        if !access.is_empty() {
            let set = access
                .iter()
                .any(|a| el.props.iter().any(|p| p.name == a.name));
            let r = egui::CollapsingHeader::new("Accessibility")
                .default_open(set)
                .open(self.reveals(&access))
                .show(ui, |ui| {
                    self.prop_rows(ui, &c.name, &el, &path, &access, source, actions)
                });
            self.note_section("Accessibility", &r);
        }
        // Properties in the file the catalog doesn't know (components, expressions).
        let other: Vec<PropSpec> = el
            .props
            .iter()
            .filter(|p| {
                !known
                    .iter()
                    .chain(&layout)
                    .chain(&access)
                    .any(|k| k.name == p.name.as_str())
            })
            .map(|p| PropSpec {
                name: p.name.clone().into(),
                kind: PropKind::Source,
                help: "Edited as a .slint expression",
            })
            .collect();
        if !other.is_empty() {
            let r = egui::CollapsingHeader::new("Other")
                .default_open(true)
                .open(self.reveals(&other))
                .show(ui, |ui| {
                    self.prop_rows(ui, &c.name, &el, &path, &other, source, actions)
                });
            self.note_section("Other", &r);
        }

        // Animations: properties that change smoothly instead of jumping.
        let animatable: Vec<String> = known
            .iter()
            .chain(&layout)
            .filter(|p| {
                matches!(
                    p.kind,
                    PropKind::Color | PropKind::Length | PropKind::Float | PropKind::Int
                )
            })
            .map(|p| p.name.to_string())
            .collect();
        if !animatable.is_empty() || !el.animations.is_empty() {
            let r = egui::CollapsingHeader::new("Animations")
                .default_open(!el.animations.is_empty())
                .show(ui, |ui| {
                    self.animation_rows(ui, &c.name, &el, &path, &animatable, source, actions)
                });
            self.note_section("Animations", &r);
        }

        if path.is_empty()
            && let Some((base, _)) = self.base()
        {
            let specs: Vec<PropSpec> = base
                .properties
                .iter()
                .filter(|p| matches!(p.visibility.as_str(), "in" | "in-out"))
                .map(|p| PropSpec {
                    name: p.name.clone().into(),
                    kind: PropKind::Source,
                    help: "From the base form; edited as a .slint expression",
                })
                .collect();
            if !specs.is_empty() {
                egui::CollapsingHeader::new(format!("From {}", base.name))
                    .default_open(true)
                    .show(ui, |ui| {
                        self.prop_rows(ui, &c.name, &el, &path, &specs, source, actions)
                    });
            }
        }
        // A project component's events are the callbacks it declares.
        let events = if spec.is_none() && !path.is_empty() {
            self.definition(source, &el.kind)
                .map_or(&[][..], |d| component_events(&el.kind, &d.callbacks))
        } else {
            catalog::events(&el.kind)
        };
        if !events.is_empty() {
            let r = egui::CollapsingHeader::new("Events")
                .default_open(true)
                .show(ui, |ui| {
                    self.events(ui, &c, &el, &path, events, source, actions)
                });
            self.note_section("Events", &r);
        }
    }

    /// One row per animated property (duration, easing, remove), and "Animate…" for the
    /// others.
    #[allow(clippy::too_many_arguments)]
    fn animation_rows(
        &mut self,
        ui: &mut egui::Ui,
        comp: &str,
        el: &Element,
        path: &[usize],
        animatable: &[String],
        source: &str,
        actions: &mut Vec<Action>,
    ) {
        const EASINGS: &[&str] = &[
            "linear",
            "ease",
            "ease-in",
            "ease-out",
            "ease-in-out",
            "ease-out-back",
            "ease-out-elastic",
            "ease-out-bounce",
        ];
        for a in &el.animations {
            for prop in &a.props {
                let duration = a.setting("duration").unwrap_or("250ms").to_owned();
                let easing = a.setting("easing").map(str::to_owned);
                ui.horizontal(|ui| {
                    label_cell(ui, RichText::new(prop.as_str()))
                        .on_hover_text("Changes to this property play out over the duration");
                    if let Some(new) =
                        self.text_field(ui, &format!("{path:?}/#anim/{prop}"), &duration, false)
                    {
                        self.apply(
                            actions,
                            edit::set_animation(source, comp, path, prop, &new, easing.as_deref()),
                        );
                    }
                    let shown = easing.clone().unwrap_or_else(|| "linear".into());
                    let mut picked = None;
                    egui::ComboBox::from_id_salt(format!("{path:?}/#easing/{prop}"))
                        .selected_text(&shown)
                        .width(110.0)
                        .show_ui(ui, |ui| {
                            for e in EASINGS {
                                if ui.selectable_label(shown == *e, *e).clicked() {
                                    picked = Some(*e);
                                }
                            }
                        });
                    if let Some(e) = picked {
                        self.apply(
                            actions,
                            edit::set_animation(source, comp, path, prop, &duration, Some(e)),
                        );
                    }
                    if small_icon_button(ui, Icon::X, "Stop animating it").clicked() {
                        self.apply(actions, edit::remove_animation(source, comp, path, prop));
                    }
                });
            }
        }
        let free: Vec<&String> = animatable
            .iter()
            .filter(|p| el.animation(p).is_none())
            .collect();
        if !free.is_empty() {
            ui.menu_button("Animate…", |ui| {
                for p in free {
                    if ui.button(p.as_str()).clicked() {
                        self.apply(
                            actions,
                            edit::set_animation(
                                source,
                                comp,
                                path,
                                p,
                                "200ms",
                                Some("ease-in-out"),
                            ),
                        );
                        ui.close();
                    }
                }
            });
        }
    }

    /// Actions (see [`actions`]): on the root, the list with "can be disabled" and a
    /// field for a new one; on a button or menu item, which action it runs; on a menu or
    /// a toolbar, "add an entry for this action".
    fn action_rows(
        &mut self,
        ui: &mut egui::Ui,
        c: &Component,
        el: &Element,
        path: &[usize],
        source: &str,
        out: &mut Vec<Action>,
    ) {
        let list = actions::list(c);
        let comp = c.name.clone();
        let apply = |this: &mut Self, out: &mut Vec<Action>, r: Result<String, EditError>| {
            this.apply_text(out, source, r);
        };
        if path.is_empty() {
            self.declarations(ui, c, source, out);
            let r = egui::CollapsingHeader::new("Actions")
                .default_open(true)
                .show(ui, |ui| {
                    if list.is_empty() {
                        ui.weak("Commands that menu items and buttons share.");
                    }
                    for a in &list {
                        ui.horizontal(|ui| {
                            label_cell(ui, RichText::new(&a.name).strong()).on_hover_text(
                                format!("callback {}(); used by {} element(s)", a.name, a.users.len()),
                            );
                            let mut on = a.enabled.is_some();
                            if ui
                                .checkbox(&mut on, "can be disabled")
                                .on_hover_text(format!(
                                    "Adds `in-out property <bool> {}` and binds `enabled` of everything that runs it",
                                    actions::enabled_name(&a.name)
                                ))
                                .changed()
                            {
                                apply(self, out, actions::set_can_disable(source, &comp, &a.name, on));
                            }
                            ui.weak(match a.users.len() {
                                1 => "1 use".to_owned(),
                                n => format!("{n} uses"),
                            });
                        });
                    }
                    ui.horizontal(|ui| {
                        label_cell(ui, RichText::new("New action").weak());
                        if let Some(name) = self.text_field(ui, "#new-action", "", false) {
                            let name = name.trim().replace('-', "_");
                            if !name.is_empty() {
                                apply(self, out, actions::add(source, &comp, &name, false));
                            }
                        }
                    });
                });
            self.note_section("Actions", &r);
            return;
        }
        // Built-in buttons and menu items, and project components with a parameterless
        // callback (a button of the project's own).
        let custom = (catalog::kind(&el.kind).is_none())
            .then(|| self.definition(source, &el.kind))
            .flatten()
            .and_then(|d| actions::component_trigger(&d));
        if let Some(event) = actions::trigger(&el.kind).or(custom.as_deref())
            && !list.is_empty()
            && (matches!(el.kind.as_str(), "Button" | "MenuItem") || custom.is_some())
        {
            let current = el
                .handler(event)
                .and_then(|h| h.forwards_to())
                .filter(|f| list.iter().any(|a| a.name == *f))
                .map(str::to_owned);
            ui.horizontal(|ui| {
                label_cell(ui, RichText::new("Action"))
                    .on_hover_text("Run one of the form's actions (and follow its enabled flag)");
                let r = egui::ComboBox::from_id_salt(format!("{path:?}/action"))
                    .selected_text(current.clone().unwrap_or_else(|| "none".into()))
                    .show_ui(ui, |ui| {
                        for a in &list {
                            let r = ui.selectable_label(
                                current.as_deref() == Some(a.name.as_str()),
                                &a.name,
                            );
                            self.layout
                                .choices
                                .push((format!("#action.{}", a.name), r.rect));
                            if r.clicked() {
                                apply(
                                    self,
                                    out,
                                    actions::use_action_on(
                                        source,
                                        &comp,
                                        path,
                                        &a.name,
                                        custom.as_deref(),
                                    ),
                                );
                            }
                        }
                    });
                self.layout.fields.push(("#action".into(), r.response.rect));
            });
        }
        let entry = match el.kind.as_str() {
            "Menu" => Some(("MenuItem", "Add item for")),
            k if catalog::is_layout(k) && catalog::is_horizontal(k) => {
                Some(("Button", "Add button for"))
            }
            _ => None,
        };
        if let Some((kind, label)) = entry
            && !list.is_empty()
        {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt(format!("{path:?}/add-for"))
                    .selected_text(format!("{label}…"))
                    .show_ui(ui, |ui| {
                        for a in &list {
                            if ui.selectable_label(false, &a.name).clicked() {
                                match actions::add_user(source, &comp, path, kind, &a.name) {
                                    Ok((text, new)) => {
                                        if self.apply_text(out, source, Ok(text)) {
                                            self.selected = Some(new);
                                        }
                                    }
                                    Err(e) => self.error = Some(e.to_string()),
                                }
                            }
                        }
                    });
            });
        }
    }

    /// The root's declared properties (not "use from code" aliases): what forms using a
    /// component set, and what a window shares with Rust. Remove, or declare a new one.
    fn declarations(
        &mut self,
        ui: &mut egui::Ui,
        c: &Component,
        source: &str,
        out: &mut Vec<Action>,
    ) {
        let r = egui::CollapsingHeader::new("Declared properties")
            .default_open(!c.is_window())
            .show(ui, |ui| {
                for p in c.properties.iter().filter(|p| p.alias.is_none()) {
                    ui.horizontal(|ui| {
                        label_cell(ui, RichText::new(&p.name).strong());
                        ui.weak(format!(
                            "{} {}",
                            p.visibility,
                            p.ty.as_deref().unwrap_or("?")
                        ));
                        let r = small_icon_button(ui, Icon::Trash2, "Remove the declaration");
                        self.layout
                            .fields
                            .push((format!("#decl-remove.{}", p.name), r.rect));
                        if r.clicked() {
                            self.apply(out, edit::remove_property_decl(source, &c.name, &p.name));
                        }
                    });
                }
                ui.horizontal(|ui| {
                    let name = self.buffers.entry("#decl-name".into()).or_default();
                    ui.add(
                        egui::TextEdit::singleline(name)
                            .hint_text("name")
                            .desired_width(90.0),
                    );
                    let ty = self
                        .buffers
                        .entry("#decl-type".into())
                        .or_insert_with(|| "string".into());
                    egui::ComboBox::from_id_salt("decl-type")
                        .selected_text(ty.as_str())
                        .width(70.0)
                        .show_ui(ui, |ui| {
                            for t in [
                                "string", "length", "int", "float", "bool", "brush", "image",
                                "[string]",
                            ] {
                                ui.selectable_value(ty, t.to_owned(), t);
                            }
                        });
                    let vis = if c.is_window() { "in-out" } else { "in" };
                    if ui
                        .button("Declare")
                        .on_hover_text(format!("`{vis} property <type> name;`"))
                        .clicked()
                    {
                        let name = self.buffers.get("#decl-name").cloned().unwrap_or_default();
                        let ty = self.buffers.get("#decl-type").cloned().unwrap_or_default();
                        let name = name.trim().replace(' ', "_");
                        if !name.is_empty() && c.property(&name).is_none() {
                            // A struct another file exports comes with its import.
                            let (ui_dir, _) = translations::location(&self.form_dir());
                            let imports =
                                components::struct_imports(&self.file, source, &ty, &ui_dir);
                            let result = edit::declare_property(
                                source, &c.name, vis, &name, &ty, None,
                            )
                            .map(|e| {
                                let mut work = edit::apply(source, &e);
                                for (n, from) in &imports {
                                    let e = edit::ensure_import(&work, n, from);
                                    work = edit::apply(&work, &e);
                                }
                                work
                            });
                            self.apply_text(out, source, result);
                            self.buffers.remove("#decl-name");
                        }
                    }
                });
            });
        self.note_section("Declared properties", &r);
    }

    /// Building menus: a menu bar takes menus; a menu takes items, separators and
    /// submenus; a context menu area takes its one menu. New entries go last and are
    /// selected, ready to be named.
    fn menu_buttons(
        &mut self,
        ui: &mut egui::Ui,
        el: &Element,
        path: &[usize],
        source: &str,
        actions: &mut Vec<Action>,
    ) {
        let offers: &[(&'static str, &str, Icon)] = match el.kind.as_str() {
            "MenuBar" => &[("Menu", "Add menu", Icon::SquareMenu)],
            "Menu" => &[
                ("MenuItem", "Add item", Icon::Menu),
                ("MenuSeparator", "Add separator", Icon::SeparatorHorizontal),
                ("Menu", "Add submenu", Icon::SquareMenu),
            ],
            "ContextMenuArea" if !el.children.iter().any(|c| c.kind == "Menu") => {
                &[("Menu", "Add its menu", Icon::SquareMenu)]
            }
            "Window" if path.is_empty() && !el.children.iter().any(|c| c.kind == "MenuBar") => {
                &[("MenuBar", "Add menu bar", Icon::PanelTop)]
            }
            _ => &[],
        };
        if offers.is_empty() {
            return;
        }
        self.layout.adds.clear();
        ui.horizontal_wrapped(|ui| {
            for (kind, label, icon) in offers {
                let r = ui.add(egui::Button::image_and_text(icon.image(ui), *label));
                self.layout.adds.push((kind, r.rect));
                if r.clicked() {
                    // A context menu's menu goes first, before the content it covers.
                    let index = if el.kind == "ContextMenuArea" {
                        0
                    } else {
                        usize::MAX
                    };
                    self.add(source, kind, path, index, &[], actions);
                }
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn prop_rows(
        &mut self,
        ui: &mut egui::Ui,
        comp: &str,
        el: &Element,
        path: &[usize],
        specs: &[PropSpec],
        source: &str,
        actions: &mut Vec<Action>,
    ) {
        let bp = self.breakpoint.clone();
        let size = self.size();
        let at_root = path.is_empty();
        for spec in specs {
            let value = el.prop(&spec.name).cloned();
            // The text written, for a value that may differ by size.
            let written = el
                .props
                .iter()
                .find(|p| p.name == spec.name)
                .and_then(|p| source.get(p.value_span.clone()))
                .map(str::to_owned);
            let by_size = bp.as_ref().and_then(|bp| {
                let w = written.as_deref()?;
                responsive::split(w, bp, at_root)?;
                Some(Value::parse(responsive::shown(w, size, bp, at_root)))
            });
            let differs = by_size.is_some();
            let value = by_size.or(value);
            let name = if value.is_some() {
                RichText::new(spec.name.as_ref()).strong()
            } else {
                RichText::new(spec.name.as_ref()).weak()
            };
            let row = ui.horizontal(|ui| {
                let r = label_cell(ui, name);
                if !spec.help.is_empty() {
                    r.on_hover_text(spec.help);
                }
                let start = ui.cursor().min;
                // Located only when drawn (a model property without a type has none).
                let drawn = self.expose_toggle(ui, comp, el, path, spec, source, actions);
                let mid = ui.cursor().min;
                if drawn {
                    self.layout.fields.push((
                        format!("expose.{}", spec.name),
                        Rect::from_min_max(start, egui::pos2(mid.x, ui.min_rect().max.y)),
                    ));
                }
                let edited = self.value_editor(ui, path, spec, value.as_ref());
                // A value for this size only: the other's in the text as well.
                let edited = match (edited, &bp) {
                    (Some(v), Some(bp)) => match responsive::write(
                        written.as_deref(),
                        &v,
                        size,
                        &spec.name,
                        bp,
                        at_root,
                    ) {
                        Ok(v) => Some(v),
                        Err(e) => {
                            self.error = Some(e.to_string());
                            None
                        }
                    },
                    (e, _) => e,
                };
                let wrote = edited.is_some();
                self.layout.fields.push((
                    spec.name.to_string(),
                    Rect::from_min_max(mid, ui.min_rect().max),
                ));
                if let Some(mut v) = edited {
                    // `password` would name an element called `password`: qualify it.
                    if matches!(spec.kind, PropKind::Choice(_))
                        && let Some(ty) = catalog::enum_type(&spec.name)
                        && self.current().is_some_and(|c| c.find(&v).is_some())
                    {
                        v = format!("{ty}.{v}");
                    }
                    match self.pending_import.take() {
                        // A new font: the property and its `import` in one undo step.
                        Some((name, from)) => {
                            let mut work = source.to_owned();
                            let result = free::step(
                                &mut work,
                                edit::set_property(source, comp, path, &spec.name, &v),
                            )
                            .map(|()| {
                                let e = match &name {
                                    Some(n) => edit::ensure_import(&work, n, &from),
                                    None => edit::ensure_file_import(&work, &from),
                                };
                                edit::apply(&work, &e)
                            });
                            self.apply_text(actions, source, result);
                        }
                        None => {
                            self.apply(
                                actions,
                                edit::set_property(source, comp, path, &spec.name, &v),
                            );
                        }
                    }
                }
                // Bound to an expression instead of a value: something the window has
                // (`root.total`) or a calculation. Values that are expressions already
                // show as one.
                let is_expr = matches!(value, Some(Value::Expr(_)) | Some(Value::Ident(_)));
                let binding = self
                    .binding
                    .as_ref()
                    .is_some_and(|(p, n)| p == path && *n == spec.name);
                if wrote && binding {
                    self.binding = None;
                }
                if !is_expr && !matches!(spec.kind, PropKind::Source | PropKind::Data(_)) {
                    let b = ui
                        .add(
                            egui::Button::image(if binding {
                                Icon::Variable.image(ui)
                            } else {
                                Icon::Variable.faded(ui)
                            })
                            .selected(binding)
                            .frame(false),
                        )
                        .on_hover_text(if binding {
                            "Type an expression and press Enter (click again for a plain value)"
                        } else {
                            "Bind to an expression: a value the window has (root.total) or a calculation"
                        });
                    self.layout
                        .fields
                        .push((format!("bind.{}", spec.name), b.rect));
                    if b.clicked() {
                        if binding {
                            self.binding = None;
                        } else {
                            self.binding = Some((path.to_vec(), spec.name.to_string()));
                            // An empty field for the expression, with the keyboard.
                            let key = format!("{path:?}/{}", spec.name);
                            self.buffers.insert(key.clone(), String::new());
                            self.focus_next = Some(key);
                        }
                    }
                }
                if differs {
                    let tail = bp
                        .as_ref()
                        .zip(written.as_deref())
                        .and_then(|(bp, w)| responsive::tail(w, bp, at_root))
                        .map(|t| format!("\nAt both sizes it adds: {t}"))
                        .unwrap_or_default();
                    let r = ui
                        .add(Icon::Smartphone.image(ui).max_height(14.0))
                        .on_hover_text(match size {
                            responsive::Size::Wide => format!("Different at the compact size{tail}"),
                            responsive::Size::Compact => format!(
                                "Changed for the compact size (x: back to the wide value){tail}"
                            ),
                        });
                    self.layout
                        .fields
                        .push((format!("bysize.{}", spec.name), r.rect));
                }
                let reset = value
                    .is_some()
                    .then(|| small_icon_button(ui, Icon::X, "Reset to the default"));
                if let Some(r) = &reset {
                    self.layout
                        .fields
                        .push((format!("reset.{}", spec.name), r.rect));
                }
                if reset.is_some_and(|r| r.clicked()) {
                    // At the compact size, a value changed for it goes back to the wide one.
                    let wide = match (&bp, written.as_deref(), size) {
                        (Some(bp), Some(w), responsive::Size::Compact) => {
                            responsive::split(w, bp, at_root).and_then(|(_, wide)| {
                                let (name, wide) = (&spec.name, wide.to_owned());
                                responsive::write(Some(w), &wide, size, name, bp, at_root).ok()
                            })
                        }
                        _ => None,
                    };
                    let r = match wide {
                        Some(w) => edit::set_property(source, comp, path, &spec.name, &w),
                        None => edit::remove_property(source, comp, path, &spec.name),
                    };
                    self.apply(actions, r);
                }
            });
            if self.reveal_prop.as_deref() == Some(spec.name.as_ref()) {
                row.response.scroll_to_me(Some(egui::Align::Center));
                self.reveal_prop = None;
            }
            self.layout
                .props
                .push((spec.name.to_string(), row.response.rect));
        }
    }

    /// The "use from code" toggle on a property row: exposes it as a root property
    /// (`in-out property <t> id_prop <=> id.prop;`), so Rust gets `get_`/`set_`. Whether
    /// it's there (a property of no known type has none: a space instead).
    #[allow(clippy::too_many_arguments)]
    fn expose_toggle(
        &mut self,
        ui: &mut egui::Ui,
        comp: &str,
        el: &Element,
        path: &[usize],
        spec: &PropSpec,
        source: &str,
        actions: &mut Vec<Action>,
    ) -> bool {
        let width = 16.0;
        // A project component's property: its declared type (`color`, not the `brush`
        // its field edits; `[LabelLine]`, which has no field), which the `<=>` must match.
        let declared = self.definition(source, &el.kind).and_then(|d| {
            d.properties
                .iter()
                .find(|p| p.name == spec.name)
                .and_then(|p| p.ty.clone())
        });
        if path.is_empty() || (catalog::slint_type(spec).is_none() && declared.is_none()) {
            ui.add_space(width + ui.spacing().item_spacing.x);
            return false;
        }
        let exposed = el.id.as_ref().and_then(|id| {
            self.current()?
                .exposing(&format!("{id}.{}", spec.name))
                .map(|p| p.name.clone())
        });
        let tip = match &exposed {
            Some(n) => {
                let r = perox_slint::codegen::rust_name(n);
                format!("Used from code: ui.get_{r}() and ui.set_{r}(…). Click to stop.")
            }
            None => "Use from code: adds get_/set_ methods for this property".to_owned(),
        };
        // In full colour when code can use it, washed out when not.
        let icon = if exposed.is_some() {
            Icon::Code.image(ui)
        } else {
            Icon::Code.faded(ui)
        }
        .fit_to_exact_size(Vec2::splat(13.0));
        let b = egui::Button::image(icon)
            .frame(false)
            .min_size(vec2(width, 0.0));
        if ui.add(b).on_hover_text(tip).clicked() {
            let result = match exposed {
                Some(_) => unexpose_property(source, comp, path, &spec.name),
                None => {
                    expose_property_as(source, comp, path, &spec.name, None, declared.as_deref())
                }
            }
            .map(|new| edit::diff(source, &new));
            self.apply(actions, result);
        }
        true
    }

    /// An editor for one property. Returns a new expression to write.
    fn value_editor(
        &mut self,
        ui: &mut egui::Ui,
        path: &[usize],
        spec: &PropSpec,
        value: Option<&Value>,
    ) -> Option<String> {
        let key = format!("{path:?}/{}", spec.name);
        let binding = self
            .binding
            .as_ref()
            .is_some_and(|(p, n)| p == path && *n == spec.name);
        // A value the editor can't show (an expression) is edited as source.
        let kind = match (spec.kind, value) {
            _ if binding => PropKind::Source,
            (PropKind::Keys, Some(Value::Expr(e))) if keys::inner(e).is_some() => PropKind::Keys,
            (PropKind::Keys, None) => PropKind::Keys,
            (PropKind::Color, Some(Value::Expr(e))) if brush::Linear::parse(e).is_some() => {
                PropKind::Color
            }
            (PropKind::Text, Some(Value::Expr(e))) if perox_slint::i18n::tr_text(e).is_some() => {
                PropKind::Text
            }
            (PropKind::Image, Some(Value::Expr(e))) if resources::image_path(e).is_some() => {
                PropKind::Image
            }
            (_, Some(Value::Expr(_))) => PropKind::Source,
            // A name where a value of the property's own type was expected
            // (`item.symbol`, `root.up`): it's an expression. Only enum choices, theme
            // colours and data are names.
            (PropKind::Choice(_), Some(Value::Ident(_))) => spec.kind,
            (PropKind::Color, Some(Value::Ident(i))) if i.starts_with("Palette.") => spec.kind,
            (PropKind::Data(_) | PropKind::Source, _) => spec.kind,
            (_, Some(Value::Ident(_))) => PropKind::Source,
            // A value of another type (a number in a text property…): as source too.
            (PropKind::Text | PropKind::Font, Some(v)) if v.as_str().is_none() => PropKind::Source,
            (PropKind::Bool, Some(v)) if v.as_bool().is_none() => PropKind::Source,
            (k, _) => k,
        };
        match kind {
            PropKind::Keys => {
                let current = match value {
                    Some(Value::Expr(e)) => keys::inner(e).unwrap_or_default().to_owned(),
                    _ => String::new(),
                };
                if self.recording.as_deref() == Some(key.as_str()) {
                    let press = ui.input(|i| {
                        i.events.iter().find_map(|e| match e {
                            egui::Event::Key {
                                key,
                                pressed: true,
                                modifiers,
                                ..
                            } => Some((*key, *modifiers)),
                            _ => None,
                        })
                    });
                    let r = ui.add(
                        egui::Button::new(RichText::new("Press a shortcut…").italics())
                            .selected(true),
                    );
                    if let Some((k, m)) = press {
                        self.recording = None;
                        if k == egui::Key::Escape && m.is_none() {
                            return None;
                        }
                        // Don't let the press also act in the designer (Delete, arrows).
                        ui.input_mut(|i| {
                            i.events.retain(|e| !matches!(e, egui::Event::Key { .. }))
                        });
                        return keys::from_press(k, m).map(|t| keys::expr(&t));
                    }
                    if r.clicked() || r.clicked_elsewhere() {
                        self.recording = None;
                    }
                    return None;
                }
                let shown = if current.is_empty() {
                    "none".to_owned()
                } else {
                    keys::display(
                        &current,
                        perox_platform::MODIFIER == perox_platform::Modifier::Command,
                    )
                };
                let r = ui.button(shown).on_hover_text(format!(
                    "Click, then press the shortcut (Esc cancels). In the file: {}",
                    if current.is_empty() {
                        "unset".into()
                    } else {
                        keys::expr(&current)
                    }
                ));
                if r.clicked() {
                    self.recording = Some(key.clone());
                }
                None
            }
            PropKind::Image => {
                let current = match value {
                    Some(Value::Expr(e)) => resources::image_path(e),
                    _ => None,
                };
                let shown = current
                    .as_deref()
                    .map(|c| c.rsplit('/').next().unwrap_or(c).to_owned())
                    .unwrap_or_else(|| "none".into());
                let mut picked = None;
                egui::ComboBox::from_id_salt(&key)
                    .selected_text(shown)
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        for rel in self.project_images() {
                            if ui
                                .selectable_label(current.as_deref() == Some(rel.as_str()), &rel)
                                .clicked()
                            {
                                picked = Some(resources::image_url(&rel));
                            }
                        }
                        ui.separator();
                        if ui.button("Choose a file…").clicked() {
                            picked = self
                                .choose_resource("images", &key)
                                .map(|rel| resources::image_url(&rel));
                        }
                        if ui.button("Choose an icon…").clicked() {
                            self.icon_pick = Some((key.clone(), String::new()));
                        }
                    });
                if let Some(file) = self.answer_for(&key) {
                    picked = self
                        .import_resource("images", &file)
                        .map(|rel| resources::image_url(&rel));
                }
                if matches!(&self.icon_answer, Some((k, _)) if *k == key) {
                    picked = self
                        .icon_answer
                        .take()
                        .map(|(_, rel)| resources::image_url(&rel));
                }
                picked
            }
            PropKind::Font => {
                let current = value.and_then(Value::as_str).map(str::to_owned);
                let fonts = resources::imported_fonts(&self.doc, &self.form_dir());
                let mut picked = None;
                egui::ComboBox::from_id_salt(&key)
                    .selected_text(current.clone().unwrap_or_else(|| "default".into()))
                    .width(150.0)
                    // Open while a font's name is typed into it.
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show_ui(ui, |ui| {
                        for (family, file) in &fonts {
                            let r = ui
                                .selectable_label(
                                    current.as_deref() == Some(family.as_str()),
                                    family,
                                )
                                .on_hover_text(file.as_str());
                            self.layout
                                .choices
                                .push((format!("{}.{family}", spec.name), r.rect));
                            if r.clicked() {
                                picked = Some(perox_slint::syntax::quote(family));
                                ui.close();
                            }
                        }
                        if !fonts.is_empty() {
                            ui.separator();
                        }
                        // A font installed on the computer (Menlo, Segoe UI): by its name.
                        let name_key = format!("{key}/installed-font");
                        let mut name = self.buffers.get(&name_key).cloned().unwrap_or_default();
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut name)
                                .hint_text("Installed font, by name")
                                .desired_width(150.0),
                        );
                        self.layout
                            .choices
                            .push((format!("{}.#installed", spec.name), r.rect));
                        if r.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            && !name.trim().is_empty()
                        {
                            picked = Some(perox_slint::syntax::quote(name.trim()));
                            name.clear();
                            ui.close();
                        }
                        self.buffers.insert(name_key, name);
                        let r = ui.button("Add a font file…");
                        self.layout
                            .choices
                            .push((format!("{}.#add-file", spec.name), r.rect));
                        if r.clicked() {
                            ui.close();
                            if let Some(rel) = self.choose_resource("fonts", &key) {
                                picked = self.use_font(rel);
                            }
                        }
                    });
                if let Some(file) = self.answer_for(&key)
                    && let Some(rel) = self.import_resource("fonts", &file)
                {
                    picked = self.use_font(rel);
                }
                picked
            }
            PropKind::Duration => {
                // Shown and edited in milliseconds; written as `2s` when it's whole seconds.
                let current = match value {
                    Some(Value::Num(n, unit)) => Some(match unit.as_str() {
                        "s" => n * 1000.0,
                        _ => *n,
                    }),
                    _ => None,
                };
                let mut n = current.unwrap_or(1000.0);
                let r = ui.add(
                    egui::DragValue::new(&mut n)
                        .speed(10.0)
                        .range(0.0..=f64::MAX)
                        .fixed_decimals(0)
                        .suffix(" ms"),
                );
                (r.changed() && !r.dragged() || r.drag_stopped()).then(|| {
                    let ms = n.round().max(0.0) as i64;
                    if ms % 1000 == 0 && ms > 0 {
                        format!("{}s", ms / 1000)
                    } else {
                        format!("{ms}ms")
                    }
                })
            }
            PropKind::Text => {
                let tr = match value {
                    Some(Value::Expr(e)) => perox_slint::i18n::tr_text(e),
                    _ => None,
                };
                let translatable = tr.is_some();
                let current = tr
                    .or_else(|| value.and_then(Value::as_str).map(str::to_owned))
                    .unwrap_or_default();
                let wrap = |t: &str, on: bool| {
                    if on {
                        perox_slint::i18n::tr(t)
                    } else {
                        perox_slint::syntax::quote(t)
                    }
                };
                let mut out = self
                    .text_field(ui, &key, &current, false)
                    .map(|t| wrap(&t, translatable));
                let r = ui
                    .add(
                        egui::Button::image(if translatable {
                            Icon::Languages.image(ui)
                        } else {
                            Icon::Languages.faded(ui)
                        })
                        .selected(translatable)
                        .frame(false),
                    )
                    .on_hover_text(if translatable {
                        "Translatable (@tr): click to make it plain text"
                    } else {
                        "Make it translatable (@tr)"
                    });
                if r.clicked() && (value.is_some() || !current.is_empty()) {
                    out = Some(wrap(&current, !translatable));
                }
                out
            }
            PropKind::Length | PropKind::Int | PropKind::Float => {
                let live = self
                    .live
                    .iter()
                    .find(|(p, n, _)| p == path && *n == spec.name)
                    .map(|(_, _, v)| Value::parse(v));
                let shown = live.as_ref().or(value);
                // A length keeps its own unit (100%, 2rem, 10phx); px when it has none.
                let unit: String = match (kind, shown) {
                    (PropKind::Length, Some(Value::Num(_, u)))
                        if LENGTH_UNITS.contains(&u.as_str()) =>
                    {
                        u.clone()
                    }
                    (PropKind::Length, _) => "px".into(),
                    _ => String::new(),
                };
                let typed_unit = std::cell::RefCell::new(None::<String>);
                // Whether a number was typed and entered (not only dragged).
                let entered = std::cell::Cell::new(false);
                let current = shown.and_then(Value::as_f64);
                let unset = current.is_none();
                let mut n = current.unwrap_or(0.0);
                let mut dv = egui::DragValue::new(&mut n).speed(if kind == PropKind::Float {
                    0.05
                } else {
                    0.5
                });
                if kind == PropKind::Int {
                    dv = dv.fixed_decimals(0);
                }
                if kind != PropKind::Length {
                    dv = dv.custom_parser(|t| {
                        let n = t.trim().parse().ok();
                        entered.set(n.is_some());
                        n
                    });
                }
                if kind == PropKind::Length {
                    // Typed with a unit (`100%`), it takes that unit.
                    dv = dv.custom_parser(|t| {
                        let t = t.trim();
                        let at = t
                            .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+')))
                            .unwrap_or(t.len());
                        let (num, u) = (t[..at].trim(), t[at..].trim());
                        if !u.is_empty() {
                            if !LENGTH_UNITS.contains(&u) {
                                return None;
                            }
                            *typed_unit.borrow_mut() = Some(u.to_owned());
                        }
                        let n = num.parse().ok();
                        entered.set(n.is_some());
                        n
                    });
                }
                let suffix = format!(" {unit}");
                if unset {
                    // Not set in the file: Slint decides (layout, style default).
                    dv = dv.custom_formatter(|_, _| "auto".to_owned());
                } else if !unit.is_empty() {
                    dv = dv.suffix(suffix);
                }
                let r = ui.add(dv);
                // Typed with another unit, the same number is still a change (100px to 100%).
                let typed_unit = typed_unit.into_inner();
                let new_unit = typed_unit.as_ref().is_some_and(|u| *u != unit);
                // Unset ("auto"), its number is 0 underneath: typing 0 is still setting it.
                let set_unset = unset && entered.get();
                let unit = typed_unit.unwrap_or(unit);
                // Dragged, a length goes in whole pixels; typed, it keeps its fraction
                // (a 1.5px border), to the hundredth.
                let text = |n: f64, typed: bool| match kind {
                    PropKind::Float => {
                        let s = format!("{n:.3}");
                        s.trim_end_matches('0').trim_end_matches('.').to_owned()
                    }
                    PropKind::Length if typed => {
                        let s = format!("{n:.2}");
                        format!("{}{unit}", s.trim_end_matches('0').trim_end_matches('.'))
                    }
                    _ => format!("{}{unit}", n.round() as i64),
                };
                if r.dragged() && r.changed() {
                    self.live = vec![(path.to_vec(), spec.name.to_string(), text(n, false))];
                    None
                } else if r.drag_stopped() {
                    self.live.clear();
                    Some(text(n, false))
                } else if r.changed() || new_unit || set_unset {
                    Some(text(n, true))
                } else {
                    None
                }
            }
            PropKind::Bool => {
                // Unset: the documented default, e.g. "(true)" for `enabled`.
                let default = spec.help.starts_with("(true)");
                let mut b = value.and_then(Value::as_bool).unwrap_or(default);
                ui.checkbox(&mut b, "").changed().then(|| b.to_string())
            }
            PropKind::Color => {
                let palette = match value {
                    Some(Value::Ident(i)) => i.strip_prefix("Palette.").map(str::to_owned),
                    _ => None,
                };
                let mut picked = None;
                let gradient = match value {
                    Some(Value::Expr(e)) => brush::Linear::parse(e),
                    _ => None,
                };
                if let Some(mut g) = gradient.clone() {
                    // First and last stop, and the direction.
                    let last = g.stops.len() - 1;
                    let mut changed = false;
                    for i in [0, last] {
                        let [r, gr, b, a] = g.stops[i].0;
                        let mut c = Color32::from_rgba_unmultiplied(r, gr, b, a);
                        if egui::color_picker::color_edit_button_srgba(
                            ui,
                            &mut c,
                            egui::color_picker::Alpha::OnlyBlend,
                        )
                        .changed()
                        {
                            g.stops[i].0 = c.to_srgba_unmultiplied();
                            changed = true;
                        }
                    }
                    let r = ui
                        .add(
                            egui::DragValue::new(&mut g.angle)
                                .range(0.0..=360.0)
                                .speed(1.0)
                                .suffix("°"),
                        )
                        .on_hover_text(
                            "Direction: 0° bottom to top, 90° left to right, 180° top to bottom",
                        );
                    if changed || (r.changed() && !r.dragged()) || r.drag_stopped() {
                        picked = Some(g.to_source());
                    }
                } else if let Some(name) = &palette {
                    // A theme colour: follows the style and light/dark.
                    ui.label(RichText::new(name).italics())
                        .on_hover_text(format!(
                            "Palette.{name}: the style's colour, light or dark"
                        ));
                } else {
                    let mut c = match value {
                        Some(Value::Color([r, g, b, a])) => {
                            Color32::from_rgba_unmultiplied(*r, *g, *b, *a)
                        }
                        _ => ui.visuals().text_color(),
                    };
                    if egui::color_picker::color_edit_button_srgba(
                        ui,
                        &mut c,
                        egui::color_picker::Alpha::OnlyBlend,
                    )
                    .changed()
                    {
                        picked = Some(Value::Color(c.to_srgba_unmultiplied()).to_source());
                    }
                }
                ui.menu_image_button(Icon::Paintbrush.image(ui), |ui| {
                    match &gradient {
                        Some(g) => {
                            if ui.button("Solid colour").clicked() {
                                picked = Some(Value::Color(g.stops[0].0).to_source());
                            }
                        }
                        None => {
                            if ui.button("Gradient").clicked() {
                                let base = match value {
                                    Some(Value::Color(c)) => *c,
                                    _ => [0x3b, 0x82, 0xf6, 0xff],
                                };
                                picked = Some(brush::Linear::from_color(base).to_source());
                            }
                        }
                    }
                    ui.separator();
                    ui.label(
                        RichText::new("Theme colours: follow the style and light/dark")
                            .small()
                            .weak(),
                    );
                    for name in PALETTE_COLORS {
                        if ui
                            .selectable_label(palette.as_deref() == Some(*name), *name)
                            .clicked()
                        {
                            self.pending_import =
                                Some((Some("Palette".into()), catalog::STD_WIDGETS.into()));
                            picked = Some(format!("Palette.{name}"));
                        }
                    }
                })
                .response
                .on_hover_text("Use a theme colour");
                picked
            }
            PropKind::Items => {
                let current = match value {
                    Some(Value::List(items)) => items
                        .iter()
                        .map(|v| v.as_str().map_or_else(|| v.to_source(), str::to_owned))
                        .collect::<Vec<_>>()
                        .join("\n"),
                    _ => String::new(),
                };
                self.text_field(ui, &key, &current, true).map(|t| {
                    Value::List(
                        t.lines()
                            .filter(|l| !l.trim().is_empty())
                            .map(|l| Value::Str(l.to_owned()))
                            .collect(),
                    )
                    .to_source()
                })
            }
            PropKind::Choice(options) => {
                let current = match value {
                    Some(Value::Ident(i)) => Some(i.rsplit('.').next().unwrap_or(i).to_owned()),
                    _ => None,
                };
                let mut picked = None;
                let mut drawn = Vec::new();
                egui::ComboBox::from_id_salt(&key)
                    .selected_text(current.clone().unwrap_or_else(|| "default".into()))
                    .show_ui(ui, |ui| {
                        for o in options {
                            let r = ui.selectable_label(current.as_deref() == Some(o), *o);
                            drawn.push((format!("{}.{o}", spec.name), r.rect));
                            if r.clicked() {
                                picked = Some((*o).to_owned());
                            }
                        }
                    });
                // Its choices, while it's open: designer.field.<prop>.<choice>.
                self.layout.choices.extend(drawn);
                picked
            }
            PropKind::Source | PropKind::Data(_) => {
                let current = value.map(Value::to_source).unwrap_or_default();
                self.text_field(ui, &key, &current, false)
                    .filter(|t| !t.trim().is_empty())
            }
        }
    }

    /// A section's header, for view.locate: `#section.<title>`, and `#section-closed.<title>`
    /// while it's closed (its fields aren't drawn then).
    fn note_section<R>(&mut self, title: &str, r: &egui::CollapsingResponse<R>) {
        let rect = r.header_response.rect;
        self.layout.fields.push((format!("#section.{title}"), rect));
        if r.body_returned.is_none() {
            self.layout
                .fields
                .push((format!("#section-closed.{title}"), rect));
        }
    }

    /// Each callback the element offers, with the root callback it forwards to. The
    /// arrow opens (or creates) the Rust handler.
    #[allow(clippy::too_many_arguments)]
    fn events(
        &mut self,
        ui: &mut egui::Ui,
        c: &Component,
        el: &Element,
        path: &[usize],
        events: &[catalog::Event],
        source: &str,
        actions: &mut Vec<Action>,
    ) {
        for event in events {
            ui.horizontal(|ui| {
                label_cell(ui, RichText::new(event.name));
                let handler = el.handler(event.name);
                let forwards = handler.and_then(|h| h.forwards_to()).map(str::to_owned);
                if handler.is_some() && forwards.is_none() {
                    // Hand-written code in the callback: leave it to the Source view.
                    ui.weak("code in .slint");
                    return;
                }
                let key = format!("{path:?}/on {}", event.name);
                if let Some(new) =
                    self.text_field(ui, &key, forwards.as_deref().unwrap_or(""), false)
                {
                    let new = new.trim();
                    if new.is_empty() {
                        self.apply(
                            actions,
                            edit::remove_handler(source, &c.name, path, event.name),
                        );
                    } else {
                        self.wire(source, c, path, event, new, actions);
                    }
                }
                if small_icon_button(
                    ui,
                    Icon::ArrowRight,
                    "Go to the handler (adds it if needed)",
                )
                .clicked()
                {
                    actions.extend(self.go_to_handler(source, path, event.name));
                }
            });
        }
    }

    /// "Go to handler" for `event` of the element at `path`: wires it to a root callback
    /// (`<id>_<event>`) if it isn't yet, and asks the IDE to open the Rust method.
    pub fn go_to_handler(&mut self, source: &str, path: &[usize], event: &str) -> Vec<Action> {
        self.sync(source);
        let mut actions = Vec::new();
        let Some(c) = self.current().cloned() else {
            return actions;
        };
        let Some(el) = c.at(path).cloned() else {
            self.error = Some("no such element".into());
            return actions;
        };
        let Some(ev) = catalog::events(&el.kind)
            .iter()
            .find(|e| e.name == event)
            .copied()
        else {
            self.error = Some(format!("{} has no `{event}` event", el.kind));
            return actions;
        };
        let handler = el.handler(event);
        let forwards = handler.and_then(|h| h.forwards_to()).map(str::to_owned);
        if handler.is_some() && forwards.is_none() {
            self.error = Some(format!(
                "`{event}` has code in the .slint file; edit it in Source"
            ));
            return actions;
        }
        let method = forwards.clone().unwrap_or_else(|| {
            let who = el.id.clone().unwrap_or_else(|| catalog::kebab(&el.kind));
            format!("{who}-{event}").replace('-', "_")
        });
        if forwards.is_some() || self.wire(source, &c, path, &ev, &method, &mut actions) {
            actions.push(Action::OpenHandler {
                form: c.name.clone(),
                method: perox_slint::codegen::rust_name(&method),
                params: ev
                    .params
                    .iter()
                    .map(|(n, t)| {
                        (
                            perox_slint::codegen::rust_name(n),
                            perox_slint::codegen::rust_type(t)
                                .unwrap_or("()")
                                .to_owned(),
                        )
                    })
                    .collect(),
            });
        }
        actions
    }

    /// `event(args) => { root.method(args); }` plus `callback method(…);` on the root.
    fn wire(
        &mut self,
        source: &str,
        c: &Component,
        path: &[usize],
        event: &catalog::Event,
        method: &str,
        actions: &mut Vec<Action>,
    ) -> bool {
        // The event as the inspector lists it: a project component's callbacks have
        // their parameters there, not in the catalog.
        let result = wire_event_with(source, &c.name, path, event.name, event.params, method);
        self.apply_text(actions, source, result)
    }

    /// A text field that writes back when you press Enter or leave it.
    fn text_field(
        &mut self,
        ui: &mut egui::Ui,
        key: &str,
        current: &str,
        multiline: bool,
    ) -> Option<String> {
        let buf = self
            .buffers
            .entry(key.to_owned())
            .or_insert_with(|| current.to_owned());
        let edit = if multiline {
            egui::TextEdit::multiline(buf).desired_rows(3)
        } else {
            egui::TextEdit::singleline(buf)
        };
        // What's left of the row, less room for the buttons after it (translate, bind,
        // reset): a row wider than the panel would widen the panel, every frame.
        let width = (ui.available_width() - 78.0).max(60.0);
        let r = ui.add(edit.desired_width(width).id_salt(key));
        if self.focus_next.as_deref() == Some(key) {
            self.focus_next = None;
            r.request_focus();
            return None;
        }
        if let Some(name) = key.rsplit('/').next() {
            self.layout.fields.push((name.to_owned(), r.rect));
        }
        if r.has_focus() {
            return None;
        }
        let text = self.buffers.remove(key)?;
        (r.lost_focus() && text != current).then_some(text)
    }
}

/// Wires `event` of the element at `path` to the root callback `method`:
/// `event(args) => { root.method(args); }`, declaring `callback method(args);` on the
/// component if needed. Returns the new source.
pub fn wire_event(
    source: &str,
    comp: &str,
    path: &[usize],
    event: &str,
    method: &str,
) -> Result<String, EditError> {
    let doc = perox_slint::parse(source);
    let kind = doc
        .component(comp)
        .and_then(|c| c.at(path))
        .map(|e| e.kind.clone())
        .ok_or(EditError::NoSuchElement)?;
    let spec = catalog::events(&kind).iter().find(|e| e.name == event);
    if spec.is_some_and(|e| e.code_only) {
        return Err(EditError::NeedsCode(event.to_owned()));
    }
    let params: &[(&str, &str)] = spec.map_or(&[], |e| e.params);
    wire_event_with(source, comp, path, event, params, method)
}

/// [`wire_event`] with the event's parameters given (a project component's callback's).
pub fn wire_event_with(
    source: &str,
    comp: &str,
    path: &[usize],
    event: &str,
    params: &[(&str, &str)],
    method: &str,
) -> Result<String, EditError> {
    let names: Vec<&str> = params.iter().map(|(n, _)| *n).collect();
    let decl: Vec<(Option<&str>, &str)> = params.iter().map(|(n, t)| (Some(*n), *t)).collect();
    // A callback that's already declared is called as declared: one with no arguments
    // (shared by events that give different ones) gets none; one that takes as many as
    // the event gives gets the event's. Anything else would break the form.
    let existing = perox_slint::parse(source)
        .components
        .iter()
        .find(|c| c.name == comp)
        .and_then(|c| c.callback(method).map(|cb| cb.params.len()));
    let args: &[&str] = match existing {
        Some(0) => &[],
        Some(k) if k != names.len() => {
            return Err(EditError::Arguments(
                method.to_owned(),
                k,
                event.to_owned(),
                names.len(),
            ));
        }
        _ => &names,
    };
    let body = format!("root.{method}({});", args.join(", "));
    let mut work = source.to_owned();
    free::step(
        &mut work,
        edit::set_handler(source, comp, path, event, &names, &body),
    )?;
    let s = work.clone();
    free::step(&mut work, edit::add_callback(&s, comp, method, &decl))?;
    Ok(work)
}

/// Exposes property `prop` of the element at `path` to code: names the element if
/// needed, then declares `in-out property <type> <id>_<prop> <=> <id>.<prop>;` on the
/// component. Returns the new source.
pub fn expose_property(
    source: &str,
    comp: &str,
    path: &[usize],
    prop: &str,
) -> Result<String, EditError> {
    expose_property_as(source, comp, path, prop, None, None)
}

/// [`expose_property`] under a name of your choosing (`text` rather than `field_text`):
/// how a component passes an inner widget's property through as its own.
pub fn expose_property_as(
    source: &str,
    comp: &str,
    path: &[usize],
    prop: &str,
    as_name: Option<&str>,
    // The property's type when the element is a project component (its declaration's).
    custom_ty: Option<&str>,
) -> Result<String, EditError> {
    let doc = perox_slint::parse(source);
    let c = doc
        .component(comp)
        .ok_or_else(|| EditError::NoSuchComponent(comp.into()))?;
    let el = c.at(path).ok_or(EditError::NoSuchElement)?;
    if path.is_empty() {
        return Err(EditError::Root);
    }
    let spec = catalog::kind(&el.kind)
        .into_iter()
        .flat_map(|k| k.props.iter())
        .chain(catalog::COMMON)
        .chain(catalog::FREE_CHILD)
        .chain(catalog::ACCESSIBILITY)
        .find(|p| p.name == prop);
    let ty = spec
        .and_then(catalog::slint_type)
        .or(custom_ty)
        .ok_or_else(|| {
            EditError::InvalidName(format!("{prop} (can't expose this property yet)"))
        })?;
    let mut work = source.to_owned();
    let id = match &el.id {
        Some(id) => id.clone(),
        None => {
            let id = unique_id(c, &catalog::snake(&el.kind));
            free::step(&mut work, edit::set_id(source, comp, path, Some(&id)))?;
            id
        }
    };
    let name = as_name.map_or_else(|| format!("{id}_{prop}").replace('-', "_"), str::to_owned);
    // A name of your choosing mustn't take over another property (the default one is
    // simply already exposed: nothing to do).
    if as_name.is_some()
        && c.property(&name)
            .is_some_and(|p| p.alias.as_deref() != Some(&format!("{id}.{prop}")))
    {
        return Err(EditError::InvalidName(format!(
            "{name} (there's already a property with this name)"
        )));
    }
    let s = work.clone();
    // Inside a `for` or `if` (a page shown only sometimes), the element's id can't be
    // reached from the root, so an alias (`<=> id.prop`) won't compile: bind it instead.
    let hidden = (1..=path.len()).any(|n| c.at(&path[..n]).is_some_and(|e| e.header.is_some()));
    if catalog::binding_only(&el.kind, prop) || hidden {
        // The root property takes over the current value, and the element binds to it.
        let current = el
            .props
            .iter()
            .find(|p| p.name == prop)
            .map(|p| p.value.to_source());
        free::step(
            &mut work,
            edit::add_property(&s, comp, &name, ty, current.as_deref()),
        )?;
        let s = work.clone();
        // An ordinary property inside a for/if binds both ways, as an alias would; one
        // Slint won't alias takes the root's value one way.
        let bind = if catalog::binding_only(&el.kind, prop) {
            format!("root.{name}")
        } else {
            format!("<=> root.{name}")
        };
        free::step(&mut work, edit::set_property(&s, comp, path, prop, &bind))?;
    } else {
        free::step(
            &mut work,
            edit::expose_property(&s, comp, &name, ty, &format!("{id}.{prop}")),
        )?;
    }
    Ok(work)
}

/// Stops using a property from code: removes the root property, and for a bound one
/// (see [`catalog::binding_only`]) gives the element back the property's value.
pub fn unexpose_property(
    source: &str,
    comp: &str,
    path: &[usize],
    prop: &str,
) -> Result<String, EditError> {
    let doc = perox_slint::parse(source);
    let c = doc
        .component(comp)
        .ok_or_else(|| EditError::NoSuchComponent(comp.into()))?;
    let el = c.at(path).ok_or(EditError::NoSuchElement)?;
    let Some(id) = &el.id else {
        return Ok(source.to_owned());
    };
    let Some(decl) = c.exposing(&format!("{id}.{prop}")).cloned() else {
        return Ok(source.to_owned());
    };
    let mut work = source.to_owned();
    if decl.alias.is_none() {
        let value = edit::property_initial_value(source, comp, &decl.name);
        let s = work.clone();
        match value {
            Some(v) => free::step(&mut work, edit::set_property(&s, comp, path, prop, &v))?,
            None => free::step(&mut work, edit::remove_property(&s, comp, path, prop))?,
        }
    }
    let s = work.clone();
    free::step(&mut work, edit::remove_property_decl(&s, comp, &decl.name))?;
    Ok(work)
}

/// The deepest element under `p` (rects are parents first), skipping `excluded` and its
/// children.
fn hit(rects: &[(Vec<usize>, Rect)], p: Pos2, excluded: Option<&[usize]>) -> Option<Vec<usize>> {
    rects
        .iter()
        .rev()
        .find(|(path, r)| r.contains(p) && !excluded.is_some_and(|e| path.starts_with(e)))
        .map(|(path, _)| path.clone())
}

/// Replaces whole-word `old` (a Slint identifier) with `new`.
fn replace_word(text: &str, old: &str, new: &str) -> String {
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(old) {
        let before_ok = rest[..i].chars().last().is_none_or(|c| !is_ident(c));
        let after = &rest[i + old.len()..];
        let after_ok = after.chars().next().is_none_or(|c| !is_ident(c));
        out.push_str(&rest[..i]);
        out.push_str(if before_ok && after_ok { new } else { old });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// `button1`, `button2`, …: the first id not already in the component.
pub fn unique_id(c: &Component, base: &str) -> String {
    (1..)
        .map(|n| format!("{base}{n}"))
        .find(|id| c.find(id).is_none())
        .unwrap_or_else(|| base.to_owned())
}

/// Numbered badges on the focusable widgets, in tab order.
fn tab_badges(ui: &egui::Ui, c: &Component, rects: &[(Vec<usize>, Rect)]) {
    let accent = ui.visuals().selection.bg_fill;
    let font = egui::FontId::proportional(11.0);
    for (n, path) in taborder::order(c).iter().enumerate() {
        let Some((_, r)) = rects.iter().find(|(p, _)| p == path) else {
            continue;
        };
        let center = r.left_top() + vec2(9.0, 9.0);
        ui.painter()
            .circle(center, 8.5, accent, Stroke::new(1.0, Color32::WHITE));
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            (n + 1).to_string(),
            font.clone(),
            Color32::WHITE,
        );
    }
}

/// An element of the base form in the Objects tree: shown, not selectable.
fn inherited_node(ui: &mut egui::Ui, el: &Element) {
    let label = match (&el.id, el.str_prop("text").or_else(|| el.str_prop("title"))) {
        (Some(id), _) => format!("{id}  {}", el.kind),
        (None, Some(t)) => format!("\u{201c}{t}\u{201d}  {}", el.kind),
        (None, None) => el.kind.clone(),
    };
    ui.horizontal(|ui| {
        ui.add(catalog::icon(&el.kind).faded(ui));
        ui.label(RichText::new(label).weak());
    });
    if !el.children.is_empty() {
        ui.indent(el.kind_span.start, |ui| {
            for c in &el.children {
                inherited_node(ui, c);
            }
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn tree_node(
    ui: &mut egui::Ui,
    el: &Element,
    comp: &str,
    path: &mut Vec<usize>,
    selected: Option<&[usize]>,
    clicked: &mut Option<Vec<usize>>,
    rows: &mut Vec<(Vec<usize>, Rect)>,
    reveal: Option<&[usize]>,
) {
    let is_sel = selected == Some(path.as_slice());
    let mut text = egui::text::LayoutJob::default();
    let style = ui.style();
    let name = if path.is_empty() {
        Some(comp.to_owned())
    } else {
        el.id.clone()
    };
    if let Some(h) = &el.header {
        // `for item in model` / `if cond`: one per item, or only sometimes.
        RichText::new(format!("{h}: "))
            .italics()
            .color(ui.visuals().selection.bg_fill)
            .append_to(
                &mut text,
                ui.style(),
                egui::FontSelection::Default,
                Align::Center,
            );
    }
    if let Some(id) = name {
        RichText::new(format!("{id}  ")).strong().append_to(
            &mut text,
            style,
            egui::FontSelection::Default,
            Align::Center,
        );
    } else if let Some(caption) = el.str_prop("title").or_else(|| el.str_prop("text")) {
        // Unnamed menus, tabs and labels: their caption tells them apart.
        RichText::new(format!("\u{201c}{caption}\u{201d}  ")).append_to(
            &mut text,
            style,
            egui::FontSelection::Default,
            Align::Center,
        );
    }
    RichText::new(&el.kind).weak().append_to(
        &mut text,
        style,
        egui::FontSelection::Default,
        Align::Center,
    );
    let mut row = |ui: &mut egui::Ui| {
        let r = ui.add(
            egui::Button::selectable(is_sel, (catalog::icon(&el.kind).image(ui), text.clone()))
                // Cut short with "…" at the panel's edge: a deep row's indent and a long
                // name would otherwise be wider than the panel and widen it.
                .truncate()
                .sense(Sense::click_and_drag()),
        );
        // Dragged to another row: moved there (the root stays).
        if r.drag_started() && !path.is_empty() {
            DragAndDrop::set_payload(ui.ctx(), Drag::Move(path.clone()));
        }
        // Up or down to it only (the tree doesn't scroll sideways).
        if reveal == Some(path.as_slice()) {
            let x = ui.clip_rect().x_range();
            ui.scroll_to_rect(Rect::from_x_y_ranges(x, r.rect.y_range()), None);
        }
        // Where it is, while it's in sight (the tree scrolls): its visible part, when
        // that's most of it. (Not "wholly inside": at a fractional display scale the
        // top row pokes out of the clip by a fraction of a pixel.)
        let seen = ui.clip_rect().intersect(r.rect);
        if seen.is_positive() && seen.height() >= r.rect.height() * 0.5 {
            rows.push((path.clone(), seen));
        }
        r
    };
    if el.children.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(18.0);
            if row(ui).clicked() {
                *clicked = Some(path.clone());
            }
        });
        return;
    }
    let id = ui.make_persistent_id(("tree", path.clone()));
    egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true)
        .show_header(ui, |ui| {
            if row(ui).clicked() {
                *clicked = Some(path.clone());
            }
        })
        .body(|ui| {
            for (i, child) in el.children.iter().enumerate() {
                path.push(i);
                tree_node(ui, child, comp, path, selected, clicked, rows, reveal);
                path.pop();
            }
        });
}

/// A project component's declared callbacks as events, kept for the run (the inspector
/// lists them every frame; each distinct set is made once).
fn component_events(
    kind: &str,
    callbacks: &[perox_slint::syntax::Callback],
) -> &'static [catalog::Event] {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static MADE: OnceLock<Mutex<HashMap<String, &'static [catalog::Event]>>> = OnceLock::new();
    let key = format!(
        "{kind}:{}",
        callbacks
            .iter()
            .map(|c| format!("{}{:?}", c.name, c.params))
            .collect::<Vec<_>>()
            .join(";")
    );
    let mut made = MADE.get_or_init(Default::default).lock().expect("events");
    if let Some(e) = made.get(&key) {
        return e;
    }
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let events: Vec<catalog::Event> = callbacks
        .iter()
        .map(|c| {
            let params: Vec<(&'static str, &'static str)> = c
                .params
                .iter()
                .enumerate()
                .map(|(i, (name, ty))| {
                    (
                        leak(name.clone().unwrap_or_else(|| format!("arg{i}"))),
                        leak(ty.clone()),
                    )
                })
                .collect();
            catalog::Event {
                name: leak(c.name.clone()),
                params: Box::leak(params.into_boxed_slice()),
                // A part's own callback that returns a value is answered by its code.
                code_only: c.ret.is_some(),
            }
        })
        .collect();
    let events: &'static [catalog::Event] = Box::leak(events.into_boxed_slice());
    made.insert(key, events);
    events
}

fn palette_row(ui: &mut egui::Ui, icon: Icon, name: &str) -> egui::Response {
    let height = ui.spacing().interact_size.y + 2.0;
    let (rect, r) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
    if r.hovered() {
        ui.painter()
            .rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    let icon_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 6.0, rect.center().y - perox_icons::SIZE / 2.0),
        Vec2::splat(perox_icons::SIZE),
    );
    icon.image(ui).paint_at(ui, icon_rect);
    ui.painter().text(
        Pos2::new(icon_rect.right() + 8.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        name,
        egui::TextStyle::Body.resolve(ui.style()),
        ui.visuals().text_color(),
    );
    r
}

/// A fixed-width property name, so editors line up.
fn label_cell(ui: &mut egui::Ui, text: RichText) -> egui::Response {
    let h = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(
        vec2(LABEL_WIDTH, h),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(LABEL_WIDTH);
            ui.add(egui::Label::new(text).truncate())
        },
    )
    .inner
}

fn icon_button(ui: &mut egui::Ui, icon: Icon, tip: &str) -> egui::Response {
    ui.add(egui::Button::image(icon.image(ui)).frame(false))
        .on_hover_text(tip)
}

fn small_icon_button(ui: &mut egui::Ui, icon: Icon, tip: &str) -> egui::Response {
    ui.add(egui::Button::image(icon.sized(ui, 12.0)).frame(false))
        .on_hover_text(tip)
}

/// Dots every grid step: where free placement snaps.
fn grid_dots(painter: &egui::Painter, r: Rect, color: Color32) {
    let step = free::GRID * 2.0;
    let mut y = r.top() + step;
    while y < r.bottom() {
        let mut x = r.left() + step;
        while x < r.right() {
            painter.circle_filled(Pos2::new(x, y), 0.8, color);
            x += step;
        }
        y += step;
    }
}
