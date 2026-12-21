# Nozzle Designer

A PeroxIDE showcase sample: design a rocket engine's nozzle from its propellant, chamber
pressure, size and expansion, see it in 2D, in 3D and as a flow, and export it for CAD or
a 3D printer.

![The profile](docs/profile.png)

## What it does

- **Propellants**: LOX / RP-1, LOX / LH2, LOX / methane, N2O / HTPB and 90% H2O2, each
  with its gas's γ, chamber temperature and molecular mass.
- **Chamber**: pressure, contraction ratio and characteristic length L* (which sets the
  chamber's volume).
- **Size**: by the thrust wanted at the design altitude, or by the throat's diameter.
- **Expansion**: the best ratio for a design altitude (the exit pressure matches the
  standard atmosphere's there), or a ratio of your own.
- **Contour**: a Rao 80% bell (throat and exit angles from Rao's charts) or a 15° cone,
  with the usual throat arcs (1.5 Rt before, 0.382 Rt after).
- **Performance**: thrust and Isp at the design altitude, at sea level and in vacuum;
  CF, c*, propellant flow, exhaust velocity, exit Mach, pressure and temperature. A
  nozzle whose flow would separate at sea level says so instead of quoting a number.
- **Structure**: six materials; the wall's thickness from the hoop stress with a safety
  factor, and the nozzle's mass.
- **Clusters**: up to nine engines, in a ring or a ring around a centre one, with the
  gap between them; the cluster's thrust, flow and size.
- **Views**: the profile to scale; the nozzle (or cluster) in a 3D View, drawn by the
  GPU (drag to turn, right-drag to slide, scroll or pinch to zoom, double-click to frame);
  the flow, coloured by Mach number, with Mach, p/pc and T/Tc along the nozzle.
- **Export**: STL (binary, watertight), STEP (AP214 faceted B-rep, in millimetres) and the
  contour with its flow as CSV. Clusters export as one model.

| 3D | Flow | Cluster |
|---|---|---|
| ![](docs/model-3d.png) | ![](docs/flow.png) | ![](docs/cluster.png) |

![An upper stage, designed for 25 km](docs/upper-stage.png)

## The physics

Ideal-rocket theory: isentropic, one-dimensional flow of a calorically perfect gas
frozen at the chamber's composition. Good for sizing and comparing designs; real engines
come in a few percent lower (losses from divergence, boundary layers and combustion), and
the propellant data are typical values, not a chemical-equilibrium solution.

## Running it

```
cargo run -p nozzle-designer
cargo run -p nozzle-designer -- --view 1 --cluster 5 --altitude 25
cargo run -p nozzle-designer -- --export some/folder     # writes the STL, STEP and CSV, then quits
```

Or open the folder in PeroxIDE and press Run. On Android, open the same folder in
PeroxIDE there and build it, or package it as an APK.

The code: `src/nozzle.rs` (the flow and the contour), `src/mesh.rs` (the solid, STL and
STEP), `src/render.rs` (the flow map), `src/main.rs` (the window's handlers). [BUILDING.md](BUILDING.md) tells how it was made.
