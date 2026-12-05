# Settings

Most settings are a menu item that switches between two states, so you can see which is on from the menu.

| Setting | Where | Default |
|---|---|---|
| Format Rust files when saving | **Code › Turn On / Off Format on Save** | off |
| What runs on save: clippy, or plain `cargo check` (faster) | **Code › Lint with Clippy on Save** / **Plain cargo check on Save** | clippy |
| The opening animation | **View › Turn On / Off Opening Animation** | on |
| The performance overlay | **View › Show / Hide Performance Overlay** | off |
| Light or dark colours, or as the system is | **Settings… › Appearance** | as the system |
| The interface's size | **Settings… › Appearance › Size** | 100 % |
| Collapsed sidebars (Explorer, the panel below the editors, the designer's widgets and its Objects) | each sidebar's collapse button | all open |

**Settings…** (<kbd>⌘,</kbd>, or **Tools › MCP Server Settings…**) opens Appearance (the IDE's theme: as the system, light or dark, and its size; agents use `view.theme` and `view.zoom`) and the MCP server's settings: whether it's on, who can connect, the port, what agents may do and the access token. They're explained in [Using the MCP server](../automation/mcp.md#the-settings-page).

## Where settings are kept

| System | File |
|---|---|
| macOS | `~/Library/Application Support/dev.PeroxIDE.PeroxIDE/settings.json` |
| Windows | `%APPDATA%\PeroxIDE\PeroxIDE\config\settings.json` |
| Linux | `~/.config/peroxide/settings.json` |

The file also remembers recent projects, and each project's open files and breakpoints. It's readable only by you, because it holds the MCP token.

Two settings are only in the file:

| Key | Means |
|---|---|
| `debugger_adapter` | The path of a debug adapter to use instead of the lldb-dap PeroxIDE brings |
| `skip_intro` | `true` skips the opening animation (as the View menu does) |

Set `PEROXIDE_CONFIG_DIR` to keep settings somewhere else, for a second, separate PeroxIDE.
