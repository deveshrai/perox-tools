# Building Nutrition with PeroxIDE

How this sample was made: by an AI agent (Claude Code) driving PeroxIDE over MCP, with the
IDE's own commands. The brief: natural-language meal entry, nutrition labels, recipe
identification, editable ingredients, a daily dashboard, macro tracking and GI and GL
estimates, with the stretch goals of meal planning, barcode lookup and weight tracking.
Every form had to be made in the designer.

It came third, after [Expense Tracker](../expense-tracker/BUILDING.md) and
[Weather](../weather-dashboard/BUILDING.md), and used their tools: the icon library,
`declare_struct`, `add_widget { header }`, two-way bindings, and perox-ui's SQL parameters
and `data_dir`.

## 1. The parts

Twelve components, each `form.new { kind: "component" }`, then the designer's commands:

- **Ring**: two `Path`s in a 100 × 100 view box, the track and the arc; the code draws the
  arc.
- **MealCard**: its struct holds an array of another part's struct,
  `Meal { …, items: [Entry] }`, repeated inside with `for it in root.meal.items`.
- **IngredientRow**: editable fields that report back through one callback,
  `edited(name, amount, unit)`.
- **NutritionLabel**: the familiar black-ruled panel, its lines a `for` over `LabelLine`s.
- Card, MacroBar, EntryRow, Bars, PlanCell, NavButton, Tabs.

> **Gap: a struct couldn't use another file's struct.** `Meal`'s `items: [Entry]` was
> refused as an unknown type: `declare_struct` didn't import its fields' types, as
> `declare_property` does. **Fix:** it imports them too.

## 2. The window

The rail and six pages, each `if root.page == N`: Today (three cards, the meals in a
2 × 2 grid, weight), Log (the description, the ingredients in a ListView, the label), History,
Meal plan (a `GridLayout` of 28 PlanCells under the days), Foods, and Goals and AI. The
recipe picker is a scrim with a list, `if root.picking`.

Work that runs on a thread (the model, the barcode lookup, the connection test) hands its
result to the handlers through a channel, then calls `background_done`, a callback declared
in the designer for that. The handler picks the result up with the app's state at hand.

## 3. The code

```
file.write { path: "src/foods.rs", … }    // 118 foods, 30 recipes (tests: every recipe's foods exist)
file.write { path: "src/parse.rs", … }    // amounts, units, foods, dishes (tests)
file.write { path: "src/ai.rs", … }       // Ollama and OpenAI-compatible, a JSON schema asked for (tests)
file.write { path: "src/nutri.rs", … }    // totals, label, GL, the ring's arc (tests)
file.write { path: "src/store.rs", … }    // SQLite, settings (tests)
file.write { path: "src/main.rs", … }     // MainWindowHandlers
build.build {}                            // built the first time
build.test {}                             // after fixing what the tests found
build.snapshot { args: ["--log", "Chicken caesar salad and a coke"] }
```

## 4. What the tests and snapshots found

- The recipe test (every recipe's ingredients are in the database) caught "Pork" in the
  ramen recipe, where the database says "Pork chop".
- Two expectations in the tests were wrong (a protein sum, the food count): fixed in the
  tests, and the Foods page's "160 foods" placeholder, which was wrong too.
- "Chicken caesar salad and a coke" gave a second chicken breast: after the dish's name was
  taken out, "chicken" was left over. Names are now taken out longest first, and the test
  checks it.
- Layout: the Log page's cards took extra height and spread their lines; the meal plan's
  header row took a fifth of the grid; and on History a fixed-width segmented control
  capped its whole column. Its width now comes from a row with a spacer. A `max-width` there
  would have capped the window instead.

No model server was running while this was made, so the AI path was tested with saved model
answers (`ai::tests`), and the app's fallback to the built-in parser was seen working.
