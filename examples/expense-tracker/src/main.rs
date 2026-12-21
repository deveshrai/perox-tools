//! Expense Tracker: income and spending by month, with categories and tags, recurring
//! transactions, budgets with a month-end forecast, charts, reports, several currencies,
//! receipts, and CSV import and export. Everything is kept in SQLite on the device.
//!
//! A PeroxIDE showcase sample. The window (`ui/main_window.slint`) and its parts
//! (`ui/parts/`) were made in PeroxIDE's form designer; each `callback` the window
//! declares is a method of `MainWindowHandlers` below. `BUILDING.md` tells how.

mod charts;
mod csvio;
mod money;
mod report;
mod sample;
mod store;

perox_ui::include_ui!();

use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, Months, NaiveDate};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use money::{money, short, signed};
use store::{Filter, Store};

/// What the sheet is editing.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Editing {
    NewTx,
    Tx(i64),
    NewRule,
    Rule(i64),
}

struct App {
    store: Store,
    /// The first day of the month on show.
    month: NaiveDate,
    editing: Editing,
    /// Categories in the order the sheet's and the filter's lists show them.
    categories: Vec<store::Category>,
    /// Where receipts are copied to.
    receipts: std::path::PathBuf,
    /// A receipt chosen in the sheet, not saved yet (its file name in `receipts`).
    receipt: String,
    toast: slint::Timer,
    /// When "Delete all data" was pressed once (a second press within 5 s deletes).
    armed: Option<Instant>,
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn color(hex: &str) -> slint::Color {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x94a3b8);
    slint::Color::from_argb_encoded(0xff00_0000 | v)
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn initial(s: &str) -> SharedString {
    s.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "·".into())
        .into()
}

fn ym(d: NaiveDate) -> String {
    d.format("%Y-%m").to_string()
}

/// `+4% vs May`.
fn change(now: i64, before: i64, month: &str) -> String {
    if before == 0 {
        return format!("nothing in {month}");
    }
    let pct = (now - before) as f64 * 100.0 / before as f64;
    format!("{:+.0}% vs {month}", pct)
}

impl App {
    fn base(&self) -> String {
        self.store.base()
    }

    fn category(&self, id: i64) -> Option<&store::Category> {
        self.categories.iter().find(|c| c.id == id)
    }

