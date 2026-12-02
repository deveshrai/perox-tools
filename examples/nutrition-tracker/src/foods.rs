//! The built-in food database and recipe book. Values are per 100 g, rounded from
//! USDA FoodData Central; glycemic index (GI) values are typical published ones
//! (glucose = 100), 0 for foods with almost no carbohydrate. Portion weights are typical.

/// Nutrition per 100 g.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Per100 {
    pub kcal: f64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub sat: f64,
    pub fiber: f64,
    pub sugar: f64,
    pub sodium: f64,
    pub gi: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Food {
    pub name: String,
    /// Other names it's known by, lower case.
    pub aliases: Vec<String>,
    pub n: Per100,
    /// Grams in one piece, slice and cup (0: not a usual measure for it).
    pub piece: f64,
    pub slice: f64,
    pub cup: f64,
}

// name | aliases | kcal protein carbs fat sat fiber sugar sodium(mg) GI | piece slice cup
const FOODS: &str = "\
Egg|eggs,boiled egg,fried egg,scrambled egg,scrambled eggs,omelette|143 12.6 0.7 9.5 3.1 0 0.4 142 0|50 0 0
Egg white|egg whites|52 10.9 0.7 0.2 0 0 0.7 166 0|33 0 243
Bread, white|white bread,toast,bread|265 9 49 3.2 0.7 2.7 5 491 75|0 30 0
Bread, whole wheat|wholemeal bread,whole wheat bread,brown bread,wholegrain bread|247 13 41 3.4 0.7 7 6 400 69|0 32 0
Sourdough bread|sourdough,sourdough toast|272 11 51 2.4 0.5 2.2 2 520 54|0 50 0
Bagel|bagels|257 10 50 1.5 0.4 2.3 5 450 72|100 0 0
Croissant|croissants|406 8 46 21 12 2.6 11 470 67|60 0 0
Tortilla, flour|wrap,flour tortilla,tortilla|306 8 50 8 3 3.5 2 600 30|45 0 0
Pita bread|pita|275 9 56 1.2 0.2 2.2 1.3 536 57|60 0 0
Oats|oatmeal,porridge oats,rolled oats,porridge|389 17 66 7 1.2 11 1 2 55|0 0 80
Granola|muesli|471 10 64 20 3.3 7 25 26 55|0 0 120
Cornflakes|corn flakes,cereal|357 7.5 84 0.4 0.1 3.3 9.5 729 81|0 0 28
Rice, white (cooked)|rice,white rice,steamed rice,boiled rice|130 2.7 28 0.3 0.1 0.4 0 1 73|0 0 158
Rice, brown (cooked)|brown rice|123 2.7 26 1 0.2 1.6 0.2 4 68|0 0 195
Basmati rice (cooked)|basmati|121 3.5 25 0.4 0.1 0.4 0 1 58|0 0 158
Pasta (cooked)|spaghetti,penne,pasta,noodles,linguine,fusilli|158 5.8 31 0.9 0.2 1.8 0.6 1 49|0 0 140
Quinoa (cooked)|quinoa|120 4.4 21 1.9 0.2 2.8 0.9 7 53|0 0 185
Couscous (cooked)|couscous|112 3.8 23 0.2 0 1.4 0.1 5 65|0 0 157
Potato (boiled)|potato,potatoes,boiled potatoes|87 1.9 20 0.1 0 1.8 0.9 4 78|170 0 156
Mashed potato|mashed potatoes,mash|113 2 17 4.2 2.6 1.5 1.4 330 87|0 0 210
French fries|fries,chips,french fry|312 3.4 41 15 2.3 3.8 0.3 210 63|0 0 117
Sweet potato|sweet potatoes,yam|86 1.6 20 0.1 0 3 4.2 55 63|130 0 200
Chicken breast|chicken,grilled chicken,chicken breasts,roast chicken|165 31 0 3.6 1 0 0 74 0|170 0 140
Chicken thigh|chicken thighs|209 26 0 11 3 0 0 95 0|110 0 0
Turkey breast|turkey|135 30 0 1 0.3 0 0 55 0|0 28 140
Beef steak|steak,sirloin,beef,ribeye|271 25 0 19 7.6 0 0 55 0|225 0 0
Ground beef|minced beef,mince,beef mince,ground meat|254 17 0 20 7.6 0 0 66 0|0 0 0
Pork chop|pork|231 26 0 14 5 0 0 62 0|150 0 0
Bacon|bacon rashers,rasher|541 37 1.4 42 14 0 0 1717 0|8 0 0
Ham|sliced ham|145 21 1.5 6 2 0 1.2 1200 0|0 28 0
Sausage|sausages,bratwurst|301 12 2 27 9 0 0 750 28|75 0 0
Salmon|salmon fillet,smoked salmon|208 20 0 13 3.1 0 0 59 0|150 0 0
Tuna|tuna steak,canned tuna,tinned tuna|132 28 0 1.3 0.3 0 0 50 0|0 0 154
Cod|white fish,fish,cod fillet|82 18 0 0.7 0.1 0 0 54 0|150 0 0
Shrimp|prawns,shrimps,prawn|99 24 0.2 0.3 0.1 0 0 111 0|6 0 145
Tofu|bean curd|76 8 1.9 4.8 0.7 0.3 0.6 7 15|0 0 250
Lentils (cooked)|lentils,dal,dhal|116 9 20 0.4 0.1 8 1.8 2 32|0 0 198
Chickpeas (cooked)|chickpeas,garbanzo|164 8.9 27 2.6 0.3 7.6 4.8 7 28|0 0 164
Black beans (cooked)|black beans,beans,kidney beans|132 8.9 24 0.5 0.1 8.7 0.3 1 30|0 0 172
Hummus|houmous|166 7.9 14 9.6 1.4 6 0.3 379 6|0 0 246
Milk|whole milk,cow's milk|61 3.2 4.8 3.3 1.9 0 5 43 39|0 0 244
Milk, skim|skim milk,skimmed milk,semi-skimmed milk|35 3.4 5 0.1 0.1 0 5 42 32|0 0 245
Oat milk|oat drink|46 1 6.6 1.5 0.2 0.8 3.5 42 69|0 0 240
Greek yogurt|yogurt,yoghurt,greek yoghurt,plain yogurt|97 9 3.9 5 3.1 0 4 35 11|0 0 245
Cheddar cheese|cheese,cheddar|403 25 1.3 33 21 0 0.5 621 0|0 28 113
Mozzarella|mozzarella cheese|280 28 3.1 17 10 0 1 627 0|0 28 112
Parmesan|parmesan cheese,parmigiano|431 38 4.1 29 17 0 0.9 1529 0|0 0 100
Feta|feta cheese|265 14 4.1 21 15 0 4.1 1116 0|0 0 150
Butter|salted butter|717 0.9 0.1 81 51 0 0.1 643 0|5 0 227
Olive oil|oil,extra virgin olive oil|884 0 0 100 14 0 0 2 0|0 0 216
Mayonnaise|mayo|680 1 0.6 75 12 0 0.6 635 0|0 0 220
Peanut butter|nut butter|588 25 20 50 10 6 9 459 14|0 0 258
Almonds|almond,nuts|579 21 22 50 3.8 12.5 4.4 1 0|1.2 0 143
Walnuts|walnut|654 15 14 65 6.1 6.7 2.6 2 0|4 0 117
Avocado|avocados,guacamole|160 2 8.5 15 2.1 6.7 0.7 7 15|150 0 150
Apple|apples|52 0.3 14 0.2 0 2.4 10 1 36|180 0 125
Banana|bananas|89 1.1 23 0.3 0.1 2.6 12 1 51|118 0 150
Orange|oranges|47 0.9 12 0.1 0 2.4 9 0 43|130 0 180
Strawberries|strawberry|32 0.7 7.7 0.3 0 2 4.9 1 40|12 0 152
Blueberries|blueberry,berries|57 0.7 14 0.3 0 2.4 10 1 53|0 0 148
Grapes|grape|69 0.7 18 0.2 0.1 0.9 16 2 46|5 0 151
Mango|mangoes|60 0.8 15 0.4 0.1 1.6 14 1 51|200 0 165
Pineapple|pineapple chunks|50 0.5 13 0.1 0 1.4 10 1 59|0 0 165
Watermelon|melon|30 0.6 7.6 0.2 0 0.4 6.2 1 76|0 0 152
Raisins|sultanas|299 3.1 79 0.5 0.1 3.7 59 11 64|0 0 145
Dates|date,medjool dates|277 1.8 75 0.2 0 6.7 66 1 42|24 0 147
Broccoli|broccoli florets|34 2.8 6.6 0.4 0 2.6 1.7 33 15|0 0 91
Spinach|baby spinach|23 2.9 3.6 0.4 0.1 2.2 0.4 79 15|0 0 30
Lettuce|salad leaves,romaine,romaine lettuce,salad|15 1.4 2.9 0.2 0 1.3 0.8 28 15|0 0 47
Tomato|tomatoes,cherry tomatoes|18 0.9 3.9 0.2 0 1.2 2.6 5 15|120 0 180
Cucumber|cucumbers|15 0.7 3.6 0.1 0 0.5 1.7 2 15|300 0 104
Carrot|carrots|41 0.9 10 0.2 0 2.8 4.7 69 39|60 0 128
Onion|onions,red onion|40 1.1 9.3 0.1 0 1.7 4.2 4 15|110 0 160
Bell pepper|pepper,peppers,red pepper|31 1 6 0.3 0 2.1 4.2 4 15|120 0 149
Mushrooms|mushroom|22 3.1 3.3 0.3 0 1 2 5 15|18 0 70
Peas|green peas|81 5.4 14 0.4 0.1 5.7 5.7 5 51|0 0 145
Corn|sweetcorn,sweet corn|86 3.3 19 1.4 0.3 2 6.3 15 52|0 0 145
Green beans|beans green,string beans|31 1.8 7 0.2 0 2.7 3.3 6 15|0 0 125
Cauliflower|cauliflower rice|25 1.9 5 0.3 0.1 2 1.9 30 15|0 0 107
Zucchini|courgette|17 1.2 3.1 0.3 0.1 1 2.5 8 15|200 0 124
Coffee, black|coffee,black coffee,espresso,americano|2 0.1 0 0 0 0 0 2 0|0 0 240
Latte|flat white,cappuccino,cafe latte,coffee with milk|56 3.2 4.6 2.9 1.7 0 4.6 44 30|0 0 240
Tea|black tea,green tea|1 0 0.3 0 0 0 0 3 0|0 0 240
Orange juice|juice,oj|45 0.7 10 0.2 0 0.2 8.4 1 50|0 0 248
Cola|coke,soda,soft drink|42 0 10.6 0 0 0 10.6 4 63|0 0 370
Beer|lager,ale|43 0.5 3.6 0 0 0 0 4 66|0 0 355
Red wine|wine,white wine|85 0.1 2.6 0 0 0 0.6 4 0|0 0 147
Sugar|white sugar|387 0 100 0 0 0 100 1 65|0 0 200
Honey|maple syrup,syrup|304 0.3 82 0 0 0.2 82 4 61|0 0 340
Dark chocolate|chocolate|546 4.9 61 31 19 7 48 24 23|0 0 0
Milk chocolate|chocolate bar|535 7.7 59 30 18 3.4 52 79 43|0 0 0
Ice cream|gelato|207 3.5 24 11 6.8 0.7 21 80 51|0 0 132
Cookie|cookies,biscuit,biscuits|488 5 64 24 12 2 35 350 55|15 0 0
Cake|chocolate cake,sponge cake|371 5 53 15 5.5 1.5 36 330 38|80 0 0
Muffin|muffins,blueberry muffin|377 4.4 54 16 3 1.5 29 350 59|115 0 0
Pancakes|pancake|227 6.4 28 10 2.2 1 6 440 66|75 0 0
Pizza|pizza slice,margherita,pepperoni pizza|266 11 33 10 4.5 2.3 3.6 598 60|0 107 0
Burger bun|bun,brioche bun|279 9 50 4.3 1 2.1 5 480 61|50 0 0
Hamburger patty|burger patty,beef patty,burger|254 17 0 20 7.6 0 0 75 0|113 0 0
Ketchup|tomato sauce|101 1 27 0.1 0 0.3 22 907 55|0 0 240
Soy sauce|soy|53 8 4.9 0.6 0.1 0.8 0.4 5493 0|0 0 255
Tomato pasta sauce|marinara,pasta sauce,tomato sauce for pasta|50 1.5 8 1.5 0.2 1.9 5 440 15|0 0 250
Pesto|basil pesto|418 5 6 41 6.5 2 0.6 650 15|0 0 250
Caesar dressing|dressing,salad dressing|542 2.2 3.3 58 9 0 2.8 1080 0|0 0 0
Croutons|crouton|407 12 74 6.6 1.5 5 4 698 70|0 0 30
Popcorn|popcorn,air-popped popcorn|387 13 78 4.5 0.6 15 0.9 8 65|0 0 8
Crisps|potato chips,chips bag|536 7 53 34 3.1 4.4 0.3 525 56|0 0 0
Protein bar|energy bar|350 30 40 9 3.5 5 18 300 35|60 0 0
Whey protein|protein powder,protein shake|380 78 8 4 2 0 4 200 0|0 0 0
Sushi|sushi roll,maki,nigiri|143 5.8 28 0.6 0.1 0.3 4 428 52|30 0 0
Ramen|ramen noodles,instant noodles|436 10 63 16 7 2.4 1.7 1855 47|0 0 0
Burrito|burritos|206 8 26 7.5 3 2.5 1.2 497 39|300 0 0
Falafel|falafels|333 13 32 18 2.4 4.9 0 294 32|17 0 0
Curry sauce|curry|90 2 9 5 2 2 4 500 30|0 0 250
Coconut milk|coconut cream|230 2.3 5.5 24 21 2.2 3.3 15 40|0 0 240
Naan|naan bread|310 9 50 8 1.7 2 5 465 71|90 0 0
Granola bar|cereal bar|471 10 64 20 3.3 5 29 280 61|30 0 0
Smoothie|fruit smoothie|60 0.7 14 0.2 0 1.2 11 4 40|0 0 240
";

