//! A 3D view: the designer's **3D View** (an `Image`, say `scene`, with a TouchArea and a
//! pinch handler in it). Give it meshes, points, lines or files; it draws them with the
//! window's OpenGL (or on the CPU where there's none) and does the navigating itself:
//!
//! - drag to turn, right- or middle-drag (or Shift+drag) to slide, Ctrl+drag or the
//!   wheel or a pinch to zoom (towards the pointer), double-click to see everything;
//! - one finger turns, two pinch and slide.
//!
//! ```ignore
//! let view = ui.scene_view();                 // generated for a 3D View named `scene`
//! view.add_file("part.stl")?;                 // STL, OBJ, PLY, XYZ, STEP
//! view.add(Mesh::sphere(1.0).at([0.0, 0.0, 2.0]).color(slint::Color::from_rgb_u8(255, 120, 0)));
//! view.add(Points::new(cloud).size(0.02));     // balls 0.02 across
//! view.add(Lines::strip(&path));
//! ```
//!
//! Coordinates are the scene's own units, z up. The first things added are framed; once
//! someone turns the view it stays where they put it (`fit()` frames everything again).


// Clippy on Android asks for `const` thread-locals whose values aren't const there.
#![cfg_attr(target_os = "android", allow(clippy::missing_const_for_thread_local))]
mod frame;
mod gl;
pub mod load;
pub mod math;
mod scene;
mod soft;
mod step;

pub use load::{LoadError, Loaded, load as load_file, load_bytes, write_obj, write_ply, write_stl};
pub use math::{Bounds, V3};
pub use scene::{Item, Lines, Mesh, Points, Rgba, vertex_normals};

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use slint::ComponentHandle;

/// A thing in a view, for changing or removing it later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ItemId(u64);

/// Where the view looks from: it orbits `target`, z up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub target: V3,
    /// Round the vertical axis, degrees (0: looking along +y… from −y).
    pub yaw: f32,
    /// Above the horizon, degrees.
    pub pitch: f32,
    pub distance: f32,
    /// Vertical field of view, degrees.
    pub fov: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Camera {
            target: [0.0; 3],
            yaw: -55.0,
            pitch: 24.0,
            distance: 5.0,
            fov: 35.0,
        }
    }
}

impl Camera {
    pub fn eye(&self) -> V3 {
        let (y, p) = (self.yaw.to_radians(), self.pitch.to_radians());
        let d = [p.cos() * y.sin(), -p.cos() * y.cos(), p.sin()];
        math::add(self.target, math::scale(d, self.distance))
    }

    pub fn view_matrix(&self) -> math::M4 {
        math::look_at(self.eye(), self.target, [0.0, 0.0, 1.0])
    }

    /// The camera's right and up, in the world.
    fn axes(&self) -> (V3, V3) {
        let v = self.view_matrix();
        ([v[0], v[4], v[8]], [v[1], v[5], v[9]])
    }
}

/// How the last pictures were made, and how long they took.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    /// "OpenGL ES 3.0", "OpenGL 2.1", "software", or "" before the first picture.
    pub renderer: String,
    pub frames: u64,
    /// Milliseconds to draw the last picture, and on average over the last 60.
    pub last_ms: f32,
    pub average_ms: f32,
    /// The slowest of the last 60.
    pub worst_ms: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    None,
    Turn,
    Slide,
    Zoom,
}

struct Slot {
    id: u64,
    version: u64,
    item: Rc<Item>,
    visible: bool,
}

struct State {
    items: Vec<Slot>,
    camera: Camera,
    auto_fit: bool,
    background: (Rgba, Rgba),
    grid: bool,
    axes: bool,
    drag: Drag,
    last: (f32, f32),
    pinch: Option<(f32, f32, f32)>,
    /// Drawing quickly (no supersampling) while the view moves.
    moving: bool,
    settle: Option<slint::Timer>,
    spin: Option<(slint::Timer, Instant)>,
    stats: Stats,
    times: Vec<f32>,
    /// The picture shown is out of date.
    dirty: bool,
    soft_scheduled: bool,
}

