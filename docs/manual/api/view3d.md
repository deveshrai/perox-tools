# view3d

```rust
use perox_ui::view3d::{View3D, Mesh, Points, Lines, Item, ItemId, Camera};
```

A 3D view for your window: meshes, point clouds and lines, lit and shaded, with the navigation people expect already working. You don't write a renderer, a camera or mouse handling: you put a **3D View** on the form in the designer, then give it things to show from Rust.

- It draws with the window's OpenGL, and on the CPU when OpenGL doesn't start (a virtual machine, a remote desktop). The picture is the same either way. `PEROX_3D=software` in the environment makes it draw on the CPU always, for comparing.
- It navigates by itself: drag to turn, right- or middle-drag (or Shift+drag) to slide, the wheel, Ctrl+drag or a pinch to zoom towards the pointer, and a double-click to see everything again. On a touch screen one finger turns, two pinch and slide.
- Coordinates are your scene's own units (millimetres, metres, whatever your data is in), with **z up**.

The [3D viewer walkthrough](../walkthroughs/viewer.md) builds an app around it step by step.

## Putting one on a form

In the designer, drag **3D View** from the palette's *Widgets* group onto the form and give it a name, say `scene`. The designer adds an `Image` that shows the picture, with a TouchArea and a pinch handler inside it, and the window gets:

