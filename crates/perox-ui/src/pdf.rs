//! PDF documents made in Rust: invoices, reports, tickets, labels. Text in real fonts
//! (selectable and searchable, any script the font covers), lines, boxes and pictures,
//! on pages of any size.
//!
//! ```no_run
//! use perox_ui::pdf::{Color, Document, Font, Page};
//!
//! let mut doc = Document::new("Invoice 2026-014");
//! let mut page = Page::a4();
//! page.text(50.0, 60.0, Font::Bold, 24.0, Color::BLACK, "Invoice");
//! page.rect(50.0, 80.0, 495.0, 1.0, Some(Color::rgb(0xe5, 0xe7, 0xeb)), None);
//! doc.add(page);
//! doc.save("invoice.pdf").unwrap();
//! ```
//!
//! Positions are in points (1/72 inch; [`mm`] converts) from the page's top left, and a
//! text's `y` is its baseline. Noto Sans (regular and bold, SIL Open Font Licence) comes
//! built in; [`Document::add_font`] takes any TrueType font. Only the characters used are
//! kept in the file.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

const NOTO_REGULAR: &[u8] = include_bytes!("../fonts/NotoSans-Regular.ttf");
const NOTO_BOLD: &[u8] = include_bytes!("../fonts/NotoSans-Bold.ttf");

/// Millimetres in points.
pub fn mm(v: f32) -> f32 {
    v * 72.0 / 25.4
}

/// A colour, 0-255 per channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(pub u8, pub u8, pub u8);

impl Color {
    pub const BLACK: Color = Color(0, 0, 0);
    pub const WHITE: Color = Color(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self(r, g, b)
    }

    /// From a Slint colour (its alpha is ignored).
    pub fn from_slint(c: slint::Color) -> Self {
        Self(c.red(), c.green(), c.blue())
    }

    fn ops(self) -> String {
        let f = |v: u8| fmt(v as f32 / 255.0);
        format!("{} {} {}", f(self.0), f(self.1), f(self.2))
    }
}

/// A font: the built-in ones, or one added with [`Document::add_font`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Font {
    Regular,
    Bold,
    /// From [`Document::add_font`].
    Added(usize),
}

impl Font {
    fn index(self) -> usize {
        match self {
            Font::Regular => 0,
            Font::Bold => 1,
            Font::Added(i) => 2 + i,
        }
    }
}

/// Where a text goes relative to its `x`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone)]
enum Op {
    Text {
        x: f32,
        y: f32,
        font: Font,
        size: f32,
        color: Color,
        text: String,
    },
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: Option<Color>,
        stroke: Option<(Color, f32)>,
        radius: f32,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: Color,
        width: f32,
    },
    Image {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        index: usize,
    },
    Link {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        url: String,
    },
}

/// One page: what's drawn on it, in order.
#[derive(Debug, Clone)]
pub struct Page {
    pub width: f32,
    pub height: f32,
    ops: Vec<Op>,
    images: Vec<image::RgbaImage>,
}

