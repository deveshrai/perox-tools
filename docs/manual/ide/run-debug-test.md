# Run, debug and test

## Building and running

| Command | macOS | Windows and Linux | Does |
|---|---|---|---|
| **Run** | <kbd>⌘R</kbd> | <kbd>Ctrl+R</kbd> | Builds and starts the app |
| **Build** | <kbd>⌘B</kbd> | <kbd>Ctrl+B</kbd> | Builds without starting it |
| **Check** | <kbd>⇧⌘K</kbd> | <kbd>Ctrl+Shift+K</kbd> | Compiles to find errors, without making a program: the fastest |
| **Test** | <kbd>⇧⌘T</kbd> | <kbd>Ctrl+Shift+T</kbd> | Runs every test |
| **Stop** | | | Stops what's running |

A window app's output (`println!`, panics) appears in **Output**. A console program starts in the **Terminal** panel instead, where you can type to it (see [Console programs](../guide/console.md)).

Errors from the build go to **Problems**, with the file and line; click one to go there. The **Build** menu also has **Clippy** (lint the whole project), **Apply Clippy Fixes**, **Format Project** and **Check Formatting**.

Builds use the Rust that came with PeroxIDE, whatever else is installed.

## Debugging

**Debug** (<kbd>F5</kbd>) builds the app and starts it under the debugger.

![The debugger, stopped at a breakpoint](../../screenshots/debugger.png)

| | Key | |
|---|---|---|
| Set or clear a breakpoint | <kbd>F9</kbd>, or click the gutter | |
| Continue | <kbd>F5</kbd> | Runs to the next breakpoint |
| Step over | <kbd>F10</kbd> | The next line, without going into calls |
| Step into | <kbd>F11</kbd> | Into the call on this line |
| Step out | <kbd>⇧F11</kbd> | Back to the caller |
| Pause | | Stops wherever it is |
| Stop | <kbd>⇧F5</kbd> | Ends the program |

While stopped, the **Debug** panel shows the **call stack** (click a frame to see its code and variables), **variables** (`String`, `Vec`, `HashMap` and the like shown as their contents), **watches** (expressions you add, worked out at each stop) and **breakpoints**. The **Debug Console** evaluates an expression in the current frame. A panic stops the program where it happened.

Breakpoints are kept with the project. The debugger is lldb-dap, which comes with PeroxIDE.

## Tests

**View › Test Explorer** lists every test in the project, by crate and module.

![The Test Explorer, with a failing test](../../screenshots/test-explorer.png)

- **Run All**, **Run Failed**, or the run button beside a module or a single test.
- A failed test shows its output and the assertion that failed; click it to go to the test.
- **Debug** beside a test runs just that one under the debugger.

See [Testing your app](../guide/testing.md) for writing tests for a window app.

## Packaging

**Build › Package App…** makes a release build and the installers for the system you're on. See [Packaging and shipping](../guide/packaging.md).
