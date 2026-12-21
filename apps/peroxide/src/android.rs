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

/// `dev.perox.peroxide.Insets.get(activity)`: the top and bottom strips in pixels, the
/// caption bar asked for by type (see Insets.java). What each source said goes to the
/// log when it changes.
#[allow(unsafe_code)]
fn system_insets() -> Option<(i32, i32)> {
    use jni::objects::{JIntArray, JObject, JString, JValue};
    use jni::{jni_sig, jni_str};
    use std::sync::Mutex;
    static SAID: Mutex<String> = Mutex::new(String::new());
    let app = APP.get()?;
    // SAFETY: the activity's VM and activity pointers, valid while the app runs.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<Option<(i32, i32)>> {
        // SAFETY: a global reference held by the activity glue.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let class = ide_class(env, &activity, "dev.perox.peroxide.Insets")?;
        let got = env
            .call_static_method(
                &class,
                jni_str!("get"),
                jni_sig!("(Landroid/app/Activity;)[I"),
                &[JValue::Object(&activity)],
            )?
            .l()?;
        let got = env.cast_local::<JIntArray>(got)?;
        let mut px = [0i32; 2];
        got.get_region(env, 0, &mut px)?;
        let said = env
            .call_static_method(
                &class,
                jni_str!("describe"),
                jni_sig!("(Landroid/app/Activity;)Ljava/lang/String;"),
                &[JValue::Object(&activity)],
            )?
            .l()?;
        let said: String = env.cast_local::<JString>(said)?.to_string();
        let mut last = SAID.lock().unwrap_or_else(|e| e.into_inner());
        if *last != said {
            log::info!("insets {px:?} px from {said}");
            *last = said;
        }
        Ok(Some((px[0], px[1])))
    })
    .ok()
    .flatten()
}

