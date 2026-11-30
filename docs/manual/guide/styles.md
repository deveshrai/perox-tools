# Styles and dark mode

Slint draws its widgets in a **style**. By default each system gets its own: Cupertino on macOS, Fluent on Windows and Linux. An app can pick one style for everywhere, and light, dark, or whichever the system is using.

| Style | Looks like |
|---|---|
| `fluent` | Windows 11 |
| `cupertino` | macOS |
| `material` | Google's Material Design 3 |
| `cosmic` | The COSMIC desktop |

![The same window in the Material style, dark](../../screenshots/app-style.png)

## Choosing the style

The designer's **Style** menu, on the toolbar, sets the app's style (or **OS style**) and its colour scheme (light, dark, or **Follow the system**). It's saved in `ui/slint-project.json`, and the build and the designer both use it:

```json
{ "edition": "1.19", "main": "app.slint",
  "metadata": { "peroxide": { "style": "material", "color-scheme": "dark" } } }
```

**Preview in** shows the window in another style without changing the app's, and the sun and moon button previews light or dark.

## Theme colours

Colours from the style's palette follow its light or dark scheme, so a window that uses them looks right in both. The inspector's colour picker has **Use a theme colour**:

```slint
import { Palette } from "std-widgets.slint";

export component Card inherits Rectangle {
    background: Palette.alternate-background;
    border-color: Palette.border;
    Text { color: Palette.foreground; text: "Follows light and dark"; }
}
```

| Colour | For |
|---|---|
| `Palette.background`, `Palette.foreground` | The window and its text |
| `Palette.alternate-background`, `Palette.alternate-foreground` | Panels and cards |
| `Palette.control-background`, `Palette.control-foreground` | Inputs and buttons |
| `Palette.accent-background`, `Palette.accent-foreground` | The highlight colour, and text on it |
| `Palette.selection-background`, `Palette.selection-foreground` | Selected items |
| `Palette.border` | Lines and frames |

A colour you write (`#c2602f`) stays that colour in both schemes; use one for your brand, and theme colours for the rest.

## From Rust

`Palette.color-scheme` can be set from code too, for an app with its own light/dark switch: declare `in-out property <ColorScheme> scheme <=> Palette.color-scheme;` on the window and set it from Rust.
