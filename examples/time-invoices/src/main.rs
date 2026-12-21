//! Time & Invoices: track time against clients' projects with a timer or by hand, turn
//! it into invoices, send them as PDFs, print them, and see what's unbilled, outstanding
//! and paid. Everything is kept in SQLite on the device.
//!
//! A PeroxIDE showcase sample. The window (`ui/main_window.slint`) and its parts
//! (`ui/parts/`) were made in PeroxIDE's form designer; each `callback` the window
//! declares is a method of `MainWindowHandlers` below. `BUILDING.md` tells how.

mod csvio;
mod invoice_pdf;
mod money;
mod sample;
mod store;

perox_ui::include_ui!();

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use chrono::{Datelike, Days, Local, Months, NaiveDate, TimeZone};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use money::{
    clock, currency_code, currency_index, hours, money, parse_amount, parse_minutes, parse_percent,
};
use store::{COLORS, Client, Filter, Invoice, Project, Status, Store};

const PAGES: [&str; 5] = ["dashboard", "time", "invoices", "clients", "settings"];

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn now_secs() -> i64 {
    Local::now().timestamp()
}

fn color(hex: &str) -> slint::Color {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x94a3b8);
    slint::Color::from_argb_encoded(0xff00_0000 | v)
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn strings(v: impl IntoIterator<Item = String>) -> ModelRc<SharedString> {
    model(v.into_iter().map(SharedString::from).collect())
}

fn initials(name: &str) -> String {
    let mut out: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .collect();
    if out.is_empty() {
        out.push('·');
    }
    out.to_uppercase()
}

/// `Dec 8`, or `Dec 8, 2025` in another year.
fn short_date(d: NaiveDate) -> String {
    if d.year() == today().year() {
        d.format("%b %-d").to_string()
    } else {
        d.format("%b %-d, %Y").to_string()
    }
}

fn long_date(d: NaiveDate) -> String {
    d.format("%b %-d, %Y").to_string()
}

fn parse_date(s: &str) -> Option<NaiveDate> {
    let t = s.trim();
    NaiveDate::parse_from_str(t, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(t, "%Y/%m/%d"))
        .ok()
}

/// The Monday of `d`'s week.
fn monday(d: NaiveDate) -> NaiveDate {
    d - Days::new(d.weekday().num_days_from_monday() as u64)
}

fn status_tint(label: &str) -> slint::Color {
    color(match label {
        "Paid" => "#059669",
        "Overdue" => "#dc2626",
        "Sent" => "#d97706",
        _ => "#64748b",
    })
}

/// Sums in several currencies: the business's first, then the others (`$2,480 + €900`).
fn sums(by: &BTreeMap<String, i64>, main: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(v) = by.get(main) {
        parts.push(money(*v, main));
    }
    for (c, v) in by {
        if c != main && *v != 0 {
            parts.push(money(*v, c));
        }
    }
    if parts.is_empty() {
        money(0, main)
    } else {
        parts.join(" + ")
    }
}

/// The business's currency's sum, and the others' (`+ €900`), for a tile's figure and note.
fn split_sums(by: &BTreeMap<String, i64>, main: &str) -> (String, String) {
    let others: Vec<String> = by
        .iter()
        .filter(|(c, v)| c.as_str() != main && **v != 0)
        .map(|(c, v)| format!("+ {}", money::short(*v, c)))
        .collect();
    (
        money(by.get(main).copied().unwrap_or(0), main),
        others.join(" "),
    )
}

fn with(note: String, others: &str) -> SharedString {
    if others.is_empty() {
        note.into()
    } else {
        format!("{others} · {note}").into()
    }
}

/// What the sheet is for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sheet {
    Entry(Option<i64>),
    Project(Option<i64>),
    NewInvoice,
    Line,
    Details,
}

struct App {
    store: Store,
    dir: PathBuf,
    /// The Monday of the week the Time page shows.
    week: NaiveDate,
    sheet: Sheet,
    /// The projects the combo boxes list, in their order.
    project_ids: Vec<i64>,
    /// The clients the New invoice sheet lists.
    client_ids: Vec<i64>,
    /// The invoices the list shows.
    filter: Filter,
    /// When Delete (an invoice, all data) was pressed once: a second press within 5 s does it.
    armed: Option<(String, Instant)>,
    logo: Option<perox_ui::image::RgbaImage>,
}

impl App {
    fn toast(&self, ui: &MainWindow, msg: impl Into<String>) {
        ui.set_toast("".into());
        ui.set_toast(msg.into().into());
    }

    fn failed(&self, ui: &MainWindow, what: &str, e: impl std::fmt::Display) {
        self.toast(ui, format!("Couldn't {what}: {e}"));
    }

    fn currency(&self) -> String {
        self.store.setting_or("currency", "USD")
    }

    fn business(&self) -> invoice_pdf::Business {
        let s = |k: &str| self.store.setting_or(k, "");
        invoice_pdf::Business {
            name: s("name"),
            address: s("address"),
            email: s("email"),
            phone: s("phone"),
            tax_id: s("tax_id"),
            payment: s("payment"),
            logo: self.logo.clone(),
        }
    }

    /// A pressed-twice check: true on the second press of `what` within 5 seconds.
    fn confirm(&mut self, what: &str) -> bool {
        if let Some((w, at)) = &self.armed
            && w == what
            && at.elapsed().as_secs() < 5
        {
            self.armed = None;
            return true;
        }
        self.armed = Some((what.to_owned(), Instant::now()));
        false
    }

    // ---- refreshing what's shown ----

    fn refresh(&mut self, ui: &MainWindow) {
        if let Err(e) = self.try_refresh(ui) {
            self.failed(ui, "read the data", e);
        }
    }

    fn try_refresh(&mut self, ui: &MainWindow) -> Result<(), perox_ui::data::Error> {
        let name = self.store.setting_or("name", "");
        ui.set_business(if name.is_empty() {
            "Freelance".into()
        } else {
            name.into()
        });
        ui.set_today(today().format("%A, %B %-d").to_string().into());
        self.load_projects(ui)?;
        self.refresh_timer(ui);
        match ui.get_page() {
            0 => self.dashboard(ui)?,
            1 => self.time_page(ui)?,
            2 => self.invoices_page(ui)?,
            3 => self.clients_page(ui)?,
            _ => {}
        }
        Ok(())
    }

    /// The projects the combo boxes offer: active ones of active clients.
    fn load_projects(&mut self, ui: &MainWindow) -> Result<(), perox_ui::data::Error> {
        let clients = self.store.clients(false)?;
        let mut names = Vec::new();
        self.project_ids.clear();
        for c in &clients {
            for p in self.store.projects(Some(c.id), false)? {
                names.push(format!("{} · {}", c.name, p.name));
                self.project_ids.push(p.id);
            }
        }
        ui.set_project_names(strings(names));
        self.client_ids = clients.iter().map(|c| c.id).collect();
        ui.set_client_names(strings(clients.iter().map(|c| c.name.clone())));
        Ok(())
    }

