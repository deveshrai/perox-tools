# Weather

A PeroxIDE showcase sample: the weather for your places, in a dark design whose sky
follows the weather. The same source runs on Windows, macOS, Linux and Android tablets.

![Overview](docs/overview.png)

- **Saved places**: search any city (Open-Meteo's geocoding), keep as many as you like,
  each with its temperature, sky and local time. Remove one with its ×.
- **Overview**: the temperature, sky, feels-like and the day's range; a sentence about
  what's coming; the next 24 hours as a line and a strip; the week, each day's range drawn
  on the week's scale with now marked; humidity and dew point, wind and gusts, pressure
  and its trend, UV with sunrise and sunset, visibility, and air quality.
- **Alerts**: official watches and warnings from NOAA's National Weather Service for US
  places, and everywhere, warnings worked out from the forecast: thunderstorms, heat,
  frost, damaging wind, heavy rain or snow, very high UV.
- **Radar**: the last two hours of precipitation (RainViewer) over a darkened
  OpenStreetMap map, animated, with a slider to scrub and zoom in and out.
- **Airports**: METARs from aviationweather.gov, decoded: flight category (VFR, MVFR, IFR,
  LIFR), wind and gusts, visibility, ceiling, temperature and dew point, altimeter, with
  the raw report and the TAF.
- **History**: today's high and low against the same date in each of the last 20 years,
  the records, and the last 30 days against the usual for each date (Open-Meteo's
  archive).
- **Settings**: °C or °F; km/h, mph, m/s or knots; hPa or inHg; background refresh every
  10, 15, 30 or 60 minutes; official alerts on or off.
- **Works offline**: each place's last forecast is kept, so the app opens with it and says
  how old it is.

No service needs a key. Network calls run on threads; the window stays responsive and
a slow answer never replaces a newer one.

| | |
|---|---|
| ![Radar](docs/radar.png) | ![Airports](docs/airports.png) |
| ![History](docs/history.png) | ![In the designer](docs/designed-form.png) |

## Run it

```sh
cargo run -p weather-dashboard                    # from the PeroxIDE repository
cargo run -p weather-dashboard -- --page radar    # open on a page
cargo test -p weather-dashboard                   # offline: saved answers in tests/fixtures
```

Or open it in PeroxIDE (*File › Open Sample…*, also on Android) and press Run.

## How it's made

Every window and part was made in PeroxIDE's form designer, driven over MCP by an AI agent
(Claude Code). [BUILDING.md](BUILDING.md) is the record.

- `ui/main_window.slint`: the sidebar and five pages; `ui/parts/`: WeatherIcon (twelve
  kinds of weather as Lucide icons and colours), Panel, CityRow, HourCell, DayRow, Tile,
  AlertRow, MetarCard, Tabs, YearBar.
- `src/api.rs`: the services; `src/wx.rs`: weather codes, units, the summary and the
  warnings; `src/radar.rs`: map tiles and radar frames into pictures; `src/prefs.rs`:
  saved places, settings and the cache; `src/main.rs`: the window's handlers and the
  background work.

Data: Open-Meteo (CC BY 4.0), RainViewer, © OpenStreetMap contributors, aviationweather.gov
and NOAA's National Weather Service.
