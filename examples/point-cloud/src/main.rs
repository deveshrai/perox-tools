//! Point Cloud Studio: open a scan (PLY, XYZ, PCD, LAS, OBJ) or a sample, clean it (thin
//! it, drop stray points), and turn it into a mesh: a closed surface from the points'
//! normals, or a terrain sheet. See it all in a 3D View, as balls of a size you choose or
//! as the mesh, and save the mesh as STL, OBJ or PLY.
//!
//! A PeroxIDE showcase sample. The window (`ui/main_window.slint`) and its parts
//! (`ui/parts/`) were made in PeroxIDE's form designer; each `callback` the window
//! declares is a method of `MainWindowHandlers` below. `BUILDING.md` tells how.

mod cloud;
mod io;
mod kdtree;
mod process;
mod samples;

perox_ui::include_ui!();

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use perox_ui::background::Progress;
use perox_ui::view3d::{ItemId, Mesh, Points, View3D};
use slint::{Color, ComponentHandle, ModelRc, VecModel};

use cloud::{Cloud, height_colour};

/// What a job on another thread hands back.
enum Done {
    Loaded {
        cloud: Cloud,
        name: String,
        info: String,
    },
    Cleaned {
        cloud: Cloud,
        removed: usize,
    },
    Normals(Cloud),
    Meshed {
        mesh: Mesh,
        cloud: Cloud,
        secs: f64,
    },
    Failed(String),
}

struct App {
    /// As loaded, and as cleaned.
    original: Cloud,
    cloud: Cloud,
    spacing: f32,
    removed: usize,
    mesh: Option<Mesh>,
    mesh_secs: f64,
    view: View3D,
    points_id: Option<ItemId>,
    mesh_id: Option<ItemId>,
    done: Arc<Mutex<Option<Done>>>,
    /// Start-up: build the mesh once the cloud is in.
    then_mesh: bool,
}

