# Building Nozzle Designer with PeroxIDE

How this sample was made: by an AI agent (Claude Code) driving PeroxIDE over MCP, with the
IDE's own commands. The brief: chamber pressure input, thrust calculation, expansion ratio
controls, a 2D profile, a 3D preview, STL and STEP export; with the stretch goals of flow
visualisation, material estimates and multi-nozzle clusters. Every form was made in the
designer.

It came fifth, after [AI Assistant](../ai-assistant/BUILDING.md), and used the tools added
for the samples before it: the icon library, `designer.declare_struct`, `add_widget
{ header }` for `for` and `if`, and two-way bindings.

![The window in the designer](docs/designed-form.png)

## 1. The parts

`form.new { kind: "component" }` for each, then the designer's commands:

- **Section**: a titled card with `@children`.
- **NumberField**: a label, a LineEdit, its unit and a Slider under them. `value` is
  `in-out`, so the window binds it both ways (`value: <=> root.pc`); typing or dragging
  calls `changed(value)`.
- **Segments**: a segmented control over a `[string]` model; `current` is two-way.
- **Readout**: one result row, from the struct `Reading { label, value, unit, warn }`
  (`designer.declare_struct`); a warning shows in amber.
- **ViewTabs**: Profile, 3D and Flow, with an underline under the current one.

## 2. The window

Three columns: the inputs (a ScrollView of Sections), the stage with its tabs and the
export buttons, and the results (three Sections, each a `for r in root.perf` of
Readouts, and a warning box `if root.warning != ""`).

The stage holds three pages, each `if root.view == N`:

- **Profile**: a grid of 1px Rectangles and four `Path`s (the filled bore, the axis,
  the upper and lower wall) whose `commands` the code writes, in a 1000 × 400 viewbox;
  a line and a label mark the throat at `root.throat_x`.
- **3D**: a Canvas (an Image the code draws into) with a TouchArea over it, which reports
  drags: `orbit_start()` on press, `orbit(dx, dy)` as the pointer moves.
- **Flow**: a Canvas for the Mach map and a panel of three `Path`s for the curves.

```
designer.add_widget { parent: "stage", kind: "Rectangle", id: "view3d_box", header: "if root.view == 1", … }
designer.add_widget { parent: "view3d_box", kind: "Canvas", id: "model3d", … }
designer.set_handler { widget: "orbit_ta", event: "moved",
                       code: "root.orbit((self.mouse-x - self.pressed-x) / 1px, (self.mouse-y - self.pressed-y) / 1px);" }
```

## 3. The code

`src/nozzle.rs` solves the flow: the area–Mach relation by bisection (sub- and
supersonic), CF, c*, the exit state, the best expansion for the standard atmosphere's
pressure, and the contour, chamber to exit. `src/mesh.rs` turns the contour about the
axis into a closed solid with the wall's thickness, places a cluster, and writes STL and
STEP. `src/render.rs` is a small rasteriser (perspective, a depth buffer, per-face
light) and the Mach colour map. Each `callback` the window declares is a method of
`MainWindowHandlers` in `src/main.rs`.

Tests check the gas dynamics against values worked by hand, the sea-level optimum, the
sizing by thrust and by throat, the vacuum cap, cone against bell, and that the solid is
closed (every edge shared by two triangles). The `--export` flag was used to check a
three-engine cluster's files: the STL watertight (107,136 triangles), the STEP's 250,005
entities with no dangling references.

## 4. What PeroxIDE gained, and what was fixed

- **A Canvas on a page.** A Canvas inside a `for` or `if` couldn't be added: its wiring
  aliased the window's size properties to the canvas's, which the window can't reach
  there. Inside a `for` or `if`, the canvas now reports its size as it changes.

Found in the app while testing, and fixed:

- The flow page's curves were squeezed to nothing: the canvas, whose picture has a size
  of its own, took all the height. The curves' panel now has a fixed height.
- An upper stage at sea level showed a negative thrust and Isp (true of the ideal sum,
  meaningless in practice: the flow separates). It now says "separates", in amber.
- A test's expected Mach number for ε 10 was read off a chart for another γ; the test now
  uses values worked by hand and checks the round trip.
