//! The design canvas's picture: the `.slint` source compiled by `slint-interpreter` and
//! drawn by Slint's software renderer into a texture, so the designer shows exactly what
//! the app will. Element rectangles come from the interpreter too (the API Slint's own
//! live preview uses), keyed by each element's source offset.
//!
//! Slint keeps its platform per thread; the first `Preview` on a thread installs a
//! minimal one that hands out software-rendered windows.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use eframe::egui::{self, ColorImage, Rect, TextureHandle, TextureOptions, Vec2, pos2, vec2};
use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType, TargetPixel,
};
use slint::platform::{Platform, WindowAdapter, WindowEvent};
use slint_interpreter::{ComponentHandle, ComponentInstance};

thread_local! {
    /// The window the platform created last; `Preview` takes it right after `create`.
    static CREATED: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
    static INSTALLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A component whose window was shown, hidden again when it's dropped. A shown Slint
/// window keeps its component alive until it's hidden: without this, every rebuild kept
/// the old form (about 14 MB for a small one) for good.
struct Shown(ComponentInstance);

impl Drop for Shown {
    fn drop(&mut self) {
        let _ = self.0.hide();
    }
}

impl std::ops::Deref for Shown {
    type Target = ComponentInstance;
    fn deref(&self) -> &ComponentInstance {
        &self.0
    }
}

struct DesignPlatform;

impl Platform for DesignPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let w = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        CREATED.with(|c| *c.borrow_mut() = Some(w.clone()));
        Ok(w)
    }
}

fn install_platform() {
    INSTALLED.with(|done| {
        if !done.get() {
            // Fails if this thread already has a platform (only ours sets one here).
            let _ = slint::platform::set_platform(Box::new(DesignPlatform));
            done.set(true);
        }
    });
}

/// The widget style apps get on this OS by default (Slint's "native").
pub fn native_style() -> &'static str {
    use perox_platform::Os;
    match perox_platform::OS {
        Os::MacOs | Os::Ios => "cupertino",
        Os::Android => "material",
        Os::Windows | Os::Linux | Os::Other => "fluent",
    }
}

/// The compile errors of a `.slint` source at `path` (for its imports), as
/// `(line, message)`: what a change would break, checked before it's made.
pub fn compile_errors(source: &str, path: &Path, style: &str) -> Vec<(usize, String)> {
    install_platform();
    let mut compiler = slint_interpreter::Compiler::default();
    compiler.set_style(style.to_owned());
    compiler.set_edition((1, 19));
    let libs = crate::components::library_paths(path.parent().unwrap_or(Path::new(".")));
    if !libs.is_empty() {
        compiler.set_library_paths(libs);
    }
    let result = spin_on::spin_on(compiler.build_from_source(source.to_owned(), path.to_owned()));
    result
        .diagnostics()
        .filter(|d| d.level() == slint_interpreter::DiagnosticLevel::Error)
        .map(|d| (d.line_column().0, d.message().to_owned()))
        .collect()
}

/// The alias the preview exports the std-widgets `Palette` under.
const PALETTE: &str = "PeroxDesignPalette";

pub const STYLES: &[&str] = &["fluent", "cupertino", "material", "cosmic"];

#[derive(Default)]
pub struct Preview {
    /// What the current instance was built from.
    built: Option<(u64, String)>,
    instance: Option<Shown>,
    window: Option<Rc<MinimalSoftwareWindow>>,
    /// Errors from the last compile (the previous picture stays up).
    pub diagnostics: Vec<String>,
    texture: Option<TextureHandle>,
    /// The last rendered pixels (RGBA, premultiplied) and their width, kept only when
    /// [`Preview::keep_pixels`] (tests read them; a big form at 2x is tens of megabytes).
    pixels: Vec<[u8; 4]>,
    pub keep_pixels: bool,
    width: usize,
    /// Size and scale of the last render.
    rendered: Option<(Vec2, f32)>,
    path: PathBuf,
    /// Show the form in a language: its translations folder, the gettext domain (the
    /// crate's name) and the language. `None`: the text as written.
    pub language: Option<(PathBuf, String, String)>,
    /// Data shown while designing: `(property, widget kind, rows)`, set on the
    /// component's exposed data properties (bound queries' results).
    pub design_data: Vec<(String, String, Vec<Vec<String>>)>,
    /// Component libraries for `@name` imports (`library-paths`).
    pub library_paths: std::collections::HashMap<String, PathBuf>,
    /// Goes up whenever the picture (and so where things are) may have changed: a new
    /// build or a redraw. What's derived from the layout is kept until it does.
    pub generation: u64,
    /// The source the current build was made from.
    built_source: String,
    /// A newer source waiting for a pause in the edits: its key, and when it was first
    /// seen (see [`Preview::update_after`]).
    pending: Option<(u64, std::time::Instant)>,
}

