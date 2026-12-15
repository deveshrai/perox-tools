//! The runtime PeroxIDE apps use on top of [Slint](https://slint.dev) (ADR 0011).
//!
//! - [`include_ui!`]: the Slint components compiled by `build.rs`, plus a
//!   `<Name>Handlers` trait and `connect` for each (see `perox_slint::codegen`).
//! - [`msgbox`]: native message boxes (information, warning, error, OK/Cancel, Yes/No).
//! - [`toast`]: a short message that shows for a moment and goes.
//! - [`notify`]: a notification in the system's notification area.
//! - [`files`]: the system's Open and Save dialogs.
//! - [`dialog`]: show a `.slint` `Dialog` over a window and get the button that closed it.
//! - [`background`]: slow work on another thread, with progress shown in the window.
//! - [`canvas`]: drawing in Rust (tiny-skia) for the designer's Canvas.
//! - [`snapshot`]: a picture of the running window (`PEROX_SNAPSHOT=<file.png>`).
//! - [`demo`]: recording the running app for tutorial videos (`PEROX_DEMO_DIR`).
//! - [`data`]: tables as list and table models; SQLite queries (feature `sqlite`).
//!
//! ```ignore
//! perox_ui::include_ui!();
//!
//! struct App;
//! impl MainWindowHandlers for App {
//!     fn save_clicked(&mut self, ui: &MainWindow) {
//!         if perox_ui::msgbox::confirm(ui, "Save", "Overwrite the file?") {
//!             // …
//!         }
//!     }
//! }
//!
//! fn main() -> Result<(), slint::PlatformError> {
//!     let ui = MainWindow::new()?;
//!     ui.connect(App);
//!     ui.run()
//! }
//! ```

#[cfg(target_os = "android")]
mod android_native;
#[cfg(feature = "audio")]
pub mod audio;
pub mod background;
pub mod canvas;
pub mod clipboard;
pub mod data;
pub mod demo;
pub mod dialog;
pub mod files;
pub mod msgbox;
pub mod notify;
pub mod pdf;
pub mod snapshot;
pub mod system;
pub mod toast;
pub mod view3d;

pub use dialog::DialogResult;
/// The image crate perox-ui uses (pictures for PDFs, the 3D view, the canvas): the same
/// version, so apps needn't pin their own.
pub use image;
pub use slint;

/// Brings in the UI compiled by `perox_slint::build::compile` in `build.rs`: every
/// exported component (`MainWindow`, …) and its `MainWindowHandlers` trait.
#[macro_export]
macro_rules! include_ui {
    () => {
        /// Generated from the `.slint` files; don't edit.
        #[allow(missing_debug_implementations, clippy::all)]
        mod generated_ui {
            slint::include_modules!();
            include!(concat!(env!("OUT_DIR"), "/perox_handlers.rs"));
        }
        pub use generated_ui::*;

        /// The app is also a library (Android starts it as one): this makes `main`, and
        /// everything it uses, reachable from the library, as the program's own.
        #[doc(hidden)]
        #[allow(dead_code, clippy::main_recursion)]
        pub fn __perox_main() {
            let _ = main();
        }

        /// Android starts the app here (NativeActivity): Slint takes the activity, then
        /// the app's own `main` runs as on a desktop. (Apps made on Android depend on
        /// Slint with `backend-android-activity-06` there.)
        #[cfg(target_os = "android")]
        #[unsafe(no_mangle)]
        #[allow(clippy::main_recursion)]
        fn android_main(app: slint::android::AndroidApp) {
            // Android drops stderr: panics and errors go to its log (adb logcat).
            $crate::android::log_panics();
            if let Some(dir) = app.internal_data_path() {
                $crate::android::set_files_dir(dir);
            }
            // The Java VM and the activity, for the system's message boxes, toasts and
            // notifications (ndk-context only has the Application).
            let for_ui = app.clone();
            $crate::android::set_activity(move || (for_ui.vm_as_ptr(), for_ui.activity_as_ptr()));
            // While a message box waits, input Android still sends to the app's window
            // (a shortcut's key-ups) is answered, or Android says the app isn't responding.
            let for_input = app.clone();
            $crate::android::set_input_answer(move || {
                if let Ok(mut events) = for_input.input_events_iter() {
                    while events.next(|_| slint::android::android_activity::InputStatus::Handled) {}
                }
            });
            if let Err(e) = slint::android::init(app) {
                $crate::android::log(&format!("couldn't start Slint on Android: {e}"));
                return;
            }
            if let Err(e) = $crate::android::Ended::ended(main()) {
                $crate::android::log(&format!("the app stopped with an error: {e}"));
            }
        }
    };
}