    fn toast(&mut self, ui: &MainWindow, msg: impl Into<String>) {
        ui.set_toast(msg.into().into());
        let weak = ui.as_weak();
        self.toast.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(3500),
            move || {
                if let Some(ui) = weak.upgrade() {
                    ui.set_toast("".into());
                }
            },
        );
    }

    fn failed(&mut self, ui: &MainWindow, what: &str, e: impl std::fmt::Display) {
        self.toast(ui, format!("{what}: {e}"));
    }

    fn tx_row(&self, t: &store::Tx) -> Tx {
        let c = self.category(t.category);
        let cname = c.map_or("Other", |c| c.name.as_str());
        let mut detail = cname.to_owned();
        if !t.tags.trim().is_empty() {
            detail.push_str(" · ");
            detail.push_str(t.tags.trim());
        }
        if t.currency != self.base() {
            detail.push_str(&format!(" · {}", money(t.amount, &t.currency)));
        }
        Tx {
            id: t.id as i32,
            day: t.date.format("%b %-d").to_string().into(),
            payee: if t.payee.is_empty() {
                cname.into()
            } else {
                t.payee.clone().into()
            },
            detail: detail.into(),
            initial: initial(cname),
            color: color(c.map_or("#94a3b8", |c| c.color.as_str())),
            amount: signed(t.base, &self.base()).into(),
            income: t.income,
            recurring: t.rule.is_some(),
            receipt: !t.receipt.is_empty(),
        }
    }

    fn filter(&self, ui: &MainWindow) -> Filter {
        let kind = ui.get_filter_kind();
        let cat = ui.get_filter_category();
        Filter {
            month: ym(self.month),
            text: ui.get_search().to_string(),
            income: match kind {
                1 => Some(false),
                2 => Some(true),
                _ => None,
            },
            category: (cat > 0)
                .then(|| self.categories.get(cat as usize - 1).map(|c| c.id))
                .flatten(),
        }
    }

    /// Everything on every page, for the month on show.
    fn refresh(&mut self, ui: &MainWindow) {
        if let Err(e) = self.try_refresh(ui) {
            self.failed(ui, "Couldn't read your data", e);
        }
    }

    fn try_refresh(&mut self, ui: &MainWindow) -> Result<(), perox_ui::data::Error> {
        let base = self.base();
        self.categories = self.store.categories()?;
        let (first, last) = store::month_bounds(self.month);
        let prev = self
            .month
            .checked_sub_months(Months::new(1))
            .unwrap_or(self.month);
        let (pfirst, plast) = store::month_bounds(prev);
        let prev_name = prev.format("%B").to_string();
        let (inc, sp) = self.store.totals(&first.to_string(), &last.to_string())?;
        let (pinc, psp) = self.store.totals(&pfirst.to_string(), &plast.to_string())?;
        let net = inc - sp;
        ui.set_month_label(self.month.format("%B %Y").to_string().into());
        ui.set_base_code(base.clone().into());
        ui.set_income(money(inc, &base).into());
        ui.set_expenses(money(sp, &base).into());
        ui.set_net(signed(net, &base).into());
        ui.set_net_short(signed(net, &base).into());
        ui.set_net_good(net >= 0);
        ui.set_income_note(change(inc, pinc, &prev_name).into());
        ui.set_income_good(inc >= pinc);
        ui.set_expense_note(change(sp, psp, &prev_name).into());
        ui.set_expense_good(sp <= psp || psp == 0);
        ui.set_net_note(format!("{} vs {prev_name}", signed(net - (pinc - psp), &base)).into());
        if inc > 0 {
            ui.set_savings(format!("{:.0}%", 100.0 * net as f64 / inc as f64).into());
            ui.set_savings_note(
                if net >= 0 {
                    "of income kept"
                } else {
                    "spent more than earned"
                }
                .into(),
            );
        } else {
            ui.set_savings("—".into());
            ui.set_savings_note("no income this month".into());
        }

        // Cash flow: six months to this one; the trend: twelve.
        let flows = |n: u32| -> Result<(Vec<Flow>, String), perox_ui::data::Error> {
            let mut raw = Vec::new();
            for k in (0..n).rev() {
                let m = self
                    .month
                    .checked_sub_months(Months::new(k))
                    .unwrap_or(self.month);
                let (f, l) = store::month_bounds(m);
                let (i, s) = self.store.totals(&f.to_string(), &l.to_string())?;
                raw.push((m.format("%b").to_string(), i, s));
            }
            let top = charts::nice_top(raw.iter().map(|(_, i, s)| (*i).max(*s)).max().unwrap_or(0));
            let flows = raw
                .into_iter()
                .map(|(label, i, s)| Flow {
                    label: label.into(),
                    income: i as f32 / top as f32,
                    expense: s as f32 / top as f32,
                    tip: format!("{} in, {} out", short(i, &base), short(s, &base)).into(),
                })
                .collect();
            Ok((flows, short(top, &base)))
        };
        let (six, top6) = flows(6)?;
        ui.set_flows(model(six));
        ui.set_flow_top(top6.into());
        let (twelve, top12) = flows(12)?;
        ui.set_trend(model(twelve));
        ui.set_trend_top(top12.into());

        // Spending by category: the biggest six, the rest as Other.
        let by = self.store.spending_by_category(&ym(self.month))?;
        let mut parts: Vec<(String, String, i64)> = by
            .iter()
            .take(6)
            .map(|(c, v)| {
                let cat = self.category(*c);
                (
                    cat.map_or("Other".into(), |c| c.name.clone()),
                    cat.map_or("#94a3b8".into(), |c| c.color.clone()),
                    *v,
                )
            })
            .collect();
        let rest: i64 = by.iter().skip(6).map(|(_, v)| v).sum();
        if rest > 0 {
            parts.push(("Everything else".into(), "#cbd5e1".into(), rest));
        }
        let paths = charts::donut(&parts.iter().map(|p| p.2).collect::<Vec<_>>());
        let slices: Vec<Slice> = parts
            .iter()
            .zip(paths)
            .map(|((name, c, v), path)| Slice {
                name: name.clone().into(),
                color: color(c),
                amount: short(*v, &base).into(),
                pct: format!("{:.0}%", 100.0 * *v as f64 / sp.max(1) as f64).into(),
                path: path.into(),
            })
            .collect();
        ui.set_slices(model(slices));
        ui.set_spent_total(short(sp, &base).into());

        // Transactions: the month's, as filtered; the newest three on the dashboard.
        let month_txs = self.store.transactions(&Filter {
            month: ym(self.month),
            ..Filter::default()
        })?;
        ui.set_recent(model(
            month_txs.iter().take(3).map(|t| self.tx_row(t)).collect(),
        ));
        let shown = self.store.transactions(&self.filter(ui))?;
        let shown_net: i64 = shown.iter().map(|t| t.base).sum();
        ui.set_tx_summary(
            format!(
                "{} transaction{} · net {}",
                shown.len(),
                if shown.len() == 1 { "" } else { "s" },
                signed(shown_net, &base)
            )
            .into(),
        );
        ui.set_transactions(model(shown.iter().map(|t| self.tx_row(t)).collect()));
        let names: Vec<SharedString> = self
            .categories
            .iter()
            .map(|c| c.name.clone().into())
            .collect();
        let mut filter_names = vec![SharedString::from("All categories")];
        filter_names.extend(names.iter().cloned());
        ui.set_category_names(model(names));
        ui.set_category_filter(model(filter_names));

        // Budgets and the forecast.
        let now = today();
        let is_current = first <= now && now <= last;
        let days = last.day() as i64;
        let elapsed = if is_current {
            now.day() as i64
        } else if now > last {
            days
        } else {
            0
        };
        let spent_of: HashMap<i64, i64> = by.iter().cloned().collect();
        // What each category usually costs a month: the average of the three before.
        let mut usual: HashMap<i64, i64> = HashMap::new();
        for k in 1..=3 {
            let m = self
                .month
                .checked_sub_months(Months::new(k))
                .unwrap_or(self.month);
            for (c, v) in self.store.spending_by_category(&ym(m))? {
                *usual.entry(c).or_default() += v / 3;
            }
        }
        // The rest of the month, as a share of it (0 for a past month).
        let rest = if is_current {
            (days - elapsed) as f64 / days as f64
        } else {
            0.0
        };
        // Spent so far, plus the usual for what's left (never less than spent).
        let project = |cat: i64, spent: i64| {
            spent + (usual.get(&cat).copied().unwrap_or(0) as f64 * rest) as i64
        };
        // Recurring spending still to come this month (negative base cents).
        let (sched_in, scheduled) = if is_current {
            self.store.scheduled(now, last)?
        } else {
            (0, 0)
        };
        let mut budgets: Vec<(bool, f32, Budget)> = Vec::new();
        for c in &self.categories {
            if c.name == "Salary" && c.budget.is_none() {
                continue;
            }
            let spent = spent_of.get(&c.id).copied().unwrap_or(0);
            let (fraction, over, note) = match c.budget {
                Some(limit) if limit > 0 => {
                    let projected = project(c.id, spent);
                    let note = if spent > limit {
                        format!("{} over the limit", money(spent - limit, &base))
                    } else if !is_current {
                        format!("{} left unspent", money(limit - spent, &base))
                    } else if projected > limit {
                        format!(
                            "Heading over: about {} by month end",
                            short(projected, &base)
                        )
                    } else {
                        format!("On track: about {} by month end", short(projected, &base))
                    };
                    (spent as f32 / limit as f32, spent > limit, note)
                }
                _ => (0.0, false, "No limit set".to_owned()),
            };
            let row = Budget {
                id: c.id as i32,
                name: c.name.clone().into(),
                color: color(&c.color),
                spent: short(spent, &base).into(),
                limit: c.budget.map_or(String::new(), |l| short(l, &base)).into(),
                raw: c.budget.map_or(String::new(), money::plain).into(),
                fraction,
                over,
                note: note.into(),
            };
            budgets.push((c.budget.is_some(), fraction, row));
        }
        budgets.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)));
        // The dashboard has room for three (a layout keeps space for hidden ones).
        let dash: Vec<Budget> = budgets
            .iter()
            .filter(|b| b.0)
            .take(3)
            .map(|b| b.2.clone())
            .collect();
        ui.set_dash_budgets(model(dash));
        ui.set_budgets(model(budgets.into_iter().map(|b| b.2).collect()));
        // Spending that doesn't repeat, at its usual pace, plus the recurring still to come.
        let recurring_usual: i64 = self
            .store
            .rules()?
            .iter()
            .filter(|r| r.active && !r.income)
            .map(|r| {
                -self.store.to_base(r.amount, &r.currency, false)
                    * if r.every == "week" {
                        4
                    } else if r.every == "year" {
                        0
                    } else {
                        1
                    }
            })
            .sum();
        let usual_total: i64 = usual.values().sum();
        let variable_usual = (usual_total - recurring_usual).max(0);
        let projected = if is_current {
            sp + (variable_usual as f64 * rest) as i64 + scheduled
        } else {
            sp
        };
        ui.set_forecast(
            if is_current {
                format!("Projected month-end spending: {}", money(projected, &base))
            } else if now > last {
                format!("Spent this month: {}", money(sp, &base))
            } else {
                "A month still to come".into()
            }
            .into(),
        );
        let total_limit: i64 = self.categories.iter().filter_map(|c| c.budget).sum();
        // What's left of the limits: only budgeted categories count.
        let budget_left: i64 = self
            .categories
            .iter()
            .filter_map(|c| {
                c.budget
                    .map(|l| (l - spent_of.get(&c.id).copied().unwrap_or(0)).max(0))
            })
            .sum();
        let mut facts = vec![
            Fact {
                label: "Spent so far".into(),
                value: money(sp, &base).into(),
            },
            Fact {
                label: "Projected by month end".into(),
                value: money(projected, &base).into(),
            },
            Fact {
                label: "Still to come (recurring)".into(),
                value: money(scheduled, &base).into(),
            },
            Fact {
                label: "Income still to come".into(),
                value: money(sched_in, &base).into(),
            },
            Fact {
                label: "Projected net".into(),
                value: signed(inc + sched_in - projected, &base).into(),
            },
        ];
        if total_limit > 0 {
            facts.push(Fact {
                label: "Budgets in total".into(),
                value: money(total_limit, &base).into(),
            });
            if is_current {
                let days_left = (days - elapsed + 1).max(1);
                facts.push(Fact {
                    label: "Left in budgets".into(),
                    value: money(budget_left, &base).into(),
                });
                facts.push(Fact {
                    label: "That's per day".into(),
                    value: money(budget_left / days_left, &base).into(),
                });
            }
        }
        ui.set_forecast_facts(model(facts));

        // Reports: the month's categories (a query bound in the designer), and facts.
        ui.set_report_query(
            format!(
                "SELECT c.name AS Category, printf('%.2f', -SUM(t.amount_base) / 100.0) AS Spent, \
                 printf('%.0f%%', 100.0 * SUM(t.amount_base) / (SELECT SUM(amount_base) FROM transactions WHERE kind = 'expense' AND substr(date, 1, 7) = '{m}')) AS Share, \
                 CASE WHEN c.budget IS NULL THEN '' ELSE printf('%.2f', c.budget / 100.0) END AS Budget, COUNT(*) AS Count \
                 FROM transactions t JOIN categories c ON c.id = t.category_id \
                 WHERE t.kind = 'expense' AND substr(t.date, 1, 7) = '{m}' GROUP BY c.id ORDER BY SUM(t.amount_base)",
                m = ym(self.month)
            )
            .into(),
        );
        ui.load_report(&self.store.db)?;
        let biggest = month_txs
            .iter()
            .filter(|t| !t.income)
            .min_by_key(|t| t.base);
        let mut rfacts = vec![
            Fact {
                label: "Transactions".into(),
                value: month_txs.len().to_string().into(),
            },
            Fact {
                label: "Average spent per day".into(),
                value: money(sp / elapsed.max(1).min(days), &base).into(),
            },
        ];
        if let Some(b) = biggest {
            rfacts.push(Fact {
                label: "Biggest expense".into(),
                value: format!(
                    "{}, {}",
                    if b.payee.is_empty() { "—" } else { &b.payee },
                    money(-b.base, &base)
                )
                .into(),
            });
        }
        if let Some((c, v)) = by.first() {
            rfacts.push(Fact {
                label: "Top category".into(),
                value: format!(
                    "{}, {:.0}%",
                    self.category(*c).map_or("Other", |c| c.name.as_str()),
                    100.0 * *v as f64 / sp.max(1) as f64
                )
                .into(),
            });
        }
        let foreign = month_txs.iter().filter(|t| t.currency != base).count();
        if foreign > 0 {
            rfacts.push(Fact {
                label: "In other currencies".into(),
                value: foreign.to_string().into(),
            });
        }
        ui.set_facts(model(rfacts));

        // Recurring.
        let rules: Vec<Rule> = self
            .store
            .rules()?
            .iter()
            .map(|r| {
                let c = self.category(r.category);
                let cname = c.map_or("Other", |c| c.name.as_str()).to_owned();
                Rule {
                    id: r.id as i32,
                    payee: r.payee.clone().into(),
                    detail: format!("{cname} · every {}", r.every).into(),
                    initial: initial(&cname),
                    color: color(c.map_or("#94a3b8", |c| c.color.as_str())),
                    amount: signed(self.store.to_base(r.amount, &r.currency, r.income), &base)
                        .into(),
                    income: r.income,
                    every: r.every.clone().into(),
                    next: r.next.format("%b %-d").to_string().into(),
                    active: r.active,
                }
            })
            .collect();
        ui.set_rules(model(rules));

        // Settings.
        let codes: Vec<SharedString> = store::CURRENCIES.iter().map(|(c, _)| (*c).into()).collect();
        ui.set_base_index(
            store::CURRENCIES
                .iter()
                .position(|(c, _)| *c == base)
                .unwrap_or(0) as i32,
        );
        ui.set_currencies(model(codes));
        ui.set_rates(model(
            self.store
                .rates()
                .into_iter()
                .map(|(code, r)| Rate {
                    code: code.into(),
                    rate: format!("{r:.4}")
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .to_owned()
                        .into(),
                })
                .collect(),
        ));
        ui.set_category_rows(model(
            self.categories
                .iter()
                .map(|c| CategoryRow {
                    id: c.id as i32,
                    name: c.name.clone().into(),
                    color: color(&c.color),
                    detail: match (spent_of.get(&c.id), c.budget) {
                        (Some(s), Some(l)) => {
                            format!("{} of {}", short(*s, &base), short(l, &base))
                        }
                        (Some(s), None) => format!("{} this month", short(*s, &base)),
                        (None, Some(l)) => format!("limit {}", short(l, &base)),
                        (None, None) => String::new(),
                    }
                    .into(),
                })
                .collect(),
        ));
        Ok(())
    }

    /// Opens the sheet.
    fn open_sheet(&mut self, ui: &MainWindow, editing: Editing) {
        self.editing = editing;
        self.receipt.clear();
        let base = self.base();
        let cur_index = |code: &str| {
            store::CURRENCIES
                .iter()
                .position(|(c, _)| *c == code)
                .unwrap_or(0) as i32
        };
        let cat_index =
            |id: i64| self.categories.iter().position(|c| c.id == id).unwrap_or(0) as i32;
        let (first, last) = store::month_bounds(self.month);
        let now = today();
        let default_day = if now >= first && now <= last {
            now
        } else {
            last.min(now.max(first))
        };
        ui.set_edit_error("".into());
        ui.set_edit_receipt("".into());
        let every_index = |e: &str| {
            store::EVERY
                .iter()
                .position(|x| *x == e)
                .map_or(2, |i| i as i32 + 1)
        };
        match editing {
            Editing::NewTx | Editing::NewRule => {
                let grocery = self
                    .categories
                    .iter()
                    .position(|c| c.name == "Groceries")
                    .unwrap_or(0) as i32;
                ui.set_sheet_title(
                    if editing == Editing::NewTx {
                        "New transaction"
                    } else {
                        "New recurring transaction"
                    }
                    .into(),
                );
                ui.set_edit_id(-1);
                ui.set_edit_kind(0);
                ui.set_edit_amount("".into());
                ui.set_edit_currency(cur_index(&base));
                ui.set_edit_date(
                    if editing == Editing::NewTx {
                        default_day
                    } else {
                        now
                    }
                    .to_string()
                    .into(),
                );
                ui.set_edit_payee("".into());
                ui.set_edit_category(grocery);
                ui.set_edit_tags("".into());
                ui.set_edit_note("".into());
                ui.set_edit_repeat(if editing == Editing::NewRule { 2 } else { 0 });
            }
            Editing::Tx(id) => {
                let Ok(Some(t)) = self.store.transaction(id) else {
                    return;
                };
                ui.set_sheet_title("Edit transaction".into());
                ui.set_edit_id(id as i32);
                ui.set_edit_kind(i32::from(t.income));
                ui.set_edit_amount(money::plain(t.amount).into());
                ui.set_edit_currency(cur_index(&t.currency));
                ui.set_edit_date(t.date.to_string().into());
                ui.set_edit_payee(t.payee.clone().into());
                ui.set_edit_category(cat_index(t.category));
                ui.set_edit_tags(t.tags.clone().into());
                ui.set_edit_note(t.note.clone().into());
                ui.set_edit_repeat(0);
                ui.set_edit_receipt(t.receipt.clone().into());
                self.receipt = t.receipt;
            }
            Editing::Rule(id) => {
                let Some(r) = self
                    .store
                    .rules()
                    .ok()
                    .and_then(|rs| rs.into_iter().find(|r| r.id == id))
                else {
                    return;
                };
                ui.set_sheet_title("Edit recurring transaction".into());
                ui.set_edit_id(id as i32);
                ui.set_edit_kind(i32::from(r.income));
                ui.set_edit_amount(money::plain(r.amount).into());
                ui.set_edit_currency(cur_index(&r.currency));
                ui.set_edit_date(r.next.to_string().into());
                ui.set_edit_payee(r.payee.clone().into());
                ui.set_edit_category(cat_index(r.category));
                ui.set_edit_tags(r.tags.clone().into());
                ui.set_edit_note(r.note.clone().into());
                ui.set_edit_repeat(every_index(&r.every));
            }
        }
        ui.set_editing(true);
    }

    fn save(&mut self, ui: &MainWindow) -> Result<String, String> {
        let amount = money::parse(&ui.get_edit_amount())?;
        let date = NaiveDate::parse_from_str(ui.get_edit_date().trim(), "%Y-%m-%d")
            .map_err(|_| "Type the date as YYYY-MM-DD, or Pick it.".to_owned())?;
        let currency = store::CURRENCIES
            .get(ui.get_edit_currency().max(0) as usize)
            .map_or_else(|| self.base(), |(c, _)| (*c).to_owned());
        let category = self
            .categories
            .get(ui.get_edit_category().max(0) as usize)
            .map(|c| c.id)
            .ok_or("Choose a category.")?;
        let income = ui.get_edit_kind() == 1;
        let repeat = ui.get_edit_repeat();
        let every = (repeat > 0).then(|| store::EVERY[(repeat as usize - 1).min(2)].to_owned());
        let payee = ui.get_edit_payee().trim().to_owned();
        let tags = ui
            .get_edit_tags()
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let note = ui.get_edit_note().trim().to_owned();
        let e = |e: perox_ui::data::Error| e.to_string();
        let rule = |id: i64, next: NaiveDate, every: String| store::Rule {
            id,
            income,
            amount,
            currency: currency.clone(),
            category,
            payee: payee.clone(),
            tags: tags.clone(),
            note: note.clone(),
            every,
            next,
            active: true,
        };
        match self.editing {
            Editing::NewRule | Editing::Rule(_) => {
                let every = every.ok_or("Choose how often it repeats.")?;
                let id = if let Editing::Rule(id) = self.editing {
                    id
                } else {
                    0
                };
                let active = self
                    .store
                    .rules()
                    .map_err(e)?
                    .iter()
                    .find(|r| r.id == id)
                    .is_none_or(|r| r.active);
                let mut r = rule(id, date, every);
                r.active = active;
                self.store.save_rule(&r).map_err(e)?;
                let posted = self.store.post_due(today()).map_err(e)?;
                Ok(if posted > 0 {
                    format!(
                        "Saved, and posted {posted} that {} due",
                        if posted == 1 { "was" } else { "were" }
                    )
                } else {
                    format!("Saved: next on {}", date.format("%b %-d"))
                })
            }
            Editing::NewTx | Editing::Tx(_) => {
                let id = if let Editing::Tx(id) = self.editing {
                    id
                } else {
                    0
                };
                let existing = if id > 0 {
                    self.store.transaction(id).map_err(e)?
                } else {
                    None
                };
                let mut rule_id = existing.as_ref().and_then(|t| t.rule);
                if let Some(every) = every.filter(|_| rule_id.is_none()) {
                    let next = store::advance(date, &every);
                    rule_id = Some(self.store.save_rule(&rule(0, next, every)).map_err(e)?);
                }
                self.store
                    .save_tx(&store::Tx {
                        id,
                        date,
                        income,
                        amount,
                        currency,
                        base: 0,
                        category,
                        payee,
                        tags,
                        note,
                        receipt: self.receipt.clone(),
                        rule: rule_id,
                    })
                    .map_err(e)?;
                // Show the month it's in.
                self.month = date.with_day(1).unwrap_or(date);
                Ok(if id > 0 { "Saved" } else { "Added" }.into())
            }
        }
    }
}