    /// An entry as a row: its project, client, colour and amount.
    fn entry_row(&self, e: &store::Entry, projects: &[Project], clients: &[Client]) -> Entry {
        let p = projects.iter().find(|p| p.id == e.project_id);
        let c = p.and_then(|p| clients.iter().find(|c| c.id == p.client_id));
        let rate = p.and_then(|p| p.rate).or(c.map(|c| c.rate)).unwrap_or(0);
        let cur = c.map_or("USD", |c| c.currency.as_str());
        Entry {
            id: e.id as i32,
            header: false,
            day: SharedString::new(),
            total: SharedString::new(),
            project: p
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "(deleted project)".into())
                .into(),
            client: c.map(|c| c.name.clone()).unwrap_or_default().into(),
            color: color(p.map_or("#94a3b8", |p| p.color.as_str())),
            note: e.note.clone().into(),
            duration: clock(e.minutes).into(),
            amount: money(money::amount(e.minutes, rate), cur).into(),
            billed: e.invoice_id.is_some(),
            billable: e.billable,
        }
    }

    fn dashboard(&mut self, ui: &MainWindow) -> Result<(), perox_ui::data::Error> {
        let t = today();
        let main = self.currency();
        let week = self.store.minutes(monday(t), t)?;
        ui.set_stat_week(hours(week).into());
        let goal: i64 = self.store.setting_or("goal", "32").parse().unwrap_or(32);
        ui.set_stat_week_note(
            if goal > 0 {
                format!("of {goal} h goal")
            } else {
                "since Monday".into()
            }
            .into(),
        );

        // Unbilled time, by currency.
        let clients = self.store.clients(true)?;
        let projects = self.store.projects(None, true)?;
        let cur_of = |pid: i64| {
            projects
                .iter()
                .find(|p| p.id == pid)
                .and_then(|p| clients.iter().find(|c| c.id == p.client_id))
                .map_or(main.clone(), |c| c.currency.clone())
        };
        let mut unbilled: BTreeMap<String, i64> = BTreeMap::new();
        let mut unbilled_min = 0;
        for (e, rate) in self
            .store
            .unbilled(None, store::all_time().0, store::all_time().1)?
        {
            *unbilled.entry(cur_of(e.project_id)).or_default() += money::amount(e.minutes, rate);
            unbilled_min += e.minutes;
        }
        let (value, others) = split_sums(&unbilled, &main);
        ui.set_stat_unbilled(value.into());
        ui.set_stat_unbilled_note(with(
            format!("{} not invoiced", hours(unbilled_min)),
            &others,
        ));

        // Outstanding, paid this year, and the months' earnings.
        let mut outstanding: BTreeMap<String, i64> = BTreeMap::new();
        let (mut open, mut overdue) = (0, 0);
        let mut paid_year: BTreeMap<String, i64> = BTreeMap::new();
        let first = t.with_day(1).unwrap_or(t);
        let months: Vec<NaiveDate> = (0..6)
            .rev()
            .filter_map(|m| first.checked_sub_months(Months::new(m)))
            .collect();
        let mut by_month = vec![0i64; months.len()];
        let mut due_soon = Vec::new();
        let all = self.store.invoices(Filter::All)?;
        for inv in &all {
            let total = self.store.invoice_totals(inv)?.total;
            match inv.status {
                Status::Sent => {
                    *outstanding.entry(inv.currency.clone()).or_default() += total;
                    open += 1;
                    if inv.overdue(t) {
                        overdue += 1;
                    }
                    due_soon.push((inv.clone(), total));
                }
                Status::Paid => {
                    let on = inv.paid_on.unwrap_or(inv.issued);
                    if on.year() == t.year() {
                        *paid_year.entry(inv.currency.clone()).or_default() += total;
                    }
                    if inv.currency == main
                        && let Some(i) = months
                            .iter()
                            .position(|m| m.year() == on.year() && m.month() == on.month())
                    {
                        by_month[i] += total;
                    }
                }
                Status::Draft => {}
            }
        }
        let (value, others) = split_sums(&outstanding, &main);
        ui.set_stat_outstanding(value.into());
        ui.set_stat_outstanding_note(with(
            match (open, overdue) {
                (0, _) => "nothing waiting".to_owned(),
                (n, 0) => format!("{n} invoice{}", if n == 1 { "" } else { "s" }),
                (n, o) => format!("{n} unpaid, {o} overdue"),
            },
            &others,
        ));
        let (value, others) = split_sums(&paid_year, &main);
        ui.set_stat_paid(value.into());
        ui.set_stat_paid_note(with(format!("in {}", t.year()), &others));
        let top = by_month.iter().copied().max().unwrap_or(0).max(1);
        ui.set_bars(model(
            months
                .iter()
                .zip(&by_month)
                .enumerate()
                .map(|(i, (m, v))| Bar {
                    label: m.format("%b").to_string().into(),
                    value: *v as f32 / top as f32,
                    amount: if *v > 0 {
                        money::short(*v, &main)
                    } else {
                        String::new()
                    }
                    .into(),
                    current: i == months.len() - 1,
                })
                .collect(),
        ));
        ui.set_chart_note(format!("Paid in {main}, by month").into());
        due_soon.sort_by_key(|(i, _)| i.due);
        ui.set_due_soon(model(
            due_soon
                .iter()
                .take(4)
                .map(|(inv, total)| self.invoice_item(inv, *total, &clients, false))
                .collect(),
        ));
        let recent = self.store.recent_entries(5)?;
        ui.set_recent(model(
            recent
                .iter()
                .map(|e| self.entry_row(e, &projects, &clients))
                .collect(),
        ));
        Ok(())
    }

    fn time_page(&mut self, ui: &MainWindow) -> Result<(), perox_ui::data::Error> {
        let end = self.week + Days::new(6);
        let same_month = self.week.month() == end.month();
        ui.set_week_label(
            if same_month {
                format!(
                    "{} – {}, {}",
                    self.week.format("%b %-d"),
                    end.format("%-d"),
                    end.year()
                )
            } else {
                format!(
                    "{} – {}, {}",
                    self.week.format("%b %-d"),
                    end.format("%b %-d"),
                    end.year()
                )
            }
            .into(),
        );
        let entries = self.store.entries(self.week, end)?;
        let clients = self.store.clients(true)?;
        let projects = self.store.projects(None, true)?;
        let mut rows = Vec::new();
        let mut total = 0;
        let t = today();
        let mut i = 0;
        while i < entries.len() {
            let day = entries[i].day;
            let same: Vec<&store::Entry> =
                entries[i..].iter().take_while(|e| e.day == day).collect();
            let mins: i64 = same.iter().map(|e| e.minutes).sum();
            total += mins;
            let label = if day == t {
                "TODAY".to_owned()
            } else if Some(day) == t.pred_opt() {
                "YESTERDAY".to_owned()
            } else {
                day.format("%A, %b %-d").to_string().to_uppercase()
            };
            rows.push(Entry {
                header: true,
                day: label.into(),
                total: clock(mins).into(),
                ..Default::default()
            });
            for e in &same {
                rows.push(self.entry_row(e, &projects, &clients));
            }
            i += same.len();
        }
        ui.set_entries(model(rows));
        ui.set_week_total(clock(total).into());
        Ok(())
    }

    fn invoice_item(
        &self,
        inv: &Invoice,
        total: i64,
        clients: &[Client],
        selected: bool,
    ) -> InvoiceItem {
        let label = inv.status_label(today());
        InvoiceItem {
            id: inv.id as i32,
            number: inv.number.clone().into(),
            client: clients
                .iter()
                .find(|c| c.id == inv.client_id)
                .map(|c| c.name.clone())
                .unwrap_or_default()
                .into(),
            issued: short_date(inv.issued).into(),
            due: short_date(inv.due).into(),
            amount: money(total, &inv.currency).into(),
            status: label.into(),
            tint: status_tint(label),
            selected,
        }
    }

    fn invoices_page(&mut self, ui: &MainWindow) -> Result<(), perox_ui::data::Error> {
        let clients = self.store.clients(true)?;
        let list = self.store.invoices(self.filter)?;
        let selected = ui.get_inv_selected() as i64;
        let mut items = Vec::new();
        for inv in &list {
            let total = self.store.invoice_totals(inv)?.total;
            items.push(self.invoice_item(inv, total, &clients, inv.id == selected));
        }
        ui.set_invoices(model(items));
        // The summary: what's unpaid, across every invoice.
        let mut open: BTreeMap<String, i64> = BTreeMap::new();
        let mut n = 0;
        for inv in self.store.invoices(Filter::Unpaid)? {
            *open.entry(inv.currency.clone()).or_default() +=
                self.store.invoice_totals(&inv)?.total;
            n += 1;
        }
        ui.set_invoice_summary(
            if n == 0 {
                "Everything's paid".to_owned()
            } else {
                format!("{n} unpaid · {} outstanding", sums(&open, &self.currency()))
            }
            .into(),
        );
        self.show_invoice(ui, selected)
    }

    /// The picked invoice as it will print.
    fn show_invoice(&mut self, ui: &MainWindow, id: i64) -> Result<(), perox_ui::data::Error> {
        let Some(inv) = self.store.invoice(id)? else {
            ui.set_inv_selected(-1);
            return Ok(());
        };
        ui.set_inv_selected(id as i32);
        let client = self.store.client(inv.client_id)?.unwrap_or_default();
        let lines = self.store.lines(id)?;
        let t = store::totals(&inv, &lines);
        let cur = inv.currency.as_str();
        let label = inv.status_label(today());
        let biz = self.business();
        let from_address = [biz.address.replace('\n', ", "), biz.email.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        ui.set_inv(InvoiceView {
            number: inv.number.clone().into(),
            client: client.name.clone().into(),
            client_address: [client.contact.clone(), client.address.clone()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
                .into(),
            client_email: client.email.clone().into(),
            issued: long_date(inv.issued).into(),
            due: long_date(inv.due).into(),
            status: label.into(),
            tint: status_tint(label),
            subtotal: money(t.subtotal, cur).into(),
            tax_label: if inv.tax > 0 {
                format!("Tax ({}%)", money::percent(inv.tax))
            } else {
                "Tax".into()
            }
            .into(),
            tax: money(t.tax, cur).into(),
            discount: if t.discount > 0 {
                format!("-{}", money(t.discount, cur))
            } else {
                String::new()
            }
            .into(),
            total: money(t.total, cur).into(),
            notes: inv.notes.clone().into(),
            paid_on: inv.paid_on.map(long_date).unwrap_or_default().into(),
            editable: inv.status == Status::Draft,
            from_name: if biz.name.is_empty() {
                "Your business (Settings)".into()
            } else {
                biz.name.into()
            },
            from_address: from_address.into(),
        });
        ui.set_lines(model(
            lines
                .iter()
                .map(|l| Line {
                    id: l.id as i32,
                    description: l.description.clone().into(),
                    qty: money::qty_text(l.qty).into(),
                    rate: money(l.price, cur).into(),
                    amount: money(l.amount(), cur).into(),
                })
                .collect(),
        ));
        Ok(())
    }

    fn clients_page(&mut self, ui: &MainWindow) -> Result<(), perox_ui::data::Error> {
        let clients = self.store.clients(false)?;
        let selected = ui.get_client_selected() as i64;
        let mut items = Vec::new();
        for c in &clients {
            let projects = self.store.projects(Some(c.id), false)?;
            let unbilled: i64 = self
                .store
                .unbilled(Some(c.id), store::all_time().0, store::all_time().1)?
                .iter()
                .map(|(e, r)| money::amount(e.minutes, *r))
                .sum();
            items.push(ClientItem {
                id: c.id as i32,
                name: c.name.clone().into(),
                initials: initials(&c.name).into(),
                color: color(&c.color),
                detail: format!(
                    "{} project{} · {}/h",
                    projects.len(),
                    if projects.len() == 1 { "" } else { "s" },
                    money(c.rate, &c.currency)
                )
                .into(),
                amount: if unbilled > 0 {
                    money::short(unbilled, &c.currency)
                } else {
                    String::new()
                }
                .into(),
                selected: c.id == selected,
                muted: false,
            });
        }
        ui.set_clients(model(items));
        ui.set_clients_note(
            match clients.len() {
                0 => "Add the people and companies you work for".to_owned(),
                1 => "1 client".to_owned(),
                n => format!("{n} clients"),
            }
            .into(),
        );
        if selected > 0 {
            self.show_client(ui, selected)?;
        }
        Ok(())
    }

    fn show_client(&mut self, ui: &MainWindow, id: i64) -> Result<(), perox_ui::data::Error> {
        let Some(c) = self.store.client(id)? else {
            ui.set_client_selected(0);
            return Ok(());
        };
        ui.set_client_selected(id as i32);
        ui.set_c_name(c.name.clone().into());
        ui.set_c_contact(c.contact.clone().into());
        ui.set_c_email(c.email.clone().into());
        ui.set_c_address(c.address.clone().into());
        ui.set_c_currency(currency_index(&c.currency));
        ui.set_c_rate(money::plain(c.rate, &c.currency).into());
        ui.set_c_terms(c.terms.to_string().into());
        ui.set_c_tax(money::percent(c.tax).into());
        let t = today();
        let first = t.with_day(1).unwrap_or(t);
        let projects = self.store.projects(Some(c.id), true)?;
        let mut month_min = 0;
        for e in self.store.entries(first, t)? {
            if projects.iter().any(|p| p.id == e.project_id) {
                month_min += e.minutes;
            }
        }
        ui.set_c_hours(hours(month_min).into());
        let unbilled: i64 = self
            .store
            .unbilled(Some(c.id), store::all_time().0, store::all_time().1)?
            .iter()
            .map(|(e, r)| money::amount(e.minutes, *r))
            .sum();
        ui.set_c_unbilled(money(unbilled, &c.currency).into());
        let mut outstanding = 0;
        for inv in self.store.client_invoices(c.id)? {
            if inv.status == Status::Sent {
                outstanding += self.store.invoice_totals(&inv)?.total;
            }
        }
        ui.set_c_outstanding(money(outstanding, &c.currency).into());
        let mut rows = Vec::new();
        for p in &projects {
            let used = self.store.project_minutes(p.id)?;
            let rate = p.rate.unwrap_or(c.rate);
            let budget = if p.budget > 0 {
                format!("{} of {}", hours(used), hours(p.budget))
            } else {
                hours(used)
            };
            rows.push(ClientItem {
                id: p.id as i32,
                name: if p.archived {
                    format!("{} (archived)", p.name)
                } else {
                    p.name.clone()
                }
                .into(),
                initials: initials(&p.name).into(),
                color: color(&p.color),
                detail: format!("{}/h · {budget}", money(rate, &c.currency)).into(),
                amount: SharedString::new(),
                selected: false,
                muted: p.archived,
            });
        }
        ui.set_client_projects(model(rows));
        Ok(())
    }

    // ---- the timer ----

    fn timer_start(&self) -> Option<i64> {
        self.store
            .setting("timer_start")
            .and_then(|s| s.parse().ok())
    }

    fn refresh_timer(&self, ui: &MainWindow) {
        let Some(start) = self.timer_start() else {
            ui.set_timer_running(false);
            return;
        };
        ui.set_timer_running(true);
        let secs = (now_secs() - start).max(0);
        ui.set_timer_text(format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60).into());
        let pid: i64 = self
            .store
            .setting_or("timer_project", "0")
            .parse()
            .unwrap_or(0);
        let project = self.store.project(pid).ok().flatten();
        let client = project
            .as_ref()
            .and_then(|p| self.store.client(p.client_id).ok().flatten());
        let note = self.store.setting_or("timer_note", "");
        let mut label = match (&client, &project) {
            (Some(c), Some(p)) => format!("{} · {}", c.name, p.name),
            _ => "A project".into(),
        };
        if !note.is_empty() {
            label = format!("{label} — {note}");
        }
        ui.set_timer_label(label.into());
    }

    // ---- the sheet ----

    fn open_sheet(&mut self, ui: &MainWindow, sheet: Sheet, title: &str) {
        self.sheet = sheet;
        ui.set_sheet_error("".into());
        ui.set_sheet_title(title.into());
        ui.set_sheet(
            match sheet {
                Sheet::Entry(_) => "entry",
                Sheet::Project(_) => "project",
                Sheet::NewInvoice => "invoice",
                Sheet::Line => "line",
                Sheet::Details => "details",
            }
            .into(),
        );
    }

    fn close_sheet(&self, ui: &MainWindow) {
        ui.set_sheet("".into());
        ui.set_sheet_error("".into());
    }

    fn sheet_error(&self, ui: &MainWindow, msg: &str) {
        ui.set_sheet_error(msg.into());
    }

    fn invoice_preview(&self, ui: &MainWindow) {
        let Some(cid) = self.client_ids.get(ui.get_n_client() as usize).copied() else {
            ui.set_n_preview("Add a client first (Clients page).".into());
            return;
        };
        let (from, to) = (parse_date(&ui.get_n_from()), parse_date(&ui.get_n_to()));
        let (Some(from), Some(to)) = (from, to) else {
            ui.set_n_preview("Dates are written 2026-11-30.".into());
            return;
        };
        let cur = self
            .store
            .client(cid)
            .ok()
            .flatten()
            .map_or("USD".to_owned(), |c| c.currency);
        match self.store.unbilled(Some(cid), from, to) {
            Ok(t) if t.is_empty() => ui.set_n_preview(
                "No unbilled time then: the draft starts empty, for lines you add.".into(),
            ),
            Ok(t) => {
                let mins: i64 = t.iter().map(|(e, _)| e.minutes).sum();
                let amount: i64 = t.iter().map(|(e, r)| money::amount(e.minutes, *r)).sum();
                ui.set_n_preview(
                    format!(
                        "{} of unbilled time in {} entr{}, {} before tax.",
                        hours(mins),
                        t.len(),
                        if t.len() == 1 { "y" } else { "ies" },
                        money(amount, &cur)
                    )
                    .into(),
                );
            }
            Err(e) => ui.set_n_preview(e.to_string().into()),
        }
    }

    fn selected_invoice(&self, ui: &MainWindow) -> Option<Invoice> {
        self.store
            .invoice(ui.get_inv_selected() as i64)
            .ok()
            .flatten()
    }

    /// The selected invoice as a PDF document.
    fn invoice_document(
        &self,
        ui: &MainWindow,
    ) -> Result<(Invoice, perox_ui::pdf::Document), String> {
        let inv = self.selected_invoice(ui).ok_or("no invoice is picked")?;
        let client = self
            .store
            .client(inv.client_id)
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        let lines = self.store.lines(inv.id).map_err(|e| e.to_string())?;
        let t = store::totals(&inv, &lines);
        let doc = invoice_pdf::render(
            &self.business(),
            &client,
            &inv,
            &lines,
            &t,
            inv.status_label(today()),
        );
        Ok((inv, doc))
    }

    fn load_logo(&mut self, ui: &MainWindow) {
        let file = self.dir.join("logo.png");
        self.logo = perox_ui::image::open(&file).ok().map(|i| i.to_rgba8());
        match (&self.logo, slint::Image::load_from_path(&file)) {
            (Some(_), Ok(img)) => {
                ui.set_logo(img);
                ui.set_has_logo(true);
            }
            _ => ui.set_has_logo(false),
        }
    }

    fn load_settings(&self, ui: &MainWindow) {
        let s = |k: &str, d: &str| SharedString::from(self.store.setting_or(k, d));
        ui.set_s_name(s("name", ""));
        ui.set_s_email(s("email", ""));
        ui.set_s_phone(s("phone", ""));
        ui.set_s_address(s("address", ""));
        ui.set_s_tax_id(s("tax_id", ""));
        ui.set_s_payment(s("payment", ""));
        ui.set_s_prefix(s("prefix", "INV-"));
        ui.set_s_next(s("next_number", "1"));
        ui.set_s_terms(s("terms", "14"));
        ui.set_s_tax(money::percent(self.store.setting_or("tax", "0").parse().unwrap_or(0)).into());
        let cur = self.currency();
        ui.set_s_rate(
            money::plain(
                self.store
                    .setting_or("rate", "9000")
                    .parse()
                    .unwrap_or(9000),
                &cur,
            )
            .into(),
        );
        ui.set_s_goal(s("goal", "32"));
        ui.set_s_currency(currency_index(&cur));
    }

    fn set_week(&mut self, ui: &MainWindow, week: NaiveDate) {
        self.week = week;
        self.refresh(ui);
    }
}