// name | aliases | servings | food:grams; …
const RECIPES: &str = "\
Chicken caesar salad|caesar salad,caesar|1|Chicken breast:120;Lettuce:120;Parmesan:20;Croutons:25;Caesar dressing:30
Spaghetti bolognese|bolognese,spag bol,spaghetti bolognaise|1|Pasta (cooked):200;Ground beef:110;Tomato pasta sauce:150;Onion:40;Parmesan:10;Olive oil:5
Pasta pesto|pesto pasta|1|Pasta (cooked):200;Pesto:40;Parmesan:10
Margherita pizza|pizza margherita|1|Pizza:320
Cheeseburger|hamburger,cheese burger|1|Burger bun:60;Hamburger patty:113;Cheddar cheese:20;Lettuce:10;Tomato:20;Ketchup:15
Cheeseburger and fries|burger and fries,burger and chips|1|Burger bun:60;Hamburger patty:113;Cheddar cheese:20;Lettuce:10;Tomato:20;Ketchup:15;French fries:117
Chicken curry with rice|chicken curry,curry and rice,chicken tikka masala,tikka masala|1|Chicken breast:150;Curry sauce:180;Basmati rice (cooked):200
Dal with rice|dal chawal,dhal and rice,lentil curry|1|Lentils (cooked):220;Basmati rice (cooked):180;Onion:30;Olive oil:8
Salmon with rice and broccoli|salmon and rice|1|Salmon:150;Rice, white (cooked):180;Broccoli:100
Steak and potatoes|steak and chips,steak frites|1|Beef steak:225;Potato (boiled):200;Butter:10;Green beans:80
Greek yogurt bowl|yogurt bowl,yoghurt bowl,parfait|1|Greek yogurt:200;Granola:40;Blueberries:60;Honey:10
Overnight oats|porridge with berries,oatmeal with fruit|1|Oats:50;Milk:180;Banana:60;Blueberries:40;Honey:8
Avocado toast|avo toast|1|Sourdough bread:60;Avocado:70;Egg:50;Olive oil:3
Full English breakfast|full breakfast,fry up,english breakfast|1|Egg:100;Bacon:32;Sausage:75;Black beans (cooked):130;Mushrooms:60;Tomato:80;Bread, white:30;Butter:7
Pancake stack|pancakes with syrup|1|Pancakes:225;Honey:30;Butter:10;Strawberries:60
Tuna sandwich|tuna mayo sandwich|1|Bread, whole wheat:64;Tuna:80;Mayonnaise:15;Lettuce:15
Ham and cheese sandwich|ham sandwich,cheese sandwich|1|Bread, white:60;Ham:56;Cheddar cheese:28;Butter:7
BLT|blt sandwich|1|Bread, white:60;Bacon:24;Lettuce:20;Tomato:40;Mayonnaise:15
Chicken burrito|burrito bowl|1|Tortilla, flour:70;Chicken breast:100;Rice, white (cooked):120;Black beans (cooked):80;Cheddar cheese:20;Tomato:40
Falafel wrap|falafel pita|1|Pita bread:60;Falafel:85;Hummus:40;Lettuce:20;Tomato:40
Sushi platter|sushi plate|1|Sushi:300;Soy sauce:15
Ramen bowl|ramen|1|Ramen:100;Egg:50;Pork chop:60;Spinach:30
Stir fry with tofu|tofu stir fry,veggie stir fry|1|Tofu:150;Broccoli:80;Bell pepper:60;Rice, brown (cooked):180;Soy sauce:15;Olive oil:10
Thai green curry|green curry,red curry|1|Chicken breast:120;Coconut milk:120;Bell pepper:50;Rice, white (cooked):180
Buddha bowl|grain bowl,poke bowl|1|Quinoa (cooked):150;Chickpeas (cooked):80;Avocado:50;Spinach:30;Sweet potato:100;Hummus:30
Fruit salad|fruit bowl|1|Strawberries:80;Grapes:80;Mango:80;Pineapple:80
Smoothie bowl|acai bowl|1|Smoothie:250;Banana:60;Granola:30
Protein shake|post workout shake|1|Whey protein:30;Milk:300;Banana:118
Omelette with toast|omelet,cheese omelette|1|Egg:150;Cheddar cheese:28;Butter:7;Bread, whole wheat:32
Roast chicken dinner|sunday roast,roast dinner|1|Chicken breast:170;Potato (boiled):200;Carrot:80;Peas:80;Butter:10
";

