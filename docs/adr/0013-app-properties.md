# 0013. App Properties: one place for an app's identity on every platform

- **Status:** Accepted
- **Date:** 2026-12-04

## Context
An app made in PeroxIDE is packaged for Windows (MSI), macOS (`.app`, `.dmg`), Linux
(`.deb`, and a folder install) and Android (APK). Each packager already reads the app's
details from `Cargo.toml` (`[package]` and `[package.metadata.peroxide]`), and Build ›
App Details… edits them. Still, every app looks the same once installed:

- No sample or template has an icon, and nothing makes one, so every app shows the
  platform's blank icon (Android's robot, an empty square on the desktops).
- A running app's window and taskbar icon is never set, even when the app has one.
- On Windows only the installer's shortcut gets the icon; the `.exe` file has none.
- Some details people expect aren't there (copyright, a category for app lists), and
  there's no way to give one platform a different value (a macOS bundle id that
  differs from the Android package id, say).
- App Details is a small dialog under Build, easy to miss.

## Decision
1. **App Properties is a project page,** a tab in the editor area like a source file,
   opened from the Explorer's project row, Build › App Properties… and the
   `project.properties` command. Sections: General (name, version, description,
   publisher, copyright, category), Icon, then Windows, macOS, Linux and Android, each
   showing what that platform will use and any value set only for it. It replaces the
   App Details dialog; `project.details` and `project.set_details` keep working.
2. **`Cargo.toml` stays the store.** Cargo's own fields stay Cargo's (`name`, `version`,
   `description`); everything else is in `[package.metadata.peroxide]`, with a table per
   platform (`.windows`, `.macos`, `.linux`, `.android`) for values only that platform
   uses or overrides. One file, which travels with the crate and diffs cleanly.
3. **An icon is a square SVG or PNG** (`icon = "ui/images/app-icon.svg"`; SVG preferred).
   One renderer (resvg) makes every size each platform wants: `.ico` (16-256), `.icns`
   (16-1024), the Linux hicolor PNGs and the APK's launcher icon. No `sips`/`iconutil`.
4. **No icon means a generated one.** When a project has no icon, PeroxIDE writes
   `ui/images/app-icon.svg`: the app name's first letter, drawn as a path (no font
   needed to show it), on a colour taken from the name. New projects get one at
   creation; App Properties offers "Replace…" and "Generate again".
5. **The running app shows its icon.** App Properties sets `icon:` on the main form's
   `Window` (through perox-slint, as the designer edits any property), so Run shows it
   in the title bar, taskbar and dock, on every platform.
6. **The Windows `.exe` carries the icon,** written into its resources when packaging.
7. **The showcase samples get drawn icons** (SVG), so they show the feature off.

## Consequences
- Packaging no longer needs macOS's `sips`/`iconutil`; the same code makes every
  platform's icon on any host, Android included.
- `ui/images/app-icon.svg` becomes a convention that the designer, packagers and
  templates share; an `icon` key overrides it.
- The window icon lives in the form, so changing the icon in App Properties edits the
  form; editing the form by hand to point elsewhere is allowed and App Properties shows
  it.
- Old projects keep working: a missing key means what it meant before.
