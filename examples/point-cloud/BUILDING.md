# Building Point Cloud Studio with PeroxIDE

How this sample was made: by an AI agent (Claude Code) driving PeroxIDE over MCP, with the
IDE's own commands. The brief: a point cloud file to a 3D model, the model either STL
triangles or the points themselves with an adjustable diameter. Every form was made in the
designer. It's the first sample built on the **3D View** (`perox_ui::view3d`), which was
made for it (and moved into the Nozzle Designer and Graphing Calculator).

![The window in the designer](docs/designed-form.png)

## 1. The parts

The same parts as the Nozzle Designer, made by the same designer script with a teal
accent: **Section** (a titled card with `@children`), **NumberField** (label, value, slider,
unit; `value` two-way), **Segments** (a segmented control), **Readout** (a row of the
`Reading` struct).

## 2. The window

Three columns. Left: Source (Open, the samples in a ComboBox), Clean, Mesh and Export, each
a Section. Middle: the title and the Points / Mesh / Both switch; the stage, which is a
**3D View** named `scene`, with Fit / Top / Front / Side / 3D buttons over it and a progress
card `if root.busy`; the point size and colouring under it. Right: the cloud's and the
mesh's readouts, a warning box, and how to get about.

```
designer.add_widget { parent: "stage", kind: "View3D", id: "scene",
                      props: { width: "parent.width", height: "parent.height" } }
```

In code, `ui.scene_view()` is the view: the points go in as `Points` (a diameter, a
colour each), the mesh as a `Mesh`; `set_visible` switches between them, `look_from` and
`fit` work the buttons. The view turns, slides and zooms by itself.

## 3. The code

- `kdtree.rs`: a k-d tree for nearest neighbours, and `par_map` (work on every core).
- `process.rs`: thinning, stray points, normals (PCA with a Jacobi eigen-solver, turned
  consistently along Prim's tree over the neighbour graph), the closed surface (signed
  distance near the points, averaged once, surface nets), mending (specks dropped,
  triangles on over-shared edges taken out, holes up to 200 edges closed, figure-of-eight
  ones split first), terrain (median heights), Taubin smoothing, watertightness, area and
  volume.
- `io.rs`: PCD and LAS readers; PLY, XYZ and OBJ come from `perox_ui::view3d`, which also
  writes STL, OBJ and PLY.
- `main.rs`: each job runs with `perox_ui::background::run`, which reports progress to
  the window; the result lands in a slot and the window's `job_done()` callback picks it
  up on the UI thread.

Tests: the k-d tree against brute force; PCD (text and binary) and LAS (format 2); a
sphere of points becomes a watertight mesh with the right area and volume; thinning,
stray points and a flat terrain.

## 4. What PeroxIDE gained, and what was fixed

- **The 3D View** palette item and `perox_ui::view3d`: GPU drawing with a software
  fallback, navigation, primitives, points and lines, and STL / OBJ / PLY / XYZ / STEP
  reading.
- **Removing a Canvas or 3D View** left the window's properties bound to it, so the form
  broke and the designer refused: removing one now takes its wiring too.
- **`Progress::silent()`** in `perox_ui::background`, for running a job's work directly
  (in tests).

Found in the app while testing, and fixed:

- Surfaces weren't watertight: a thin band of distances left gaps, and noise made
  doubled sheets. Fixed with a wider band, more neighbours, one pass of averaging, and
  mending; the vase, knot and pebble now come out closed.
- Hole filling went round figure-of-eight holes and overlapped itself; and it followed a
  set's order, so the result changed from run to run.
- Terrain edges had spikes from stray points: medians, and cells with too few points
  left empty.
- PCD colours written as integers were read as floats.
- Starting coloured by normal showed one colour: normals are now worked out after
  loading, too.
- The view buttons sat on the left (a layout fills its parent's width unless given one),
  and "× spacing" didn't fit beside the numbers: it's in the labels now.
