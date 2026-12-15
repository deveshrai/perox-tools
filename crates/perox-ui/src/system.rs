//! Handing things to the system: a file opened in the app the user has for it, a web
//! page or `mailto:` link in theirs, a document printed.
//!
//! ```ignore
//! perox_ui::system::open("https://example.com")?;
//! perox_ui::system::open(&pdf_path)?;          // in the PDF viewer
//! perox_ui::system::reveal(&pdf_path)?;        // its folder, with it selected
//! perox_ui::system::print(&pdf_path)?;         // the system's print dialog
//! ```
//!
//! On Android, `open` and `share` hand a file of the app's own folders (or a
//! `content://` URI from [`crate::files::save_to_downloads`]) to another app, `reveal`
//! shows the Downloads list, and `print` isn't available yet (it says so).

use std::path::Path;

#[cfg_attr(target_os = "android", allow(dead_code))]
fn spawn(cmd: &str, args: &[&std::ffi::OsStr]) -> Result<(), String> {
    std::process::Command::new(cmd)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{cmd}: {e}"))
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn shell_execute(verb: &str, target: &std::ffi::OsStr) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (verb, target) = (wide(verb.as_ref()), wide(target));
    // SW_SHOWNORMAL. Above 32 is success.
    // SAFETY: both strings are NUL-terminated UTF-16 that outlive the call.
    let r = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    if r as usize > 32 {
        Ok(())
    } else {
        Err(format!(
            "the system couldn't {} it (error {})",
            String::from_utf16_lossy(&verb[..verb.len() - 1]),
            r as usize
        ))
    }
}

/// Opens a file in the app the system has for its kind, or a URL (`https:`, `mailto:`)
/// in the browser or mail program.
pub fn open(target: impl AsRef<std::ffi::OsStr>) -> Result<(), String> {
    let t = target.as_ref();
    #[cfg(target_os = "macos")]
    let r = spawn("open", &[t]);
    #[cfg(windows)]
    let r = shell_execute("open", t);
    #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
    let r = spawn("xdg-open", &[t]);
    #[cfg(target_os = "android")]
    let r = crate::android_native::view(&t.to_string_lossy());
    r
}

/// Offers a file to other apps: Android's share sheet (send it by mail, a chat, save it
/// to a cloud drive), with `title` over it. A desktop has no share sheet: it shows the
/// file in its folder instead ([`reveal`]).
pub fn share(target: impl AsRef<std::ffi::OsStr>, title: &str) -> Result<(), String> {
    let t = target.as_ref();
    #[cfg(target_os = "android")]
    let r = crate::android_native::share(&t.to_string_lossy(), title);
    #[cfg(not(target_os = "android"))]
    let r = {
        let _ = title;
        reveal(Path::new(t))
    };
    r
}

/// Shows the file in the system's file manager, selected where it can be. (Android:
/// the Downloads list.)
pub fn reveal(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let r = spawn("open", &["-R".as_ref(), path.as_os_str()]);
    #[cfg(windows)]
    let r = {
        let mut arg = std::ffi::OsString::from("/select,");
        arg.push(path.as_os_str());
        spawn("explorer.exe", &[&arg])
    };
    #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
    let r = spawn("xdg-open", &[path.parent().unwrap_or(path).as_os_str()]);
    // Android has no folder view to select a file in: the Downloads list, where
    // files::save_to_downloads puts them.
    #[cfg(target_os = "android")]
    let r = {
        let _ = path;
        crate::android_native::show_downloads()
    };
    r
}

/// Prints a document (a PDF, a picture): the system's print dialog where it has one, so
/// the user picks the printer and copies.
///
/// - macOS: Preview's print dialog.
/// - Windows: the app registered to print that kind of file (for a PDF, usually Edge).
/// - Linux: straight to the default printer (`lp`).
pub fn print(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("{} isn't there", path.display()));
    }
    #[cfg(target_os = "macos")]
    let r = {
        let p = path
            .to_string_lossy()
            .replace('\\', "\\\\")
            .replace('"', "\\\"");
        let script = format!(
            "tell application \"Preview\"\nactivate\nprint POSIX file \"{p}\" with print dialog\nend tell"
        );
        spawn("osascript", &["-e".as_ref(), script.as_ref()])
    };
    #[cfg(windows)]
    let r = shell_execute("print", path.as_os_str());
    #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
    let r = spawn("lp", &[path.as_os_str()]);
    #[cfg(target_os = "android")]
    let r = Err("printing isn't available on Android yet".into());
    r
}
