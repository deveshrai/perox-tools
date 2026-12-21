//! The app's data, in SQLite (through perox-ui's `Database`): categories, transactions,
//! recurring rules, exchange rates and settings. Money is whole cents. Each transaction
//! keeps its own amount and currency, and its value in the base currency (negative for
//! spending), which every total uses.

use chrono::{Datelike, Months, NaiveDate};
use perox_ui::data::{Database, Error, Param};

/// The currencies offered, with their symbols.
pub const CURRENCIES: &[(&str, &str)] = &[
    ("USD", "$"),
    ("EUR", "€"),
    ("GBP", "£"),
    ("INR", "₹"),
    ("JPY", "¥"),
    ("CAD", "C$"),
    ("AUD", "A$"),
    ("CHF", "CHF "),
];

/// How often a rule repeats: weekly, monthly or yearly (the sheet's Repeat, minus Never).
pub const EVERY: &[&str] = &["week", "month", "year"];

#[derive(Debug, Clone, PartialEq)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub color: String,
    /// The monthly limit, in base cents.
    pub budget: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tx {
    pub id: i64,
    pub date: NaiveDate,
    pub income: bool,
    /// In its own currency, positive.
    pub amount: i64,
    pub currency: String,
    /// In the base currency: negative for spending.
    pub base: i64,
    pub category: i64,
    pub payee: String,
    pub tags: String,
    pub note: String,
    pub receipt: String,
    pub rule: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub id: i64,
    pub income: bool,
    pub amount: i64,
    pub currency: String,
    pub category: i64,
    pub payee: String,
    pub tags: String,
    pub note: String,
    /// `week`, `month` or `year`.
    pub every: String,
    pub next: NaiveDate,
    pub active: bool,
}

/// What the transactions list shows.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    /// `YYYY-MM`.
    pub month: String,
    pub text: String,
    /// `None`, `Some(false)` expenses, `Some(true)` income.
    pub income: Option<bool>,
    pub category: Option<i64>,
}

#[derive(Debug)]
pub struct Store {
    pub db: Database,
}

const SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS categories (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, color TEXT NOT NULL, budget INTEGER)",
    "CREATE TABLE IF NOT EXISTS transactions (id INTEGER PRIMARY KEY, date TEXT NOT NULL, kind TEXT NOT NULL, amount INTEGER NOT NULL, currency TEXT NOT NULL, amount_base INTEGER NOT NULL, category_id INTEGER NOT NULL, payee TEXT NOT NULL DEFAULT '', tags TEXT NOT NULL DEFAULT '', note TEXT NOT NULL DEFAULT '', receipt TEXT NOT NULL DEFAULT '', rule_id INTEGER)",
    "CREATE INDEX IF NOT EXISTS tx_date ON transactions (date)",
    "CREATE TABLE IF NOT EXISTS rules (id INTEGER PRIMARY KEY, kind TEXT NOT NULL, amount INTEGER NOT NULL, currency TEXT NOT NULL, category_id INTEGER NOT NULL, payee TEXT NOT NULL DEFAULT '', tags TEXT NOT NULL DEFAULT '', note TEXT NOT NULL DEFAULT '', every TEXT NOT NULL, next_date TEXT NOT NULL, active INTEGER NOT NULL DEFAULT 1)",
    "CREATE TABLE IF NOT EXISTS rates (code TEXT PRIMARY KEY, rate REAL NOT NULL)",
    "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
];

/// The categories a new ledger starts with.
pub const DEFAULT_CATEGORIES: &[(&str, &str)] = &[
    ("Housing", "#6366f1"),
    ("Groceries", "#10b981"),
    ("Dining", "#f59e0b"),
    ("Transport", "#0ea5e9"),
    ("Utilities", "#8b5cf6"),
    ("Fun", "#ec4899"),
    ("Health", "#14b8a6"),
    ("Shopping", "#ef4444"),
    ("Salary", "#22c55e"),
    ("Other", "#94a3b8"),
];

fn date(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or_default()
}

fn int(s: &str) -> i64 {
    s.parse().unwrap_or(0)
}

impl Store {
    /// Opens (creating) the ledger at `url` (`sqlite:/path/expenses.db`, `sqlite::memory:`).
    pub fn open(url: &str) -> Result<Self, Error> {
        let s = Store {
            db: Database::open(url)?,
        };
        for sql in SCHEMA {
            s.db.execute(sql)?;
        }
        if s.categories()?.is_empty() {
            for (name, color) in DEFAULT_CATEGORIES {
                s.add_category(name, color)?;
            }
        }
        Ok(s)
    }