| On the window | What it's for |
|---|---|
| `scene_image` | The picture the view draws (you don't set it yourself) |
| `scene_width`, `scene_height` | The view's size, kept up to date |
| `scene_resized()` | Called when its size changes |
| `scene_view3d(kind, x, y, a, b)` | The pointer, passed on to the view |

and the generated code gives your Rust a method for it:

```rust
let view = ui.scene_view();   // a View3D, wired to the window the first time
```

`scene_view()` connects the callbacks above the first time you call it; after that it returns the same view. `View3D` is a cheap handle (a reference-counted pointer): clone it into closures freely.

```rust
let ui = MainWindow::new()?;
let view = ui.scene_view();
view.add(Mesh::sphere(1.0));
view.add(Mesh::cube(1.5).at([3.0, 0.0, 0.0]).color(slint::Color::from_rgb_u8(255, 140, 0)));
ui.run()?;
```

## View3D

### Adding and changing things

| Method | Does |
|---|---|
| `view.add(item) -> ItemId` | Shows a `Mesh`, `Points` or `Lines` (anything `Into<Item>`). Returns its id, for changing or removing it later |
| `view.add_file(path) -> Result<Vec<ItemId>, LoadError>` | Reads an STL, OBJ, PLY, XYZ (also `.txt`, `.csv`, `.pts`, `.asc`) or STEP file and shows what's in it: usually one item, two when an OBJ has faces and lines |
| `view.set(id, item)` | Puts `item` in place of the one `id` names, keeping whether it's shown |
| `view.update(id, \|item\| …)` | Changes an item in place (its colour, positions…) without copying it out |
| `view.item(id) -> Option<Item>` | A copy of an item |
| `view.remove(id)` | Takes one item away |
| `view.clear()` | Takes everything away |
| `view.set_visible(id, on)` | Hides or shows an item without removing it |
| `view.set_color(id, color)` | One colour for the whole item (it drops any per-vertex colours) |
| `view.set_point_size(id, diameter)` | Points' diameter, in the scene's units |
| `view.bounds() -> Bounds` | A box around everything shown |

Replacing an item with `set` is the way to animate or to show a result that changes: build the new `Mesh` and `set` it under the same id.

```rust
let id = view.add(Mesh::surface([-3.0, -3.0], [3.0, 3.0], 60, 60, |x, y| (x * y).sin()));
// Later, with a new function:
view.set(id, Mesh::surface([-3.0, -3.0], [3.0, 3.0], 60, 60, |x, y| (x + y).cos()));
```

`add_file` fails with a `LoadError` whose text says why in words (`can't read .dwg files (STL, OBJ, PLY, XYZ and STEP can be read)`, or what was wrong inside the file). Show it in a message box as it is.

### The look

| Method | Does |
|---|---|
| `view.set_background(top, bottom)` | A vertical gradient behind everything (two `slint::Color`s; the same twice for a plain colour) |
| `view.set_grid(on)` | The grid on the floor, under everything (on by default) |
| `view.set_axes(on)` | The small x (red), y (green), z (blue) marker in the corner (on by default) |

### The camera

The camera orbits a point, `target`, looking at it from `distance` away, `yaw` degrees round the vertical axis and `pitch` degrees above the horizon.

| Method | Does |
|---|---|
| `view.camera() -> Camera` | Where it is now |
| `view.set_camera(camera)` | Puts it somewhere (stops framing new things) |
| `view.look_from(yaw, pitch)` | Turns to look from a direction, keeping the target and distance: `look_from(0.0, 90.0)` looks straight down, `look_from(0.0, 0.0)` from the front |
| `view.fit()` | Frames everything, and goes on framing what's added until someone moves the view |
| `view.set_auto_fit(on)` | Whether new things are framed as they're added (on until the person turns or zooms) |
| `view.spin(degrees_per_second)` | Turns slowly round, for a showcase; `spin(0.0)` stops it. A drag stops it too |

```rust
pub struct Camera {
    pub target: V3,
    /// Round the vertical axis, degrees (0: looking along +y, from −y).
    pub yaw: f32,
    /// Above the horizon, degrees.
    pub pitch: f32,
    pub distance: f32,
    /// Vertical field of view, degrees.
    pub fov: f32,
}
```

`camera.eye()` is where the camera itself is, and `camera.view_matrix()` its view matrix (an `M4`), for your own calculations: which point is nearest the viewer, say.

### Drawing, and how fast it is

| Method | Does |
|---|---|
| `view.invalidate()` | Draws again soon. You rarely need it: adding, changing and navigating already do |
| `view.stats() -> Stats` | Which renderer is drawing (`"OpenGL ES 3.0"`, `"OpenGL 2.1"` or `"software"`), frames drawn, and milliseconds for the last frame, the average and the worst of the last 60 |
| `view.render_image(width, height) -> (w, h, rgba)` | The view's picture drawn on the CPU at a size you choose, as straight RGBA bytes: for saving a picture (with `perox_ui::canvas::rgba` or the `image` crate) or for tests |

The view draws at twice the resolution while it's still (smoother edges) and at the screen's while it's moving, so a big scene stays responsive while you turn it.

## The things it shows

Positions are `V3` (`[f32; 3]`). Colours are `slint::Color` going in; inside they're kept as straight RGBA bytes, `Rgba` (`[u8; 4]`). Items have a default colour each: `DEFAULT_MESH` (soft blue), `DEFAULT_POINTS` (light blue) and `DEFAULT_LINES` (near white).

### Mesh

Triangles, lit by a light over the viewer's shoulder, with one colour or one per vertex.

```rust
pub struct Mesh {
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
    pub colors: Vec<Rgba>,  // empty: all `color`
    pub indices: Vec<u32>,  // three per triangle
    pub color: Rgba,
}
```

Making one:

| Function | Makes |
|---|---|
| `Mesh::new(positions, indices)` | Triangles from indices (three per triangle), smoothly lit except at edges sharper than 35° |
| `Mesh::from_triangles(positions)` | Every three positions a triangle (a "triangle soup", as STL has); corners at the same place are joined for smooth light |
| `Mesh::flat(&positions, &indices)` | Each triangle lit flat: facets, like a low-poly model |
| `Mesh::with_normals(positions, normals, indices)` | With normals of your own, one per position |
| `Mesh::cuboid([x, y, z])` | A box, centred on the origin |
| `Mesh::cube(size)` | A cube |
| `Mesh::sphere(radius)` | A sphere |
| `Mesh::cylinder(radius, height)` | Along z, centred, closed at both ends |
| `Mesh::cone(radius, height)` | Its base at z = −height/2, its tip at +height/2 |
| `Mesh::frustum(r0, r1, height)` | A cone cut off: radius `r0` at the bottom, `r1` at the top |
| `Mesh::torus(radius, tube)` | A ring in the xy plane: `radius` to the tube's middle, `tube` the tube's radius |
| `Mesh::plane(width, depth)` | A rectangle in the xy plane, facing up |
| `Mesh::surface(min, max, nx, ny, \|x, y\| z)` | The surface z = f(x, y) over a grid of `nx` × `ny` cells from `min` to `max`. Where f returns NaN or infinity, the cell is left out (a hole) |

Changing one (each takes the mesh and gives it back, so they chain):

| Method | Does |
|---|---|
| `.color(c)` | One colour |
| `.vertex_colors(colors)` | A colour for each position (as many as `positions`) |
| `.at([dx, dy, dz])` | Moved |
| `.scaled(s)` | Made `s` times as big, about the origin |
| `.rotated(axis, degrees)` | Turned about an axis through the origin |
| `.bounds() -> Bounds` | A box around it |

```rust
// A red-tipped arrow along +x.
let shaft = Mesh::cylinder(0.05, 1.0).rotated([0.0, 1.0, 0.0], 90.0).at([0.5, 0.0, 0.0]);
let tip = Mesh::cone(0.12, 0.3).rotated([0.0, 1.0, 0.0], 90.0).at([1.15, 0.0, 0.0])
    .color(slint::Color::from_rgb_u8(220, 38, 38));
view.add(shaft);
view.add(tip);
```

`vertex_normals(&positions, &indices)` gives area-weighted normals, one per position, ignoring creases: for `Mesh::with_normals` when you build positions yourself.

### Points

A point cloud: each point a small shaded ball, or a flat dot.

| | |
|---|---|
| `Points::new(positions)` | The points, in the default colour, at a size that suits the cloud |
| `.size(diameter)` | Each point's diameter, in the scene's units (0: one that suits the cloud's spread) |
| `.color(c)` | One colour |
| `.colors(colors)` | A colour per point (`slint::Color`s) |
| `.rgba(colors)` | A colour per point as straight RGBA bytes: what scans and PLY files have |
| `.flat(true)` | Flat dots instead of balls: faster for millions of points |
| `.diameter() -> f32` | The diameter it will be drawn at |

Hundreds of thousands of points stay smooth to turn on a laptop; for millions, use `.flat(true)`.

### Lines

Line segments, `width` points wide on screen whatever the zoom.

| | |
|---|---|
| `Lines::new(positions)` | Segments: positions in pairs |
| `Lines::segments(&[[a, b], …])` | The same, as pairs |
| `Lines::strip(&points)` | One line through all the points: a path, a GPS track |
| `Lines::box_edges(min, max)` | The twelve edges of a box: a bounding box, a build volume |
| `.color(c)`, `.colors(colors)` | One colour, or one per position |
| `.width(points)` | How thick, in points |

### Item

What a view holds: `Item::Mesh(…)`, `Item::Points(…)` or `Item::Lines(…)`. `add` and `set` take any of the three directly. On an `Item`:

| | |
|---|---|
| `item.bounds()` | A box around it |
| `item.positions()` | Its positions |
| `item.count()` | Triangles, points or segments |
| `item.set_color(c)` | One colour for all of it |

`ItemId` names an item in one view; it's `Copy`, so keep it in your app's state.

## Files

`View3D::add_file` covers the common case. For more control (to look at what's in a file first, or to save):

| Function | Does |
|---|---|
| `load_file(path) -> Result<Loaded, LoadError>` | Reads a file by its extension |
| `load_bytes(bytes, ext) -> Result<Loaded, LoadError>` | The same from bytes (`ext`: `stl`, `obj`, `ply`, `xyz`, `txt`, `csv`, `pts`, `asc`, `step`, `stp`) |
| `load::stl(bytes) -> Result<Mesh, _>` | Binary or text STL |
| `load::obj(bytes) -> Result<Loaded, _>` | OBJ: faces (with vertex colours if any) and lines |
| `load::ply(bytes) -> Result<Item, _>` | PLY, text or binary: a mesh if it has faces, else points; colours and normals kept |
| `load::xyz(bytes) -> Result<Points, _>` | A point per line: x y z, then optionally r g b (0–255 or 0–1), separated by spaces, commas, semicolons or tabs; lines that don't start with numbers are skipped |
| `write_stl(&mesh) -> Vec<u8>` | Binary STL, for 3D printing |
| `write_obj(&mesh) -> String` | OBJ text, with vertex colours if the mesh has them |
| `write_ply(&item) -> Vec<u8>` | Binary PLY: a mesh, or points with colours |

`Loaded` has `items: Vec<Item>` and `notes: Vec<String>` (what was skipped, if anything, in words). `LoadError` is a message (`LoadError(String)`) that displays as it is.

```rust
match perox_ui::view3d::load_file(&path) {
    Ok(loaded) => {
        for item in loaded.items {
            view.add(item);
        }
        if !loaded.notes.is_empty() {
            perox_ui::toast::show(&ui, &loaded.notes.join("; "));
        }
    }
    Err(e) => perox_ui::msgbox::error(&ui, "Couldn't open it", &e.to_string()),
}
```

## math

Small helpers for positions, in `perox_ui::view3d::math` (`V3` and `Bounds` are also at `perox_ui::view3d`):

| | |
|---|---|
| `V3` | `[f32; 3]`: a position or a direction |
| `M4` | `[f32; 16]`: a 4×4 matrix, column by column |
| `add(a, b)`, `sub(a, b)`, `scale(a, s)` | Vector sums and scaling |
| `dot(a, b)`, `cross(a, b)` | Dot and cross products |
| `length(a)`, `normalize(a)` | Length, and a vector of length 1 the same way |
| `identity()`, `mul(&a, &b)` | Matrices |
| `transform(&m, p) -> [f32; 4]` | `m` × (p, 1) |
| `rotate(&m, d)` | The rotation part of `m` applied to a direction |
| `look_at(eye, target, up)`, `perspective(fovy, aspect, near, far)` | Camera matrices (`fovy` in radians) |

`Bounds { min, max }` is a box around points; empty when min > max:

| | |
|---|---|
| `Bounds::EMPTY`, `Bounds::default()` | An empty box |
| `Bounds::of(&points)` | The box around some points |
| `b.add(p)` | Grows it to hold `p` |
| `b.union(&other)` | The box around both |
| `b.is_empty()` | Nothing in it |
| `b.center()` | Its middle |
| `b.radius()` | Half its diagonal (at least a little, never 0) |

## On each platform

| | |
|---|---|
| macOS, Windows, Linux | OpenGL (2.1 or later) through the window; drawn on the CPU when OpenGL doesn't start |
| Android | OpenGL ES 3.0 on the device's GPU (not yet tried on many devices: `stats().renderer` says which is drawing). Touch: one finger turns, two pinch and slide |

## See also

- [3D viewer walkthrough](../walkthroughs/viewer.md): an app with a 3D View from a blank form.
- The **Point Cloud Studio** sample (`examples/point-cloud`): scans to meshes, export for 3D printing.
- The **Track Explorer** sample (`examples/track-explorer`): terrain from elevation data, a GPS track laid on it.