impl Page {
    /// A page `width` by `height` points.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            ops: Vec::new(),
            images: Vec::new(),
        }
    }

    /// A4 portrait: 210 by 297 mm.
    pub fn a4() -> Self {
        Self::new(595.28, 841.89)
    }

    /// US Letter portrait: 8.5 by 11 inches.
    pub fn letter() -> Self {
        Self::new(612.0, 792.0)
    }

    /// A line of text with its baseline at `y`, starting at `x`.
    pub fn text(&mut self, x: f32, y: f32, font: Font, size: f32, color: Color, text: &str) {
        self.ops.push(Op::Text {
            x,
            y,
            font,
            size,
            color,
            text: text.replace(['\n', '\r', '\t'], " "),
        });
    }

    /// A line of text placed by `align` at `x` (its width measured in `doc`'s fonts).
    #[allow(clippy::too_many_arguments)]
    pub fn text_aligned(
        &mut self,
        doc: &Document,
        x: f32,
        y: f32,
        align: Align,
        font: Font,
        size: f32,
        color: Color,
        text: &str,
    ) {
        let w = doc.text_width(font, size, text);
        let x = match align {
            Align::Left => x,
            Align::Center => x - w / 2.0,
            Align::Right => x - w,
        };
        self.text(x, y, font, size, color, text);
    }

    /// Text wrapped at word breaks to `width`, the first baseline at `y`, lines
    /// `line_height` apart (paragraphs at `\n`). Returns the baseline after the last line.
    #[allow(clippy::too_many_arguments)]
    pub fn paragraph(
        &mut self,
        doc: &Document,
        x: f32,
        y: f32,
        width: f32,
        font: Font,
        size: f32,
        line_height: f32,
        color: Color,
        text: &str,
    ) -> f32 {
        let mut y = y;
        for line in doc.wrap(font, size, width, text) {
            self.text(x, y, font, size, color, &line);
            y += line_height;
        }
        y
    }

    /// A box at `x`, `y` (its top left), filled and/or outlined (colour, line width).
    pub fn rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: Option<Color>,
        stroke: Option<(Color, f32)>,
    ) {
        self.rounded_rect(x, y, w, h, 0.0, fill, stroke);
    }

    /// A box with corners rounded by `radius`.
    #[allow(clippy::too_many_arguments)]
    pub fn rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        fill: Option<Color>,
        stroke: Option<(Color, f32)>,
    ) {
        self.ops.push(Op::Rect {
            x,
            y,
            w,
            h,
            fill,
            stroke,
            radius: radius.min(w / 2.0).min(h / 2.0).max(0.0),
        });
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, color: Color, width: f32) {
        self.ops.push(Op::Line {
            x1,
            y1,
            x2,
            y2,
            color,
            width,
        });
    }

    /// A picture (with its transparency) stretched to `w` by `h` at `x`, `y` (top left).
    pub fn image(&mut self, x: f32, y: f32, w: f32, h: f32, picture: &image::RgbaImage) {
        self.images.push(picture.clone());
        self.ops.push(Op::Image {
            x,
            y,
            w,
            h,
            index: self.images.len() - 1,
        });
    }

    /// Makes the area a link to `url` (a web page or `mailto:`).
    pub fn link(&mut self, x: f32, y: f32, w: f32, h: f32, url: &str) {
        self.ops.push(Op::Link {
            x,
            y,
            w,
            h,
            url: url.to_owned(),
        });
    }
}

#[derive(Debug)]
struct FontData {
    bytes: std::borrow::Cow<'static, [u8]>,
    name: String,
    units: f32,
}

/// A PDF document: pages and the fonts they use.
#[derive(Debug)]
pub struct Document {
    title: String,
    author: String,
    fonts: Vec<FontData>,
    pages: Vec<Page>,
}

/// Why a font couldn't be added.
#[derive(Debug)]
pub struct FontError;

impl std::fmt::Display for FontError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("not a TrueType font with outlines (glyf)")
    }
}

impl std::error::Error for FontError {}

