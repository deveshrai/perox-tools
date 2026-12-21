# Templates

**File › New App…** starts an app from a template. Each one builds and passes its tests as made, and each shows a different part of PeroxIDE, so it's a good place to see how something is done.

![The templates](../../screenshots/templates.png)

| Template | What it is | Shows you how to |
|---|---|---|
| **Empty Form** | An empty window, and its code-behind ready for the events you add | Design a window from scratch in the [designer](../ide/designer.md) |
| **Starter** | A window with a text field and a button, and an About dialog: the smallest app to build on | Handle a click, read and set properties, open a dialog |
| **Responsive App** | Notes that fit any window, phone to desktop: a sidebar that becomes a tab bar, details that open over the list when narrow, figures that wrap | Design for [wide and compact windows](../guide/responsive.md) |
| **Document Editor** | A menu bar, a text area and a status line: New, Open, Save and Save As, with a question before unsaved changes are lost | Use [menus](../guide/menus.md), [file dialogs](../guide/files.md), [message boxes](../guide/dialogs.md), the window's close button |
| **List and Details** | A searchable list on the left and the picked record's fields on the right, with Add and Delete | Fill a list from Rust with a model, keep a selection, edit records |
| **Dashboard** | Figures on cards (a reusable part) and a chart drawn in Rust, with a range picker and Refresh | Make a [component](../guide/components.md), [draw in Rust](../guide/drawing.md) |
| **Drawing** | A canvas you draw on with the mouse: colours, brush size, Undo, Clear and Save PNG | Follow the mouse with a `TouchArea`, draw and save a picture |
| **Folder Report** | Counts a folder's files by kind into a table, on another thread, with progress | Do [slow work in the background](../guide/background.md), fill a table |
| **Console Program** | A command-line program with no window: Run starts it in the terminal panel, where you can type to it | Read input and print output; see [Console programs](../guide/console.md) |

## From the command line

```console
$ peroxide --new-app ~/Projects/notes --template document
```

Templates are `empty`, `starter`, `responsive`, `document`, `records`, `dashboard`, `drawing`, `folder-report` and `console`. See [Command line](../automation/cli.md).

## Shared builds

Apps made from a template share their compiled libraries (Slint and the rest) in one folder, so only the first app you make compiles them; after that, a new app's first build takes seconds. [Project files](../api/config.md#cargo-config-toml) says how to turn it off.
