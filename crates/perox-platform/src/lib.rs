//! What differs between the systems PeroxIDE runs on, in one place.
//!
//! The same code runs on macOS, Windows, Linux and Android. Where they behave
//! differently (the keyboard's main modifier, how programs are named and run, which
//! file flags mean anything, what the shell is) the code asks here by name, instead of
//! checking the OS itself. Each answer says why, so the difference is documented once.
//! The IDE also reports these facts to agents and tests (`app.platform`), so they know
//! what to expect on the system they're driving.

use std::path::Path;

/// The system this build runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    MacOs,
    Windows,
    Linux,
    Android,
    Ios,
    Other,
}

impl Os {
    pub const fn current() -> Os {
        if cfg!(target_os = "macos") {
            Os::MacOs
        } else if cfg!(target_os = "windows") {
            Os::Windows
        } else if cfg!(target_os = "android") {
            Os::Android
        } else if cfg!(target_os = "linux") {
            Os::Linux
        } else if cfg!(target_os = "ios") {
            Os::Ios
        } else {
            Os::Other
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Os::MacOs => "macos",
            Os::Windows => "windows",
            Os::Linux => "linux",
            Os::Android => "android",
            Os::Ios => "ios",
            Os::Other => "other",
        }
    }

    /// Apple's systems (the ⌘ key, app bundles, Apple's toolchain).
    pub const fn is_apple(self) -> bool {
        matches!(self, Os::MacOs | Os::Ios)
    }
}

/// This system.
pub const OS: Os = Os::current();

// --- Programs ---

/// What executables end in: `.exe` on Windows, nothing elsewhere.
pub const EXE_SUFFIX: &str = if cfg!(windows) { ".exe" } else { "" };

/// A program's file name: `cargo` -> `cargo.exe` on Windows.
pub fn exe(name: &str) -> String {
    format!("{name}{EXE_SUFFIX}")
}

/// Whether the IDE is a program it can start again for a helper job
/// (`peroxide --absolute-cargo-messages …`). Not on Android: there it's a library inside
/// the app, and its "executable" is Android's app_process, which aborts when run
/// like that. Helpers come with the toolchain instead (`perox-cargo-paths`).
pub const IDE_IS_A_PROGRAM: bool = !matches!(OS, Os::Android | Os::Ios);

/// Whether the app gets no frames while another app is in front. On Android a
/// backgrounded activity isn't drawn, so work that waits for the next frame (agents'
/// calls) waits until PeroxIDE is back; on desktops a window behind others still runs.
pub const NO_FRAMES_IN_BACKGROUND: bool = matches!(OS, Os::Android | Os::Ios);

/// A shared library's file name: `lldb` -> `liblldb.so` (Linux, Android),
/// `liblldb.dylib` (macOS), `lldb.dll` (Windows).
pub fn dylib(name: &str) -> String {
    match OS {
        Os::Windows => format!("{name}.dll"),
        Os::MacOs | Os::Ios => format!("lib{name}.dylib"),
        _ => format!("lib{name}.so"),
    }
}

/// Whether a file's executable bit decides if it can run (Unix-likes, Android
/// included). On Windows the name does (`.exe`), and the bit means nothing.
pub const EXECUTABLE_BIT_MATTERS: bool = cfg!(unix);

/// Whether the system offers file dialogs that give real paths. Android's give content
/// URIs, which a compiler can't open: PeroxIDE draws its own there.
pub const NATIVE_FILE_DIALOGS: bool = !matches!(OS, Os::Android | Os::Ios);

// --- The shell ---

/// The shell the terminal starts and commands are typed into.
pub fn shell() -> &'static str {
    match OS {
        Os::Windows => "powershell.exe",
        // Android's own (mksh); there's no /bin/sh.
        Os::Android => "/system/bin/sh",
        _ => "/bin/sh",
    }
}

/// Between two commands on one line, running the second only if the first worked:
/// `&&` (POSIX shells); `;` in PowerShell 5, which has no `&&`.
pub const AND_THEN: &str = if cfg!(windows) { "; " } else { " && " };