impl Document {
    pub fn new(title: &str) -> Self {
        let builtin = |bytes: &'static [u8], name: &str| FontData {
            bytes: std::borrow::Cow::Borrowed(bytes),
            name: name.to_owned(),
            units: ttf_parser::Face::parse(bytes, 0)
                .map(|f| f.units_per_em() as f32)
                .unwrap_or(1000.0),
        };
        Self {
            title: title.to_owned(),
            author: String::new(),
            fonts: vec![
                builtin(NOTO_REGULAR, "NotoSans-Regular"),
                builtin(NOTO_BOLD, "NotoSans-Bold"),
            ],
            pages: Vec::new(),
        }
    }

    /// Who made it (shown in the viewer's document properties).
    pub fn set_author(&mut self, author: &str) {
        self.author = author.to_owned();
    }

    /// Adds a TrueType font (a `.ttf` with outlines) for text in it.
    pub fn add_font(&mut self, bytes: Vec<u8>) -> Result<Font, FontError> {
        let face = ttf_parser::Face::parse(&bytes, 0).map_err(|_| FontError)?;
        if face
            .raw_face()
            .table(ttf_parser::Tag::from_bytes(b"glyf"))
            .is_none()
        {
            return Err(FontError);
        }
        let name = face
            .names()
            .into_iter()
            .find(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
            .and_then(|n| n.to_string())
            .unwrap_or_else(|| format!("Font{}", self.fonts.len()));
        let units = face.units_per_em() as f32;
        self.fonts.push(FontData {
            bytes: std::borrow::Cow::Owned(bytes),
            name: name.replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', ""),
            units,
        });
        Ok(Font::Added(self.fonts.len() - 3))
    }

    pub fn add(&mut self, page: Page) {
        self.pages.push(page);
    }

    pub fn pages(&self) -> usize {
        self.pages.len()
    }

    /// How wide `text` is in `font` at `size`, in points.
    pub fn text_width(&self, font: Font, size: f32, text: &str) -> f32 {
        let Some(f) = self.fonts.get(font.index()) else {
            return 0.0;
        };
        let Ok(face) = ttf_parser::Face::parse(&f.bytes, 0) else {
            return 0.0;
        };
        let units: u32 = text
            .chars()
            .map(|c| {
                let g = face.glyph_index(c).unwrap_or(ttf_parser::GlyphId(0));
                face.glyph_hor_advance(g).unwrap_or(0) as u32
            })
            .sum();
        units as f32 * size / f.units
    }

    /// `text` broken into lines no wider than `width` (at spaces; a word too long for a
    /// line is broken where it must be). `\n` starts a new paragraph.
    pub fn wrap(&self, font: Font, size: f32, width: f32, text: &str) -> Vec<String> {
        let mut out = Vec::new();
        for para in text.split('\n') {
            let mut line = String::new();
            for word in para.split(' ') {
                let tried = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if self.text_width(font, size, &tried) <= width || line.is_empty() {
                    line = tried;
                } else {
                    out.push(std::mem::take(&mut line));
                    line = word.to_owned();
                }
                // A word longer than the line: break it.
                while self.text_width(font, size, &line) > width && line.chars().count() > 1 {
                    let mut cut = String::new();
                    for c in line.chars() {
                        cut.push(c);
                        if self.text_width(font, size, &cut) > width {
                            cut.pop();
                            break;
                        }
                    }
                    if cut.is_empty() {
                        break;
                    }
                    let rest = line[cut.len()..].to_owned();
                    out.push(cut);
                    line = rest;
                }
            }
            out.push(line);
        }
        out
    }

    /// The PDF file.
    pub fn to_bytes(&self) -> Vec<u8> {
        Writer::default().document(self)
    }

    pub fn save(&self, path: impl AsRef<std::path::Path>) -> std::io::Result<()> {
        std::fs::write(path, self.to_bytes())
    }
}

