//! CSV files in and out: `date, type, amount, currency, category, payee, tags, note`.
//! Importing also takes files from banks and other apps that have a date, an amount
//! (negative for spending) and a description, in any column order.

use chrono::NaiveDate;

use crate::store::{Store, Tx};

pub const HEADER: [&str; 8] = [
    "date", "type", "amount", "currency", "category", "payee", "tags", "note",
];

/// Writes `txs` as CSV.
pub fn write(store: &Store, txs: &[Tx]) -> Result<String, String> {
    let names: std::collections::HashMap<i64, String> = store
        .categories()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|c| (c.id, c.name))
        .collect();
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record(HEADER).map_err(|e| e.to_string())?;
    for t in txs {
        w.write_record([
            t.date.to_string(),
            if t.income { "income" } else { "expense" }.into(),
            crate::money::plain(t.amount),
            t.currency.clone(),
            names.get(&t.category).cloned().unwrap_or_default(),
            t.payee.clone(),
            t.tags.clone(),
            t.note.clone(),
        ])
        .map_err(|e| e.to_string())?;
    }
    let bytes = w.into_inner().map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

/// What an import did.
#[derive(Debug, Default, PartialEq)]
pub struct Imported {
    pub added: usize,
    /// Lines skipped, with why (the first few).
    pub skipped: Vec<String>,
}

fn parse_date(s: &str) -> Option<NaiveDate> {
    let s = s.trim();
    [
        "%Y-%m-%d", "%d/%m/%Y", "%m/%d/%Y", "%Y/%m/%d", "%d.%m.%Y", "%d-%m-%Y",
    ]
    .iter()
    .find_map(|f| NaiveDate::parse_from_str(s, f).ok())
}

/// Adds the rows of `text` to `store`.
pub fn import(store: &Store, text: &str) -> Result<Imported, String> {
    let mut r = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let headers: Vec<String> = r
        .headers()
        .map_err(|e| format!("Couldn't read the file's first line: {e}"))?
        .iter()
        .map(|h| h.to_lowercase())
        .collect();
    let col = |names: &[&str]| {
        headers
            .iter()
            .position(|h| names.iter().any(|n| h == n || h.contains(n)))
    };
    let (Some(date), Some(amount)) = (col(&["date"]), col(&["amount", "value", "sum"])) else {
        return Err(
            "The file needs a date column and an amount column (the first line names the columns)."
                .into(),
        );
    };
    let kind = col(&["type", "kind"]);
    let currency = col(&["currency"]);
    let category = col(&["category"]);
    let payee = col(&["payee", "description", "merchant", "name"]);
    let tags = col(&["tags", "tag"]);
    let note = col(&["note", "memo"]);
    let base = store.base();
    let mut out = Imported::default();
    for (line, rec) in r.records().enumerate() {
        let line = line + 2;
        let rec = match rec {
            Ok(r) => r,
            Err(e) => {
                out.skipped.push(format!("line {line}: {e}"));
                continue;
            }
        };
        let get = |i: Option<usize>| i.and_then(|i| rec.get(i)).unwrap_or("").to_owned();
        let Some(day) = parse_date(&get(Some(date))) else {
            out.skipped.push(format!("line {line}: no date"));
            continue;
        };
        let raw = get(Some(amount));
        let negative = raw.trim_start().starts_with('-') || raw.trim_start().starts_with('(');
        let Ok(cents) = crate::money::parse(&raw.replace(['(', ')'], "")) else {
            out.skipped.push(format!("line {line}: no amount"));
            continue;
        };
        let income = match get(kind).to_lowercase().as_str() {
            "income" | "credit" | "in" => true,
            "expense" | "debit" | "out" => false,
            _ => !negative,
        };
        let cur = get(currency).to_uppercase();
        let cur = if crate::store::CURRENCIES.iter().any(|(c, _)| *c == cur) {
            cur
        } else {
            base.clone()
        };
        let cat_name = get(category);
        let cat_name = if cat_name.is_empty() {
            if income { "Salary" } else { "Other" }.to_owned()
        } else {
            cat_name
        };
        let category = store.category_named(&cat_name).map_err(|e| e.to_string())?;
        store
            .save_tx(&Tx {
                id: 0,
                date: day,
                income,
                amount: cents,
                currency: cur,
                base: 0,
                category,
                payee: get(payee),
                tags: get(tags),
                note: get(note),
                receipt: String::new(),
                rule: None,
            })
            .map_err(|e| e.to_string())?;
        out.added += 1;
    }
    out.skipped.truncate(5);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Filter;

    #[test]
    fn round_trip_and_bank_files() {
        let s = Store::open("sqlite::memory:").unwrap();
        let ours = "date,type,amount,currency,category,payee,tags,note\n2026-06-03,expense,12.50,USD,Dining,\"Joe's, Diner\",lunch,\"said \"\"hi\"\"\"\n2026-06-01,income,5200,USD,Salary,Acme,,\n";
        assert_eq!(
            import(&s, ours).unwrap(),
            Imported {
                added: 2,
                skipped: vec![]
            }
        );
        let all = s.transactions(&Filter::default()).unwrap();
        assert_eq!(all[0].payee, "Joe's, Diner");
        assert_eq!(all[0].note, "said \"hi\"");
        let text = write(&s, &all).unwrap();
        let again = Store::open("sqlite::memory:").unwrap();
        assert_eq!(import(&again, &text).unwrap().added, 2);
        assert_eq!(
            again.transactions(&Filter::default()).unwrap()[0].payee,
            "Joe's, Diner"
        );
        // A bank's file: other column names, negative amounts for spending, a bad line.
        let bank = "Posting Date,Description,Amount\n03/06/2026,COFFEE SHOP,-4.20\n04/06/2026,REFUND,10.00\nnot a date,X,1\n";
        let r = import(&s, bank).unwrap();
        assert_eq!(r.added, 2);
        assert_eq!(r.skipped.len(), 1);
        let coffee = &s
            .transactions(&Filter {
                text: "COFFEE".into(),
                ..Filter::default()
            })
            .unwrap()[0];
        assert!(!coffee.income);
        assert_eq!(coffee.amount, 420);
        assert!(import(&s, "a,b\n1,2\n").is_err());
    }
}
