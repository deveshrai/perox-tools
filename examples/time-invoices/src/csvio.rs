//! Exports for a spreadsheet or an accountant: every time entry, and every invoice
//! with its sums, as CSV.

use std::path::{Path, PathBuf};

use chrono::NaiveDate;

use crate::money;
use crate::store::{self, Filter, Store};

/// Writes `time.csv` and `invoices.csv` into `dir`; returns the files.
pub fn export(store: &Store, dir: &Path, today: NaiveDate) -> Result<Vec<PathBuf>, String> {
    let e = |e: &dyn std::fmt::Display| e.to_string();
    let clients = store.clients(true).map_err(|x| e(&x))?;
    let projects = store.projects(None, true).map_err(|x| e(&x))?;
    let stamp = today.format("%Y-%m-%d");

    let time = dir.join(format!("time-{stamp}.csv"));
    let mut w = csv::Writer::from_path(&time).map_err(|x| e(&x))?;
    w.write_record([
        "Date",
        "Client",
        "Project",
        "Hours",
        "Description",
        "Billable",
        "Invoice",
        "Rate",
        "Amount",
        "Currency",
    ])
    .map_err(|x| e(&x))?;
    let invoices = store.invoices(Filter::All).map_err(|x| e(&x))?;
    let entries = store
        .entries(store::all_time().0, store::all_time().1)
        .map_err(|x| e(&x))?;
    for en in entries.iter().rev() {
        let p = projects.iter().find(|p| p.id == en.project_id);
        let c = p.and_then(|p| clients.iter().find(|c| c.id == p.client_id));
        let cur = c.map_or("USD", |c| c.currency.as_str());
        let rate = p.and_then(|p| p.rate).or(c.map(|c| c.rate)).unwrap_or(0);
        let number = en
            .invoice_id
            .and_then(|id| invoices.iter().find(|i| i.id == id))
            .map(|i| i.number.clone())
            .unwrap_or_default();
        w.write_record([
            en.day.to_string(),
            c.map(|c| c.name.clone()).unwrap_or_default(),
            p.map(|p| p.name.clone()).unwrap_or_default(),
            money::qty_text(money::qty(en.minutes)),
            en.note.clone(),
            if en.billable { "yes" } else { "no" }.into(),
            number,
            money::plain(rate, cur),
            if en.billable {
                money::plain(money::amount(en.minutes, rate), cur)
            } else {
                String::new()
            },
            cur.into(),
        ])
        .map_err(|x| e(&x))?;
    }
    w.flush().map_err(|x| e(&x))?;

    let inv_file = dir.join(format!("invoices-{stamp}.csv"));
    let mut w = csv::Writer::from_path(&inv_file).map_err(|x| e(&x))?;
    w.write_record([
        "Number", "Client", "Issued", "Due", "Status", "Paid on", "Subtotal", "Discount", "Tax",
        "Total", "Currency",
    ])
    .map_err(|x| e(&x))?;
    for inv in invoices.iter().rev() {
        let t = store.invoice_totals(inv).map_err(|x| e(&x))?;
        let cur = inv.currency.as_str();
        w.write_record([
            inv.number.clone(),
            clients
                .iter()
                .find(|c| c.id == inv.client_id)
                .map(|c| c.name.clone())
                .unwrap_or_default(),
            inv.issued.to_string(),
            inv.due.to_string(),
            inv.status_label(today).into(),
            inv.paid_on.map(|d| d.to_string()).unwrap_or_default(),
            money::plain(t.subtotal, cur),
            money::plain(t.discount, cur),
            money::plain(t.tax, cur),
            money::plain(t.total, cur),
            cur.into(),
        ])
        .map_err(|x| e(&x))?;
    }
    w.flush().map_err(|x| e(&x))?;
    Ok(vec![time, inv_file])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_both_files() {
        let store = Store::open("sqlite::memory:").unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        crate::sample::load(&store, today).unwrap();
        let dir = std::env::temp_dir().join(format!("ti-csv-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let files = export(&store, &dir, today).unwrap();
        let time = std::fs::read_to_string(&files[0]).unwrap();
        assert!(time.starts_with("Date,Client,Project,Hours"));
        assert!(time.lines().count() > 20);
        let inv = std::fs::read_to_string(&files[1]).unwrap();
        assert!(inv.contains("Paid"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
