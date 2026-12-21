//! Two sample boards to try the app with, and a board as Markdown.

use chrono::{Days, NaiveDate};

use crate::board::{Board, COLORS, Card, Check, NamedItem, Stamp, new_board, new_id};

fn named(name: &str, color: &str, device: &str) -> NamedItem {
    NamedItem {
        id: new_id(device),
        name: name.into(),
        color: color.into(),
        stamp: Stamp::new(device),
        deleted: false,
    }
}

/// A software team's board and a content calendar, with `me` on them.
pub fn boards(me: &str, device: &str, today: NaiveDate) -> Vec<Board> {
    let me = if me.trim().is_empty() {
        "You"
    } else {
        me.trim()
    };
    let day = |n: i64| -> String {
        if n >= 0 {
            today.checked_add_days(Days::new(n as u64))
        } else {
            today.checked_sub_days(Days::new((-n) as u64))
        }
        .map(|d| d.to_string())
        .unwrap_or_default()
    };
    let mut out = Vec::new();

    let mut b = new_board("Website relaunch", COLORS[0], 1, "", device);
    b.members = vec![
        named(me, "#0ea5e9", device),
        named("Lee Park", "#f59e0b", device),
        named("Jonas Weber", "#10b981", device),
    ];
    b.labels = vec![
        named("Design", "#ec4899", device),
        named("Backend", "#6366f1", device),
        named("Docs", "#10b981", device),
        named("Bug", "#ef4444", device),
    ];
    if let Some(c) = b.columns.get_mut(2) {
        c.wip = 3;
    }
    let cols: Vec<String> = b.columns().iter().map(|c| c.id.clone()).collect();
    let m: Vec<String> = b.members.iter().map(|x| x.id.clone()).collect();
    let l: Vec<String> = b.labels.iter().map(|x| x.id.clone()).collect();
    // (column, title, notes, labels, who, due in days, checklist)
    type Sample<'a> = (
        usize,
        &'a str,
        &'a str,
        &'a [usize],
        Option<usize>,
        i64,
        &'a [(&'a str, bool)],
    );
    let cards: &[Sample] = &[
        (
            0,
            "Pricing page copy",
            "Three tiers, annual toggle. Check the numbers with finance.",
            &[2],
            Some(1),
            9,
            &[],
        ),
        (0, "Cookie banner", "", &[0, 1], None, 0, &[]),
        (
            0,
            "Newsletter sign-up in the footer",
            "",
            &[0],
            Some(2),
            0,
            &[],
        ),
        (
            1,
            "Design the onboarding screens",
            "Welcome, sign in, first board. Mobile first.",
            &[0],
            Some(0),
            3,
            &[
                ("Sketch the flows", true),
                ("High-fidelity mockups", true),
                ("Prototype for testing", false),
                ("Hand off to dev", false),
            ],
        ),
        (
            1,
            "Checkout API",
            "Stripe payment intents; webhooks for refunds.",
            &[1],
            Some(2),
            5,
            &[
                ("Create intents", true),
                ("Webhooks", true),
                ("Refunds", false),
                ("Tests", false),
            ],
        ),
        (
            1,
            "Search results are slow",
            "p95 is 1.8 s on /search. Add an index on products(name).",
            &[1, 3],
            Some(0),
            -1,
            &[],
        ),
        (
            2,
            "Release notes for 2.0",
            "",
            &[2],
            Some(1),
            1,
            &[("Collect changes", true), ("Draft", false)],
        ),
        (
            2,
            "Accessibility review",
            "Contrast, focus order, screen reader labels.",
            &[0],
            Some(0),
            6,
            &[],
        ),
        (
            3,
            "Set up CI",
            "",
            &[1],
            Some(2),
            -6,
            &[("Build", true), ("Test", true), ("Deploy previews", true)],
        ),
        (3, "Brand colours", "", &[0], Some(1), -10, &[]),
    ];
    for (i, (col, title, notes, labels, who, due, checks)) in cards.iter().enumerate() {
        b.cards.push(Card {
            id: new_id(device),
            column: cols[*col].clone(),
            order: i as f64,
            title: (*title).into(),
            notes: (*notes).into(),
            labels: labels.iter().map(|x| l[*x].clone()).collect(),
            person: who.map(|w| m[w].clone()).unwrap_or_default(),
            due: if *due == 0 { String::new() } else { day(*due) },
            checks: checks
                .iter()
                .map(|(t, d)| Check {
                    id: new_id(device),
                    text: (*t).into(),
                    done: *d,
                })
                .collect(),
            created: crate::board::now() - 86_400_000 * (12 - i as i64),
            created_by: me.into(),
            stamp: Stamp::new(device),
            deleted: false,
        });
    }
    out.push(b);

    let mut b = new_board("Content calendar", COLORS[3], 2, "", device);
    b.members = vec![
        named(me, "#0ea5e9", device),
        named("Ana Ruiz", "#ec4899", device),
    ];
    b.labels = vec![
        named("Blog", "#6366f1", device),
        named("Video", "#ef4444", device),
        named("Social", "#14b8a6", device),
    ];
    let cols: Vec<String> = b.columns().iter().map(|c| c.id.clone()).collect();
    let m: Vec<String> = b.members.iter().map(|x| x.id.clone()).collect();
    let l: Vec<String> = b.labels.iter().map(|x| x.id.clone()).collect();
    let cards: &[(usize, &str, usize, Option<usize>, i64)] = &[
        (0, "Behind the scenes of the redesign", 0, None, 0),
        (0, "Customer story: Northwind", 1, Some(1), 14),
        (
            1,
            "10 keyboard shortcuts everyone should know",
            0,
            Some(0),
            2,
        ),
        (1, "Launch teaser clip", 1, Some(1), 4),
        (2, "Year in review", 0, Some(0), 0),
        (3, "How we test on real phones", 0, Some(1), -3),
        (3, "December update thread", 2, Some(0), -1),
    ];
    for (i, (col, title, label, who, due)) in cards.iter().enumerate() {
        b.cards.push(Card {
            id: new_id(device),
            column: cols[*col].clone(),
            order: i as f64,
            title: (*title).into(),
            labels: vec![l[*label].clone()],
            person: who.map(|w| m[w].clone()).unwrap_or_default(),
            due: if *due == 0 { String::new() } else { day(*due) },
            created: crate::board::now(),
            created_by: me.into(),
            stamp: Stamp::new(device),
            ..Default::default()
        });
    }
    out.push(b);
    out
}