fn nums(s: &str) -> Vec<f64> {
    s.split_whitespace()
        .map(|v| v.parse().unwrap_or(0.0))
        .collect()
}

pub fn all() -> Vec<Food> {
    FOODS
        .lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('|').collect();
            if p.len() != 4 {
                return None;
            }
            let v = nums(p[2]);
            let w = nums(p[3]);
            let g = |i: usize| v.get(i).copied().unwrap_or(0.0);
            Some(Food {
                name: p[0].to_owned(),
                aliases: p[1]
                    .split(',')
                    .map(|a| a.trim().to_lowercase())
                    .filter(|a| !a.is_empty())
                    .collect(),
                n: Per100 {
                    kcal: g(0),
                    protein: g(1),
                    carbs: g(2),
                    fat: g(3),
                    sat: g(4),
                    fiber: g(5),
                    sugar: g(6),
                    sodium: g(7),
                    gi: g(8),
                },
                piece: w.first().copied().unwrap_or(0.0),
                slice: w.get(1).copied().unwrap_or(0.0),
                cup: w.get(2).copied().unwrap_or(0.0),
            })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Recipe {
    pub name: String,
    pub aliases: Vec<String>,
    /// (food name, grams) for one serving.
    pub items: Vec<(String, f64)>,
}

pub fn recipes() -> Vec<Recipe> {
    RECIPES
        .lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('|').collect();
            if p.len() != 4 {
                return None;
            }
            Some(Recipe {
                name: p[0].to_owned(),
                aliases: p[1].split(',').map(|a| a.trim().to_lowercase()).collect(),
                items: p[3]
                    .split(';')
                    .filter_map(|i| {
                        let (n, g) = i.split_once(':')?;
                        Some((n.trim().to_owned(), g.trim().parse().ok()?))
                    })
                    .collect(),
            })
        })
        .collect()
}

