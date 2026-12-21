//! Meals in plain words: "two scrambled eggs, a slice of sourdough with butter and a flat
//! white". The built-in parser splits the text into items, reads each one's amount and
//! unit, and finds the food (or a whole dish from the recipe book). [`crate::ai`] does the
//! same with a language model when one is set up.

use crate::foods::{self, Food, Recipe};

/// The units the composer offers, in its order.
pub const UNITS: [&str; 9] = [
    "g", "ml", "oz", "cup", "tbsp", "tsp", "slice", "piece", "serving",
];

/// One understood item.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    pub amount: f64,
    /// An index into [`UNITS`].
    pub unit: usize,
    /// The database food it is, if it's one.
    pub food: Option<Food>,
}

/// What a meal's text was understood as.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Understood {
    pub items: Vec<Item>,
    /// The dish it's recognised as, if any.
    pub recipe: Option<String>,
    /// Words that weren't understood.
    pub unknown: Vec<String>,
}

/// Grams in `amount` `unit` of `food` (or of a food without known portions).
pub fn grams(amount: f64, unit: usize, food: Option<&Food>) -> f64 {
    let per = |v: f64, fallback: f64| if v > 0.0 { v } else { fallback };
    let g = match UNITS.get(unit).copied().unwrap_or("g") {
        "g" | "ml" => 1.0,
        "oz" => 28.35,
        "cup" => per(food.map_or(0.0, |f| f.cup), 240.0),
        "tbsp" => 15.0,
        "tsp" => 5.0,
        "slice" => per(food.map_or(0.0, |f| f.slice), 30.0),
        "piece" => per(food.map_or(0.0, |f| f.piece), 100.0),
        _ => per(food.map_or(0.0, |f| f.piece), 100.0),
    };
    amount * g
}

fn number_word(w: &str) -> Option<f64> {
    Some(match w {
        "a" | "an" | "one" | "single" => 1.0,
        "two" | "couple" | "pair" => 2.0,
        "three" => 3.0,
        "four" => 4.0,
        "five" => 5.0,
        "six" => 6.0,
        "seven" => 7.0,
        "eight" => 8.0,
        "nine" => 9.0,
        "ten" => 10.0,
        "dozen" => 12.0,
        "half" => 0.5,
        "quarter" => 0.25,
        "some" | "few" => 2.0,
        _ => return None,
    })
}

fn number(w: &str) -> Option<f64> {
    if let Some((a, b)) = w.split_once('/') {
        return Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok()?.max(1.0));
    }
    w.parse().ok().or_else(|| number_word(w))
}

/// A unit word, with how many of [`UNITS`] it is (`kg` is 1000 g).
fn unit_word(w: &str) -> Option<(usize, f64)> {
    Some(match w.trim_end_matches('.') {
        "g" | "gram" | "grams" | "gr" => (0, 1.0),
        "kg" | "kilo" | "kilos" => (0, 1000.0),
        "ml" | "millilitre" | "milliliter" | "milliliters" | "millilitres" => (1, 1.0),
        "l" | "litre" | "liter" | "litres" | "liters" => (1, 1000.0),
        "oz" | "ounce" | "ounces" => (2, 1.0),
        "lb" | "lbs" | "pound" | "pounds" => (2, 16.0),
        "cup" | "cups" | "mug" | "mugs" | "glass" | "glasses" => (3, 1.0),
        "bowl" | "bowls" => (3, 1.5),
        "tbsp" | "tablespoon" | "tablespoons" => (4, 1.0),
        "tsp" | "teaspoon" | "teaspoons" | "dash" => (5, 1.0),
        "slice" | "slices" | "piece" | "pieces" if w.starts_with("sl") => (6, 1.0),
        "piece" | "pieces" | "whole" => (7, 1.0),
        "serving" | "servings" | "portion" | "portions" | "plate" | "plateful" => (8, 1.0),
        "handful" | "handfuls" => (0, 30.0),
        "can" | "cans" | "tin" => (1, 330.0),
        "pat" | "knob" => (0, 7.0),
        "splash" => (1, 30.0),
        _ => return None,
    })
}

const FILLER: &[&str] = &[
    "of", "with", "some", "and", "a", "an", "the", "had", "ate", "i", "for", "my", "plus", "small",
    "large", "big", "medium", "cooked", "fresh", "little", "bit",
];

/// Splits a meal's text into item phrases: at commas, "and", "with", "+" and new lines.
fn phrases(text: &str) -> Vec<String> {
    let t = format!(
        " {} ",
        text.to_lowercase().replace(['\n', ';', '+', '&'], ",")
    );
    let t = t
        .replace(" and ", ",")
        .replace(" with ", ",")
        .replace(" plus ", ",");
    t.split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect()
}