    // --- Settings and rates ---

    pub fn setting(&self, key: &str) -> Option<String> {
        self.db
            .query_with("SELECT value FROM settings WHERE key = ?", &[key.into()])
            .ok()?
            .rows
            .first()
            .map(|r| r[0].clone())
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), Error> {
        self.db.execute_with(
            "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            &[key.into(), value.into()],
        )?;
        Ok(())
    }

    pub fn base(&self) -> String {
        self.setting("base").unwrap_or_else(|| "USD".into())
    }

    /// One unit of `code` in the base currency (1 for the base itself).
    pub fn rate(&self, code: &str) -> f64 {
        if code == self.base() {
            return 1.0;
        }
        self.db
            .query_with("SELECT rate FROM rates WHERE code = ?", &[code.into()])
            .ok()
            .and_then(|t| t.rows.first().and_then(|r| r[0].parse().ok()))
            .unwrap_or(1.0)
    }

    pub fn set_rate(&self, code: &str, rate: f64) -> Result<(), Error> {
        self.db.execute_with(
            "INSERT INTO rates (code, rate) VALUES (?, ?) ON CONFLICT(code) DO UPDATE SET rate = excluded.rate",
            &[code.into(), rate.into()],
        )?;
        self.rebase()
    }

    /// Every currency's rate, the base's excluded, in [`CURRENCIES`] order.
    pub fn rates(&self) -> Vec<(String, f64)> {
        let base = self.base();
        CURRENCIES
            .iter()
            .filter(|(c, _)| *c != base)
            .map(|(c, _)| ((*c).to_owned(), self.rate(c)))
            .collect()
    }

    /// Changes the base currency: rates are restated against it, and totals follow.
    pub fn set_base(&self, code: &str) -> Result<(), Error> {
        let old = self.base();
        if old == code {
            return Ok(());
        }
        let new_in_old = self.rate(code);
        let rates = self.rates();
        self.set_setting("base", code)?;
        self.db.execute("DELETE FROM rates")?;
        for (c, r) in rates.into_iter().chain([(old, 1.0)]) {
            if c != code && new_in_old > 0.0 {
                self.db.execute_with(
                    "INSERT INTO rates (code, rate) VALUES (?, ?)",
                    &[c.into(), (r / new_in_old).into()],
                )?;
            }
        }
        self.rebase()
    }

    /// Restates every transaction in the base currency (after a rate or the base changed).
    fn rebase(&self) -> Result<(), Error> {
        let base = self.base();
        let rates: Vec<(String, f64)> = self.rates();
        for (code, rate) in rates.iter().cloned().chain([(base, 1.0)]) {
            self.db.execute_with(
                "UPDATE transactions SET amount_base = CAST(ROUND(amount * ?) AS INTEGER) * (CASE kind WHEN 'income' THEN 1 ELSE -1 END) WHERE currency = ?",
                &[rate.into(), code.into()],
            )?;
        }
        Ok(())
    }

    /// `amount` of `currency`, in base cents, signed.
    pub fn to_base(&self, amount: i64, currency: &str, income: bool) -> i64 {
        let v = (amount as f64 * self.rate(currency)).round() as i64;
        if income { v } else { -v }
    }

    // --- Categories ---

    pub fn categories(&self) -> Result<Vec<Category>, Error> {
        Ok(self
            .db
            .query("SELECT id, name, color, budget FROM categories ORDER BY name")?
            .rows
            .into_iter()
            .map(|r| Category {
                id: int(&r[0]),
                name: r[1].clone(),
                color: r[2].clone(),
                budget: r[3].parse().ok(),
            })
            .collect())
    }

    pub fn add_category(&self, name: &str, color: &str) -> Result<i64, Error> {
        self.db.insert_with(
            "INSERT INTO categories (name, color) VALUES (?, ?)",
            &[name.trim().into(), color.into()],
        )
    }

    /// The category called `name` (any case), made if there's none.
    pub fn category_named(&self, name: &str) -> Result<i64, Error> {
        let name = if name.trim().is_empty() {
            "Other"
        } else {
            name.trim()
        };
        let t = self.db.query_with(
            "SELECT id FROM categories WHERE name = ? COLLATE NOCASE",
            &[name.into()],
        )?;
        match t.rows.first() {
            Some(r) => Ok(int(&r[0])),
            None => {
                let colors = [
                    "#6366f1", "#10b981", "#f59e0b", "#0ea5e9", "#8b5cf6", "#ec4899",
                ];
                let n = self.categories()?.len();
                self.add_category(name, colors[n % colors.len()])
            }
        }
    }