/// Where an app keeps its own files (a database, settings), created if needed:
/// `~/Library/Application Support/<app>` on macOS, `%APPDATA%\\<app>` on Windows,
/// `$XDG_DATA_HOME/<app>` (or `~/.local/share/<app>`) on Linux, and the app's private
/// storage on Android (where `app` isn't needed: each app has its own).
///
/// ```ignore
/// let db = perox_ui::data::Database::open(&format!(
///     "sqlite:{}", perox_ui::data_dir("Expense Tracker").join("expenses.db").display()))?;
/// ```
pub fn data_dir(app: &str) -> std::path::PathBuf {
    let dir = platform_data_dir(app);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn platform_data_dir(app: &str) -> std::path::PathBuf {
    use std::path::PathBuf;
    let env = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let home = env("HOME")
        .or_else(|| env("USERPROFILE"))
        .unwrap_or_else(std::env::temp_dir);
    #[cfg(target_os = "android")]
    if let Some(d) = android::files_dir() {
        return d;
    }
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support").join(app)
    } else if cfg!(windows) {
        env("APPDATA").unwrap_or(home).join(app)
    } else {
        env("XDG_DATA_HOME")
            .unwrap_or_else(|| home.join(".local/share"))
            .join(app)
    }
}

/// Android support for apps (used by [`include_ui!`]).
#[cfg(target_os = "android")]
#[doc(hidden)]
pub mod android {
    use std::ffi::CString;

    #[allow(unsafe_code)]
    unsafe extern "C" {
        fn __android_log_write(
            prio: i32,
            tag: *const std::ffi::c_char,
            text: *const std::ffi::c_char,
        ) -> i32;
    }

    /// A line in Android's log, under the app's tag (`PeroxApp`), as an error.
    #[allow(unsafe_code)]
    pub fn log(msg: &str) {
        let (Ok(tag), Ok(text)) = (
            CString::new("PeroxApp"),
            CString::new(msg.replace('\0', "")),
        ) else {
            return;
        };
        // SAFETY: two valid C strings; liblog is part of every Android app.
        unsafe {
            __android_log_write(6, tag.as_ptr(), text.as_ptr());
        }
    }

    static FILES_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

    /// The app's private files folder (`/data/user/0/<package>/files`), from Android.
    pub fn set_files_dir(dir: std::path::PathBuf) {
        let _ = FILES_DIR.set(dir);
    }

    pub fn files_dir() -> Option<std::path::PathBuf> {
        FILES_DIR.get().cloned()
    }

    type Handles = Box<dyn Fn() -> (*mut std::ffi::c_void, *mut std::ffi::c_void) + Send + Sync>;
    static ACTIVITY: std::sync::OnceLock<Handles> = std::sync::OnceLock::new();

    /// How to get the Java VM and the app's activity (both JNI pointers), from
    /// android-activity's `AndroidApp` ([`include_ui!`] sets it).
    pub fn set_activity(
        f: impl Fn() -> (*mut std::ffi::c_void, *mut std::ffi::c_void) + Send + Sync + 'static,
    ) {
        let _ = ACTIVITY.set(Box::new(f));
    }

    /// The Java VM and the activity, if the app was started by [`include_ui!`].
    pub(crate) fn activity() -> Option<(*mut std::ffi::c_void, *mut std::ffi::c_void)> {
        ACTIVITY.get().map(|f| f())
    }

    static INPUT: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();

    /// How to answer (and drop) the input waiting for the app's window, on the app's
    /// main thread ([`include_ui!`] sets it).
    pub fn set_input_answer(f: impl Fn() + Send + Sync + 'static) {
        let _ = INPUT.set(Box::new(f));
    }

    /// Answers the input waiting for the app's window (while a message box is up).
    pub(crate) fn answer_input() {
        if let Some(f) = INPUT.get() {
            f();
        }
    }

    /// Panics go to the log too, with where they happened.
    pub fn log_panics() {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            log(&format!("panic: {info}"));
            previous(info);
        }));
    }

    /// What `main` returned, as an error if it was one.
    pub trait Ended {
        fn ended(self) -> Result<(), String>;
    }
    impl Ended for () {
        fn ended(self) -> Result<(), String> {
            Ok(())
        }
    }
    impl<E: std::fmt::Display> Ended for Result<(), E> {
        fn ended(self) -> Result<(), String> {
            self.map_err(|e| e.to_string())
        }
    }
}
