# Nutrition

A PeroxIDE showcase sample: log meals in plain words, and see what they add up to. A light,
fresh design with a navigation rail; the same source runs on Windows, macOS, Linux and
Android tablets.

![Today](docs/today.png)

- **Log a meal in your own words**: "two scrambled eggs, a slice of sourdough with butter
  and a flat white", or a dish, "chicken caesar salad and a coke". It's understood into
  ingredients with amounts and units, each one editable (name, amount, unit), with its
  calories, macros and GI.
- **Understood by AI, or without it**: with a language model on your computer (Ollama, or
  any OpenAI-compatible server such as llama.cpp's), the model understands the meal,
  including dishes and foods the database doesn't know, and estimates their nutrition.
  Without one, the built-in parser and food database do it, offline. It always says which.
- **Recipe identification**: 30 dishes recognised by name and the usual names for them
  ("spag bol"), split into their ingredients.
- **A Nutrition Facts label** for the meal being logged, with % Daily Values.
- **Today**: a calorie ring, protein, carbs, fat and fibre against your goals, and the day's
  **glycemic load** with the average GI; each meal's foods with their own GL.
- **History**: calories for 7 or 30 days against the goal, average macros, days on target,
  and weight.
- **Meal plan**: a week of breakfasts, lunches, dinners and snacks from the recipe book,
  with each day's total; *Fill the empty slots* picks dinners that bring the day near your
  goal; *Log today's plan* logs it.
- **Foods**: about 120 foods (USDA values per 100 g, typical GI and portion weights), and
  **barcode lookup** with Open Food Facts.
- **Goals**: calories, the macro split, goal weight, and the AI's server and model, with a
  connection test.
- **Weight**: log it each day; the trend and progress to the goal.

Everything is kept on the device in SQLite. The first start logs a few weeks of sample
meals and weights so there's something to see.

| | |
|---|---|
| ![Log a meal](docs/log.png) | ![History](docs/history.png) |
| ![Meal plan](docs/plan.png) | ![Goals and AI](docs/goals.png) |

## Run it

```sh
cargo run -p nutrition-tracker                       # from the PeroxIDE repository
cargo run -p nutrition-tracker -- --page plan        # open on a page
cargo run -p nutrition-tracker -- --log "a bagel with peanut butter"
cargo test -p nutrition-tracker
```

To use a model: install [Ollama](https://ollama.com), `ollama pull llama3.2`, and leave
Goals and AI as it is; or point it at another server.

Or open it in PeroxIDE (*File › Open Sample…*, also on Android) and press Run.

## How it's made

Every window and part was made in PeroxIDE's form designer, driven over MCP by an AI agent
(Claude Code). [BUILDING.md](BUILDING.md) is the record.

- `ui/main_window.slint`: the rail, six pages, the recipe picker and the toast;
  `ui/parts/`: Card, Ring, MacroBar, EntryRow, MealCard, IngredientRow, NutritionLabel,
  Bars, PlanCell, NavButton, Tabs.
- `src/foods.rs`: the food database and recipe book; `src/parse.rs`: the built-in parser;
  `src/ai.rs`: the model; `src/nutri.rs`: totals, the label, glycemic load; `src/store.rs`:
  SQLite and settings; `src/main.rs`: the window's handlers.

Nutrition values are rounded from USDA FoodData Central; GI values are typical published
ones. It's a sample, not medical advice.