impl MainWindowHandlers for App {
    fn page_changed(&mut self, ui: &MainWindow, _page: i32) {
        self.refresh(ui);
    }

    fn prev_month(&mut self, ui: &MainWindow) {
        self.month = self
            .month
            .checked_sub_months(Months::new(1))
            .unwrap_or(self.month);
        self.refresh(ui);
    }

    fn next_month(&mut self, ui: &MainWindow) {
        self.month = self
            .month
            .checked_add_months(Months::new(1))
            .unwrap_or(self.month);
        self.refresh(ui);
    }

    fn add_clicked(&mut self, ui: &MainWindow) {
        self.open_sheet(ui, Editing::NewTx);
    }

    fn tx_clicked(&mut self, ui: &MainWindow, id: i32) {
        self.open_sheet(ui, Editing::Tx(id.into()));
    }

    fn filter_changed(&mut self, ui: &MainWindow) {
        self.refresh(ui);
    }

    fn import_clicked(&mut self, ui: &MainWindow) {
        let Some(path) =
            perox_ui::files::open(ui, "Import transactions", &[("CSV", &["csv", "txt"][..])])
        else {
            return;
        };
        let result = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| csvio::import(&self.store, &text));
        match result {
            Ok(r) => {
                self.refresh(ui);
                let mut msg = format!(
                    "Imported {} transaction{}",
                    r.added,
                    if r.added == 1 { "" } else { "s" }
                );
                if !r.skipped.is_empty() {
                    msg.push_str(&format!("; skipped {}", r.skipped.join(", ")));
                }
                self.toast(ui, msg);
            }
            Err(e) => self.failed(ui, "Couldn't import", e),
        }
    }

    fn export_clicked(&mut self, ui: &MainWindow) {
        let txs = match self.store.transactions(&self.filter(ui)) {
            Ok(t) => t,
            Err(e) => return self.failed(ui, "Couldn't export", e),
        };
        let name = format!("transactions-{}.csv", ym(self.month));
        let Some(path) =
            perox_ui::files::save(ui, "Export transactions", &name, &[("CSV", &["csv"][..])])
        else {
            return;
        };
        match csvio::write(&self.store, &txs)
            .and_then(|t| std::fs::write(&path, t).map_err(|e| e.to_string()))
        {
            Ok(()) => self.toast(
                ui,
                format!("Exported {} transactions to {}", txs.len(), path.display()),
            ),
            Err(e) => self.failed(ui, "Couldn't export", e),
        }
    }

    fn rule_toggled(&mut self, ui: &MainWindow, id: i32, on: bool) {
        let result = self.store.rules().and_then(|rules| {
            match rules.into_iter().find(|r| r.id == i64::from(id)) {
                Some(mut r) => {
                    r.active = on;
                    self.store.save_rule(&r).map(|_| ())
                }
                None => Ok(()),
            }
        });
        if let Err(e) = result {
            self.failed(ui, "Couldn't change it", e);
        }
        if on {
            let _ = self.store.post_due(today());
        }
        self.refresh(ui);
    }

    fn rule_clicked(&mut self, ui: &MainWindow, id: i32) {
        self.open_sheet(ui, Editing::Rule(id.into()));
    }

    fn rule_removed(&mut self, ui: &MainWindow, id: i32) {
        match self.store.delete_rule(id.into()) {
            Ok(()) => self.toast(ui, "Removed: the transactions it posted stay"),
            Err(e) => self.failed(ui, "Couldn't remove it", e),
        }
        self.refresh(ui);
    }

    fn post_due_clicked(&mut self, ui: &MainWindow) {
        match self.store.post_due(today()) {
            Ok(0) => self.toast(ui, "Nothing is due"),
            Ok(n) => {
                self.refresh(ui);
                self.toast(
                    ui,
                    format!("Posted {n} transaction{}", if n == 1 { "" } else { "s" }),
                );
            }
            Err(e) => self.failed(ui, "Couldn't post them", e),
        }
    }

    fn new_rule_clicked(&mut self, ui: &MainWindow) {
        self.open_sheet(ui, Editing::NewRule);
    }

    fn report_csv_clicked(&mut self, ui: &MainWindow) {
        let table = match self.store.db.query(&ui.get_report_query()) {
            Ok(t) => t,
            Err(e) => return self.failed(ui, "Couldn't export", e),
        };
        let name = format!("categories-{}.csv", ym(self.month));
        let Some(path) =
            perox_ui::files::save(ui, "Export the breakdown", &name, &[("CSV", &["csv"][..])])
        else {
            return;
        };
        let mut w = csv::Writer::from_writer(Vec::new());
        let _ = w.write_record(&table.columns);
        for r in &table.rows {
            let _ = w.write_record(r);
        }
        let bytes = w.into_inner().unwrap_or_default();
        match std::fs::write(&path, bytes) {
            Ok(()) => self.toast(ui, format!("Saved {}", path.display())),
            Err(e) => self.failed(ui, "Couldn't save", e),
        }
    }

    fn report_html_clicked(&mut self, ui: &MainWindow) {
        let base = self.base();
        let (first, last) = store::month_bounds(self.month);
        let txs = self
            .store
            .transactions(&Filter {
                month: ym(self.month),
                ..Filter::default()
            })
            .unwrap_or_default();
        let (income, spent) = self
            .store
            .totals(&first.to_string(), &last.to_string())
            .unwrap_or((0, 0));
        let lines = self
            .store
            .spending_by_category(&ym(self.month))
            .unwrap_or_default()
            .into_iter()
            .map(|(c, v)| {
                let cat = self.category(c);
                report::Line {
                    name: cat.map_or("Other".into(), |c| c.name.clone()),
                    color: cat.map_or("#94a3b8".into(), |c| c.color.clone()),
                    spent: v,
                    budget: cat.and_then(|c| c.budget),
                    count: txs.iter().filter(|t| t.category == c && !t.income).count(),
                }
            })
            .collect();
        let r = report::Report {
            title: self.month.format("%B %Y").to_string(),
            base,
            income,
            spent,
            lines,
            transactions: txs
                .iter()
                .map(|t| {
                    (
                        t.date.to_string(),
                        t.payee.clone(),
                        self.category(t.category)
                            .map_or("Other".into(), |c| c.name.clone()),
                        t.base,
                    )
                })
                .collect(),
        };
        let name = format!("expense-report-{}.html", ym(self.month));
        let Some(path) =
            perox_ui::files::save(ui, "Save the report", &name, &[("Web page", &["html"][..])])
        else {
            return;
        };
        match std::fs::write(&path, r.html()) {
            Ok(()) => self.toast(ui, format!("Saved the report: {}", path.display())),
            Err(e) => self.failed(ui, "Couldn't save", e),
        }
    }

    fn budget_edited(&mut self, ui: &MainWindow, id: i32, text: SharedString) {
        let limit = if text.trim().is_empty() {
            Ok(None)
        } else {
            money::parse(&text).map(Some)
        };
        match limit {
            Ok(l) => match self.store.set_budget(id.into(), l) {
                Ok(()) => self.toast(
                    ui,
                    if l.is_some() {
                        "Budget saved"
                    } else {
                        "Limit removed"
                    },
                ),
                Err(e) => self.failed(ui, "Couldn't save it", e),
            },
            Err(e) => self.toast(ui, e),
        }
        self.refresh(ui);
    }

    fn rate_edited(&mut self, ui: &MainWindow, code: SharedString, text: SharedString) {
        match text.trim().parse::<f64>() {
            Ok(r) if r > 0.0 && r.is_finite() => {
                if let Err(e) = self.store.set_rate(&code, r) {
                    self.failed(ui, "Couldn't save the rate", e);
                } else {
                    self.toast(
                        ui,
                        format!("1 {code} = {r} {}: totals updated", self.base()),
                    );
                }
            }
            _ => self.toast(ui, "A rate is a number above 0, like 1.08"),
        }
        self.refresh(ui);
    }

    fn base_changed(&mut self, ui: &MainWindow, index: i32) {
        if let Some((code, _)) = store::CURRENCIES.get(index.max(0) as usize) {
            match self.store.set_base(code) {
                Ok(()) => self.toast(ui, format!("Totals are now in {code}")),
                Err(e) => self.failed(ui, "Couldn't change it", e),
            }
        }
        self.refresh(ui);
    }

    fn add_category_clicked(&mut self, ui: &MainWindow) {
        let name = ui.get_new_category().trim().to_owned();
        if name.is_empty() {
            return self.toast(ui, "Type the new category's name first");
        }
        let swatch = ui
            .get_swatches()
            .row_data(ui.get_new_color().max(0) as usize);
        let hex = swatch.map_or("#6366f1".to_owned(), |c| {
            format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue())
        });
        match self.store.add_category(&name, &hex) {
            Ok(_) => {
                ui.set_new_category("".into());
                self.toast(ui, format!("Added {name}"));
            }
            Err(_) => self.toast(ui, format!("There's a category called {name} already")),
        }
        self.refresh(ui);
    }

    fn sample_data_clicked(&mut self, ui: &MainWindow) {
        if !self
            .store
            .transactions(&Filter::default())
            .unwrap_or_default()
            .is_empty()
        {
            return self.toast(
                ui,
                "The sample is for an empty ledger: Delete all data first",
            );
        }
        match sample::load(&self.store, today()) {
            Ok(n) => {
                self.month = today().with_day(1).unwrap_or_else(today);
                self.refresh(ui);
                self.toast(ui, format!("Loaded {n} sample transactions"));
            }
            Err(e) => self.failed(ui, "Couldn't load it", e),
        }
    }

    fn clear_data_clicked(&mut self, ui: &MainWindow) {
        // Pressed twice within 5 s: no dialog needed, and it works the same everywhere.
        if !self
            .armed
            .is_some_and(|t| t.elapsed() < Duration::from_secs(5))
        {
            self.armed = Some(Instant::now());
            return self.toast(
                ui,
                "This deletes every transaction, rule and category. Press again to delete.",
            );
        }
        self.armed = None;
        match self.store.clear() {
            Ok(()) => self.toast(ui, "Deleted: a fresh start"),
            Err(e) => self.failed(ui, "Couldn't delete", e),
        }
        self.refresh(ui);
    }

    fn save_clicked(&mut self, ui: &MainWindow) {
        match self.save(ui) {
            Ok(msg) => {
                ui.set_editing(false);
                self.refresh(ui);
                self.toast(ui, msg);
            }
            Err(e) => ui.set_edit_error(e.into()),
        }
    }

    fn delete_clicked(&mut self, ui: &MainWindow) {
        let result = match self.editing {
            Editing::Tx(id) => self.store.delete_tx(id).map(|_| "Deleted"),
            Editing::Rule(id) => self
                .store
                .delete_rule(id)
                .map(|_| "Removed: the transactions it posted stay"),
            _ => Ok(""),
        };
        match result {
            Ok(msg) => {
                ui.set_editing(false);
                self.refresh(ui);
                if !msg.is_empty() {
                    self.toast(ui, msg);
                }
            }
            Err(e) => ui.set_edit_error(e.to_string().into()),
        }
    }

    fn receipt_clicked(&mut self, ui: &MainWindow) {
        let types = [(
            "Images and PDFs",
            &["png", "jpg", "jpeg", "heic", "webp", "pdf"][..],
        )];
        let Some(file) = perox_ui::files::open(ui, "Attach a receipt", &types) else {
            return;
        };
        let name = file
            .file_name()
            .map_or("receipt".into(), |n| n.to_string_lossy().into_owned());
        let stored = format!("{}-{name}", Local::now().format("%Y%m%d%H%M%S"));
        let _ = std::fs::create_dir_all(&self.receipts);
        match std::fs::copy(&file, self.receipts.join(&stored)) {
            Ok(_) => {
                self.receipt = stored;
                ui.set_edit_receipt(name.into());
            }
            Err(e) => ui.set_edit_error(format!("Couldn't attach it: {e}").into()),
        }
    }

    fn date_picked(&mut self, ui: &MainWindow, year: i32, month: i32, day: i32) {
        if let Some(d) = NaiveDate::from_ymd_opt(year, month.max(1) as u32, day.max(1) as u32) {
            ui.set_edit_date(d.to_string().into());
        }
    }
}

