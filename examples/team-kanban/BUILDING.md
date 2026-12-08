# Building Team Kanban with PeroxIDE

How this sample was made: by an AI agent (Claude Code) driving PeroxIDE over its MCP
server with the designer's own commands. The brief: a production-ready team Kanban board,
modern and responsive, with drag and drop between columns and offline sync through a shared
folder, every form made in the designer.

The UI is described in [`tests/sample-builder/kanban_parts.py`](../../tests/sample-builder/kanban_parts.py)
and [`kanban_main.py`](../../tests/sample-builder/kanban_main.py), which only call designer
commands (through [`builder.py`](../../tests/sample-builder/builder.py)). Against a fresh
PeroxIDE they make `ui/` again in about a minute: 11 parts and 185 elements in the window.

## The board and dragging

Slint has no drag and drop between elements, so the board does it itself, in the
**BoardView** part:

- a **KanbanCard** watches its TouchArea: pressed and moved more than 6 px, it's being
  dragged, and it reports where the pointer is (`self.absolute-position + self.mouse-x`)
  until it's released;
- the board shows a ghost of the card under the pointer, dims the card itself, and works out
  where it would land from the pointer, the board's scroll position and its fixed geometry
  (300 px columns, 112 px cards): `target-col` and `target-index` are bindings, and a line
  shows the place;
- on release it raises `card-moved(id, column, index)`, which the Rust code turns into a
  place among the column's cards, counting the ones a search hides.

```
designer.declare_property { path: "ui/parts/board_view.slint", name: "target-col", type: "int", visibility: "out",
                            default: "max(0, min(root.columns.length - 1, floor((root.drag-x - root.absolute-position.x - root.scroll-x) / 316px)))" }
designer.add_widget       { parent: "#", kind: "Rectangle", id: "drop_line", header: "if !root.compact && root.drag-id >= 0", … }
designer.set_handler      { widget: "card_area", event: "moved", code: "if root.dragging { root.drag-move(…); } else if … { root.dragging = true; root.drag-start(…); }" }
```

On a phone the columns are chips above one column; cards move with the arrows in their
panel.

## Sync without a server

Each board is `<id>.kanban.json`. Every column, card, person and label records when it was
last changed and by which device, and deleting one leaves a marker; merging two copies keeps
the newer of each. Cards are ordered by a number between their neighbours', so moving one
changes only it. Saving reads the file first and merges, then writes it whole (a temporary
file renamed over it, so a sync program never sees half). A Timer asks the Rust code every
3 s to look for files that changed. The tests cover moves, two devices adding cards to the
same board at once, a delete against an older edit, and two stores sharing a folder.

## The code

```
file.write { path: "src/board.rs", … }    // a board and merging (tests)
file.write { path: "src/store.rs", … }    // boards as files, sync (tests)
file.write { path: "src/sample.rs", … }   // sample boards, Markdown (tests)
file.write { path: "src/main.rs", … }     // MainWindowHandlers: 44 methods
build.test {}                             // 7 passed
build.snapshot { args: ["--page", "work"] }
```

## Found on the way

- `ScrollView.viewport-x` is deprecated in Slint 1.19: `content-x` is its new name.
- A part's root bindings can't reach an element inside an `if` (the board's ScrollView, there
  on a desktop only): the scroll position comes out through two-way bindings to the part's
  own properties.
- The generated Rust struct for a Slint `Named` row and a Rust type of the same name clash:
  the Rust one is `NamedItem`.
