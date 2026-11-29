# Building Pop Stencil with PeroxIDE

How this sample was made: by an AI agent (Claude Code) driving PeroxIDE over its MCP
server, using only the IDE's own commands: 348 calls, from `project.new` to `build.fmt`
(a few of them repeated after restarting the IDE with a fix). The brief: "an SVG pop-art
stencil generator; a small model, downloaded on demand or included, finds the subject
person or object in a picture; it's made pop art, and finally a stencil in SVG". Four
gaps turned up in PeroxIDE; each is below with its fix.

## 0. First, does the idea work?

Before any window, a throwaway program tried the pieces on the four test pictures (a
father with a newborn, a ballerina, a burger, the Taj Mahal):

- **The model**: U²-Net-p (4.6 MB, Apache-2.0) in pure Rust with tract, so nothing native
  to install. About half a second a picture, optimized. Clean subjects for the father,
  the ballerina and the burger; the Taj Mahal only half there (the model isn't sure a
  building is "the subject").
- **Pop art and tracing**: tones by equal shares of the subject's pixels, traced with
  visioncortex (the core of vtracer) into nested layers: 30–90 ms a picture.

## 1. The parts

Each a **New Component**, its properties and events declared, its elements dropped in:
**Segmented** (views, tones, layout), **PaletteChip** (a palette's background with its
tones in a strip, `for c in root.tones`), **PopButton** (a gradient pill), **LayerCard** (a
stencil sheet and its caption).

![PaletteChip and PopButton](docs/part-palette-chip.png)

## 2. The window

Two structs in the Source view (`PaletteData`, `LayerData`), the shared properties, and
the actions the buttons run:
```
designer.set_action { name: "open_clicked" }    // … export_svg, export_stencils, settings_changed, auto_sensitivity
designer.add_widget { parent: "side", kind: "PopButton", id: "open_button", props: { text: "\"Open a picture…\"" } }
designer.use_action { widget: "open_button", action: "open_clicked" }
```

> **Gap 1: only built-in buttons could run an action.** `use_action` on the PopButton
> said "no such element": it knew Button and MenuItem only. **Fix:** a project component
> runs an action through its own parameterless callback (`clicked` here), in the
> inspector's Action picker and over MCP.

The palettes are two rows of chips (`for row[r] in root.palettes` → `for p[i] in row`),
picked by `r * 3 + i`. The stage holds the picture (`Image`, `image-fit: contain`), the
stencil cards (`for l in root.layers`), an empty state, and a veil with a progress bar
while working (its width animated).

The first screenshot showed Fluent's blue on the slider and switch, against the app's
pink. Setting the accent in an `init` handler
(`Palette.accent-background = #ff3d8b;`) didn't compile:

> **Gap 2: handler code using `Palette` wasn't given its import.** `set_property`
> imports `Palette` when a value uses it; `set_handler` didn't. **Fix:** it does now.

With the import it still can't work: Slint 1.19's Fluent style takes its accent from the
system, and an app can't set it. So the app has its own **PopSlider** (track, gradient
fill, knob, a TouchArea that sets the value from the pointer) and **PopToggle** (a pill
whose dot slides, animated), both made in the designer, and the std ones were swapped
out.

![The window in the designer](docs/designed-form.png)

## 3. The code

```
file.write { path: "src/model.rs", … }   // download, check, cache, run; automatic sensitivity
file.write { path: "src/pop.rs",   … }   // crop, tones, bands, specks; palettes
file.write { path: "src/svg.rs",   … }   // tracing, the SVG, the grid, the stencil sheets
file.write { path: "src/main.rs",  … }   // the handlers
build.test {}
```

The model and the tracing take long enough that the window must not wait for them.

> **Gap 3: nothing for slow work.** Every app so far did its work on the UI thread or
> spawned a thread by hand. **Fix:** `perox_ui::background::run(ui, work, progress, done)`:
> the work on another thread, `progress` and `done` back on the UI thread with the window.
> Opening a picture reports each step (downloading the model, loading it, finding the
> subject); a settings change is numbered, and a late result for an older one is dropped.

> **Gap 4: no way to show a picture computed in Rust.** **Fix:**
> `perox_ui::canvas::rgba(width, height, pixels)` turns RGBA pixels into a Slint image.
> (The pop art and the stencils are shown as their SVG, through Slint's own
> `Image::load_from_svg_data`: what you see is what you export.)

Three compile errors on the first build (tract's runnable model type had changed shape),
then a failing test that was right: with two cleanly separated groups, Otsu's threshold
came out at the gap's lower edge, which let the background in. It takes the middle of
the gap now.

## 4. Looking at it running

`build.snapshot` ran the app on the four pictures (`--view`, `--palette`, `--grid`,
`--whole` start-up options). The first run downloaded the model for real (4.6 MB, checked,
cached in `~/Library/Caches/pop-stencil`).

- The father, the ballerina and the burger came out well.
- The Taj Mahal: the model found the dome and two minarets only. The app now says so
  ("the subject isn't clear in this picture: try turning off Cut out the subject") when the
  subject is small and in pieces. With the whole picture, the bright sky and the white
  marble merged into one tone. The tones now come from each pixel against its
  surroundings (local contrast), and the building stands out; the other pictures gained
  detail.
- "1 shapes" became "1 shape".

Changing the palette or the grid only recolours (no new tracing); tones, sensitivity and
detail trace again on the other thread, in under 100 ms. Clicking and dragging weren't
driven by automation.

## 5. Finish

```
build.clippy {}    // one warning: a method only the tests use
build.fmt {}
```
Moved into the repository as `examples/pop-stencil`, with the model runtime and the
app's pixel loops optimized even in debug builds (in the workspace's `Cargo.toml`).

## Tools added for this

| Gap | Now |
|---|---|
| Only built-in buttons ran actions | Project components too, through their own parameterless callback |
| `Palette` in handler code wasn't imported | Imported, as in values |
| Nothing for slow work | `perox_ui::background::run` |
| No way to show a computed picture | `perox_ui::canvas::rgba` |
