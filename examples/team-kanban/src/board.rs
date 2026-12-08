//! A board and how two copies of it merge.
//!
//! A board is a file anyone with the folder can change, on any device, even offline. So
//! every column, card, person and label carries when it was last changed (and by which
//! device): merging two copies keeps, item by item, the newer one. Deleting leaves a
//! marker (`deleted`), so a delete isn't undone by a copy that still has the item. Cards
//! are ordered by a number between their neighbours', so moving one changes only it.

use serde::{Deserialize, Serialize};

/// Milliseconds since 1970: when something changed.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// A new id: unique across devices (time, a counter and the device).
pub fn new_id(device: &str) -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let tail: String = device
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(6)
        .collect();
    format!("{:x}{n:x}{tail}", now())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stamp {
    pub updated: i64,
    pub by: String,
}

impl Stamp {
    pub fn new(device: &str) -> Self {
        Self {
            updated: now(),
            by: device.to_owned(),
        }
    }

    fn newer_than(&self, other: &Stamp) -> bool {
        (self.updated, &self.by) > (other.updated, &other.by)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Column {
    pub id: String,
    pub name: String,
    /// At most this many cards at once (0: no limit).
    pub wip: u32,
    pub order: f64,
    pub stamp: Stamp,
    pub deleted: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Check {
    pub id: String,
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Card {
    pub id: String,
    pub column: String,
    pub order: f64,
    pub title: String,
    pub notes: String,
    pub labels: Vec<String>,
    /// A member's id, or empty.
    pub person: String,
    /// `YYYY-MM-DD`, or empty.
    pub due: String,
    pub checks: Vec<Check>,
    pub created: i64,
    pub created_by: String,
    pub stamp: Stamp,
    pub deleted: bool,
}

/// A person on the board, or a label: a name and a colour.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NamedItem {
    pub id: String,
    pub name: String,
    pub color: String,
    pub stamp: Stamp,
    pub deleted: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
    /// The file format: 1.
    pub format: u32,
    pub id: String,
    pub name: String,
    pub color: String,
    /// When the name or colour changed.
    pub stamp: Stamp,
    pub columns: Vec<Column>,
    pub cards: Vec<Card>,
    pub members: Vec<NamedItem>,
    pub labels: Vec<NamedItem>,
}

trait Item {
    fn id(&self) -> &str;
    fn stamp(&self) -> &Stamp;
}

macro_rules! item {
    ($t:ty) => {
        impl Item for $t {
            fn id(&self) -> &str {
                &self.id
            }
            fn stamp(&self) -> &Stamp {
                &self.stamp
            }
        }
    };
}
item!(Column);
item!(Card);
item!(NamedItem);

/// Both lists' items, the newer of each id.
fn merge_items<T: Item + Clone>(mine: &[T], theirs: &[T]) -> Vec<T> {
    let mut out: Vec<T> = mine.to_vec();
    for t in theirs {
        match out.iter_mut().find(|m| m.id() == t.id()) {
            Some(m) => {
                if t.stamp().newer_than(m.stamp()) {
                    *m = t.clone();
                }
            }
            None => out.push(t.clone()),
        }
    }
    out
}

impl Board {
    /// The two copies merged: item by item, the newer.
    pub fn merge(&self, other: &Board) -> Board {
        let (name, color, stamp) = if other.stamp.newer_than(&self.stamp) {
            (other.name.clone(), other.color.clone(), other.stamp.clone())
        } else {
            (self.name.clone(), self.color.clone(), self.stamp.clone())
        };
        Board {
            format: 1,
            id: self.id.clone(),
            name,
            color,
            stamp,
            columns: merge_items(&self.columns, &other.columns),
            cards: merge_items(&self.cards, &other.cards),
            members: merge_items(&self.members, &other.members),
            labels: merge_items(&self.labels, &other.labels),
        }
    }

    /// The columns not deleted, in order.
    pub fn columns(&self) -> Vec<&Column> {
        let mut v: Vec<&Column> = self.columns.iter().filter(|c| !c.deleted).collect();
        v.sort_by(|a, b| a.order.total_cmp(&b.order).then(a.id.cmp(&b.id)));
        v
    }

    /// A column's cards, in order.
    pub fn cards_in(&self, column: &str) -> Vec<&Card> {
        let mut v: Vec<&Card> = self
            .cards
            .iter()
            .filter(|c| !c.deleted && c.column == column)
            .collect();
        v.sort_by(|a, b| a.order.total_cmp(&b.order).then(a.id.cmp(&b.id)));
        v
    }

    pub fn card(&self, id: &str) -> Option<&Card> {
        self.cards.iter().find(|c| c.id == id && !c.deleted)
    }

    pub fn card_mut(&mut self, id: &str) -> Option<&mut Card> {
        self.cards.iter_mut().find(|c| c.id == id && !c.deleted)
    }

    pub fn members(&self) -> Vec<&NamedItem> {
        self.members.iter().filter(|m| !m.deleted).collect()
    }

    pub fn labels(&self) -> Vec<&NamedItem> {
        self.labels.iter().filter(|m| !m.deleted).collect()
    }

    pub fn live_cards(&self) -> usize {
        let cols: Vec<&str> = self.columns().iter().map(|c| c.id.as_str()).collect();
        self.cards
            .iter()
            .filter(|c| !c.deleted && cols.contains(&c.column.as_str()))
            .count()
    }

    /// The last column: where finished cards go.
    pub fn done_column(&self) -> Option<String> {
        self.columns().last().map(|c| c.id.clone())
    }

    /// When anything on the board last changed.
    pub fn last_change(&self) -> i64 {
        let s = self.stamp.updated;
        self.columns
            .iter()
            .map(|c| c.stamp.updated)
            .chain(self.cards.iter().map(|c| c.stamp.updated))
            .chain(self.members.iter().map(|c| c.stamp.updated))
            .chain(self.labels.iter().map(|c| c.stamp.updated))
            .fold(s, i64::max)
    }

    /// Moves a card into `column`, at `index` among the cards there (not counting it).
    pub fn move_card(&mut self, id: &str, column: &str, index: usize, device: &str) {
        let others: Vec<f64> = self
            .cards_in(column)
            .into_iter()
            .filter(|c| c.id != id)
            .map(|c| c.order)
            .collect();
        let i = index.min(others.len());
        let order = match (i.checked_sub(1).map(|p| others[p]), others.get(i).copied()) {
            (None, None) => 1.0,
            (None, Some(next)) => next - 1.0,
            (Some(prev), None) => prev + 1.0,
            (Some(prev), Some(next)) => (prev + next) / 2.0,
        };
        let crowded = i > 0 && i < others.len() && (others[i] - others[i - 1]).abs() < 1e-9;
        if let Some(c) = self.card_mut(id) {
            c.column = column.to_owned();
            c.order = order;
            c.stamp = Stamp::new(device);
        }
        if crowded {
            self.renumber(column, device);
        }
    }

    /// The column's cards numbered 1, 2, 3… again (when orders got too close).
    fn renumber(&mut self, column: &str, device: &str) {
        let ids: Vec<String> = self.cards_in(column).iter().map(|c| c.id.clone()).collect();
        for (n, id) in ids.iter().enumerate() {
            if let Some(c) = self.card_mut(id) {
                c.order = n as f64 + 1.0;
                c.stamp = Stamp::new(device);
            }
        }
    }

    /// The next order at the end of a column.
    pub fn end_of(&self, column: &str) -> f64 {
        self.cards_in(column).last().map_or(1.0, |c| c.order + 1.0)
    }
}

/// The columns a new board starts with.
pub const TEMPLATES: &[&[&str]] = &[
    &["To do", "Doing", "Done"],
    &["Backlog", "In progress", "Review", "Done"],
    &["Ideas", "Writing", "Editing", "Published"],
    &[],
];

pub const COLORS: &[&str] = &[
    "#7c3aed", "#0ea5e9", "#10b981", "#f59e0b", "#ec4899", "#ef4444", "#6366f1", "#14b8a6",
];

pub fn new_board(name: &str, color: &str, template: usize, me: &str, device: &str) -> Board {
    let mut b = Board {
        format: 1,
        id: new_id(device),
        name: name.to_owned(),
        color: color.to_owned(),
        stamp: Stamp::new(device),
        ..Default::default()
    };
    for (i, c) in TEMPLATES
        .get(template)
        .copied()
        .unwrap_or(&[])
        .iter()
        .enumerate()
    {
        b.columns.push(Column {
            id: new_id(device),
            name: (*c).to_owned(),
            wip: 0,
            order: i as f64 + 1.0,
            stamp: Stamp::new(device),
            deleted: false,
        });
    }
    if !me.is_empty() {
        b.members.push(NamedItem {
            id: new_id(device),
            name: me.to_owned(),
            color: COLORS[1].to_owned(),
            stamp: Stamp::new(device),
            deleted: false,
        });
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board_with(cards: &[(&str, f64)]) -> Board {
        let mut b = new_board("B", "#000", 0, "Me", "dev1");
        let col = b.columns()[0].id.clone();
        for (id, order) in cards {
            b.cards.push(Card {
                id: (*id).into(),
                column: col.clone(),
                order: *order,
                title: (*id).into(),
                stamp: Stamp {
                    updated: 1,
                    by: "dev1".into(),
                },
                ..Default::default()
            });
        }
        b
    }

    fn titles(b: &Board, col: &str) -> Vec<String> {
        b.cards_in(col).iter().map(|c| c.title.clone()).collect()
    }

    #[test]
    fn moving_a_card_puts_it_between_its_new_neighbours() {
        let mut b = board_with(&[("a", 1.0), ("b", 2.0), ("c", 3.0)]);
        let col = b.columns()[0].id.clone();
        b.move_card("c", &col, 0, "dev1");
        assert_eq!(titles(&b, &col), ["c", "a", "b"]);
        b.move_card("c", &col, 1, "dev1");
        assert_eq!(titles(&b, &col), ["a", "c", "b"]);
        b.move_card("a", &col, 3, "dev1");
        assert_eq!(titles(&b, &col), ["c", "b", "a"]);
        let done = b.columns()[2].id.clone();
        b.move_card("b", &done, 0, "dev1");
        assert_eq!(titles(&b, &done), ["b"]);
        assert_eq!(titles(&b, &col), ["c", "a"]);
        // Many moves to the same place: the orders never collide.
        for _ in 0..80 {
            b.move_card("a", &col, 1, "dev1");
            b.move_card("c", &col, 1, "dev1");
        }
        assert_eq!(b.cards_in(&col).len(), 2);
    }

    #[test]
    fn two_devices_edits_merge_card_by_card() {
        let base = board_with(&[("a", 1.0), ("b", 2.0)]);
        let col = base.columns()[0].id.clone();
        let mut mine = base.clone();
        let mut theirs = base.clone();
        // I rename a; they move b and add c; both later than the base.
        let a = mine.card_mut("a").unwrap();
        a.title = "a, renamed".into();
        a.stamp = Stamp {
            updated: 10,
            by: "dev1".into(),
        };
        let b = theirs.card_mut("b").unwrap();
        b.order = 0.5;
        b.stamp = Stamp {
            updated: 11,
            by: "dev2".into(),
        };
        theirs.cards.push(Card {
            id: "c".into(),
            column: col.clone(),
            order: 9.0,
            title: "c".into(),
            stamp: Stamp {
                updated: 12,
                by: "dev2".into(),
            },
            ..Default::default()
        });
        let m1 = mine.merge(&theirs);
        let m2 = theirs.merge(&mine);
        assert_eq!(titles(&m1, &col), ["b", "a, renamed", "c"]);
        assert_eq!(titles(&m1, &col), titles(&m2, &col));
    }

    #[test]
    fn a_delete_wins_over_an_older_edit() {
        let base = board_with(&[("a", 1.0)]);
        let col = base.columns()[0].id.clone();
        let mut mine = base.clone();
        let mut theirs = base.clone();
        let a = mine.card_mut("a").unwrap();
        a.title = "edited".into();
        a.stamp = Stamp {
            updated: 5,
            by: "dev1".into(),
        };
        let t = theirs.cards.iter_mut().find(|c| c.id == "a").unwrap();
        t.deleted = true;
        t.stamp = Stamp {
            updated: 6,
            by: "dev2".into(),
        };
        assert!(mine.merge(&theirs).cards_in(&col).is_empty());
        assert!(theirs.merge(&mine).cards_in(&col).is_empty());
    }

    #[test]
    fn a_board_round_trips_as_json() {
        let b = board_with(&[("a", 1.0)]);
        let text = serde_json::to_string_pretty(&b).unwrap();
        let back: Board = serde_json::from_str(&text).unwrap();
        assert_eq!(b, back);
        // An older file without some fields still reads.
        let old: Board =
            serde_json::from_str(r#"{"id":"x","name":"Old","cards":[{"id":"c","title":"t"}]}"#)
                .unwrap();
        assert_eq!(old.cards[0].title, "t");
    }
}