pub(crate) struct Inner {
    key: u64,
    state: RefCell<State>,
    set_image: Box<dyn Fn(slint::Image)>,
    /// Logical size and scale factor.
    size: Box<dyn Fn() -> Option<(f32, f32, f32)>>,
    redraw: Box<dyn Fn()>,
    host: Rc<Host>,
}

/// A 3D view. Cheap to clone: clones are the same view.
#[derive(Clone)]
pub struct View3D(Rc<Inner>);

impl std::fmt::Debug for View3D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("View3D")
            .field("items", &self.0.state.borrow().items.len())
            .finish()
    }
}

// ---- the window's renderer ----

#[derive(Debug, Clone, Copy, PartialEq)]
enum Api {
    /// Not known yet (the window hasn't drawn).
    Unknown,
    Gl,
    Software,
}

/// Per window: its views and (with OpenGL) the GL renderer.
struct Host {
    views: RefCell<Vec<Weak<Inner>>>,
    api: Cell<Api>,
    gl: RefCell<Option<gl::Gl>>,
    gl_failed: Cell<bool>,
}

thread_local! {
    static HOSTS: RefCell<HashMap<usize, Rc<Host>>> = RefCell::new(HashMap::new());
    static NEXT: Cell<u64> = const { Cell::new(1) };
}

fn next_id() -> u64 {
    NEXT.with(|n| {
        let v = n.get();
        n.set(v + 1);
        v
    })
}

fn forced_software() -> bool {
    std::env::var("PEROX_3D").is_ok_and(|v| v.eq_ignore_ascii_case("software"))
}

fn host_for(window: &slint::Window) -> Rc<Host> {
    let key = window as *const slint::Window as usize;
    if let Some(h) = HOSTS.with(|h| h.borrow().get(&key).cloned()) {
        return h;
    }
    let host = Rc::new(Host {
        views: RefCell::new(Vec::new()),
        api: Cell::new(Api::Unknown),
        gl: RefCell::new(None),
        gl_failed: Cell::new(false),
    });
    HOSTS.with(|h| h.borrow_mut().insert(key, host.clone()));
    if forced_software() {
        host.api.set(Api::Software);
        return host;
    }
    let h = Rc::downgrade(&host);
    let r = window.set_rendering_notifier(move |state, api| {
        let Some(host) = h.upgrade() else { return };
        match state {
            slint::RenderingState::RenderingSetup | slint::RenderingState::BeforeRendering => {
                host.before_rendering(api, matches!(state, slint::RenderingState::BeforeRendering));
            }
            slint::RenderingState::RenderingTeardown => {
                // The context is going away, and our GL objects with it.
                if let Some(g) = host.gl.borrow_mut().take() {
                    std::mem::forget(g);
                }
                host.api.set(Api::Unknown);
            }
            _ => {}
        }
    });
    if r.is_err() {
        host.api.set(Api::Software);
    }
    host
}

impl Host {
    fn live_views(&self) -> Vec<Rc<Inner>> {
        let mut v = self.views.borrow_mut();
        v.retain(|w| w.strong_count() > 0);
        v.iter().filter_map(Weak::upgrade).collect()
    }

