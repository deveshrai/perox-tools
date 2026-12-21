//! The invoice as a PDF (perox_ui::pdf): your details and logo, the client's, the
//! dates, the lines, the totals, how to pay, and the notes. Long invoices go on over
//! more pages, each numbered.

use perox_ui::pdf::{Align, Color, Document, Font, Page};

use crate::money::{money, percent, qty_text};
use crate::store::{Client, Invoice, Line, Totals};

/// Who the invoice is from.
#[derive(Debug, Clone, Default)]
pub struct Business {
    pub name: String,
    pub address: String,
    pub email: String,
    pub phone: String,
    pub tax_id: String,
    pub payment: String,
    pub logo: Option<perox_ui::image::RgbaImage>,
}

const INK: Color = Color::rgb(0x0f, 0x17, 0x2a);
const MUTED: Color = Color::rgb(0x64, 0x74, 0x8b);
const RULE: Color = Color::rgb(0xe2, 0xe8, 0xf0);
const ACCENT: Color = Color::rgb(0x4f, 0x46, 0xe5);
const PAID: Color = Color::rgb(0x05, 0x96, 0x69);

/// Letter paper for North American currencies, A4 for the rest.
fn paper(currency: &str) -> Page {
    if matches!(currency, "USD" | "CAD") {
        Page::letter()
    } else {
        Page::a4()
    }
}

