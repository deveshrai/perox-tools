# Building the IoT Dashboard with PeroxIDE

How this sample was made: by an AI agent (Claude Code) driving PeroxIDE over its MCP server with the designer's own commands. The brief: a production-ready dashboard for an MQTT broker that is modern and responsive, with every form made in the designer.

The UI is described in [`tests/sample-builder/mqtt_parts.py`](../../tests/sample-builder/mqtt_parts.py) and [`mqtt_main.py`](../../tests/sample-builder/mqtt_main.py), which only call designer commands (through [`builder.py`](../../tests/sample-builder/builder.py)). Against a fresh PeroxIDE they rebuild `ui/` in about 35 seconds: 6 parts, and 186 elements in the window.

## Lines and arcs with Path

The sparklines and gauges are Slint `Path` elements whose `commands` the Rust code writes. A sparkline is `M 0 23 L 1.7 21.4 …` in a 100 by 25 box. A gauge is an SVG arc from the left end, `M 10 50 A 40 40 0 0 1 x y`, in a 100 by 55 box, over a grey arc for the whole range. Unlike a canvas, they stay sharp at any size and need no redrawing when the window changes size.

A `Path` keeps its viewbox's shape. A 100 by 25 box drawn 44 px high in a 290 px wide tile came out narrow and centred. The fix is to size the element with the box's aspect: `height: self.width / 4`.

A sparkline's height covers at least 8% of the tile's range. Otherwise a steady freezer at −18.5 ± 0.1 °C would fill the tile with noise.

## The tile part

One part draws all five kinds, each an `if` on `tile.kind`. The switch is a track and a knob. The slider shows its drag locally and reports once, on release, so a drag sends one command, not hundreds.

```
designer.add_widget { parent: "#", kind: "Path", props: { commands: "root.tile.spark", viewbox-width: "100", viewbox-height: "25", height: "self.width / 4" } }
designer.set_handler { widget: "…", event: "pointer-event(event)", code: "if event.kind == PointerEventKind.up && root.dragging { root.set(root.tile.id, root.drag-level); }" }
```

## The connection

rumqttc's blocking client runs on a thread and sends what arrives through a channel. A 500 ms `Timer` in the window drains it. The connection was tried against a public broker:
- `test.mosquitto.org`: plain on 1883, and TLS on 8886.
- TLS with a CA file of its own, trusting only Let's Encrypt's root on 8886.

Port 8883 there fails, and should: its certificate is X.509 version 1, which rustls refuses. The app says so in words. Android builds; TLS on a phone hasn't been tried.

## Found on the way

- An enum property set over MCP takes its full name: `InputType.password`, not `password`.
- In a `HorizontalLayout`, three LineEdits need more width than a 420 px side panel gives them (each has a minimum width), so the sheet puts Unit on a row of its own.
- On a phone, the explorer shows the list or the picked topic, not both. A column whose width is `compact ? 0px : 360px` hid the topic entirely; `min-width` and `max-width` with a stretch do it right.
