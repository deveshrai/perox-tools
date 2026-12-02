//! Nutrition: log meals in plain words and see calories, macros and glycemic load for the
//! day, with a Nutrition Facts label, history, a weekly meal plan, a food database with
//! barcode lookup, and weight. Meals are understood by a local language model when one is
//! set up (Ollama, llama.cpp), else by the built-in parser and food database.
//!
//! A PeroxIDE showcase sample. The window (`ui/main_window.slint`) and its parts
//! (`ui/parts/`) were made in PeroxIDE's form designer; each `callback` the window
//! declares is a method of `MainWindowHandlers` below. `BUILDING.md` tells how.

mod ai;
mod foods;
mod nutri;
mod parse;
mod store;

perox_ui::include_ui!();

use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use chrono::{Datelike, Local, NaiveDate};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use foods::{Per100, Recipe};
use nutri::{Totals, thousands};
use parse::{Item, UNITS, Understood};
use store::{SLOTS, Settings, Store};

/// What background work hands back (see `background_done`).
enum Done {
    Understood(Result<Understood, String>, String),
    Barcode(Result<(foods::Food, f64, String), String>),
    AiTest(Result<String, String>),
}

struct App {
    store: Store,
    settings: Settings,
    settings_path: std::path::PathBuf,
    foods: Vec<foods::Food>,
    recipes: Vec<Recipe>,
    day: NaiveDate,
    /// The meal being composed.
    composer: Vec<Item>,
    /// Food database rows on show (indices into `foods`).
    hits: Vec<usize>,
    barcode: Option<(foods::Food, f64)>,
    /// The plan slot being chosen for: (day of the week, slot).
    pick: Option<(usize, i64)>,
    tx: Sender<Done>,
    rx: Receiver<Done>,
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn g(v: f64) -> String {
    format!("{v:.0} g")
}

/// Runs `f` on a thread and pokes the window's `background_done` when it's done.
fn background(ui: &MainWindow, tx: Sender<Done>, f: impl FnOnce() -> Done + Send + 'static) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let _ = tx.send(f());
        let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_background_done());
    });
}

fn amount_text(it: &Item) -> String {
    let a = if it.amount.fract() == 0.0 {
        format!("{:.0}", it.amount)
    } else {
        format!("{:.2}", it.amount).trim_end_matches('0').to_owned()
    };
    format!("{a} {}", UNITS[it.unit.min(UNITS.len() - 1)])
}

fn totals_of(it: &Item) -> Totals {
    match &it.food {
        Some(f) => Totals::of(&f.n, parse::grams(it.amount, it.unit, Some(f))),
        None => Totals::default(),
    }
}

fn macros(t: &Totals) -> String {
    format!("P {:.0} · C {:.0} · F {:.0}", t.protein, t.carbs, t.fat)
}