fn group(v: usize) -> String {
    let s = v.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Three significant figures.
fn sig(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let digits = (2 - v.abs().log10().floor() as i32).max(0) as usize;
    let s = format!("{:.*}", digits, v);
    if v.abs() >= 1000.0 {
        group(v.round() as usize)
    } else {
        s
    }
}

fn reading(label: &str, value: String, unit: &str, warn: bool) -> Reading {
    Reading {
        label: label.into(),
        value: value.into(),
        unit: unit.into(),
        warn,
    }
}

impl App {
    /// Runs `work` on another thread, showing its progress; `job_done` picks up the result.
    fn start(
        &self,
        ui: &MainWindow,
        label: &str,
        work: impl FnOnce(&Progress) -> Done + Send + 'static,
    ) {
        ui.set_busy(true);
        ui.set_progress(0.0);
        ui.set_status(label.into());
        let slot = self.done.clone();
        perox_ui::background::run(
            ui,
            work,
            |ui: &MainWindow, p, note| {
                ui.set_progress(p);
                if !note.is_empty() {
                    ui.set_status(note.into());
                }
            },
            move |ui: &MainWindow, result| {
                if let Ok(mut s) = slot.lock() {
                    *s = Some(result);
                }
                ui.invoke_job_done();
            },
        );
    }

    fn toast(&self, ui: &MainWindow, text: String) {
        ui.set_toast(text.into());
        let weak = ui.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_secs(4), move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_toast("".into());
            }
        });
    }

    /// The points (and mesh) in the view, as the display settings say.
    fn show(&mut self, ui: &MainWindow) {
        let c = &self.cloud;
        let colours: Vec<[u8; 4]> = match ui.get_color_mode() {
            0 if c.col.len() == c.len() => c.col.clone(),
            0 | 1 => {
                let b = c.bounds();
                let h = (b.max[2] - b.min[2]).max(1e-9);
                c.pos
                    .iter()
                    .map(|p| height_colour((p[2] - b.min[2]) / h))
                    .collect()
            }
            2 if c.nrm.len() == c.len() => c
                .nrm
                .iter()
                .map(|n| [n[0], n[1], n[2]].map(|v| (v.abs() * 220.0 + 30.0) as u8))
                .map(|[r, g, b]| [r, g, b, 255])
                .collect(),
            _ => vec![[148, 226, 213, 255]; c.len()],
        };
        let points = Points::new(c.pos.clone())
            .rgba(colours)
            .size(self.spacing * ui.get_point_scale());
        match self.points_id {
            Some(id) => self.view.set(id, points),
            None => self.points_id = Some(self.view.add(points)),
        }
        match (&self.mesh, self.mesh_id) {
            (Some(m), Some(id)) => self.view.set(id, m.clone()),
            (Some(m), None) => self.mesh_id = Some(self.view.add(m.clone())),
            (None, Some(id)) => {
                self.view.remove(id);
                self.mesh_id = None;
            }
            (None, None) => {}
        }
        let show = ui.get_show();
        let has_mesh = self.mesh.is_some();
        if let Some(id) = self.points_id {
            self.view.set_visible(id, show != 1 || !has_mesh);
        }
        if let Some(id) = self.mesh_id {
            self.view.set_visible(id, show != 0);
        }
        self.stats(ui);
    }

    fn stats(&self, ui: &MainWindow) {
        let c = &self.cloud;
        let b = c.bounds();
        let size = format!(
            "{} × {} × {}",
            sig(f64::from(b.max[0] - b.min[0])),
            sig(f64::from(b.max[1] - b.min[1])),
            sig(f64::from(b.max[2] - b.min[2]))
        );
        let mut rows = vec![
            reading("Points", group(c.len()), "", false),
            reading("Loaded", group(self.original.len()), "", false),
            reading("Removed by cleaning", group(self.removed), "", false),
            reading("Size", size.clone(), "", false),
            reading("Spacing (typical)", sig(f64::from(self.spacing)), "", false),
            reading(
                "Colours",
                if c.col.len() == c.len() {
                    "from the file"
                } else {
                    "none"
                }
                .into(),
                "",
                false,
            ),
            reading(
                "Normals",
                if c.nrm.len() == c.len() {
                    "estimated"
                } else {
                    "not yet"
                }
                .into(),
                "",
                false,
            ),
        ];
        if self.original.len() == c.len() {
            rows.remove(2);
        }
        ui.set_cloud_stats(ModelRc::from(Rc::new(VecModel::from(rows))));
        let mut mesh_rows = Vec::new();
        let mut warn = String::new();
        if let Some(m) = &self.mesh {
            let closed = process::watertight(m);
            let (area, volume) = process::area_volume(m);
            mesh_rows.push(reading("Triangles", group(m.indices.len() / 3), "", false));
            mesh_rows.push(reading("Vertices", group(m.positions.len()), "", false));
            mesh_rows.push(reading(
                "Watertight",
                if closed { "yes" } else { "no" }.into(),
                "",
                !closed && ui.get_method() == 0,
            ));
            mesh_rows.push(reading("Surface area", sig(area), "units²", false));
            if closed {
                mesh_rows.push(reading("Volume", sig(volume), "units³", false));
            }
            mesh_rows.push(reading(
                "Built in",
                format!("{:.2}", self.mesh_secs),
                "s",
                false,
            ));
            if !closed && ui.get_method() == 0 {
                warn = "The surface has openings where the scan has gaps or is thin. More detail, or cleaning first, can close them; a 3D printer needs it closed.".into();
            }
        }
        if c.len() > 5_000_000 {
            warn = "A very big cloud: thinning it first (Clean, with “one point per” above 0) makes everything faster.".into();
        }
        ui.set_has_mesh(self.mesh.is_some());
        ui.set_mesh_stats(ModelRc::from(Rc::new(VecModel::from(mesh_rows))));
        ui.set_warning(warn.into());
        ui.set_summary(
            match &self.mesh {
                Some(m) => format!(
                    "{} points · {} triangles · {size}",
                    group(c.len()),
                    group(m.indices.len() / 3)
                ),
                None => format!("{} points · {size}", group(c.len())),
            }
            .into(),
        );
    }

    fn loaded(&mut self, ui: &MainWindow, cloud: Cloud, name: String, info: String) {
        self.spacing = cloud.spacing();
        self.original = cloud.clone();
        self.cloud = cloud;
        self.removed = 0;
        self.mesh = None;
        ui.set_source_name(name.into());
        ui.set_source_info(info.into());
        // Terrain-like (wide and flat) clouds start on the terrain method.
        let b = self.cloud.bounds();
        let (w, d, h) = (
            b.max[0] - b.min[0],
            b.max[1] - b.min[1],
            b.max[2] - b.min[2],
        );
        ui.set_method(if h < 0.25 * w.max(d) { 1 } else { 0 });
        ui.set_show(0);
        // (Colouring by normal works them out first.)
        self.display_changed(ui);
        self.view.look_from(-55.0, 28.0);
        self.view.fit();
        if std::mem::take(&mut self.then_mesh) && !ui.get_busy() {
            self.build_mesh(ui);
        }
    }

    fn load_sample(&self, ui: &MainWindow, which: usize) {
        self.start(ui, "Making the sample", move |p| {
            p.report(0.3, "Scanning the sample");
            let cloud = samples::make(which);
            let info = format!(
                "Sample · {} points with colours, some noise and strays",
                group(cloud.len())
            );
            Done::Loaded {
                cloud,
                name: samples::NAMES[which.min(3)].into(),
                info,
            }
        });
    }

    fn load_file(&self, ui: &MainWindow, path: std::path::PathBuf) {
        self.start(ui, "Reading the file", move |p| {
            p.report(0.2, "Reading the file");
            match io::load(&path) {
                Ok(cloud) => {
                    let info = format!(
                        "{} · {} points{}",
                        path.file_name()
                            .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
                        group(cloud.len()),
                        if cloud.col.len() == cloud.len() {
                            " with colours"
                        } else {
                            ""
                        }
                    );
                    let name = path
                        .file_stem()
                        .map_or("Point cloud".into(), |n| n.to_string_lossy().into_owned());
                    Done::Loaded { cloud, name, info }
                }
                Err(e) => Done::Failed(format!("Couldn't read it: {e}")),
            }
        });
    }
}

