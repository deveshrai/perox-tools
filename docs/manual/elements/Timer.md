Runs something at an interval: a clock, an auto-save, a poll. It isn't drawn: in the designer it's in the component tray under the canvas. See [Timers](../guide/timers.md), which also shows a timer in Rust.

## Tips

- `running` starts and stops it; bind it to a property to control it from Rust.
- Its `triggered` handler runs on the UI thread, so keep it quick.