    // OpenGL: the context is current in the rendering notifier, and the textures shown
    // belong to it.
    #[allow(unsafe_code)]
    fn before_rendering(self: &Rc<Self>, api: &slint::GraphicsAPI<'_>, draw: bool) {
        if let slint::GraphicsAPI::NativeOpenGL { get_proc_address } = api
            && self.gl.borrow().is_none()
            && !self.gl_failed.get()
        {
            let ctx = unsafe { glow::Context::from_loader_function_cstr(|s| get_proc_address(s)) };
            match unsafe { gl::Gl::new(ctx) } {
                Ok(g) => {
                    *self.gl.borrow_mut() = Some(g);
                    self.api.set(Api::Gl);
                }
                Err(e) => {
                    eprintln!("3D view: OpenGL didn't start ({e}); drawing in software");
                    self.gl_failed.set(true);
                }
            }
        }
        if self.gl.borrow().is_none() {
            // Not OpenGL (or it failed): draw on the CPU instead.
            if self.api.get() != Api::Software {
                self.api.set(Api::Software);
                for v in self.live_views() {
                    v.state.borrow_mut().dirty = true;
                    View3D(v).schedule_soft();
                }
            }
            return;
        }
        if !draw {
            return;
        }
        let views = self.live_views();
        let mut g = self.gl.borrow_mut();
        let Some(gl) = g.as_mut() else { return };
        for v in &views {
            if !v.state.borrow().dirty {
                continue;
            }
            let t0 = Instant::now();
            let Some((size, ss)) = View3D(v.clone()).target_size() else {
                continue;
            };
            let image = {
                let st = v.state.borrow();
                let f = View3D::frame_of(&st, size, ss);
                match gl.render(v.key, &f) {
                    Ok((tex, w, h)) => unsafe {
                        slint::BorrowedOpenGLTextureBuilder::new_gl_2d_rgba_texture(
                            tex,
                            [w, h].into(),
                        )
                        .origin(slint::BorrowedOpenGLTextureOrigin::BottomLeft)
                        .build()
                    },
                    Err(e) => {
                        eprintln!("3D view: {e}");
                        continue;
                    }
                }
            };
            let renderer = gl.describe();
            {
                let mut st = v.state.borrow_mut();
                st.dirty = false;
                st.record(t0, &renderer);
            }
            (v.set_image)(image);
        }
        let live: std::collections::HashSet<u64> = views
            .iter()
            .flat_map(|v| {
                v.state
                    .borrow()
                    .items
                    .iter()
                    .map(|s| s.id)
                    .collect::<Vec<_>>()
            })
            .collect();
        let grids: std::collections::HashSet<u64> =
            views.iter().map(|v| u64::MAX - v.key).collect();
        gl.retain(&|k| live.contains(&k) || grids.contains(&k));
    }
}

impl State {
    fn record(&mut self, t0: Instant, renderer: &str) {
        let ms = t0.elapsed().as_secs_f32() * 1000.0;
        self.times.push(ms);
        if self.times.len() > 60 {
            self.times.remove(0);
        }
        self.stats.renderer = renderer.to_owned();
        self.stats.frames += 1;
        self.stats.last_ms = ms;
        self.stats.average_ms = self.times.iter().sum::<f32>() / self.times.len() as f32;
        self.stats.worst_ms = self.times.iter().copied().fold(0.0, f32::max);
        if std::env::var_os("PEROX_3D_LOG").is_some() {
            eprintln!("3D view: {renderer} {ms:.2} ms");
        }
    }

    fn bounds(&self) -> Bounds {
        self.items
            .iter()
            .filter(|s| s.visible)
            .fold(Bounds::EMPTY, |b, s| b.union(&s.item.bounds()))
    }
}

// ---- the view ----

