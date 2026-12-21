# Packaging and shipping

**Build › Package App…** makes a release build of the app and the installers for the system you're on. They're in `target/peroxide/package/`.

| System | Window app | Console program |
|---|---|---|
| macOS | `.app` and `.dmg` | `.zip` of the program |
| Linux | `.deb`, and an AppImage if `appimagetool` is installed | `.deb` and `.zip` |
| Windows | `.msi` if WiX is installed, and a `.zip` | `.msi` that puts the program on the PATH, and a `.zip` |

Each system's packages are made on that system: build on a Mac for macOS, on Linux for Linux, on Windows for Windows. A CI service with all three (GitHub Actions, say) can make them all on every release.

## App Properties: the app's name, icon and the rest

**Build › App Properties…** opens a page beside the editors with everything every system's package uses: the name people see, version, description, publisher, copyright, category, identifier and icon, then what only Windows, macOS, Linux or Android use (the macOS bundle id and oldest version; the Android package id, version code and permissions). **Save** writes them into `Cargo.toml`:

```toml
[package]
name = "greeter"
version = "1.2.0"
description = "Greets people by name."

[package.metadata.peroxide]
display-name = "Greeter"
identifier = "com.example.greeter"
publisher = "Example Ltd"
copyright = "© 2026 Example Ltd"
category = "productivity"
```

Only what you chose is written: a value PeroxIDE would work out anyway (the name from the package name, say) stays out of the file.

### The icon

The icon is a square SVG (best: sharp at every size) or a PNG of 512 px or more, at `ui/images/app-icon.svg` unless `icon = "..."` names another file. PeroxIDE makes every size each system needs from it: the `.ico` and the `.exe`'s own icon on Windows, the `.icns` on macOS, the menu icons on Linux and the launcher icon on Android. It's also the main window's icon (`icon:` on the main form's `Window`, set when you save), so the running app shows it in its title bar and taskbar.

A new app gets an icon made from its name (its first letter on a colour from the name); **Make from the Name** does the same for an older app, and **Choose…** takes your own. An app with no icon at all is packaged with one made from its name.

On Windows the `.exe` also carries the name, version, publisher and copyright, as its Details tab shows them. The `identifier` must be unique to your app and stay the same from one version to the next. Every key is described in [Project files](../api/config.md#package-metadata-peroxide).

## Shipping files with the app

Slint already puts the windows' images and fonts inside the program. For other files (help pages, a starter database, sample documents), list them as resources:

```toml
[package.metadata.peroxide.resources]
help = "data/help"
sample.db = "data/sample.db"
```

Each is shipped under its name: in `Contents/Resources` on macOS, in `/usr/lib/<package>` on Linux, and beside the program on Windows and in a `.zip`. The app finds them relative to itself:

```rust
{{#include ../../../examples/manual-samples/src/resources_samples.rs:find}}
```

To make files before packaging (generate data, download a model), name a command to run first:

```toml
[package.metadata.peroxide]
before-package = ["cargo", "run", "--release", "-p", "make-data"]
```

## Signing

Unsigned apps run, after the system asks once. To sign:

| System | How |
|---|---|
| macOS | Set `PEROX_MACOS_SIGN_IDENTITY` to your Developer ID certificate's name (`Developer ID Application: Example Ltd (ABCDE12345)`). Set `PEROX_MACOS_NOTARY_PROFILE` to a `notarytool` keychain profile as well, and the `.dmg` is notarised and stapled |
| Windows | Sign the `.msi` with `signtool` after packaging |
| Linux | `.deb` files are usually signed by the repository that serves them |

Without a signing identity, a macOS app is signed ad hoc, which Apple silicon needs to run it at all.

## Tools it needs

| Package | Needs |
|---|---|
| `.dmg` | Nothing: macOS has `hdiutil` |
| `.msi` | [WiX](https://wixtoolset.org) 4 or later (`dotnet tool install --global wix`) |
| AppImage | [appimagetool](https://github.com/AppImage/appimagetool) on the PATH, or named by `PEROX_APPIMAGETOOL` |

## Licences

`perox_ui` and the code PeroxIDE writes are MIT or Apache-2.0, so your app can use any licence. Slint has its own licences: its free licence for desktop apps asks you to credit Slint, which the templates' About dialog (`AboutSlint`) does. Check [Slint's licensing](https://slint.dev/pricing) for your case.