/// The board as Markdown: a heading per column, a task line per card, its checklist
/// under it.
pub fn markdown(b: &Board) -> String {
    let mut s = format!("# {}\n", b.name);
    let done = b.done_column();
    for col in b.columns() {
        s.push_str(&format!("\n## {}\n\n", col.name));
        let cards = b.cards_in(&col.id);
        if cards.is_empty() {
            s.push_str("_Nothing here._\n");
        }
        for c in cards {
            let tick = if Some(&col.id) == done.as_ref() {
                "x"
            } else {
                " "
            };
            let mut line = format!("- [{tick}] {}", c.title);
            if let Some(p) = b.members.iter().find(|m| m.id == c.person && !m.deleted) {
                line.push_str(&format!(" · @{}", p.name.replace(' ', "")));
            }
            if !c.due.is_empty() {
                line.push_str(&format!(" · due {}", c.due));
            }
            for id in &c.labels {
                if let Some(l) = b.labels.iter().find(|l| &l.id == id && !l.deleted) {
                    line.push_str(&format!(" #{}", l.name.replace(' ', "-")));
                }
            }
            s.push_str(&line);
            s.push('\n');
            for n in c.notes.lines().filter(|n| !n.trim().is_empty()) {
                s.push_str(&format!("  > {}\n", n.trim()));
            }
            for ch in &c.checks {
                s.push_str(&format!(
                    "  - [{}] {}\n",
                    if ch.done { "x" } else { " " },
                    ch.text
                ));
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_samples_and_their_markdown() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let bs = boards("Dana Reyes", "dev", today);
        assert_eq!(bs.len(), 2);
        assert_eq!(bs[0].columns().len(), 4);
        assert!(bs[0].live_cards() >= 10);
        let md = markdown(&bs[0]);
        assert!(md.starts_with("# Website relaunch\n"));
        assert!(md.contains("## Review"));
        assert!(md.contains("- [x] Set up CI"));
        assert!(md.contains("@DanaReyes"));
        assert!(md.contains("  - [x] Sketch the flows"));
    }
}
