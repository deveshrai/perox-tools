//! A year of believable data to try the app with (Settings › Load sample data): pay,
//! rent and bills, weekly groceries, meals, travel, a trip abroad in euros, budgets and
//! recurring rules. The same every time (a fixed seed), ending in the current month.

use chrono::{Datelike, Duration, Months, NaiveDate};

use crate::store::{Rule, Store, Tx};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[(self.next() % items.len() as u64) as usize]
    }
}

pub fn load(store: &Store, today: NaiveDate) -> Result<usize, String> {
    let e = |e: perox_ui::data::Error| e.to_string();
    let mut rng = Rng(42);
    let cat = |n: &str| store.category_named(n).map_err(e);
    let (housing, groceries, dining, transport, utilities, fun, health, shopping, salary) = (
        cat("Housing")?,
        cat("Groceries")?,
        cat("Dining")?,
        cat("Transport")?,
        cat("Utilities")?,
        cat("Fun")?,
        cat("Health")?,
        cat("Shopping")?,
        cat("Salary")?,
    );
    store.set_rate("EUR", 1.08).map_err(e)?;
    store.set_rate("GBP", 1.27).map_err(e)?;
    let mut n = 0;
    let mut add = |date: NaiveDate,
                   income: bool,
                   cents: i64,
                   cur: &str,
                   category: i64,
                   payee: &str,
                   tags: &str,
                   rule: Option<i64>|
     -> Result<(), String> {
        if date > today {
            return Ok(());
        }
        store
            .save_tx(&Tx {
                id: 0,
                date,
                income,
                amount: cents,
                currency: cur.into(),
                base: 0,
                category,
                payee: payee.into(),
                tags: tags.into(),
                note: String::new(),
                receipt: String::new(),
                rule,
            })
            .map_err(e)?;
        n += 1;
        Ok(())
    };
    let first = today.with_day(1).unwrap_or(today);
    let start = first.checked_sub_months(Months::new(11)).unwrap_or(first);
    let next_of = |day: u32| {
        let this = today.with_day(day.min(28)).unwrap_or(today);
        if this > today {
            this
        } else {
            this.checked_add_months(Months::new(1)).unwrap_or(this)
        }
    };
    let rule = |payee: &str,
                income: bool,
                cents: i64,
                category: i64,
                tags: &str,
                next: NaiveDate,
                active: bool| {
        store
            .save_rule(&Rule {
                id: 0,
                income,
                amount: cents,
                currency: "USD".into(),
                category,
                payee: payee.into(),
                tags: tags.into(),
                note: String::new(),
                every: "month".into(),
                next,
                active,
            })
            .map_err(e)
    };
    let rent = rule("Rent", false, 145_000, housing, "home", next_of(1), true)?;
    let pay = rule(
        "Acme Corp",
        true,
        520_000,
        salary,
        "work",
        next_of(28),
        true,
    )?;
    let gym = rule(
        "Peak Fitness",
        false,
        3_900,
        health,
        "gym",
        next_of(5),
        true,
    )?;
    let stream = rule(
        "StreamFlix",
        false,
        1_549,
        fun,
        "subscription",
        next_of(12),
        true,
    )?;
    rule(
        "Car insurance",
        false,
        9_800,
        transport,
        "car",
        next_of(20),
        false,
    )?;
    let mut month = start;
    let mut k = 0;
    while month <= today {
        let d = |day: u32| month.with_day(day.min(28)).unwrap_or(month);
        add(
            d(1),
            false,
            145_000,
            "USD",
            housing,
            "Rent",
            "home",
            Some(rent),
        )?;
        add(
            d(28),
            true,
            520_000 + if k % 6 == 5 { 60_000 } else { 0 },
            "USD",
            salary,
            "Acme Corp",
            "work",
            Some(pay),
        )?;
        add(
            d(5),
            false,
            3_900,
            "USD",
            health,
            "Peak Fitness",
            "gym",
            Some(gym),
        )?;
        add(
            d(12),
            false,
            1_549,
            "USD",
            fun,
            "StreamFlix",
            "subscription",
            Some(stream),
        )?;
        add(
            d(rng.range(14, 18) as u32),
            false,
            rng.range(9_000, 14_500),
            "USD",
            utilities,
            "City Power & Light",
            "bills",
            None,
        )?;
        add(
            d(rng.range(8, 10) as u32),
            false,
            rng.range(5_500, 6_500),
            "USD",
            utilities,
            "FiberNet",
            "bills, internet",
            None,
        )?;
        for w in 0..4 {
            let shop = rng.pick(&[
                "Whole Foods Market",
                "Trader Joe's",
                "Farmers Market",
                "Costco",
            ]);
            add(
                d(3 + w * 7 + rng.range(0, 2) as u32),
                false,
                rng.range(4_500, 13_500),
                "USD",
                groceries,
                shop,
                "weekly",
                None,
            )?;
        }
        for _ in 0..rng.range(5, 9) {
            let place = rng.pick(&[
                "Blue Bottle Coffee",
                "Tartine",
                "Sushi Ran",
                "Pizzeria Delfina",
                "Taqueria Cancun",
                "The Ramen Bar",
            ]);
            let cents = if place.contains("Coffee") {
                rng.range(450, 900)
            } else {
                rng.range(1_800, 7_500)
            };
            add(
                d(rng.range(1, 28) as u32),
                false,
                cents,
                "USD",
                dining,
                place,
                "",
                None,
            )?;
        }
        for _ in 0..rng.range(6, 12) {
            let (who, lo, hi) = [
                ("Lyft", 900, 3_200),
                ("Muni", 250, 250),
                ("Shell", 3_500, 6_500),
            ][rng.range(0, 2) as usize];
            add(
                d(rng.range(1, 28) as u32),
                false,
                rng.range(lo, hi),
                "USD",
                transport,
                who,
                "",
                None,
            )?;
        }
        for _ in 0..rng.range(1, 3) {
            let store_name = rng.pick(&["Uniqlo", "Apple Store", "Target", "REI", "Amazon"]);
            add(
                d(rng.range(1, 28) as u32),
                false,
                rng.range(2_000, 18_000),
                "USD",
                shopping,
                store_name,
                "",
                None,
            )?;
        }
        for _ in 0..rng.range(1, 3) {
            let what = rng.pick(&["Cinema", "Concert tickets", "Bookshop", "Museum"]);
            add(
                d(rng.range(1, 28) as u32),
                false,
                rng.range(1_500, 9_000),
                "USD",
                fun,
                what,
                "",
                None,
            )?;
        }
        if k == 7 {
            // A week in Lisbon, paid in euros.
            for (day, who, cents, c) in [
                (9, "TAP Air Portugal", 68_000, transport),
                (10, "Hotel Avenida", 84_000, housing),
                (11, "Time Out Market", 4_200, dining),
                (12, "Pastéis de Belém", 1_150, dining),
                (13, "Uber Lisboa", 2_300, transport),
            ] {
                add(d(day), false, cents, "EUR", c, who, "travel, lisbon", None)?;
            }
        }
        month = month
            .checked_add_months(Months::new(1))
            .unwrap_or(today + Duration::days(40));
        k += 1;
    }
    for (c, limit) in [
        (groceries, 70_000),
        (dining, 25_000),
        (transport, 30_000),
        (fun, 20_000),
        (shopping, 30_000),
        (utilities, 22_000),
    ] {
        store.set_budget(c, Some(limit)).map_err(e)?;
    }
    Ok(n)
}
