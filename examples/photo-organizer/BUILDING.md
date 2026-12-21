# Building the Photo Organizer with PeroxIDE

How this sample was made: by an AI agent (Claude Code) driving PeroxIDE over its MCP server with the designer's own commands. The brief: a production-ready photo library that is modern and responsive, with every form made in the designer.

The UI is described in [`tests/sample-builder/photos_parts.py`](../../tests/sample-builder/photos_parts.py) and [`photos_main.py`](../../tests/sample-builder/photos_main.py), which only call designer commands (through [`builder.py`](../../tests/sample-builder/builder.py)). Against a fresh PeroxIDE they rebuild `ui/` in about 25 seconds: 7 parts, and 125 elements in the window.

## A grid of any size

A `ListView` only makes the rows it shows, but each row's pictures are Rust's to give. The window's model is a list of rows: a month's heading, or up to N photos. Rust works out N and the thumbnail's size from the window's width (the window gives its width and height as `out` properties), lays out the rows and knows where each one starts. On a timer it reads the list's `content-y` (bound to a property with `<=>`) and:
- fills the rows on screen and a few around with their pictures;
- asks the worker threads for thumbnails that aren't made yet, the ones on screen first;
- gives back the pictures of rows far away.

So memory follows the screen, not the library.

## Keys in the viewer: FocusScope

The viewer takes the arrow keys, Escape, `f` and `i`. That needed `FocusScope`, which the designer's palette didn't have; it does now. Its `key-pressed` answers whether it used the key (`accept` or `reject`), so it can't be wired straight to a Rust method, which can't answer for it. The designer now says so and explains what to write instead: the handler's own code, calling the window's callbacks.

```
designer.add_widget { parent: "viewer_box", kind: "FocusScope", id: "keys", props: { width: "parent.width", height: "parent.height" } }
designer.set_handler { widget: "keys", event: "key-pressed(event)", code: "if event.text == Key.RightArrow { root.next-photo(); return accept; } … return reject;" }
designer.set_handler { widget: "keys", event: "init", code: "self.focus();" }
```

## EXIF both ways

`kamadak-exif` reads it. The sample photos needed it written, and the `image` crate doesn't write EXIF, so `sample.rs` has a small TIFF writer: IFD0 with the camera, an EXIF IFD with the time and exposure, and a GPS IFD with degrees, minutes and seconds as rationals, put into the JPEG as an APP1 segment. The test reads them back with the same reader the library uses.

## Found on the way

- `row` is a property every element has (its row in a `GridLayout`), so a part can't declare its own `row`: the grid row's data is `data`.
- `kamadak-exif` shows a date as `2024-06-04 18:22:05` though the file stores `2024:06:04 18:22:05`; the parser takes both.
- The fluent `ListView` keeps room for its scroll bar, so the columns are worked out from the width less that.
- On a phone the details panel doesn't fit beside the photo. It's a sheet over the photo instead, shut at first.
