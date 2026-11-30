# Using the MCP server

PeroxIDE has an MCP server built in. An AI agent such as [Claude Code](https://claude.com/claude-code) connects to it and uses the IDE the way you do: it designs windows, edits code, builds, runs, debugs, runs tests and commits, and you watch each step in the **Activity** panel. Every edit it makes is on the undo stack.

## Connecting Claude Code

1. **Tools › Turn On MCP Server**, or open **Settings…** (<kbd>⌘,</kbd>) and tick **Turn on the MCP server**.
2. Under **Connect from**, choose **This computer** (or **Another device on the network**, for an agent on another machine).
3. Press **Copy** beside **Start Claude Code with it**, paste it into a terminal and run it.
4. Ask Claude something to check: *"What version of PeroxIDE is running? Then say hello in its status bar."*

The copied command has the address and token in it:

```console
$ claude --mcp-config '{"mcpServers":{"peroxide":{"type":"http","url":"http://127.0.0.1:27890/mcp","headers":{"Authorization":"Bearer 3f9c…"}}}}'
```

To add PeroxIDE to Claude Code for good, rather than for one session:

```console
$ claude mcp add --transport http peroxide http://127.0.0.1:27890/mcp --header "Authorization: Bearer <token>"
```

Any MCP client that speaks Streamable HTTP works the same way.

## The settings page

| Setting | What it does |
|---|---|
| **Turn on the MCP server** | Starts it. When it's off, nothing listens |
| **Connect from: This computer** | Listens on `127.0.0.1` only: nothing on the network can reach it |
| **Connect from: Another device on the network** | Listens on the network too. The address shown is this computer's |
| **Server address** | The URL a client connects to |
| **Start Claude Code with it** | One command that starts Claude Code connected to PeroxIDE |
| **Port** | 27890 unless you change it (1024 to 65535). **Use** applies it straight away |
| **Agents may** | **Look only**, **Look and edit**, or **Everything, including build and run**. Commands above this level are refused |
| **Access token** | Part of every request. **New token** makes a new one; clients holding the old one are refused |
| **Turn on when PeroxIDE starts** | Off unless you tick it |

The status bar's right-hand corner always shows the server's state; click it to open these settings.

## What an agent can do

An agent gets four tools, which reach every IDE command it's allowed to use:

| Tool | Does |
|---|---|
| `list_commands` | Lists the commands, optionally by id prefix (`designer.`) |
| `describe_command` | One command's description and arguments |
| `execute` | Runs one command, as if you chose it from a menu |
| `batch` | Runs several in order, stopping at the first failure unless told otherwise |

There are 135 commands, by area: the project and its files, the editor, the designer, builds, tests, the debugger, git, translations, data, the terminal and screenshots. The [command reference](commands.md) lists every one with its arguments. Commands that only make sense with a person there, such as quitting or changing these settings, are hidden from agents.

A few things an agent can do that are handy to know:

- **See** a window with `designer.screenshot` (any form, any style, light or dark) and `view.screenshot` (the IDE itself), or `build.snapshot` (the running app).
- **Design** with `designer.add_widget`, `designer.set_property`, `designer.set_handler` and the rest; a change that would break the form is refused, with Slint's error.
- **Read results** with `problems.list`, `build.output` and `test.results`.

## Security

- **Off until you turn it on**, and off again at the next start unless you tick **Turn on when PeroxIDE starts**.
- **A token on every request**: 64 random hex characters, compared in constant time. The settings file that holds it is readable only by you.
- **This computer** listens on `127.0.0.1` only. **Another device** listens on the network over plain HTTP; use it on networks you trust.
- Requests from web pages are refused, so a website can't reach the server through your browser.
- **Agents may** limits what any session can do; file access is limited to the open project.

## Troubleshooting

| What you see | Do this |
|---|---|
| Claude Code says the server needs authentication, or *401* | The token changed (**New token**), or the command was cut short. Copy it again |
| *Port 27890 is in use by another app* | **Port**: choose another, **Use**, and copy the command again |
| Another device can't connect | Check both are on the same network (guest and office networks often keep devices apart), and allow PeroxIDE through the firewall |
| On Windows, the copied command fails in `cmd` | `cmd` doesn't understand single quotes. Use PowerShell 7, or the **add it for good** command |
| *PeroxIDE did not answer within 2 minutes* | The IDE is busy, or a dialog is open in it. Check the IDE and try again |
| Claude Code doesn't list PeroxIDE's tools | Run `/mcp` in Claude Code, and check the status line in Settings |
