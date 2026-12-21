//! Sample data to explore the app with: three clients, their projects, three months of
//! time, and invoices in every state. Settings › Delete all data starts fresh.

use chrono::{Datelike, Days, NaiveDate, Weekday};

use crate::store::{COLORS, Client, Entry, Project, Status, Store};
use perox_ui::data::Error;

pub fn load(store: &Store, today: NaiveDate) -> Result<(), Error> {
    let clients = [
        (
            "Northwind Traders",
            "Dana Reyes",
            "accounts@northwind.example",
            "12 Harbour Street\nSeattle, WA 98101",
            "USD",
            9500,
            14,
            0,
        ),
        (
            "Acme Co",
            "Lee Park",
            "billing@acme.example",
            "200 Market St\nSan Francisco, CA 94105",
            "USD",
            12000,
            30,
            850,
        ),
        (
            "Globex GmbH",
            "Jonas Weber",
            "buchhaltung@globex.example",
            "Friedrichstraße 12\n10117 Berlin",
            "EUR",
            8500,
            14,
            1900,
        ),
    ];
    let projects: [(usize, &str, Option<i64>, i64); 5] = [
        (0, "Website redesign", None, 40 * 60),
        (0, "Maintenance", Some(8000), 0),
        (1, "Brand refresh", None, 30 * 60),
        (2, "Shop app", None, 120 * 60),
        (2, "Workshops", Some(11000), 0),
    ];
    let notes = [
        "Homepage layout",
        "Design review call",
        "Logo concepts",
        "Checkout flow",
        "Bug fixes",
        "Content migration",
        "Accessibility pass",
        "Planning",
        "API integration",
        "Style guide",
        "Prototype",
        "Client feedback",
        "Performance work",
        "Workshop prep",
    ];
    let mut client_ids = Vec::new();
    for (i, (name, contact, email, address, cur, rate, terms, tax)) in clients.iter().enumerate() {
        client_ids.push(store.save_client(&Client {
            id: 0,
            name: (*name).into(),
            contact: (*contact).into(),
            email: (*email).into(),
            address: (*address).into(),
            currency: (*cur).into(),
            rate: *rate,
            terms: *terms,
            tax: *tax,
            color: COLORS[(i * 3 + 1) % COLORS.len()].into(),
            archived: false,
        })?);
    }
    let mut project_ids = Vec::new();
    for (i, (c, name, rate, budget)) in projects.iter().enumerate() {
        project_ids.push(store.save_project(&Project {
            id: 0,
            client_id: client_ids[*c],
            name: (*name).into(),
            color: COLORS[i % COLORS.len()].into(),
            rate: *rate,
            budget: *budget,
            archived: false,
        })?);
    }
    // Weekdays of the last three months: two or three entries a day, a pattern that
    // looks like real work (seeded, so it's the same every time).
    let mut seed: u64 = 7;
    let mut next = |n: u64| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    let start = today.checked_sub_days(Days::new(95)).unwrap_or(today);
    let mut day = start;
    while day <= today {
        if !matches!(day.weekday(), Weekday::Sat | Weekday::Sun) {
            for _ in 0..(2 + next(2)) {
                let p = next(project_ids.len() as u64) as usize;
                store.save_entry(&Entry {
                    id: 0,
                    project_id: project_ids[p],
                    day,
                    minutes: 30 + 15 * next(12) as i64,
                    note: notes[next(notes.len() as u64) as usize].into(),
                    billable: next(10) != 0,
                    invoice_id: None,
                })?;
            }
        }
        day = day.succ_opt().unwrap_or(today);
        if day == today && day == start {
            break;
        }
    }
    // Invoices: the months before this one, per client: paid, then sent (one overdue),
    // and a draft for this month's time so far.
    let first_this = today.with_day(1).unwrap_or(today);
    let months: Vec<NaiveDate> = (1..=3)
        .rev()
        .filter_map(|m| first_this.checked_sub_months(chrono::Months::new(m)))
        .collect();
    for (mi, m) in months.iter().enumerate() {
        let end = m
            .checked_add_months(chrono::Months::new(1))
            .and_then(|d| d.pred_opt())
            .unwrap_or(*m);
        let issued = end.succ_opt().unwrap_or(end);
        for (ci, cid) in client_ids.iter().enumerate() {
            let Some(client) = store.client(*cid)? else {
                continue;
            };
            let Some(id) = store.create_invoice(&client, *m, end, issued)? else {
                continue;
            };
            let last = mi == months.len() - 1;
            if !last || ci == 2 {
                let paid = issued + Days::new(6 + ci as u64 * 3);
                store.set_status(id, Status::Paid, Some(paid.min(today)))?;
            } else {
                store.set_status(id, Status::Sent, None)?;
            }
        }
    }
    // One overdue: the oldest unpaid's due date in the past.
    if let Some(inv) = store
        .invoices(crate::store::Filter::Unpaid)?
        .into_iter()
        .last()
    {
        let mut inv = inv;
        inv.due = today.checked_sub_days(Days::new(4)).unwrap_or(today);
        store.save_invoice(&inv)?;
    }
    if let Some(client) = store.client(client_ids[0])? {
        store.create_invoice(&client, first_this, today, today)?;
    }
    store.set_setting("sample", "1")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Filter;

    #[test]
    fn the_sample_has_invoices_in_every_state() {
        let store = Store::open("sqlite::memory:").unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        load(&store, today).unwrap();
        assert_eq!(store.clients(false).unwrap().len(), 3);
        assert!(!store.invoices(Filter::Paid).unwrap().is_empty());
        assert!(!store.invoices(Filter::Drafts).unwrap().is_empty());
        let unpaid = store.invoices(Filter::Unpaid).unwrap();
        assert!(unpaid.iter().any(|i| i.overdue(today)), "{unpaid:?}");
        assert!(store.minutes(today - Days::new(7), today).unwrap() > 0);
    }
}
