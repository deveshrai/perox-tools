# Point Cloud Studio

A PeroxIDE showcase sample: turn a 3D scan's points into a mesh you can 3D print.

![A scanned vase, meshed](docs/vase-mesh.png)

## What it does

- **Opens** PLY (text and binary, with colours), XYZ / TXT / CSV / PTS, PCD (text and
  binary), LAS (uncompressed, with colours) and OBJ points. Or makes a sample scan: a
  glazed vase, LiDAR terrain with trees, a torus knot, a pebble, each with a scanner's
  noise and stray points.
- **Shows** the points as balls whose size you set (in multiples of the cloud's typical
  spacing), coloured by their own colours, height, normal or one colour; the mesh in the
  scan's colours; or both. In a 3D View, drawn by the GPU: drag to turn, right-drag to
  slide, scroll or pinch to zoom, double-click (or Fit) to see it all; Top, Front, Side.
- **Cleans**: thins to one point per cube of a set size; drops stray points (those whose
  neighbours are further than the cloud's usual by more than so many deviations). Undo
  puts the loaded points back.
- **Meshes**:
  - *Closed surface*: normals from each point's neighbours (PCA), turned to agree along
    a spanning tree; a signed distance to the points' tangent planes on a grid near the
    points; its zero surface by surface nets; specks dropped, pinches and small holes
    mended, so it comes out watertight.
  - *Terrain*: the median height over each cell of a grid (stray points don't pull it
    about), small holes filled.
  - Then Taubin smoothing (smooths without shrinking), and the scan's colours on the mesh.
- **Measures**: points, size, spacing; triangles, vertices, watertight or not, surface
  area and volume.
- **Saves** the mesh as STL, OBJ or PLY (with colours), or the cleaned points as PLY.

Heavy work runs on other threads with progress showing; the window stays responsive.

| Points | Terrain | Normals |
|---|---|---|
| ![](docs/vase-points.png) | ![](docs/terrain.png) | ![](docs/normals.png) |

![A torus knot](docs/knot.png)

## Running it

```
cargo run -p point-cloud
cargo run -p point-cloud -- --sample 1 --mesh          # the terrain, meshed
cargo run -p point-cloud -- --file scan.ply --color 2  # a file, coloured by normal
```

Or open the folder in PeroxIDE and press Run; on Android, build it in PeroxIDE there.

The code: `src/process.rs` (cleaning, normals, surfaces, terrain, smoothing, mending),
`src/kdtree.rs` (nearest neighbours), `src/io.rs` (PCD and LAS; the rest is
`perox_ui::view3d`'s), `src/samples.rs`, `src/main.rs` (the window's handlers).
[BUILDING.md](BUILDING.md) tells how it was made.