impl MainWindowHandlers for App {
    fn page_changed(&mut self, ui: &MainWindow, _index: i32) {
        self.refresh(ui);
    }

    // ---- time ----

    fn timer_toggle(&mut self, ui: &MainWindow) {
        if let Some(start) = self.timer_start() {
            // Stop: the time becomes an entry, on the day it started.
            let pid: i64 = self
                .store
                .setting_or("timer_project", "0")
                .parse()
                .unwrap_or(0);
            let minutes = ((now_secs() - start) as f64 / 60.0).round().max(1.0) as i64;
            let day = Local
                .timestamp_opt(start, 0)
                .single()
                .map_or_else(today, |t| t.date_naive());
            let note = self.store.setting_or("timer_note", "");
            let _ = self.store.clear_setting("timer_start");
            if self.store.project(pid).ok().flatten().is_some() {
                let r = self.store.save_entry(&store::Entry {
                    id: 0,
                    project_id: pid,
                    day,
                    minutes,
                    note,
                    billable: true,
                    invoice_id: None,
                });
                match r {
                    Ok(_) => self.toast(ui, format!("Saved {} of time", clock(minutes))),
                    Err(e) => self.failed(ui, "save the time", e),
                }
            }
            ui.set_timer_note("".into());
        } else {
            let Some(pid) = self
                .project_ids
                .get(ui.get_timer_project() as usize)
                .copied()
            else {
                self.toast(ui, "Add a client and a project first (Clients page).");
                return;
            };
            let _ = self.store.set_setting("timer_project", &pid.to_string());
            let _ = self
                .store
                .set_setting("timer_note", ui.get_timer_note().trim());
            let _ = self
                .store
                .set_setting("timer_start", &now_secs().to_string());
        }
        self.refresh(ui);
    }

