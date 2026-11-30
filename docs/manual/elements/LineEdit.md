A one-line text field: a name, a search, a number, a password.

## Tips

- `edited(text)` fires on every change; `accepted(text)` when Return is pressed.
- `input-type: password` hides what's typed; `number` and `decimal` accept only numbers.
- To read its text from Rust, use **Use from code** on `text`, or bind it to a window property: `in-out property <string> name <=> name_field.text;`.
