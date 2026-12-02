//! Android: the activity (kept for the window's insets).

use eframe::egui;
use winit::platform::android::activity::AndroidApp;

static APP: std::sync::OnceLock<AndroidApp> = std::sync::OnceLock::new();

pub fn set_app(app: &AndroidApp) {
    let _ = APP.set(app.clone());
}

/// The strips the system bars (and in desktop windowing, the caption bar) cover, in
/// points: `(top, bottom)`. Android draws the app's surface under them. Asked of the
/// activity's window through JNI, twice a second (it changes on rotation, on a resize,
/// when the keyboard or bars show).
pub fn insets(ctx: &egui::Context) -> (f32, f32) {
    use std::sync::Mutex;
    static LAST: Mutex<Option<(std::time::Instant, (i32, i32))>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let px = match *last {
        Some((at, px)) if at.elapsed() < std::time::Duration::from_millis(500) => px,
        _ => {
            let px = system_insets().unwrap_or((0, 0));
            if last.map(|(_, p)| p) != Some(px) {
                log::info!("system bar insets {px:?} px");
            }
            *last = Some((std::time::Instant::now(), px));
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
            px
        }
    };
    let ppp = ctx.pixels_per_point();
    (px.0 as f32 / ppp, px.1 as f32 / ppp)
}

/// `window.decorView.rootWindowInsets`' system-window top and bottom, in pixels.
#[allow(unsafe_code)]
fn system_insets() -> Option<(i32, i32)> {
    use jni::objects::JObject;
    use jni::{jni_sig, jni_str};
    let app = APP.get()?;
    // SAFETY: the activity's VM and activity pointers, valid while the app runs.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<Option<(i32, i32)>> {
        // SAFETY: a global reference held by the activity glue.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let window = env
            .call_method(
                &activity,
                jni_str!("getWindow"),
                jni_sig!("()Landroid/view/Window;"),
                &[],
            )?
            .l()?;
        let decor = env
            .call_method(
                &window,
                jni_str!("getDecorView"),
                jni_sig!("()Landroid/view/View;"),
                &[],
            )?
            .l()?;
        let insets = env
            .call_method(
                &decor,
                jni_str!("getRootWindowInsets"),
                jni_sig!("()Landroid/view/WindowInsets;"),
                &[],
            )?
            .l()?;
        if insets.is_null() {
            return Ok(None);
        }
        let top = env
            .call_method(
                &insets,
                jni_str!("getSystemWindowInsetTop"),
                jni_sig!("()I"),
                &[],
            )?
            .i()?;
        let bottom = env
            .call_method(
                &insets,
                jni_str!("getSystemWindowInsetBottom"),
                jni_sig!("()I"),
                &[],
            )?
            .i()?;
        std::mem::forget(activity);
        Ok(Some((top, bottom)))
    })
    .ok()
    .flatten()
}

/// Empty panels over the system bars, so nothing is drawn under them.
pub fn reserve_system_bars(ui: &mut egui::Ui) {
    let (top, bottom) = insets(ui.ctx());
    let none = egui::Frame::NONE.fill(ui.visuals().panel_fill);
    if top > 0.0 {
        egui::Panel::top("android-status-bar")
            .exact_size(top)
            .frame(none)
            .show_separator_line(false)
            .show(ui, |_| {});
    }
    if bottom > 0.0 {
        egui::Panel::bottom("android-navigation-bar")
            .exact_size(bottom)
            .frame(none)
            .show_separator_line(false)
            .show(ui, |_| {});
    }
}