    pub fn set_budget(&self, category: i64, cents: Option<i64>) -> Result<(), Error> {
        self.db.execute_with(
            "UPDATE categories SET budget = ? WHERE id = ?",
            &[cents.into(), category.into()],
        )?;
        Ok(())
    }

    // --- Transactions ---

    fn tx_from(r: &[String]) -> Tx {
        Tx {
            id: int(&r[0]),
            date: date(&r[1]),
            income: r[2] == "income",
            amount: int(&r[3]),
            currency: r[4].clone(),
            base: int(&r[5]),
            category: int(&r[6]),
            payee: r[7].clone(),
            tags: r[8].clone(),
            note: r[9].clone(),
            receipt: r[10].clone(),
            rule: r[11].parse().ok(),
        }
    }

    const TX_COLUMNS: &str = "id, date, kind, amount, currency, amount_base, category_id, payee, tags, note, receipt, rule_id";

    /// The transactions `f` picks, newest first.
    pub fn transactions(&self, f: &Filter) -> Result<Vec<Tx>, Error> {
        let mut sql = format!("SELECT {} FROM transactions WHERE 1 = 1", Self::TX_COLUMNS);
        let mut params: Vec<Param> = Vec::new();
        if !f.month.is_empty() {
            sql.push_str(" AND substr(date, 1, 7) = ?");
            params.push(f.month.clone().into());
        }
        if !f.text.trim().is_empty() {
            sql.push_str(" AND (payee LIKE ? OR note LIKE ? OR tags LIKE ?)");
            let like = format!("%{}%", f.text.trim());
            params.extend([like.clone().into(), like.clone().into(), like.into()]);
        }
        if let Some(income) = f.income {
            sql.push_str(" AND kind = ?");
            params.push(if income { "income" } else { "expense" }.into());
        }
        if let Some(c) = f.category {
            sql.push_str(" AND category_id = ?");
            params.push(c.into());
        }
        sql.push_str(" ORDER BY date DESC, id DESC");
        Ok(self
            .db
            .query_with(&sql, &params)?
            .rows
            .iter()
            .map(|r| Self::tx_from(r))
            .collect())
    }

    pub fn transaction(&self, id: i64) -> Result<Option<Tx>, Error> {
        let sql = format!("SELECT {} FROM transactions WHERE id = ?", Self::TX_COLUMNS);
        Ok(self
            .db
            .query_with(&sql, &[id.into()])?
            .rows
            .first()
            .map(|r| Self::tx_from(r)))
    }

    /// Saves `t` (a new one when its id is 0); returns its id.
    pub fn save_tx(&self, t: &Tx) -> Result<i64, Error> {
        let base = self.to_base(t.amount, &t.currency, t.income);
        let kind = if t.income { "income" } else { "expense" };
        let values: Vec<Param> = vec![
            t.date.to_string().into(),
            kind.into(),
            t.amount.into(),
            t.currency.clone().into(),
            base.into(),
            t.category.into(),
            t.payee.clone().into(),
            t.tags.clone().into(),
            t.note.clone().into(),
            t.receipt.clone().into(),
            t.rule.into(),
        ];
        if t.id == 0 {
            self.db.insert_with(
                "INSERT INTO transactions (date, kind, amount, currency, amount_base, category_id, payee, tags, note, receipt, rule_id) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                &values,
            )
        } else {
            let mut v = values;
            v.push(t.id.into());
            self.db.execute_with(
                "UPDATE transactions SET date = ?, kind = ?, amount = ?, currency = ?, amount_base = ?, category_id = ?, payee = ?, tags = ?, note = ?, receipt = ?, rule_id = ? WHERE id = ?",
                &v,
            )?;
            Ok(t.id)
        }
    }

    pub fn delete_tx(&self, id: i64) -> Result<(), Error> {
        self.db
            .execute_with("DELETE FROM transactions WHERE id = ?", &[id.into()])?;
        Ok(())
    }

    /// Income and spending (positive) in base cents over `from..=to` (dates as text).
    pub fn totals(&self, from: &str, to: &str) -> Result<(i64, i64), Error> {
        let t = self.db.query_with(
            "SELECT COALESCE(SUM(CASE WHEN amount_base > 0 THEN amount_base END), 0), COALESCE(-SUM(CASE WHEN amount_base < 0 THEN amount_base END), 0) FROM transactions WHERE date >= ? AND date <= ?",
            &[from.into(), to.into()],
        )?;
        let r = t.rows.first().cloned().unwrap_or_default();
        Ok((
            r.first().map_or(0, |v| int(v)),
            r.get(1).map_or(0, |v| int(v)),
        ))
    }

