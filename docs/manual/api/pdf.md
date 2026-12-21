# pdf

```rust
use perox_ui::pdf::{Align, Color, Document, Font, FontError, Page, mm};
```

PDF documents made in Rust: invoices, reports, tickets, labels, certificates. Text is set in real fonts, so it can be selected, copied and searched, in any script the font covers. Pages can also have lines, boxes, rounded boxes, pictures and links, at any page size. There's nothing to install: the writer is part of perox-ui, with Noto Sans regular and bold built in.

```rust
let mut doc = Document::new("Invoice 2026-014");
let mut page = Page::a4();
page.text(50.0, 60.0, Font::Bold, 24.0, Color::BLACK, "Invoice");
page.rect(50.0, 80.0, 495.0, 1.0, Some(Color::rgb(0xe5, 0xe7, 0xeb)), None);
doc.add(page);
doc.save("invoice.pdf")?;
```

## Coordinates

- Positions and sizes are in **points**, 1/72 inch. `mm(v)` converts millimetres: `mm(20.0)` is about 56.7 points.
- They're measured from the page's **top left**, `y` going down, as in a window. (PDF itself counts from the bottom; the writer turns them round.)
- A text's `y` is its **baseline**, the line the letters sit on. To put 12-point text in a box whose top is at `t`, use a baseline of about `t + 12.0 * 0.8`.

An A4 page is 595 × 842 points; US Letter is 612 × 792.

## Document

A document holds pages and the fonts they use.