impl App {
    fn toast(&self, ui: &MainWindow, msg: impl Into<String>) {
        ui.set_toast(msg.into().into());
        let weak = ui.as_weak();
        slint::Timer::single_shot(Duration::from_secs(4), move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_toast("".into());
            }
        });
    }

    fn day_key(&self) -> String {
        self.day.to_string()
    }

    fn render_today(&self, ui: &MainWindow) {
        ui.set_is_today(self.day == today());
        ui.set_date_label(self.day.format("%A, %B %-d").to_string().into());
        let entries = self.store.day(&self.day_key()).unwrap_or_default();
        let t = store::total(&entries);
        let goal = self.settings.kcal.max(1.0);
        let left = goal - t.kcal;
        ui.set_ring_arc(nutri::arc(t.kcal / goal).into());
        ui.set_ring_tint(if left < 0.0 {
            slint::Color::from_rgb_u8(0xf9, 0x73, 0x16)
        } else {
            slint::Color::from_rgb_u8(0x16, 0xa3, 0x4a)
        });
        ui.set_ring_value(thousands(left.abs()).into());
        ui.set_ring_caption(if left < 0.0 { "kcal over" } else { "kcal left" }.into());
        ui.set_eaten(thousands(t.kcal).into());
        ui.set_goal_text(thousands(goal).into());
        let (pg, cg, fg) = self.settings.grams();
        ui.set_protein(g(t.protein).into());
        ui.set_protein_goal(format!("of {}", g(pg)).into());
        ui.set_protein_frac((t.protein / pg) as f32);
        ui.set_carbs(g(t.carbs).into());
        ui.set_carbs_goal(format!("of {}", g(cg)).into());
        ui.set_carbs_frac((t.carbs / cg) as f32);
        ui.set_fat(g(t.fat).into());
        ui.set_fat_goal(format!("of {}", g(fg)).into());
        ui.set_fat_frac((t.fat / fg) as f32);
        ui.set_fiber(g(t.fiber).into());
        ui.set_fiber_goal("of 30 g".into());
        ui.set_fiber_frac((t.fiber / 30.0) as f32);
        ui.set_gl_total(format!("{:.0}", t.gl).into());
        ui.set_gl_level(nutri::day_level(t.gl));
        ui.set_gl_note(
            match t.gi() {
                Some(gi) => format!(
                    "Average GI {gi:.0} across {:.0} g of digestible carbs",
                    t.gi_carbs
                ),
                None => "Nothing with carbohydrate yet".into(),
            }
            .into(),
        );
        let meals: Vec<Meal> = (0..4)
            .map(|slot| {
                let items: Vec<&store::Entry> = entries.iter().filter(|e| e.slot == slot).collect();
                let mt = items.iter().fold(Totals::default(), |a, e| a.add(&e.t));
                Meal {
                    slot: slot as i32,
                    name: SLOTS[slot as usize].into(),
                    kcal: format!("{} kcal", thousands(mt.kcal)).into(),
                    gl: format!("GL {:.0}", mt.gl).into(),
                    items: model(
                        items
                            .iter()
                            .map(|e| Entry {
                                id: e.id as i32,
                                name: e.name.clone().into(),
                                amount: format!("{} · {:.0} g", e.amount, e.t.grams).into(),
                                kcal: thousands(e.t.kcal).into(),
                                macros: macros(&e.t).into(),
                                gl: format!("GL {:.0}", e.t.gl).into(),
                                gl_level: nutri::meal_level(e.t.gl),
                            })
                            .collect(),
                    ),
                }
            })
            .collect();
        ui.set_meals(model(meals));
        // Weight: the latest, the month's change and the last 60 days.
        let since = (self.day - chrono::Duration::days(60)).to_string();
        let ws = self.store.weights(&since).unwrap_or_default();
        match ws.last() {
            Some((_, kg)) => {
                ui.set_weight(format!("{kg:.1} kg").into());
                let month_ago = (self.day - chrono::Duration::days(30)).to_string();
                let first = ws
                    .iter()
                    .find(|(d, _)| *d >= month_ago)
                    .map_or(*kg, |w| w.1);
                let to_goal = kg - self.settings.weight_goal;
                ui.set_weight_note(
                    format!(
                        "{:+.1} kg in 30 days · {:.1} kg to go",
                        kg - first,
                        to_goal.max(0.0)
                    )
                    .into(),
                );
            }
            None => {
                ui.set_weight("—".into());
                ui.set_weight_note("not logged yet".into());
            }
        }
        ui.set_weight_line(nutri::line(&ws.iter().map(|w| w.1).collect::<Vec<_>>()).into());
    }

    fn render_composer(&self, ui: &MainWindow) {
        let rows: Vec<Ingredient> = self
            .composer
            .iter()
            .map(|it| {
                let t = totals_of(it);
                Ingredient {
                    name: it.name.clone().into(),
                    amount: amount_text(it).split(' ').next().unwrap_or("").into(),
                    unit: it.unit as i32,
                    kcal: thousands(t.kcal).into(),
                    macros: if it.food.is_some() {
                        macros(&t).into()
                    } else {
                        "not in the database: check the name".into()
                    },
                    gi: it
                        .food
                        .as_ref()
                        .filter(|f| f.n.gi > 0.0)
                        .map_or(String::new(), |f| format!("GI {:.0}", f.n.gi))
                        .into(),
                    known: it.food.is_some(),
                }
            })
            .collect();
        ui.set_ingredients(model(rows));
        let t = self
            .composer
            .iter()
            .fold(Totals::default(), |a, it| a.add(&totals_of(it)));
        ui.set_serving(format!("1 meal ({:.0} g)", t.grams).into());
        ui.set_label_calories(thousands(t.kcal).into());
        ui.set_label_lines(model(
            nutri::label(&t)
                .into_iter()
                .map(|(name, amount, dv, bold, indent)| LabelLine {
                    name: name.into(),
                    amount: amount.into(),
                    dv: dv.into(),
                    bold,
                    indent,
                })
                .collect(),
        ));
        ui.set_meal_gl(format!("GL {:.0}", t.gl).into());
        ui.set_meal_gl_level(nutri::meal_level(t.gl));
        ui.set_meal_gi(
            match t.gi() {
                Some(gi) => format!(
                    "Average GI {gi:.0}. {}",
                    match nutri::meal_level(t.gl) {
                        2 => "A high load: pairing it with protein, fat or fibre softens the rise.",
                        1 => "A medium load.",
                        _ => "A low load: a gentle effect on blood sugar.",
                    }
                ),
                None => "No digestible carbs: almost no effect on blood sugar.".into(),
            }
            .into(),
        );
    }

    fn render_history(&self, ui: &MainWindow) {
        let days = if ui.get_hist_range() == 1 { 30 } else { 7 };
        let from = self.day - chrono::Duration::days(days - 1);
        let rows = self
            .store
            .calories(&from.to_string(), &self.day.to_string())
            .unwrap_or_default();
        let goal = self.settings.kcal.max(1.0);
        let bars: Vec<Bar> = (0..days)
            .map(|k| {
                let d = from + chrono::Duration::days(k);
                let kcal = rows
                    .iter()
                    .find(|r| r.0 == d.to_string())
                    .map_or(0.0, |r| r.1);
                Bar {
                    label: if days == 7 {
                        d.format("%a").to_string().into()
                    } else if d.day().is_multiple_of(5) || k == 0 {
                        d.day().to_string().into()
                    } else {
                        "".into()
                    },
                    value: (kcal / goal) as f32,
                    text: thousands(kcal).into(),
                    over: kcal > goal * 1.05,
                }
            })
            .collect();
        ui.set_hist_bars(model(bars));
        ui.set_hist_goal(1.0);
        let n = rows.len().max(1) as f64;
        let avg = |f: fn(&store::DayTotals) -> f64| rows.iter().map(f).sum::<f64>() / n;
        let on_target = rows
            .iter()
            .filter(|r| (r.1 - goal).abs() <= goal * 0.1)
            .count();
        let (pg, cg, fg) = self.settings.grams();
        let mut facts = vec![
            Fact {
                label: "Days logged".into(),
                value: format!("{} of {days}", rows.len()).into(),
            },
            Fact {
                label: "Calories a day".into(),
                value: format!("{} of {}", thousands(avg(|r| r.1)), thousands(goal)).into(),
            },
            Fact {
                label: "Days within 10% of the goal".into(),
                value: on_target.to_string().into(),
            },
            Fact {
                label: "Protein a day".into(),
                value: format!("{} of {}", g(avg(|r| r.2)), g(pg)).into(),
            },
            Fact {
                label: "Carbs a day".into(),
                value: format!("{} of {}", g(avg(|r| r.3)), g(cg)).into(),
            },
            Fact {
                label: "Fat a day".into(),
                value: format!("{} of {}", g(avg(|r| r.4)), g(fg)).into(),
            },
        ];
        let ws = self
            .store
            .weights(&(self.day - chrono::Duration::days(90)).to_string())
            .unwrap_or_default();
        if let (Some(a), Some(b)) = (ws.first(), ws.last()) {
            facts.push(Fact {
                label: "Weight over 90 days".into(),
                value: format!("{:.1} → {:.1} kg", a.1, b.1).into(),
            });
        }
        ui.set_hist_facts(model(facts));
        ui.set_hist_weight_line(nutri::line(&ws.iter().map(|w| w.1).collect::<Vec<_>>()).into());
    }

    fn week(&self) -> Vec<NaiveDate> {
        let monday =
            today() - chrono::Duration::days(i64::from(today().weekday().num_days_from_monday()));
        (0..7).map(|k| monday + chrono::Duration::days(k)).collect()
    }

    fn recipe_kcal(&self, name: &str) -> f64 {
        self.recipes
            .iter()
            .find(|r| r.name == name)
            .map_or(0.0, |r| store::recipe_totals(r, &self.foods).kcal)
    }

    fn render_plan(&self, ui: &MainWindow) {
        let days: Vec<PlanDay> = self
            .week()
            .iter()
            .map(|d| {
                let slots: Vec<Option<String>> =
                    (0..4).map(|s| self.store.plan(&d.to_string(), s)).collect();
                let kc: Vec<f64> = slots
                    .iter()
                    .map(|s| s.as_deref().map_or(0.0, |n| self.recipe_kcal(n)))
                    .collect();
                let total: f64 = kc.iter().sum();
                PlanDay {
                    name: format!(
                        "{}{}",
                        d.format("%a %-d"),
                        if *d == today() { " · today" } else { "" }
                    )
                    .into(),
                    total: if total > 0.0 {
                        format!("{} kcal", thousands(total))
                    } else {
                        "—".into()
                    }
                    .into(),
                    dishes: model(
                        slots
                            .iter()
                            .map(|s| s.clone().unwrap_or_default().into())
                            .collect(),
                    ),
                    kcals: model(
                        kc.iter()
                            .map(|k| {
                                if *k > 0.0 {
                                    format!("{} kcal", thousands(*k)).into()
                                } else {
                                    SharedString::new()
                                }
                            })
                            .collect(),
                    ),
                }
            })
            .collect();
        ui.set_plan(model(days));
    }

    fn render_foods(&mut self, ui: &MainWindow, q: &str) {
        let q = q.trim().to_lowercase();
        self.hits = self
            .foods
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                q.is_empty()
                    || f.name.to_lowercase().contains(&q)
                    || f.aliases.iter().any(|a| a.contains(&q))
            })
            .map(|(i, _)| i)
            .collect();
        let rows: Vec<Food> = self
            .hits
            .iter()
            .map(|i| {
                let f = &self.foods[*i];
                Food {
                    name: f.name.clone().into(),
                    detail: format!("{:.0} kcal", f.n.kcal).into(),
                    macros: format!(
                        "P {} · C {} · F {} · fibre {} g",
                        f.n.protein, f.n.carbs, f.n.fat, f.n.fiber
                    )
                    .into(),
                    gi: if f.n.gi > 0.0 {
                        format!("GI {:.0}", f.n.gi)
                    } else {
                        "GI —".into()
                    }
                    .into(),
                }
            })
            .collect();
        ui.set_foods(model(rows));
    }

    fn render_all(&mut self, ui: &MainWindow) {
        self.render_today(ui);
        self.render_composer(ui);
        self.render_history(ui);
        self.render_plan(ui);
    }

    fn put_settings(&self, ui: &MainWindow) {
        let s = &self.settings;
        ui.set_goal_kcal(format!("{:.0}", s.kcal).into());
        ui.set_protein_pct(s.protein_pct as f32);
        ui.set_carbs_pct(s.carbs_pct as f32);
        ui.set_fat_pct(s.fat_pct as f32);
        ui.set_weight_goal(format!("{:.1}", s.weight_goal).into());
        ui.set_ai_enabled(s.ai);
        ui.set_ai_url(s.ai_url.clone().into());
        ui.set_ai_model(s.ai_model.clone().into());
    }

    /// The composer takes what was understood.
    fn take(&mut self, ui: &MainWindow, u: Understood, engine: &str) {
        self.composer = u.items;
        ui.set_recipe_note(
            u.recipe
                .map_or(String::new(), |r| {
                    format!("Looks like {r}: its usual ingredients are below.")
                })
                .into(),
        );
        ui.set_log_error(
            if u.unknown.is_empty() {
                String::new()
            } else {
                format!("Didn't recognise: {}. Add it as an ingredient, or set up a model in Goals and AI.", u.unknown.join(", "))
            }
            .into(),
        );
        ui.set_engine_note(engine.into());
        self.render_composer(ui);
    }

    /// A year's worth of sample history the first time, so there's something to see.
    fn seed(&mut self) {
        let mut x: u64 = 7;
        let mut next = |n: usize| {
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            ((x >> 33) as usize) % n
        };
        let pick = |names: &[&str], k: usize| names[k % names.len()].to_owned();
        let breakfasts = [
            "Overnight oats",
            "Greek yogurt bowl",
            "Avocado toast",
            "Omelette with toast",
            "Smoothie bowl",
        ];
        let lunches = [
            "Chicken caesar salad",
            "Tuna sandwich",
            "Falafel wrap",
            "Buddha bowl",
            "Chicken burrito",
            "Sushi platter",
        ];
        let dinners = [
            "Salmon with rice and broccoli",
            "Spaghetti bolognese",
            "Chicken curry with rice",
            "Stir fry with tofu",
            "Dal with rice",
            "Roast chicken dinner",
            "Thai green curry",
        ];
        let snacks = ["Fruit salad", "Protein shake"];
        for back in (1..=28).rev() {
            let d = (today() - chrono::Duration::days(back)).to_string();
            let mut plan = vec![
                (0, pick(&breakfasts, next(5))),
                (1, pick(&lunches, next(6))),
                (2, pick(&dinners, next(7))),
            ];
            if next(3) == 0 {
                plan.push((3, pick(&snacks, next(2))));
            }
            for (slot, name) in plan {
                if let Some(r) = self.recipes.iter().find(|r| r.name == name) {
                    let t = store::recipe_totals(r, &self.foods);
                    let _ = self.store.add(&d, slot, &name, "1 serving", &t);
                }
            }
            if back % 3 == 0 {
                let kg = 74.0 - (28 - back) as f64 * 0.05 + (next(5) as f64 - 2.0) * 0.1;
                let _ = self.store.set_weight(&d, kg);
            }
        }
        let d = today().to_string();
        let foods = &self.foods;
        let log = |slot: i64, name: &str, amount: &str, grams: f64| {
            if let Some(f) = foods.iter().find(|f| f.name == name) {
                let _ = self
                    .store
                    .add(&d, slot, &f.name, amount, &Totals::of(&f.n, grams));
            }
        };
        log(0, "Egg", "2 piece", 100.0);
        log(0, "Sourdough bread", "1 slice", 50.0);
        log(0, "Butter", "1 tsp", 5.0);
        log(0, "Latte", "1 cup", 240.0);
        let monday = self.week()[0];
        for (k, d) in (0..7).map(|k| (k, monday + chrono::Duration::days(k))) {
            let _ = self
                .store
                .set_plan(&d.to_string(), 0, Some(&pick(&breakfasts, k as usize)));
            let _ = self
                .store
                .set_plan(&d.to_string(), 2, Some(&pick(&dinners, k as usize + 2)));
        }
    }
}