/// The variable that holds the user's home folder.
pub const HOME_VAR: &str = if cfg!(windows) { "USERPROFILE" } else { "HOME" };

// --- Files ---

/// Whether file names differ only by case are the same file, as the system is usually
/// set up (macOS: APFS is case-insensitive by default; Windows: NTFS; Linux and
/// Android: case-sensitive). A guess about the default, not a promise about a disk.
pub const CASE_INSENSITIVE_FILES: bool = matches!(OS, Os::MacOs | Os::Windows | Os::Ios);

/// Hidden files: a name starting with `.` on every system; Windows also has a hidden
/// attribute, which this doesn't read (dot files are what projects use).
pub fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

/// Whether "read-only" is a real refusal for the file's owner. On Unix-likes (Android
/// included) the owner can still delete or rename a read-only file, and a directory's
/// permissions decide that; on Windows the read-only attribute also blocks deleting.
pub const READONLY_BLOCKS_DELETE: bool = cfg!(windows);

// --- The keyboard ---

/// The modifier shortcuts use: ⌘ on Apple systems; Ctrl elsewhere (Android tablets with
/// keyboards too, as Chromebooks).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    Command,
    Control,
}

pub const MODIFIER: Modifier = if Os::current().is_apple() {
    Modifier::Command
} else {
    Modifier::Control
};

/// How the modifier is shown in menus: `⌘` or `Ctrl+`.
pub const fn modifier_label() -> &'static str {
    match MODIFIER {
        Modifier::Command => "⌘",
        Modifier::Control => "Ctrl+",
    }
}

/// Whether Ctrl+C in the terminal could mean Copy: where Ctrl is the shortcut key,
/// Copy (Ctrl+Shift+C or the menu) and interrupt (Ctrl+C) must be told apart.
pub const CTRL_IS_SHORTCUT_KEY: bool = matches!(MODIFIER, Modifier::Control);

/// The facts, by name, for agents and tests (`app.platform`).
pub fn facts() -> Vec<(&'static str, String)> {
    vec![
        ("os", OS.name().into()),
        ("exe_suffix", EXE_SUFFIX.into()),
        ("shell", shell().into()),
        ("and_then", AND_THEN.trim().into()),
        ("home_var", HOME_VAR.into()),
        ("modifier", modifier_label().into()),
        ("native_file_dialogs", NATIVE_FILE_DIALOGS.to_string()),
        ("executable_bit_matters", EXECUTABLE_BIT_MATTERS.to_string()),
        ("readonly_blocks_delete", READONLY_BLOCKS_DELETE.to_string()),
        ("case_insensitive_files", CASE_INSENSITIVE_FILES.to_string()),
        ("dylib_example", dylib("lldb")),
        ("ide_is_a_program", IDE_IS_A_PROGRAM.to_string()),
        (
            "no_frames_in_background",
            NO_FRAMES_IN_BACKGROUND.to_string(),
        ),
    ]
}

/// A [`std::process::Command`] for a program the IDE runs in the background (cargo,
/// rustc, git, rust-analyzer, the debugger): its output is piped, so it gets no window.
/// On Windows the installed IDE is a windowed (GUI) program with no console, and each
/// console program it starts would otherwise open a console window of its own.
///
/// On Android an app can't start a program from its own data folder, where the
/// toolchain and everything a build makes live; `LD_PRELOAD`'s libperox_exec.so starts
/// those through the system linker (android/exec/perox_exec.c). The IDE's own process
/// doesn't have it loaded, so a program that isn't the system's starts through the
/// system shell, whose `exec` has it.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    #[cfg(target_os = "android")]
    if !is_system_program(program.as_ref()) {
        let mut cmd = std::process::Command::new("/system/bin/sh");
        cmd.arg("-c").arg("exec \"$0\" \"$@\"").arg(program);
        return cmd;
    }
    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW.
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

