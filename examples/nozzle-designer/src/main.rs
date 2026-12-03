//! Nozzle Designer: a rocket engine's nozzle from its propellant, chamber pressure, size
//! and expansion. Ideal-rocket performance (thrust, Isp, c*, CF, flow), the contour (a Rao
//! 80% bell or a 15° cone), a 3D model to turn, the flow along it, the wall's thickness
//! and mass in a chosen material, clusters of engines, and STL, STEP and CSV export.
//!
//! A PeroxIDE showcase sample. The window (`ui/main_window.slint`) and its parts
//! (`ui/parts/`) were made in PeroxIDE's form designer; each `callback` the window
//! declares is a method of `MainWindowHandlers` below. `BUILDING.md` tells how.

mod mesh;
mod nozzle;
mod render;

perox_ui::include_ui!();

use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};

use nozzle::{Design, Inputs};

struct App {
    d: Design,
    /// The 3D view's mesh (coarser than the exports'), and the camera.
    preview: mesh::Mesh,
    yaw: f64,
    pitch: f64,
    base: (f64, f64),
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn group(v: f64, decimals: usize) -> String {
    let s = format!("{:.*}", decimals, v.abs());
    let (int, frac) = s.split_once('.').map_or((s.as_str(), ""), |(a, b)| (a, b));
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    let sign = if v < 0.0 { "-" } else { "" };
    if frac.is_empty() {
        format!("{sign}{out}")
    } else {
        format!("{sign}{out}.{frac}")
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

fn inputs(ui: &MainWindow) -> Inputs {
    Inputs {
        propellant: ui.get_propellant().max(0) as usize,
        pc: f64::from(ui.get_pc()),
        contraction: f64::from(ui.get_contraction()),
        lstar: f64::from(ui.get_lstar()),
        thrust: (ui.get_size_mode() == 0).then(|| f64::from(ui.get_thrust())),
        throat: (ui.get_size_mode() == 1).then(|| f64::from(ui.get_throat())),
        altitude: f64::from(ui.get_altitude()),
        eps: (ui.get_exp_mode() == 1).then(|| f64::from(ui.get_eps())),
        bell: ui.get_contour() == 0,
        material: ui.get_material().max(0) as usize,
        safety: f64::from(ui.get_safety()),
    }
}

/// Pixels, as a Slint image.
fn image(img: &render::Image) -> slint::Image {
    slint::Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &img.px, img.w, img.h,
    ))
}

impl App {
    fn cluster_mesh(&self, segments: usize, points: usize, ui: &MainWindow) -> mesh::Mesh {
        // Fewer contour points for the preview: every n-th, keeping the ends.
        let c = &self.d.contour;
        let step = (c.len() / points.max(2)).max(1);
        let mut pts: Vec<(f64, f64)> = c.iter().step_by(step).copied().collect();
        if pts.last() != c.last() {
            pts.extend(c.last());
        }
        let one = mesh::revolve(&pts, self.d.wall, segments);
        let count = ui.get_cluster().round().clamp(1.0, 9.0) as usize;
        let pitch = 2.0 * (self.d.re + self.d.wall) * 1000.0 + f64::from(ui.get_spacing());
        let mut all = mesh::Mesh::default();
        for (y, z) in mesh::cluster(count, pitch) {
            all.append(&one, [0.0, y, z]);
        }
        all
    }