impl MainWindowHandlers for App {
    fn page_changed(&mut self, ui: &MainWindow, page: i32) {
        match page {
            0 => self.render_today(ui),
            1 => self.render_composer(ui),
            2 => self.render_history(ui),
            3 => self.render_plan(ui),
            4 => self.render_foods(ui, ""),
            _ => self.put_settings(ui),
        }
    }

    fn prev_day(&mut self, ui: &MainWindow) {
        self.day -= chrono::Duration::days(1);
        self.render_today(ui);
    }

    fn next_day(&mut self, ui: &MainWindow) {
        self.day = if self.day >= today() {
            today()
        } else {
            self.day + chrono::Duration::days(1)
        };
        self.render_today(ui);
    }

    fn meal_add(&mut self, ui: &MainWindow, slot: i32) {
        ui.set_log_slot(slot);
        ui.set_page(1);
        self.render_composer(ui);
    }

    fn entry_removed(&mut self, ui: &MainWindow, id: i32) {
        let _ = self.store.remove(id.into());
        self.render_today(ui);
    }

    fn entry_clicked(&mut self, ui: &MainWindow, id: i32) {
        if let Some(e) = self
            .store
            .day(&self.day_key())
            .unwrap_or_default()
            .into_iter()
            .find(|e| e.id == i64::from(id))
        {
            let t = &e.t;
            self.toast(
                ui,
                format!(
                    "{}: {} kcal · protein {:.0} g · carbs {:.0} g · fat {:.0} g · fibre {:.0} g",
                    e.name,
                    thousands(t.kcal),
                    t.protein,
                    t.carbs,
                    t.fat,
                    t.fiber
                ),
            );
        }
    }