/// One of PeroxIDE's own Java classes (android/java), loaded through the activity's
/// class loader: a native thread's FindClass only sees the system's classes.
fn ide_class<'local>(
    env: &mut jni::Env<'local>,
    activity: &jni::objects::JObject,
    name: &str,
) -> jni::errors::Result<jni::objects::JClass<'local>> {
    use jni::objects::{JClass, JValue};
    use jni::{jni_sig, jni_str};
    let loader = env
        .call_method(
            activity,
            jni_str!("getClassLoader"),
            jni_sig!("()Ljava/lang/ClassLoader;"),
            &[],
        )?
        .l()?;
    let name = env.new_string(name)?;
    let class = env
        .call_method(
            &loader,
            jni_str!("loadClass"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
            &[JValue::Object(&name)],
        )?
        .l()?;
    env.cast_local::<JClass>(class)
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
/// The folder Android unpacked the APK's native libraries into (the one place an app may
/// start programs from): where libperoxide.so was loaded from.
pub fn native_lib_dir() -> Option<std::path::PathBuf> {
    let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
    maps.lines()
        .filter_map(|l| l.split_whitespace().nth(5))
        .find(|p| p.ends_with("/libperoxide.so"))
        .and_then(|p| {
            std::path::Path::new(p)
                .parent()
                .map(std::path::Path::to_path_buf)
        })
}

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

/// Why the toolchain can't be used yet (still unpacking, or unpacking failed); `None`
/// once it's ready. Builds and new apps check this, so they say so instead of failing
/// on a half-unpacked toolchain.
pub fn bundle_not_ready() -> Option<String> {
    match STATE.load(Ordering::Relaxed) {
        2 => None,
        3 => Some(format!(
            "PeroxIDE's Rust toolchain couldn't be unpacked: {}. Reinstall PeroxIDE.",
            FAILURE.lock().map(|f| f.clone()).unwrap_or_default()
        )),
        _ => {
            let (done, total) = (DONE.load(Ordering::Relaxed), TOTAL.load(Ordering::Relaxed));
            Some(format!(
                "PeroxIDE is still unpacking its Rust toolchain ({} of {} MB), which it does once after installing or updating. Try again when it's done.",
                done >> 20,
                total >> 20
            ))
        }
    }
}

/// `true` once, on the first call after the bundle is unpacked and current: the IDE
/// then runs its Set Up checks (before that, the toolchain isn't there to find).
pub fn bundle_became_ready() -> bool {
    static SEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    STATE.load(Ordering::Relaxed) == 2 && !SEEN.swap(true, Ordering::Relaxed)
}

// --- Running an app: package it as an APK here, then Android's installer ---

/// After Run's build of an app's library: packages it (on a thread) into
/// `files/apks/<app>.apk`, signed with this device's key, then installs it: with
/// Wireless debugging (installed and started, on this device or the one chosen in
/// Android Devices) when that's the setting, else (or if that fails) with Android's
/// installer. Progress and the result go where Package App's do (build.status, Output).
/// Where cargo put the app's library `lib`: `target/debug` of the app's folder `app`, or
/// of a folder above it (up to `root`, the project), as in a workspace; the newest if
/// several have one (an older build of the app on its own). The app's own when none has
/// it (the packager then says it wasn't built).
fn built_library(
    app: &std::path::Path,
    root: Option<&std::path::Path>,
    lib: &str,
) -> std::path::PathBuf {
    let in_dir = |d: &std::path::Path| d.join("target/debug").join(lib);
    app.ancestors()
        .take_while(|d| root.is_none_or(|r| d.starts_with(r)))
        .map(in_dir)
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p)))
        .max_by_key(|(t, _)| *t)
        .map_or_else(|| in_dir(app), |(_, p)| p)
}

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
    let lib = format!("lib{}.so", info.name.replace('-', "_"));
    // cargo copies the library into the target/ of the app's workspace (the build itself
    // is shared): the app's own folder, or one above it up to the project's.
    let root = s.project.as_ref().map(|p| p.root.clone());
    let so = built_library(&info.project, root.as_deref(), &lib);
    let (tx, rx) = std::sync::mpsc::channel();
    s.build.packaging = Some(rx);
    s.build.packaged = None;
    s.build.output.push(String::new());
    let on = match (&s.settings.android.install_with, &s.settings.android.device) {
        (crate::settings::InstallWith::Adb, Some(d)) => d.clone(),
        _ => "this device".into(),
    };
    s.build
        .output
        .push(format!("── installing {} on {on} ──", info.display_name));
    s.status = "Packaging for Android…".into();
    let ctx = s.ctx.clone();
    let android = s.settings.android.clone();
    std::thread::spawn(move || {
        let r = package_and_install(&home, &info, &android, &so, &|line| {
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
    android: &crate::settings::AndroidSettings,
    so: &std::path::Path,
    log: &dyn Fn(&str),
) -> Result<std::path::PathBuf, String> {
    let apk = perox_package::apk::package_app(info, so, &home.join("apks"), true, &mut |l| log(l))?;
    if android.install_with == crate::settings::InstallWith::Adb {
        log("Installing with Wireless debugging…");
        match crate::devices::install_and_start(
            &apk,
            &info.android.package,
            android.device.as_deref(),
        ) {
            Ok(said) => {
                log(&said);
                return Ok(apk);
            }
            // Signed with another key (another computer, an earlier PeroxIDE setup):
            // Android's installer refuses it the same way, so say what to do instead.
            Err(e) if e.contains("INSTALL_FAILED_UPDATE_INCOMPATIBLE") => {
                return Err(format!(
                    "{} is already installed, signed with a different key (built on another computer, or by an earlier PeroxIDE setup), so Android won't update it. Uninstall it (its data goes with it), then Run again.",
                    info.display_name
                ));
            }
            Err(e) => log(&format!(
                "Wireless debugging couldn't install it ({e}); Android's installer instead."
            )),
        }
    }
    let name = apk
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    open_installer(&name).map_err(|e| format!("couldn't open Android's installer: {e}"))?;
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
        // INSTALL_PACKAGE, not VIEW: only Android's installer takes it, where VIEW of an
        // APK also offers whatever else opens one (Termux, file managers) in a chooser.
        let action = env.new_string("android.intent.action.INSTALL_PACKAGE")?;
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
        // FLAG_GRANT_READ_URI_PERMISSION | FLAG_ACTIVITY_NEW_TASK | FLAG_ACTIVITY_CLEAR_TASK:
        // a fresh installer each time. Without CLEAR_TASK, a second Run of the same app
        // (the same request, the same APK's address) only brought the last install's
        // finished task to the front, and no installer showed.
        env.call_method(
            &intent,
            jni_str!("addFlags"),
            jni_sig!("(I)Landroid/content/Intent;"),
            &[JValue::Int(0x0000_0001 | 0x1000_0000 | 0x0000_8000)],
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

/// Android's trusted CA certificates as one PEM file (`.cache/ca-certificates.pem`),
/// written at each start (they change with system updates). Android keeps them one per
/// file, named by OpenSSL's old hash, which OpenSSL 3 no longer looks up, so a bundle
/// is what cargo's and git's curl can use. Only the PEM blocks: the files also hold a
/// text dump curl won't read.
pub fn ca_bundle(home: &std::path::Path) -> Option<std::path::PathBuf> {
    let dir = [
        "/apex/com.android.conscrypt/cacerts",
        "/system/etc/security/cacerts",
    ]
    .into_iter()
    .map(std::path::Path::new)
    .find(|d| d.is_dir())?;
    let mut pem = String::new();
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    names.sort();
    for p in names {
        let Ok(text) = std::fs::read_to_string(&p) else {
            continue;
        };
        let mut inside = false;
        for line in text.lines() {
            if line.starts_with("-----BEGIN CERTIFICATE-----") {
                inside = true;
            }
            if inside {
                pem.push_str(line);
                pem.push('\n');
            }
            if line.starts_with("-----END CERTIFICATE-----") {
                inside = false;
            }
        }
    }
    let out = home.join(".cache/ca-certificates.pem");
    let _ = std::fs::create_dir_all(out.parent()?);
    crate::atomic::write(&out, pem.as_bytes()).ok()?;
    Some(out)
}

/// Opens ExportActivity (android/java), which asks Android's picker where to save
/// `file` and copies it there.
#[allow(unsafe_code)]
pub fn export_file(file: &std::path::Path) -> Result<(), String> {
    use jni::objects::{JObject, JValue};
    use jni::{jni_sig, jni_str};
    let app = APP.get().ok_or("no activity")?;
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    // SAFETY: the activity's VM and activity pointers, valid while the app runs.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: a global reference held by the activity glue.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let intent = env.new_object(jni_str!("android/content/Intent"), jni_sig!("()V"), &[])?;
        let pkg = env.new_string("dev.perox.peroxide")?;
        let class = env.new_string("dev.perox.peroxide.ExportActivity")?;
        env.call_method(
            &intent,
            jni_str!("setClassName"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;"),
            &[JValue::Object(&pkg), JValue::Object(&class)],
        )?;
        for (k, v) in [
            ("path", file.to_string_lossy().into_owned()),
            ("name", name.clone()),
        ] {
            let k = env.new_string(k)?;
            let v = env.new_string(v)?;
            env.call_method(
                &intent,
                jni_str!("putExtra"),
                jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;"),
                &[JValue::Object(&k), JValue::Object(&v)],
            )?;
        }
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

/// Gives the mouse pointer the shape egui asked for this frame (winit leaves it an arrow
/// on Android). Only a change is sent; Java sets it on the UI thread.
pub fn pointer(ctx: &egui::Context) {
    use std::sync::atomic::{AtomicI32, Ordering};
    static LAST: AtomicI32 = AtomicI32::new(1000);
    let ty = pointer_type(ctx.output(|o| o.cursor_icon));
    if LAST.swap(ty, Ordering::Relaxed) != ty
        && let Err(e) = set_pointer(ty)
    {
        log::warn!("pointer shape {ty}: {e}");
    }
}

/// egui's cursor as an `android.view.PointerIcon` type.
fn pointer_type(icon: egui::CursorIcon) -> i32 {
    use egui::CursorIcon as C;
    match icon {
        C::None => 0,
        C::ContextMenu => 1001,
        C::PointingHand => 1002,
        C::Help => 1003,
        C::Wait | C::Progress => 1004,
        C::Cell => 1006,
        C::Crosshair => 1007,
        C::Text => 1008,
        C::VerticalText => 1009,
        C::Alias => 1010,
        C::Copy => 1011,
        C::NoDrop | C::NotAllowed => 1012,
        C::Move | C::AllScroll => 1013,
        C::ResizeHorizontal | C::ResizeColumn | C::ResizeEast | C::ResizeWest => 1014,
        C::ResizeVertical | C::ResizeRow | C::ResizeNorth | C::ResizeSouth => 1015,
        C::ResizeNwSe | C::ResizeNorthWest | C::ResizeSouthEast => 1016,
        C::ResizeNeSw | C::ResizeNorthEast | C::ResizeSouthWest => 1017,
        C::ZoomIn => 1018,
        C::ZoomOut => 1019,
        C::Grab => 1020,
        C::Grabbing => 1021,
        _ => 1000,
    }
}

/// `dev.perox.peroxide.Pointer.set(activity, type)`, loaded through the activity's class
/// loader (a native thread's FindClass only sees the system's classes).
#[allow(unsafe_code)]
fn set_pointer(ty: i32) -> Result<(), String> {
    use jni::objects::{JObject, JValue};
    use jni::{jni_sig, jni_str};
    let app = APP.get().ok_or("no activity")?;
    // SAFETY: the activity's VM and activity pointers, valid while the app runs.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: a global reference held by the activity glue.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let class = ide_class(env, &activity, "dev.perox.peroxide.Pointer")?;
        env.call_static_method(
            &class,
            jni_str!("set"),
            jni_sig!("(Landroid/app/Activity;I)V"),
            &[JValue::Object(&activity), JValue::Int(ty)],
        )?;
        Ok(())
    })
    .map_err(|e| e.to_string())
}

/// With `.perox-input-log` in PeroxIDE's folder: touch, pointer and key events go to
/// the log (`adb logcat -s PeroxIDE`), for finding out what a device sends.
pub fn log_input(raw: &egui::RawInput) {
    use std::sync::OnceLock;
    static ON: OnceLock<bool> = OnceLock::new();
    let on = *ON.get_or_init(|| {
        std::env::var_os("HOME")
            .is_some_and(|h| std::path::Path::new(&h).join(".perox-input-log").exists())
    });
    if !on {
        return;
    }
    for e in &raw.events {
        match e {
            egui::Event::Touch { .. }
            | egui::Event::PointerMoved(_)
            | egui::Event::PointerButton { .. }
            | egui::Event::PointerGone
            | egui::Event::MouseWheel { .. }
            | egui::Event::Key { .. } => log::info!("input {e:?}"),
            _ => {}
        }
    }
}

// --- Wireless debugging: devices found on the network (Nsd.java) ---

/// Starts looking for devices with Wireless debugging on (harmless if it already is).
#[allow(unsafe_code)]
pub fn nsd_start() -> Result<(), String> {
    use jni::objects::{JObject, JValue};
    use jni::{jni_sig, jni_str};
    let app = APP.get().ok_or("no activity")?;
    // SAFETY: the activity's VM and activity pointers, valid while the app runs.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: a global reference held by the activity glue.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let class = ide_class(env, &activity, "dev.perox.peroxide.Nsd")?;
        env.call_static_method(
            &class,
            jni_str!("start"),
            jni_sig!("(Landroid/content/Context;)V"),
            &[JValue::Object(&activity)],
        )?;
        Ok(())
    })
    .map_err(|e| e.to_string())
}

/// What's been found: `kind|name|host|port|self` each (see Nsd.java).
#[allow(unsafe_code)]
pub fn nsd_list() -> Vec<String> {
    use jni::objects::{JObject, JObjectArray, JString};
    use jni::{jni_sig, jni_str};
    let Some(app) = APP.get() else {
        return Vec::new();
    };
    // SAFETY: the activity's VM and activity pointers, valid while the app runs.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<Vec<String>> {
        // SAFETY: a global reference held by the activity glue.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let class = ide_class(env, &activity, "dev.perox.peroxide.Nsd")?;
        let arr = env
            .call_static_method(
                &class,
                jni_str!("list"),
                jni_sig!("()[Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let arr = env.cast_local::<JObjectArray>(arr)?;
        let n = arr.len(env)?;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let s = arr.get_element(env, i)?;
            out.push(env.cast_local::<JString>(s)?.to_string());
        }
        Ok(out)
    })
    .unwrap_or_default()
}

/// How many crates cargo compiles at once on this device: what fits in the memory
/// Android lets PeroxIDE use (about half the RAM, the IDE and rust-analyzer included),
/// at most one per core.
pub fn build_jobs() -> usize {
    let total_kb = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|m| {
            m.lines()
                .find_map(|l| l.strip_prefix("MemTotal:"))
                .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
        })
        .unwrap_or(8 << 20);
    let cores = std::thread::available_parallelism().map_or(4, usize::from);
    perox_build::cache::jobs_for_memory(total_kb, cores)
}

/// Cargo's own settings for every build on this device (`$CARGO_HOME/config.toml`), so
/// a big app's builds take less of the room PeroxIDE has (8 GB, its toolchain
/// included): the libraries an app uses are built with line tables only, not full debug
/// info (about a tenth of a debug build of the AI Assistant; nobody steps through a
/// library's code on a phone); the app's own crates keep it. Rewritten at each start, unless someone wrote the file themselves.
pub fn write_cargo_config(cargo_home: &std::path::Path) {
    const MARK: &str = "# Written by PeroxIDE";
    let path = cargo_home.join("config.toml");
    if std::fs::read_to_string(&path).is_ok_and(|t| !t.starts_with(MARK)) {
        return;
    }
    let text = format!(
        "{MARK} at each start: delete this line to keep your own settings here.\n\
         # Libraries (not your app's crates) with line tables only, not full debug info:\n\
         # builds take less room.\n\
         [profile.dev.package.\"*\"]\n\
         debug = \"line-tables-only\"\n"
    );
    let _ = std::fs::create_dir_all(cargo_home);
    if let Err(e) = std::fs::write(&path, text) {
        log::warn!("{}: {e}", path.display());
    }
}

/// Whether PeroxIDE may use the phone's shared storage (Documents, Download, …): Android's
/// "All files access" for it (`Environment.isExternalStorageManager()`).
#[allow(unsafe_code)]
pub fn all_files_access() -> bool {
    use jni::{jni_sig, jni_str};
    let Some(app) = APP.get() else {
        return false;
    };
    // SAFETY: the activity's VM pointer, valid while the app runs.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<bool> {
        env.call_static_method(
            jni_str!("android/os/Environment"),
            jni_str!("isExternalStorageManager"),
            jni_sig!("()Z"),
            &[],
        )?
        .z()
    })
    .unwrap_or(false)
}

