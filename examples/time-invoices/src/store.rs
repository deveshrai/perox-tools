//! Everything the app keeps, in SQLite: clients, their projects, time entries, invoices
//! and their lines, and the settings. Amounts are whole minor units (cents), durations
//! minutes, percentages hundredths of a percent, dates `YYYY-MM-DD`.

use chrono::NaiveDate;
use perox_ui::data::{Database, Error, Param};

use crate::money;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Client {
    pub id: i64,
    pub name: String,
    pub contact: String,
    pub email: String,
    pub address: String,
    pub currency: String,
    /// Per hour, minor units.
    pub rate: i64,
    /// Days to pay.
    pub terms: i64,
    /// Hundredths of a percent.
    pub tax: i64,
    pub color: String,
    pub archived: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Project {
    pub id: i64,
    pub client_id: i64,
    pub name: String,
    pub color: String,
    /// Its own hourly rate; else the client's.
    pub rate: Option<i64>,
    /// Hours budgeted, in minutes (0: none).
    pub budget: i64,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: i64,
    pub project_id: i64,
    pub day: NaiveDate,
    pub minutes: i64,
    pub note: String,
    pub billable: bool,
    pub invoice_id: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Draft,
    Sent,
    Paid,
}

impl Status {
    fn from_db(s: &str) -> Self {
        match s {
            "sent" => Status::Sent,
            "paid" => Status::Paid,
            _ => Status::Draft,
        }
    }

    fn db(self) -> &'static str {
        match self {
            Status::Draft => "draft",
            Status::Sent => "sent",
            Status::Paid => "paid",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Invoice {
    pub id: i64,
    pub number: String,
    pub client_id: i64,
    pub issued: NaiveDate,
    pub due: NaiveDate,
    pub status: Status,
    pub paid_on: Option<NaiveDate>,
    pub tax: i64,
    pub discount: i64,
    pub notes: String,
    pub currency: String,
}

impl Invoice {
    /// Sent and past its due date.
    pub fn overdue(&self, today: NaiveDate) -> bool {
        self.status == Status::Sent && self.due < today
    }

    /// `Draft`, `Sent`, `Overdue`, `Paid`.
    pub fn status_label(&self, today: NaiveDate) -> &'static str {
        match self.status {
            Status::Draft => "Draft",
            Status::Paid => "Paid",
            Status::Sent if self.overdue(today) => "Overdue",
            Status::Sent => "Sent",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub id: i64,
    pub invoice_id: i64,
    pub description: String,
    pub qty: f64,
    /// Per unit, minor units.
    pub price: i64,
}

impl Line {
    pub fn amount(&self) -> i64 {
        (self.qty * self.price as f64).round() as i64
    }
}

/// An invoice's sums.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Totals {
    pub subtotal: i64,
    pub discount: i64,
    pub tax: i64,
    pub total: i64,
}

pub fn totals(inv: &Invoice, lines: &[Line]) -> Totals {
    let subtotal: i64 = lines.iter().map(Line::amount).sum();
    let discount = inv.discount.min(subtotal).max(0);
    let taxed = subtotal - discount;
    let tax = (taxed as f64 * inv.tax as f64 / 10000.0).round() as i64;
    Totals {
        subtotal,
        discount,
        tax,
        total: taxed + tax,
    }
}

/// Which invoices the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Drafts,
    Unpaid,
    Paid,
}

/// Colours given to new clients and projects in turn.
pub const COLORS: &[&str] = &[
    "#6366f1", "#0ea5e9", "#f59e0b", "#10b981", "#ec4899", "#8b5cf6", "#ef4444", "#14b8a6",
];

/// The first and last days "all time" queries cover (dates are compared as text, so
/// chrono's MIN and MAX, written with a sign, don't work).
pub fn all_time() -> (NaiveDate, NaiveDate) {
    (
        NaiveDate::from_ymd_opt(1900, 1, 1).unwrap_or_default(),
        NaiveDate::from_ymd_opt(9999, 12, 31).unwrap_or_default(),
    )
}

pub struct Store {
    db: Database,
}

fn date(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or_default()
}

fn int(s: &str) -> i64 {
    s.parse().unwrap_or(0)
}

const SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS clients (id INTEGER PRIMARY KEY, name TEXT NOT NULL, contact TEXT NOT NULL DEFAULT '', email TEXT NOT NULL DEFAULT '', address TEXT NOT NULL DEFAULT '', currency TEXT NOT NULL DEFAULT 'USD', rate INTEGER NOT NULL DEFAULT 0, terms INTEGER NOT NULL DEFAULT 14, tax INTEGER NOT NULL DEFAULT 0, color TEXT NOT NULL DEFAULT '#6366f1', archived INTEGER NOT NULL DEFAULT 0)",
    "CREATE TABLE IF NOT EXISTS projects (id INTEGER PRIMARY KEY, client_id INTEGER NOT NULL REFERENCES clients(id), name TEXT NOT NULL, color TEXT NOT NULL DEFAULT '#6366f1', rate INTEGER, budget INTEGER NOT NULL DEFAULT 0, archived INTEGER NOT NULL DEFAULT 0)",
    "CREATE TABLE IF NOT EXISTS entries (id INTEGER PRIMARY KEY, project_id INTEGER NOT NULL REFERENCES projects(id), day TEXT NOT NULL, minutes INTEGER NOT NULL, note TEXT NOT NULL DEFAULT '', billable INTEGER NOT NULL DEFAULT 1, invoice_id INTEGER)",
    "CREATE INDEX IF NOT EXISTS entries_day ON entries(day)",
    "CREATE TABLE IF NOT EXISTS invoices (id INTEGER PRIMARY KEY, number TEXT NOT NULL, client_id INTEGER NOT NULL REFERENCES clients(id), issued TEXT NOT NULL, due TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'draft', paid_on TEXT NOT NULL DEFAULT '', tax INTEGER NOT NULL DEFAULT 0, discount INTEGER NOT NULL DEFAULT 0, notes TEXT NOT NULL DEFAULT '', currency TEXT NOT NULL DEFAULT 'USD')",
    "CREATE TABLE IF NOT EXISTS lines (id INTEGER PRIMARY KEY, invoice_id INTEGER NOT NULL REFERENCES invoices(id), position INTEGER NOT NULL DEFAULT 0, description TEXT NOT NULL, qty REAL NOT NULL DEFAULT 1, price INTEGER NOT NULL DEFAULT 0)",
];

const CLIENT_COLS: &str =
    "id, name, contact, email, address, currency, rate, terms, tax, color, archived";
const PROJECT_COLS: &str = "id, client_id, name, color, rate, budget, archived";
const ENTRY_COLS: &str = "id, project_id, day, minutes, note, billable, invoice_id";
const INVOICE_COLS: &str =
    "id, number, client_id, issued, due, status, paid_on, tax, discount, notes, currency";

fn client(r: &[String]) -> Client {
    Client {
        id: int(&r[0]),
        name: r[1].clone(),
        contact: r[2].clone(),
        email: r[3].clone(),
        address: r[4].clone(),
        currency: r[5].clone(),
        rate: int(&r[6]),
        terms: int(&r[7]),
        tax: int(&r[8]),
        color: r[9].clone(),
        archived: r[10] == "1",
    }
}

fn project(r: &[String]) -> Project {
    Project {
        id: int(&r[0]),
        client_id: int(&r[1]),
        name: r[2].clone(),
        color: r[3].clone(),
        rate: (!r[4].is_empty()).then(|| int(&r[4])),
        budget: int(&r[5]),
        archived: r[6] == "1",
    }
}

fn entry(r: &[String]) -> Entry {
    Entry {
        id: int(&r[0]),
        project_id: int(&r[1]),
        day: date(&r[2]),
        minutes: int(&r[3]),
        note: r[4].clone(),
        billable: r[5] == "1",
        invoice_id: (!r[6].is_empty()).then(|| int(&r[6])),
    }
}

fn invoice(r: &[String]) -> Invoice {
    Invoice {
        id: int(&r[0]),
        number: r[1].clone(),
        client_id: int(&r[2]),
        issued: date(&r[3]),
        due: date(&r[4]),
        status: Status::from_db(&r[5]),
        paid_on: (!r[6].is_empty()).then(|| date(&r[6])),
        tax: int(&r[7]),
        discount: int(&r[8]),
        notes: r[9].clone(),
        currency: r[10].clone(),
    }
}

impl Store {
    /// Opens (or creates) the database at `url` (`sqlite:…`, `sqlite::memory:`).
    pub fn open(url: &str) -> Result<Self, Error> {
        let db = Database::open(url)?;
        for s in SCHEMA {
            db.execute(s)?;
        }
        Ok(Self { db })
    }

    // Settings

    pub fn setting(&self, key: &str) -> Option<String> {
        self.db
            .query_with("SELECT value FROM settings WHERE key = ?", &[key.into()])
            .ok()?
            .rows
            .first()
            .map(|r| r[0].clone())
    }

    pub fn setting_or(&self, key: &str, default: &str) -> String {
        self.setting(key).unwrap_or_else(|| default.to_owned())
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), Error> {
        self.db.execute_with(
            "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            &[key.into(), value.into()],
        )?;
        Ok(())
    }

    pub fn clear_setting(&self, key: &str) -> Result<(), Error> {
        self.db
            .execute_with("DELETE FROM settings WHERE key = ?", &[key.into()])?;
        Ok(())
    }

    // Clients

    pub fn clients(&self, archived: bool) -> Result<Vec<Client>, Error> {
        let sql = format!(
            "SELECT {CLIENT_COLS} FROM clients {} ORDER BY name COLLATE NOCASE",
            if archived { "" } else { "WHERE archived = 0" }
        );
        Ok(self
            .db
            .query(&sql)?
            .rows
            .iter()
            .map(|r| client(r))
            .collect())
    }

    pub fn client(&self, id: i64) -> Result<Option<Client>, Error> {
        let sql = format!("SELECT {CLIENT_COLS} FROM clients WHERE id = ?");
        Ok(self
            .db
            .query_with(&sql, &[id.into()])?
            .rows
            .first()
            .map(|r| client(r)))
    }

    /// Adds the client (id 0) or saves its changes. Returns its id.
    pub fn save_client(&self, c: &Client) -> Result<i64, Error> {
        let p: Vec<Param> = vec![
            c.name.as_str().into(),
            c.contact.as_str().into(),
            c.email.as_str().into(),
            c.address.as_str().into(),
            c.currency.as_str().into(),
            c.rate.into(),
            c.terms.into(),
            c.tax.into(),
            c.color.as_str().into(),
            c.archived.into(),
        ];
        if c.id == 0 {
            self.db.insert_with(
                "INSERT INTO clients (name, contact, email, address, currency, rate, terms, tax, color, archived) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                &p,
            )
        } else {
            let mut p = p;
            p.push(c.id.into());
            self.db.execute_with(
                "UPDATE clients SET name = ?, contact = ?, email = ?, address = ?, currency = ?, rate = ?, terms = ?, tax = ?, color = ?, archived = ? WHERE id = ?",
                &p,
            )?;
            Ok(c.id)
        }
    }

    /// Deletes a client with its projects and time; one that has been invoiced is
    /// archived instead (its invoices stay). Returns whether it was deleted.
    pub fn delete_client(&self, id: i64) -> Result<bool, Error> {
        let invoiced = !self
            .db
            .query_with(
                "SELECT 1 FROM invoices WHERE client_id = ? LIMIT 1",
                &[id.into()],
            )?
            .rows
            .is_empty();
        if invoiced {
            self.db
                .execute_with("UPDATE clients SET archived = 1 WHERE id = ?", &[id.into()])?;
            self.db.execute_with(
                "UPDATE projects SET archived = 1 WHERE client_id = ?",
                &[id.into()],
            )?;
            return Ok(false);
        }
        self.db.execute_with(
            "DELETE FROM entries WHERE project_id IN (SELECT id FROM projects WHERE client_id = ?)",
            &[id.into()],
        )?;
        self.db
            .execute_with("DELETE FROM projects WHERE client_id = ?", &[id.into()])?;
        self.db
            .execute_with("DELETE FROM clients WHERE id = ?", &[id.into()])?;
        Ok(true)
    }

    // Projects

    /// A client's projects (or every client's with `None`), the active ones first.
    pub fn projects(&self, client_id: Option<i64>, archived: bool) -> Result<Vec<Project>, Error> {
        let mut sql = format!("SELECT {PROJECT_COLS} FROM projects WHERE 1 = 1");
        let mut p = Vec::new();
        if let Some(c) = client_id {
            sql.push_str(" AND client_id = ?");
            p.push(c.into());
        }
        if !archived {
            sql.push_str(" AND archived = 0");
        }
        sql.push_str(" ORDER BY archived, name COLLATE NOCASE");
        Ok(self
            .db
            .query_with(&sql, &p)?
            .rows
            .iter()
            .map(|r| project(r))
            .collect())
    }

    pub fn project(&self, id: i64) -> Result<Option<Project>, Error> {
        let sql = format!("SELECT {PROJECT_COLS} FROM projects WHERE id = ?");
        Ok(self
            .db
            .query_with(&sql, &[id.into()])?
            .rows
            .first()
            .map(|r| project(r)))
    }

    pub fn save_project(&self, p: &Project) -> Result<i64, Error> {
        let params: Vec<Param> = vec![
            p.client_id.into(),
            p.name.as_str().into(),
            p.color.as_str().into(),
            p.rate.into(),
            p.budget.into(),
            p.archived.into(),
        ];
        if p.id == 0 {
            self.db.insert_with(
                "INSERT INTO projects (client_id, name, color, rate, budget, archived) VALUES (?, ?, ?, ?, ?, ?)",
                &params,
            )
        } else {
            let mut params = params;
            params.push(p.id.into());
            self.db.execute_with(
                "UPDATE projects SET client_id = ?, name = ?, color = ?, rate = ?, budget = ?, archived = ? WHERE id = ?",
                &params,
            )?;
            Ok(p.id)
        }
    }

    /// The minutes tracked on a project, all time.
    pub fn project_minutes(&self, id: i64) -> Result<i64, Error> {
        Ok(self
            .db
            .query_with(
                "SELECT COALESCE(SUM(minutes), 0) FROM entries WHERE project_id = ?",
                &[id.into()],
            )?
            .rows
            .first()
            .map_or(0, |r| int(&r[0])))
    }

    // Time

    /// Entries from `from` to `to` (both included), the latest first.
    pub fn entries(&self, from: NaiveDate, to: NaiveDate) -> Result<Vec<Entry>, Error> {
        let sql = format!(
            "SELECT {ENTRY_COLS} FROM entries WHERE day >= ? AND day <= ? ORDER BY day DESC, id DESC"
        );
        Ok(self
            .db
            .query_with(&sql, &[from.to_string().into(), to.to_string().into()])?
            .rows
            .iter()
            .map(|r| entry(r))
            .collect())
    }

    pub fn recent_entries(&self, n: i64) -> Result<Vec<Entry>, Error> {
        let sql = format!("SELECT {ENTRY_COLS} FROM entries ORDER BY day DESC, id DESC LIMIT ?");
        Ok(self
            .db
            .query_with(&sql, &[n.into()])?
            .rows
            .iter()
            .map(|r| entry(r))
            .collect())
    }

    pub fn entry(&self, id: i64) -> Result<Option<Entry>, Error> {
        let sql = format!("SELECT {ENTRY_COLS} FROM entries WHERE id = ?");
        Ok(self
            .db
            .query_with(&sql, &[id.into()])?
            .rows
            .first()
            .map(|r| entry(r)))
    }

    pub fn save_entry(&self, e: &Entry) -> Result<i64, Error> {
        let p: Vec<Param> = vec![
            e.project_id.into(),
            e.day.to_string().into(),
            e.minutes.into(),
            e.note.as_str().into(),
            e.billable.into(),
            e.invoice_id.into(),
        ];
        if e.id == 0 {
            self.db.insert_with(
                "INSERT INTO entries (project_id, day, minutes, note, billable, invoice_id) VALUES (?, ?, ?, ?, ?, ?)",
                &p,
            )
        } else {
            let mut p = p;
            p.push(e.id.into());
            self.db.execute_with(
                "UPDATE entries SET project_id = ?, day = ?, minutes = ?, note = ?, billable = ?, invoice_id = ? WHERE id = ?",
                &p,
            )?;
            Ok(e.id)
        }
    }

    pub fn delete_entry(&self, id: i64) -> Result<(), Error> {
        self.db
            .execute_with("DELETE FROM entries WHERE id = ?", &[id.into()])?;
        Ok(())
    }

    /// Billable time not invoiced yet, with the rate it's billed at: a client's from
    /// `from` to `to` (both included), or everyone's with `None`.
    pub fn unbilled(
        &self,
        client_id: Option<i64>,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<(Entry, i64)>, Error> {
        let mut sql = "SELECT e.id, e.project_id, e.day, e.minutes, e.note, e.billable, e.invoice_id, COALESCE(p.rate, c.rate) FROM entries e JOIN projects p ON p.id = e.project_id JOIN clients c ON c.id = p.client_id WHERE e.billable = 1 AND e.invoice_id IS NULL AND e.day >= ? AND e.day <= ?".to_owned();
        let mut p: Vec<Param> = vec![from.to_string().into(), to.to_string().into()];
        if let Some(c) = client_id {
            sql.push_str(" AND c.id = ?");
            p.push(c.into());
        }
        sql.push_str(" ORDER BY e.day, e.id");
        Ok(self
            .db
            .query_with(&sql, &p)?
            .rows
            .iter()
            .map(|r| (entry(r), int(&r[7])))
            .collect())
    }

    // Invoices

    pub fn invoices(&self, filter: Filter) -> Result<Vec<Invoice>, Error> {
        let cond = match filter {
            Filter::All => "1 = 1",
            Filter::Drafts => "status = 'draft'",
            Filter::Unpaid => "status = 'sent'",
            Filter::Paid => "status = 'paid'",
        };
        let sql = format!(
            "SELECT {INVOICE_COLS} FROM invoices WHERE {cond} ORDER BY issued DESC, id DESC"
        );
        Ok(self
            .db
            .query(&sql)?
            .rows
            .iter()
            .map(|r| invoice(r))
            .collect())
    }

    pub fn client_invoices(&self, client_id: i64) -> Result<Vec<Invoice>, Error> {
        let sql = format!("SELECT {INVOICE_COLS} FROM invoices WHERE client_id = ?");
        Ok(self
            .db
            .query_with(&sql, &[client_id.into()])?
            .rows
            .iter()
            .map(|r| invoice(r))
            .collect())
    }

    pub fn invoice(&self, id: i64) -> Result<Option<Invoice>, Error> {
        let sql = format!("SELECT {INVOICE_COLS} FROM invoices WHERE id = ?");
        Ok(self
            .db
            .query_with(&sql, &[id.into()])?
            .rows
            .first()
            .map(|r| invoice(r)))
    }

    pub fn lines(&self, invoice_id: i64) -> Result<Vec<Line>, Error> {
        Ok(self
            .db
            .query_with(
                "SELECT id, invoice_id, description, qty, price FROM lines WHERE invoice_id = ? ORDER BY position, id",
                &[invoice_id.into()],
            )?
            .rows
            .iter()
            .map(|r| Line {
                id: int(&r[0]),
                invoice_id: int(&r[1]),
                description: r[2].clone(),
                qty: r[3].parse().unwrap_or(0.0),
                price: int(&r[4]),
            })
            .collect())
    }

    pub fn invoice_totals(&self, inv: &Invoice) -> Result<Totals, Error> {
        Ok(totals(inv, &self.lines(inv.id)?))
    }

    /// The next invoice number, `INV-2026-015`, and moves the counter on.
    fn take_number(&self, today: NaiveDate) -> Result<String, Error> {
        let prefix = self.setting_or("prefix", "INV-");
        let mut n: i64 = self
            .setting_or("next_number", "1")
            .parse()
            .unwrap_or(1)
            .max(1);
        // Never a number in use.
        loop {
            let number = format!("{prefix}{}-{n:03}", today.format("%Y"));
            let taken = !self
                .db
                .query_with(
                    "SELECT 1 FROM invoices WHERE number = ?",
                    &[number.as_str().into()],
                )?
                .rows
                .is_empty();
            n += 1;
            if !taken {
                self.set_setting("next_number", &n.to_string())?;
                return Ok(number);
            }
        }
    }

    /// A draft invoice for a client's unbilled time from `from` to `to`: a line per
    /// project (its hours at its rate). The time is marked as invoiced. `None` when
    /// there's no such time.
    pub fn create_invoice(
        &self,
        client: &Client,
        from: NaiveDate,
        to: NaiveDate,
        today: NaiveDate,
    ) -> Result<Option<i64>, Error> {
        let time = self.unbilled(Some(client.id), from, to)?;
        if time.is_empty() {
            return Ok(None);
        }
        let id = self.empty_invoice(client, today)?;
        // A line per project and rate, in the order first worked on.
        let mut groups: Vec<(i64, i64, i64, NaiveDate, NaiveDate)> = Vec::new();
        for (e, rate) in &time {
            match groups
                .iter_mut()
                .find(|g| g.0 == e.project_id && g.1 == *rate)
            {
                Some(g) => {
                    g.2 += e.minutes;
                    g.3 = g.3.min(e.day);
                    g.4 = g.4.max(e.day);
                }
                None => groups.push((e.project_id, *rate, e.minutes, e.day, e.day)),
            }
        }
        for (pos, (pid, rate, minutes, first, last)) in groups.iter().enumerate() {
            let name = self.project(*pid)?.map(|p| p.name).unwrap_or_default();
            let span = if first == last {
                first.format("%b %-d").to_string()
            } else {
                format!("{} – {}", first.format("%b %-d"), last.format("%b %-d"))
            };
            self.db.execute_with(
                "INSERT INTO lines (invoice_id, position, description, qty, price) VALUES (?, ?, ?, ?, ?)",
                &[
                    id.into(),
                    (pos as i64).into(),
                    format!("{name} ({span})").into(),
                    money::qty(*minutes).into(),
                    (*rate).into(),
                ],
            )?;
        }
        for (e, _) in &time {
            self.db.execute_with(
                "UPDATE entries SET invoice_id = ? WHERE id = ?",
                &[id.into(), e.id.into()],
            )?;
        }
        Ok(Some(id))
    }

    /// A draft invoice with no lines, on the client's terms.
    pub fn empty_invoice(&self, client: &Client, today: NaiveDate) -> Result<i64, Error> {
        let number = self.take_number(today)?;
        let due = today + chrono::Days::new(client.terms.max(0) as u64);
        let notes = self.setting_or("notes", "Thank you for your business.");
        self.db.insert_with(
            "INSERT INTO invoices (number, client_id, issued, due, status, tax, discount, notes, currency) VALUES (?, ?, ?, ?, 'draft', ?, 0, ?, ?)",
            &[
                number.into(),
                client.id.into(),
                today.to_string().into(),
                due.to_string().into(),
                client.tax.into(),
                notes.into(),
                client.currency.as_str().into(),
            ],
        )
    }

    pub fn add_line(
        &self,
        invoice_id: i64,
        description: &str,
        qty: f64,
        price: i64,
    ) -> Result<i64, Error> {
        self.db.insert_with(
            "INSERT INTO lines (invoice_id, position, description, qty, price) VALUES (?, (SELECT COALESCE(MAX(position), -1) + 1 FROM lines WHERE invoice_id = ?), ?, ?, ?)",
            &[invoice_id.into(), invoice_id.into(), description.into(), qty.into(), price.into()],
        )
    }

    pub fn remove_line(&self, line_id: i64) -> Result<(), Error> {
        self.db
            .execute_with("DELETE FROM lines WHERE id = ?", &[line_id.into()])?;
        Ok(())
    }

    pub fn save_invoice(&self, inv: &Invoice) -> Result<(), Error> {
        self.db.execute_with(
            "UPDATE invoices SET issued = ?, due = ?, status = ?, paid_on = ?, tax = ?, discount = ?, notes = ? WHERE id = ?",
            &[
                inv.issued.to_string().into(),
                inv.due.to_string().into(),
                inv.status.db().into(),
                inv.paid_on.map(|d| d.to_string()).unwrap_or_default().into(),
                inv.tax.into(),
                inv.discount.into(),
                inv.notes.as_str().into(),
                inv.id.into(),
            ],
        )?;
        Ok(())
    }

    pub fn set_status(
        &self,
        id: i64,
        status: Status,
        paid_on: Option<NaiveDate>,
    ) -> Result<(), Error> {
        self.db.execute_with(
            "UPDATE invoices SET status = ?, paid_on = ? WHERE id = ?",
            &[
                status.db().into(),
                paid_on.map(|d| d.to_string()).unwrap_or_default().into(),
                id.into(),
            ],
        )?;
        Ok(())
    }

    /// Deletes an invoice and its lines; its time is unbilled again.
    pub fn delete_invoice(&self, id: i64) -> Result<(), Error> {
        self.db.execute_with(
            "UPDATE entries SET invoice_id = NULL WHERE invoice_id = ?",
            &[id.into()],
        )?;
        self.db
            .execute_with("DELETE FROM lines WHERE invoice_id = ?", &[id.into()])?;
        self.db
            .execute_with("DELETE FROM invoices WHERE id = ?", &[id.into()])?;
        Ok(())
    }

    /// Everything, gone (the settings stay).
    pub fn delete_all(&self) -> Result<(), Error> {
        for t in ["lines", "invoices", "entries", "projects", "clients"] {
            self.db.execute(&format!("DELETE FROM {t}"))?;
        }
        self.set_setting("next_number", "1")?;
        self.clear_setting("timer_start")?;
        Ok(())
    }

    /// A copy of the database at `path` (consistent even while it's in use).
    pub fn backup(&self, path: &str) -> Result<(), Error> {
        let _ = std::fs::remove_file(path);
        self.db.execute_with("VACUUM INTO ?", &[path.into()])?;
        Ok(())
    }

    /// The minutes of every entry from `from` to `to`.
    pub fn minutes(&self, from: NaiveDate, to: NaiveDate) -> Result<i64, Error> {
        Ok(self
            .db
            .query_with(
                "SELECT COALESCE(SUM(minutes), 0) FROM entries WHERE day >= ? AND day <= ?",
                &[from.to_string().into(), to.to_string().into()],
            )?
            .rows
            .first()
            .map_or(0, |r| int(&r[0])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        date(s)
    }

    fn setup() -> (Store, Client, Project) {
        let s = Store::open("sqlite::memory:").unwrap();
        let mut c = Client {
            name: "Northwind".into(),
            currency: "USD".into(),
            rate: 9500,
            terms: 14,
            tax: 800,
            color: COLORS[0].into(),
            ..Default::default()
        };
        c.id = s.save_client(&c).unwrap();
        let mut p = Project {
            client_id: c.id,
            name: "Website".into(),
            color: COLORS[1].into(),
            ..Default::default()
        };
        p.id = s.save_project(&p).unwrap();
        (s, c, p)
    }

    fn log(s: &Store, p: &Project, day: &str, minutes: i64, billable: bool) -> i64 {
        s.save_entry(&Entry {
            id: 0,
            project_id: p.id,
            day: d(day),
            minutes,
            note: "work".into(),
            billable,
            invoice_id: None,
        })
        .unwrap()
    }

    #[test]
    fn time_is_invoiced_once_at_the_projects_rate() {
        let (s, c, mut p) = setup();
        log(&s, &p, "2026-11-03", 90, true);
        log(&s, &p, "2026-11-10", 60, true);
        log(&s, &p, "2026-11-11", 30, false);
        log(&s, &p, "2026-12-02", 45, true);
        // The project's own rate wins over the client's.
        p.rate = Some(12000);
        s.save_project(&p).unwrap();
        let id = s
            .create_invoice(&c, d("2026-11-01"), d("2026-11-30"), d("2026-12-01"))
            .unwrap()
            .unwrap();
        let inv = s.invoice(id).unwrap().unwrap();
        assert_eq!(inv.number, "INV-2026-001");
        assert_eq!(inv.due, d("2026-12-15"));
        let lines = s.lines(id).unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].qty, 2.5);
        assert_eq!(lines[0].price, 12000);
        assert_eq!(lines[0].description, "Website (Nov 3 – Nov 10)");
        let t = s.invoice_totals(&inv).unwrap();
        assert_eq!((t.subtotal, t.tax, t.total), (30000, 2400, 32400));
        // That time isn't offered again; December's still is.
        assert!(
            s.create_invoice(&c, d("2026-11-01"), d("2026-11-30"), d("2026-12-01"))
                .unwrap()
                .is_none()
        );
        assert_eq!(
            s.unbilled(None, d("2026-01-01"), d("2026-12-31"))
                .unwrap()
                .len(),
            1
        );
        // Deleting the invoice frees it.
        s.delete_invoice(id).unwrap();
        assert_eq!(
            s.unbilled(None, d("2026-01-01"), d("2026-12-31"))
                .unwrap()
                .len(),
            3
        );
        // Numbers aren't reused.
        let again = s
            .create_invoice(&c, d("2026-11-01"), d("2026-11-30"), d("2026-12-01"))
            .unwrap()
            .unwrap();
        assert_eq!(s.invoice(again).unwrap().unwrap().number, "INV-2026-002");
    }

    #[test]
    fn totals_take_the_discount_before_tax() {
        let inv = Invoice {
            id: 1,
            number: "x".into(),
            client_id: 1,
            issued: d("2026-12-01"),
            due: d("2026-12-15"),
            status: Status::Draft,
            paid_on: None,
            tax: 1000,
            discount: 5000,
            notes: String::new(),
            currency: "USD".into(),
        };
        let lines = [Line {
            id: 1,
            invoice_id: 1,
            description: "a".into(),
            qty: 1.5,
            price: 10001,
        }];
        let t = totals(&inv, &lines);
        assert_eq!(t.subtotal, 15002);
        assert_eq!(t.discount, 5000);
        assert_eq!(t.tax, 1000);
        assert_eq!(t.total, 11002);
        assert!(!inv.overdue(d("2026-12-20")));
        let sent = Invoice {
            status: Status::Sent,
            ..inv
        };
        assert_eq!(sent.status_label(d("2026-12-20")), "Overdue");
        assert_eq!(sent.status_label(d("2026-12-10")), "Sent");
    }

    #[test]
    fn a_client_with_invoices_is_archived_not_deleted() {
        let (s, c, p) = setup();
        log(&s, &p, "2026-11-03", 90, true);
        s.create_invoice(&c, d("2026-11-01"), d("2026-11-30"), d("2026-12-01"))
            .unwrap();
        assert!(!s.delete_client(c.id).unwrap());
        assert!(s.clients(false).unwrap().is_empty());
        assert_eq!(s.clients(true).unwrap().len(), 1);
        let (s, c, p) = setup();
        log(&s, &p, "2026-11-03", 90, true);
        assert!(s.delete_client(c.id).unwrap());
        assert!(
            s.entries(d("2026-01-01"), d("2026-12-31"))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn settings_and_lines() {
        let (s, c, _) = setup();
        assert_eq!(s.setting("x"), None);
        s.set_setting("x", "1").unwrap();
        s.set_setting("x", "2").unwrap();
        assert_eq!(s.setting("x").as_deref(), Some("2"));
        let id = s.empty_invoice(&c, d("2026-12-01")).unwrap();
        let a = s.add_line(id, "Hosting", 1.0, 5000).unwrap();
        s.add_line(id, "Domain", 2.0, 1200).unwrap();
        assert_eq!(s.lines(id).unwrap().len(), 2);
        s.remove_line(a).unwrap();
        assert_eq!(s.lines(id).unwrap()[0].description, "Domain");
    }
}