pub fn render(
    biz: &Business,
    client: &Client,
    inv: &Invoice,
    lines: &[Line],
    t: &Totals,
    status: &str,
) -> Document {
    let mut doc = Document::new(&format!("Invoice {}", inv.number));
    doc.set_author(&biz.name);
    let cur = inv.currency.as_str();
    let margin = 50.0;
    let mut pages: Vec<Page> = Vec::new();
    let mut page = paper(cur);
    let (w, h) = (page.width, page.height);
    let right = w - margin;

    // The head: logo and business on the left, INVOICE and its number on the right.
    let mut y = margin;
    if let Some(logo) = &biz.logo {
        let (lw, lh) = logo.dimensions();
        let scale = (48.0 / lh as f32).min(160.0 / lw as f32);
        page.image(margin, y, lw as f32 * scale, lh as f32 * scale, logo);
        y += lh as f32 * scale + 12.0;
    }
    page.text(margin, y + 14.0, Font::Bold, 16.0, INK, &biz.name);
    let mut by = y + 30.0;
    for l in biz
        .address
        .lines()
        .chain([biz.email.as_str(), biz.phone.as_str()])
        .filter(|l| !l.trim().is_empty())
    {
        page.text(margin, by, Font::Regular, 9.5, MUTED, l.trim());
        by += 13.0;
    }
    if !biz.tax_id.is_empty() {
        page.text(
            margin,
            by,
            Font::Regular,
            9.5,
            MUTED,
            &format!("Tax ID {}", biz.tax_id),
        );
        by += 13.0;
    }
    page.text_aligned(
        &doc,
        right,
        margin + 10.0,
        Align::Right,
        Font::Bold,
        10.0,
        ACCENT,
        "INVOICE",
    );
    page.text_aligned(
        &doc,
        right,
        margin + 32.0,
        Align::Right,
        Font::Bold,
        20.0,
        INK,
        &inv.number,
    );
    if status == "Paid" {
        let label = "PAID";
        let tw = doc.text_width(Font::Bold, 10.0, label) + 20.0;
        page.rounded_rect(
            right - tw,
            margin + 42.0,
            tw,
            20.0,
            10.0,
            Some(Color::rgb(0xd1, 0xfa, 0xe5)),
            None,
        );
        page.text_aligned(
            &doc,
            right - tw / 2.0,
            margin + 56.0,
            Align::Center,
            Font::Bold,
            10.0,
            PAID,
            label,
        );
    }
    y = by.max(margin + 70.0) + 24.0;

    // Bill to, and the dates.
    page.text(margin, y, Font::Bold, 8.5, MUTED, "BILL TO");
    let dates_x = w * 0.58;
    page.text(dates_x, y, Font::Bold, 8.5, MUTED, "ISSUED");
    page.text(dates_x + 100.0, y, Font::Bold, 8.5, MUTED, "DUE");
    let mut cy = y + 16.0;
    page.text(margin, cy, Font::Bold, 11.0, INK, &client.name);
    cy += 14.0;
    for l in client
        .contact
        .lines()
        .chain(client.address.lines())
        .chain([client.email.as_str()])
        .filter(|l| !l.trim().is_empty())
    {
        page.text(margin, cy, Font::Regular, 9.5, MUTED, l.trim());
        cy += 13.0;
    }
    page.text(
        dates_x,
        y + 16.0,
        Font::Regular,
        10.5,
        INK,
        &inv.issued.format("%b %-d, %Y").to_string(),
    );
    page.text(
        dates_x + 100.0,
        y + 16.0,
        Font::Regular,
        10.5,
        INK,
        &inv.due.format("%b %-d, %Y").to_string(),
    );
    if let Some(p) = inv.paid_on {
        page.text(
            dates_x,
            y + 34.0,
            Font::Bold,
            9.5,
            PAID,
            &format!("Paid {}", p.format("%b %-d, %Y")),
        );
    }
    y = cy.max(y + 50.0) + 22.0;

    // The lines, with their header on every page.
    let col_amount = right;
    let col_rate = right - 90.0;
    let col_qty = right - 170.0;
    let desc_w = col_qty - 50.0 - margin;
    let header = |page: &mut Page, doc: &Document, y: f32| {
        page.text(margin, y, Font::Bold, 8.5, MUTED, "DESCRIPTION");
        page.text_aligned(doc, col_qty, y, Align::Right, Font::Bold, 8.5, MUTED, "QTY");
        page.text_aligned(
            doc,
            col_rate,
            y,
            Align::Right,
            Font::Bold,
            8.5,
            MUTED,
            "RATE",
        );
        page.text_aligned(
            doc,
            col_amount,
            y,
            Align::Right,
            Font::Bold,
            8.5,
            MUTED,
            "AMOUNT",
        );
        page.line(margin, y + 7.0, right, y + 7.0, INK, 0.8);
        y + 24.0
    };
    y = header(&mut page, &doc, y);
    let bottom = h - margin - 30.0;
    for l in lines {
        let wrapped = doc.wrap(Font::Regular, 10.0, desc_w, &l.description);
        let row_h = wrapped.len() as f32 * 13.0 + 10.0;
        if y + row_h > bottom {
            pages.push(std::mem::replace(&mut page, paper(cur)));
            y = header(&mut page, &doc, margin + 10.0);
        }
        let mut ly = y;
        for part in &wrapped {
            page.text(margin, ly, Font::Regular, 10.0, INK, part);
            ly += 13.0;
        }
        page.text_aligned(
            &doc,
            col_qty,
            y,
            Align::Right,
            Font::Regular,
            10.0,
            MUTED,
            &qty_text(l.qty),
        );
        page.text_aligned(
            &doc,
            col_rate,
            y,
            Align::Right,
            Font::Regular,
            10.0,
            MUTED,
            &money(l.price, cur),
        );
        page.text_aligned(
            &doc,
            col_amount,
            y,
            Align::Right,
            Font::Bold,
            10.0,
            INK,
            &money(l.amount(), cur),
        );
        y += row_h;
        page.line(margin, y - 9.0, right, y - 9.0, RULE, 0.6);
    }

    // The totals.
    let mut rows: Vec<(String, String, bool)> =
        vec![("Subtotal".into(), money(t.subtotal, cur), false)];
    if t.discount > 0 {
        rows.push((
            "Discount".into(),
            format!("-{}", money(t.discount, cur)),
            false,
        ));
    }
    if inv.tax > 0 {
        rows.push((
            format!("Tax ({}%)", percent(inv.tax)),
            money(t.tax, cur),
            false,
        ));
    }
    rows.push(("Total".into(), money(t.total, cur), true));
    let needed = rows.len() as f32 * 20.0 + 30.0;
    if y + needed > bottom {
        pages.push(std::mem::replace(&mut page, paper(cur)));
        y = margin + 10.0;
    }
    y += 8.0;
    let label_x = right - 220.0;
    for (label, value, total) in &rows {
        if *total {
            page.line(label_x, y - 6.0, right, y - 6.0, INK, 0.8);
            y += 14.0;
            page.text(label_x, y, Font::Bold, 12.0, INK, label);
            page.text_aligned(&doc, right, y, Align::Right, Font::Bold, 14.0, INK, value);
            y += 24.0;
        } else {
            page.text(label_x, y, Font::Regular, 10.0, MUTED, label);
            page.text_aligned(
                &doc,
                right,
                y,
                Align::Right,
                Font::Regular,
                10.0,
                INK,
                value,
            );
            y += 19.0;
        }
    }

    // How to pay, and the notes.
    for (title, text) in [
        ("PAYMENT", biz.payment.as_str()),
        ("NOTES", inv.notes.as_str()),
    ] {
        if text.trim().is_empty() {
            continue;
        }
        let wrapped = doc.wrap(Font::Regular, 9.5, right - margin, text.trim());
        if y + 24.0 + wrapped.len() as f32 * 13.0 > bottom {
            pages.push(std::mem::replace(&mut page, paper(cur)));
            y = margin + 10.0;
        }
        y += 14.0;
        page.text(margin, y, Font::Bold, 8.5, MUTED, title);
        y += 15.0;
        for part in wrapped {
            page.text(margin, y, Font::Regular, 9.5, INK, &part);
            y += 13.0;
        }
    }
    pages.push(page);

    // Page numbers, when there's more than one.
    let n = pages.len();
    for (i, mut p) in pages.into_iter().enumerate() {
        if n > 1 {
            let label = format!("{} · page {} of {n}", inv.number, i + 1);
            p.text_aligned(
                &doc,
                w / 2.0,
                h - margin + 16.0,
                Align::Center,
                Font::Regular,
                8.5,
                MUTED,
                &label,
            );
        }
        doc.add(p);
    }
    doc
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Status, totals};
    use chrono::NaiveDate;

    fn sample(lines: usize) -> (Business, Client, Invoice, Vec<Line>) {
        let biz = Business {
            name: "Studio Nine".into(),
            address: "4 Elm Row\nPortland, OR".into(),
            email: "hello@studionine.example".into(),
            payment: "Bank transfer".into(),
            ..Default::default()
        };
        let client = Client {
            name: "Northwind".into(),
            currency: "EUR".into(),
            ..Default::default()
        };
        let day = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let inv = Invoice {
            id: 1,
            number: "INV-2026-001".into(),
            client_id: 1,
            issued: day,
            due: day,
            status: Status::Sent,
            paid_on: None,
            tax: 2000,
            discount: 0,
            notes: "Thanks".into(),
            currency: "EUR".into(),
        };
        let lines = (0..lines)
            .map(|i| Line {
                id: i as i64,
                invoice_id: 1,
                description: format!("Design work, part {i}: a long description that has to wrap onto a second line in the PDF"),
                qty: 1.5,
                price: 9500,
            })
            .collect();
        (biz, client, inv, lines)
    }

    #[test]
    fn an_invoice_is_one_page_or_more() {
        let (biz, client, inv, lines) = sample(3);
        let t = totals(&inv, &lines);
        let doc = render(&biz, &client, &inv, &lines, &t, "Sent");
        assert_eq!(doc.pages(), 1);
        let bytes = doc.to_bytes();
        assert!(bytes.starts_with(b"%PDF"));

        // PEROX_SAMPLE_PDF=path writes it, to look at.
        if let Ok(path) = std::env::var("PEROX_SAMPLE_PDF") {
            doc.save(path).unwrap();
        }

        let (biz, client, inv, lines) = sample(60);
        let t = totals(&inv, &lines);
        let doc = render(&biz, &client, &inv, &lines, &t, "Paid");
        assert!(doc.pages() >= 3, "{} pages", doc.pages());
    }
}
