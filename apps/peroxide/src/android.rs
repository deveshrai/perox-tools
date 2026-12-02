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

/// The shell's startup file (`$ENV`, read by Android's mksh when interactive): a prompt
/// showing the folder, and a greeting naming what's on the PATH. Rewritten at each start,
/// so a new PeroxIDE brings a new one.
pub fn write_shell_startup(home: &std::path::Path) {
    let rc = r#"# PeroxIDE's terminal (rewritten when PeroxIDE starts).
# No `!` in PS1: mksh reads it as the history number.
PS1='$(p="${PWD#$HOME}"; [ "$p" = "$PWD" ] || p="~$p"; echo "$p") \$ '
alias ls='ls --color=auto'
alias ll='ls -la'
if [ -z "$PEROX_GREETED" ]; then
  export PEROX_GREETED=1
  echo "PeroxIDE terminal: Android's shell, with PeroxIDE's tools on the PATH."
  for t in cargo rustc rustfmt rust-analyzer; do
    command -v $t >/dev/null 2>&1 && printf '  %s\n' "$($t --version 2>/dev/null | head -1)"
  done
fi
"#;
    let _ = crate::atomic::write(&home.join(".shrc"), rc.as_bytes());
}

// --- The bundle: the toolchain, SDK and crates the APK carries ---

use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

/// Where unpacking is: 0 not started, 1 unpacking, 2 ready, 3 failed.
static STATE: AtomicU8 = AtomicU8::new(0);
static DONE: AtomicU64 = AtomicU64::new(0);
static TOTAL: AtomicU64 = AtomicU64::new(0);
static FAILURE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

const PREFIX: &str = "assets/bundle/";

/// The APK's path (`Context.getPackageCodePath()`).
#[allow(unsafe_code)]
fn apk_path() -> Option<std::path::PathBuf> {
    use jni::objects::{JObject, JString};
    use jni::{jni_sig, jni_str};
    let app = APP.get()?;
    // SAFETY: the activity's VM and activity pointers, valid while the app runs.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<Option<std::path::PathBuf>> {
        // SAFETY: a global reference held by the activity glue.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let path = env
            .call_method(
                &activity,
                jni_str!("getPackageCodePath"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let path = JString::cast_local(env, path)?;
        let s = path.try_to_string(env)?;
        Ok(Some(s.into()))
    })
    .ok()
    .flatten()
}

/// Unpacks the bundle into `home` in the background when the APK is new or updated
/// (a stamp records which APK it came from). Ready at once when it's current.
pub fn unpack_bundle(home: &std::path::Path) {
    let home = home.to_owned();
    std::thread::Builder::new()
        .name("unpack bundle".into())
        .spawn(move || {
            let r = unpack(&home);
            match r {
                Ok(()) => STATE.store(2, Ordering::Relaxed),
                Err(e) => {
                    log::error!("unpacking the bundle: {e}");
                    *FAILURE.lock().unwrap_or_else(|e| e.into_inner()) = e;
                    STATE.store(3, Ordering::Relaxed);
                }
            }
        })
        .ok();
}

