# The designer

A `.slint` file opens in the designer: the window as it will look, drawn by Slint in your app's style, which you build by dragging widgets onto it. Every change is a small edit to the `.slint` text, so comments and your own formatting stay as they were.

![The designer](../../screenshots/designer.png)

## The parts

| Part | What it does |
|---|---|
| **Palette** (left) | Every element you can add, by group: layouts, containers, widgets, menus, and the project's own components. Drag one onto the canvas or into the object tree; double-click to add it to the selection. **Filter** finds one by name |
| **Canvas** (middle) | The window, live. Click to select, drag to move, drag a handle to resize |
| **Toolbar** (over the canvas) | Undo, redo, delete; align and distribute; lay out and break layout; tab order; the style to preview in; light or dark |
| **Object tree** (right) | Every element, nested as in the file. Drag a row onto another to move it: into that element when it holds children, else after it. A widget from the palette dropped on a row goes there the same way: the way into a card or window whose layout fills it |
| **Inspector** (right, under the tree) | The selected element's name (its id), properties and events |
| **Component tray** (under the canvas) | What the window has but doesn't draw: its menu bar and timers |
| **Design / Source** | Switches between the designer and the `.slint` text. Edits in either show in both |

## Building a window

- **Drop** a widget from the palette. Into a layout, it takes its place in the row, column or grid; onto a free area, it lands where you let go.
- **Select** with a click. <kbd>⇧</kbd>-click or <kbd>⌘</kbd>-click adds to the selection.
- **Move** by dragging, or with the arrow keys (<kbd>⇧</kbd> for bigger steps). In a layout, dragging moves an element to another place in it.
- **Copy, cut, paste and duplicate** (<kbd>⌘C</kbd>, <kbd>⌘X</kbd>, <kbd>⌘V</kbd>, <kbd>⌘D</kbd>) work on elements; a pasted element whose id is taken is renamed.
- **Delete** with <kbd>Delete</kbd> or <kbd>Backspace</kbd>.
- **Undo and redo** (<kbd>⌘Z</kbd>, <kbd>⇧⌘Z</kbd>) cover everything, in the designer and the source.

A change that would make the file fail to compile is refused, with the reason, so the window always builds.

## Layouts and free placement

A window's elements are either **laid out** (a `VerticalBox`, `HorizontalBox` or `GridBox` arranges them and keeps the arrangement as the window resizes) or **placed freely** (each at its own `x` and `y`).

- Select some elements and press **Lay out vertically**, **horizontally** or **in a grid** to put them in a layout.
- Select a layout and press **Break layout** to place its children freely, where they are.
- Free placement snaps to an 8 px grid; the toolbar turns snapping off.
- **Align** and **Space evenly** line up a selection of freely placed elements.

![Free placement, with handles](../../screenshots/free-placement.png)

See [Layouts and placement](../guide/layouts.md) for which to use when.

## The inspector

The inspector lists the properties the element has, grouped, each with an editor that suits it: text, numbers, a switch, a colour picker (solid, gradient or a theme colour), a list of choices, an image picker, a font picker, a shortcut recorder for menu items.

- A value is a `.slint` expression. A plain value (`12px`, `"Save"`, `#ff8800`) gets a field; anything else (`root.width / 2`, `area.pressed ? red : blue`) is shown as written and edited as text.
- An unset property shows its default, greyed. **Reset to the default** removes the setting.
- **Bind to an expression** (the `(x)` symbol) beside a property turns its field into an expression field: type what the property follows, such as a value the window has (`root.total`) or a calculation (`root.count > 0`), and press Enter.
- **Use from code** (`<>`) beside a property makes it a property of the window, so Rust can read and set it: `ui.get_<id>_<property>()` and `ui.set_<id>_<property>(…)`.
- **Animate…** makes changes to the property play out over a duration.
- **Name** at the top is the element's id: how other elements refer to it (`name.text`) and how its handlers are named. Renaming an element renames what still carries its old name: the handlers its events call (`button1_clicked` becomes `ok_clicked`, in the form and as the Rust method), the properties bound to it with **Use from code** (`button1_text`, and `ui.get_…`/`ui.set_…` in your code), and a Canvas's or 3D View's wiring (`ui.<name>_view()`). Names you chose yourself are left as they are. The Rust files changed are left open, unsaved; **Undo** in each takes it back.

## Events and handlers

The **Events** section lists what the element can do: `clicked`, `edited`, `toggled`, `selected`, …

- **Double-click** an element on the canvas to wire its main event, or click the arrow beside any event. PeroxIDE adds a `callback` to the window, connects the event to it, writes the Rust method in `src/main.rs` if it isn't there, and opens the editor on it.
- An event can also run `.slint` code instead (`root.count += 1;`): type it in the event's field.

![Go to handler: the Rust method for a button's click](../../screenshots/go-to-handler.png)

## More

| Feature | Where | Page |
|---|---|---|
| Menus, context menus, shortcuts | **Add menu bar** in the component tray; `ContextMenuArea` in the palette | [Menus, actions and toolbars](../guide/menus.md) |
| Actions: one command for a menu item and a toolbar button | **Actions**, in the inspector when the window is selected | [Menus, actions and toolbars](../guide/menus.md#actions) |
| Images and fonts | **Images** and **Fonts** in the palette | [Images and fonts](../guide/resources.md) |
| The app's style and light or dark | **Style** on the toolbar | [Styles and dark mode](../guide/styles.md) |
| Translations | **Translations…** on the toolbar | [Translations](../guide/translations.md) |
| Tables and lists from SQLite | **Data**, in the inspector | [Data and SQLite](../guide/data.md) |
| Your own components | **File › New Component…**; **Components** in the palette | [Components and inherited forms](../guide/components.md) |
| A form based on another | **File › New Inherited Form…** | [Components and inherited forms](../guide/components.md#inherited-forms) |
| Tab order | **Tab order** on the toolbar | [Layouts and placement](../guide/layouts.md#tab-order) |
| Repeating and conditional elements | **Repeat / if** in the inspector | [Layouts and placement](../guide/layouts.md#repeated-and-conditional-elements) |

## New windows

| Command | Makes |
|---|---|
| **File › New Window…** | A window, exported from `ui/app.slint` so Rust can open it |
| **File › New Dialog…** | A dialog with OK and Cancel, and an `exec` method in Rust |
| **File › New Component…** | A reusable part, which appears in the palette |
| **File › New Inherited Form…** | A window that starts with everything another one has |