| | |
|---|---|
| `Document::new(title) -> Document` | A document; `title` shows in the viewer's title bar and properties |
| `doc.set_author(author)` | Who made it (in the document's properties) |
| `doc.add_font(bytes) -> Result<Font, FontError>` | Adds a TrueType font (a `.ttf` with outlines) and returns the `Font` to set text in |
| `doc.add(page)` | Adds a page at the end |
| `doc.pages() -> usize` | How many pages there are |
| `doc.text_width(font, size, text) -> f32` | How wide `text` is in `font` at `size`, in points |
| `doc.wrap(font, size, width, text) -> Vec<String>` | `text` broken into lines no wider than `width`, at spaces. A word too long for a line is broken where it must be; `\n` starts a new paragraph |
| `doc.to_bytes() -> Vec<u8>` | The PDF file |
| `doc.save(path) -> std::io::Result<()>` | Writes the file |

`text_width` and `wrap` are what layouts that depend on text need: right-aligning totals, sizing a column, starting a new page when the next paragraph wouldn't fit.

## Fonts

```rust
pub enum Font {
    Regular,       // Noto Sans
    Bold,          // Noto Sans Bold
    Added(usize),  // from Document::add_font
}
```

Noto Sans covers Latin, Greek and Cyrillic. For other scripts, add a font that has them (Noto Sans CJK for Chinese, Japanese and Korean; Noto Sans Devanagari for Hindi; and so on):

```rust
let hindi = doc.add_font(std::fs::read("NotoSansDevanagari-Regular.ttf")?)?;
page.text(50.0, 100.0, hindi, 14.0, Color::BLACK, "नमस्ते");
```

`add_font` fails with `FontError` ("not a TrueType font with outlines (glyf)") for files that aren't: OpenType fonts with CFF outlines (many `.otf` files) and bitmap fonts. Most `.ttf` files work.

Only the characters you use are kept in the file, so fonts barely add to its size: a one-page invoice is a few tens of kilobytes. A character the font doesn't have shows as its blank box.

## Page

| | |
|---|---|
| `Page::a4() -> Page` | A4 portrait, 210 × 297 mm |
| `Page::letter() -> Page` | US Letter portrait, 8.5 × 11 in |
| `Page::new(width, height) -> Page` | Any size, in points: `Page::new(mm(100.0), mm(150.0))` for a 100 × 150 mm label. Swap the two for landscape |

What's drawn on a page goes in the order you draw it: later things on top.

### Text

```rust
pub fn text(&mut self, x: f32, y: f32, font: Font, size: f32, color: Color, text: &str)
```

One line of text, its baseline at `y`, starting at `x`. It doesn't wrap: a line too long runs off the page.

```rust
pub fn text_aligned(&mut self, doc: &Document, x: f32, y: f32, align: Align,
                    font: Font, size: f32, color: Color, text: &str)
```

One line placed by `align` at `x`: `Align::Left` starts there, `Align::Center` is centred on it, `Align::Right` ends there. It measures the text with `doc`'s fonts, so it takes the document. Use `Align::Right` for columns of figures.

```rust
pub fn paragraph(&mut self, doc: &Document, x: f32, y: f32, width: f32, font: Font,
                 size: f32, line_height: f32, color: Color, text: &str) -> f32
```

Text wrapped at word breaks to `width`, the first baseline at `y`, lines `line_height` apart, a new paragraph at each `\n`. It returns the baseline after the last line, so the next thing can go under it:

```rust
let mut y = 120.0;
y = page.paragraph(&doc, 50.0, y, 495.0, Font::Regular, 11.0, 15.0, Color::BLACK, &notes);
y += 10.0;
page.text(50.0, y, Font::Bold, 11.0, Color::BLACK, "Thank you!");
```

### Shapes

| | |
|---|---|
| `page.rect(x, y, w, h, fill, stroke)` | A box, `x`, `y` its top left. `fill: Option<Color>`, `stroke: Option<(Color, f32)>` (colour and line width); either or both |
| `page.rounded_rect(x, y, w, h, radius, fill, stroke)` | A box with rounded corners |
| `page.line(x1, y1, x2, y2, color, width)` | A straight line |

```rust
// A light grey band with a thin border: a table's header row.
page.rect(50.0, 150.0, 495.0, 22.0, Some(Color::rgb(243, 244, 246)), Some((Color::rgb(209, 213, 219), 0.5)));
// A rule under it.
page.line(50.0, 172.0, 545.0, 172.0, Color::rgb(17, 24, 39), 1.0);
```

### Pictures and links

| | |
|---|---|
| `page.image(x, y, w, h, &picture)` | A picture (an `image::RgbaImage`, transparency kept) stretched to `w` × `h` at `x`, `y` (top left). For a logo: `perox_ui::image::open(path)?.to_rgba8()` |
| `page.link(x, y, w, h, url)` | Makes an area a link to `url`: a web page, or `mailto:` for e-mail. Draw the text or button there yourself |

Keep a picture's proportions by working out one side from the other: `h = w * img.height() as f32 / img.width() as f32`.

## Color

```rust
pub struct Color(pub u8, pub u8, pub u8);
```

| | |
|---|---|
| `Color::rgb(r, g, b)` | A colour, 0–255 per channel (`Color(r, g, b)` is the same) |
| `Color::BLACK`, `Color::WHITE` | The two you use most |
| `Color::from_slint(c)` | From a Slint colour (its alpha is ignored), to match the app's own colours |

## Align

```rust
pub enum Align { Left, Center, Right }
```

Where a line goes relative to its `x`, for `text_aligned`.

## FontError

What `add_font` returns when the bytes aren't a TrueType font with outlines. It implements `std::error::Error`, so `?` passes it on in a function returning `Box<dyn Error>`, and it displays as "not a TrueType font with outlines (glyf)".

## A whole invoice

```rust
use perox_ui::pdf::{Align, Color, Document, Font, Page};

fn invoice(path: &std::path::Path, lines: &[(&str, f64)]) -> std::io::Result<()> {
    let mut doc = Document::new("Invoice 2026-014");
    doc.set_author("Studio Nord");
    let mut page = Page::a4();
    let grey = Color::rgb(107, 114, 128);
    page.text(50.0, 70.0, Font::Bold, 26.0, Color::BLACK, "Invoice");
    page.text_aligned(&doc, 545.0, 70.0, Align::Right, Font::Regular, 11.0, grey, "No. 2026-014");
    let mut y = 130.0;
    page.rect(50.0, y - 15.0, 495.0, 22.0, Some(Color::rgb(243, 244, 246)), None);
    page.text(58.0, y, Font::Bold, 11.0, Color::BLACK, "Item");
    page.text_aligned(&doc, 537.0, y, Align::Right, Font::Bold, 11.0, Color::BLACK, "Amount");
    let mut total = 0.0;
    for (what, amount) in lines {
        y += 24.0;
        page.text(58.0, y, Font::Regular, 11.0, Color::BLACK, what);
        page.text_aligned(&doc, 537.0, y, Align::Right, Font::Regular, 11.0, Color::BLACK, &format!("{amount:.2}"));
        total += amount;
    }
    y += 14.0;
    page.line(50.0, y, 545.0, y, Color::BLACK, 0.75);
    y += 22.0;
    page.text_aligned(&doc, 537.0, y, Align::Right, Font::Bold, 13.0, Color::BLACK, &format!("Total {total:.2}"));
    doc.add(page);
    doc.save(path)
}
```

For more pages, keep `y` as you go. When the next row wouldn't fit (`y > 842.0 - 60.0` on A4), `doc.add` the page, start a new one and draw the header row again.

## Showing and printing it

Save to a file, then hand it to the system: `perox_ui::system::open(&path)` opens it in the PDF viewer, and `perox_ui::system::print(&path)` sends it to the printer (see [system](system.md)). Ask where to save with [`files::save`](files.md).

The **Time & Invoices** sample (`examples/time-invoices`) makes its invoices this way, with a logo, the client's address and page breaks.
