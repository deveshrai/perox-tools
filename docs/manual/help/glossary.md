# Glossary

| Word | Means |
|---|---|
| **Action** | One command used from several places (a menu item, a toolbar button), with one handler and one enabled flag. See [Menus, actions and toolbars](../guide/menus.md#actions) |
| **Callback** | An event a window declares (`callback save_clicked();`), which Rust handles |
| **Canvas** | An `Image` that Rust draws into. See [Drawing in Rust](../guide/drawing.md) |
| **Cargo** | Rust's build tool and package manager |
| **Component** | A reusable part made in `.slint`; a window is one too |
| **Crate** | A Rust package: an app or a library |
| **Designer** | The part of PeroxIDE that edits `.slint` files visually |
| **Dialog** | A window with standard buttons, opened over another; in `.slint`, a component that inherits `Dialog` |
| **Element** | Anything in a window: a widget, a layout, a rectangle |
| **Free placement** | Elements placed by `x` and `y`, not by a layout |
| **Handler** | The Rust method that answers a callback |
| **Handlers trait** | The trait the build writes for a window (`MainWindowHandlers`), with a method per callback |
| **Id** | An element's name in `.slint` (`save := Button { … }`), used to refer to it |
| **Inherited form** | A window that starts with everything another one has |
| **Inspector** | The designer's panel for the selected element's properties and events |
| **Layout** | An element that arranges its children in a row, column or grid |
| **MCP** | Model Context Protocol: how AI agents use tools. PeroxIDE's MCP server lets an agent use the IDE |
| **Model** | A list a widget shows, which it follows as it changes |
| **Palette** | The designer's list of elements to drop |
| **Property** | A value an element or window has (`text`, `width`); a window's own properties are visible to Rust |
| **rust-analyzer** | The program that understands Rust code for the editor: completion, types, errors |
| **Slint** | The UI toolkit PeroxIDE apps use; `.slint` is its language |
| **Style** | How Slint draws its widgets: Fluent, Cupertino, Material or Cosmic |
| **Template** | A starting point for a new app |
| **Theme colour** | A colour from the style's palette, which follows light and dark |
| **UI thread** | The thread that runs the window. Handlers run on it |
