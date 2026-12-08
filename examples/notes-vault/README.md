# Notes Vault

A PeroxIDE showcase sample: a notes app in the style of Obsidian and Bear, built on a
folder of plain Markdown files. You can open the notes in any editor and sync them with
any service. They stay yours. Responsive: the list sits beside the note on a desktop and
comes one screen at a time on a phone.

![A note, edited and read side by side](docs/notes.png)

- **Write in Markdown and read it formatted**: headings, bold, italics, strike-through, code,
  links, lists, quotes, code blocks. Pick *Edit*, *Split* (side by side) or *Read*. Notes
  save themselves as you type.
- **Tasks**: `- [ ]` items are checkboxes; tick them in the reading view.
- **Links between notes**: `[[Another note]]` or `[[Another note|its label]]`. Every note
  lists the notes that link to it, and links to notes that don't exist yet are offered
  under *Not written yet*: one click writes them. Renaming a note rewrites the links to it.
- **Search as you type**, through every note's words (SQLite's full-text index; the last
  word counts as a prefix, titles count most). The matching words show in bold.
  `#work` in the search box filters by tag.
- **Tags**: write `#anything`; the Tags page lists them by use.
- **Folders**: subfolders of the vault, picked from the list.
- **Today's note**: one button makes or opens `Daily/<date>.md`.
- **Other apps and devices**: a note changed on disk shows up within 2 seconds. If you were
  editing it, a bar asks which version to keep.
- **Trash**: deleted notes go to the vault's `.trash` folder until you empty it.
- **Any folder**: *Settings › Choose a folder* opens an existing folder of notes, for
  example an Obsidian vault or one in iCloud Drive or Dropbox.

| | |
|---|---|
| ![Tags](docs/tags.png) | ![Settings](docs/settings.png) |

On a phone:

| | |
|---|---|
| ![Notes](docs/phone-notes.png) | ![A note](docs/phone-note.png) |

## Run it

```sh
cargo run -p notes-vault                            # from the PeroxIDE repository
cargo run -p notes-vault -- --page tags             # open on a page: notes, tags, settings
cargo run -p notes-vault -- --note "Reading list"   # open a note
cargo test -p notes-vault
```

Or open it in PeroxIDE (*File › Open Sample…*) and press Run. The first run writes sample
notes into the app's own folder. To see a change from outside, edit one of them in
another editor.

## How it's made

Every window and part was made in PeroxIDE's form designer, driven over MCP by an AI agent
(Claude Code). Nothing in `ui/` was typed by hand. [BUILDING.md](BUILDING.md) is the record.

- `ui/main_window.slint`: the navigation (AdaptiveNav), the list, the note with its editor
  and reading view, the Tags and Settings pages, the toast.
- `ui/parts/`: MdBlock (one block of a note, formatted), NoteRow, Chip, ActionButton,
  AdaptiveNav.
- `src/md.rs`: a note's blocks, links, tags, title and plain text (tested).
- `src/vault.rs`: the folder of notes, the full-text index, changes on disk, renames that
  carry links along, the trash (tested).
- `src/sample.rs`: the sample notes. `src/main.rs`: the window's handlers.
