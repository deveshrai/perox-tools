# Images and fonts

Images and fonts live beside the window's `.slint` file, in `ui/images/` and `ui/fonts/`. Slint embeds them into the app when it's built, so the app needs no files beside it.

## Images

The palette's **Images** section lists the project's images. Drag one onto the window to add an `Image` showing it, or use **Choose a file…** to copy a new one into `ui/images/`. Any image property (an `Image`'s source, a `Button`'s icon, the window's icon) has an image picker in the inspector.

```slint
export component Example inherits Window {
    width: 200px;
    height: 160px;
    Image {
        source: @image-url("images/icon.png");
        width: 128px;
        image-fit: contain;
    }
}
```

PNG, JPEG and SVG all work. An SVG is drawn sharp at any size; `colorize` tints a one-colour icon to any colour, which suits icons that follow light and dark.

To show an image that isn't known when the app is built (one the person opens, say), load it in Rust and set it:

```rust
{{#include ../../../examples/manual-samples/src/models_samples.rs:load_image}}
```

Then set it on an `image` property of the window: `ui.set_photo(picture)`.

## Fonts

The palette's **Fonts** section has **Add a font file…**: pick a `.ttf` or `.otf` and it's copied into `ui/fonts/` and imported. Its family then appears in every font picker in the inspector.

```slint
import "fonts/Inter.ttf";

export component MainWindow inherits Window {
    default-font-family: "Inter";
}
```

Set `default-font-family` on the window for all its text, or `font-family` on one element. Without one, text uses the system's font.

Check a font's licence before shipping it in an app. Fonts from [Google Fonts](https://fonts.google.com) are open licensed and fine to embed.

## The app's icon

The icon a packaged app shows (in the Dock, the taskbar, Finder) is set in `Cargo.toml`, not in `.slint`: see [Packaging](packaging.md#the-apps-name-and-icon). The window's `icon` property sets the icon in its title bar on Windows and Linux.
