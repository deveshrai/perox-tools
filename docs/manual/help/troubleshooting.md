# Troubleshooting

## Installing and starting

| What you see | Do this |
|---|---|
| macOS: *"PeroxIDE can't be opened because Apple cannot check it"* | Right-click PeroxIDE in Applications, choose **Open**, then **Open** again. Preview releases aren't notarised yet |
| Windows: *"Windows protected your PC"* | **More info**, then **Run anyway**. Preview releases aren't signed yet |
| The **Set Up** window opens | Something Rust needs from the system is missing. Press **Install What's Missing** |
| Linux: windows are blank or fonts are missing in your app | **Tools › Set Up…** installs Slint's window and font libraries |

## Building

| What you see | Do this |
|---|---|
| *linker `cc` not found* (Linux), *link.exe not found* (Windows), *xcrun: error* (macOS) | The system's linker is missing: **Tools › Set Up…** |
| The first build of an app is slow | It's compiling Slint and the other libraries, once. Later apps share them |
| Every build is slow on Windows | Antivirus scanning the build folder is the usual cause: exclude your projects folder and the cargo folder from scanning |
| *Slint compile error in ui/…* | A `.slint` file has an error: Problems shows the file and line. The designer refuses edits that would cause one, so it was probably a hand edit |
| An app made outside PeroxIDE won't build offline | Its dependencies aren't in the cache yet; build it once with the network |

## The editor

| What you see | Do this |
|---|---|
| No completion, or errors that are already fixed | rust-analyzer may still be indexing (see the status bar). If it seems stuck, **Tools › Restart rust-analyzer** |
| rust-analyzer uses a lot of memory | It's working out every type in your project and its libraries. Closing the Rust files stops it 90 seconds later |
| A file changed outside PeroxIDE doesn't update | It does, unless it has unsaved changes in PeroxIDE: save or close it first |

## The designer

| What you see | Do this |
|---|---|
| An edit is refused | It would stop the form compiling; the message says why. Fix it in **Source**, or undo |
| A component from the project isn't in the palette | It must be exported from its file, and not be a window. Save the file |
| The canvas looks different from the running app | Check the **Preview in** style matches the app's, and light or dark |

## Running and debugging

| What you see | Do this |
|---|---|
| A console program can't read what I type | Run it with **Run**, which starts it in the Terminal panel; Output can't take input |
| Breakpoints aren't hit | Make sure it's a debug build (**Debug**, not Run with `--release`), and the line has code on it |
| The app's window doesn't appear | Look in **Output** for a panic or an error |

If something's wrong that isn't here, please [open an issue](https://github.com/deveshrai/perox-tools/issues) with what you did and what you saw.
