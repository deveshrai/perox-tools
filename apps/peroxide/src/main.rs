//! PeroxIDE application shell.

#[cfg(target_os = "android")]
mod android;
mod app;
mod app_details;
mod app_properties;
mod atomic;
mod build_cache;
mod code_behind;
mod commands;
mod debug;
mod devices;
mod docs;
mod edit;
// PeroxIDE's own Open/Save window, shared with the designer.
use perox_designer::file_browser;
mod git;
mod github;
mod icons;
mod ide;
mod intro;
mod keymap;
mod layout;
mod locate;
mod lsp;
mod manual_data;
mod mcp_host;
mod mcp_page;
mod palette;
mod perf;
mod recorder;
mod settings;
mod setup_ui;
mod shown_path;
mod templates;
mod testing;
mod watcher;

/// The window and Dock icon, drawn by perox-brand.
fn app_icon() -> eframe::egui::IconData {
    let p = perox_brand::icon(256);
    let rgba = p
        .pixels()
        .iter()
        .flat_map(|c| {
            let c = c.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    eframe::egui::IconData {
        rgba,
        width: p.width(),
        height: p.height(),
    }
}

fn new_app_cli(args: &[std::ffi::OsString]) -> i32 {
    let Some(dir) = args.first().map(std::path::PathBuf::from) else {
        eprintln!("usage: peroxide --new-app <folder> [--template <id>]");
        return 2;
    };
    let id = match (
        args.get(1).and_then(|a| a.to_str()),
        args.get(2).and_then(|a| a.to_str()),
    ) {
        (Some("--template"), Some(id)) => id,
        _ => "starter",
    };
    let Some(t) = templates::template(id) else {
        let ids: Vec<&str> = templates::TEMPLATES.iter().map(|t| t.id).collect();
        eprintln!("no template `{id}`; there are: {}", ids.join(", "));
        return 2;
    };
    let Some(sdk) = perox_build::tools::sdk_dir() else {
        eprintln!("can't find the PeroxIDE runtime crates (perox-ui)");
        return 1;
    };
    let dir = if dir.is_absolute() {
        dir
    } else {
        std::env::current_dir().unwrap_or_default().join(dir)
    };
    match templates::create_app(&dir, &sdk, t) {
        Ok(first) => {
            println!("{}", first.display());
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

/// Android starts here (NativeActivity): the IDE's home is the app's private storage,
/// logs and panics go to logcat, and the window is the activity's.
#[cfg(target_os = "android")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("PeroxIDE"),
    );
    std::panic::set_hook(Box::new(|info| log::error!("panic: {info}")));
    android::set_app(&app);
    if let Some(home) = app.internal_data_path() {
        let tmp = home.join("tmp");
        let _ = std::fs::create_dir_all(&tmp);
        // SAFETY: the first thing the process does, before any other thread starts.
        unsafe {
            std::env::set_var("HOME", &home);
            std::env::set_var("TMPDIR", &tmp);
            std::env::set_var("XDG_CONFIG_HOME", home.join(".config"));
            std::env::set_var("XDG_DATA_HOME", home.join(".local/share"));
            std::env::set_var("XDG_CACHE_HOME", home.join(".cache"));
            // The terminal: Android's own shell, with what PeroxIDE carries first on the
            // PATH (its toolchain), then the system's tools. No package manager.
            std::env::set_var("SHELL", "/system/bin/sh");
            let system = std::env::var("PATH").unwrap_or_else(|_| "/system/bin".into());
            let ours = home.join("toolchain/bin");
            let cargo_bin = home.join(".cargo/bin");
            std::env::set_var(
                "PATH",
                format!("{}:{}:{system}", ours.display(), cargo_bin.display()),
            );
            std::env::set_var("CARGO_HOME", home.join(".cargo"));
            // Every build's compiling (build scripts, which cargo runs) in PeroxIDE's own
            // storage, the one place Android lets it start programs from: a project in
            // the phone's Documents (shared storage) would fail at its first build script.
            // The template apps' config names the same folder; the project's target/
            // still gets what's built.
            std::env::set_var(
                "CARGO_BUILD_BUILD_DIR",
                home.join(".cargo/build/peroxide-apps"),
            );
            // As many compilers at once as memory allows: Android stops an app whose
            // memory (with the programs it starts) passes about half the phone's RAM,
            // and cargo would start one compiler per core, a big crate's taking over a GB.
            if std::env::var_os("CARGO_BUILD_JOBS").is_none() {
                let jobs = android::build_jobs();
                log::info!("cargo builds {jobs} crates at once");
                std::env::set_var("CARGO_BUILD_JOBS", jobs.to_string());
            }
            android::write_cargo_config(&home.join(".cargo"));
            // git pages long output (log, diff) through `less`, which Android lacks.
            std::env::set_var("GIT_PAGER", "cat");
            std::env::set_var("ENV", home.join(".shrc"));
            // What the APK carries, unpacked here: toolchain/, sdk/, crates/.
            std::env::set_var("PEROXIDE_BUNDLE", &home);
            // rustc links through perox-ld (no C compiler on Android).
            std::env::set_var(
                "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER",
                home.join("toolchain/bin/perox-ld"),
            );
            // Half-precision NEON where the CPU has it (crates such as gemm need it).
            if let Some(flags) = std::fs::read_to_string("/proc/cpuinfo")
                .ok()
                .and_then(|c| perox_build::setup::cpu_rustflags(&c))
                .filter(|_| {
                    std::env::var_os("CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS").is_none()
                })
            {
                std::env::set_var("CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS", flags);
            }
            // Slint draws Android apps with Skia: its prebuilt archive comes in the
            // toolchain, so apps build offline.
            std::env::set_var(
                "SKIA_BINARIES_URL",
                format!(
                    "file://{}/skia-binaries-{{key}}.tar.gz",
                    home.join("toolchain/skia").display()
                ),
            );
            // C and C++ for crates that build some (ring, SQLite): the toolchain's
            // clang wrappers (cargo's cc crate reads these).
            let bin = home.join("toolchain/bin");
            for (var, tool) in [
                ("CC", "cc"),
                ("CXX", "c++"),
                ("AR", "ar"),
                ("CC_aarch64_linux_android", "cc"),
                ("CXX_aarch64_linux_android", "c++"),
                ("AR_aarch64_linux_android", "ar"),
            ] {
                std::env::set_var(var, bin.join(tool));
            }
            // The toolchain's shared libraries (liblldb, libc++_shared) for its programs.
            let lib = home.join("toolchain/lib");
            let ld = match std::env::var("LD_LIBRARY_PATH") {
                Ok(old) if !old.is_empty() => format!("{}:{old}", lib.display()),
                _ => lib.display().to_string(),
            };
            std::env::set_var("LD_LIBRARY_PATH", ld);
            // Programs in the data folder (the toolchain, what builds make) can't be
            // started directly by an app that targets a current Android: this library,
            // loaded into everything PeroxIDE starts, starts them through the system
            // linker (android/exec/perox_exec.c).
            if let Some(hook) = android::native_lib_dir()
                .map(|d| d.join("libperox_exec.so"))
                .filter(|f| f.is_file())
            {
                std::env::set_var("LD_PRELOAD", hook);
            } else {
                log::warn!("libperox_exec.so isn't in the APK: the toolchain can't start");
            }
            // HTTPS for cargo and git: Android's CA certificates as one bundle file.
            if let Some(ca) = android::ca_bundle(&home) {
                std::env::set_var("SSL_CERT_FILE", &ca);
                std::env::set_var("CARGO_HTTP_CAINFO", &ca);
                std::env::set_var("GIT_SSL_CAINFO", &ca);
            }
            // git finds its helpers (git-remote-https for clone and fetch) and templates
            // from where it was started, and started through the system linker it reads
            // that as /apex/com.android.runtime/bin: name its own folders.
            let git = home.join("toolchain");
            std::env::set_var("GIT_EXEC_PATH", git.join("libexec/git-core"));
            // No templates come with it: an empty folder, so git doesn't warn on each clone.
            let templates = git.join("share/git-core/templates");
            let _ = std::fs::create_dir_all(&templates);
            std::env::set_var("GIT_TEMPLATE_DIR", templates);
            // The phone's shared storage shows every file as another user's, and git
            // refuses a repository there ("dubious ownership"): trust those folders (as a
            // command-line setting, the kind safe.directory takes).
            std::env::set_var("GIT_CONFIG_COUNT", "2");
            std::env::set_var("GIT_CONFIG_KEY_0", "safe.directory");
            std::env::set_var("GIT_CONFIG_VALUE_0", "/storage/emulated/0/*");
            std::env::set_var("GIT_CONFIG_KEY_1", "safe.directory");
            std::env::set_var("GIT_CONFIG_VALUE_1", "/sdcard/*");
            if std::env::var_os("PEROXIDE_CONFIG_DIR").is_none() {
                std::env::set_var("PEROXIDE_CONFIG_DIR", home.join(".config/peroxide"));
            }
        }
        android::write_shell_startup(&home);
        android::unpack_bundle(&home);
        log::info!("home {}", home.display());
    }
    perf::started();
    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };
    match eframe::run_native(
        "PeroxIDE",
        options,
        Box::new(|cc| Ok(Box::new(app::PeroxApp::new(&cc.egui_ctx, None)))),
    ) {
        Ok(()) => log::info!("PeroxIDE closed"),
        Err(e) => log::error!("PeroxIDE stopped: {e}"),
    }
    // Android keeps the process for the next launch, but winit's event loop can't be
    // made twice in one process: opening PeroxIDE again would find it stopped. A new
    // process each time instead.
    std::process::exit(0);
}

/// A `WAYLAND_DISPLAY` whose socket isn't there (WSLg under systemd): use X11 instead
/// (see `perox_platform::wayland_is_stale`). Must run before any thread starts.
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
fn x11_if_wayland_is_stale() {
    if perox_platform::wayland_is_stale() {
        eprintln!("PeroxIDE: WAYLAND_DISPLAY's socket isn't there; using X11 (DISPLAY).");
        // SAFETY: the first thing the process does, before any other thread starts.
        unsafe { std::env::remove_var("WAYLAND_DISPLAY") };
    }
}

/// How the window draws. On Windows, Direct3D 12 or Vulkan only: by default wgpu also
/// lists OpenGL adapters, which opens an OpenGL context on every GPU at start, and AMD's
/// OpenGL driver of December 2026 (atio6axx.dll 32.0.22076) crashes doing that, before
/// the window shows. `WGPU_BACKEND=opengl` still asks for OpenGL.
fn wgpu_options() -> eframe::egui_wgpu::WgpuConfiguration {
    #[allow(unused_mut)]
    let mut options = eframe::egui_wgpu::WgpuConfiguration::default();
    #[cfg(windows)]
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_setup
        && eframe::wgpu::Backends::from_env().is_none()
    {
        setup.instance_descriptor.backends = eframe::wgpu::Backends::PRIMARY;
    }
    options
}

// Public: the same file is also the Android library, where nothing calls it.
pub fn main() -> eframe::Result {
    #[cfg(target_os = "linux")]
    x11_if_wayland_is_stale();
    perf::started();
    // `peroxide --new-app <folder> [--template <id>]`: makes an app and exits, without a
    // window (scripts, and the release check that an installed IDE builds new apps).
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.get(1).is_some_and(|a| a == "--new-app") {
        std::process::exit(new_app_cli(&args[2..]));
    }
    // `peroxide --absolute-cargo-messages <root> -- <cargo> <args…>`: rust-analyzer's check
    // on save under light analysis (perox_lsp::light). Runs cargo, passing its JSON on with
    // every file name made absolute.
    if args
        .get(1)
        .is_some_and(|a| a == "--absolute-cargo-messages")
    {
        std::process::exit(perox_lsp::light::run_with_absolute_paths(&args[2..]));
    }
    // `peroxide <folder or file>` opens that project.
    let open = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .map(|p| perox_build::canonical(&p));
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(concat!("PeroxIDE ", env!("PEROX_VERSION")))
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([640.0, 400.0])
            .with_icon(std::sync::Arc::new(app_icon())),
        // Not the system's default spot (top left on Windows): the window isn't restored.
        centered: true,
        wgpu_options: wgpu_options(),
        // winit's default macOS menu quits the app directly on ⌘Q, skipping the
        // "save changes?" prompt. Without it, ⌘Q reaches PeroxIDE like any shortcut.
        #[cfg(target_os = "macos")]
        event_loop_builder: Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_default_menu(false);
        })),
        ..Default::default()
    };
    eframe::run_native(
        "PeroxIDE",
        options,
        Box::new(move |cc| {
            app::on_terminate(&cc.egui_ctx);
            Ok(Box::new(app::PeroxApp::new(&cc.egui_ctx, open)))
        }),
    )
}