/// The food whose name or an alias best matches `text` (lower case): exact first, then
/// the longest name contained in it, then a name that starts with it.
pub fn find<'a>(foods: &'a [Food], text: &str) -> Option<&'a Food> {
    let t = text.trim().to_lowercase();
    if t.is_empty() {
        return None;
    }
    let names =
        |f: &'a Food| std::iter::once(f.name.to_lowercase()).chain(f.aliases.iter().cloned());
    if let Some(f) = foods.iter().find(|f| names(f).any(|n| n == t)) {
        return Some(f);
    }
    let words = |s: &str| format!(" {} ", s.replace(|c: char| !c.is_alphanumeric(), " "));
    let tw = words(&t);
    foods
        .iter()
        .flat_map(|f| names(f).map(move |n| (n, f)))
        .filter(|(n, _)| n.len() >= 3 && tw.contains(&words(n)))
        .max_by_key(|(n, _)| n.len())
        .map(|(_, f)| f)
        .or_else(|| {
            foods
                .iter()
                .find(|f| names(f).any(|n| n.starts_with(&t) && t.len() >= 3))
        })
}

pub fn find_recipe<'a>(recipes: &'a [Recipe], text: &str) -> Option<&'a Recipe> {
    let t = format!(
        " {} ",
        text.to_lowercase()
            .replace(|c: char| !c.is_alphanumeric(), " ")
    );
    recipes
        .iter()
        .flat_map(|r| {
            std::iter::once(r.name.to_lowercase())
                .chain(r.aliases.iter().cloned())
                .map(move |n| (n, r))
        })
        .filter(|(n, _)| {
            t.contains(&format!(
                " {} ",
                n.replace(|c: char| !c.is_alphanumeric(), " ")
            ))
        })
        .max_by_key(|(n, _)| n.len())
        .map(|(_, r)| r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_read_and_match() {
        let foods = all();
        assert!(foods.len() >= 110, "{}", foods.len());
        assert!(foods.iter().all(|f| f.n.kcal >= 0.0 && f.n.gi <= 110.0));
        let rs = recipes();
        assert!(rs.len() >= 30);
        // Every recipe's ingredient is in the database.
        for r in &rs {
            for (n, _) in &r.items {
                assert!(foods.iter().any(|f| &f.name == n), "{}: {n}", r.name);
            }
        }
        assert_eq!(find(&foods, "scrambled eggs").unwrap().name, "Egg");
        assert_eq!(
            find(&foods, "a slice of sourdough toast").unwrap().name,
            "Sourdough bread"
        );
        assert_eq!(
            find(&foods, "Brown Rice").unwrap().name,
            "Rice, brown (cooked)"
        );
        assert!(find(&foods, "unicorn steak").map(|f| f.name.as_str()) == Some("Beef steak"));
        assert!(find(&foods, "xyzzy").is_none());
        assert_eq!(
            find_recipe(&rs, "I had a chicken caesar salad")
                .unwrap()
                .name,
            "Chicken caesar salad"
        );
        assert_eq!(
            find_recipe(&rs, "spag bol for dinner").unwrap().name,
            "Spaghetti bolognese"
        );
    }
}