    fn understand_clicked(&mut self, ui: &MainWindow) {
        let text = ui.get_log_text().to_string();
        if text.trim().is_empty() {
            ui.set_log_error(
                "Describe what you ate first: \"two eggs and a slice of toast\".".into(),
            );
            return;
        }
        if !self.settings.ai {
            let u = parse::understand(&text, &self.foods, &self.recipes);
            self.take(ui, u, "Understood by the built-in parser");
            return;
        }
        ui.set_log_busy(true);
        ui.set_engine_note(format!("Asking {}…", self.settings.ai_model).into());
        let (url, m, foods, recipes) = (
            self.settings.ai_url.clone(),
            self.settings.ai_model.clone(),
            self.foods.clone(),
            self.recipes.clone(),
        );
        background(ui, self.tx.clone(), move || {
            match ai::understand(&url, &m, &text, &foods) {
                Ok(u) => Done::Understood(Ok(u), format!("Understood by {m}")),
                // No model: the built-in parser, saying so.
                Err(e) => Done::Understood(
                    Ok(parse::understand(&text, &foods, &recipes)),
                    format!("Built-in parser ({e})"),
                ),
            }
        });
    }

    fn ingredient_edited(
        &mut self,
        ui: &MainWindow,
        index: i32,
        name: SharedString,
        amount: SharedString,
        unit: i32,
    ) {
        let Some(it) = self.composer.get_mut(index.max(0) as usize) else {
            return;
        };
        if name.trim() != it.name {
            it.food = foods::find(&self.foods, &name).cloned();
            it.name = it
                .food
                .as_ref()
                .map_or_else(|| name.trim().to_owned(), |f| f.name.clone());
        }
        if let Ok(a) = amount.trim().replace(',', ".").parse::<f64>()
            && a > 0.0
        {
            it.amount = a;
        }
        it.unit = (unit.max(0) as usize).min(UNITS.len() - 1);
        self.render_composer(ui);
    }

