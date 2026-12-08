# pdf

```rust
use perox_ui::pdf::{Align, Color, Document, Font, Page, mm};
```

PDF documents made in Rust: invoices, reports, tickets, labels. Text is set in real fonts, so it can be selected and searched, in any script the font covers. Pages can also have lines, boxes, pictures and links, at any page size.

```rust
let mut doc = Document::new("Invoice 2026-014");
let mut page = Page::a4();
page.text(50.0, 60.0, Font::Bold, 24.0, Color::BLACK, "Invoice");
page.rect(50.0, 80.0, 495.0, 1.0, Some(Color::rgb(0xe5, 0xe7, 0xeb)), None);
doc.add(page);
doc.save("invoice.pdf")?;
```

Positions are in points (1/72 inch; `mm(20.0)` converts millimetres), measured from the page's top left. A text's `y` is its baseline.

| Item | What it does |
|---|---|
| `Document::new(title)`, `set_author` | A document and its properties |
| `add_font(bytes) -> Result<Font, FontError>` | Any TrueType font. Noto Sans regular and bold (`Font::Regular`, `Font::Bold`) are built in |
| `add(page)`, `pages()` | Adds a page; how many there are |
| `text_width(font, size, text)`, `wrap(font, size, width, text)` | Measuring, and splitting into lines that fit |
| `to_bytes()`, `save(path)` | The finished file |
| `Page::a4()`, `Page::letter()`, `Page::new(w, h)` | A page |
| `text`, `text_aligned(…, Align)`, `paragraph` | Text: one line, aligned left, centre or right, or wrapped to a width |
| `rect`, `rounded_rect`, `line` | Boxes (filled, outlined or both) and lines |
| `image(x, y, w, h, &RgbaImage)` | A picture |
| `link(x, y, w, h, url)` | A clickable area |

Only the characters used are kept in the file, so a one-page invoice is a few tens of kilobytes. The Time & Invoices sample makes its invoices this way.
