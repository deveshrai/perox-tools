# The editor

Rust files open in PeroxIDE's own editor, with rust-analyzer behind it: completion, types, errors as you type, and the refactorings a Rust editor needs.

## Writing code

- **Completion** pops up as you type: methods, fields, functions, macros, and items from other modules, which it imports for you. <kbd>Tab</kbd> or <kbd>Return</kbd> accepts; <kbd>Ctrl+Space</kbd> asks for it. The panel beside the list shows each item's documentation.
- **Signature help** shows a function's parameters while you write a call.
- **Types and parameter names** appear in grey (inlay hints): what Rust worked out, not text in the file.
- **Hover** over a name for its type and documentation.
- **Errors and warnings** are underlined as you type, and listed in **Problems**. On save, clippy checks the file too; **Code › Plain cargo check on Save** switches to the faster plain check.
- **Brackets and quotes** close themselves, and the next line is indented to match.

## Snippets

Type one of these and pick it from the completion list. The editor writes the code, with its parts ready to type over; <kbd>Tab</kbd> moves to the next. They're offered in any project that uses `perox_ui`.

| Snippet | Writes |
|---|---|
| `msgbox` | `perox_ui::msgbox::info(ui, "Title", "Message");` |
| `msgwarn` | `perox_ui::msgbox::warning(…)` |
| `msgerror` | `perox_ui::msgbox::error(…)` |
| `msgconfirm` | `if perox_ui::msgbox::confirm(…) { … }` |
| `msgask` | `if perox_ui::msgbox::ask(…) { … }` |
| `dialog` | Opening a dialog with `exec`, and what to do on OK |

rust-analyzer's own completions are there too, such as postfix ones: type `.if`, `.match`, `.ok`, `.dbg` or `.println` after an expression.

## Moving around the code

| | macOS | Windows and Linux |
|---|---|---|
| Go to definition | <kbd>F12</kbd>, or <kbd>⌘</kbd>-click | <kbd>F12</kbd>, or <kbd>Ctrl</kbd>-click |
| Find references | <kbd>⇧F12</kbd> | <kbd>Shift+F12</kbd> |
| Rename everywhere | <kbd>F2</kbd> | <kbd>F2</kbd> |
| Quick fixes and refactorings | <kbd>⌘.</kbd> | <kbd>Ctrl+.</kbd> |
| Format the file | <kbd>⇧⌥F</kbd> | <kbd>Shift+Alt+F</kbd> |

**Quick fixes** (<kbd>⌘.</kbd>) offer what rust-analyzer and clippy suggest for the code under the cursor: import a name, fill in a `match`, add a missing method, extract a variable or function, inline, change visibility, and fix what clippy flags. **Code › Format** runs rustfmt; **Code › Turn On Format on Save** does it every time you save.

## Keys

| | macOS | Windows and Linux |
|---|---|---|
| Undo, redo | <kbd>⌘Z</kbd>, <kbd>⇧⌘Z</kbd> | <kbd>Ctrl+Z</kbd>, <kbd>Ctrl+Shift+Z</kbd> or <kbd>Ctrl+Y</kbd> |
| Select all | <kbd>⌘A</kbd> | <kbd>Ctrl+A</kbd> |
| Comment or uncomment lines | <kbd>⌘/</kbd> | <kbd>Ctrl+/</kbd> |
| Indent, outdent | <kbd>⌘]</kbd>, <kbd>⌘[</kbd> (or <kbd>Tab</kbd>, <kbd>⇧Tab</kbd> on a selection) | <kbd>Ctrl+]</kbd>, <kbd>Ctrl+[</kbd> |
| Find | <kbd>⌘F</kbd> | <kbd>Ctrl+F</kbd> |
| Find and replace | <kbd>⌥⌘F</kbd> | <kbd>Ctrl+H</kbd> |
| Next, previous match | <kbd>⌘G</kbd>, <kbd>⇧⌘G</kbd> (or <kbd>F3</kbd>) | <kbd>F3</kbd>, <kbd>Shift+F3</kbd> |
| Select the next match of the selection (another cursor) | <kbd>⌘D</kbd> | <kbd>Ctrl+D</kbd> |
| Add a cursor above or below | <kbd>⌥⌘↑</kbd>, <kbd>⌥⌘↓</kbd> | <kbd>Ctrl+Alt+↑</kbd>, <kbd>Ctrl+Alt+↓</kbd> |
| Add a cursor where you click | <kbd>⌥</kbd>-click | <kbd>Alt</kbd>-click |
| Start, end of line | <kbd>⌘←</kbd>, <kbd>⌘→</kbd> | <kbd>Home</kbd>, <kbd>End</kbd> |
| Start, end of file | <kbd>⌘↑</kbd>, <kbd>⌘↓</kbd> | <kbd>Ctrl+Home</kbd>, <kbd>Ctrl+End</kbd> |
| Word left, right | <kbd>⌥←</kbd>, <kbd>⌥→</kbd> | <kbd>Ctrl+←</kbd>, <kbd>Ctrl+→</kbd> |

**Find** matches case, whole words or a regular expression, replaces one or all, and can turn every match into a cursor.

## Files

Files save with <kbd>⌘S</kbd> (**File › Save**) or <kbd>⌥⌘S</kbd> (**Save All**). A file changed on disk by another program reloads by itself, unless you have unsaved changes in it. Quitting asks about anything unsaved.

## rust-analyzer

rust-analyzer starts when you open a Rust file and stops a minute and a half after the last one closes, so a project you're only designing costs no memory for it. The status bar shows its state (*indexing*, *ready*). **Tools › Restart rust-analyzer** starts it afresh if it ever seems stuck.
