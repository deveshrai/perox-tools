# Team Kanban

A PeroxIDE showcase sample: boards of columns and cards for a team, the way Trello and
Linear do them, with no server. Each board is a file; keep the files in a folder Dropbox,
iCloud Drive, OneDrive or Syncthing shares, and everyone with the folder works on the same
boards, offline too. Responsive: columns side by side on a desktop, one at a time on a
phone.

![A board](docs/board.png)

- **Boards**: as many as you like, each with its colour, columns, people and labels. A new
  board starts from a template: simple (To do, Doing, Done), software (Backlog, In progress,
  Review, Done), content (Ideas, Writing, Editing, Published), or empty.
- **Drag and drop**: pick a card up and drop it in any column, at any place: a line shows
  where it will land. Or move it with the arrows in its panel (on a phone too).
- **Cards**: a title, notes, labels, who's on it, a due date (red when late, amber when
  close), and a checklist with its progress. Everything is in a panel at the side (the whole
  screen on a phone), saved as you close it.
- **Columns**: rename, reorder, and a limit on how many cards they hold at once (the count
  turns red past it).
- **Find**: search titles, notes and labels; *Mine*; *Due soon*.
- **My work**: every card you're on across all boards, by when it's due: overdue, today,
  this week, later.
- **Sharing**: *Settings › Choose a folder* moves your boards into a synced folder. Each
  change records when it was made and by which device; saving merges with the file's copy
  first, card by card, so two people changing different cards (or the same card at
  different times) both keep their work. The app checks the folder every few seconds.
- **Export** a board as Markdown, with its checklists.

| | |
|---|---|
| ![A card](docs/panel.png) | ![My work](docs/work.png) |
| ![Boards](docs/boards.png) | ![Settings](docs/settings.png) |

On a phone:

| | | |
|---|---|---|
| ![Board](docs/phone-board.png) | ![A card](docs/phone-panel.png) | ![My work](docs/phone-work.png) |

## Run it

```sh
cargo run -p team-kanban                    # from the PeroxIDE repository
cargo run -p team-kanban -- --page work     # open on a page: boards, board, work, settings
cargo test -p team-kanban
```

Or open it in PeroxIDE (*File › Open Sample…*) and press Run. Two copies sharing a folder
show the sync: set the same folder in both and change a card in one.

## How it's made

Every window and part was made in PeroxIDE's form designer, driven over MCP by an AI agent
(Claude Code); nothing in `ui/` was typed by hand. [BUILDING.md](BUILDING.md) is the record.

- `ui/main_window.slint`: the navigation (AdaptiveNav), four pages, the card panel, the
  sheet, the toast.
- `ui/parts/`: BoardView (the columns, dragging, the drop line), KanbanCard, BoardTile,
  TaskRow, CheckRow, NameRow, Chip, Avatar, Field, ActionButton, AdaptiveNav.
- `src/board.rs`: a board and how two copies merge (tested); `src/store.rs`: boards as
  files, saved whole, merged on save, watched for changes (tested); `src/sample.rs`: the
  sample boards and the Markdown export; `src/main.rs`: the window's handlers.