/// Opens Android's "All files access" page for PeroxIDE, where the person turns it on or
/// off (an app can't change it itself).
#[allow(unsafe_code)]
pub fn open_all_files_settings() -> Result<(), String> {
    use jni::objects::{JObject, JString, JValue};
    use jni::{jni_sig, jni_str};
    let app = APP.get().ok_or("no activity")?;
    // SAFETY: the activity's VM and activity pointers, valid while the app runs.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: a global reference held by the activity glue.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let action = env.new_string("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION")?;
        let pkg = env
            .call_method(
                &activity,
                jni_str!("getPackageName"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let pkg = env.cast_local::<JString>(pkg)?.to_string();
        let uri_text = env.new_string(format!("package:{pkg}"))?;
        let uri = env
            .call_static_method(
                jni_str!("android/net/Uri"),
                jni_str!("parse"),
                jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[JValue::Object(&uri_text)],
            )?
            .l()?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!("(Ljava/lang/String;Landroid/net/Uri;)V"),
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        env.call_method(
            &intent,
            jni_str!("addFlags"),
            jni_sig!("(I)Landroid/content/Intent;"),
            &[JValue::Int(0x1000_0000)],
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

/// The text on Android's clipboard (what Paste puts in), if there is any.
#[allow(unsafe_code)]
pub fn clipboard_text() -> Option<String> {
    use jni::objects::{JObject, JString, JValue};
    use jni::{jni_sig, jni_str};
    let app = APP.get()?;
    // SAFETY: the activity's VM and activity pointers, valid while the app runs.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<Option<String>> {
        // SAFETY: a global reference held by the activity glue.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let name = env.new_string("clipboard")?;
        let manager = env
            .call_method(
                &activity,
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(&name)],
            )?
            .l()?;
        if manager.is_null() {
            return Ok(None);
        }
        let clip = env
            .call_method(
                &manager,
                jni_str!("getPrimaryClip"),
                jni_sig!("()Landroid/content/ClipData;"),
                &[],
            )?
            .l()?;
        if clip.is_null() {
            return Ok(None);
        }
        let count = env
            .call_method(&clip, jni_str!("getItemCount"), jni_sig!("()I"), &[])?
            .i()?;
        if count < 1 {
            return Ok(None);
        }
        let item = env
            .call_method(
                &clip,
                jni_str!("getItemAt"),
                jni_sig!("(I)Landroid/content/ClipData$Item;"),
                &[JValue::Int(0)],
            )?
            .l()?;
        let text = env
            .call_method(
                &item,
                jni_str!("coerceToText"),
                jni_sig!("(Landroid/content/Context;)Ljava/lang/CharSequence;"),
                &[JValue::Object(&activity)],
            )?
            .l()?;
        if text.is_null() {
            return Ok(None);
        }
        let text = env
            .call_method(
                &text,
                jni_str!("toString"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        Ok(Some(env.cast_local::<JString>(text)?.to_string()))
    })
    .ok()
    .flatten()
}

/// Puts `text` on Android's clipboard (what Copy and Cut take), for other apps too.
#[allow(unsafe_code)]
pub fn set_clipboard_text(text: &str) {
    use jni::objects::{JObject, JValue};
    use jni::{jni_sig, jni_str};
    let Some(app) = APP.get() else {
        return;
    };
    // SAFETY: the activity's VM and activity pointers, valid while the app runs.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let done = vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: a global reference held by the activity glue.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let name = env.new_string("clipboard")?;
        let manager = env
            .call_method(
                &activity,
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(&name)],
            )?
            .l()?;
        if manager.is_null() {
            return Ok(());
        }
        let label = env.new_string("PeroxIDE")?;
        let body = env.new_string(text)?;
        let clip = env
            .call_static_method(
                jni_str!("android/content/ClipData"),
                jni_str!("newPlainText"),
                jni_sig!(
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;"
                ),
                &[JValue::Object(&label), JValue::Object(&body)],
            )?
            .l()?;
        env.call_method(
            &manager,
            jni_str!("setPrimaryClip"),
            jni_sig!("(Landroid/content/ClipData;)V"),
            &[JValue::Object(&clip)],
        )?;
        Ok(())
    });
    if let Err(e) = done {
        log::warn!("clipboard: {e}");
    }
}