/// Android's own programs (`/system/bin/sh`, `am`, `pm`): these the IDE may start itself.
/// A bare name counts as the system's only if no folder before the system's on the PATH
/// has it (PeroxIDE's toolchain comes first).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn is_system_program(program: &std::ffi::OsStr) -> bool {
    let system = |p: &std::path::Path| {
        [
            "/system/",
            "/apex/",
            "/vendor/",
            "/product/",
            "/odm/",
            "/system_ext/",
        ]
        .iter()
        .any(|root| p.starts_with(root))
    };
    let p = std::path::Path::new(program);
    if p.components().count() > 1 {
        return system(p);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|dir| dir.join(p))
        .find(|f| f.is_file())
        .is_some_and(|f| system(&f))
}

/// Whether `WAYLAND_DISPLAY` names a socket that isn't there while X11 (`DISPLAY`) is
/// set: then the window should open through X11. It happens under WSLg with systemd
/// (`/run/user/<id>` is remade without WSLg's link to its socket) and with a variable
/// left over from another session; winit would try Wayland, fail ("no compositor") and
/// not open a window at all.
pub fn wayland_is_stale() -> bool {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    wayland_socket_missing(
        var("WAYLAND_DISPLAY").as_deref(),
        var("XDG_RUNTIME_DIR").as_deref(),
        var("DISPLAY").is_some(),
        |p| p.exists(),
    )
}

fn wayland_socket_missing(
    wayland: Option<&std::ffi::OsStr>,
    runtime_dir: Option<&std::ffi::OsStr>,
    x11: bool,
    exists: impl Fn(&Path) -> bool,
) -> bool {
    let Some(name) = wayland else {
        return false;
    };
    if !x11 {
        // Nothing else to use: let Wayland report its own error.
        return false;
    }
    // An absolute WAYLAND_DISPLAY is the socket itself; otherwise it's in the runtime dir.
    let socket = Path::new(name);
    let socket = if socket.is_absolute() {
        socket.to_path_buf()
    } else {
        match runtime_dir {
            Some(dir) => Path::new(dir).join(name),
            None => return true,
        }
    };
    !exists(&socket)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_androids_own_programs_start_directly() {
        use std::ffi::OsStr;
        assert!(is_system_program(OsStr::new("/system/bin/sh")));
        assert!(is_system_program(OsStr::new(
            "/apex/com.android.runtime/bin/linker64"
        )));
        assert!(!is_system_program(OsStr::new(
            "/data/user/0/dev.perox.peroxide/files/toolchain/bin/cargo"
        )));
        assert!(!is_system_program(OsStr::new("./target/debug/app")));
        assert!(!is_system_program(OsStr::new("no-such-program-anywhere")));
    }

    // Wayland is Linux; "/run/user/…" isn't an absolute path on Windows.
    #[cfg(unix)]
    #[test]
    fn a_missing_wayland_socket_falls_back_to_x11() {
        use std::ffi::OsStr;
        let there = |p: &Path| p == Path::new("/run/user/1000/wayland-0");
        let w = Some(OsStr::new("wayland-0"));
        let run = Some(OsStr::new("/run/user/1000"));
        let wslg = Some(OsStr::new("/mnt/wslg/runtime-dir"));
        assert!(!wayland_socket_missing(w, run, true, there));
        assert!(wayland_socket_missing(w, wslg, true, there));
        // No X11 to fall back on, or no Wayland asked for: leave it alone.
        assert!(!wayland_socket_missing(w, wslg, false, there));
        assert!(!wayland_socket_missing(None, run, true, there));
        let abs = Some(OsStr::new("/run/user/1000/wayland-0"));
        assert!(!wayland_socket_missing(abs, None, true, there));
    }

    #[test]
    fn names_follow_the_system() {
        assert_eq!(exe("cargo").ends_with(".exe"), cfg!(windows));
        assert!(dylib("x").contains('x'));
        assert_eq!(MODIFIER == Modifier::Command, cfg!(target_os = "macos"));
        assert!(is_hidden(Path::new("/p/.git")));
        assert!(!is_hidden(Path::new("/p/src")));
        assert_eq!(facts()[0].1, OS.name());
    }
}
