//! The monthly report as a page to keep, print or send: one self-contained HTML file
//! with the month's numbers, a chart of spending by category and every transaction.

use crate::money::{money, signed};

/// One category's line.
#[derive(Debug, Clone)]
pub struct Line {
    pub name: String,
    pub color: String,
    pub spent: i64,
    pub budget: Option<i64>,
    pub count: usize,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub title: String,
    pub base: String,
    pub income: i64,
    pub spent: i64,
    pub lines: Vec<Line>,
    /// Date, payee, category, amount (signed base cents).
    pub transactions: Vec<(String, String, String, i64)>,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

impl Report {
    pub fn html(&self) -> String {
        let b = &self.base;
        let max = self.lines.iter().map(|l| l.spent).max().unwrap_or(1).max(1);
        let bars: String = self
            .lines
            .iter()
            .map(|l| {
                let pct = 100.0 * l.spent as f64 / max as f64;
                let budget = l.budget.map_or_else(String::new, |x| format!(" of {}", money(x, b)));
                format!(
                    "<div class=row><span class=name><i style=\"background:{c}\"></i>{n} <small>{k}</small></span><span class=bar><b style=\"width:{pct:.1}%;background:{c}\"></b></span><span class=amt>{a}{budget}</span></div>",
                    c = esc(&l.color),
                    n = esc(&l.name),
                    k = if l.count == 1 { "1 payment".to_owned() } else { format!("{} payments", l.count) },
                    a = money(l.spent, b)
                )
            })
            .collect();
        let rows: String = self
            .transactions
            .iter()
            .map(|(d, p, c, a)| {
                format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"num {}\">{}</td></tr>",
                    esc(d),
                    esc(p),
                    esc(c),
                    if *a > 0 { "in" } else { "" },
                    signed(*a, b)
                )
            })
            .collect();
        let net = self.income - self.spent;
        format!(
            r#"<!doctype html><html lang=en><meta charset=utf-8><title>{title}</title>
<style>
body{{font:15px/1.5 -apple-system,"Segoe UI",Inter,sans-serif;color:#111827;background:#f5f6fa;margin:0;padding:40px}}
main{{max-width:860px;margin:auto;background:#fff;border-radius:18px;padding:40px;box-shadow:0 4px 24px #0f172a14}}
h1{{margin:0 0 4px;font-size:28px}} .sub{{color:#6b7280;margin:0 0 28px}}
.tiles{{display:grid;grid-template-columns:repeat(3,1fr);gap:14px;margin-bottom:32px}}
.tile{{border:1px solid #e9ebf2;border-radius:14px;padding:16px}} .tile span{{color:#6b7280;font-size:13px}} .tile b{{display:block;font-size:22px}}
h2{{font-size:17px;margin:28px 0 12px}}
.row{{display:grid;grid-template-columns:160px 1fr 190px;gap:12px;align-items:center;margin:8px 0}}
.name small{{color:#9ca3af}} .name i{{display:inline-block;width:10px;height:10px;border-radius:3px;margin-right:8px}}
.bar{{background:#eef0f5;border-radius:5px;height:10px;overflow:hidden}} .bar b{{display:block;height:100%;border-radius:5px}}
.amt{{text-align:right;font-variant-numeric:tabular-nums}}
table{{width:100%;border-collapse:collapse;font-size:14px}} td{{padding:8px 6px;border-bottom:1px solid #f0f1f5}}
.num{{text-align:right;font-variant-numeric:tabular-nums}} .in{{color:#059669}}
footer{{color:#9ca3af;font-size:12px;margin-top:28px}}
@media print{{body{{background:#fff;padding:0}} main{{box-shadow:none}}}}
</style>
<main><h1>{title}</h1><p class=sub>Expense Tracker report, amounts in {base}</p>
<div class=tiles><div class=tile><span>Income</span><b>{income}</b></div><div class=tile><span>Spent</span><b>{spent}</b></div><div class=tile><span>Net</span><b>{net}</b></div></div>
<h2>Spending by category</h2>{bars}
<h2>Transactions</h2><table>{rows}</table>
<footer>Made with Expense Tracker, a PeroxIDE sample.</footer></main>"#,
            title = esc(&self.title),
            base = esc(b),
            income = money(self.income, b),
            spent = money(self.spent, b),
            net = signed(net, b),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_and_shows_everything() {
        let r = Report {
            title: "June 2026".into(),
            base: "USD".into(),
            income: 520_000,
            spent: 302_040,
            lines: vec![Line {
                name: "Dining <&>".into(),
                color: "#f59e0b".into(),
                spent: 28_400,
                budget: Some(25_000),
                count: 7,
            }],
            transactions: vec![(
                "2026-06-03".into(),
                "Joe's <Diner>".into(),
                "Dining".into(),
                -1250,
            )],
        };
        let h = r.html();
        assert!(h.contains("Dining &lt;&amp;&gt;"));
        assert!(h.contains("Joe's &lt;Diner&gt;"));
        assert!(h.contains("$284.00 of $250.00"));
        assert!(h.contains("+$2,179.60"));
        assert!(!h.contains("<Diner>"));
    }
}