impl View3D {
    /// The 3D View `name` of `ui`, made the first time (with its navigation wired);
    /// `true` if it's new. The generated `<name>_view()` calls this.
    #[doc(hidden)]
    pub fn attach<C: ComponentHandle + 'static>(
        ui: &C,
        name: &str,
        set_image: fn(&C, slint::Image),
        width: fn(&C) -> f32,
        height: fn(&C) -> f32,
    ) -> (View3D, bool) {
        let key = (
            ui.window() as *const slint::Window as usize,
            name.to_owned(),
        );
        thread_local! {
            static VIEWS: RefCell<HashMap<(usize, String), Weak<Inner>>> = RefCell::new(HashMap::new());
        }
        if let Some(v) = VIEWS.with(|m| m.borrow().get(&key).and_then(Weak::upgrade)) {
            return (View3D(v), false);
        }
        let host = host_for(ui.window());
        let (w1, w2, w3) = (ui.as_weak(), ui.as_weak(), ui.as_weak());
        let inner = Rc::new(Inner {
            key: next_id(),
            state: RefCell::new(State {
                items: Vec::new(),
                camera: Camera::default(),
                auto_fit: true,
                background: ([34, 43, 58, 255], [12, 16, 24, 255]),
                grid: true,
                axes: true,
                drag: Drag::None,
                last: (0.0, 0.0),
                pinch: None,
                moving: false,
                settle: None,
                spin: None,
                stats: Stats::default(),
                times: Vec::new(),
                dirty: true,
                soft_scheduled: false,
            }),
            set_image: Box::new(move |img| {
                if let Some(ui) = w1.upgrade() {
                    set_image(&ui, img);
                }
            }),
            size: Box::new(move || {
                let ui = w2.upgrade()?;
                Some((width(&ui), height(&ui), ui.window().scale_factor()))
            }),
            redraw: Box::new(move || {
                if let Some(ui) = w3.upgrade() {
                    ui.window().request_redraw();
                }
            }),
            host: host.clone(),
        });
        host.views.borrow_mut().push(Rc::downgrade(&inner));
        VIEWS.with(|m| m.borrow_mut().insert(key, Rc::downgrade(&inner)));
        let v = View3D(inner);
        v.invalidate();
        (v, true)
    }

    // ---- what it shows ----

    /// Adds a mesh, points or lines.
    pub fn add(&self, item: impl Into<Item>) -> ItemId {
        let id = next_id();
        {
            let mut st = self.0.state.borrow_mut();
            st.items.push(Slot {
                id,
                version: next_id(),
                item: Rc::new(item.into()),
                visible: true,
            });
        }
        self.changed_items();
        ItemId(id)
    }

    /// Reads a file (STL, OBJ, PLY, XYZ, STEP) and adds what's in it.
    pub fn add_file(&self, path: impl AsRef<std::path::Path>) -> Result<Vec<ItemId>, LoadError> {
        let loaded = load::load(path.as_ref())?;
        Ok(loaded.items.into_iter().map(|i| self.add(i)).collect())
    }

    /// Puts `item` in place of the one `id` names (keeping its visibility).
    pub fn set(&self, id: ItemId, item: impl Into<Item>) {
        {
            let mut st = self.0.state.borrow_mut();
            if let Some(s) = st.items.iter_mut().find(|s| s.id == id.0) {
                s.item = Rc::new(item.into());
                s.version = next_id();
            }
        }
        self.changed_items();
    }

    /// Changes an item in place.
    pub fn update(&self, id: ItemId, f: impl FnOnce(&mut Item)) {
        {
            let mut st = self.0.state.borrow_mut();
            if let Some(s) = st.items.iter_mut().find(|s| s.id == id.0) {
                f(Rc::make_mut(&mut s.item));
                s.version = next_id();
            }
        }
        self.changed_items();
    }

    /// A copy of an item.
    pub fn item(&self, id: ItemId) -> Option<Item> {
        self.0
            .state
            .borrow()
            .items
            .iter()
            .find(|s| s.id == id.0)
            .map(|s| (*s.item).clone())
    }

    pub fn remove(&self, id: ItemId) {
        self.0.state.borrow_mut().items.retain(|s| s.id != id.0);
        self.invalidate();
    }

    pub fn clear(&self) {
        self.0.state.borrow_mut().items.clear();
        self.invalidate();
    }

    pub fn set_visible(&self, id: ItemId, visible: bool) {
        if let Some(s) = self
            .0
            .state
            .borrow_mut()
            .items
            .iter_mut()
            .find(|s| s.id == id.0)
        {
            s.visible = visible;
        }
        self.invalidate();
    }

    pub fn set_color(&self, id: ItemId, color: slint::Color) {
        self.update(id, |i| i.set_color(color));
    }

    /// Points' diameter, in the scene's units.
    pub fn set_point_size(&self, id: ItemId, diameter: f32) {
        self.update(id, |i| {
            if let Item::Points(p) = i {
                p.size = diameter;
            }
        });
    }

    fn changed_items(&self) {
        let fit = self.0.state.borrow().auto_fit;
        if fit {
            self.fit();
        } else {
            self.invalidate();
        }
    }

    /// Everything shown, in a box.
    pub fn bounds(&self) -> Bounds {
        self.0.state.borrow().bounds()
    }

    // ---- looks ----

    /// The background: a gradient from `top` to `bottom`.
    pub fn set_background(&self, top: slint::Color, bottom: slint::Color) {
        self.0.state.borrow_mut().background = (scene::rgba(top), scene::rgba(bottom));
        self.invalidate();
    }

    /// The grid on the floor (under everything).
    pub fn set_grid(&self, on: bool) {
        self.0.state.borrow_mut().grid = on;
        self.invalidate();
    }

    /// The x, y, z marker in the corner.
    pub fn set_axes(&self, on: bool) {
        self.0.state.borrow_mut().axes = on;
        self.invalidate();
    }

    // ---- the camera ----

    pub fn camera(&self) -> Camera {
        self.0.state.borrow().camera
    }

    pub fn set_camera(&self, c: Camera) {
        {
            let mut st = self.0.state.borrow_mut();
            st.camera = c;
            st.auto_fit = false;
        }
        self.invalidate();
    }

    /// Looks from a direction (degrees round and up), keeping the distance.
    pub fn look_from(&self, yaw: f32, pitch: f32) {
        {
            let mut st = self.0.state.borrow_mut();
            st.camera.yaw = yaw;
            st.camera.pitch = pitch.clamp(-89.0, 89.0);
        }
        self.invalidate();
    }

    /// Frames everything (and goes on framing new things until someone moves the view).
    pub fn fit(&self) {
        let aspect = (self.0.size)()
            .filter(|s| s.0 > 1.0 && s.1 > 1.0)
            .map_or(1.5, |s| s.0 / s.1);
        {
            let mut st = self.0.state.borrow_mut();
            let b = st.bounds();
            if !b.is_empty() {
                let c = b.center();
                st.camera.target = c;
                let (right, up) = st.camera.axes();
                let back = math::cross(right, up);
                let tv = (st.camera.fov.to_radians() / 2.0).tan();
                let th = tv * aspect;
                // Far enough that every corner of the box is in view.
                let mut d: f32 = 0.0;
                for i in 0..8 {
                    let p = [
                        if i & 1 == 0 { b.min[0] } else { b.max[0] },
                        if i & 2 == 0 { b.min[1] } else { b.max[1] },
                        if i & 4 == 0 { b.min[2] } else { b.max[2] },
                    ];
                    let q = math::sub(p, c);
                    let (x, y, z) = (math::dot(q, right), math::dot(q, up), math::dot(q, back));
                    d = d.max(z + x.abs() / th).max(z + y.abs() / tv);
                }
                st.camera.distance = (d * 1.1).max(b.radius() * 0.2);
            }
            st.auto_fit = true;
        }
        self.invalidate();
    }

    /// Whether new things are framed as they're added.
    pub fn set_auto_fit(&self, on: bool) {
        self.0.state.borrow_mut().auto_fit = on;
    }

    /// Turns the view round, `degrees_per_second` (0 stops).
    pub fn spin(&self, degrees_per_second: f32) {
        if degrees_per_second == 0.0 {
            {
                let mut st = self.0.state.borrow_mut();
                st.spin = None;
                st.moving = false;
            }
            self.invalidate();
            return;
        }
        let t = slint::Timer::default();
        let me = Rc::downgrade(&self.0);
        let mut last = Instant::now();
        t.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(16),
            move || {
                let Some(v) = me.upgrade() else { return };
                let now = Instant::now();
                let dt = now.duration_since(last).as_secs_f32();
                last = now;
                {
                    let mut st = v.state.borrow_mut();
                    st.camera.yaw += degrees_per_second * dt;
                    // Moving: drawn quickly.
                    st.moving = true;
                }
                View3D(v).invalidate();
            },
        );
        self.0.state.borrow_mut().spin = Some((t, Instant::now()));
    }

    /// How the pictures are being made, and how fast.
    pub fn stats(&self) -> Stats {
        self.0.state.borrow().stats.clone()
    }

    // ---- drawing ----

    /// Draws again (soon).
    pub fn invalidate(&self) {
        self.0.state.borrow_mut().dirty = true;
        match self.0.host.api.get() {
            Api::Software => self.schedule_soft(),
            Api::Gl | Api::Unknown => (self.0.redraw)(),
        }
    }

    fn schedule_soft(&self) {
        {
            let mut st = self.0.state.borrow_mut();
            if st.soft_scheduled {
                return;
            }
            st.soft_scheduled = true;
        }
        let me = Rc::downgrade(&self.0);
        slint::Timer::single_shot(Duration::ZERO, move || {
            if let Some(v) = me.upgrade() {
                View3D(v).draw_soft();
            }
        });
    }

    /// Pixels to draw, and the supersampling factor: 2 when still (smoother edges), 1 while
    /// moving; less when it would be too many pixels.
    fn target_size(&self) -> Option<((u32, u32, f32), u32)> {
        let (w, h, scale) = (self.0.size)()?;
        let (pw, ph) = ((w * scale).round() as u32, (h * scale).round() as u32);
        if pw < 2 || ph < 2 {
            return None;
        }
        let moving = self.0.state.borrow().moving;
        // In software, half the pixels while it moves: smooth, then sharp when it stops.
        if moving && self.0.host.api.get() == Api::Software {
            return Some((((pw / 2).max(2), (ph / 2).max(2), scale / 2.0), 1));
        }
        let mut ss = if moving { 1 } else { 2 };
        while ss > 1 && u64::from(pw * ss) * u64::from(ph * ss) > 12_000_000 {
            ss -= 1;
        }
        Some(((pw, ph, scale), ss))
    }

    fn frame_of<'a>(st: &'a State, (pw, ph, scale): (u32, u32, f32), ss: u32) -> frame::Frame<'a> {
        let (w, h) = (pw * ss, ph * ss);
        let b = st.bounds();
        let c = st.camera;
        let r = b.radius();
        let dist_to_centre = math::length(math::sub(c.eye(), b.center()));
        let far = (dist_to_centre + r * 3.0).max(c.distance * 2.0);
        let near = (dist_to_centre - r * 2.0).max(far * 2e-4).max(1e-6);
        let view = c.view_matrix();
        let proj = math::perspective(c.fov.to_radians(), w as f32 / h as f32, near, far);
        let px_per_pt = scale * ss as f32;
        frame::Frame {
            items: st
                .items
                .iter()
                .filter(|s| s.visible)
                .map(|s| (s.id, s.version, &*s.item))
                .collect(),
            view,
            proj,
            width: w,
            height: h,
            px_per_pt,
            background: st.background,
            grid: (st.grid && !b.is_empty()).then(|| frame::grid(&b, st.background.1)),
            overlay: if st.axes {
                frame::axes_overlay(&view, h, px_per_pt)
            } else {
                Vec::new()
            },
        }
    }

    fn draw_soft(&self) {
        self.0.state.borrow_mut().soft_scheduled = false;
        if !self.0.state.borrow().dirty {
            return;
        }
        let Some((size, ss)) = self.target_size() else {
            return;
        };
        let t0 = Instant::now();
        let (w, h, px) = {
            let st = self.0.state.borrow();
            let f = Self::frame_of(&st, size, ss);
            soft::render(&f, ss)
        };
        {
            let mut st = self.0.state.borrow_mut();
            st.dirty = false;
            st.record(t0, "software");
        }
        let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&px, w, h);
        (self.0.set_image)(slint::Image::from_rgba8(buf));
    }

    /// The view's picture, drawn in software at `width` × `height` pixels: for saving or
    /// testing.
    pub fn render_image(&self, width: u32, height: u32) -> (u32, u32, Vec<u8>) {
        let st = self.0.state.borrow();
        let f = Self::frame_of(&st, (width.max(2), height.max(2), 1.0), 2);
        soft::render(&f, 2)
    }

    // ---- navigation ----

    /// Pointer input from the 3D View's TouchArea and pinch handler. `kind`: 0 down
    /// (`a` button: 0 left, 1 right, 2 middle; `b` modifiers: 1 Shift, 2 Ctrl, 4 Alt, 8
    /// Cmd), 1 move, 2 up, 3 wheel (`a`, `b`: dx, dy), 4 double-click, 5 pinch start, 6
    /// pinch (`a` scale), 7 pinch end. Positions in points within the view.
    #[doc(hidden)]
    pub fn input(&self, kind: i32, x: f32, y: f32, a: f32, b: f32) {
        let Some((w, h, _)) = (self.0.size)() else {
            return;
        };
        let (w, h) = (w.max(1.0), h.max(1.0));
        let mut st = self.0.state.borrow_mut();
        let moved = match kind {
            0 => {
                let (button, mods) = (a as i32, b as i32);
                st.drag = match (button, mods) {
                    (0, m) if m & 1 != 0 => Drag::Slide,
                    (0, m) if m & 10 != 0 => Drag::Zoom,
                    (0, _) => Drag::Turn,
                    _ => Drag::Slide,
                };
                st.last = (x, y);
                st.spin = None;
                false
            }
            1 => {
                if st.pinch.is_some() || st.drag == Drag::None {
                    false
                } else {
                    let (dx, dy) = (x - st.last.0, y - st.last.1);
                    st.last = (x, y);
                    let drag = st.drag;
                    let c = &mut st.camera;
                    match drag {
                        Drag::Turn => {
                            c.yaw -= dx * 0.45;
                            c.pitch = (c.pitch + dy * 0.45).clamp(-89.0, 89.0);
                        }
                        Drag::Slide => slide(c, dx, dy, h),
                        Drag::Zoom => c.distance *= (dy * 0.006).exp(),
                        Drag::None => {}
                    }
                    true
                }
            }
            2 => {
                st.drag = Drag::None;
                false
            }
            3 => {
                let f = (-b * 0.0025).exp().clamp(0.5, 2.0);
                zoom_at(&mut st.camera, f, x, y, w, h);
                true
            }
            4 => {
                drop(st);
                self.fit();
                return;
            }
            5 => {
                st.pinch = Some((st.camera.distance, x, y));
                st.drag = Drag::None;
                false
            }
            6 => {
                if let Some((d0, lx, ly)) = st.pinch {
                    let target = d0 / a.max(0.05);
                    let f = target / st.camera.distance;
                    zoom_at(&mut st.camera, f, x, y, w, h);
                    slide(&mut st.camera, x - lx, y - ly, h);
                    st.pinch = Some((d0, x, y));
                    true
                } else {
                    false
                }
            }
            7 => {
                st.pinch = None;
                false
            }
            _ => false,
        };
        if !moved {
            return;
        }
        st.auto_fit = false;
        st.moving = true;
        // Back to full quality a moment after it stops.
        let t = slint::Timer::default();
        let me = Rc::downgrade(&self.0);
        t.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(160),
            move || {
                if let Some(v) = me.upgrade() {
                    v.state.borrow_mut().moving = false;
                    View3D(v).invalidate();
                }
            },
        );
        st.settle = Some(t);
        drop(st);
        self.invalidate();
    }

    /// The view's size changed.
    #[doc(hidden)]
    pub fn resized(&self) {
        // Still framing: frame again for the new shape.
        if self.0.state.borrow().auto_fit {
            self.fit();
        } else {
            self.invalidate();
        }
    }
}