    fn ingredient_removed(&mut self, ui: &MainWindow, index: i32) {
        if (index as usize) < self.composer.len() {
            self.composer.remove(index as usize);
        }
        self.render_composer(ui);
    }

    fn ingredient_added(&mut self, ui: &MainWindow) {
        self.composer.push(Item {
            name: String::new(),
            amount: 100.0,
            unit: 0,
            food: None,
        });
        self.render_composer(ui);
    }

    fn save_meal_clicked(&mut self, ui: &MainWindow) {
        let slot = i64::from(ui.get_log_slot().clamp(0, 3));
        let known: Vec<&Item> = self.composer.iter().filter(|i| i.food.is_some()).collect();
        if known.is_empty() {
            ui.set_log_error("Nothing to add yet: describe the meal and press Understand.".into());
            return;
        }
        let day = self.day_key();
        let mut kcal = 0.0;
        for it in &known {
            let t = totals_of(it);
            kcal += t.kcal;
            let _ = self.store.add(&day, slot, &it.name, &amount_text(it), &t);
        }
        self.composer.clear();
        ui.set_log_text("".into());
        ui.set_recipe_note("".into());
        ui.set_log_error("".into());
        ui.set_engine_note("".into());
        ui.set_page(0);
        self.render_all(ui);
        self.toast(
            ui,
            format!(
                "Added {} kcal to {}",
                thousands(kcal),
                SLOTS[slot as usize].to_lowercase()
            ),
        );
    }