fn unpack(home: &std::path::Path) -> Result<(), String> {
    let apk = apk_path().ok_or("couldn't find the APK")?;
    let meta = std::fs::metadata(&apk).map_err(|e| e.to_string())?;
    let stamp_text = format!(
        "{} {}",
        meta.len(),
        meta.modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs())
    );
    let stamp = home.join(".bundle-stamp");
    if std::fs::read_to_string(&stamp).is_ok_and(|s| s == stamp_text) {
        log::info!("bundle current");
        return Ok(());
    }
    let file = std::fs::File::open(&apk).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut tops = std::collections::BTreeSet::new();
    let mut total = 0;
    for i in 0..zip.len() {
        let e = zip.by_index_raw(i).map_err(|e| e.to_string())?;
        let name = e.name().map_err(|e| e.to_string())?.into_owned();
        if let Some(rest) = name.strip_prefix(PREFIX) {
            total += e.size();
            if let Some(top) = rest.split('/').next().filter(|t| !t.is_empty()) {
                tops.insert(top.to_owned());
            }
        }
    }
    if tops.is_empty() {
        return Err("this APK carries no toolchain".into());
    }
    TOTAL.store(total, Ordering::Relaxed);
    STATE.store(1, Ordering::Relaxed);
    log::info!("unpacking {} MB: {tops:?}", total >> 20);
    let _ = std::fs::remove_file(&stamp);
    for t in &tops {
        let _ = std::fs::remove_dir_all(home.join(t));
    }
    let started = std::time::Instant::now();
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = e.name().map_err(|e| e.to_string())?.into_owned();
        let Some(rest) = name.strip_prefix(PREFIX).map(str::to_owned) else {
            continue;
        };
        // Only plain relative paths.
        if rest
            .split('/')
            .any(|c| c == ".." || c.is_empty() && !rest.ends_with('/'))
        {
            continue;
        }
        let out = home.join(&rest);
        if e.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut f = std::fs::File::create(&out).map_err(|e| format!("{rest}: {e}"))?;
        std::io::copy(&mut e, &mut f).map_err(|e| format!("{rest}: {e}"))?;
        if let Some(mode) = e.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(mode & 0o777));
        }
        DONE.fetch_add(e.size(), Ordering::Relaxed);
    }
    std::fs::write(&stamp, stamp_text).map_err(|e| e.to_string())?;
    log::info!("unpacked in {:.1} s", started.elapsed().as_secs_f32());
    Ok(())
}

/// While the bundle unpacks (or if it failed): a window saying so, over the IDE.
pub fn bundle_progress(ctx: &egui::Context) {
    let state = STATE.load(Ordering::Relaxed);
    if state != 1 && state != 3 {
        return;
    }
    egui::Window::new("Setting up PeroxIDE")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            if state == 3 {
                ui.label("The Rust toolchain couldn't be unpacked:");
                ui.label(FAILURE.lock().map(|f| f.clone()).unwrap_or_default());
                return;
            }
            let (done, total) = (DONE.load(Ordering::Relaxed), TOTAL.load(Ordering::Relaxed));
            ui.label("Unpacking the Rust toolchain and the crates new apps use. This happens once, after installing or updating PeroxIDE.");
            ui.add(
                egui::ProgressBar::new(done as f32 / total.max(1) as f32)
                    .text(format!("{} of {} MB", done >> 20, total >> 20)),
            );
        });
    ctx.request_repaint_after(std::time::Duration::from_millis(200));
}

/// `true` once, on the first call after the bundle is unpacked and current: the IDE
/// then runs its Set Up checks (before that, the toolchain isn't there to find).
pub fn bundle_became_ready() -> bool {
    static SEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    STATE.load(Ordering::Relaxed) == 2 && !SEEN.swap(true, Ordering::Relaxed)
}

// --- Running an app: package it as an APK here, then Android's installer ---

/// After Run's build of an app's library: packages it (on a thread) into
/// `files/apks/<app>.apk`, signed with this device's key, and opens Android's installer
/// for it. Progress and the result go where Package App's do (build.status, Output).
pub fn install_built(s: &mut crate::commands::AppState, ok: bool) {
    let Some(info) = s.build.install_after.take() else {
        return;
    };
    if !ok {
        return;
    }
    let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
        return;
    };
    let lib = info.name.replace('-', "_");
    // cargo copies the library into the project's target/ (the build itself is shared).
    let so = info
        .project
        .join("target/debug")
        .join(format!("lib{lib}.so"));
    let (tx, rx) = std::sync::mpsc::channel();
    s.build.packaging = Some(rx);
    s.build.packaged = None;
    s.build.output.push(String::new());
    s.build.output.push(format!(
        "── installing {} on this device ──",
        info.display_name
    ));
    s.status = "Packaging for Android…".into();
    let ctx = s.ctx.clone();
    std::thread::spawn(move || {
        let r = package_and_install(&home, &info, &lib, &so, &|line| {
            let _ = tx.send(Ok(line.to_owned()));
            ctx.request_repaint();
        });
        let _ = tx.send(Err(r.map(|p| vec![p])));
        ctx.request_repaint();
    });
}