/// Opens Developer options (Wireless debugging is in it).
#[allow(unsafe_code)]
pub fn open_developer_options() -> Result<(), String> {
    use jni::objects::{JObject, JValue};
    use jni::{jni_sig, jni_str};
    let app = APP.get().ok_or("no activity")?;
    // SAFETY: the activity's VM and activity pointers, valid while the app runs.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: a global reference held by the activity glue.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let action = env.new_string("android.settings.APPLICATION_DEVELOPMENT_SETTINGS")?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&action)],
        )?;
        // FLAG_ACTIVITY_NEW_TASK | FLAG_ACTIVITY_LAUNCH_ADJACENT: beside PeroxIDE in split
        // screen where there is one, so the pairing code can be read while typing it.
        env.call_method(
            &intent,
            jni_str!("addFlags"),
            jni_sig!("(I)Landroid/content/Intent;"),
            &[JValue::Int(0x1000_0000 | 0x0000_1000)],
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

/// Whether the on-screen keyboard may come up this frame. egui asks for it whenever a
/// text field has the keyboard focus; on Android that would bring it up for focus the
/// IDE moves itself (a file opening in the editor, Enter moving on to the next field) and
/// while a keyboard is attached. It comes up only for a tap on the focused field, stays
/// while that field keeps the focus, and never when a keyboard is attached or Settings
/// turns it off. (Keys still reach the field: they come as key events, not through it.)
pub fn soft_keyboard(ctx: &egui::Context, setting: crate::settings::OnScreenKeyboard) {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    static SHOWN: AtomicBool = AtomicBool::new(false);
    // Where the last finger (or mouse) went down or up, and when: the field takes the
    // focus in that frame or the next.
    static TAP: Mutex<Option<(Instant, egui::Pos2)>> = Mutex::new(None);
    let mut tap = TAP.lock().unwrap_or_else(|e| e.into_inner());
    ctx.input(|i| {
        for e in &i.events {
            match e {
                egui::Event::PointerButton { pos, .. } => *tap = Some((Instant::now(), *pos)),
                egui::Event::Touch {
                    pos,
                    phase: egui::TouchPhase::Start | egui::TouchPhase::End,
                    ..
                } => *tap = Some((Instant::now(), *pos)),
                _ => {}
            }
        }
    });
    let Some(field) = ctx.output(|o| o.ime.as_ref().map(|i| i.rect)) else {
        SHOWN.store(false, Ordering::Relaxed);
        return;
    };
    let tapped = tap.is_some_and(|(at, pos)| {
        at.elapsed() < Duration::from_millis(500) && field.expand(4.0).contains(pos)
    });
    let allow = setting == crate::settings::OnScreenKeyboard::Automatic
        && !keyboard_attached()
        && (SHOWN.load(Ordering::Relaxed) || tapped);
    if !allow {
        ctx.output_mut(|o| o.ime = None);
    }
    SHOWN.store(allow, Ordering::Relaxed);
}

/// A keyboard Android knows of (USB, Bluetooth, a DeX dock's): its configuration says
/// `qwerty`, keys not hidden (`qwerty/v/v` in `dumpsys activity`). The on-screen keyboard's
/// own state (`soft`) doesn't count.
fn keyboard_attached() -> bool {
    use winit::platform::android::activity::ndk::configuration::{Keyboard, KeysHidden};
    APP.get().is_some_and(|app| {
        let c = app.config();
        c.keyboard() == Keyboard::Qwerty && c.keys_hidden() == KeysHidden::No
    })
}