    fn weight_saved(&mut self, ui: &MainWindow, text: SharedString) {
        match text.trim().replace(',', ".").parse::<f64>() {
            Ok(kg) if (20.0..400.0).contains(&kg) => {
                let _ = self.store.set_weight(&self.day_key(), kg);
                self.render_today(ui);
                self.toast(ui, format!("Saved {kg:.1} kg"));
            }
            _ => self.toast(ui, "A weight in kilograms, like 72.4"),
        }
    }

    fn food_search(&mut self, ui: &MainWindow, text: SharedString) {
        self.render_foods(ui, &text);
    }

    fn food_log(&mut self, ui: &MainWindow, index: i32) {
        let Some(f) = self
            .hits
            .get(index.max(0) as usize)
            .map(|i| self.foods[*i].clone())
        else {
            return;
        };
        let name = f.name.clone();
        self.composer.push(Item {
            name: f.name.clone(),
            amount: 100.0,
            unit: 0,
            food: Some(f),
        });
        ui.set_page(1);
        self.render_composer(ui);
        self.toast(
            ui,
            format!("Added 100 g of {name}: change the amount in the list"),
        );
    }

    fn barcode_lookup(&mut self, ui: &MainWindow, code: SharedString) {
        let code: String = code.chars().filter(char::is_ascii_digit).collect();
        if code.len() < 6 {
            ui.set_barcode_result("Type the barcode's digits (8 to 14 of them).".into());
            return;
        }
        ui.set_barcode_result("Looking it up…".into());
        ui.set_barcode_found(false);
        background(ui, self.tx.clone(), move || Done::Barcode(barcode(&code)));
    }

    fn barcode_add(&mut self, ui: &MainWindow) {
        if let Some((f, grams)) = self.barcode.clone() {
            self.composer.push(Item {
                name: f.name.clone(),
                amount: grams,
                unit: 0,
                food: Some(f),
            });
            ui.set_page(1);
            self.render_composer(ui);
        }
    }

    fn plan_clicked(&mut self, ui: &MainWindow, day: i32, slot: i32) {
        self.pick = Some((day.max(0) as usize, i64::from(slot)));
        let d = self.week()[day.clamp(0, 6) as usize];
        ui.set_pick_title(
            format!(
                "{} {}",
                d.format("%A"),
                SLOTS[slot.clamp(0, 3) as usize].to_lowercase()
            )
            .into(),
        );
        let names: Vec<SharedString> = self
            .recipes
            .iter()
            .map(|r| {
                format!(
                    "{} · {} kcal",
                    r.name,
                    thousands(store::recipe_totals(r, &self.foods).kcal)
                )
                .into()
            })
            .collect();
        ui.set_recipe_names(model(names));
        ui.set_picking(true);
    }

    fn plan_chosen(&mut self, ui: &MainWindow, index: i32) {
        if let (Some((day, slot)), Some(r)) = (self.pick, self.recipes.get(index.max(0) as usize)) {
            let _ = self
                .store
                .set_plan(&self.week()[day].to_string(), slot, Some(&r.name));
        }
        ui.set_picking(false);
        self.render_plan(ui);
    }

    fn plan_cleared(&mut self, ui: &MainWindow) {
        if let Some((day, slot)) = self.pick {
            let _ = self
                .store
                .set_plan(&self.week()[day].to_string(), slot, None);
        }
        ui.set_picking(false);
        self.render_plan(ui);
    }

    fn log_plan_clicked(&mut self, ui: &MainWindow) {
        let d = today().to_string();
        let mut n = 0;
        for slot in 0..4 {
            if let Some(name) = self.store.plan(&d, slot)
                && let Some(r) = self.recipes.iter().find(|r| r.name == name)
            {
                let _ = self.store.add(
                    &d,
                    slot,
                    &name,
                    "1 serving",
                    &store::recipe_totals(r, &self.foods),
                );
                n += 1;
            }
        }
        self.day = today();
        self.render_all(ui);
        self.toast(
            ui,
            if n == 0 {
                "Nothing planned for today".into()
            } else {
                format!("Logged {n} planned meal{}", if n == 1 { "" } else { "s" })
            },
        );
    }

