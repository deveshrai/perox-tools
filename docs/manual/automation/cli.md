# Command line

| Command | Does |
|---|---|
| `peroxide` | Opens PeroxIDE |
| `peroxide <folder or file>` | Opens PeroxIDE with that project (a Cargo package or workspace), or the project a file is in |
| `peroxide --new-app <folder> [--template <id>]` | Makes an app from a template and exits, without a window. Prints the path of the file to open first |

Templates are `empty`, `starter` (the default), `responsive`, `document`, `records`, `dashboard`, `drawing`, `folder-report` and `console`.

```console
$ peroxide --new-app ~/Projects/notes --template document
/Users/ada/Projects/notes/ui/main_window.slint
```

On macOS, `peroxide` is inside the app: `/Applications/PeroxIDE.app/Contents/MacOS/peroxide`. On Linux it's on the PATH; on Windows, in the folder PeroxIDE was installed in.

## Environment

| Variable | Means |
|---|---|
| `PEROXIDE_CONFIG_DIR` | Keep settings in this folder instead of the usual one: a separate PeroxIDE, for testing or for an agent |
| `PEROXIDE_NO_INTRO` | Skip the opening animation |
| `PEROXIDE_TOOLCHAIN` | Use the Rust toolchain in this folder (with `bin/cargo` in it) instead of the one PeroxIDE brings |
| `PEROXIDE_RA_OPTIONS` | JSON merged into rust-analyzer's settings |

For apps:

| Variable | Means |
|---|---|
| `PEROX_SNAPSHOT`, `PEROX_SNAPSHOT_DELAY`, `PEROX_SNAPSHOT_QUIT` | Save a picture of the app's first window; see [snapshot](../api/snapshot.md) |
| `PEROX_MACOS_SIGN_IDENTITY`, `PEROX_MACOS_NOTARY_PROFILE` | Sign and notarise macOS packages; see [Packaging](../guide/packaging.md#signing) |
| `PEROX_APPIMAGETOOL` | Where `appimagetool` is, for AppImages |
