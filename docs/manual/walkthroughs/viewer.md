# Walkthrough: 3D Shape Studio

From an empty form to a small 3D app: add cubes, spheres, cylinders, cones and rings in colours you pick, turn and zoom them with the mouse or a finger, open STL, OBJ and PLY models, and export the scene as an STL file for a 3D printer. About 30 minutes. It shows how the **3D View** works: what the designer adds to the window, and how Rust fills it.

![The finished Shape Studio](../img/walkthroughs/shape-studio/08-running.png)

You'll learn to:
- put a 3D View on a form, beside ordinary controls;
- add meshes to it, colour them and place them, and frame the camera;
- read 3D model files and write STL;
- use switches for settings that are on or off.

The finished app is in `walkthroughs/shape-studio`. The [view3d reference](../api/view3d.md) has everything the 3D View can do.

## 1. Make the app

1. **File › New App…**, pick **Empty Form**, press **Choose Folder and Create…** and name the folder `shape-studio`.
2. In **Objects**, click **MainWindow** and set **title** `Shape Studio`, **preferred-width** `1000px` and **preferred-height** `660px`. A 3D view wants room.
3. Select the window's **VerticalBox** and set its **alignment** to `stretch`, so what's in it can fill the window's height.

## 2. Two columns

The controls go in a column on the left; the 3D View fills the rest.

1. Drag a **HorizontalBox** into the window. Name it `main` and set **vertical-stretch** to `1`, so it fills the window.
2. Drag a **VerticalBox** into `main`. Name it `panel`, set **width** to `250px` and **alignment** to `start` (its controls stack at the top).

## 3. The controls

Drag these into `panel`, in this order. For each, set the name and properties shown:

| Widget | Name | Properties |
|---|---|---|
| **Text** | `heading` | **text** `Shape Studio`, **font-size** `22px`, **font-weight** `700` |
| **Text** | | **text** `Shape` |
| **ComboBox** | `shape` | **model** (with **Bind to an expression**, `(x)`): `["Cube", "Sphere", "Cylinder", "Cone", "Torus"]` |
| **Text** | `size_label` | **text** `Size 1.0` |
| **Slider** | `size` | **minimum** `0.2`, **maximum** `3`, **value** `1` |
| **Text** | | **text** `Colour` |
| **ComboBox** | `colour` | **model**: `["Orange", "Teal", "Violet", "Slate"]` |
| **Button** | `add` | **text** `Add shape`, **primary** on |
| **HorizontalBox** | `file_row` | **padding** `0px` (so its buttons line up with the others) |
| **Button**, into `file_row` | `open` | **text** `Open…`, **horizontal-stretch** `1` |
| **Button**, into `file_row` | `export` | **text** `Export STL…`, **horizontal-stretch** `1` |
| **Button** | `clear` | **text** `Clear` |
| **Switch** | `spin` | **text** `Fly around` |
| **Switch** | `grid` | **text** `Floor grid`, **checked** on |
| **Text** | `stats` | **text** empty, **color** `#6b7280`, **wrap** `word-wrap` |

![The control panel](../img/walkthroughs/shape-studio/03-panel.png)

A **Switch** is for a setting that's on or off and takes effect at once; a **CheckBox** is for a choice that's acted on later (in a form, say).

## 4. The 3D View