    fn fill_plan_clicked(&mut self, ui: &MainWindow) {
        // Each slot from its kind of dish, the day's total near the goal: the dinner that
        // best fills what breakfast, lunch and snack leave.
        let kinds: [&[&str]; 4] = [
            &[
                "Overnight oats",
                "Greek yogurt bowl",
                "Avocado toast",
                "Omelette with toast",
                "Smoothie bowl",
                "Pancake stack",
            ],
            &[
                "Chicken caesar salad",
                "Tuna sandwich",
                "Falafel wrap",
                "Buddha bowl",
                "BLT",
                "Sushi platter",
                "Ham and cheese sandwich",
            ],
            &[
                "Salmon with rice and broccoli",
                "Spaghetti bolognese",
                "Chicken curry with rice",
                "Stir fry with tofu",
                "Dal with rice",
                "Thai green curry",
                "Roast chicken dinner",
                "Steak and potatoes",
            ],
            &["Fruit salad", "Protein shake"],
        ];
        let mut filled = 0;
        for (k, d) in self.week().iter().enumerate() {
            let key = d.to_string();
            let mut used = 0.0;
            for slot in [0, 1, 3, 2] {
                if let Some(n) = self.store.plan(&key, slot) {
                    used += self.recipe_kcal(&n);
                    continue;
                }
                let options = kinds[slot as usize];
                let name = if slot == 2 {
                    let target = self.settings.kcal - used;
                    options
                        .iter()
                        .min_by(|a, b| {
                            (self.recipe_kcal(a) - target)
                                .abs()
                                .total_cmp(&(self.recipe_kcal(b) - target).abs())
                        })
                        .copied()
                } else {
                    Some(options[(k + slot as usize) % options.len()])
                };
                if let Some(n) = name {
                    let _ = self.store.set_plan(&key, slot, Some(n));
                    used += self.recipe_kcal(n);
                    filled += 1;
                }
            }
        }
        self.render_plan(ui);
        self.toast(
            ui,
            format!("Filled {filled} slot{}", if filled == 1 { "" } else { "s" }),
        );
    }

    fn goals_changed(&mut self, ui: &MainWindow) {
        let s = &mut self.settings;
        if let Ok(k) = ui.get_goal_kcal().trim().parse::<f64>()
            && (800.0..6000.0).contains(&k)
        {
            s.kcal = k;
        }
        let (p, c, f) = (
            f64::from(ui.get_protein_pct()),
            f64::from(ui.get_carbs_pct()),
            f64::from(ui.get_fat_pct()),
        );
        let sum = (p + c + f).max(1.0);
        (s.protein_pct, s.carbs_pct, s.fat_pct) = (
            (p * 100.0 / sum).round(),
            (c * 100.0 / sum).round(),
            (f * 100.0 / sum).round(),
        );
        if let Ok(w) = ui.get_weight_goal().trim().replace(',', ".").parse::<f64>() {
            s.weight_goal = w;
        }
        s.ai = ui.get_ai_enabled();
        s.ai_url = ui.get_ai_url().trim().to_owned();
        s.ai_model = ui.get_ai_model().trim().to_owned();
        self.settings.save(&self.settings_path);
        self.put_settings(ui);
        self.render_all(ui);
    }

    fn ai_test_clicked(&mut self, ui: &MainWindow) {
        self.goals_changed(ui);
        ui.set_ai_status("Trying…".into());
        let (url, m) = (self.settings.ai_url.clone(), self.settings.ai_model.clone());
        background(ui, self.tx.clone(), move || {
            Done::AiTest(ai::test(&url, &m))
        });
    }

    fn range_changed(&mut self, ui: &MainWindow, _range: i32) {
        self.render_history(ui);
    }

    fn background_done(&mut self, ui: &MainWindow) {
        while let Ok(done) = self.rx.try_recv() {
            match done {
                Done::Understood(Ok(u), engine) => {
                    ui.set_log_busy(false);
                    self.take(ui, u, &engine);
                }
                Done::Understood(Err(e), _) => {
                    ui.set_log_busy(false);
                    ui.set_log_error(e.into());
                }
                Done::Barcode(Ok((f, grams, text))) => {
                    ui.set_barcode_result(text.into());
                    ui.set_barcode_found(true);
                    self.barcode = Some((f, grams));
                }
                Done::Barcode(Err(e)) => {
                    ui.set_barcode_result(e.into());
                    ui.set_barcode_found(false);
                }
                Done::AiTest(r) => ui.set_ai_status(
                    match r {
                        Ok(s) => s,
                        Err(e) => e,
                    }
                    .into(),
                ),
            }
        }
    }
}

