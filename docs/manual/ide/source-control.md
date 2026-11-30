# Source control

PeroxIDE works with git: it shows what changed, and stages, commits, branches, pulls and pushes. It uses the `git` installed on your computer.

![The Source Control panel and a diff](../../screenshots/source-control.png)

## Seeing changes

- The **Explorer** marks changed files: modified, added, untracked.
- The editor's **gutter** shows changed lines: a bar for changed or added lines, a mark where lines were removed.
- **View › Source Control** (<kbd>Ctrl+Shift+G</kbd>) lists the changes, staged and not.
- Click a file there to see its **diff**.

## Committing

1. Stage a file with **+** beside it (or stage all); **−** unstages. **Discard** throws a file's changes away, after asking.
2. Type a message and press **Commit**.

## Branches and history

- The branch is in the status bar and at the top of the panel. Pick another to switch, or make a new one.
- **History** lists recent commits; click one to see what it changed.
- **Fetch**, **Pull** and **Push** talk to the remote. They use your usual git credentials.

Agents can do all of this over MCP with the `git.*` commands; see [Source control commands](../automation/commands-git.md).