impl std::fmt::Debug for Preview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Preview")
            .field("built", &self.built.as_ref().map(|(_, c)| c))
            .field("diagnostics", &self.diagnostics)
            .finish_non_exhaustive()
    }
}

fn hash(parts: &[&str]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
}

impl Preview {
    /// Rebuilds the component if the source, component or style changed. `path` is the
    /// file's location (for its imports); it needn't exist.
    pub fn update(&mut self, source: &str, path: &Path, component: &str, style: &str, dark: bool) {
        self.update_after(
            source,
            path,
            component,
            style,
            dark,
            std::time::Duration::ZERO,
        );
    }

    /// The source the current build was made from (while a newer one waits, it's older
    /// than what's being edited).
    pub fn built_source(&self) -> &str {
        &self.built_source
    }

    /// Whether a newer source is waiting to be built.
    pub fn is_stale(&self) -> bool {
        self.pending.is_some()
    }

    /// [`Preview::update`], but a change waits until the edits pause for `delay` (typing
    /// in a field would otherwise compile on every key), the last picture staying up
    /// meanwhile. Returns how long until it builds, while it waits.
    pub fn update_after(
        &mut self,
        source: &str,
        path: &Path,
        component: &str,
        style: &str,
        dark: bool,
        delay: std::time::Duration,
    ) -> Option<std::time::Duration> {
        let scheme = if dark { "dark" } else { "light" };
        let lang_key = self
            .language
            .as_ref()
            .map(|(d, dom, l)| format!("{}|{dom}|{l}", d.display()))
            .unwrap_or_default();
        let key = hash(&[
            source,
            component,
            style,
            scheme,
            &path.to_string_lossy(),
            &lang_key,
            &format!("{:?}", self.design_data),
            &format!("{:?}", {
                let mut l: Vec<_> = self.library_paths.iter().collect();
                l.sort();
                l
            }),
        ]);
        if self.built.as_ref().is_some_and(|(k, _)| *k == key) {
            self.pending = None;
            return None;
        }
        if !delay.is_zero() && self.instance.is_some() {
            let since = match self.pending {
                Some((k, t)) if k == key => t,
                _ => {
                    let now = std::time::Instant::now();
                    self.pending = Some((key, now));
                    now
                }
            };
            let waited = since.elapsed();
            if waited < delay {
                return Some(delay - waited);
            }
        }
        self.pending = None;
        self.built = Some((key, component.to_owned()));
        self.generation += 1;
        install_platform();
        let mut compiler = slint_interpreter::Compiler::default();
        compiler.set_style(style.to_owned());
        compiler.set_edition((1, 19));
        if !self.library_paths.is_empty() {
            compiler.set_library_paths(self.library_paths.clone());
        }
        if let Some((dir, domain, _)) = &self.language {
            compiler.set_translation_domain(domain.clone());
            compiler.set_bundled_translations_path(dir.clone());
        }
        // A handle on the std widgets' palette, to pick light or dark. Appended, so every
        // element's source offset stays the same.
        let with_palette =
            format!("{source}\nexport {{ Palette as {PALETTE} }} from \"std-widgets.slint\";\n");
        let result = spin_on::spin_on(compiler.build_from_source(with_palette, path.to_owned()));
        self.diagnostics = result
            .diagnostics()
            .filter(|d| d.level() == slint_interpreter::DiagnosticLevel::Error)
            .map(|d| {
                let (line, col) = d.line_column();
                // In another file (a part the form uses): which one, or the line number
                // points into the wrong file.
                match d.source_file().filter(|f| *f != path) {
                    Some(f) => format!(
                        "{}:{line}:{col}: {}",
                        f.file_name().map_or_else(
                            || f.display().to_string(),
                            |n| n.to_string_lossy().into_owned()
                        ),
                        d.message()
                    ),
                    None => format!("{line}:{col}: {}", d.message()),
                }
            })
            .collect();
        let Some(def) = result.component(component) else {
            if self.diagnostics.is_empty() {
                self.diagnostics
                    .push(format!("`{component}` must be exported to show it"));
            }
            return None;
        };
        if !self.diagnostics.is_empty() {
            return None; // keep the last good picture
        }
        CREATED.with(|c| c.borrow_mut().take());
        let Ok(instance) = def.create() else {
            self.diagnostics
                .push("couldn't create the component".into());
            return None;
        };
        let window = CREATED.with(|c| c.borrow_mut().take());
        if let Some(w) = &window {
            // `show` makes the item tree live (layouts, rendering); nothing appears on
            // screen with this platform.
            let _ = instance.show();
            let _ = instance.set_global_property(
                PALETTE,
                "color-scheme",
                slint_interpreter::Value::EnumerationValue("ColorScheme".into(), scheme.into()),
            );
            w.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
        }
        for (prop, kind, rows) in &self.design_data {
            let _ = instance.set_property(prop, design_value(kind, rows));
        }
        // After the component exists (Slint's rule); "" is the text as written.
        let lang = self.language.as_ref().map_or("", |(_, _, l)| l.as_str());
        let _ = slint::select_bundled_translation(lang);
        self.drop_instance();
        self.instance = Some(Shown(instance));
        self.built_source = source.to_owned();
        self.window = window;
        self.rendered = None;
        self.path = path.to_owned();
        None
    }