    fn tick(&mut self, ui: &MainWindow) {
        self.refresh_timer(ui);
    }

    fn prev_week(&mut self, ui: &MainWindow) {
        self.set_week(ui, self.week - Days::new(7));
    }

    fn next_week(&mut self, ui: &MainWindow) {
        self.set_week(ui, self.week + Days::new(7));
    }

    fn this_week(&mut self, ui: &MainWindow) {
        self.set_week(ui, monday(today()));
    }

    fn new_entry(&mut self, ui: &MainWindow) {
        if self.project_ids.is_empty() {
            self.toast(ui, "Add a client and a project first (Clients page).");
            return;
        }
        ui.set_e_date(today().to_string().into());
        ui.set_e_hours("".into());
        ui.set_e_note("".into());
        ui.set_e_billable(true);
        ui.set_e_existing(false);
        ui.set_e_project(ui.get_timer_project());
        self.open_sheet(ui, Sheet::Entry(None), "Add time");
    }

    fn entry_clicked(&mut self, ui: &MainWindow, id: i32) {
        let Ok(Some(e)) = self.store.entry(id.into()) else {
            return;
        };
        ui.set_e_date(e.day.to_string().into());
        ui.set_e_hours(clock(e.minutes).into());
        ui.set_e_note(e.note.clone().into());
        ui.set_e_billable(e.billable);
        ui.set_e_existing(true);
        ui.set_e_project(
            self.project_ids
                .iter()
                .position(|p| *p == e.project_id)
                .unwrap_or(0) as i32,
        );
        let title = if e.invoice_id.is_some() {
            "Edit time (invoiced)"
        } else {
            "Edit time"
        };
        self.open_sheet(ui, Sheet::Entry(Some(e.id)), title);
    }

