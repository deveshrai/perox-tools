//! Notifications: a message from the app in the system's own notification area, which
//! stays there after the app's window is gone or hidden.
//!
//! ```ignore
//! perox_ui::notify::show("Download finished", "report.pdf is in Downloads.")?;
//! ```
//!
//! - Windows: the notification centre (a toast in the corner), under the program's name.
//! - macOS: Notification Center. The first one asks the user to allow them.
//! - Linux: the desktop's notification service (freedesktop, over D-Bus).
//! - Android: the notification shade; the first one asks the user to allow them
//!   (`POST_NOTIFICATIONS`, which the packager declares). Tapping it brings the app back.

/// Shows a notification. An error when the system has no way to show one (no
/// notification service on Linux) or the user has turned them off for the app.
pub fn show(title: &str, text: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use std::sync::atomic::{AtomicI32, Ordering};
        static NEXT: AtomicI32 = AtomicI32::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        match crate::android_native::notify(id, title, text)? {
            true => Ok(()),
            false => Err("notifications are turned off for this app".into()),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let mut n = notify_rust::Notification::new();
        n.summary(title).body(text).appname(&app_name());
        #[cfg(target_os = "macos")]
        macos_app();
        #[cfg(windows)]
        n.app_id(&windows_app_id());
        n.show().map(|_| ()).map_err(|e| e.to_string())
    }
}

/// The app's name as notifications show it: the program's file name.
#[cfg(not(target_os = "android"))]
fn app_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "App".into())
}

/// Windows shows a notification as coming from an app ID with a registered name (else
/// it's PowerShell's, notify-rust's default). The app registers its own, for this user,
/// under `HKCU\Software\Classes\AppUserModelId`, as unpackaged apps do.
#[cfg(windows)]
#[allow(unsafe_code)]
fn windows_app_id() -> String {
    use std::sync::OnceLock;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, REG_SZ, RegCloseKey, RegCreateKeyW, RegSetValueExW,
    };
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        let name = app_name();
        let id: String = format!("PeroxIDE.App.{name}")
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let path = wide(&format!("Software\\Classes\\AppUserModelId\\{id}"));
        let mut key: HKEY = std::ptr::null_mut();
        // SAFETY: NUL-terminated UTF-16 strings, and the key is closed after use.
        unsafe {
            if RegCreateKeyW(HKEY_CURRENT_USER, path.as_ptr(), &mut key) == 0 {
                let value = wide(&name);
                let label = wide("DisplayName");
                RegSetValueExW(
                    key,
                    label.as_ptr(),
                    0,
                    REG_SZ,
                    value.as_ptr().cast(),
                    (value.len() * 2) as u32,
                );
                RegCloseKey(key);
            }
        }
        id
    })
    .clone()
}

/// macOS shows a notification as coming from an app bundle: the app's own when it runs
/// packaged (a .app), else (while developing, `cargo run`) Terminal's.
#[cfg(target_os = "macos")]
fn macos_app() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let id = bundle_id().unwrap_or_else(|| "com.apple.Terminal".into());
        let _ = notify_rust::set_application(&id);
    });
}

/// The bundle identifier from `Contents/Info.plist`, when the program is inside a .app.
#[cfg(target_os = "macos")]
fn bundle_id() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let contents = exe.parent()?.parent()?;
    let plist = std::fs::read_to_string(contents.join("Info.plist")).ok()?;
    let at = plist.find("<key>CFBundleIdentifier</key>")?;
    let rest = &plist[at..];
    let start = rest.find("<string>")? + "<string>".len();
    let end = rest[start..].find("</string>")?;
    Some(rest[start..start + end].trim().to_owned())
}
