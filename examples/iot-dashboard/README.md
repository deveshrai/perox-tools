# IoT Dashboard

A PeroxIDE showcase sample: a dashboard for the sensors and switches behind an MQTT broker, such as Mosquitto, EMQX, HiveMQ or Home Assistant's. It's responsive: tiles in a grid on a desktop, one under another on a phone.

![The dashboard](docs/dashboard.png)

- **Tiles** for a topic:
  - a value with its recent history;
  - a gauge from low to high;
  - a switch and a slider that send commands, to the same topic or to a command topic such as `…/set`;
  - text.

  A tile can take one field from a JSON message (`temperature`, `sensor.temp`, `values.0`). Edit changes, colours or removes tiles.
- **Alerts**: give a tile limits (above, below). When a reading goes past one it shows on the tile and in Alerts, and the system shows a notification. The alert clears when the reading comes back inside the limit.
- **Explorer**: every topic the broker sends, live, with message counts and how long ago each arrived. Pick one to see its last message, pretty-printed when it's JSON. *Make a tile from it* guesses the right kind of tile. You can also publish to any topic, retained or not.
- **Any broker**: host and port (`mqtts://host` works too), TLS, user name and password, client id, and the topics to follow (`home/#`, `sensors/+/state`). For a self-hosted broker with its own certificate authority, choose the CA file. The connection comes back by itself after a dropped link, waiting longer between tries, and errors are explained in words ("the broker refused the user name or password").
- **Demo home**: a simulated house sends temperatures, humidity, power, solar, a freezer that now and then warms up, and a door. It obeys its porch light and dimmer, so everything can be tried without a broker.
- **Save the dashboard to a file** to share it or keep a copy, and open one.

| | |
|---|---|
| ![Explorer](docs/explorer.png) | ![A tile's settings](docs/sheet.png) |
| ![Alerts](docs/alerts.png) | ![Settings](docs/settings.png) |

On a phone:

| | | |
|---|---|---|
| ![Dashboard](docs/phone-dash.png) | ![A topic](docs/phone-topic.png) | ![A tile](docs/phone-sheet.png) |

## Run it

```sh
cargo run -p iot-dashboard                         # from the PeroxIDE repository
cargo run -p iot-dashboard -- --page explorer      # open on a page: dashboard, explorer, alerts, settings
cargo run -p iot-dashboard -- --warm 240           # run the demo home 4 minutes ahead first
cargo test -p iot-dashboard
```

Or open it in PeroxIDE (*File › Open Sample…*) and press Run. It starts with the demo home. To use a real broker, go to Settings: `test.mosquitto.org` is a public one to try, on port 1883, or 8886 with TLS.

## How it's made

Every window and part was made in PeroxIDE's form designer, driven over MCP by an AI agent (Claude Code). Nothing in `ui/` was typed by hand. [BUILDING.md](BUILDING.md) is the record.

- `ui/main_window.slint`: the navigation (AdaptiveNav), four pages, the tile sheet, the toast.
- `ui/parts/`: Tile (all five kinds: value, gauge, switch, slider, text), TopicRow, AlertRow, Chip, ActionButton, AdaptiveNav.
- `src/dash.rs`: tiles, reading fields out of JSON, history, sparklines and gauge arcs, limits, topic filters (tested).
- `src/link.rs`: the broker connection, on a thread, over rumqttc (tested).
- `src/demo.rs`: the demo home (tested).
- `src/main.rs`: the window's handlers.
