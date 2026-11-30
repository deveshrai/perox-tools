# Command reference

Every command an agent can run over MCP, by area. Each is a call to the `execute` tool with the command's id and its arguments:

```json
{ "command": "designer.set_property", "args": { "path": "ui/main_window.slint", "widget": "save", "name": "text", "value": "\"Save\"" } }
```

- Ids are lowercase, dot-separated: `area.action`.
- Lines and columns are 1-based. Paths are relative to the project's root.
- Designer commands take the form's file as `path`, an element as `widget` (its id, or a path like `#0.1`, where `#` is the component's root), an optional `component` (the file's main window if left out), and values as `.slint` expressions: text is `"\"Save\""`, and lengths, booleans and colours are `12px`, `true` and `#ff8800`.
- **Needs** is the access level, set under **Agents may** in the MCP settings: *Look only* allows `read` commands, *Look and edit* adds `edit`, *Everything* adds `execute`.

Results come back as JSON in the tool's text. A command that can't run returns an error saying why.