    /// A string property of the shown component (for tests and agents).
    pub fn string_property(&self, name: &str) -> Option<String> {
        match self.instance.as_ref()?.get_property(name).ok()? {
            slint_interpreter::Value::String(s) => Some(s.to_string()),
            _ => None,
        }
    }

    pub fn is_ready(&self) -> bool {
        self.instance.is_some() && self.window.is_some()
    }

    /// The window's natural size (from its layout), in logical points.
    pub fn preferred_size(&self) -> Option<Vec2> {
        let instance = self.instance.as_ref()?;
        let inner = i_slint_core::window::WindowInner::from_pub(instance.window());
        let comp = inner.component();
        let comp = i_slint_core::item_tree::ItemTreeRc::borrow_pin(&comp);
        let h = comp
            .as_ref()
            .layout_info(i_slint_core::layout::Orientation::Horizontal);
        let v = comp
            .as_ref()
            .layout_info(i_slint_core::layout::Orientation::Vertical);
        let w = h.preferred_bounded();
        let ht = v.preferred_bounded();
        (w > 0.0 && ht > 0.0).then(|| vec2(w, ht))
    }

    /// Draws at `size` (points) and `scale` (pixels per point); returns the texture.
    pub fn texture(
        &mut self,
        ctx: &egui::Context,
        size: Vec2,
        scale: f32,
    ) -> Option<&TextureHandle> {
        let window = self.window.clone()?;
        slint::platform::update_timers_and_animations();
        // No bigger than the GPU takes in one texture (8192 on many): a form zoomed in
        // far, on a scaled screen, is drawn less sharp rather than failing.
        let most = ctx.input(|i| i.max_texture_side).max(1) as f32;
        let scale = scale
            .min(most / size.x.max(1.0))
            .min(most / size.y.max(1.0));
        let px = (
            (size.x * scale).round().max(1.0) as u32,
            (size.y * scale).round().max(1.0) as u32,
        );
        if self.rendered != Some((size, scale)) {
            window.dispatch_event(WindowEvent::ScaleFactorChanged {
                scale_factor: scale,
            });
            window.set_size(slint::PhysicalSize::new(px.0, px.1));
            window.request_redraw();
        }
        let (w, h) = (px.0 as usize, px.1 as usize);
        let mut pixels = Vec::new();
        let drew = window.draw_if_needed(|renderer| {
            pixels = vec![PremultipliedRgbaColor::background(); w * h];
            renderer.render(&mut pixels, w);
        });
        if drew {
            self.generation += 1;
        }
        if drew || self.texture.is_none() {
            if pixels.len() == w * h {
                if self.keep_pixels {
                    self.pixels = pixels
                        .iter()
                        .map(|p| [p.red, p.green, p.blue, p.alpha])
                        .collect();
                }
                // Slint's premultiplied RGBA is egui's Color32: one copy, not three.
                let image = ColorImage {
                    size: [w, h],
                    pixels: pixels
                        .iter()
                        .map(|p| {
                            egui::Color32::from_rgba_premultiplied(p.red, p.green, p.blue, p.alpha)
                        })
                        .collect(),
                    source_size: vec2(w as f32, h as f32),
                };
                drop(pixels);
                self.width = w;
                match &mut self.texture {
                    Some(t) => t.set(image, TextureOptions::LINEAR),
                    None => {
                        self.texture =
                            Some(ctx.load_texture("slint-preview", image, TextureOptions::LINEAR))
                    }
                }
            }
            self.rendered = Some((size, scale));
        }
        self.texture.as_ref()
    }