fn package_and_install(
    home: &std::path::Path,
    info: &perox_package::AppInfo,
    lib: &str,
    so: &std::path::Path,
    log: &dyn Fn(&str),
) -> Result<std::path::PathBuf, String> {
    use perox_package::apk::{ApkSpec, apksig::Identity, build};
    if !so.is_file() {
        return Err(format!(
            "{} wasn't built: does Cargo.toml have Android's [lib] section (apps made on Android do)?",
            so.display()
        ));
    }
    // One key for every app this device builds: an update installs over the last
    // version only when both were signed with the same key.
    let key_path = home.join(".config/peroxide/android-apps.key");
    if !key_path.is_file() {
        let _ = std::fs::create_dir_all(key_path.parent().unwrap_or(home));
        crate::atomic::write_private(&key_path, &Identity::new_secret())
            .map_err(|e| format!("couldn't make a signing key: {e}"))?;
        log("Made this device's signing key for apps (.config/peroxide/android-apps.key).");
    }
    let secret = std::fs::read(&key_path).map_err(|e| e.to_string())?;
    let id = Identity::from_secret(&secret, "PeroxIDE apps")?;
    let package = format!("dev.perox.app.{lib}");
    let spec = ApkSpec {
        package: package.clone(),
        label: info.display_name.clone(),
        version_code: 1,
        version_name: info.version.clone(),
        min_sdk: 30,
        target_sdk: 35,
        lib_name: lib.into(),
        libs: vec![("arm64-v8a".into(), so.to_owned())],
        files: vec![],
        trees: vec![],
        debuggable: true,
        permissions: vec![],
        dex: None,
        providers: vec![],
    };
    let dir = home.join("apks");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let apk = dir.join(format!("{lib}.apk"));
    log(&format!("Packaging {} ({package})…", info.display_name));
    let t = std::time::Instant::now();
    build(&spec, &id, &apk)?;
    let mb = std::fs::metadata(&apk).map_or(0, |m| m.len() >> 20);
    log(&format!(
        "{} ({mb} MB) in {:.1} s",
        apk.display(),
        t.elapsed().as_secs_f32()
    ));
    open_installer(&format!("{lib}.apk"))
        .map_err(|e| format!("couldn't open Android's installer: {e}"))?;
    log("Android's installer is open: Install, then Open.");
    Ok(apk)
}

/// Opens Android's installer on `files/apks/<name>` (served by ApkProvider).
#[allow(unsafe_code)]
fn open_installer(name: &str) -> Result<(), String> {
    use jni::objects::{JObject, JValue};
    use jni::{jni_sig, jni_str};
    let app = APP.get().ok_or("no activity")?;
    // SAFETY: the activity's VM and activity pointers, valid while the app runs.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: a global reference held by the activity glue.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let s = env.new_string(format!("content://dev.perox.peroxide.apks/{name}"))?;
        let uri = env
            .call_static_method(
                jni_str!("android/net/Uri"),
                jni_str!("parse"),
                jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[JValue::Object(&s)],
            )?
            .l()?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&action)],
        )?;
        let mime = env.new_string("application/vnd.android.package-archive")?;
        env.call_method(
            &intent,
            jni_str!("setDataAndType"),
            jni_sig!("(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;"),
            &[JValue::Object(&uri), JValue::Object(&mime)],
        )?;
        // FLAG_GRANT_READ_URI_PERMISSION | FLAG_ACTIVITY_NEW_TASK
        env.call_method(
            &intent,
            jni_str!("addFlags"),
            jni_sig!("(I)Landroid/content/Intent;"),
            &[JValue::Int(0x0000_0001 | 0x1000_0000)],
        )?;
        env.call_method(
            &activity,
            jni_str!("startActivity"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    })
    .map_err(|e| e.to_string())
}