impl MainWindowHandlers for App {
    fn open_file(&mut self, ui: &MainWindow) {
        let filters: &[(&str, &[&str])] = &[(
            "Point clouds",
            &[
                "ply", "xyz", "txt", "csv", "pts", "asc", "pcd", "las", "obj",
            ],
        )];
        if let Some(path) = perox_ui::files::open(ui, "Open a point cloud", filters) {
            self.load_file(ui, path);
        }
    }

    fn sample_picked(&mut self, ui: &MainWindow, index: i32) {
        self.load_sample(ui, index.max(0) as usize);
    }

    fn display_changed(&mut self, ui: &MainWindow) {
        // Normal colours need normals: work them out first.
        if ui.get_color_mode() == 2 && self.cloud.nrm.len() != self.cloud.len() {
            let mut c = self.cloud.clone();
            self.start(ui, "Estimating normals", move |p| {
                process::normals(&mut c, 12, p);
                Done::Normals(c)
            });
            return;
        }
        self.show(ui);
    }

    fn clean(&mut self, ui: &MainWindow) {
        let c = self.cloud.clone();
        let size = ui.get_voxel() * self.spacing;
        let (k, sd) = (ui.get_outlier_k().round() as usize, ui.get_outlier_sd());
        self.start(ui, "Cleaning", move |p| {
            let before = c.len();
            p.report(0.1, "Thinning");
            let thin = process::thin(&c, size);
            p.report(0.4, "Finding stray points");
            let (clean, _) = process::drop_outliers(&thin, k.max(2), sd);
            Done::Cleaned {
                removed: before - clean.len(),
                cloud: clean,
            }
        });
    }

    fn reset_cloud(&mut self, ui: &MainWindow) {
        self.cloud = self.original.clone();
        self.spacing = self.cloud.spacing();
        self.removed = 0;
        self.show(ui);
    }

    fn build_mesh(&mut self, ui: &MainWindow) {
        let mut c = self.cloud.clone();
        let terrain = ui.get_method() == 1;
        let res = ui.get_resolution().round() as usize;
        let passes = ui.get_smoothing().round() as usize;
        self.start(ui, "Building the mesh", move |p| {
            let t0 = std::time::Instant::now();
            let mut mesh = if terrain {
                p.report(0.3, "Gridding the ground");
                process::terrain(&c, res)
            } else {
                if c.nrm.len() != c.len() {
                    p.report(0.05, "Estimating normals");
                    process::normals(&mut c, 12, p);
                }
                process::surface(&c, res, p)
            };
            p.report(0.9, "Smoothing");
            process::smooth(&mut mesh, passes);
            if mesh.indices.is_empty() {
                return Done::Failed(
                    "No surface came out: try more detail, or the other method.".into(),
                );
            }
            Done::Meshed {
                mesh,
                cloud: c,
                secs: t0.elapsed().as_secs_f64(),
            }
        });
    }

