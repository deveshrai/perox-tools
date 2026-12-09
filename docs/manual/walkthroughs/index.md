# Walkthroughs

Six complete apps, built from nothing, every step written down. Each is in the repository's `walkthroughs/` folder to compare with.

## Window apps

Each starts from **File › New App… › Empty Form** and is built in the designer, then given its code.

| Walkthrough | You build | You learn |
|---|---|---|
| [Tip Splitter](tip-splitter.md) | What each person pays, with the tip | Layouts and the inspector, **Use from code**, events and handlers, a first test |
| [Reading List](reading-list.md) | A list of books you add to, filter and keep | Lists and selection, saving with serde in the app's folder, confirming and toasts |
| [3D Shape Studio](viewer.md) | Shapes in a 3D view; STL, OBJ and PLY in, STL out | The **3D View**: meshes, colour, placing and framing, model files |

## Console programs

Each starts from **File › New App… › Console Program**. They use only Rust's standard library, and are useful as they are.

| Walkthrough | You build | You learn |
|---|---|---|
| [Dupe Finder](dupe-finder.md) | Finds files with the same contents, and the space they waste | Arguments by hand, walking folders, reading big files in pieces, fast-first checks |
| [CSV Peek](csv-peek.md) | Stats, tables, filters, sorting and JSON for CSV files | Parsing a real format, subcommands, pipes |
| [Tidy Folder](tidy-folder.md) | Sorts a folder by kind or month, with a dry run and undo | Programs that change files safely, dates without a library |

New to PeroxIDE? Do [Your first app](../start/first-app.md) first: ten minutes, and the walkthroughs assume it.