    fn save_entry(&mut self, ui: &MainWindow) {
        let Sheet::Entry(id) = self.sheet else { return };
        let Some(project_id) = self.project_ids.get(ui.get_e_project() as usize).copied() else {
            return self.sheet_error(ui, "Pick a project.");
        };
        let Some(day) = parse_date(&ui.get_e_date()) else {
            return self.sheet_error(ui, "The date is written 2026-12-08.");
        };
        let Some(minutes) = parse_minutes(&ui.get_e_hours()) else {
            return self.sheet_error(ui, "Hours are written 1:30, 1.5 or 90m (up to 24 h).");
        };
        let old = id.and_then(|i| self.store.entry(i).ok().flatten());
        let e = store::Entry {
            id: id.unwrap_or(0),
            project_id,
            day,
            minutes,
            note: ui.get_e_note().trim().to_owned(),
            billable: ui.get_e_billable(),
            invoice_id: old.and_then(|o| o.invoice_id),
        };
        match self.store.save_entry(&e) {
            Ok(_) => {
                self.close_sheet(ui);
                // Show the week it's in.
                self.week = monday(day);
                self.toast(ui, format!("Saved {}", clock(minutes)));
                self.refresh(ui);
            }
            Err(err) => self.sheet_error(ui, &err.to_string()),
        }
    }

    fn delete_entry(&mut self, ui: &MainWindow) {
        let Sheet::Entry(Some(id)) = self.sheet else {
            return;
        };
        if let Err(e) = self.store.delete_entry(id) {
            return self.sheet_error(ui, &e.to_string());
        }
        self.close_sheet(ui);
        self.toast(ui, "Deleted");
        self.refresh(ui);
    }

    fn date_picked(&mut self, ui: &MainWindow, year: i32, month: i32, day: i32) {
        let Some(d) = NaiveDate::from_ymd_opt(year, month as u32, day as u32) else {
            return;
        };
        if ui.get_date_target() == "entry" {
            ui.set_e_date(d.to_string().into());
        }
    }

    // ---- invoices ----

    fn filter_changed(&mut self, ui: &MainWindow, index: i32) {
        self.filter = match index {
            1 => Filter::Drafts,
            2 => Filter::Unpaid,
            3 => Filter::Paid,
            _ => Filter::All,
        };
        self.refresh(ui);
    }

    fn invoice_clicked(&mut self, ui: &MainWindow, id: i32) {
        ui.set_inv_selected(id);
        ui.set_inv_open(true);
        self.refresh(ui);
    }

    fn new_invoice(&mut self, ui: &MainWindow) {
        if self.client_ids.is_empty() {
            self.toast(ui, "Add a client first (Clients page).");
            return;
        }
        // Last month's time, by default (this month's if last month had none).
        let t = today();
        let first = t.with_day(1).unwrap_or(t);
        let last_first = first.checked_sub_months(Months::new(1)).unwrap_or(first);
        let last_end = first.pred_opt().unwrap_or(first);
        let cid = self
            .client_ids
            .get(ui.get_n_client().max(0) as usize)
            .copied()
            .unwrap_or(self.client_ids[0]);
        let has_last = self
            .store
            .unbilled(Some(cid), last_first, last_end)
            .is_ok_and(|v| !v.is_empty());
        let (from, to) = if has_last {
            (last_first, last_end)
        } else {
            (first, t)
        };
        ui.set_n_from(from.to_string().into());
        ui.set_n_to(to.to_string().into());
        self.invoice_preview(ui);
        self.open_sheet(ui, Sheet::NewInvoice, "New invoice");
    }

    fn invoice_client_changed(&mut self, ui: &MainWindow) {
        self.invoice_preview(ui);
    }

    fn create_invoice(&mut self, ui: &MainWindow) {
        let Some(cid) = self.client_ids.get(ui.get_n_client() as usize).copied() else {
            return self.sheet_error(ui, "Pick a client.");
        };
        let (Some(from), Some(to)) = (parse_date(&ui.get_n_from()), parse_date(&ui.get_n_to()))
        else {
            return self.sheet_error(ui, "Dates are written 2026-11-30.");
        };
        if from > to {
            return self.sheet_error(ui, "The first date is after the second.");
        }
        let Ok(Some(client)) = self.store.client(cid) else {
            return;
        };
        let made = match self.store.create_invoice(&client, from, to, today()) {
            Ok(Some(id)) => Ok(id),
            Ok(None) => self.store.empty_invoice(&client, today()),
            Err(e) => Err(e),
        };
        match made {
            Ok(id) => {
                self.close_sheet(ui);
                self.filter = Filter::All;
                ui.set_invoice_filter(0);
                ui.set_inv_selected(id as i32);
                ui.set_inv_open(true);
                ui.set_page(2);
                self.toast(ui, "Draft made: check it, then Mark as sent");
                self.refresh(ui);
            }
            Err(e) => self.sheet_error(ui, &e.to_string()),
        }
    }

    fn mark_sent(&mut self, ui: &MainWindow) {
        let Some(inv) = self.selected_invoice(ui) else {
            return;
        };
        match self.store.set_status(inv.id, Status::Sent, None) {
            Ok(()) => self.toast(ui, format!("{} is sent", inv.number)),
            Err(e) => self.failed(ui, "change it", e),
        }
        self.refresh(ui);
    }