/// A number as PDF writes it: up to three decimals, no trailing zeros.
fn fmt(v: f32) -> String {
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn pdf_string(s: &str) -> String {
    // UTF-16BE with a byte-order mark, as hex: any text.
    let mut out = String::from("<FEFF");
    for u in s.encode_utf16() {
        let _ = write!(out, "{u:04X}");
    }
    out.push('>');
    out
}

fn deflate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

#[derive(Default)]
struct Writer {
    out: Vec<u8>,
    offsets: Vec<usize>,
}

impl Writer {
    /// Reserves an object number.
    fn reserve(&mut self) -> usize {
        self.offsets.push(0);
        self.offsets.len()
    }

    fn object(&mut self, id: usize, body: &str) {
        self.offsets[id - 1] = self.out.len();
        self.out
            .extend_from_slice(format!("{id} 0 obj\n{body}\nendobj\n").as_bytes());
    }

    fn stream(&mut self, id: usize, dict: &str, data: &[u8], compress: bool) {
        self.offsets[id - 1] = self.out.len();
        let (data, filter) = if compress {
            (deflate(data), " /Filter /FlateDecode")
        } else {
            (data.to_vec(), "")
        };
        self.out.extend_from_slice(
            format!(
                "{id} 0 obj\n<< {dict}{filter} /Length {} >>\nstream\n",
                data.len()
            )
            .as_bytes(),
        );
        self.out.extend_from_slice(&data);
        self.out.extend_from_slice(b"\nendstream\nendobj\n");
    }

    fn document(mut self, doc: &Document) -> Vec<u8> {
        self.out.extend_from_slice(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n");
        let catalog = self.reserve();
        let pages_id = self.reserve();
        let info = self.reserve();

        // The glyphs each font needs, by character.
        let mut used: BTreeMap<usize, BTreeMap<char, u16>> = BTreeMap::new();
        for p in &doc.pages {
            for op in &p.ops {
                if let Op::Text { font, text, .. } = op {
                    let i = font.index();
                    let Some(f) = doc.fonts.get(i) else { continue };
                    let Ok(face) = ttf_parser::Face::parse(&f.bytes, 0) else {
                        continue;
                    };
                    let m = used.entry(i).or_default();
                    for c in text.chars() {
                        m.entry(c)
                            .or_insert_with(|| face.glyph_index(c).map_or(0, |g| g.0));
                    }
                }
            }
        }
        let font_ids: BTreeMap<usize, usize> = used.keys().map(|&i| (i, self.reserve())).collect();

        let mut page_ids = Vec::new();
        for page in &doc.pages {
            let id = self.reserve();
            page_ids.push(id);
            let content = self.reserve();
            let mut images = Vec::new();
            for img in &page.images {
                let id = self.reserve();
                let mask = self.reserve();
                images.push(id);
                let (w, h) = img.dimensions();
                let mut rgb = Vec::with_capacity((w * h * 3) as usize);
                let mut alpha = Vec::with_capacity((w * h) as usize);
                for p in img.pixels() {
                    rgb.extend_from_slice(&p.0[..3]);
                    alpha.push(p.0[3]);
                }
                self.stream(
                    mask,
                    &format!(
                        "/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceGray /BitsPerComponent 8"
                    ),
                    &alpha,
                    true,
                );
                self.stream(
                    id,
                    &format!(
                        "/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask {mask} 0 R"
                    ),
                    &rgb,
                    true,
                );
            }
            let mut annots = Vec::new();
            let ops = self.page_ops(doc, page, &used, &mut annots);
            self.stream(content, "", ops.as_bytes(), true);
            let annot_ids: Vec<String> = annots
                .iter()
                .map(|a| {
                    let id = self.reserve();
                    self.object(id, a);
                    format!("{id} 0 R")
                })
                .collect();
            let fonts: String = font_ids
                .iter()
                .map(|(i, id)| format!("/F{i} {id} 0 R "))
                .collect();
            let xobjects: String = images
                .iter()
                .enumerate()
                .map(|(i, id)| format!("/Im{i} {id} 0 R "))
                .collect();
            self.object(
                id,
                &format!(
                    "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {} {}] /Contents {content} 0 R /Resources << /Font << {fonts}>> /XObject << {xobjects}>> >> /Annots [{}] >>",
                    fmt(page.width),
                    fmt(page.height),
                    annot_ids.join(" ")
                ),
            );
        }

        for (&i, &id) in &font_ids {
            self.font(id, &doc.fonts[i], &used[&i]);
        }

        let kids: Vec<String> = page_ids.iter().map(|id| format!("{id} 0 R")).collect();
        self.object(
            pages_id,
            &format!(
                "<< /Type /Pages /Kids [{}] /Count {} >>",
                kids.join(" "),
                page_ids.len()
            ),
        );
        self.object(
            catalog,
            &format!("<< /Type /Catalog /Pages {pages_id} 0 R >>"),
        );
        let mut info_dict = format!(
            "<< /Title {} /Producer {}",
            pdf_string(&doc.title),
            pdf_string("PeroxIDE perox-ui")
        );
        if !doc.author.is_empty() {
            let _ = write!(info_dict, " /Author {}", pdf_string(&doc.author));
        }
        info_dict.push_str(" >>");
        self.object(info, &info_dict);

        let xref = self.out.len();
        let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", self.offsets.len() + 1);
        for o in &self.offsets {
            let _ = writeln!(tail, "{o:010} 00000 n ");
        }
        let _ = write!(
            tail,
            "trailer\n<< /Size {} /Root {catalog} 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            self.offsets.len() + 1
        );
        self.out.extend_from_slice(tail.as_bytes());
        self.out
    }

    fn page_ops(
        &self,
        doc: &Document,
        page: &Page,
        used: &BTreeMap<usize, BTreeMap<char, u16>>,
        annots: &mut Vec<String>,
    ) -> String {
        let h = page.height;
        let mut s = String::new();
        for op in &page.ops {
            match op {
                Op::Text {
                    x,
                    y,
                    font,
                    size,
                    color,
                    text,
                } => {
                    let i = font.index();
                    let Some(map) = used.get(&i) else { continue };
                    if doc.fonts.get(i).is_none() {
                        continue;
                    }
                    let mut hex = String::new();
                    for c in text.chars() {
                        let _ = write!(hex, "{:04X}", map.get(&c).copied().unwrap_or(0));
                    }
                    let _ = writeln!(
                        s,
                        "BT {} rg /F{i} {} Tf {} {} Td <{hex}> Tj ET",
                        color.ops(),
                        fmt(*size),
                        fmt(*x),
                        fmt(h - y)
                    );
                }
                Op::Rect {
                    x,
                    y,
                    w,
                    h: rh,
                    fill,
                    stroke,
                    radius,
                } => {
                    if fill.is_none() && stroke.is_none() {
                        continue;
                    }
                    s.push_str("q ");
                    if let Some(c) = fill {
                        let _ = write!(s, "{} rg ", c.ops());
                    }
                    if let Some((c, w)) = stroke {
                        let _ = write!(s, "{} RG {} w ", c.ops(), fmt(*w));
                    }
                    let (x0, y0) = (*x, h - y - rh);
                    if *radius > 0.0 {
                        // Corners as Bézier quarter circles.
                        let (r, k) = (*radius, *radius * 0.5523);
                        let (x1, y1) = (x0 + w, y0 + rh);
                        let p = |s: &mut String, a: f32, b: f32, cmd: &str| {
                            let _ = write!(s, "{} {} {cmd} ", fmt(a), fmt(b));
                        };
                        p(&mut s, x0 + r, y0, "m");
                        p(&mut s, x1 - r, y0, "l");
                        let _ = write!(
                            s,
                            "{} {} {} {} {} {} c ",
                            fmt(x1 - r + k),
                            fmt(y0),
                            fmt(x1),
                            fmt(y0 + r - k),
                            fmt(x1),
                            fmt(y0 + r)
                        );
                        p(&mut s, x1, y1 - r, "l");
                        let _ = write!(
                            s,
                            "{} {} {} {} {} {} c ",
                            fmt(x1),
                            fmt(y1 - r + k),
                            fmt(x1 - r + k),
                            fmt(y1),
                            fmt(x1 - r),
                            fmt(y1)
                        );
                        p(&mut s, x0 + r, y1, "l");
                        let _ = write!(
                            s,
                            "{} {} {} {} {} {} c ",
                            fmt(x0 + r - k),
                            fmt(y1),
                            fmt(x0),
                            fmt(y1 - r + k),
                            fmt(x0),
                            fmt(y1 - r)
                        );
                        p(&mut s, x0, y0 + r, "l");
                        let _ = write!(
                            s,
                            "{} {} {} {} {} {} c h ",
                            fmt(x0),
                            fmt(y0 + r - k),
                            fmt(x0 + r - k),
                            fmt(y0),
                            fmt(x0 + r),
                            fmt(y0)
                        );
                    } else {
                        let _ = write!(s, "{} {} {} {} re ", fmt(x0), fmt(y0), fmt(*w), fmt(*rh));
                    }
                    s.push_str(match (fill.is_some(), stroke.is_some()) {
                        (true, true) => "B Q\n",
                        (true, false) => "f Q\n",
                        _ => "S Q\n",
                    });
                }
                Op::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    color,
                    width,
                } => {
                    let _ = writeln!(
                        s,
                        "q {} RG {} w {} {} m {} {} l S Q",
                        color.ops(),
                        fmt(*width),
                        fmt(*x1),
                        fmt(h - y1),
                        fmt(*x2),
                        fmt(h - y2)
                    );
                }
                Op::Image {
                    x,
                    y,
                    w,
                    h: ih,
                    index,
                } => {
                    let _ = writeln!(
                        s,
                        "q {} 0 0 {} {} {} cm /Im{index} Do Q",
                        fmt(*w),
                        fmt(*ih),
                        fmt(*x),
                        fmt(h - y - ih)
                    );
                }
                Op::Link {
                    x,
                    y,
                    w,
                    h: lh,
                    url,
                } => {
                    let uri: String = url
                        .chars()
                        .filter(|c| c.is_ascii() && !c.is_ascii_control())
                        .flat_map(|c| match c {
                            '(' | ')' | '\\' => vec!['\\', c],
                            c => vec![c],
                        })
                        .collect();
                    annots.push(format!(
                        "<< /Type /Annot /Subtype /Link /Rect [{} {} {} {}] /Border [0 0 0] /A << /S /URI /URI ({uri}) >> >>",
                        fmt(*x),
                        fmt(h - y - lh),
                        fmt(x + w),
                        fmt(h - y)
                    ));
                }
            }
        }
        s
    }

    /// A Type 0 font with its TrueType outlines (only the glyphs used), widths and the
    /// text each glyph is (so the PDF's text can be copied and searched).
    fn font(&mut self, id: usize, f: &FontData, used: &BTreeMap<char, u16>) {
        let Ok(face) = ttf_parser::Face::parse(&f.bytes, 0) else {
            return;
        };
        let scale = 1000.0 / f.units;
        let glyphs: BTreeSet<u16> = used.values().copied().chain([0]).collect();
        let program = subset(&f.bytes, &glyphs).unwrap_or_else(|| f.bytes.to_vec());
        // A tag from the glyphs used: different subsets get different names.
        let mut hash: u32 = 2166136261;
        for g in &glyphs {
            hash = (hash ^ *g as u32).wrapping_mul(16777619);
        }
        let tag: String = (0..6)
            .map(|i| (b'A' + ((hash >> (i * 5)) % 26) as u8) as char)
            .collect();
        let name = format!("{tag}+{}", f.name);

        let descendant = self.reserve();
        let descriptor = self.reserve();
        let file = self.reserve();
        let to_unicode = self.reserve();

        self.stream(file, &format!("/Length1 {}", program.len()), &program, true);
        let bbox = face.global_bounding_box();
        let cap = face.capital_height().unwrap_or((f.units * 0.7) as i16);
        self.object(
            descriptor,
            &format!(
                "<< /Type /FontDescriptor /FontName /{name} /Flags 32 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {file} 0 R >>",
                fmt(bbox.x_min as f32 * scale),
                fmt(bbox.y_min as f32 * scale),
                fmt(bbox.x_max as f32 * scale),
                fmt(bbox.y_max as f32 * scale),
                fmt(face.ascender() as f32 * scale),
                fmt(face.descender() as f32 * scale),
                fmt(cap as f32 * scale),
            ),
        );
        let widths: String = glyphs
            .iter()
            .map(|&g| {
                let w = face.glyph_hor_advance(ttf_parser::GlyphId(g)).unwrap_or(0);
                format!("{g} [{}]", fmt(w as f32 * scale))
            })
            .collect::<Vec<_>>()
            .join(" ");
        self.object(
            descendant,
            &format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {descriptor} 0 R /W [{widths}] /CIDToGIDMap /Identity >>"
            ),
        );
        let mut cmap = String::from(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
        );
        let pairs: Vec<(u16, char)> = used
            .iter()
            .filter(|(_, g)| **g != 0)
            .map(|(c, g)| (*g, *c))
            .collect();
        for chunk in pairs.chunks(100) {
            let _ = writeln!(cmap, "{} beginbfchar", chunk.len());
            for (g, c) in chunk {
                let mut u = String::new();
                for unit in c.encode_utf16(&mut [0u16; 2]) {
                    let _ = write!(u, "{unit:04X}");
                }
                let _ = writeln!(cmap, "<{g:04X}> <{u}>");
            }
            cmap.push_str("endbfchar\n");
        }
        cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        self.stream(to_unicode, "", cmap.as_bytes(), true);
        self.object(
            id,
            &format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{descendant} 0 R] /ToUnicode {to_unicode} 0 R >>"
            ),
        );
    }
}

