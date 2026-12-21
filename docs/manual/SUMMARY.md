# PeroxIDE Manual

The pages in order, under section headings. `@elements` and `@commands` add the generated
reference pages under that entry; `@shortcuts` appends the generated tables to its page.
Build with `cargo run -p perox-manual -- OUT_DIR`.

## Start
- [Welcome](index.md)
- [Install PeroxIDE](start/install.md)
- [Your first app](start/first-app.md)
- [Templates](start/templates.md)

## Walkthroughs

- [Walkthroughs](walkthroughs/index.md)
  - [Tip Splitter](walkthroughs/tip-splitter.md)
  - [Reading List](walkthroughs/reading-list.md)
  - [3D Shape Studio](walkthroughs/viewer.md)
  - [Console: Dupe Finder](walkthroughs/dupe-finder.md)
  - [Console: CSV Peek](walkthroughs/csv-peek.md)
  - [Console: Tidy Folder](walkthroughs/tidy-folder.md)

## The IDE
- [A tour](ide/tour.md)
- [The editor](ide/editor.md)
- [The designer](ide/designer.md)
- [Run, debug and test](ide/run-debug-test.md)
- [Source control](ide/source-control.md)
- [Settings](ide/settings.md)
- [Keyboard shortcuts](ide/shortcuts.md) @shortcuts
- [Performance](ide/performance.md)

## Building apps
- [How an app is made](guide/project.md)
- [Windows and code](guide/code.md)
- [Layouts and placement](guide/layouts.md)
- [Responsive apps](guide/responsive.md)
- [Dialogs and message boxes](guide/dialogs.md)
- [Opening and saving files](guide/files.md)
- [Slow work in the background](guide/background.md)
- [Drawing in Rust](guide/drawing.md)
- [Data and SQLite](guide/data.md)
- [Menus, actions and toolbars](guide/menus.md)
- [Images and fonts](guide/resources.md)
- [Styles and dark mode](guide/styles.md)
- [Translations](guide/translations.md)
- [Components and inherited forms](guide/components.md)
- [Timers](guide/timers.md)
- [Testing your app](guide/testing.md)
- [Console programs](guide/console.md)
- [Packaging and shipping](guide/packaging.md)

## UI elements
- [Element reference](elements/index.md) @elements

## API reference
- [perox_ui](api/index.md)
- [Generated code](api/generated.md)
- [msgbox](api/msgbox.md)
- [toast](api/toast.md)
- [notify](api/notify.md)
- [files](api/files.md)
- [dialog](api/dialog.md)
- [background](api/background.md)
- [canvas](api/canvas.md)
- [data](api/data.md)
- [snapshot](api/snapshot.md)
- [audio](api/audio.md)
- [pdf](api/pdf.md)
- [system](api/system.md)
- [clipboard](api/clipboard.md)
- [view3d](api/view3d.md)
- [perox_slint::build](api/build.md)
- [Project files](api/config.md)

## Automation
- [Using the MCP server](automation/mcp.md)
- [Command reference](automation/commands.md) @commands
- [Command line](automation/cli.md)

## Help
- [Troubleshooting](help/troubleshooting.md)
- [Glossary](help/glossary.md)