    fn mark_paid(&mut self, ui: &MainWindow) {
        let Some(inv) = self.selected_invoice(ui) else {
            return;
        };
        match self.store.set_status(inv.id, Status::Paid, Some(today())) {
            Ok(()) => self.toast(ui, format!("{} is paid", inv.number)),
            Err(e) => self.failed(ui, "change it", e),
        }
        self.refresh(ui);
    }

    fn export_pdf(&mut self, ui: &MainWindow) {
        let (inv, doc) = match self.invoice_document(ui) {
            Ok(d) => d,
            Err(e) => return self.failed(ui, "make the PDF", e),
        };
        let filters = [("PDF document", &["pdf"][..])];
        let Some(path) = perox_ui::files::save(
            ui,
            "Save the invoice",
            &format!("{}.pdf", inv.number),
            &filters,
        ) else {
            return;
        };
        match doc.save(&path) {
            Ok(()) => {
                self.toast(
                    ui,
                    format!(
                        "Saved {}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ),
                );
                let _ = perox_ui::system::open(&path);
            }
            Err(e) => self.failed(ui, "save the PDF", e),
        }
    }

    fn print_invoice(&mut self, ui: &MainWindow) {
        let (inv, doc) = match self.invoice_document(ui) {
            Ok(d) => d,
            Err(e) => return self.failed(ui, "make the PDF", e),
        };
        let dir = self.dir.join("print");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("{}.pdf", inv.number));
        let r = doc
            .save(&path)
            .map_err(|e| e.to_string())
            .and_then(|()| perox_ui::system::print(&path));
        if let Err(e) = r {
            self.failed(ui, "print", e);
        }
    }

