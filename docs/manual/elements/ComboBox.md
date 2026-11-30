A drop-down list of choices, one picked at a time.

## Tips

- In the designer, edit `model` one choice per line. From Rust, set it with a `[string]` model: `ui.set_sizes(ModelRc::new(VecModel::from(vec!["S".into(), "M".into()])))` on an exposed property, or fill it from SQLite with [Data](../guide/data.md).
- `selected(current-value)` fires with the chosen text; `current-index` is its position, from 0.
