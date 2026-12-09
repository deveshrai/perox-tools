# Building Track Explorer with PeroxIDE

How this sample was made: by an AI agent (Claude Code) driving PeroxIDE over its MCP server with the designer's own commands. The brief: a production-ready explorer for GPS activities, GPX and FIT, with a map, 3D terrain, the elevation profile and heart-rate zones, modern and responsive, with every form made in the designer.

The UI is described in [`tests/sample-builder/gps_parts.py`](../../tests/sample-builder/gps_parts.py) and [`gps_main.py`](../../tests/sample-builder/gps_main.py), which only call designer commands (through [`builder.py`](../../tests/sample-builder/builder.py)). Against a fresh PeroxIDE they rebuild `ui/` in about 20 seconds: 7 parts, and 111 elements in the window.

## A map from a Canvas

The designer's **Canvas** gives the window `map_image`, `map_width`, `map_height` and a `map_resized()` callback. Rust draws the tiles and the track into it with tiny-skia. Over the Canvas, a `TouchArea` passes on the pointer and the wheel:

```
designer.set_handler { widget: "map_touch", event: "pointer-event(event)", code: "if event.kind == PointerEventKind.down { root.map-pointer(0, self.mouse-x / 1px, self.mouse-y / 1px); } …" }
designer.set_handler { widget: "map_touch", event: "scroll-event(event)", code: "root.map-wheel(event.delta-y / 1px, self.mouse-x / 1px, self.mouse-y / 1px); return accept;" }
```

The designer's palette had no `scroll-event` for a TouchArea; it does now. Like a FocusScope's key events, it answers `accept` or `reject`, so it takes code, not a Rust method directly.

Tiles arrive on worker threads. A 100 ms `Timer` collects them and redraws the map when something has changed, so a drag redraws at most ten times a second.

## 3D with View3D

The **3D View** gives `ui.scene_view()`. The ground is `Mesh::surface` over a 160 by 160 grid, its heights from Terrarium tiles (red × 256 + green + blue / 256 − 32768 metres), coloured by height from green to rock to snow. The track is a `Lines` strip a few metres above the ground. Until the tiles arrive, or with tiles off, the ground is interpolated from the track's own heights, so there's always a landscape.

## FIT without a library

A FIT file is a list of definitions and data messages. A definition says, for a local message number, which fields follow and how big they are. The decoder keeps the 16 definitions and reads `record` (position in semicircles, altitude, heart rate, cadence, power) and `session` (the sport). It handles compressed timestamps and skips developer fields. The encoder in the same file writes the sample ride, and the test checks the CRC.

## Found on the way

- serde 1.0.229 was yanked while this was being built. A project with a lock file (the workspace, and every app PeroxIDE makes, which gets the lock file and crates it ships with) is unaffected, but a scratch project that pinned `=1.0.229` and had no lock file couldn't resolve. The workspace moved to 1.0.230 anyway.
- serde_json reads floats exactly only with its `float_roundtrip` feature, so the library's test compares what matters rather than every bit.
- A hike's points can be more than 10 s apart, wider than half the speed window, so smoothing has to include at least the neighbouring points, or the speed reads 0.
- OpenStreetMap's tiles at the window's zoom look soft on a Retina screen; tiles one zoom deeper, drawn at half size, are sharp.
