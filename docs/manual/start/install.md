# Install PeroxIDE

PeroxIDE is free, for macOS, Windows and Linux. The download includes Rust (the compiler, cargo, the standard library, rustfmt, clippy and rust-analyzer), a debugger and the libraries new apps build with, so your first build doesn't download anything.

**[Download PeroxIDE](https://deveshrai.github.io/perox-tools/download/)**

| System | Needs | Download |
|---|---|---|
| macOS | Apple silicon (M1 or later), macOS 12 or later | `.dmg` |
| Windows | Windows 10 (1809) or later, 64-bit | `.msi` installer, or a `.zip` |
| Linux | Ubuntu 22.04, Debian 12 or later, x86-64 | `.deb` |

## macOS

1. Open the `.dmg` and drag **PeroxIDE** to **Applications**.
2. The first time, right-click PeroxIDE in Applications and choose **Open**, then **Open** again. Preview releases aren't notarised by Apple yet, so macOS asks once.

## Windows

Run the `.msi` and follow the installer. PeroxIDE is in the Start menu afterwards. With the `.zip`, unzip it anywhere and run `peroxide.exe`.

## Linux

```console
$ sudo apt install ./peroxide_*.deb
```

Or open the `.deb` in your software centre. PeroxIDE is in your applications menu, and `peroxide` starts it from a terminal.

## Set Up

Rust needs a few things only the operating system can supply: a linker and the system's C libraries, and on Linux the libraries windows and fonts use. The first time PeroxIDE opens, it checks for them. If something is missing, the **Set Up** window opens:

| System | What Set Up installs |
|---|---|
| macOS | Apple's Command Line Tools |
| Windows | Microsoft's C++ Build Tools |
| Linux | A C compiler, and Slint's window and font libraries (through `apt`) |

Press **Install What's Missing**. It uses the system's own installer, which asks for your permission. You can open Set Up again at any time from **Tools › Set Up…**.

## Check it works

**File › New App…**, pick **Starter**, choose a folder and press **Run**. A window with a text field and a button opens. [Your first app](first-app.md) walks through it.

## Uninstall

Delete the app (macOS: drag it from Applications to the Bin; Windows: **Settings › Apps**; Linux: `sudo apt remove peroxide`). Settings are in your user folder: `~/Library/Application Support/dev.PeroxIDE.PeroxIDE` on macOS, `%APPDATA%\PeroxIDE\PeroxIDE\config` on Windows, `~/.config/peroxide` on Linux.