    /// Draws now, at `size` (points) and `scale`, into straight (not premultiplied) RGBA:
    /// returns width, height and the pixels.
    pub fn render(&mut self, size: Vec2, scale: f32) -> Option<(usize, usize, Vec<u8>)> {
        let window = self.window.clone()?;
        slint::platform::update_timers_and_animations();
        let (w, h) = (
            (size.x * scale).round().max(1.0) as usize,
            (size.y * scale).round().max(1.0) as usize,
        );
        window.dispatch_event(WindowEvent::ScaleFactorChanged {
            scale_factor: scale,
        });
        window.set_size(slint::PhysicalSize::new(w as u32, h as u32));
        window.request_redraw();
        let mut pixels = vec![PremultipliedRgbaColor::background(); w * h];
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, w);
        });
        self.rendered = None; // the canvas redraws at its own size next time
        let mut out = Vec::with_capacity(w * h * 4);
        for p in &pixels {
            let un = |c: u8| {
                if p.alpha == 0 {
                    0
                } else {
                    ((c as u32 * 255 + p.alpha as u32 / 2) / p.alpha as u32).min(255) as u8
                }
            };
            out.extend_from_slice(&[un(p.red), un(p.green), un(p.blue), p.alpha]);
        }
        Some((w, h, out))
    }

    /// Lets go of the live component and its picture (a form whose tab isn't showing):
    /// the next [`Preview::update`] builds it again.
    pub fn release(&mut self) {
        self.built = None;
        self.drop_instance();
        self.window = None;
        self.texture = None;
        self.pixels = Vec::new();
        self.rendered = None;
        self.generation += 1;
    }

    fn drop_instance(&mut self) {
        self.instance = None;
    }

    /// Whether there's a live component (see [`Preview::release`]).
    pub fn is_built(&self) -> bool {
        self.built.is_some()
    }

    /// A pixel of the last render (for tests; needs [`Preview::keep_pixels`]).
    pub fn pixel(&self, x: usize, y: usize) -> Option<[u8; 4]> {
        self.pixels.get(y * self.width + x).copied()
    }

    /// Where the element whose type name starts at `offset` was drawn, relative to the
    /// window's top-left, in points. `None` if it isn't showing.
    pub fn rect_at_offset(&self, offset: usize) -> Option<Rect> {
        let instance = self.instance.as_ref()?;
        let sp = i_slint_compiler::source_path::SourcePath::new(&self.path);
        let rects = instance.component_positions(&sp, offset as u32);
        let r = rects.first()?.rect;
        Some(Rect::from_min_size(
            pos2(r.origin.x, r.origin.y),
            vec2(r.size.width, r.size.height),
        ))
    }
}

/// Rows of text as the model a widget takes: `[[StandardListViewItem]]` for a table,
/// `[StandardListViewItem]` for a list (first column), `[string]` for a combo box.
fn design_value(kind: &str, rows: &[Vec<String>]) -> slint_interpreter::Value {
    use slint::{ModelRc, VecModel};
    use slint_interpreter::{Struct, Value};
    let item = |t: &str| {
        let mut s = Struct::default();
        s.set_field("text".into(), Value::String(t.into()));
        Value::Struct(s)
    };
    let first = |r: &Vec<String>| r.first().cloned().unwrap_or_default();
    let model = |v: Vec<Value>| Value::Model(ModelRc::new(VecModel::from(v)));
    match kind {
        "StandardTableView" => model(
            rows.iter()
                .map(|r| model(r.iter().map(|c| item(c)).collect()))
                .collect(),
        ),
        "ComboBox" => model(
            rows.iter()
                .map(|r| Value::String(first(r).into()))
                .collect(),
        ),
        _ => model(rows.iter().map(|r| item(&first(r))).collect()),
    }
}