1. In **Widgets**, find **3D View** in the *Widgets* group (type `3d` in **Filter**).
2. Drag it into `main`, **after** `panel` (in **Objects**, drop it on `main`'s row: it goes in at the end).
3. Name it `scene`.
4. Set its **horizontal-stretch** to `1`, so it takes the width the panel leaves.
5. Save.

![The 3D View on the form](../img/walkthroughs/shape-studio/04-view3d.png)

On the canvas the 3D View is an empty area: the picture is drawn by your app's code, so it shows when the app runs.

### What the designer added

Press **Source** to look. The 3D View is an ordinary `Image` with a `TouchArea` and a pinch handler inside it, and the window has gained five declarations for it:

```slint
in property <image> scene_image;                 // the picture Rust draws
out property <length> scene_width: scene.width;  // how big it is
out property <length> scene_height: scene.height;
callback scene_resized();                         // it changed size
callback scene_view3d(kind: int, x: float, y: float, a: float, b: float);  // a drag, wheel or pinch
```

You don't wire any of these: the build knows them by their names (`<name>_image`, `<name>_view3d`, …) and connects them to a `View3D` in Rust, which redraws when the view is resized and turns, slides and zooms with the mouse and touch. All your code does is ask for it: `ui.scene_view()`.

## 5. Use from code

Select each element and click **Use from code** (`<>`) beside the property:

| Element | Property | In Rust |
|---|---|---|
| `shape` | **current-index** | `ui.get_shape_current_index()`: 0 for Cube … 4 for Torus |
| `size` | **value** | `ui.get_size_value()` |
| `size_label` | **text** | `ui.set_size_label_text(…)` |
| `colour` | **current-index** | `ui.get_colour_current_index()` |
| `spin` | **checked** | `ui.get_spin_checked()` |
| `grid` | **checked** | `ui.get_grid_checked()` |
| `stats` | **text** | `ui.set_stats_text(…)` |

## 6. Events

| Element | Event |
|---|---|
| `add` | **clicked** |
| `size` | **changed** (to show the size as it moves) |
| `open` | **clicked** |
| `export` | **clicked** |
| `clear` | **clicked** |
| `spin` | **toggled** |
| `grid` | **toggled** |

Select each and click the arrow beside the event (for the buttons, double-clicking them on the canvas does the same). `src/main.rs` gets seven empty methods.

![The handlers](../img/walkthroughs/shape-studio/06-handlers.png)

## 7. The code

Open `src/main.rs`. Leave `perox_ui::include_ui!();` at the top; replace the rest, part by part.

### Shapes

```rust
use perox_ui::view3d::{Item, ItemId, Mesh, View3D};
use slint::{Color, ComponentHandle};

const COLOURS: [(u8, u8, u8); 4] = [(249, 115, 22), (20, 184, 166), (139, 92, 246), (100, 116, 139)];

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
```

A `Mesh` is a surface made of triangles. `perox_ui::view3d` makes the common shapes for you, centred on the origin; a mesh from a file, or one you compute (a terrain, a part), is a `Mesh` too. The order of the `match` follows the ComboBox's list.

### Joining meshes for an STL file

```rust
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
```

A mesh is a list of corner positions (`positions`) and, three at a time, which corners make each triangle (`indices`). Putting two together means the second one's corner numbers start after the first one's. `with_normals` keeps the shading the shapes already have; `Mesh::new` would work it out again.

### The app

```rust
struct App {
    view: View3D,
    /// What's in the scene: each shape's id in the view and its mesh.
    shapes: Vec<(ItemId, Mesh)>,
    /// Where the next shape goes along x.
    next_x: f32,
}
```

`View3D` is the 3D View's Rust side. Adding something to it returns an `ItemId`, for changing or removing it later. The app keeps the meshes too, for exporting.

### Adding a shape

```rust
impl App {
    fn add(&mut self, ui: &MainWindow, kind: i32, size: f32, colour: usize) {
        let (r, g, b) = COLOURS[colour.min(COLOURS.len() - 1)];
        // Side by side along x, resting on the floor (z = 0).
        let x = self.next_x + size / 2.0;
        let mesh = shape(kind, size).at([x, 0.0, size / 2.0]).color(Color::from_rgb_u8(r, g, b));
        self.next_x = x + size / 2.0 + 0.3;
        let id = self.view.add(mesh.clone());
        self.shapes.push((id, mesh));
        self.view.fit();
        self.update_stats(ui);
    }

    fn update_stats(&self, ui: &MainWindow) {
        let triangles: usize = self.shapes.iter().map(|(_, m)| m.indices.len() / 3).sum();
        let s = self.view.stats();
        let renderer = if s.renderer.is_empty() { String::new() } else { format!(" · {}", s.renderer) };
        ui.set_stats_text(format!("{} shapes, {triangles} triangles{renderer}", self.shapes.len()).into());
    }
}
```

- The 3D View's floor is the x–y plane, with **z up**. A shape made at the origin is half below the floor, so `at([x, 0.0, size / 2.0])` lifts it by half its height and moves it along x, beside the one before.
- `.color(…)` colours the whole mesh. The view lights it, so it shades from light to dark.
- `view.add(…)` shows it, and `view.fit()` moves the camera back until everything is in sight.
- `view.stats()` says which renderer is drawing: `OpenGL …` on the graphics card, or `software` where OpenGL isn't there. It's empty until the first picture is drawn.

### The handlers

```rust
impl MainWindowHandlers for App {
    fn add_clicked(&mut self, ui: &MainWindow) {
        let (kind, size, colour) = (ui.get_shape_current_index(), ui.get_size_value(), ui.get_colour_current_index());
        self.add(ui, kind, size, colour.max(0) as usize);
    }

    fn size_changed(&mut self, ui: &MainWindow, value: f32) {
        ui.set_size_label_text(format!("Size {value:.1}").into());
    }
```

`current-index` is -1 when nothing is chosen, so `.max(0)` keeps the colour a valid position.

#### Opening a model

```rust
    fn open_clicked(&mut self, ui: &MainWindow) {
        let types = [("3D models", &["stl", "obj", "ply"][..])];
        let Some(path) = perox_ui::files::open(ui, "Open a 3D model", &types) else { return };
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
```

- [`files::open`](../api/files.md) shows the system's Open dialog, offering only the file types given; `None` means it was cancelled.
- `view3d::load_file` reads a file by its extension: STL, OBJ, PLY, XYZ point clouds, and STEP. A file can hold several things (a PLY can be a point cloud, an OBJ several parts), so it gives back a list of `Item`s: meshes, points or lines. They're all shown; the meshes are kept for exporting.
- If the file can't be read, the error says why ("not an STL file", "line 12: …"); a message box shows it.

#### Exporting STL

```rust
    fn export_clicked(&mut self, ui: &MainWindow) {
        if self.shapes.is_empty() {
            perox_ui::toast::show(ui, "Add a shape first");
            return;
        }
        let Some(path) = perox_ui::files::save(ui, "Export for 3D printing", "shapes.stl", &[("STL", &["stl"])]) else {
            return;
        };
        let meshes: Vec<Mesh> = self.shapes.iter().map(|(_, m)| m.clone()).collect();
        match std::fs::write(&path, perox_ui::view3d::write_stl(&merge(&meshes))) {
            Ok(()) => perox_ui::toast::show(ui, "Saved for 3D printing"),
            Err(e) => perox_ui::msgbox::error(ui, "Couldn't save it", &e.to_string()),
        }
    }
```

`write_stl` gives the bytes of a binary STL file, the format every slicer (PrusaSlicer, Cura, Bambu Studio) opens. Its units are whatever you used: slicers take them as millimetres, so a size-1 cube prints 1 mm across. Scale the meshes up (`Mesh::scaled`) for a real print.

#### Clearing and the switches

```rust
    fn clear_clicked(&mut self, ui: &MainWindow) {
        self.view.clear();
        self.shapes.clear();
        self.next_x = 0.0;
        self.update_stats(ui);
    }

    fn spin_toggled(&mut self, ui: &MainWindow) {
        self.view.spin(if ui.get_spin_checked() { 20.0 } else { 0.0 });
    }

    fn grid_toggled(&mut self, ui: &MainWindow) {
        self.view.set_grid(ui.get_grid_checked());
    }
}
```

`spin(20.0)` turns the view 20 degrees a second, for a showcase; dragging stops it.

### main

```rust
fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let view = ui.scene_view();
    view.set_background(Color::from_rgb_u8(30, 41, 59), Color::from_rgb_u8(15, 23, 42));
    let mut app = App { view, shapes: Vec::new(), next_x: 0.0 };
    // Something to look at: three shapes to start with.
    app.add(&ui, 0, 1.0, 0);
    app.add(&ui, 1, 1.2, 1);
    app.add(&ui, 4, 1.6, 2);
    app.view.look_from(30.0, 25.0);
    ui.connect(app);
    ui.run()
}
```

- `ui.scene_view()` is the `View3D` for the 3D View named `scene`. It's a handle: copies of it (`clone()`) all control the same view.
- `set_background(top, bottom)` paints a gradient behind the scene.
- `look_from(30.0, 25.0)` turns the camera to look from 30° round and 25° up, keeping everything in sight.

![The code](../img/walkthroughs/shape-studio/07-code.png)

## 8. Run it

Press **Run**. Three shapes stand on the floor grid. Now try the view:

| To | With a mouse or trackpad | On a touch screen |
|---|---|---|
| Turn round | Drag | Drag one finger |
| Slide | Right- or middle-drag, or <kbd>⇧</kbd>+drag | Drag two fingers |
| Zoom (towards the pointer) | Scroll wheel, or <kbd>Ctrl</kbd>+drag | Pinch |
| See everything again | Double-click | |

Pick **Cone**, move **Size** to 2.0, choose **Teal** and press **Add shape**. Switch **Fly around** on. Press **Export STL…** and open the file in a slicer, or press **Open…** and pick any STL from the web.

On a computer without working OpenGL (some virtual machines, remote desktops), the view draws in software instead: slower, but the same picture. `stats` says which.

## 9. A test

```rust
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
```

Press **Test**. The 3D View's maths runs without a window, so it can be tested like any other code.

## Where to go from here

- An **Undo** button: `view.remove(id)` takes the last shape away, using the `ItemId` kept in `shapes`. `view.set(id, mesh)` changes one in place, and `view.set_visible(id, false)` hides it (see [view3d](../api/view3d.md)).
- Show measurements: `Lines` draws lines in the scene, for a dimension or a bounding box.
- Show a point cloud from a laser scanner: `load_file` reads `.xyz` and `.ply` points, as the **Point Cloud** sample does (`examples/point-cloud`).
- Back to the start: [Tip Splitter](tip-splitter.md).
