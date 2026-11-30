# PeroxIDE Manual

PeroxIDE is an IDE for writing desktop apps in Rust. You design windows by dragging widgets onto them, write the code behind them in Rust, and run, debug, test and package the app, all in one place. Rust itself comes inside PeroxIDE, so there's nothing else to install.

![PeroxIDE's designer, with a window being laid out](../screenshots/designer.png)

This manual covers all of it: the IDE, how an app is put together, every UI element, every call in the runtime, and the commands an AI agent can use.

## Where to start

| If you want to | Read |
|---|---|
| Install PeroxIDE and make your first app | [Install PeroxIDE](start/install.md), then [Your first app](start/first-app.md) |
| Find your way around the IDE | [A tour](ide/tour.md) |
| Build a real app | [How an app is made](guide/project.md), then [Windows and code](guide/code.md) |
| Look up a widget | [Element reference](elements/index.md) |
| Look up a function | [perox_ui](api/index.md) |
| Let an agent such as Claude Code work in the IDE | [Using the MCP server](automation/mcp.md) |

Search finds any page, heading, widget, function or command: press <kbd>/</kbd> and type.

## How the pieces fit

- **Slint** draws your app's windows. A window is a `.slint` file, a small language for user interfaces; the designer edits it, and you can edit it as text too. Both stay in step.
- **Your Rust code** answers the window's events: a button's click, a field's edit. PeroxIDE writes the connections for you.
- **`perox_ui`**, a small runtime that ships in your app, adds message boxes, file dialogs, background work, drawing and SQLite.
- **PeroxIDE** brings the Rust toolchain, rust-analyzer, a debugger, a terminal and git, and packages the app as a `.dmg`, `.msi` or `.deb`.

Everything PeroxIDE writes is plain Slint and plain Rust: an app built in PeroxIDE also builds with `cargo build`, without it.

## Versions

This manual describes PeroxIDE 0.7, which uses Rust 1.100 and Slint 1.19. PeroxIDE and its manual are free and open source.