    /// Spending (positive base cents) per category in a month, biggest first.
    pub fn spending_by_category(&self, month: &str) -> Result<Vec<(i64, i64)>, Error> {
        Ok(self
            .db
            .query_with(
                "SELECT category_id, -SUM(amount_base) FROM transactions WHERE kind = 'expense' AND substr(date, 1, 7) = ? GROUP BY category_id ORDER BY SUM(amount_base)",
                &[month.into()],
            )?
            .rows
            .iter()
            .map(|r| (int(&r[0]), int(&r[1])))
            .collect())
    }

    // --- Recurring rules ---

    pub fn rules(&self) -> Result<Vec<Rule>, Error> {
        Ok(self
            .db
            .query("SELECT id, kind, amount, currency, category_id, payee, tags, note, every, next_date, active FROM rules ORDER BY next_date, payee")?
            .rows
            .into_iter()
            .map(|r| Rule {
                id: int(&r[0]),
                income: r[1] == "income",
                amount: int(&r[2]),
                currency: r[3].clone(),
                category: int(&r[4]),
                payee: r[5].clone(),
                tags: r[6].clone(),
                note: r[7].clone(),
                every: r[8].clone(),
                next: date(&r[9]),
                active: r[10] == "1",
            })
            .collect())
    }

    pub fn save_rule(&self, r: &Rule) -> Result<i64, Error> {
        let kind = if r.income { "income" } else { "expense" };
        let values: Vec<Param> = vec![
            kind.into(),
            r.amount.into(),
            r.currency.clone().into(),
            r.category.into(),
            r.payee.clone().into(),
            r.tags.clone().into(),
            r.note.clone().into(),
            r.every.clone().into(),
            r.next.to_string().into(),
            r.active.into(),
        ];
        if r.id == 0 {
            self.db.insert_with(
                "INSERT INTO rules (kind, amount, currency, category_id, payee, tags, note, every, next_date, active) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                &values,
            )
        } else {
            let mut v = values;
            v.push(r.id.into());
            self.db.execute_with(
                "UPDATE rules SET kind = ?, amount = ?, currency = ?, category_id = ?, payee = ?, tags = ?, note = ?, every = ?, next_date = ?, active = ? WHERE id = ?",
                &v,
            )?;
            Ok(r.id)
        }
    }

    pub fn delete_rule(&self, id: i64) -> Result<(), Error> {
        self.db
            .execute_with("DELETE FROM rules WHERE id = ?", &[id.into()])?;
        // Transactions it posted stay, no longer tied to it.
        self.db.execute_with(
            "UPDATE transactions SET rule_id = NULL WHERE rule_id = ?",
            &[id.into()],
        )?;
        Ok(())
    }

    /// Posts every active rule's occurrences due on or before `today`, moving each rule's
    /// next date past it. Returns how many transactions were posted.
    pub fn post_due(&self, today: NaiveDate) -> Result<usize, Error> {
        let mut posted = 0;
        for mut r in self.rules()?.into_iter().filter(|r| r.active) {
            let start = r.next;
            while r.next <= today && posted < 10_000 {
                self.save_tx(&Tx {
                    id: 0,
                    date: r.next,
                    income: r.income,
                    amount: r.amount,
                    currency: r.currency.clone(),
                    base: 0,
                    category: r.category,
                    payee: r.payee.clone(),
                    tags: r.tags.clone(),
                    note: r.note.clone(),
                    receipt: String::new(),
                    rule: Some(r.id),
                })?;
                r.next = advance(r.next, &r.every);
                posted += 1;
            }
            if r.next != start {
                self.save_rule(&r)?;
            }
        }
        Ok(posted)
    }

    /// The active rules' occurrences after `today` and up to `end`, in base cents: the
    /// income and the spending (both positive) still to come.
    pub fn scheduled(&self, today: NaiveDate, end: NaiveDate) -> Result<(i64, i64), Error> {
        let (mut income, mut spending) = (0, 0);
        for r in self.rules()?.into_iter().filter(|r| r.active) {
            let mut d = r.next;
            while d <= end {
                if d > today {
                    let v = self.to_base(r.amount, &r.currency, r.income);
                    if v > 0 {
                        income += v;
                    } else {
                        spending -= v;
                    }
                }
                d = advance(d, &r.every);
            }
        }
        Ok((income, spending))
    }

