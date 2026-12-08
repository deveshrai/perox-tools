Text with formatting inside it: **bold**, *italics*, ~~strike-through~~, `code` and links people can click. You write it as Markdown, and a whole paragraph wraps as one piece of text.

## Tips

- In the inspector, or in `.slint`, a formatted literal is written `@markdown("Some **bold** text")`. A plain string property doesn't convert by itself.
- From Rust, give it a `slint::StyledText::from_markdown("…")` (or `StyledText::from_plain_text` for text that mustn't be read as Markdown).
- `link-clicked(link)` reports which link was clicked. Open web links with `perox_ui::system::open`. Your own scheme, such as `note:Plan`, can stand for a link inside the app.
- `selectable: true` lets people select the text and copy it.
- It formats text within a paragraph. For headings, lists and code blocks, use one element per block: the Notes Vault sample shows how.
