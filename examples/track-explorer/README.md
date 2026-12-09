# Track Explorer

A PeroxIDE showcase sample: your runs, rides, hikes and walks from GPX and FIT files, on a map and in 3D. It's responsive: a sidebar, the map and the numbers side by side on a desktop; tabs, the map and the numbers under it on a phone.

![A hike on the map](docs/map.png)

- **Import** GPX files (from phones, Strava, Komoot, Garmin Connect) and FIT files (straight off a Garmin, Wahoo or Coros device). A GPX file with several tracks gives several activities; one you already have is skipped.
- **The list**: every activity, newest first, with its distance, time and climb, and the last 30 days added up.
- **The map**: OpenStreetMap, with the track coloured by speed, heart rate or height (or plain). Drag to move, scroll or double-click to zoom, and one button fits the track again. On a sharp screen the tiles come one zoom deeper, so the map stays crisp.
- **The elevation profile**, linked to the map: move along it and the point shows on the map, with its distance, height, time and heart rate.
- **The numbers**: distance, moving and elapsed time, pace (or speed on a bike), climb (counted past a 3 m threshold, so GPS jitter isn't climbing), highest point, heart rate, power and top speed. Splits per kilometre or mile. Time in each of five heart-rate zones, from your maximum.
- **3D**: the ground around the track, from elevation tiles, with the track on it. Drag to turn, scroll to zoom, *Fly around*, and heights can be exaggerated up to three times. Offline, the ground is estimated from the track's own heights.
- **Works offline**: map and elevation tiles are kept on the device once fetched. They can be turned off in Settings, and the map is then a grid.
- **Export** an activity as GPX. **Delete** asks twice.
- **Kilometres or miles**, and your maximum heart rate, in Settings.
- **Samples**: on first start, four activities in real places, a hike above Lauterbrunnen, a run along the Thames, a ride near Girona (a FIT file) and a walk in Lisbon.

| | |
|---|---|
| ![Activities](docs/activities.png) | ![A ride](docs/ride.png) |
| ![The hike in 3D](docs/terrain.png) | ![The ride in 3D](docs/terrain-ride.png) |

On a phone:

| | | |
|---|---|---|
| ![Activities](docs/phone-activities.png) | ![Map](docs/phone-map.png) | ![3D](docs/phone-3d.png) |

## Run it

```
cargo run -p track-explorer
```

Or open the folder in PeroxIDE and press Run. Options for screenshots and tests:
- `--page activities|map|3d|settings` opens on a page.
- `--open 2` opens the second activity in the list.
- `--cursor 0.4` puts the profile's cursor 40 % of the way along.
- `--size 390x844` sets the window's size.
- `--offline 1` fetches no tiles this time.

## Tiles

Maps © [OpenStreetMap](https://www.openstreetmap.org/copyright) contributors, from tile.openstreetmap.org, which asks apps to keep their use light: tiles are fetched on two connections at most, kept on disk and never fetched in bulk. Elevation: [Terrain Tiles](https://registry.opendata.aws/terrain-tiles/) (Terrarium encoding) from the AWS Open Data Registry. An app of your own that will have many users should use a tile provider of its own.

## What it doesn't do

- TCX and KML files aren't read.
- Laps, from the watch, aren't shown: splits are worked out from the track.
- No live recording: it explores activities recorded elsewhere.

## Files

- `src/track.rs`: points, distances, statistics, splits, zones, speeds.
- `src/gpx.rs`: reading and writing GPX, with heart rate, cadence and power.
- `src/fit.rs`: a small FIT decoder (and an encoder, for the samples and tests).
- `src/tiles.rs`: Web Mercator, and fetching and keeping tiles.
- `src/draw.rs`: the map and the profile, drawn with tiny-skia.
- `src/terrain.rs`: the 3D ground and the track on it.
- `src/library.rs`: the activities, their summaries and imports.
- `src/sample.rs`: the sample activities.
- `src/main.rs`: the window's handlers.
- `ui/`: the window and its parts, made in the form designer.

Data is kept in the system's app data folder, under `Track Explorer`.