/// One phrase: `2 slices of sourdough` → amount 2, unit slice, "sourdough".
fn item(phrase: &str, all: &[Food]) -> Option<Item> {
    let words: Vec<String> = phrase
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric() && c != '/' && c != '.')
                .to_owned()
        })
        .filter(|w| !w.is_empty())
        .collect();
    let mut amount = None;
    let mut unit = None;
    let mut rest = Vec::new();
    for w in &words {
        // "200g", "1.5kg"
        let split = w.find(|c: char| c.is_alphabetic()).filter(|i| *i > 0);
        if let Some(i) = split
            && let (Some(n), Some(u)) = (number(&w[..i]), unit_word(&w[i..]))
        {
            amount = Some(n * u.1);
            unit = Some(u.0);
            continue;
        }
        if amount.is_none()
            && unit.is_none()
            && let Some(n) = number(w)
            && rest.is_empty()
        {
            amount = Some(n);
            continue;
        }
        if unit.is_none()
            && rest.is_empty()
            && let Some((u, k)) = unit_word(w)
        {
            unit = Some(u);
            amount = Some(amount.unwrap_or(1.0) * k);
            continue;
        }
        if !FILLER.contains(&w.as_str()) || !rest.is_empty() {
            rest.push(w.clone());
        }
    }
    let name = rest.join(" ");
    let food = foods::find(all, &name).cloned()?;
    let (amount, unit) = match (amount, unit) {
        (a, Some(u)) => (a.unwrap_or(1.0), u),
        // A count of something that comes in pieces or slices.
        (Some(a), None) if food.piece > 0.0 => (a, 7),
        (Some(a), None) if food.slice > 0.0 => (a, 6),
        (Some(a), None) if food.cup > 0.0 && a < 5.0 => (a, 3),
        (Some(a), None) => (a * 100.0, 0),
        // No amount: a usual portion.
        (None, None) if food.piece > 0.0 => (1.0, 7),
        (None, None) if food.slice > 0.0 => (1.0, 6),
        (None, None) if food.cup > 0.0 => (1.0, 3),
        (None, None) => (100.0, 0),
    };
    Some(Item {
        name: food.name.clone(),
        amount,
        unit,
        food: Some(food),
    })
}

/// Understands a meal's text with the built-in database.
pub fn understand(text: &str, all: &[Food], recipes: &[Recipe]) -> Understood {
    let mut out = Understood::default();
    if let Some(r) = foods::find_recipe(recipes, text) {
        out.recipe = Some(r.name.clone());
        for (name, g) in &r.items {
            let food = all.iter().find(|f| &f.name == name).cloned();
            out.items.push(Item {
                name: name.clone(),
                amount: *g,
                unit: 0,
                food,
            });
        }
        // What's said besides the dish ("… and a cola").
        let lower = text.to_lowercase();
        // Longest names first, so "chicken caesar salad" goes whole, not "caesar salad".
        let mut names: Vec<String> = r
            .aliases
            .iter()
            .cloned()
            .chain(std::iter::once(r.name.to_lowercase()))
            .collect();
        names.sort_by_key(|n| std::cmp::Reverse(n.len()));
        let rest: String = names.iter().fold(lower, |t, a| t.replace(a.as_str(), ","));
        for p in phrases(&rest) {
            if let Some(i) = item(&p, all) {
                out.items.push(i);
            }
        }
        return out;
    }
    for p in phrases(text) {
        match item(&p, all) {
            Some(i) => out.items.push(i),
            None if p.split_whitespace().any(|w| !FILLER.contains(&w)) => out.unknown.push(p),
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_everyday_descriptions() {
        let foods = crate::foods::all();
        let recipes = crate::foods::recipes();
        let u = understand(
            "Two scrambled eggs, a slice of sourdough toast with butter and a flat white",
            &foods,
            &recipes,
        );
        let names: Vec<&str> = u.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(
            names,
            ["Egg", "Sourdough bread", "Butter", "Latte"],
            "{u:?}"
        );
        assert_eq!((u.items[0].amount, UNITS[u.items[0].unit]), (2.0, "piece"));
        assert_eq!(UNITS[u.items[1].unit], "slice");
        let u = understand(
            "200g chicken breast, 1 cup brown rice, 1/2 avocado",
            &foods,
            &recipes,
        );
        assert_eq!(u.items[0].amount, 200.0);
        assert_eq!(UNITS[u.items[1].unit], "cup");
        assert_eq!(u.items[2].amount, 0.5);
        assert!(
            (grams(u.items[2].amount, u.items[2].unit, u.items[2].food.as_ref()) - 75.0).abs()
                < 0.1
        );
        let u = understand("chicken caesar salad and a coke", &foods, &recipes);
        assert_eq!(u.recipe.as_deref(), Some("Chicken caesar salad"));
        assert!(u.items.iter().any(|i| i.name == "Cola"));
        assert_eq!(
            u.items
                .iter()
                .filter(|i| i.name == "Chicken breast")
                .count(),
            1,
            "{u:?}"
        );
        let u = understand("1.5kg of zorblax", &foods, &recipes);
        assert!(u.items.is_empty());
        assert_eq!(u.unknown.len(), 1);
    }
}