/// Slides the target by a drag of (dx, dy) points, in a view `h` points high.
fn slide(c: &mut Camera, dx: f32, dy: f32, h: f32) {
    let per = 2.0 * c.distance * (c.fov.to_radians() / 2.0).tan() / h;
    let (right, up) = c.axes();
    c.target = math::add(
        c.target,
        math::add(math::scale(right, -dx * per), math::scale(up, dy * per)),
    );
}

/// Zooms by `f` (< 1 closer), keeping the point under (x, y) where it is.
fn zoom_at(c: &mut Camera, f: f32, x: f32, y: f32, w: f32, h: f32) {
    let t = (c.fov.to_radians() / 2.0).tan();
    let (right, up) = c.axes();
    let sx = (2.0 * x / w - 1.0) * t * w / h * c.distance;
    let sy = (1.0 - 2.0 * y / h) * t * c.distance;
    let under = math::add(math::scale(right, sx), math::scale(up, sy));
    c.target = math::add(c.target, math::scale(under, 1.0 - f));
    c.distance = (c.distance * f).max(1e-6);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let mut c = Camera::default();
        let (w, h) = (800.0, 600.0);
        let before = c;
        zoom_at(&mut c, 0.5, 600.0, 200.0, w, h);
        assert!((c.distance - before.distance * 0.5).abs() < 1e-5);
        // The point under the pointer on the target's plane is the same before and after.
        let point = |c: &Camera| {
            let t = (c.fov.to_radians() / 2.0).tan();
            let (r, u) = c.axes();
            let sx = (2.0 * 600.0 / w - 1.0) * t * w / h * c.distance;
            let sy = (1.0 - 2.0 * 200.0 / h) * t * c.distance;
            math::add(c.target, math::add(math::scale(r, sx), math::scale(u, sy)))
        };
        let (a, b) = (point(&before), point(&c));
        assert!(math::length(math::sub(a, b)) < 1e-4);
        let mut s = Camera::default();
        slide(&mut s, 10.0, 0.0, 600.0);
        assert!(s.target != [0.0; 3]);
    }

    #[test]
    fn software_pictures() {
        let st = State {
            items: vec![
                Slot {
                    id: 1,
                    version: 1,
                    item: Rc::new(Mesh::sphere(1.0).into()),
                    visible: true,
                },
                Slot {
                    id: 2,
                    version: 1,
                    item: Rc::new(Points::new(vec![[2.0, 0.0, 0.0]]).size(0.5).into()),
                    visible: true,
                },
                Slot {
                    id: 3,
                    version: 1,
                    item: Rc::new(Lines::strip(&[[-2.0, 0.0, 0.0], [-2.0, 0.0, 2.0]]).into()),
                    visible: true,
                },
            ],
            camera: Camera {
                distance: 8.0,
                ..Camera::default()
            },
            auto_fit: false,
            background: ([0, 0, 0, 255], [0, 0, 0, 255]),
            grid: true,
            axes: true,
            drag: Drag::None,
            last: (0.0, 0.0),
            pinch: None,
            moving: false,
            settle: None,
            spin: None,
            stats: Stats::default(),
            times: Vec::new(),
            dirty: true,
            soft_scheduled: false,
        };
        let f = View3D::frame_of(&st, (200, 150, 1.0), 2);
        let (w, h, px) = soft::render(&f, 2);
        assert_eq!((w, h), (200, 150));
        // The sphere is in the middle, lit.
        let at = |x: u32, y: u32| &px[((y * w + x) * 4) as usize..((y * w + x) * 4 + 3) as usize];
        assert!(at(100, 75).iter().any(|c| *c > 60), "{:?}", at(100, 75));
        assert!(at(2, 2).iter().all(|c| *c < 10));
    }
}
