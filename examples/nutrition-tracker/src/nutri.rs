//! Adding nutrition up: totals, the Nutrition Facts label's lines (with % Daily Value),
//! glycemic load, and the calorie ring's arc.

use crate::foods::Per100;

/// Nutrition of an amount of food (not per 100 g).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Totals {
    pub grams: f64,
    pub kcal: f64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub sat: f64,
    pub fiber: f64,
    pub sugar: f64,
    pub sodium: f64,
    /// Glycemic load: GI × digestible carbs / 100.
    pub gl: f64,
    /// Digestible carbs from foods with a GI (to average it).
    pub gi_carbs: f64,
}

impl Totals {
    pub fn of(n: &Per100, grams: f64) -> Totals {
        let k = grams / 100.0;
        let avail = (n.carbs - n.fiber).max(0.0) * k;
        Totals {
            grams,
            kcal: n.kcal * k,
            protein: n.protein * k,
            carbs: n.carbs * k,
            fat: n.fat * k,
            sat: n.sat * k,
            fiber: n.fiber * k,
            sugar: n.sugar * k,
            sodium: n.sodium * k,
            gl: n.gi * avail / 100.0,
            gi_carbs: if n.gi > 0.0 { avail } else { 0.0 },
        }
    }

    pub fn add(mut self, o: &Totals) -> Totals {
        self.grams += o.grams;
        self.kcal += o.kcal;
        self.protein += o.protein;
        self.carbs += o.carbs;
        self.fat += o.fat;
        self.sat += o.sat;
        self.fiber += o.fiber;
        self.sugar += o.sugar;
        self.sodium += o.sodium;
        self.gl += o.gl;
        self.gi_carbs += o.gi_carbs;
        self
    }

    /// The average GI, weighted by digestible carbs.
    pub fn gi(&self) -> Option<f64> {
        (self.gi_carbs > 1.0).then(|| self.gl * 100.0 / self.gi_carbs)
    }
}

/// A meal's glycemic load: 0 low (≤ 10), 1 medium, 2 high (≥ 20).
pub fn meal_level(gl: f64) -> i32 {
    if gl >= 20.0 {
        2
    } else if gl > 10.0 {
        1
    } else {
        0
    }
}

/// A day's: 0 low (< 80), 1 medium, 2 high (≥ 120).
pub fn day_level(gl: f64) -> i32 {
    if gl >= 120.0 {
        2
    } else if gl >= 80.0 {
        1
    } else {
        0
    }
}

/// The label's lines: (name, amount, % daily value, bold, indented).
pub fn label(t: &Totals) -> Vec<(String, String, String, bool, bool)> {
    let dv = |v: f64, daily: f64| format!("{:.0}%", 100.0 * v / daily);
    let g = |v: f64| {
        if v < 1.0 && v > 0.0 {
            "<1g".to_owned()
        } else {
            format!("{v:.0}g")
        }
    };
    vec![
        ("Total Fat".into(), g(t.fat), dv(t.fat, 78.0), true, false),
        (
            "Saturated Fat".into(),
            g(t.sat),
            dv(t.sat, 20.0),
            false,
            true,
        ),
        (
            "Sodium".into(),
            format!("{:.0}mg", t.sodium),
            dv(t.sodium, 2300.0),
            true,
            false,
        ),
        (
            "Total Carbohydrate".into(),
            g(t.carbs),
            dv(t.carbs, 275.0),
            true,
            false,
        ),
        (
            "Dietary Fiber".into(),
            g(t.fiber),
            dv(t.fiber, 28.0),
            false,
            true,
        ),
        (
            "Total Sugars".into(),
            g(t.sugar),
            String::new(),
            false,
            true,
        ),
        (
            "Protein".into(),
            g(t.protein),
            dv(t.protein, 50.0),
            true,
            false,
        ),
    ]
}

/// The ring's arc for `fraction` of a circle, clockwise from the top (100 × 100 box).
pub fn arc(fraction: f64) -> String {
    let f = fraction.clamp(0.0, 0.9999);
    if f <= 0.0 {
        return "M 50 6".into();
    }
    let a = f * std::f64::consts::TAU;
    let (x, y) = (50.0 + 44.0 * a.sin(), 50.0 - 44.0 * a.cos());
    format!("M 50 6 A 44 44 0 {} 1 {x:.2} {y:.2}", i32::from(f > 0.5))
}

/// A line through `values` in a 1000 × 100 box.
pub fn line(values: &[f64]) -> String {
    if values.len() < 2 {
        return String::new();
    }
    let lo = values.iter().copied().fold(f64::MAX, f64::min);
    let hi = values.iter().copied().fold(f64::MIN, f64::max);
    let span = (hi - lo).max(0.5);
    values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            format!(
                "{} {:.0} {:.1}",
                if i == 0 { "M" } else { "L" },
                i as f64 * 1000.0 / (values.len() - 1) as f64,
                90.0 - (v - lo) / span * 80.0
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn thousands(v: f64) -> String {
    let s = format!("{:.0}", v.abs());
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if v < -0.5 { format!("-{out}") } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_up() {
        let bread = Per100 {
            kcal: 250.0,
            carbs: 50.0,
            fiber: 5.0,
            protein: 9.0,
            gi: 70.0,
            ..Per100::default()
        };
        let t = Totals::of(&bread, 60.0);
        assert!((t.kcal - 150.0).abs() < 1e-9);
        assert!((t.gl - 18.9).abs() < 1e-9); // 70 × (30 - 3) / 100
        let egg = Per100 {
            kcal: 143.0,
            protein: 12.6,
            fat: 9.5,
            ..Per100::default()
        };
        let both = t.add(&Totals::of(&egg, 100.0));
        assert!((both.gi().unwrap() - 70.0).abs() < 1e-9);
        assert_eq!(meal_level(both.gl), 1);
        assert_eq!(day_level(130.0), 2);
        assert_eq!(label(&both)[6].1, "18g");
        assert_eq!(arc(0.0), "M 50 6");
        assert!(arc(0.75).contains(" 1 1 "));
        assert_eq!(thousands(12345.4), "12,345");
    }
}
