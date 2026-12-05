# Usability suite

Each sample app in `examples/` made from scratch the way a person makes it, in a real
PeroxIDE window, with real mouse and keyboard input:

1. the IDE's window placed and sized as the scenario says;
2. File > New App, the Empty Form template, the system's Save dialog;
3. the form rebuilt by dragging widgets from the palette onto the canvas and setting
   names, properties, events and actions in the inspector;
4. `main.rs` typed key by key in the code editor, checking the completion popup on
   every name;
5. saved, checked for problems, tested from the toolbar, run once for a picture.

The IDE's MCP server is used only to *read* (where a button is, what the form and the
buffer hold, the build's result). Every edit is an OS-level click, drag or key press,
so the suite goes through hit testing, drag thresholds, focus, popups, scrolling and
layout exactly as a person does.

## Running

```sh
uv run tests/usability/run.py --sample word-counter              # one sample, default scenario
uv run tests/usability/run.py --sample all --scenario small        # every sample in a small window
uv run tests/usability/run.py --sample word-counter --scenario video --keep   # for a recording
uv run tests/usability/run.py --list                               # samples and scenarios
```

Each run checks the IDE is the checkout's build (the version and build letter in the
workspace Cargo.toml, also in the IDE's title bar) and stops if it isn't.

It builds `target/release/peroxide` first if you haven't (`cargo build --release -p
peroxide`) — it drives that binary — and `slintdump` (tools/slintdump) on first use.

Runs repeat cleanly, as often as you like (`--repeat N`): each starts its own IDE on a
config made fresh from the scenario (its own MCP port and token), in a fresh work
folder, and stops it by its PID afterwards; an IDE an interrupted run left open is
stopped first. Nothing of yours is touched: not your IDE settings, not your projects.

## Scenarios

`scenarios.json` names the conditions a run happens in:

| key | meaning |
| --- | --- |
| `window` | `{display, x, y, w, h}` in points within the display's usable area (no menu bar or dock); a number up to `1.0` is a fraction of it. `"max"`: all of it. The window is moved and sized the way the OS does when you drag it, and the size it really got is logged. |
| `collapse` | sidebars to collapse with their own buttons: `explorer`, `widgets`, `objects`, `panel` |
| `theme` | `system`, `light` or `dark` |
| `zoom` | the interface size (`1.0` is normal) |
| `pace` | `test` (as fast as the IDE keeps up) or `video` (the pointer travels, typing is readable, steps pause): for recorded tutorials |

## Results

Under `--root` (default: `~/Library/Caches/perox-usability` on macOS,
`%USERPROFILE%\.perox-usability` on Windows: not under AppData, which the Microsoft Store's Python redirects to a private copy the IDE can't see):
`results/<platform>/<scenario>/<sample>/<time>/` holds `log.txt`, `result.json` (the
findings, the form's differences from the original, completion statistics, problems,
the test result), the IDE's own screenshots at each step, and `app.png`, the made app
running. The made apps are in `work/<scenario>/`.

Findings in the log:

- `fail`: something went wrong (a dropped widget that didn't arrive, a click that
  didn't select, a problem in the code, a failing test).
- `gap`: something a person can't do in the designer yet (left for the Source view).
- `complete`: the completion popup didn't offer the name being typed, or ranked it low.
- `warn`: worth a look (a window the OS sized differently, a click that took twice).

## Platforms

- `drivers/mac.py`: CGEvents and Accessibility. The terminal running the suite needs
  Accessibility permission. Clicks only land where the IDE is the topmost window, keys
  only go while it's the frontmost app: input never reaches another program.
- Windows (SendInput) and Android (adb input) drivers follow the same interface
  (`drivers/base.py`).

## Samples' own changes

`adapt/<sample>.py` changes the sample's `main.rs` for what the made app has (the
names the designer gave the values code uses are applied for every sample), with the
reason, for what the suite doesn't rebuild yet.