use slint::Model;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = perox_ui::data_dir("Expense Tracker");
    let file = dir.join("expenses.db");
    let store = Store::open(&format!("sqlite:{}", file.display()))?;
    let ui = MainWindow::new()?;
    // The home folder as ~, as people write it.
    let shown = std::env::var("HOME")
        .ok()
        .filter(|h| !h.is_empty())
        .and_then(|h| {
            file.strip_prefix(h)
                .ok()
                .map(|rest| format!("~/{}", rest.display()))
        })
        .unwrap_or_else(|| file.display().to_string());
    ui.set_data_file(shown.into());
    let mut app = App {
        store,
        month: today().with_day(1).unwrap_or_else(today),
        editing: Editing::NewTx,
        categories: Vec::new(),
        receipts: dir.join("receipts"),
        receipt: String::new(),
        toast: slint::Timer::default(),
        armed: None,
    };
    // The first time: a year of sample data to explore (Settings deletes it).
    let first_run = app.store.setting("started").is_none();
    if first_run {
        let _ = app.store.set_setting("started", &today().to_string());
        let _ = sample::load(&app.store, today());
    }
    let posted = app.store.post_due(today()).unwrap_or(0);
    app.refresh(&ui);
    if first_run {
        app.toast(
            &ui,
            "Welcome! This is sample data: Settings › Delete all data starts fresh.",
        );
    } else if posted > 0 {
        app.toast(
            &ui,
            format!(
                "Posted {posted} recurring transaction{} that came due",
                if posted == 1 { "" } else { "s" }
            ),
        );
    }
    // `--page reports` opens on a page (Dashboard, Transactions, Recurring, Reports,
    // Budgets, Settings), for screenshots and links.
    let args: Vec<String> = std::env::args().collect();
    if let Some(name) = args
        .iter()
        .position(|a| a == "--page")
        .and_then(|i| args.get(i + 1))
    {
        let pages = [
            "dashboard",
            "transactions",
            "recurring",
            "reports",
            "budgets",
            "settings",
        ];
        if let Some(p) = pages.iter().position(|p| p.eq_ignore_ascii_case(name)) {
            ui.set_page(p as i32);
        }
    }
    ui.connect(app);
    ui.run()?;
    Ok(())
}
