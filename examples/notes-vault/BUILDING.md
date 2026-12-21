# Building Notes Vault with PeroxIDE

How this sample was made: by an AI agent (Claude Code) driving PeroxIDE over its MCP
server with the designer's own commands. The brief: a production-ready notes app on a folder
of Markdown files, modern and responsive, with search, links between notes and backlinks,
every form made in the designer.

The UI is described in [`tests/sample-builder/notes_parts.py`](../../tests/sample-builder/notes_parts.py)
and [`notes_main.py`](../../tests/sample-builder/notes_main.py), which only call designer
commands (through [`builder.py`](../../tests/sample-builder/builder.py)). Against a fresh
PeroxIDE they rebuild `ui/` in about 20 seconds: 5 parts, and 95 elements in the window.

## Formatted text: StyledText

Slint 1.19 has a `StyledText` element. It shows Markdown inline formatting (bold, italics,
strike-through, code, links), and its `link-clicked` callback reports which link was
clicked. The designer didn't offer it, so this sample added it to the palette and
inspector: text, colours, font size, alignment, line limit, `selectable`, and the
`link-clicked` event. A Markdown literal is written `@markdown("…")`. From Rust it's a
`slint::StyledText::from_markdown(…)`.

```
designer.add_widget  { parent: "flow", kind: "StyledText", props: { text: "root.block.text", selectable: "true", … } }
designer.set_handler { widget: "…", event: "link-clicked(link)", code: "root.link(link);" }
```

`StyledText` formats text inside one paragraph. The blocks around it are the **MdBlock**
part: one element per kind of block (heading, list item, task with its checkbox, code,
quote, rule), each shown with an `if` on `block.kind`. The Rust side splits a note into
blocks (`src/md.rs`) and turns `[[Note]]` into a `note:` link that `link-clicked` brings
back.

## Search

The bundled SQLite has FTS5. The index lives in the app's data folder and is rebuilt from
the notes when the app opens, so the Markdown files stay the only real data. A query
becomes `"word"* "word"*`, is ranked by `bm25` with the title weighted 8x, and gets a
`snippet()` with the matches marked, which the list shows in bold.

## The code

```
file.write { path: "src/md.rs", … }       // blocks, links, tags (tests)
file.write { path: "src/vault.rs", … }    // the folder, the index, changes (tests)
file.write { path: "src/sample.rs", … }
file.write { path: "src/main.rs", … }     // MainWindowHandlers: 27 methods
build.test {}                             // 6 passed
build.snapshot { args: ["--page", "tags"] }
```

## Found on the way

- The designer had no `StyledText`; it's in the palette now, with a default
  `@markdown(...)` text.
- A designer test picked a palette entry without scrolling to it. With one more entry in
  the palette, Timer was out of sight; the test now scrolls like a person would.
- A string callback parameter is a `SharedString` in the generated handler trait, not a
  `String`.