fn be16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// A TrueType font with only the outlines of `keep` (and the glyphs they're made of):
/// the others are left empty, so glyph numbers don't change. The tables a PDF viewer
/// needs, and nothing else.
fn subset(font: &[u8], keep: &BTreeSet<u16>) -> Option<Vec<u8>> {
    let n = be16(font, 4)? as usize;
    let mut tables: BTreeMap<[u8; 4], &[u8]> = BTreeMap::new();
    for i in 0..n {
        let rec = 12 + i * 16;
        let tag: [u8; 4] = font.get(rec..rec + 4)?.try_into().ok()?;
        let off = be32(font, rec + 8)? as usize;
        let len = be32(font, rec + 12)? as usize;
        tables.insert(tag, font.get(off..off + len)?);
    }
    let head = *tables.get(b"head")?;
    let maxp = *tables.get(b"maxp")?;
    let loca = *tables.get(b"loca")?;
    let glyf = *tables.get(b"glyf")?;
    let long = be16(head, 50)? == 1;
    let count = be16(maxp, 4)? as usize;
    let offset = |g: usize| -> Option<usize> {
        if long {
            be32(loca, g * 4).map(|v| v as usize)
        } else {
            be16(loca, g * 2).map(|v| v as usize * 2)
        }
    };
    // The glyphs to keep, with the parts composite ones are made of.
    let mut keep: BTreeSet<u16> = keep
        .iter()
        .copied()
        .filter(|&g| (g as usize) < count)
        .collect();
    let mut todo: Vec<u16> = keep.iter().copied().collect();
    while let Some(g) = todo.pop() {
        let (a, b) = (offset(g as usize)?, offset(g as usize + 1)?);
        let data = glyf.get(a..b)?;
        if data.len() < 10 || (be16(data, 0)? as i16) >= 0 {
            continue;
        }
        let mut at = 10;
        loop {
            let flags = be16(data, at)?;
            let part = be16(data, at + 2)?;
            if keep.insert(part) {
                todo.push(part);
            }
            at += 4 + if flags & 1 != 0 { 4 } else { 2 };
            at += if flags & 8 != 0 {
                2
            } else if flags & 0x40 != 0 {
                4
            } else if flags & 0x80 != 0 {
                8
            } else {
                0
            };
            if flags & 0x20 == 0 {
                break;
            }
        }
    }
    let mut new_glyf = Vec::new();
    let mut new_loca = Vec::with_capacity((count + 1) * 4);
    for g in 0..count {
        new_loca.extend_from_slice(&(new_glyf.len() as u32).to_be_bytes());
        if keep.contains(&(g as u16)) {
            new_glyf.extend_from_slice(glyf.get(offset(g)?..offset(g + 1)?)?);
            while new_glyf.len() % 4 != 0 {
                new_glyf.push(0);
            }
        }
    }
    new_loca.extend_from_slice(&(new_glyf.len() as u32).to_be_bytes());
    let mut new_head = head.to_vec();
    new_head[50..52].copy_from_slice(&1u16.to_be_bytes());
    new_head[8..12].copy_from_slice(&[0; 4]);

    let mut out_tables: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    for (tag, data) in &tables {
        let data = match tag {
            b"glyf" => new_glyf.clone(),
            b"loca" => new_loca.clone(),
            b"head" => new_head.clone(),
            b"hhea" | b"hmtx" | b"maxp" | b"cvt " | b"fpgm" | b"prep" | b"cmap" | b"OS/2" => {
                data.to_vec()
            }
            _ => continue,
        };
        out_tables.push((*tag, data));
    }
    let num = out_tables.len() as u16;
    let mut sel = 0u16;
    while (1u16 << (sel + 1)) <= num {
        sel += 1;
    }
    let range = (1u16 << sel) * 16;
    let mut out = Vec::new();
    out.extend_from_slice(&0x00010000u32.to_be_bytes());
    out.extend_from_slice(&num.to_be_bytes());
    out.extend_from_slice(&range.to_be_bytes());
    out.extend_from_slice(&sel.to_be_bytes());
    out.extend_from_slice(&(num * 16 - range).to_be_bytes());
    let checksum = |d: &[u8]| -> u32 {
        d.chunks(4).fold(0u32, |s, c| {
            let mut w = [0u8; 4];
            w[..c.len()].copy_from_slice(c);
            s.wrapping_add(u32::from_be_bytes(w))
        })
    };
    let mut at = 12 + out_tables.len() * 16;
    let mut body = Vec::new();
    let mut head_at = None;
    for (tag, data) in &out_tables {
        out.extend_from_slice(tag);
        out.extend_from_slice(&checksum(data).to_be_bytes());
        out.extend_from_slice(&(at as u32).to_be_bytes());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        if tag == b"head" {
            head_at = Some(12 + out_tables.len() * 16 + body.len());
        }
        body.extend_from_slice(data);
        while body.len() % 4 != 0 {
            body.push(0);
        }
        at = 12 + out_tables.len() * 16 + body.len();
    }
    out.extend_from_slice(&body);
    if let Some(h) = head_at {
        let adjust = 0xB1B0AFBAu32.wrapping_sub(checksum(&out));
        out[h + 8..h + 12].copy_from_slice(&adjust.to_be_bytes());
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Document {
        let mut doc = Document::new("Invoice 2026-014");
        doc.set_author("Studio Nine");
        let mut page = Page::a4();
        page.text(50.0, 60.0, Font::Bold, 24.0, Color::BLACK, "Invoice");
        page.text(
            50.0,
            90.0,
            Font::Regular,
            11.0,
            Color::rgb(80, 80, 80),
            "Total ₹12,400 · €98.50 · Привет",
        );
        page.rounded_rect(
            50.0,
            100.0,
            200.0,
            40.0,
            8.0,
            Some(Color::rgb(240, 240, 250)),
            Some((Color::BLACK, 0.5)),
        );
        page.line(50.0, 150.0, 545.0, 150.0, Color::BLACK, 0.5);
        page.image(
            400.0,
            40.0,
            40.0,
            40.0,
            &image::RgbaImage::from_pixel(4, 4, image::Rgba([200, 0, 0, 128])),
        );
        page.link(50.0, 160.0, 100.0, 12.0, "https://example.com/pay?x=(1)");
        doc.add(page);
        doc
    }

    #[test]
    #[ignore]
    fn write_sample() {
        let path = std::env::var("PEROX_PDF_OUT").unwrap_or_else(|_| "sample.pdf".into());
        sample().save(path).unwrap();
    }

    #[test]
    fn a_document_is_a_pdf() {
        let bytes = sample().to_bytes();
        assert!(bytes.starts_with(b"%PDF-1.7"));
        assert!(bytes.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/Type /Page "));
        assert!(text.contains("/Subtype /Link"));
        assert!(text.contains("(https://example.com/pay?x=\\(1\\))"));
        // Every object the cross-reference table points at starts there.
        let xref = text.rfind("xref\n").unwrap();
        for (i, line) in text[xref..]
            .lines()
            .skip(3)
            .take_while(|l| l.ends_with(" n "))
            .enumerate()
        {
            let at: usize = line[..10].parse().unwrap();
            assert!(
                bytes[at..].starts_with(format!("{} 0 obj", i + 1).as_bytes()),
                "object {}",
                i + 1
            );
        }
    }

    #[test]
    fn only_the_glyphs_used_are_kept() {
        let bytes = sample().to_bytes();
        // Two fonts of over 400 KB each, subset.
        assert!(bytes.len() < 60_000, "{} bytes", bytes.len());
    }

    #[test]
    fn the_fonts_cover_more_than_latin() {
        let face = ttf_parser::Face::parse(NOTO_REGULAR, 0).unwrap();
        for c in ['₹', '€', '£', 'Ж', 'é', 'ß', '·'] {
            assert!(face.glyph_index(c).is_some(), "{c}");
        }
    }

    #[test]
    fn a_subset_font_still_parses() {
        let keep: BTreeSet<u16> = [0, 36, 37, 38].into();
        let small = subset(NOTO_REGULAR, &keep).unwrap();
        assert!(small.len() < NOTO_REGULAR.len() / 4);
        let face = ttf_parser::Face::parse(&small, 0).unwrap();
        assert!(
            face.outline_glyph(ttf_parser::GlyphId(36), &mut Nop)
                .is_some()
        );
        assert!(
            face.outline_glyph(ttf_parser::GlyphId(200), &mut Nop)
                .is_none()
        );
    }

    struct Nop;
    impl ttf_parser::OutlineBuilder for Nop {
        fn move_to(&mut self, _: f32, _: f32) {}
        fn line_to(&mut self, _: f32, _: f32) {}
        fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {}
        fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
        fn close(&mut self) {}
    }

    #[test]
    fn text_is_measured_and_wrapped() {
        let doc = Document::new("t");
        let w = doc.text_width(Font::Regular, 10.0, "Hello");
        assert!(w > 20.0 && w < 30.0, "{w}");
        assert!(doc.text_width(Font::Bold, 10.0, "Hello") > w);
        let lines = doc.wrap(
            Font::Regular,
            10.0,
            60.0,
            "the quick brown fox jumps over\nthe lazy dog",
        );
        assert!(lines.len() >= 4, "{lines:?}");
        assert!(
            lines
                .iter()
                .all(|l| doc.text_width(Font::Regular, 10.0, l) <= 60.0)
        );
        let long = doc.wrap(Font::Regular, 10.0, 30.0, "abcdefghijklmnop");
        assert!(
            long.len() > 1 && long.concat() == "abcdefghijklmnop",
            "{long:?}"
        );
    }
}