    fn update(&mut self, ui: &MainWindow) {
        let d = nozzle::design(&inputs(ui));
        let p = d.p;
        ui.set_propellant_info(
            format!(
                "γ {} · Tc {} K · M {} g/mol · c* {} m/s",
                p.gamma,
                group(p.tc, 0),
                p.molar,
                group(d.cstar, 0)
            )
            .into(),
        );
        let isp_sl = d.isp(d.cf_sl);
        let isp_vac = d.isp(d.cf_vac);
        let isp = d.isp(d.cf);
        let alt = ui.get_altitude();
        ui.set_summary(
            format!(
                "{} kN at {alt:.1} km · Isp {} s · ε {:.1} · {}",
                group(d.thrust / 1000.0, 1),
                group(isp, 0),
                d.eps,
                d.p.name
            )
            .into(),
        );
        let sep = d.separates_at_sea_level() || d.cf_sl <= 0.0;
        let kn = |n: f64| group(n / 1000.0, if n < 10_000.0 { 2 } else { 1 });
        ui.set_perf(model(vec![
            reading("Thrust at the design altitude", kn(d.thrust), "kN", false),
            // At sea level an upper stage's flow separates: the ideal sum means nothing there.
            if sep {
                reading("Thrust at sea level", "separates".into(), "", true)
            } else {
                reading("Thrust at sea level", kn(d.thrust_at(d.cf_sl)), "kN", false)
            },
            reading("Thrust in vacuum", kn(d.thrust_at(d.cf_vac)), "kN", false),
            reading("Isp at the design altitude", group(isp, 1), "s", false),
            if sep {
                reading("Isp at sea level", "separates".into(), "", true)
            } else {
                reading("Isp at sea level", group(isp_sl, 1), "s", false)
            },
            reading("Isp in vacuum", group(isp_vac, 1), "s", false),
            reading("Thrust coefficient CF", format!("{:.3}", d.cf), "", false),
            reading(
                "Characteristic velocity c*",
                group(d.cstar, 0),
                "m/s",
                false,
            ),
            reading("Propellant flow", format!("{:.3}", d.mdot), "kg/s", false),
            reading("Exhaust velocity", group(d.ve, 0), "m/s", false),
            reading("Exit Mach number", format!("{:.2}", d.me), "", false),
            reading("Exit pressure", format!("{:.3}", d.pe / 1e5), "bar", false),
            reading("Exit temperature", group(d.te, 0), "K", false),
        ]));
        let mm = |m: f64| group(m * 1000.0, 1);
        let mut dims = vec![
            reading("Throat diameter", mm(2.0 * d.rt), "mm", false),
            reading("Exit diameter", mm(2.0 * d.re), "mm", false),
            reading("Chamber diameter", mm(2.0 * d.rc), "mm", false),
            reading("Expansion ratio", format!("{:.1}", d.eps), "", d.eps_capped),
            reading("Length overall", mm(d.length), "mm", false),
            reading("Throat from the injector", mm(d.x_throat), "mm", false),
        ];
        if ui.get_contour() == 0 {
            let (n, e) = nozzle::rao_angles(d.eps);
            dims.push(reading(
                "Bell angles θn / θe",
                format!("{n:.1} / {e:.1}"),
                "°",
                false,
            ));
        }
        ui.set_dims(model(dims));
        let count = ui.get_cluster().round().clamp(1.0, 9.0) as usize;
        let pitch = 2.0 * (d.re + d.wall) * 1000.0 + f64::from(ui.get_spacing());
        let spots = mesh::cluster(count, pitch);
        let envelope = spots
            .iter()
            .map(|(y, z)| (y * y + z * z).sqrt())
            .fold(0.0, f64::max)
            * 2.0
            + 2.0 * (d.re + d.wall) * 1000.0;
        ui.set_structure(model(vec![
            reading(
                "Material",
                d.material.name.split(' ').next().unwrap_or("").into(),
                "",
                false,
            ),
            reading(
                "Wall thickness",
                format!("{:.2}", d.wall * 1000.0),
                "mm",
                false,
            ),
            reading(
                "Hoop stress at the chamber",
                group(d.stress, 0),
                "MPa",
                d.stress > d.material.strength,
            ),
            reading(
                "Allowable stress",
                group(d.material.strength, 0),
                "MPa",
                false,
            ),
            reading("Mass of one nozzle", format!("{:.2}", d.mass), "kg", false),
            reading("Engines in the cluster", count.to_string(), "", false),
            reading(
                "Cluster thrust (design)",
                kn(d.thrust * count as f64),
                "kN",
                false,
            ),
            reading(
                "Cluster propellant flow",
                format!("{:.2}", d.mdot * count as f64),
                "kg/s",
                false,
            ),
            reading("Cluster across", group(envelope, 0), "mm", false),
        ]));
        let mut warn = Vec::new();
        if d.separates_at_sea_level() {
            warn.push("At sea level the exhaust would separate from the wall (exit pressure below 0.4 of the air's): fine for an upper stage, not for one that starts on the ground.".to_owned());
        }
        if d.eps_capped {
            warn.push("The best expansion at this altitude is past 300: the ratio is held at 300 (a longer nozzle gains little more).".into());
        }
        if d.pe > 3.0 * d.pa && d.pa > 1.0 {
            warn.push(format!("Under-expanded: the exhaust leaves at {:.1} times the ambient pressure, wasting thrust; a larger expansion ratio would help.", d.pe / d.pa));
        }
        ui.set_warning(warn.join("\n\n").into());

        // The contour, true to scale, centred in a 1000 × 400 box.
        let len = d.length.max(1e-9);
        let rmax = d.contour.iter().map(|p| p.1 + d.wall).fold(0.0, f64::max);
        let s = (960.0 / len).min(185.0 / rmax);
        let x0 = (1000.0 - len * s) / 2.0;
        let pt =
            |x: f64, r: f64, sign: f64| format!("{:.1} {:.1}", x0 + x * s, 200.0 - sign * r * s);
        let line = |sign: f64| {
            d.contour
                .iter()
                .enumerate()
                .map(|(i, (x, r))| {
                    format!("{} {}", if i == 0 { "M" } else { "L" }, pt(*x, *r, sign))
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut fill = line(1.0);
        for (x, r) in d.contour.iter().rev() {
            fill.push_str(&format!(" L {}", pt(*x, *r, -1.0)));
        }
        fill.push_str(" Z");
        ui.set_profile(line(1.0).into());
        ui.set_profile_low(line(-1.0).into());
        ui.set_profile_fill(fill.into());
        ui.set_centerline(
            format!("M {:.1} 200 L {:.1} 200", x0 - 10.0, x0 + len * s + 10.0).into(),
        );
        ui.set_throat_x(((x0 + d.x_throat * s) / 1000.0) as f32);

        // The flow along it.
        let flow = d.flow();
        let max_m = flow.iter().map(|f| f.1).fold(1.0, f64::max);
        let plot = |k: usize, scale: f64| {
            flow.iter()
                .enumerate()
                .map(|(i, f)| {
                    let v = [f.1, f.2, f.3][k] / scale;
                    format!(
                        "{} {:.1} {:.1}",
                        if i == 0 { "M" } else { "L" },
                        f.0 / len * 1000.0,
                        95.0 - v * 90.0
                    )
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        ui.set_mach_line(plot(0, max_m).into());
        ui.set_p_line(plot(1, 1.0).into());
        ui.set_t_line(plot(2, 1.0).into());
        self.d = d;
        self.preview = self.cluster_mesh(40, 70, ui);
        self.draw_3d(ui);
        self.draw_flow(ui);
    }

    fn draw_3d(&self, ui: &MainWindow) {
        if ui.get_view() != 1 {
            return;
        }
        let scale = ui.window().scale_factor();
        let (w, h) = (
            (ui.get_model3d_width() * scale) as u32,
            (ui.get_model3d_height() * scale) as u32,
        );
        let img = render::solid(
            &self.preview,
            w.max(8),
            h.max(8),
            self.yaw,
            self.pitch,
            self.d.material.rgb,
        );
        ui.set_model3d_image(image(&img));
    }

    fn draw_flow(&self, ui: &MainWindow) {
        if ui.get_view() != 2 {
            return;
        }
        let scale = ui.window().scale_factor();
        let (w, h) = (
            (ui.get_flowmap_width() * scale) as u32,
            (ui.get_flowmap_height() * scale) as u32,
        );
        let machs: Vec<f64> = self.d.flow().iter().map(|f| f.1).collect();
        ui.set_flowmap_image(image(&render::flow_map(
            &self.d.contour,
            &machs,
            w.max(8),
            h.max(8),
        )));
    }

    fn save(&self, ui: &MainWindow, what: &str, name: &str, ext: &str, bytes: &[u8]) {
        if let Some(path) =
            perox_ui::files::save(ui, &format!("Export {what}"), name, &[(what, &[ext][..])])
        {
            let msg = match std::fs::write(&path, bytes) {
                Ok(()) => format!("Saved {}", path.display()),
                Err(e) => format!("Couldn't save it: {e}"),
            };
            ui.set_toast(msg.into());
            let weak = ui.as_weak();
            slint::Timer::single_shot(std::time::Duration::from_secs(4), move || {
                if let Some(ui) = weak.upgrade() {
                    ui.set_toast("".into());
                }
            });
        }
    }

    fn contour_csv(&self) -> String {
        let mut csv = String::from("x_mm,r_mm,mach,p_over_pc,t_over_tc\n");
        for ((x, r), f) in self.d.contour.iter().zip(self.d.flow()) {
            csv.push_str(&format!(
                "{:.3},{:.3},{:.4},{:.5},{:.5}\n",
                x * 1000.0,
                r * 1000.0,
                f.1,
                f.2,
                f.3
            ));
        }
        csv
    }

    fn file_stem(&self) -> String {
        format!(
            "nozzle-{}kN-eps{:.0}",
            group(self.d.thrust / 1000.0, 0).replace(',', ""),
            self.d.eps
        )
    }
}

impl MainWindowHandlers for App {
    fn input_changed(&mut self, ui: &MainWindow) {
        self.update(ui);
    }

    fn view_changed(&mut self, ui: &MainWindow, _view: i32) {
        self.draw_3d(ui);
        self.draw_flow(ui);
    }

    fn orbit_start(&mut self, _ui: &MainWindow) {
        self.base = (self.yaw, self.pitch);
    }

    fn orbit(&mut self, ui: &MainWindow, dx: f32, dy: f32) {
        self.yaw = self.base.0 + f64::from(dx) * 0.01;
        self.pitch = (self.base.1 + f64::from(dy) * 0.01).clamp(-1.4, 1.4);
        self.draw_3d(ui);
    }

    fn reset_view(&mut self, ui: &MainWindow) {
        (self.yaw, self.pitch) = (0.9, 0.35);
        self.draw_3d(ui);
    }

    fn model3d_resized(&mut self, ui: &MainWindow) {
        self.draw_3d(ui);
    }

    fn flowmap_resized(&mut self, ui: &MainWindow) {
        self.draw_flow(ui);
    }

    fn export_stl(&mut self, ui: &MainWindow) {
        let m = self.cluster_mesh(96, 400, ui);
        let name = self.file_stem();
        self.save(
            ui,
            "STL",
            &format!("{name}.stl"),
            "stl",
            &mesh::stl(&m, &name),
        );
    }

    fn export_step(&mut self, ui: &MainWindow) {
        let m = self.cluster_mesh(64, 160, ui);
        let name = self.file_stem();
        self.save(
            ui,
            "STEP",
            &format!("{name}.step"),
            "step",
            mesh::step(&m, &name).as_bytes(),
        );
    }

    fn export_csv(&mut self, ui: &MainWindow) {
        let name = self.file_stem();
        self.save(
            ui,
            "CSV",
            &format!("{name}.csv"),
            "csv",
            self.contour_csv().as_bytes(),
        );
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let args: Vec<String> = std::env::args().collect();
    if let Some(v) = args
        .iter()
        .position(|a| a == "--view")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
    {
        ui.set_view(v);
    }
    if let Some(n) = args
        .iter()
        .position(|a| a == "--cluster")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
    {
        ui.set_cluster(n);
    }
    if let Some(km) = args
        .iter()
        .position(|a| a == "--altitude")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
    {
        ui.set_altitude(km);
    }
    let mut app = App {
        d: nozzle::design(&inputs(&ui)),
        preview: mesh::Mesh::default(),
        yaw: 0.9,
        pitch: 0.35,
        base: (0.9, 0.35),
    };
    app.update(&ui);
    // `--export DIR` writes the STL, STEP and contour CSV there and quits (for scripts and tests).
    if let Some(dir) = args
        .iter()
        .position(|a| a == "--export")
        .and_then(|i| args.get(i + 1))
    {
        let dir = std::path::Path::new(dir);
        let name = app.file_stem();
        let write = |ext: &str, bytes: &[u8]| {
            std::fs::write(dir.join(format!("{name}.{ext}")), bytes)
                .map_err(|e| slint::PlatformError::Other(e.to_string()))
        };
        write("stl", &mesh::stl(&app.cluster_mesh(96, 400, &ui), &name))?;
        write(
            "step",
            mesh::step(&app.cluster_mesh(64, 160, &ui), &name).as_bytes(),
        )?;
        write("csv", app.contour_csv().as_bytes())?;
        return Ok(());
    }
    ui.connect(app);
    ui.run()
}
