# A tour

PeroxIDE is one window, made of panels you can rearrange. This page names the parts; the pages after it go into each.

![PeroxIDE with an app open in the designer](../../screenshots/designer.png)

## The window

| Part | Where | What it's for |
|---|---|---|
| **Menu bar** | top | Every command, under File, Go, Code, View, Build, Debug, Tools and Help |
| **Toolbar** | under the menus | Run, Build, Check, Test, Debug and Stop |
| **Explorer** | left | The project's files. Click to open; files changed since the last commit are marked |
| **Editor area** | middle | One tab per open file. A `.slint` file opens in the [designer](designer.md), a `.rs` file in the [editor](editor.md) |
| **Bottom panels** | under the editors | Problems, Output, Activity, and others as you open them |
| **Status bar** | bottom | What PeroxIDE is doing, the cursor's line and column, the git branch, rust-analyzer's state, and the MCP server's |

Drag a panel's tab to move it, beside or below another. **View › Reset Layout** puts everything back.

The Explorer and the bottom panels each have a collapse button at the end of their tab bar, which gives their room to the editors (and the designer's canvas, where the form then grows and stays centred). A collapsed one leaves a strip with the button that opens it again. The bottom panels also open by themselves when a build or a search has something to show there.

## The panels

| Panel | Opens with | Shows |
|---|---|---|
| **Problems** | always there | Errors and warnings from rust-analyzer and the last build. Click one to go to it |
| **Output** | always there | What the last build, test or run printed. A window app's own output appears here |
| **Activity** | always there | Every command an agent ran over MCP, and what came back |
| **Terminal** | **View › Terminal**, <kbd>Ctrl+`</kbd> | A shell in the project, with PeroxIDE's Rust on its path. A console program runs here |
| **References** | **Go › Find References**, <kbd>⇧F12</kbd> | Every use of the symbol under the cursor |
| **Source Control** | **View › Source Control**, <kbd>Ctrl+Shift+G</kbd> | Changes, staging, commits, branches and history |
| **Diff** | click a changed file in Source Control | What changed in it |
| **Test Explorer** | **View › Test Explorer** | Every test, to run or debug one at a time |
| **Debug**, **Debug Console** | **View › Debug**, or when debugging starts | Call stack, variables, watches, breakpoints; and the debugger's console |

## Finding things

| | macOS | Windows and Linux |
|---|---|---|
| **Command palette**: any command by name | <kbd>⇧⌘P</kbd> | <kbd>Ctrl+Shift+P</kbd> |
| **Go to File**: any file by name | <kbd>⌘P</kbd> | <kbd>Ctrl+P</kbd> |
| **Go to Line** | <kbd>⌃G</kbd> | <kbd>Ctrl+G</kbd> |

Both lists match as you type, in any order of letters (`mwin` finds `main_window.slint`). The full list of shortcuts is in [Keyboard shortcuts](shortcuts.md).

## The Welcome tab

With no project open, the Welcome tab offers **New App**, **Open Project** and your recent projects. **File › Open Project…** (<kbd>⌘O</kbd>) opens any Cargo package or workspace; the files you had open come back with it.
