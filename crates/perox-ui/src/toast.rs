//! Toasts: a short message that shows for a moment near the bottom of the window and
//! goes by itself. Nothing to answer, nothing to click, the app carries on.
//!
//! ```ignore
//! perox_ui::toast::show(&ui, "Saved");
//! perox_ui::toast::show_long(&ui, "Couldn't reach the server; showing the last forecast.");
//! ```
//!
//! On Android it's the system's own toast. On Windows, macOS and Linux (which have none)
//! it's a small window of its own over the bottom of the app's window, in the inverse of
//! the system's colours like Android's. A new toast replaces the one showing.
//! (On Wayland, where apps can't place their windows, it goes where the desktop puts it.)
use slint::ComponentHandle;

/// About two seconds.
pub fn show(parent: &impl ComponentHandle, text: &str) {
    show_for(parent, text, false);
}

/// About four seconds, for something longer to read.
pub fn show_long(parent: &impl ComponentHandle, text: &str) {
    show_for(parent, text, true);
}

fn show_for(parent: &impl ComponentHandle, text: &str, longer: bool) {
    #[cfg(target_os = "android")]
    {
        let _ = parent;
        if let Err(e) = crate::android_native::toast(text, longer) {
            crate::android::log(&format!("couldn't show a toast: {e}"));
        }
    }
    #[cfg(not(target_os = "android"))]
    desktop::show(parent.window(), text, longer);
}

#[cfg(not(target_os = "android"))]
mod desktop {
    use slint::{ComponentHandle, PhysicalPosition, Timer, TimerMode};
    use std::cell::RefCell;
    use std::time::Duration;

    slint::slint! {
        #[edition = "1.19"]
        import { Palette } from "std-widgets.slint";
        export component ToastWindow inherits Window {
            in property <string> text;
            // Windows: the window can't be see-through there, so the box fills it and
            // the system rounds the window's corners (as its own flyouts are).
            in property <bool> square;
            out property <length> want-width: box.preferred-width;
            out property <length> want-height: box.preferred-height;
            no-frame: true;
            always-on-top: true;
            background: transparent;
            title: "";
            box := Rectangle {
                border-radius: root.square ? 0px : min(self.height / 2, 22px);
                background: Palette.color-scheme == ColorScheme.dark ? #e3e3e3f2 : #313131f2;
                HorizontalLayout {
                    padding-left: 20px;
                    padding-right: 20px;
                    padding-top: 12px;
                    padding-bottom: 12px;
                    Text {
                        text: root.text;
                        max-width: 440px;
                        wrap: word-wrap;
                        font-size: 14px;
                        color: Palette.color-scheme == ColorScheme.dark ? #1f1f1f : #f2f2f2;
                        vertical-alignment: center;
                        horizontal-alignment: center;
                    }
                }
            }
        }
    }

    thread_local! {
        /// The toast showing, and the timer that hides it.
        static SHOWING: RefCell<Option<(ToastWindow, Timer)>> = const { RefCell::new(None) };
    }

    pub fn show(parent: &slint::Window, text: &str, longer: bool) {
        SHOWING.with(|s| {
            let mut s = s.borrow_mut();
            let toast = match s.take() {
                Some((t, _)) => t,
                None => match ToastWindow::new() {
                    Ok(t) => t,
                    Err(_) => return,
                },
            };
            toast.set_text(text.into());
            toast.set_square(cfg!(windows));
            // Bottom centre of the app's window, a little above its edge.
            let scale = parent.scale_factor();
            let (w, h) = (
                toast.get_want_width() * scale,
                toast.get_want_height() * scale,
            );
            toast
                .window()
                .set_size(slint::PhysicalSize::new(w.ceil() as u32, h.ceil() as u32));
            let at = parent.position();
            let size = parent.size();
            toast.window().set_position(PhysicalPosition::new(
                at.x + (size.width as i32 - w as i32) / 2,
                at.y + size.height as i32 - h as i32 - (56.0 * scale) as i32,
            ));
            let _ = toast.show();
            #[cfg(windows)]
            round_corners(toast.window());
            let timer = Timer::default();
            timer.start(
                TimerMode::SingleShot,
                Duration::from_millis(if longer { 4000 } else { 2200 }),
                || {
                    // Hidden but kept (with this timer, not dropped from inside its own
                    // callback): the next toast reuses the window.
                    SHOWING.with(|s| {
                        if let Some((t, _)) = s.borrow().as_ref() {
                            let _ = t.hide();
                        }
                    });
                },
            );
            *s = Some((toast, timer));
        });
    }

    /// Asks Windows 11 to round the window's corners (Windows 10 keeps them square).
    #[cfg(windows)]
    #[allow(unsafe_code)]
    fn round_corners(window: &slint::Window) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows_sys::Win32::Graphics::Dwm::{
            DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
        };
        let handle = window.window_handle();
        let Ok(h) = handle.window_handle() else {
            return;
        };
        if let RawWindowHandle::Win32(w) = h.as_raw() {
            let round = DWMWCP_ROUND;
            // SAFETY: a live window of this process, and a value of the attribute's type.
            unsafe {
                DwmSetWindowAttribute(
                    w.hwnd.get() as _,
                    DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    (&raw const round).cast(),
                    size_of_val(&round) as u32,
                );
            }
        }
    }
}