    fn export(&mut self, ui: &MainWindow, kind: i32) {
        let stem = ui
            .get_source_name()
            .to_string()
            .replace(['/', '\\', ' '], "-")
            .to_lowercase();
        let (what, ext, bytes): (&str, &str, Vec<u8>) = match (kind, &self.mesh) {
            (0, Some(m)) => ("STL", "stl", perox_ui::view3d::write_stl(m)),
            (1, Some(m)) => ("OBJ", "obj", perox_ui::view3d::write_obj(m).into_bytes()),
            (2, Some(m)) => ("PLY", "ply", perox_ui::view3d::write_ply(&m.clone().into())),
            (3, _) => {
                let mut p = Points::new(self.cloud.pos.clone());
                if self.cloud.col.len() == self.cloud.len() {
                    p = p.rgba(self.cloud.col.clone());
                }
                ("PLY", "ply", perox_ui::view3d::write_ply(&p.into()))
            }
            _ => return,
        };
        let name = if kind == 3 {
            format!("{stem}-points.{ext}")
        } else {
            format!("{stem}-mesh.{ext}")
        };
        if let Some(path) =
            perox_ui::files::save(ui, &format!("Save as {what}"), &name, &[(what, &[ext][..])])
        {
            let msg = match std::fs::write(&path, bytes) {
                Ok(()) => format!("Saved {}", path.display()),
                Err(e) => format!("Couldn't save it: {e}"),
            };
            self.toast(ui, msg);
        }
    }

    fn look(&mut self, _ui: &MainWindow, side: i32) {
        match side {
            1 => self.view.look_from(0.0, 89.0),
            2 => self.view.look_from(0.0, 4.0),
            3 => self.view.look_from(90.0, 4.0),
            4 => self.view.look_from(-55.0, 28.0),
            _ => {}
        }
        self.view.fit();
    }

    fn job_done(&mut self, ui: &MainWindow) {
        let Some(done) = self.done.lock().ok().and_then(|mut s| s.take()) else {
            return;
        };
        ui.set_busy(false);
        match done {
            Done::Loaded { cloud, name, info } => self.loaded(ui, cloud, name, info),
            Done::Cleaned { cloud, removed } => {
                self.removed += removed;
                self.cloud = cloud;
                self.spacing = self.cloud.spacing();
                self.toast(ui, format!("Cleaned: {} points fewer", group(removed)));
                self.show(ui);
            }
            Done::Normals(c) => {
                self.cloud = c;
                self.show(ui);
            }
            Done::Meshed { mesh, cloud, secs } => {
                self.cloud = cloud;
                self.mesh = Some(mesh);
                self.mesh_secs = secs;
                ui.set_show(1);
                self.show(ui);
            }
            Done::Failed(e) => self.toast(ui, e),
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let view = ui.scene_view();
    view.set_background(
        Color::from_rgb_u8(18, 26, 40),
        Color::from_rgb_u8(9, 13, 20),
    );
    ui.set_samples(ModelRc::from(Rc::new(VecModel::from(
        samples::NAMES
            .iter()
            .map(|s| (*s).into())
            .collect::<Vec<slint::SharedString>>(),
    ))));
    if let Some(c) = arg("--color").and_then(|v| v.parse().ok()) {
        ui.set_color_mode(c);
    }
    let app = App {
        original: Cloud::default(),
        cloud: Cloud::default(),
        spacing: 0.01,
        removed: 0,
        mesh: None,
        mesh_secs: 0.0,
        view,
        points_id: None,
        mesh_id: None,
        done: Arc::new(Mutex::new(None)),
        then_mesh: args.iter().any(|a| a == "--mesh"),
    };
    let sample = arg("--sample")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0usize);
    ui.set_sample(sample as i32);
    match arg("--file") {
        Some(f) => app.load_file(&ui, f.into()),
        None => app.load_sample(&ui, sample),
    }
    if let Some(s) = arg("--show").and_then(|v| v.parse::<i32>().ok()) {
        // After the mesh is built, which sets it.
        let weak = ui.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_secs(4), move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_show(s);
                ui.invoke_display_changed();
            }
        });
    }
    ui.connect(app);
    ui.run()
}