    fn email_invoice(&mut self, ui: &MainWindow) {
        let (inv, doc) = match self.invoice_document(ui) {
            Ok(d) => d,
            Err(e) => return self.failed(ui, "make the PDF", e),
        };
        let client = self
            .store
            .client(inv.client_id)
            .ok()
            .flatten()
            .unwrap_or_default();
        // The PDF where it's easy to attach, then the mail program with the message.
        let dir = self.dir.join("sent");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("{}.pdf", inv.number));
        if let Err(e) = doc.save(&path) {
            return self.failed(ui, "make the PDF", e);
        }
        let lines = self.store.lines(inv.id).unwrap_or_default();
        let t = store::totals(&inv, &lines);
        let biz = self.store.setting_or("name", "");
        let subject = format!("Invoice {} from {biz}", inv.number);
        let body = format!(
            "Hello{},\n\nPlease find attached invoice {} for {}, due on {}.\n\nThank you,\n{biz}",
            client
                .contact
                .split_whitespace()
                .next()
                .map(|n| format!(" {n}"))
                .unwrap_or_default(),
            inv.number,
            money(t.total, &inv.currency),
            long_date(inv.due),
        );
        let enc = |s: &str| -> String {
            s.bytes()
                .map(|b| match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                        (b as char).to_string()
                    }
                    _ => format!("%{b:02X}"),
                })
                .collect()
        };
        let url = format!(
            "mailto:{}?subject={}&body={}",
            client.email,
            enc(&subject),
            enc(&body)
        );
        let _ = perox_ui::system::reveal(&path);
        match perox_ui::system::open(&url) {
            Ok(()) => self.toast(
                ui,
                format!("Attach {}.pdf (shown in its folder)", inv.number),
            ),
            Err(e) => self.failed(ui, "open the mail program", e),
        }
        if inv.status == Status::Draft {
            let _ = self.store.set_status(inv.id, Status::Sent, None);
            self.refresh(ui);
        }
    }

    fn delete_invoice(&mut self, ui: &MainWindow) {
        let Some(inv) = self.selected_invoice(ui) else {
            return;
        };
        if !self.confirm(&format!("invoice {}", inv.id)) {
            self.toast(ui, format!("Press Delete again to delete {}", inv.number));
            return;
        }
        match self.store.delete_invoice(inv.id) {
            Ok(()) => {
                ui.set_inv_selected(-1);
                ui.set_inv_open(false);
                self.toast(
                    ui,
                    format!("Deleted {}: its time is unbilled again", inv.number),
                );
            }
            Err(e) => self.failed(ui, "delete it", e),
        }
        self.refresh(ui);
    }

    fn edit_invoice(&mut self, ui: &MainWindow) {
        let Some(inv) = self.selected_invoice(ui) else {
            return;
        };
        ui.set_d_issued(inv.issued.to_string().into());
        ui.set_d_due(inv.due.to_string().into());
        ui.set_d_tax(money::percent(inv.tax).into());
        ui.set_d_discount(
            if inv.discount > 0 {
                money::plain(inv.discount, &inv.currency)
            } else {
                String::new()
            }
            .into(),
        );
        ui.set_d_notes(inv.notes.clone().into());
        self.open_sheet(ui, Sheet::Details, &format!("Edit {}", inv.number));
    }

    fn save_invoice(&mut self, ui: &MainWindow) {
        let Some(mut inv) = self.selected_invoice(ui) else {
            return;
        };
        let (Some(issued), Some(due)) =
            (parse_date(&ui.get_d_issued()), parse_date(&ui.get_d_due()))
        else {
            return self.sheet_error(ui, "Dates are written 2026-12-08.");
        };
        if due < issued {
            return self.sheet_error(ui, "It can't be due before it's issued.");
        }
        let Some(tax) = parse_percent(&ui.get_d_tax()) else {
            return self.sheet_error(ui, "Tax is a percentage from 0 to 100.");
        };
        let discount = if ui.get_d_discount().trim().is_empty() {
            0
        } else {
            match parse_amount(&ui.get_d_discount(), &inv.currency) {
                Some(d) if d >= 0 => d,
                _ => return self.sheet_error(ui, "The discount is an amount, like 50 or 12.50."),
            }
        };
        inv.issued = issued;
        inv.due = due;
        inv.tax = tax;
        inv.discount = discount;
        inv.notes = ui.get_d_notes().trim().to_owned();
        match self.store.save_invoice(&inv) {
            Ok(()) => {
                self.close_sheet(ui);
                self.refresh(ui);
            }
            Err(e) => self.sheet_error(ui, &e.to_string()),
        }
    }

    fn add_line(&mut self, ui: &MainWindow) {
        ui.set_l_desc("".into());
        ui.set_l_qty("1".into());
        ui.set_l_rate("".into());
        self.open_sheet(ui, Sheet::Line, "Add a line");
    }

    fn save_line(&mut self, ui: &MainWindow) {
        let Some(inv) = self.selected_invoice(ui) else {
            return;
        };
        let desc = ui.get_l_desc().trim().to_owned();
        if desc.is_empty() {
            return self.sheet_error(ui, "Say what it's for.");
        }
        let qty: f64 = match ui.get_l_qty().trim().replace(',', ".").parse() {
            Ok(q) if q > 0.0 && q < 1e6 => q,
            _ => return self.sheet_error(ui, "The quantity is a number, like 1 or 2.5."),
        };
        let Some(price) = parse_amount(&ui.get_l_rate(), &inv.currency) else {
            return self.sheet_error(ui, "The price is an amount, like 120 or 49.99.");
        };
        match self.store.add_line(inv.id, &desc, qty, price) {
            Ok(_) => {
                self.close_sheet(ui);
                self.refresh(ui);
            }
            Err(e) => self.sheet_error(ui, &e.to_string()),
        }
    }

    fn remove_line(&mut self, ui: &MainWindow, id: i32) {
        if let Err(e) = self.store.remove_line(id.into()) {
            self.failed(ui, "remove the line", e);
        }
        self.refresh(ui);
    }

    // ---- clients ----

    fn client_clicked(&mut self, ui: &MainWindow, id: i32) {
        ui.set_client_selected(id);
        ui.set_client_open(true);
        self.refresh(ui);
    }

    fn new_client(&mut self, ui: &MainWindow) {
        ui.set_client_selected(0);
        ui.set_client_open(true);
        ui.set_c_name("".into());
        ui.set_c_contact("".into());
        ui.set_c_email("".into());
        ui.set_c_address("".into());
        let cur = self.currency();
        ui.set_c_currency(currency_index(&cur));
        ui.set_c_rate(
            money::plain(
                self.store
                    .setting_or("rate", "9000")
                    .parse()
                    .unwrap_or(9000),
                &cur,
            )
            .into(),
        );
        ui.set_c_terms(self.store.setting_or("terms", "14").into());
        ui.set_c_tax(money::percent(self.store.setting_or("tax", "0").parse().unwrap_or(0)).into());
        ui.set_client_projects(model(Vec::new()));
        self.refresh(ui);
    }

    fn save_client(&mut self, ui: &MainWindow) {
        let name = ui.get_c_name().trim().to_owned();
        if name.is_empty() {
            return self.toast(ui, "A client needs a name.");
        }
        let email = ui.get_c_email().trim().to_owned();
        if !email.is_empty() && !(email.contains('@') && email.contains('.')) {
            return self.toast(ui, "That email address doesn't look right.");
        }
        let currency = currency_code(ui.get_c_currency()).to_owned();
        let Some(rate) = parse_amount(&ui.get_c_rate(), &currency).filter(|r| *r >= 0) else {
            return self.toast(ui, "The hourly rate is an amount, like 95.");
        };
        let terms: i64 = match ui.get_c_terms().trim().parse() {
            Ok(t) if (0..=365).contains(&t) => t,
            _ => return self.toast(ui, "Payment terms are a number of days, 0 to 365."),
        };
        let Some(tax) = parse_percent(&ui.get_c_tax()) else {
            return self.toast(ui, "Tax is a percentage from 0 to 100.");
        };
        let id = ui.get_client_selected() as i64;
        let old = self.store.client(id).ok().flatten();
        let n = self.store.clients(true).map(|c| c.len()).unwrap_or(0);
        let c = Client {
            id: old.as_ref().map_or(0, |o| o.id),
            name,
            contact: ui.get_c_contact().trim().to_owned(),
            email,
            address: ui.get_c_address().trim().to_owned(),
            currency,
            rate,
            terms,
            tax,
            color: old
                .as_ref()
                .map_or_else(|| COLORS[n % COLORS.len()].to_owned(), |o| o.color.clone()),
            archived: false,
        };
        match self.store.save_client(&c) {
            Ok(id) => {
                ui.set_client_selected(id as i32);
                self.toast(
                    ui,
                    if c.id == 0 {
                        "Client added: now add a project"
                    } else {
                        "Saved"
                    },
                );
                self.refresh(ui);
            }
            Err(e) => self.failed(ui, "save the client", e),
        }
    }

    fn delete_client(&mut self, ui: &MainWindow) {
        let id = ui.get_client_selected() as i64;
        let Ok(Some(c)) = self.store.client(id) else {
            return;
        };
        if !self.confirm(&format!("client {id}")) {
            self.toast(ui, format!("Press Delete again to remove {}", c.name));
            return;
        }
        match self.store.delete_client(id) {
            Ok(true) => self.toast(ui, format!("Deleted {} and their time", c.name)),
            Ok(false) => self.toast(ui, format!("Archived {}: their invoices stay", c.name)),
            Err(e) => return self.failed(ui, "delete the client", e),
        }
        ui.set_client_selected(0);
        ui.set_client_open(false);
        self.refresh(ui);
    }

    fn new_project(&mut self, ui: &MainWindow) {
        if ui.get_client_selected() <= 0 {
            return self.toast(ui, "Save the client first.");
        }
        ui.set_p_name("".into());
        ui.set_p_rate("".into());
        ui.set_p_budget("".into());
        ui.set_p_existing(false);
        self.open_sheet(ui, Sheet::Project(None), "New project");
    }

    fn project_clicked(&mut self, ui: &MainWindow, id: i32) {
        let Ok(Some(p)) = self.store.project(id.into()) else {
            return;
        };
        let cur = self
            .store
            .client(p.client_id)
            .ok()
            .flatten()
            .map_or("USD".to_owned(), |c| c.currency);
        ui.set_p_name(p.name.clone().into());
        ui.set_p_rate(
            p.rate
                .map(|r| money::plain(r, &cur))
                .unwrap_or_default()
                .into(),
        );
        ui.set_p_budget(
            if p.budget > 0 {
                (p.budget / 60).to_string()
            } else {
                String::new()
            }
            .into(),
        );
        ui.set_p_existing(!p.archived);
        self.open_sheet(
            ui,
            Sheet::Project(Some(p.id)),
            if p.archived {
                "Archived project"
            } else {
                "Project"
            },
        );
    }

    fn save_project(&mut self, ui: &MainWindow) {
        let Sheet::Project(id) = self.sheet else {
            return;
        };
        let client_id = ui.get_client_selected() as i64;
        let Ok(Some(client)) = self.store.client(client_id) else {
            return;
        };
        let name = ui.get_p_name().trim().to_owned();
        if name.is_empty() {
            return self.sheet_error(ui, "A project needs a name.");
        }
        let rate = if ui.get_p_rate().trim().is_empty() {
            None
        } else {
            match parse_amount(&ui.get_p_rate(), &client.currency) {
                Some(r) if r >= 0 => Some(r),
                _ => {
                    return self.sheet_error(
                        ui,
                        "The rate is an amount, like 95, or empty for the client's.",
                    );
                }
            }
        };
        let budget = match ui.get_p_budget().trim() {
            "" => 0,
            b => match b.replace(',', ".").parse::<f64>() {
                Ok(h) if (0.0..100_000.0).contains(&h) => (h * 60.0).round() as i64,
                _ => return self.sheet_error(ui, "The budget is a number of hours."),
            },
        };
        let old = id.and_then(|i| self.store.project(i).ok().flatten());
        let n = self
            .store
            .projects(None, true)
            .map(|p| p.len())
            .unwrap_or(0);
        let p = Project {
            id: id.unwrap_or(0),
            client_id,
            name,
            color: old
                .as_ref()
                .map_or_else(|| COLORS[n % COLORS.len()].to_owned(), |o| o.color.clone()),
            rate,
            budget,
            archived: false,
        };
        match self.store.save_project(&p) {
            Ok(_) => {
                self.close_sheet(ui);
                self.refresh(ui);
            }
            Err(e) => self.sheet_error(ui, &e.to_string()),
        }
    }

    fn archive_project(&mut self, ui: &MainWindow) {
        let Sheet::Project(Some(id)) = self.sheet else {
            return;
        };
        let Ok(Some(mut p)) = self.store.project(id) else {
            return;
        };
        p.archived = true;
        if let Err(e) = self.store.save_project(&p) {
            return self.sheet_error(ui, &e.to_string());
        }
        self.close_sheet(ui);
        self.toast(ui, format!("Archived {}", p.name));
        self.refresh(ui);
    }

    // ---- settings and data ----

    fn save_settings(&mut self, ui: &MainWindow) {
        let currency = currency_code(ui.get_s_currency());
        let next: i64 = match ui.get_s_next().trim().parse() {
            Ok(n) if n >= 1 => n,
            _ => return self.toast(ui, "The next number is a whole number from 1."),
        };
        let terms: i64 = match ui.get_s_terms().trim().parse() {
            Ok(t) if (0..=365).contains(&t) => t,
            _ => return self.toast(ui, "Payment terms are a number of days, 0 to 365."),
        };
        let Some(tax) = parse_percent(&ui.get_s_tax()) else {
            return self.toast(ui, "Tax is a percentage from 0 to 100.");
        };
        let Some(rate) = parse_amount(&ui.get_s_rate(), currency).filter(|r| *r >= 0) else {
            return self.toast(ui, "The hourly rate is an amount, like 90.");
        };
        let goal: i64 = match ui.get_s_goal().trim().parse() {
            Ok(g) if (0..=168).contains(&g) => g,
            _ => return self.toast(ui, "The weekly goal is a number of hours (0 for none)."),
        };
        let pairs = [
            ("name", ui.get_s_name().trim().to_owned()),
            ("email", ui.get_s_email().trim().to_owned()),
            ("phone", ui.get_s_phone().trim().to_owned()),
            ("address", ui.get_s_address().trim().to_owned()),
            ("tax_id", ui.get_s_tax_id().trim().to_owned()),
            ("payment", ui.get_s_payment().trim().to_owned()),
            ("prefix", ui.get_s_prefix().trim().to_owned()),
            ("next_number", next.to_string()),
            ("terms", terms.to_string()),
            ("tax", tax.to_string()),
            ("rate", rate.to_string()),
            ("goal", goal.to_string()),
            ("currency", currency.to_owned()),
        ];
        for (k, v) in pairs {
            if let Err(e) = self.store.set_setting(k, &v) {
                return self.failed(ui, "save the settings", e);
            }
        }
        self.toast(ui, "Settings saved");
        self.refresh(ui);
    }

    fn choose_logo(&mut self, ui: &MainWindow) {
        let filters = [("Pictures", &["png", "jpg", "jpeg"][..])];
        let Some(path) = perox_ui::files::open(ui, "Choose your logo", &filters) else {
            return;
        };
        // Kept small, as a PNG beside the database.
        let r = perox_ui::image::open(&path)
            .map(|img| img.thumbnail(600, 600))
            .and_then(|img| img.save(self.dir.join("logo.png")));
        match r {
            Ok(()) => {
                self.load_logo(ui);
                self.toast(ui, "Logo saved: it's on every invoice");
            }
            Err(e) => self.failed(ui, "use that picture", e),
        }
    }

    fn remove_logo(&mut self, ui: &MainWindow) {
        let _ = std::fs::remove_file(self.dir.join("logo.png"));
        self.load_logo(ui);
    }

    fn export_csv(&mut self, ui: &MainWindow) {
        let Some(dir) = perox_ui::files::folder(ui, "Export to which folder?") else {
            return;
        };
        match csvio::export(&self.store, &dir, today()) {
            Ok(files) => {
                self.toast(ui, format!("Exported {} files", files.len()));
                if let Some(f) = files.first() {
                    let _ = perox_ui::system::reveal(f);
                }
            }
            Err(e) => self.failed(ui, "export", e),
        }
    }

    fn backup(&mut self, ui: &MainWindow) {
        let name = format!("time-invoices-{}.db", today());
        let filters = [("SQLite database", &["db"][..])];
        let Some(path) = perox_ui::files::save(ui, "Back up the database", &name, &filters) else {
            return;
        };
        match self.store.backup(&path.to_string_lossy()) {
            Ok(()) => self.toast(ui, "Backed up"),
            Err(e) => self.failed(ui, "back up", e),
        }
    }

    fn load_sample(&mut self, ui: &MainWindow) {
        if self.store.setting("sample").is_some() {
            return self.toast(ui, "The sample data is loaded already.");
        }
        match sample::load(&self.store, today()) {
            Ok(()) => self.toast(ui, "Sample data loaded"),
            Err(e) => self.failed(ui, "load the sample", e),
        }
        self.refresh(ui);
    }

    fn delete_all(&mut self, ui: &MainWindow) {
        if !ui.get_delete_armed() {
            ui.set_delete_armed(true);
            self.armed = Some(("all".into(), Instant::now()));
            return;
        }
        ui.set_delete_armed(false);
        if !self.confirm("all") {
            return;
        }
        match self.store.delete_all() {
            Ok(()) => {
                let _ = self.store.clear_setting("sample");
                ui.set_inv_selected(-1);
                ui.set_client_selected(0);
                self.toast(ui, "Everything's deleted: a fresh start");
            }
            Err(e) => self.failed(ui, "delete", e),
        }
        self.refresh(ui);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = perox_ui::data_dir("Time & Invoices");
    let _ = std::fs::create_dir_all(&dir);
    let store = Store::open(&format!(
        "sqlite:{}",
        dir.join("time-invoices.db").display()
    ))?;
    let ui = MainWindow::new()?;
    ui.set_currencies(strings(money::CURRENCIES.iter().map(|c| c.code.to_owned())));
    let mut app = App {
        store,
        dir,
        week: monday(today()),
        sheet: Sheet::Line,
        project_ids: Vec::new(),
        client_ids: Vec::new(),
        filter: Filter::All,
        armed: None,
        logo: None,
    };
    // The first time: a business to start from and sample data to explore.
    let first_run = app.store.setting("started").is_none();
    if first_run {
        let _ = app.store.set_setting("started", &today().to_string());
        for (k, v) in [
            ("name", "Studio Nine"),
            ("email", "hello@studionine.example"),
            ("address", "4 Elm Row\nPortland, OR 97204"),
            (
                "payment",
                "Bank transfer: Studio Nine, account 12-3456-7890123",
            ),
        ] {
            let _ = app.store.set_setting(k, v);
        }
        let _ = sample::load(&app.store, today());
    }
    app.load_logo(&ui);
    app.load_settings(&ui);
    // `--page invoices` opens on a page, for screenshots and links.
    let args: Vec<String> = std::env::args().collect();
    if let Some(name) = args
        .iter()
        .position(|a| a == "--page")
        .and_then(|i| args.get(i + 1))
        && let Some(p) = PAGES.iter().position(|p| p.eq_ignore_ascii_case(name))
    {
        ui.set_page(p as i32);
    }
    // The newest invoice and the first client picked, so those pages aren't empty.
    if let Ok(list) = app.store.invoices(Filter::All)
        && let Some(first) = list.first()
    {
        ui.set_inv_selected(first.id as i32);
    }
    if let Ok(c) = app.store.clients(false)
        && let Some(first) = c.first()
    {
        ui.set_client_selected(first.id as i32);
    }
    app.refresh(&ui);
    if first_run {
        app.toast(
            &ui,
            "Welcome! This is sample data: Settings › Delete all data starts fresh.",
        );
    }
    ui.connect(app);
    ui.run()?;
    Ok(())
}
