//! What's logged, in SQLite (perox-ui's `Database`): each food eaten with its nutrition
//! (so foods from a model or a barcode keep theirs), weights, and the meal plan. Goals and
//! the AI settings are in `settings.json` beside it.

use perox_ui::data::{Database, Error, Param};
use serde::{Deserialize, Serialize};

use crate::foods::Per100;
use crate::nutri::Totals;

/// A day's totals: (day, kcal, protein, carbs, fat).
pub type DayTotals = (String, f64, f64, f64, f64);

pub const SLOTS: [&str; 4] = ["Breakfast", "Lunch", "Dinner", "Snacks"];

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: i64,
    pub day: String,
    pub slot: i64,
    pub name: String,
    /// How it was described: `2 piece`, `150 g`.
    pub amount: String,
    pub t: Totals,
}

#[derive(Debug)]
pub struct Store {
    pub db: Database,
}

impl Store {
    pub fn open(url: &str) -> Result<Self, Error> {
        let db = Database::open(url)?;
        for sql in [
            "CREATE TABLE IF NOT EXISTS entries (id INTEGER PRIMARY KEY, day TEXT NOT NULL, slot INTEGER NOT NULL, name TEXT NOT NULL, amount TEXT NOT NULL, grams REAL, kcal REAL, protein REAL, carbs REAL, fat REAL, sat REAL, fiber REAL, sugar REAL, sodium REAL, gl REAL, gi_carbs REAL)",
            "CREATE INDEX IF NOT EXISTS entries_day ON entries (day)",
            "CREATE TABLE IF NOT EXISTS weights (day TEXT PRIMARY KEY, kg REAL NOT NULL)",
            "CREATE TABLE IF NOT EXISTS plan (day TEXT NOT NULL, slot INTEGER NOT NULL, recipe TEXT NOT NULL, PRIMARY KEY (day, slot))",
        ] {
            db.execute(sql)?;
        }
        Ok(Store { db })
    }

    pub fn add(
        &self,
        day: &str,
        slot: i64,
        name: &str,
        amount: &str,
        t: &Totals,
    ) -> Result<i64, Error> {
        let p: Vec<Param> = vec![
            day.into(),
            slot.into(),
            name.into(),
            amount.into(),
            t.grams.into(),
            t.kcal.into(),
            t.protein.into(),
            t.carbs.into(),
            t.fat.into(),
            t.sat.into(),
            t.fiber.into(),
            t.sugar.into(),
            t.sodium.into(),
            t.gl.into(),
            t.gi_carbs.into(),
        ];
        self.db.insert_with(
            "INSERT INTO entries (day, slot, name, amount, grams, kcal, protein, carbs, fat, sat, fiber, sugar, sodium, gl, gi_carbs) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &p,
        )
    }

    pub fn remove(&self, id: i64) -> Result<(), Error> {
        self.db
            .execute_with("DELETE FROM entries WHERE id = ?", &[id.into()])?;
        Ok(())
    }

    pub fn day(&self, day: &str) -> Result<Vec<Entry>, Error> {
        let t = self.db.query_with(
            "SELECT id, day, slot, name, amount, grams, kcal, protein, carbs, fat, sat, fiber, sugar, sodium, gl, gi_carbs FROM entries WHERE day = ? ORDER BY slot, id",
            &[day.into()],
        )?;
        Ok(t.rows
            .iter()
            .map(|r| {
                let f = |i: usize| r[i].parse::<f64>().unwrap_or(0.0);
                Entry {
                    id: r[0].parse().unwrap_or(0),
                    day: r[1].clone(),
                    slot: r[2].parse().unwrap_or(0),
                    name: r[3].clone(),
                    amount: r[4].clone(),
                    t: Totals {
                        grams: f(5),
                        kcal: f(6),
                        protein: f(7),
                        carbs: f(8),
                        fat: f(9),
                        sat: f(10),
                        fiber: f(11),
                        sugar: f(12),
                        sodium: f(13),
                        gl: f(14),
                        gi_carbs: f(15),
                    },
                }
            })
            .collect())
    }

    /// Each day's calories from `from` to `to`, days without entries left out.
    pub fn calories(&self, from: &str, to: &str) -> Result<Vec<DayTotals>, Error> {
        let t = self.db.query_with(
            "SELECT day, SUM(kcal), SUM(protein), SUM(carbs), SUM(fat) FROM entries WHERE day >= ? AND day <= ? GROUP BY day ORDER BY day",
            &[from.into(), to.into()],
        )?;
        Ok(t.rows
            .iter()
            .map(|r| {
                let f = |i: usize| r[i].parse::<f64>().unwrap_or(0.0);
                (r[0].clone(), f(1), f(2), f(3), f(4))
            })
            .collect())
    }