    /// Deletes everything (categories come back as they started).
    pub fn clear(&self) -> Result<(), Error> {
        for t in ["transactions", "rules", "categories", "rates"] {
            self.db.execute(&format!("DELETE FROM {t}"))?;
        }
        for (name, color) in DEFAULT_CATEGORIES {
            self.add_category(name, color)?;
        }
        Ok(())
    }
}

/// The date one period (`week`, `month`, `year`) after `d`. Month ends stay month ends
/// as far as they can (Jan 31 → Feb 28).
pub fn advance(d: NaiveDate, every: &str) -> NaiveDate {
    match every {
        "week" => d + chrono::Duration::days(7),
        "year" => d.checked_add_months(Months::new(12)).unwrap_or(d),
        _ => d.checked_add_months(Months::new(1)).unwrap_or(d),
    }
}

/// The first and last day of the month `d` is in.
pub fn month_bounds(d: NaiveDate) -> (NaiveDate, NaiveDate) {
    let first = d.with_day(1).unwrap_or(d);
    let last = first
        .checked_add_months(Months::new(1))
        .and_then(|n| n.pred_opt())
        .unwrap_or(first);
    (first, last)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        date(s)
    }

    fn tx(store: &Store, day: &str, income: bool, cents: i64, cur: &str, cat: &str) -> i64 {
        let category = store.category_named(cat).unwrap();
        store
            .save_tx(&Tx {
                id: 0,
                date: d(day),
                income,
                amount: cents,
                currency: cur.into(),
                base: 0,
                category,
                payee: format!("{cat} shop"),
                tags: "test".into(),
                note: String::new(),
                receipt: String::new(),
                rule: None,
            })
            .unwrap()
    }

    #[test]
    fn totals_filters_and_currencies() {
        let s = Store::open("sqlite::memory:").unwrap();
        tx(&s, "2026-06-01", true, 500_000, "USD", "Salary");
        tx(&s, "2026-06-03", false, 12_000, "USD", "Groceries");
        s.set_rate("EUR", 1.10).unwrap();
        tx(&s, "2026-06-04", false, 10_000, "EUR", "Dining");
        tx(&s, "2026-05-20", false, 3_000, "USD", "Dining");
        assert_eq!(
            s.totals("2026-06-01", "2026-06-30").unwrap(),
            (500_000, 23_000)
        );
        let june = Filter {
            month: "2026-06".into(),
            ..Filter::default()
        };
        assert_eq!(s.transactions(&june).unwrap().len(), 3);
        let dining = Filter {
            category: Some(s.category_named("dining").unwrap()),
            ..Filter::default()
        };
        assert_eq!(s.transactions(&dining).unwrap().len(), 2);
        let words = Filter {
            text: "groceries".into(),
            ..Filter::default()
        };
        assert_eq!(s.transactions(&words).unwrap().len(), 1);
        // A rate changed: totals follow.
        s.set_rate("EUR", 1.20).unwrap();
        assert_eq!(s.totals("2026-06-01", "2026-06-30").unwrap().1, 24_000);
        // A new base: everything is restated in it.
        s.set_base("EUR").unwrap();
        assert!((s.rate("USD") - 1.0 / 1.2).abs() < 1e-9);
        assert_eq!(s.totals("2026-06-04", "2026-06-04").unwrap().1, 10_000);
        let by = s.spending_by_category("2026-06").unwrap();
        assert_eq!(by.len(), 2);
    }

    #[test]
    fn recurring_rules_post_what_is_due() {
        let s = Store::open("sqlite::memory:").unwrap();
        let rent = s.category_named("Housing").unwrap();
        let id = s
            .save_rule(&Rule {
                id: 0,
                income: false,
                amount: 145_000,
                currency: "USD".into(),
                category: rent,
                payee: "Rent".into(),
                tags: String::new(),
                note: String::new(),
                every: "month".into(),
                next: d("2026-04-01"),
                active: true,
            })
            .unwrap();
        assert_eq!(s.post_due(d("2026-06-15")).unwrap(), 3);
        assert_eq!(s.rules().unwrap()[0].next, d("2026-07-01"));
        assert_eq!(s.post_due(d("2026-06-15")).unwrap(), 0);
        assert_eq!(
            s.scheduled(d("2026-06-15"), d("2026-07-31")).unwrap(),
            (0, 145_000)
        );
        s.delete_rule(id).unwrap();
        assert!(s.rules().unwrap().is_empty());
        assert_eq!(s.transactions(&Filter::default()).unwrap().len(), 3);
        assert_eq!(advance(d("2026-01-31"), "month"), d("2026-02-28"));
        assert_eq!(month_bounds(d("2026-02-10")).1, d("2026-02-28"));
    }
}
