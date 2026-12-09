//! Shape Studio: shapes in a 3D view, turned and zoomed with the mouse or a finger,
//! saved as an STL file for 3D printing.

perox_ui::include_ui!();

use perox_ui::view3d::{Item, ItemId, Mesh, View3D};
use slint::{Color, ComponentHandle};

const COLOURS: [(u8, u8, u8); 4] = [
    (249, 115, 22),
    (20, 184, 166),
    (139, 92, 246),
    (100, 116, 139),
];

/// One shape, made `size` across.
fn shape(kind: i32, size: f32) -> Mesh {
    let r = size / 2.0;
    match kind {
        1 => Mesh::sphere(r),
        2 => Mesh::cylinder(r, size),
        3 => Mesh::cone(r, size),
        4 => Mesh::torus(r * 0.7, r * 0.3),
        _ => Mesh::cube(size),
    }
}

/// All the meshes as one, for an STL file (which has no colours): their positions,
/// normals and triangles, each mesh's numbered on from the one before.
fn merge(meshes: &[Mesh]) -> Mesh {
    let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for m in meshes {
        let base = positions.len() as u32;
        positions.extend_from_slice(&m.positions);
        normals.extend_from_slice(&m.normals);
        indices.extend(m.indices.iter().map(|i| base + i));
    }
    Mesh::with_normals(positions, normals, indices)
}

struct App {
    view: View3D,
    /// What's in the scene: each shape's id in the view and its mesh.
    shapes: Vec<(ItemId, Mesh)>,
    /// Where the next shape goes along x.
    next_x: f32,
}

impl App {
    fn add(&mut self, ui: &MainWindow, kind: i32, size: f32, colour: usize) {
        let (r, g, b) = COLOURS[colour.min(COLOURS.len() - 1)];
        // Side by side along x, resting on the floor (z = 0).
        let x = self.next_x + size / 2.0;
        let mesh = shape(kind, size)
            .at([x, 0.0, size / 2.0])
            .color(Color::from_rgb_u8(r, g, b));
        self.next_x = x + size / 2.0 + 0.3;
        let id = self.view.add(mesh.clone());
        self.shapes.push((id, mesh));
        self.view.fit();
        self.update_stats(ui);
    }

    fn update_stats(&self, ui: &MainWindow) {
        let triangles: usize = self.shapes.iter().map(|(_, m)| m.indices.len() / 3).sum();
        let s = self.view.stats();
        let renderer = if s.renderer.is_empty() {
            String::new()
        } else {
            format!(" · {}", s.renderer)
        };
        ui.set_stats_text(
            format!(
                "{} shapes, {triangles} triangles{renderer}",
                self.shapes.len()
            )
            .into(),
        );
    }
}

impl MainWindowHandlers for App {
    fn add_clicked(&mut self, ui: &MainWindow) {
        let (kind, size, colour) = (
            ui.get_shape_current_index(),
            ui.get_size_value(),
            ui.get_colour_current_index(),
        );
        self.add(ui, kind, size, colour.max(0) as usize);
    }

    fn size_changed(&mut self, ui: &MainWindow, value: f32) {
        ui.set_size_label_text(format!("Size {value:.1}").into());
    }

    fn open_clicked(&mut self, ui: &MainWindow) {
        let types = [("3D models", &["stl", "obj", "ply"][..])];
        let Some(path) = perox_ui::files::open(ui, "Open a 3D model", &types) else {
            return;
        };
        match perox_ui::view3d::load_file(&path) {
            Ok(loaded) => {
                for item in loaded.items {
                    let id = self.view.add(item.clone());
                    if let Item::Mesh(m) = item {
                        self.shapes.push((id, m));
                    }
                }
                self.view.fit();
                self.update_stats(ui);
            }
            Err(e) => perox_ui::msgbox::error(ui, "Couldn't open it", &e.to_string()),
        }
    }

    fn export_clicked(&mut self, ui: &MainWindow) {
        if self.shapes.is_empty() {
            perox_ui::toast::show(ui, "Add a shape first");
            return;
        }
        let Some(path) = perox_ui::files::save(
            ui,
            "Export for 3D printing",
            "shapes.stl",
            &[("STL", &["stl"])],
        ) else {
            return;
        };
        let meshes: Vec<Mesh> = self.shapes.iter().map(|(_, m)| m.clone()).collect();
        match std::fs::write(&path, perox_ui::view3d::write_stl(&merge(&meshes))) {
            Ok(()) => perox_ui::toast::show(ui, "Saved for 3D printing"),
            Err(e) => perox_ui::msgbox::error(ui, "Couldn't save it", &e.to_string()),
        }
    }

    fn clear_clicked(&mut self, ui: &MainWindow) {
        self.view.clear();
        self.shapes.clear();
        self.next_x = 0.0;
        self.update_stats(ui);
    }

    fn spin_toggled(&mut self, ui: &MainWindow) {
        self.view
            .spin(if ui.get_spin_checked() { 20.0 } else { 0.0 });
    }

    fn grid_toggled(&mut self, ui: &MainWindow) {
        self.view.set_grid(ui.get_grid_checked());
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let view = ui.scene_view();
    view.set_background(
        Color::from_rgb_u8(30, 41, 59),
        Color::from_rgb_u8(15, 23, 42),
    );
    let mut app = App {
        view,
        shapes: Vec::new(),
        next_x: 0.0,
    };
    // Something to look at: three shapes to start with.
    app.add(&ui, 0, 1.0, 0);
    app.add(&ui, 1, 1.2, 1);
    app.add(&ui, 4, 1.6, 2);
    app.view.look_from(30.0, 25.0);
    ui.connect(app);
    ui.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_and_merging() {
        let a = shape(0, 1.0);
        let b = shape(1, 1.0).at([2.0, 0.0, 0.0]);
        let m = merge(&[a.clone(), b.clone()]);
        assert_eq!(m.positions.len(), a.positions.len() + b.positions.len());
        assert_eq!(m.indices.len(), a.indices.len() + b.indices.len());
        // A cube 1 across reaches 0.5 from its middle.
        assert!((a.bounds().max[0] - 0.5).abs() < 1e-4);
        // An STL file: an 80-byte header, a count, 50 bytes a triangle.
        let stl = perox_ui::view3d::write_stl(&m);
        assert_eq!(stl.len(), 84 + 50 * m.indices.len() / 3);
    }
}
