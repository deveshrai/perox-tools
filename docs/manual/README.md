# The PeroxIDE manual

The source of the [PeroxIDE manual](https://deveshrai.github.io/perox-tools/manual/).
`SUMMARY.md` lists the pages in order; each is Markdown.

```sh
cargo run -p perox-manual -- /tmp/manual    # builds the site; fails on a broken link or include
```

What keeps it true:

| Part | Made from | Checked by |
|---|---|---|
| Rust samples | `examples/manual-samples`, included by `{{#include …:anchor}}` | CI builds it with clippy `-D warnings` and runs its tests |
| `.slint` samples | written in the pages and in `elements/*.slint` | `cargo test -p perox-designer --test manual_data` compiles every one |
| Element pages | the designer's catalog (`data/elements.json`) and `elements/<Name>.md` | the same test fails if the JSON is stale |
| Element pictures | `elements/*.slint`, drawn by Slint | `cargo run -p perox-designer --example manual_shots` redraws them |
| Command reference | the IDE's registered commands (`data/commands.json`) | `cargo test -p peroxide manual_data` fails if it's stale |

Refresh the generated data after changing the catalog or a command:

```sh
PEROX_UPDATE_DOCS=1 cargo test -p perox-designer --test manual_data
PEROX_UPDATE_DOCS=1 cargo test -p peroxide manual_data
```