/// A product from Open Food Facts: its nutrition, a serving's grams, and a description.
fn barcode(code: &str) -> Result<(foods::Food, f64, String), String> {
    let url = format!(
        "https://world.openfoodfacts.org/api/v2/product/{code}.json?fields=product_name,brands,nutriments,serving_quantity,serving_size"
    );
    let text = ureq::Agent::config_builder()
        .user_agent("PeroxIDE Nutrition sample (https://github.com/deveshrai/perox-tools)")
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .new_agent()
        .get(&url)
        .call()
        .map_err(|e| format!("Couldn't reach Open Food Facts: {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if v["status"].as_i64() != Some(1) {
        return Err(format!("Open Food Facts doesn't know {code}."));
    }
    let p = &v["product"];
    let n = &p["nutriments"];
    let f = |k: &str| {
        n[k].as_f64()
            .or_else(|| n[k].as_str().and_then(|s| s.parse().ok()))
            .unwrap_or(0.0)
    };
    let name = p["product_name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("Product")
        .to_owned();
    let brand = p["brands"]
        .as_str()
        .unwrap_or("")
        .split(',')
        .next()
        .unwrap_or("")
        .trim()
        .to_owned();
    let food = foods::Food {
        name: if brand.is_empty() {
            name.clone()
        } else {
            format!("{name} ({brand})")
        },
        aliases: Vec::new(),
        n: Per100 {
            kcal: f("energy-kcal_100g"),
            protein: f("proteins_100g"),
            carbs: f("carbohydrates_100g"),
            fat: f("fat_100g"),
            sat: f("saturated-fat_100g"),
            fiber: f("fiber_100g"),
            sugar: f("sugars_100g"),
            sodium: f("sodium_100g") * 1000.0,
            gi: 0.0,
        },
        piece: 0.0,
        slice: 0.0,
        cup: 0.0,
    };
    let serving = p["serving_quantity"]
        .as_f64()
        .or_else(|| p["serving_quantity"].as_str().and_then(|s| s.parse().ok()))
        .filter(|g| *g > 0.0)
        .unwrap_or(100.0);
    let t = Totals::of(&food.n, serving);
    let text = format!(
        "{}\nA serving ({}) is {} kcal: protein {:.0} g, carbs {:.0} g, fat {:.0} g. Per 100 g: {:.0} kcal.",
        food.name,
        p["serving_size"]
            .as_str()
            .map_or_else(|| format!("{serving:.0} g"), str::to_owned),
        thousands(t.kcal),
        t.protein,
        t.carbs,
        t.fat,
        food.n.kcal
    );
    Ok((food, serving, text))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = perox_ui::data_dir("Nutrition");
    let store = Store::open(&format!("sqlite:{}", dir.join("nutrition.db").display()))?;
    let settings_path = dir.join("settings.json");
    let first_run = !settings_path.exists();
    let settings = Settings::load(&settings_path);
    let ui = MainWindow::new()?;
    // The design shows sample rows; the app starts from its own.
    ui.set_hist_facts(model(Vec::new()));
    let (tx, rx) = channel();
    let mut app = App {
        store,
        settings,
        settings_path,
        foods: foods::all(),
        recipes: foods::recipes(),
        day: today(),
        composer: Vec::new(),
        hits: Vec::new(),
        barcode: None,
        pick: None,
        tx,
        rx,
    };
    if first_run {
        app.seed();
        app.settings.save(&app.settings_path);
    }
    app.put_settings(&ui);
    let args: Vec<String> = std::env::args().collect();
    if let Some(name) = args
        .iter()
        .position(|a| a == "--page")
        .and_then(|i| args.get(i + 1))
    {
        let pages = ["today", "log", "history", "plan", "foods", "goals"];
        if let Some(p) = pages.iter().position(|p| p.eq_ignore_ascii_case(name)) {
            ui.set_page(p as i32);
        }
    }
    // `--log "text"`: opens on Log with that meal understood (for screenshots).
    if let Some(text) = args
        .iter()
        .position(|a| a == "--log")
        .and_then(|i| args.get(i + 1))
    {
        ui.set_page(1);
        ui.set_log_text(text.as_str().into());
        let u = parse::understand(text, &app.foods, &app.recipes);
        app.take(&ui, u, "Understood by the built-in parser");
    }
    app.render_all(&ui);
    app.render_foods(&ui, "");
    if first_run {
        app.toast(
            &ui,
            "Welcome! A few weeks of sample meals are logged so there's something to see.",
        );
    }
    ui.connect(app);
    ui.run()?;
    Ok(())
}