    pub fn set_weight(&self, day: &str, kg: f64) -> Result<(), Error> {
        self.db.execute_with(
            "INSERT INTO weights (day, kg) VALUES (?, ?) ON CONFLICT(day) DO UPDATE SET kg = excluded.kg",
            &[day.into(), kg.into()],
        )?;
        Ok(())
    }

    /// Weights from `from` on, oldest first.
    pub fn weights(&self, from: &str) -> Result<Vec<(String, f64)>, Error> {
        let t = self.db.query_with(
            "SELECT day, kg FROM weights WHERE day >= ? ORDER BY day",
            &[from.into()],
        )?;
        Ok(t.rows
            .iter()
            .map(|r| (r[0].clone(), r[1].parse().unwrap_or(0.0)))
            .collect())
    }

    pub fn plan(&self, day: &str, slot: i64) -> Option<String> {
        self.db
            .query_with(
                "SELECT recipe FROM plan WHERE day = ? AND slot = ?",
                &[day.into(), slot.into()],
            )
            .ok()?
            .rows
            .first()
            .map(|r| r[0].clone())
    }

    pub fn set_plan(&self, day: &str, slot: i64, recipe: Option<&str>) -> Result<(), Error> {
        match recipe {
            Some(r) => self.db.execute_with(
                "INSERT INTO plan (day, slot, recipe) VALUES (?, ?, ?) ON CONFLICT(day, slot) DO UPDATE SET recipe = excluded.recipe",
                &[day.into(), slot.into(), r.into()],
            )?,
            None => self.db.execute_with("DELETE FROM plan WHERE day = ? AND slot = ?", &[day.into(), slot.into()])?,
        };
        Ok(())
    }
}

/// Goals and the AI's settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub kcal: f64,
    pub protein_pct: f64,
    pub carbs_pct: f64,
    pub fat_pct: f64,
    pub weight_goal: f64,
    pub ai: bool,
    pub ai_url: String,
    pub ai_model: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            kcal: 2000.0,
            protein_pct: 25.0,
            carbs_pct: 45.0,
            fat_pct: 30.0,
            weight_goal: 70.0,
            ai: true,
            ai_url: "http://127.0.0.1:11434".into(),
            ai_model: "llama3.2".into(),
        }
    }
}

impl Settings {
    /// Grams of protein, carbs and fat a day (4, 4 and 9 kcal a gram).
    pub fn grams(&self) -> (f64, f64, f64) {
        let sum = (self.protein_pct + self.carbs_pct + self.fat_pct).max(1.0);
        let k = self.kcal / sum;
        (
            self.protein_pct * k / 4.0,
            self.carbs_pct * k / 4.0,
            self.fat_pct * k / 9.0,
        )
    }

    pub fn load(path: &std::path::Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &std::path::Path) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, t);
        }
    }
}

/// A day's foods in one total.
pub fn total(entries: &[Entry]) -> Totals {
    entries.iter().fold(Totals::default(), |a, e| a.add(&e.t))
}

/// The nutrition of `grams` of a recipe's dish.
pub fn recipe_totals(r: &crate::foods::Recipe, foods: &[crate::foods::Food]) -> Totals {
    r.items.iter().fold(Totals::default(), |a, (n, g)| {
        let per = foods
            .iter()
            .find(|f| &f.name == n)
            .map_or(Per100::default(), |f| f.n);
        a.add(&Totals::of(&per, *g))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logs_and_totals() {
        let s = Store::open("sqlite::memory:").unwrap();
        let egg = Totals::of(
            &Per100 {
                kcal: 143.0,
                protein: 12.6,
                fat: 9.5,
                ..Per100::default()
            },
            100.0,
        );
        let id = s.add("2026-06-01", 0, "Egg", "2 piece", &egg).unwrap();
        s.add("2026-06-01", 2, "Egg's \"special\"", "100 g", &egg)
            .unwrap();
        let day = s.day("2026-06-01").unwrap();
        assert_eq!(day.len(), 2);
        assert_eq!(day[1].name, "Egg's \"special\"");
        assert!((total(&day).kcal - 286.0).abs() < 1e-6);
        s.remove(id).unwrap();
        assert_eq!(s.day("2026-06-01").unwrap().len(), 1);
        assert_eq!(s.calories("2026-05-01", "2026-06-30").unwrap().len(), 1);
        s.set_weight("2026-06-01", 72.4).unwrap();
        s.set_weight("2026-06-01", 72.1).unwrap();
        assert_eq!(
            s.weights("2026-01-01").unwrap(),
            vec![("2026-06-01".to_owned(), 72.1)]
        );
        s.set_plan("2026-06-02", 1, Some("BLT")).unwrap();
        assert_eq!(s.plan("2026-06-02", 1).as_deref(), Some("BLT"));
        s.set_plan("2026-06-02", 1, None).unwrap();
        assert!(s.plan("2026-06-02", 1).is_none());
        let g = Settings::default().grams();
        assert!((g.0 - 125.0).abs() < 1e-9 && (g.2 - 66.666).abs() < 0.01);
    }
}