/// Renders a component of a `.slint` source on its own, at its preferred size (or
/// `size`), for screenshots: width, height and straight RGBA pixels.
pub fn render_component(
    source: &str,
    path: &Path,
    component: &str,
    style: &str,
    dark: bool,
    size: Option<Vec2>,
    scale: f32,
) -> Result<(usize, usize, Vec<u8>), String> {
    render_component_in(
        source,
        path,
        component,
        style,
        dark,
        size,
        scale,
        None,
        Vec::new(),
    )
}

/// [`render_component`] in a language: `(translations folder, domain, language)`.
#[allow(clippy::too_many_arguments)]
pub fn render_component_in(
    source: &str,
    path: &Path,
    component: &str,
    style: &str,
    dark: bool,
    size: Option<Vec2>,
    scale: f32,
    language: Option<(PathBuf, String, String)>,
    design_data: Vec<(String, String, Vec<Vec<String>>)>,
) -> Result<(usize, usize, Vec<u8>), String> {
    let mut p = Preview {
        language,
        design_data,
        library_paths: crate::components::library_paths(path.parent().unwrap_or(Path::new("."))),
        ..Default::default()
    };
    p.update(source, path, component, style, dark);
    if !p.diagnostics.is_empty() {
        return Err(p.diagnostics.join("\n"));
    }
    let size = size
        .or_else(|| p.preferred_size())
        .unwrap_or(vec2(400.0, 300.0));
    p.render(size, scale)
        .ok_or_else(|| "the component didn't render".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(text: &str) -> String {
        format!(
            "import {{ Button }} from \"std-widgets.slint\";\nexport component Form inherits Window {{\n    b := Button {{ text: \"{text}\"; }}\n}}\n"
        )
    }

    /// A rebuild (every designer edit) and a release let the old form go: a shown
    /// window keeps its component alive until it's hidden.
    #[test]
    fn rebuilds_free_the_old_form() {
        let path = Path::new("/tmp/perox-preview-test/form.slint");
        let mut p = Preview::default();
        p.update(&form("one"), path, "Form", "fluent", false);
        assert!(p.is_ready(), "{:?}", p.diagnostics);
        let old = p.instance.as_ref().expect("built").as_weak();
        p.update(&form("two"), path, "Form", "fluent", false);
        assert!(old.upgrade().is_none(), "the first build is still alive");
        let second = p.instance.as_ref().expect("built").as_weak();
        p.release();
        assert!(second.upgrade().is_none(), "released, but still alive");
        assert!(!p.is_built());
        p.update(&form("two"), path, "Form", "fluent", false);
        assert!(p.is_ready(), "builds again after a release");
    }

    /// With a delay, a new source waits (the last build stays) until the edits pause.
    #[test]
    fn edits_wait_for_a_pause() {
        let path = Path::new("/tmp/perox-preview-test/form.slint");
        let mut p = Preview::default();
        let wait = std::time::Duration::from_millis(80);
        // The first build doesn't wait.
        assert_eq!(
            p.update_after(&form("one"), path, "Form", "fluent", false, wait),
            None
        );
        assert!(p.is_ready());
        let first = p.instance.as_ref().unwrap().as_weak();
        assert!(
            p.update_after(&form("two"), path, "Form", "fluent", false, wait)
                .is_some()
        );
        assert!(p.is_stale());
        assert_eq!(p.built_source(), form("one"));
        assert!(
            first.upgrade().is_some(),
            "the last picture stays up meanwhile"
        );
        std::thread::sleep(wait);
        assert_eq!(
            p.update_after(&form("two"), path, "Form", "fluent", false, wait),
            None
        );
        assert!(!p.is_stale());
        assert_eq!(p.built_source(), form("two"));
    }
}
