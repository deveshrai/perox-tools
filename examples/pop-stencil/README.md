# Pop Stencil

A PeroxIDE sample: give it a picture and it finds the subject (a person, a pet, a
building, a burger), turns it into pop art, and traces it into an SVG and a set of
stencils you can cut and spray.

![Pop Stencil: a photo as pop art, in the Electric palette](docs/app-father.png)

- **Finds the subject** with U²-Net-p, a small salient-object model (4.6 MB), run in pure
  Rust (tract). It isn't in the app: it's downloaded the first time it's needed, checked
  against its SHA-256 and kept in your cache folder. Offline, the whole picture is used.
  The sensitivity can be set by hand or automatically (Otsu's method on the model's
  output); or turn the cut-out off.
- **Pop art**: the subject's tones cut into 2 to 5 bands, each band an equal share of its
  pixels, measured against their surroundings so a white building stands out from a
  bright sky. Six palettes (Marilyn, Electric, Mint, Comic, Sunset, Noir), and a 2 × 2
  grid in four of them.
- **SVG**: the tones traced into smooth curves. The layers nest the way a stencil is
  sprayed: the whole subject first in the lightest colour, then each darker part, so
  traced edges never leave gaps.
- **Stencils**: one SVG per layer, in spraying order, in black with registration marks,
  ready to cut.

It was built inside PeroxIDE by an AI agent (Claude Code) driving the IDE over MCP: the
parts and the window in the form designer, the code written, tested, run, linted and
formatted through the IDE. [BUILDING.md](BUILDING.md) is the record, with the gaps it found
in PeroxIDE and how they were fixed.

| | |
|---|---|
| ![A burger in the Comic palette](docs/app-burger.png) | ![A ballerina as four stencil sheets, in spraying order](docs/app-ballerina-stencils.png) |
| The window, designed in PeroxIDE: | ![Pop Stencil in the form designer](docs/designed-form.png) |

The photos are royalty-free stock.

## Run it

```sh
cargo run -p pop-stencil                               # from the PeroxIDE repository
cargo run -p pop-stencil -- photo.jpg --grid           # open a picture, as a 2 × 2 grid
cargo run -p pop-stencil -- photo.jpg --view stencils --palette 3 --tones 3
cargo run -p pop-stencil -- photo.jpg --whole          # no cut-out: the whole picture
```

Or open this folder in PeroxIDE and press Run. Tests: `cargo test -p pop-stencil`; with the
model at hand, `POP_STENCIL_MODEL=…/u2netp.onnx cargo test -p pop-stencil -- --ignored`
also runs it.

## How it's put together

| Part | What it is | |
|---|---|---|
| `ui/parts/pop_button.slint` | The main button: a pill in a pink-to-orange gradient, brighter on hover. Runs a form action like any button. | ![](docs/part-pop-button.png) |
| `ui/parts/palette_chip.slint` | A palette: its background with its tones in a strip, and its name; outlined when picked. | ![](docs/part-palette-chip.png) |
| `ui/parts/pop_slider.slint`, `pop_toggle.slint` | A slider and a switch in the app's colours (Slint 1.19's Fluent widgets take their accent from the system). | ![](docs/part-pop-slider.png) |
| `ui/parts/layer_card.slint` | A stencil layer: the cut sheet, its number, the colour to spray. | |
| `ui/parts/segmented.slint` | The view, tone and layout pickers. | |

| File | What's in it |
|---|---|
| `ui/main_window.slint` | The sidebar (open, palettes, tones, subject, detail, layout, the model's state) and the stage: the picture in the chosen view, the stencil cards, the empty state, and a progress veil while working. |
| `src/model.rs` | The model: download with progress, SHA-256 check, cache folder; running it; the automatic sensitivity. |
| `src/pop.rs` | Cropping to the subject, local-contrast tones, cutting them into bands, cleaning specks; the palettes. |
| `src/svg.rs` | Tracing each nested layer into curves (visioncortex); the SVG, the grid, the stencil sheets. |
| `src/main.rs` | `MainWindowHandlers`; the slow work on another thread (`perox_ui::background`), the newest settings winning. |

Model: [U²-Net](https://github.com/xuebinqin/U-2-Net) (U²-Net-p), Apache-2.0, by Xuebin Qin
and others; the ONNX file as published by [rembg](https://github.com/danielgatis/rembg).
Tracing: [visioncortex](https://github.com/visioncortex/visioncortex) (MIT OR Apache-2.0).
Licence: MIT OR Apache-2.0; a build you distribute uses Slint under one of its licences
(the About dialog carries the credit its free licence asks for).
