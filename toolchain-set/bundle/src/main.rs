//! `cargo run -p perox-bundle [OUT]`: puts together what installs with PeroxIDE, in
//! `OUT` (default `target/bundle`). PeroxIDE's Package App runs it first
//! (`before-package` in apps/peroxide/Cargo.toml) and installs the folders with the IDE:
//!
//! - `sdk/`: the runtime crates new apps depend on (`perox-ui`, `perox-slint`), with a
//!   workspace manifest giving them what they inherit from this one.
//! - `toolchain/`: the Toolchain Set's Rust (rustc, cargo, std, rustfmt, clippy,
//!   rust-analyzer), copied from rustup's install of the pinned version.
//! - `samples/`: the sample apps (examples/), each a standalone project: what it took
//!   from the workspace written out, the SDK by a relative path (`../../sdk`, which
//!   Open Sample makes absolute when it copies one into Projects), its own lockfile.
//! - `crates/`: every crate a new app's build needs (cargo's downloaded `.crate` files
//!   and index entries) and the lockfile that pins them, so a new app builds without
//!   downloading anything. The IDE copies them into cargo's cache when it makes one.
//!
//! With `PEROX_ANDROID=1` it puts together PeroxIDE for Android's bundle (carried in the
//! APK and unpacked on the device): the toolchain is Rust built for Android hosts
//! (`PEROX_ANDROID_DIST`: x.py's dist folder), with cargo for Android
//! (`PEROX_ANDROID_CARGO`), perox-ld built for Android, and `PEROX_ANDROID_EXTRA`'s
//! `android-ndk/`, `skia/`, `libc++_shared.so`, `git-install/git` (git for Android) and
//! `clang-build/` (clang for Android; the sysroot from `ANDROID_NDK_HOME`), all stripped with `PEROX_ANDROID_STRIP`
//! (the NDK's llvm-strip); the SDK carries `third_party/`; the crates cover apps'
//! Android builds.

use std::path::{Path, PathBuf};
use std::process::Command;

type Res<T> = Result<T, String>;
/// A step: the workspace root and the output folder.
type Step = fn(&Path, &Path) -> Res<()>;

fn main() {
    // `perox-bundle --smoke <package>…`: the IDE's `after-package` check (see `smoke`).
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if args.first().is_some_and(|a| a.as_os_str() == "--smoke") {
        let mut checked = 0;
        for p in &args[1..] {
            match smoke(p) {
                Ok(true) => checked += 1,
                Ok(false) => {}
                Err(e) => {
                    eprintln!("smoke: {}: {e}", p.display());
                    std::process::exit(1);
                }
            }
        }
        if checked == 0 {
            // An .msi or .dmg made on its own: the same files as the zip or .app beside
            // it, which a run that makes those checks. Said, not failed.
            println!(
                "smoke: nothing here this computer can unpack (the zip, .app or .deb is what's checked): {:?}",
                &args[1..]
            );
        }
        return;
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = perox_build::canonical(&root);
    let out = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target/bundle"));
    // Absolute: the steps write paths into manifests elsewhere.
    let _ = std::fs::create_dir_all(&out);
    // Without Windows' `\\?\` prefix, which TOML paths and cargo don't take.
    let out = perox_build::canonical(&out);
    let steps: [(&str, Step); 4] = if android() {
        [
            ("sdk", sdk),
            ("toolchain", android_toolchain),
            ("samples", samples),
            ("crates", crates),
        ]
    } else {
        [
            ("sdk", sdk),
            ("toolchain", toolchain),
            ("samples", samples),
            ("crates", crates),
        ]
    };
    for (name, step) in steps {
        println!("bundle: {name}…");
        if let Err(e) = step(&root, &out) {
            eprintln!("bundle: {name} failed: {e}");
            std::process::exit(1);
        }
    }
    println!("bundle: done, in {}", out.display());
}

/// The sample apps as standalone projects (see the module's notes).
fn samples(root: &Path, out: &Path) -> Res<()> {
    let dir = out.join("samples");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(io(&dir))?;
    let ws_path = root.join("Cargo.toml");
    let ws = table(
        &std::fs::read_to_string(&ws_path).map_err(io(&ws_path))?,
        &ws_path,
    )?;
    // Per-crate build settings (an app's heavy crates optimised in debug builds): each
    // sample gets those of the crates it uses.
    let dev_profiles = ws
        .get("profile")
        .and_then(|p| p.get("dev"))
        .and_then(|d| d.get("package"))
        .and_then(|p| p.as_table())
        .cloned()
        .unwrap_or_default();
    let ws = ws
        .get("workspace")
        .and_then(|w| w.as_table())
        .ok_or("no [workspace]")?;
    let ws_deps = ws
        .get("dependencies")
        .and_then(|d| d.as_table())
        .cloned()
        .unwrap_or_default();
    let ws_pkg = ws
        .get("package")
        .and_then(|d| d.as_table())
        .cloned()
        .unwrap_or_default();
    let mut entries: Vec<PathBuf> = std::fs::read_dir(root.join("examples"))
        .map_err(io(&root.join("examples")))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("Cargo.toml").is_file())
        .collect();
    entries.sort();
    let mut names = Vec::new();
    for src in entries {
        let name = src
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let to = dir.join(&name);
        copy_tree(&src, &to, &["target", "Cargo.lock"])?;
        let m = to.join("Cargo.toml");
        let text = std::fs::read_to_string(&m).map_err(io(&m))?;
        let mut doc: toml_edit::DocumentMut =
            text.parse().map_err(|e| format!("{}: {e}", m.display()))?;
        standalone(&mut doc, &name, &ws_pkg, &ws_deps)?;
        let mut text = doc.to_string();
        // The sample carries its Android section; standalone, it needs the patches too.
        text.push_str(PATCHES);
        text.push_str(
            "\n# A project of its own (not a member of a workspace above it).\n[workspace]\n",
        );
        std::fs::write(&m, text).map_err(io(&m))?;
        std::fs::create_dir_all(to.join(".cargo")).map_err(io(&to))?;
        std::fs::write(
            to.join(".cargo/config.toml"),
            "# PeroxIDE apps share compiled libraries in one folder (see a new app's).\n[build]\nbuild-dir = \"{cargo-cache-home}/build/peroxide-apps\"\n",
        )
        .map_err(io(&to))?;
        // Its lockfile, for the crates step and for building offline.
        let cargo = perox_build::tools::cargo().ok_or("no cargo")?;
        for args in [&["generate-lockfile"][..], &["fetch"][..]] {
            let o = Command::new(&cargo)
                .args(args)
                .current_dir(&to)
                .envs(perox_build::tools::env())
                .output()
                .map_err(|e| e.to_string())?;
            if !o.status.success() {
                return Err(format!(
                    "sample {name}: cargo {}: {}",
                    args.join(" "),
                    String::from_utf8_lossy(&o.stderr)
                ));
            }
        }
        let lock = to.join("Cargo.lock");
        let used = locked_names(&std::fs::read_to_string(&lock).map_err(io(&lock))?, &lock)?;
        let profiles = dev_profiles_for(&dev_profiles, &used);
        if !profiles.is_empty() {
            let text = std::fs::read_to_string(&m).map_err(io(&m))? + &profiles;
            std::fs::write(&m, text).map_err(io(&m))?;
        }
        names.push(name);
    }
    println!("  samples: {}", names.join(", "));
    Ok(())
}

/// The package names in a Cargo.lock.
fn locked_names(lock: &str, what: &Path) -> Res<std::collections::BTreeSet<String>> {
    Ok(table(lock, what)?
        .get("package")
        .and_then(|p| p.as_array())
        .into_iter()
        .flatten()
        .filter_map(|p| p.get("name")?.as_str().map(str::to_owned))
        .collect())
}

/// The workspace's `[profile.dev.package.<crate>]` sections for the crates in `used`, as
/// TOML to add to a sample's manifest ("" if none): only those, as cargo warns about
/// one that names a crate the project doesn't have.
fn dev_profiles_for(profiles: &toml::Table, used: &std::collections::BTreeSet<String>) -> String {
    let mut out = String::new();
    for (name, settings) in profiles.iter().filter(|(n, _)| used.contains(*n)) {
        let Some(settings) = settings.as_table() else {
            continue;
        };
        out.push_str(&format!("\n[profile.dev.package.{name}]\n"));
        for (k, v) in settings {
            out.push_str(&format!("{k} = {v}\n"));
        }
    }
    if !out.is_empty() {
        out.insert_str(
            0,
            "\n# Optimised even in debug builds (from PeroxIDE's workspace).",
        );
    }
    out
}

/// PeroxIDE's copies of the crates it patches (sdk/third_party), as a standalone app does.
const PATCHES: &str = "\n[patch.crates-io]\nrfd = { path = \"../../sdk/third_party/rfd\" }\ni-slint-backend-android-activity = { path = \"../../sdk/third_party/i-slint-backend-android-activity\" }\ni-slint-compiler = { path = \"../../sdk/third_party/i-slint-compiler\" }\n";

/// A workspace member's manifest made standalone: [package] fields and dependencies
/// it took from the workspace written out; PeroxIDE's crates from the SDK; no [lints].
fn standalone(
    doc: &mut toml_edit::DocumentMut,
    name: &str,
    ws_pkg: &toml::Table,
    ws_deps: &toml::Table,
) -> Res<()> {
    if let Some(pkg) = doc.get_mut("package").and_then(|p| p.as_table_mut()) {
        let keys: Vec<String> = pkg.iter().map(|(k, _)| k.to_owned()).collect();
        for k in keys {
            let inherited = pkg
                .get(&k)
                .and_then(|v| v.as_table_like())
                .and_then(|t| t.get("workspace"))
                .and_then(|w| w.as_bool())
                == Some(true);
            if inherited && let Some(v) = ws_pkg.get(&k).and_then(|v| v.as_str()) {
                pkg[&k] = toml_edit::value(v);
            }
        }
    }
    for section in ["dependencies", "build-dependencies", "dev-dependencies"] {
        let Some(deps) = doc.get_mut(section).and_then(|d| d.as_table_like_mut()) else {
            continue;
        };
        let keys: Vec<String> = deps.iter().map(|(k, _)| k.to_owned()).collect();
        for k in keys {
            let Some(item) = deps.get_mut(&k) else {
                continue;
            };
            // `x.workspace = true` (a dotted key) and `x = { workspace = true }` alike.
            let Some(t) = item.as_table_like_mut() else {
                continue;
            };
            let inherited = t.get("workspace").and_then(|w| w.as_bool()) == Some(true);
            let by_path = t.get("path").is_some();
            if !inherited && !by_path {
                continue;
            }
            t.remove("workspace");
            if ["perox-ui", "perox-slint"].contains(&k.as_str()) {
                t.remove("version");
                t.insert("path", toml_edit::value(format!("../../sdk/{k}")));
                continue;
            }
            if by_path {
                return Err(format!(
                    "sample {name} depends on {k} by path: only the SDK's crates can be"
                ));
            }
            match ws_deps.get(&k) {
                Some(toml::Value::String(v)) => {
                    t.insert("version", toml_edit::value(v.as_str()));
                }
                Some(toml::Value::Table(spec)) => {
                    for (sk, sv) in spec {
                        match (sk.as_str(), sv) {
                            ("path", _) => {
                                return Err(format!(
                                    "sample {name}: {k} is a path dependency in the workspace"
                                ));
                            }
                            ("features", toml::Value::Array(wf)) => {
                                // Features add up: the workspace's and the sample's.
                                let mut all: Vec<String> = t
                                    .get("features")
                                    .and_then(|v| v.as_array())
                                    .map(|a| {
                                        a.iter()
                                            .filter_map(|x| x.as_str().map(str::to_owned))
                                            .collect()
                                    })
                                    .unwrap_or_default();
                                for f in wf.iter().filter_map(|f| f.as_str()) {
                                    if !all.iter().any(|x| x == f) {
                                        all.push(f.to_owned());
                                    }
                                }
                                let arr: toml_edit::Array =
                                    all.iter().map(String::as_str).collect();
                                t.insert("features", toml_edit::value(arr));
                            }
                            (_, toml::Value::String(x)) => {
                                t.insert(sk, toml_edit::value(x.as_str()));
                            }
                            (_, toml::Value::Boolean(b)) => {
                                t.insert(sk, toml_edit::value(*b));
                            }
                            (_, other) => {
                                return Err(format!(
                                    "sample {name}: {k}.{sk} = {other} isn't handled"
                                ));
                            }
                        }
                    }
                }
                _ => {
                    return Err(format!(
                        "sample {name} inherits {k}, which the workspace doesn't have"
                    ));
                }
            }
        }
    }
    doc.remove("lints");
    Ok(())
}

fn android() -> bool {
    std::env::var_os("PEROX_ANDROID").is_some()
}

fn env_path(name: &str) -> Res<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .ok_or(format!("{name} isn't set"))
}

/// Rust built for Android hosts, from x.py's dist tarballs, with what PeroxIDE adds.
fn android_toolchain(root: &Path, out: &Path) -> Res<()> {
    let dir = out.join("toolchain");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(io(&dir))?;
    let dist = env_path("PEROX_ANDROID_DIST")?;
    let v = perox_build::tools::RUST_VERSION;
    let mut bytes = 0;
    for c in [
        "rustc",
        "rust-std",
        "rustfmt",
        "clippy",
        "rust-analyzer",
        "rust-src",
    ] {
        let name = if c == "rust-src" {
            format!("{c}-{v}")
        } else {
            format!("{c}-{v}-aarch64-linux-android")
        };
        let tarball = dist.join(format!("{name}.tar.gz"));
        let f = std::fs::File::open(&tarball).map_err(io(&tarball))?;
        let mut a = tar::Archive::new(flate2::read::GzDecoder::new(f));
        let unpacked = out.join("dist-work");
        let _ = std::fs::remove_dir_all(&unpacked);
        a.unpack(&unpacked).map_err(io(&tarball))?;
        // Each tarball: <name>/components lists folders whose contents merge into the
        // toolchain.
        let top = unpacked.join(&name);
        let comps = std::fs::read_to_string(top.join("components")).map_err(io(&top))?;
        for comp in comps.lines().filter(|l| !l.is_empty()) {
            bytes += copy_tree(&top.join(comp), &dir, &["doc", "man", "manifest.in"])?;
        }
        let _ = std::fs::remove_dir_all(&unpacked);
    }
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).map_err(io(&bin))?;
    let cargo = env_path("PEROX_ANDROID_CARGO")?;
    bytes += std::fs::copy(&cargo, bin.join("cargo")).map_err(io(&cargo))?;
    // PeroxIDE's own helper programs, built for Android: the linker driver, and what
    // rust-analyzer's check runs through (the IDE can't be run as a program there).
    for (tool, package) in [("perox-ld", "perox-ld"), ("perox-cargo-paths", "perox-lsp")] {
        let from = root
            .join("target-android/aarch64-linux-android/release")
            .join(tool);
        bytes += std::fs::copy(&from, bin.join(tool)).map_err(|e| {
            format!(
                "{}: {e} (cargo build --release -p {package} --bin {tool} --target aarch64-linux-android)",
                from.display()
            )
        })?;
    }
    let extra = env_path("PEROX_ANDROID_EXTRA")?;
    bytes += copy_tree(
        &extra.join("android-ndk"),
        &dir.join("lib/android-ndk"),
        &[],
    )?;
    bytes += copy_tree(&extra.join("skia"), &dir.join("skia"), &[])?;
    // A C compiler for crates with C in them (ring, SQLite, ...).
    bytes += android_c(&extra.join("clang-build"), &dir)?;
    // git for Android (built with the NDK; see README.md): what a tablet needs of it.
    bytes += android_git(&extra.join("git-install/git"), &dir)?;
    // LLVM in rustc and rust-lld is C++: the NDK's shared libc++ goes beside them.
    let cxx = extra.join("libc++_shared.so");
    bytes += std::fs::copy(&cxx, dir.join("lib/libc++_shared.so")).map_err(io(&cxx))?;
    for b in ["cargo", "perox-ld", "perox-cargo-paths"] {
        set_executable(&bin.join(b))?;
    }
    // Debug symbols out of every program and shared library: a third of the size
    // (librustc_driver 215 -> 136 MB), and the device has the space to spare less.
    let strip = env_path("PEROX_ANDROID_STRIP")?;
    let before = bytes;
    let mut saved = 0u64;
    let mut elves = Vec::new();
    find_elves(&dir, &mut elves)?;
    for f in &elves {
        let old = std::fs::metadata(f).map_err(io(f))?.len();
        let ok = Command::new(&strip)
            .arg("--strip-unneeded")
            .arg(f)
            .status()
            .map_err(|e| format!("{}: {e}", strip.display()))?;
        if !ok.success() {
            return Err(format!("couldn't strip {}", f.display()));
        }
        saved += old.saturating_sub(std::fs::metadata(f).map_err(io(f))?.len());
    }
    bytes = before - saved;
    println!(
        "  stripped {} files, {} MB less",
        elves.len(),
        saved / 1_000_000
    );
    println!(
        "  toolchain: Rust {v} for Android hosts, {} MB",
        bytes / 1_000_000
    );
    Ok(())
}

/// clang (built for Android hosts from rustc's LLVM source; android/TOOLCHAIN.md),
/// llvm-ar, clang's own headers, and an Android sysroot (the NDK's headers for
/// aarch64, API 30's libraries, the static libc++), with `cc`, `c++` and `ar` wrappers
/// that give clang the target and the sysroot, so cargo's `cc` crate just works.
fn android_c(clang_build: &Path, dir: &Path) -> Res<u64> {
    let mut bytes = 0;
    let bin = dir.join("bin");
    let clang = std::fs::read_dir(clang_build.join("bin"))
        .map_err(io(&clang_build.join("bin")))?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name().is_some_and(|n| {
                let n = n.to_string_lossy();
                n.starts_with("clang-") && n[6..].chars().all(|c| c.is_ascii_digit())
            })
        })
        .ok_or("no clang-NN in the clang build (ninja clang llvm-ar)")?;
    bytes += std::fs::copy(&clang, bin.join("clang")).map_err(io(&clang))?;
    let ar = clang_build.join("bin/llvm-ar");
    bytes += std::fs::copy(&ar, bin.join("llvm-ar")).map_err(io(&ar))?;
    // The debugger (lldb-dap for the IDE; lldb-server, which lldb starts beside itself
    // to run the program; lldb for the terminal), from the same build.
    for b in ["lldb-dap", "lldb-server", "lldb"] {
        let from = clang_build.join("bin").join(b);
        bytes += std::fs::copy(&from, bin.join(b)).map_err(io(&from))?;
        set_executable(&bin.join(b))?;
    }
    // lldb and lldb-dap load liblldb.so (found through LD_LIBRARY_PATH: android_main).
    let liblldb = clang_build.join("lib/liblldb.so");
    bytes += std::fs::copy(&liblldb, dir.join("lib/liblldb.so")).map_err(io(&liblldb))?;
    // clang's own headers (stddef.h, arm_neon.h, ...), where -resource-dir points.
    let res = clang_build.join("lib/clang");
    let version = std::fs::read_dir(&res)
        .map_err(io(&res))?
        .flatten()
        .next()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .ok_or("no clang resource folder")?;
    bytes += copy_tree(
        &res.join(&version).join("include"),
        &dir.join("lib/clang").join(&version).join("include"),
        &[],
    )?;
    // The sysroot: aarch64's headers and API 30's libraries.
    let ndk = env_path("ANDROID_NDK_HOME")?;
    let usr = ndk.join("toolchains/llvm/prebuilt/darwin-x86_64/sysroot/usr");
    let other_arches = [
        "arm-linux-androideabi",
        "i686-linux-android",
        "x86_64-linux-android",
        "riscv64-linux-android",
    ];
    bytes += copy_tree(
        &usr.join("include"),
        &dir.join("sysroot/usr/include"),
        &other_arches,
    )?;
    let lib = usr.join("lib/aarch64-linux-android");
    let to = dir.join("sysroot/usr/lib/aarch64-linux-android");
    bytes += copy_tree(&lib.join("30"), &to.join("30"), &[])?;
    for f in ["libc++_static.a", "libc++abi.a", "libc++_shared.so"] {
        bytes += std::fs::copy(lib.join(f), to.join(f)).map_err(io(&lib.join(f)))?;
    }
    let wrapper = |driver: &str| {
        format!(
            "#!/system/bin/sh\n# PeroxIDE's C compiler for Android: clang with the target and sysroot it carries.\n# After the caller's arguments: cargo's cc crate passes --target without the API\n# level, which Android's headers refuse, and clang takes the last one.\nt=\"$(dirname \"$0\")/..\"\nexec \"$t/bin/clang\" {driver}\"$@\" --target=aarch64-linux-android30 --sysroot=\"$t/sysroot\" -resource-dir=\"$t/lib/clang/{version}\"\n"
        )
    };
    for (name, text) in [
        ("cc", wrapper("")),
        ("c++", wrapper("--driver-mode=g++ ")),
        (
            "ar",
            "#!/system/bin/sh\nexec \"$(dirname \"$0\")/llvm-ar\" \"$@\"\n".to_owned(),
        ),
    ] {
        let p = bin.join(name);
        std::fs::write(&p, text).map_err(io(&p))?;
        set_executable(&p)?;
    }
    for b in ["clang", "llvm-ar"] {
        set_executable(&bin.join(b))?;
    }
    Ok(bytes)
}

/// git's install merged into the toolchain. Its built-in commands are links to `git`,
/// which runs them itself: dropped. `git-remote-https` and friends become two-line
/// wrappers around `git-remote-http`. Server-side programs stay out.
fn android_git(src: &Path, dir: &Path) -> Res<u64> {
    const LEFT_OUT: &[&str] = &[
        "git-daemon",
        "git-http-backend",
        "git-imap-send",
        "git-shell",
        "git-cvsserver",
        "scalar",
    ];
    fn walk(src: &Path, base: &Path, dir: &Path, bytes: &mut u64) -> Res<()> {
        for e in std::fs::read_dir(src).map_err(io(src))?.flatten() {
            let p = e.path();
            let rel = p.strip_prefix(base).unwrap_or(&p);
            let to = dir.join(rel);
            let name = e.file_name().to_string_lossy().into_owned();
            let ft = std::fs::symlink_metadata(&p).map_err(io(&p))?.file_type();
            if ft.is_symlink() {
                let target = std::fs::read_link(&p).map_err(io(&p))?;
                if target.as_os_str() == "git" {
                    continue;
                }
                let t = target.to_string_lossy();
                let script = format!("#!/system/bin/sh\nexec \"$(dirname \"$0\")/{t}\" \"$@\"\n");
                std::fs::write(&to, script).map_err(io(&to))?;
                set_executable(&to)?;
            } else if ft.is_dir() {
                std::fs::create_dir_all(&to).map_err(io(&to))?;
                walk(&p, base, dir, bytes)?;
            } else if !LEFT_OUT.contains(&name.as_str()) {
                if let Some(parent) = to.parent() {
                    std::fs::create_dir_all(parent).map_err(io(parent))?;
                }
                *bytes += std::fs::copy(&p, &to).map_err(io(&p))?;
            }
        }
        Ok(())
    }
    let mut bytes = 0;
    walk(src, src, dir, &mut bytes)?;
    Ok(bytes)
}

/// Executables and shared libraries (ELF files, not archives or objects) under `dir`.
fn find_elves(dir: &Path, out: &mut Vec<PathBuf>) -> Res<()> {
    for e in std::fs::read_dir(dir).map_err(io(dir))?.flatten() {
        let p = e.path();
        let ft = e.file_type().map_err(io(&p))?;
        if ft.is_dir() {
            find_elves(&p, out)?;
        } else if ft.is_file()
            && !p
                .extension()
                .is_some_and(|x| x == "o" || x == "a" || x == "rlib")
        {
            let mut magic = [0u8; 4];
            use std::io::Read;
            if std::fs::File::open(&p)
                .and_then(|mut f| f.read_exact(&mut magic))
                .is_ok()
                && magic == *b"\x7fELF"
            {
                out.push(p);
            }
        }
    }
    Ok(())
}

#[cfg(unix)]
fn set_executable(p: &Path) -> Res<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).map_err(io(p))
}

#[cfg(not(unix))]
fn set_executable(_: &Path) -> Res<()> {
    Ok(())
}

fn io(what: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", what.display())
}

/// Copies `src` into `dst`, files and folders, links followed, skipping `skip` (names).
fn copy_tree(src: &Path, dst: &Path, skip: &[&str]) -> Res<u64> {
    std::fs::create_dir_all(dst).map_err(io(dst))?;
    let mut bytes = 0;
    for e in std::fs::read_dir(src).map_err(io(src))?.flatten() {
        let name = e.file_name();
        if skip.iter().any(|s| name == *s) {
            continue;
        }
        let (from, to) = (e.path(), dst.join(&name));
        if from.is_dir() {
            bytes += copy_tree(&from, &to, skip)?;
        } else {
            bytes += std::fs::copy(&from, &to).map_err(io(&from))?;
        }
    }
    Ok(bytes)
}

fn table(text: &str, what: &Path) -> Res<toml::Table> {
    text.parse().map_err(|e| format!("{}: {e}", what.display()))
}

/// The IDE as a person installs it makes a new app, and its own toolchain builds that app
/// with no network and an empty cargo home: only the SDK, crates and Rust it ships. Run by
/// perox-package after packaging (`after-package`), so a package that can't make apps
/// isn't made. `false`: a kind of package this computer doesn't check (a .dmg or .msi:
/// the .app or zip made with it holds the same files).
fn smoke(package: &Path) -> Res<bool> {
    let name = package
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let work = std::env::temp_dir().join(format!("peroxide-smoke-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(work.join("home")).map_err(io(&work))?;
    let exe = if cfg!(windows) { ".exe" } else { "" };
    let (ide, tc) = if name.ends_with(".app") {
        let c = package.join("Contents");
        (c.join("MacOS/peroxide"), c.join("Resources/toolchain/bin"))
    } else if name.ends_with(".zip") {
        // tar reads zips on Windows 10 and later and on macOS.
        let x = work.join("zip");
        std::fs::create_dir_all(&x).map_err(io(&x))?;
        let ok = Command::new("tar")
            .arg("-xf")
            .arg(package)
            .arg("-C")
            .arg(&x)
            .status()
            .map_err(|e| e.to_string())?;
        if !ok.success() {
            return Err("couldn't unpack it".into());
        }
        let top = x.join("PeroxIDE");
        (
            top.join(format!("peroxide{exe}")),
            top.join("toolchain/bin"),
        )
    } else if name.ends_with(".deb") {
        let x = work.join("root");
        let ok = Command::new("dpkg")
            .arg("-x")
            .arg(package)
            .arg(&x)
            .status()
            .map_err(|e| e.to_string())?;
        if !ok.success() {
            return Err("couldn't unpack it".into());
        }
        (
            x.join("usr/bin/peroxide"),
            x.join("usr/lib/peroxide/toolchain/bin"),
        )
    } else {
        return Ok(false);
    };
    println!("smoke: {name}: making a new app and building it offline…");
    let home = work.join("home");
    // A clean environment, as a newly installed IDE has: none of the cargo and rustup
    // settings of the build running this (it's started from `cargo run`).
    let clean: Vec<(String, std::ffi::OsString)> = std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v)))
        .filter(|(k, _)| {
            let k = k.to_ascii_uppercase();
            !(k.starts_with("CARGO")
                || k.starts_with("RUSTUP")
                || k.starts_with("RUST")
                || k == "PATH")
        })
        .collect();
    let envs = [
        ("HOME", home.clone()),
        ("USERPROFILE", home.clone()),
        ("CARGO_HOME", home.join(".cargo")),
    ];
    let app = work.join("app");
    let out = Command::new(&ide)
        .env_clear()
        .envs(clean.iter().cloned())
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .args(["--new-app"])
        .arg(&app)
        .args(["--template", "records"])
        .envs(envs.iter().cloned())
        .output()
        .map_err(|e| format!("couldn't start {}: {e}", ide.display()))?;
    if !out.status.success() {
        return Err(format!(
            "--new-app failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let path = std::env::join_paths(std::iter::once(tc.clone()).chain(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    )))
    .map_err(|e| e.to_string())?;
    let out = Command::new(tc.join(format!("cargo{exe}")))
        .args(["build", "--offline"])
        .current_dir(&app)
        .env_clear()
        .envs(clean.iter().cloned())
        .envs(envs.iter().cloned())
        .env("PATH", path)
        .env("RUSTC", tc.join(format!("rustc{exe}")))
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let tail: Vec<&str> = err
            .lines()
            .filter(|l| l.starts_with("error"))
            .take(8)
            .collect();
        return Err(format!("the new app didn't build:\n{}", tail.join("\n")));
    }
    let _ = std::fs::remove_dir_all(&work);
    println!("smoke: {name}: the installed IDE made an app and built it offline");
    Ok(true)
}

/// The files that `include_bytes!("…")` and `include_str!("…")` in the `.rs` files under
/// `dir` name (relative to the file naming them) and that aren't there.
fn missing_includes(dir: &Path) -> Vec<String> {
    fn walk(d: &Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs")
                && let Ok(text) = std::fs::read_to_string(&p)
            {
                for mac in ["include_bytes!(\"", "include_str!(\""] {
                    for (at, _) in text.match_indices(mac) {
                        let rest = &text[at + mac.len()..];
                        let Some(end) = rest.find('"') else { continue };
                        let named = &rest[..end];
                        // `concat!(env!(…))` and the like aren't plain paths: skip them.
                        if named.contains('{') || named.starts_with('$') {
                            continue;
                        }
                        let file = p.parent().unwrap_or(d).join(named);
                        if !file.exists() {
                            out.push(format!("{} ({})", file.display(), p.display()));
                        }
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, &mut out);
    out
}

/// The runtime crates and a workspace manifest with the fields and dependency versions
/// they inherit.
fn sdk(root: &Path, out: &Path) -> Res<()> {
    let dir = out.join("sdk");
    let _ = std::fs::remove_dir_all(&dir);
    let ws_path = root.join("Cargo.toml");
    let ws = table(
        &std::fs::read_to_string(&ws_path).map_err(io(&ws_path))?,
        &ws_path,
    )?;
    let ws = ws
        .get("workspace")
        .and_then(|w| w.as_table())
        .ok_or("no [workspace]")?;
    let all_deps = ws
        .get("dependencies")
        .and_then(|d| d.as_table())
        .cloned()
        .unwrap_or_default();
    let mut deps = toml::Table::new();
    let crates = ["perox-ui", "perox-slint"];
    for c in crates {
        let src = root.join("crates").join(c);
        for part in ["Cargo.toml", "README.md"] {
            if src.join(part).is_file() {
                std::fs::create_dir_all(dir.join(c)).map_err(io(&dir))?;
                std::fs::copy(src.join(part), dir.join(c).join(part)).map_err(io(&src))?;
            }
        }
        // Its sources and every folder they read from (perox-ui's `fonts`, which
        // `include_bytes!` builds into the PDF writer, and `java`): only what a build of
        // the crate itself doesn't need stays behind. Copying `src` alone left the fonts
        // out, and no new app could build against the SDK.
        for e in std::fs::read_dir(&src).map_err(io(&src))?.flatten() {
            let name = e.file_name();
            let skip = ["tests", "examples", "benches", "target"];
            if e.path().is_dir() && !skip.iter().any(|s| name == *s) {
                copy_tree(&e.path(), &dir.join(c).join(&name), &[])?;
            }
        }
        // Every dependency it takes from the workspace, in every section.
        let m = src.join("Cargo.toml");
        let manifest = table(&std::fs::read_to_string(&m).map_err(io(&m))?, &m)?;
        let mut sections = vec![];
        for key in ["dependencies", "build-dependencies", "dev-dependencies"] {
            sections.extend(manifest.get(key).and_then(|d| d.as_table()).cloned());
        }
        if let Some(t) = manifest.get("target").and_then(|t| t.as_table()) {
            for v in t.values() {
                for key in ["dependencies", "build-dependencies", "dev-dependencies"] {
                    sections.extend(v.get(key).and_then(|d| d.as_table()).cloned());
                }
            }
        }
        for s in sections {
            for (name, spec) in s {
                let inherited = spec.get("workspace").and_then(|w| w.as_bool()) == Some(true);
                if inherited {
                    let v = all_deps.get(&name).ok_or(format!(
                        "{c} inherits `{name}`, which the workspace doesn't have"
                    ))?;
                    if v.get("path").is_some() {
                        return Err(format!(
                            "{c} depends on `{name}` by path: the SDK can't carry it"
                        ));
                    }
                    deps.insert(name, v.clone());
                }
            }
        }
    }
    let mut manifest = toml::Table::new();
    let mut w = toml::Table::new();
    w.insert("resolver".into(), "3".into());
    w.insert(
        "members".into(),
        toml::Value::Array(crates.iter().map(|c| (*c).into()).collect()),
    );
    // The SDK is MIT OR Apache-2.0, whatever the IDE's workspace says.
    let mut package = ws
        .get("package")
        .and_then(|p| p.as_table())
        .cloned()
        .unwrap_or_default();
    package.insert("license".into(), "MIT OR Apache-2.0".into());
    w.insert("package".into(), toml::Value::Table(package));
    w.insert("dependencies".into(), toml::Value::Table(deps));
    if let Some(l) = ws.get("lints") {
        w.insert("lints".into(), l.clone());
    }
    manifest.insert("workspace".into(), toml::Value::Table(w));
    let text = format!(
        "# The PeroxIDE runtime crates new apps depend on (MIT OR Apache-2.0), as installed\n# with the IDE. Made by perox-bundle from the PeroxIDE workspace.\n{}",
        toml::to_string(&manifest).map_err(|e| e.to_string())?
    );
    std::fs::write(dir.join("Cargo.toml"), text).map_err(io(&dir))?;
    for l in ["LICENSE-MIT", "LICENSE-APACHE"] {
        std::fs::copy(root.join(l), dir.join(l)).map_err(io(&root.join(l)))?;
    }
    // It must build where it's going: check it resolves on its own.
    let ok = Command::new(perox_build::tools::cargo().ok_or("no cargo")?)
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(&dir)
        .envs(perox_build::tools::env())
        .output()
        .map_err(|e| e.to_string())?;
    if !ok.status.success() {
        return Err(format!(
            "the SDK doesn't resolve: {}",
            String::from_utf8_lossy(&ok.stderr)
        ));
    }
    // And every file its sources build in is there (resolving doesn't read them).
    let missing = missing_includes(&dir);
    if !missing.is_empty() {
        return Err(format!(
            "the SDK's sources build in files it doesn't have: {}",
            missing.join(", ")
        ));
    }
    // PeroxIDE's copies of crates that need tools an Android device lacks; every app
    // patches them in (templates::android_section), so the same app builds anywhere.
    {
        for c in [
            "rfd",
            "i-slint-backend-android-activity",
            "i-slint-compiler",
        ] {
            copy_tree(
                &root.join("third_party").join(c),
                &dir.join("third_party").join(c),
                &["target", ".github"],
            )?;
        }
    }
    println!("  sdk: {}", crates.join(", "));
    Ok(())
}

/// rustup's install of the pinned Rust, minus its documentation.
fn toolchain(_root: &Path, out: &Path) -> Res<()> {
    let dir = out.join("toolchain");
    let _ = std::fs::remove_dir_all(&dir);
    let v = perox_build::tools::RUST_VERSION;
    let rustc = Command::new("rustup")
        .args(["which", "--toolchain", v, "rustc"])
        .output()
        .map_err(|e| {
            format!("rustup isn't installed (it's where the toolchain is copied from): {e}")
        })?;
    if !rustc.status.success() {
        return Err(format!(
            "Rust {v} isn't installed: rustup toolchain install {v}"
        ));
    }
    let rustc = PathBuf::from(String::from_utf8_lossy(&rustc.stdout).trim());
    let src = rustc
        .parent()
        .and_then(Path::parent)
        .ok_or("odd rustup layout")?;
    // Every component the set lists.
    for c in ["rustfmt", "clippy-driver", "rust-analyzer", "cargo"] {
        let exe = if cfg!(windows) {
            format!("{c}.exe")
        } else {
            c.to_owned()
        };
        if !src.join("bin").join(&exe).is_file() {
            return Err(format!(
                "{c} is missing from Rust {v}: rustup component add --toolchain {v} {c}"
            ));
        }
    }
    if !src.join("lib/rustlib/src").is_dir() {
        return Err(format!(
            "rust-src is missing: rustup component add --toolchain {v} rust-src"
        ));
    }
    let bytes = copy_tree(src, &dir, &["doc", "man"])?;
    llvm_tools_find_llvm(&dir)?;
    println!("  toolchain: Rust {v}, {} MB", bytes / 1_000_000);
    Ok(())
}

/// macOS: rust-objcopy and rust-lld (in `lib/rustlib/<host>/bin`) look for libLLVM in
/// `lib/rustlib/<host>/lib`, but it's in the toolchain's `lib`, so rustc's stripping of
/// a cross build (for Android) failed with a warning for every crate. They're also
/// told to look there, and signed again.
fn llvm_tools_find_llvm(dir: &Path) -> Res<()> {
    if !cfg!(target_os = "macos") {
        return Ok(());
    }
    let rustlib = dir.join("lib/rustlib");
    for host in std::fs::read_dir(&rustlib).map_err(io(&rustlib))?.flatten() {
        for tool in ["rust-objcopy", "rust-lld"] {
            let exe = host.path().join("bin").join(tool);
            if !exe.is_file() {
                continue;
            }
            for (cmd, args) in [
                (
                    "install_name_tool",
                    &["-add_rpath", "@loader_path/../../.."][..],
                ),
                ("codesign", &["--force", "--sign", "-"][..]),
            ] {
                let st = Command::new(cmd)
                    .args(args)
                    .arg(&exe)
                    .status()
                    .map_err(|e| format!("{cmd}: {e}"))?;
                if !st.success() {
                    return Err(format!("{cmd} failed on {}", exe.display()));
                }
            }
            // rust-lld is a driver: it answers once told which linker to be.
            let flavor: &[&str] = if tool == "rust-lld" {
                &["-flavor", "gnu"]
            } else {
                &[]
            };
            let ok = Command::new(&exe)
                .args(flavor)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success());
            if !ok {
                return Err(format!("{} still can't start", exe.display()));
            }
        }
    }
    Ok(())
}

/// The crates a new GUI app (any template) builds with, from cargo's cache after a
/// `cargo fetch` for every platform, and the lockfile that pins them.
fn crates(root: &Path, out: &Path) -> Res<()> {
    let dir = out.join("crates");
    let _ = std::fs::remove_dir_all(&dir);
    let work = out.join("lock-work");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(work.join("src")).map_err(io(&work))?;
    let sdk = out.join("sdk");
    let path = |c: &str| sdk.join(c).display().to_string().replace('\\', "/");
    // The templates' dependencies (apps/peroxide/src/templates.rs), with the SDK's
    // optional features too, so an app that turns them on is covered.
    std::fs::write(
        work.join("Cargo.toml"),
        format!(
            "[workspace]\n\n[package]\nname = \"{{{{NAME}}}}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nperox-ui = {{ path = \"{ui}\", features = [\"sqlite\"] }}\nslint = \"=1.19.0\"\n\n[build-dependencies]\nperox-slint = {{ path = \"{sl}\", features = [\"build\"] }}\n",
            ui = path("perox-ui"),
            sl = path("perox-slint"),
        ),
    )
    .map_err(io(&work))?;
    {
        // As templates::android_section adds to every app.
        let third = |c: &str| path(&format!("third_party/{c}"));
        let mut m = std::fs::read_to_string(work.join("Cargo.toml")).map_err(io(&work))?;
        m.push_str(&format!(
            "\n[target.'cfg(target_os = \"android\")'.dependencies]\nslint = {{ version = \"=1.19.0\", features = [\"backend-android-activity-06\"] }}\n\n[patch.crates-io]\nrfd = {{ path = \"{rfd}\" }}\ni-slint-backend-android-activity = {{ path = \"{sa}\" }}\ni-slint-compiler = {{ path = \"{sc}\" }}\n",
            rfd = third("rfd"),
            sa = third("i-slint-backend-android-activity"),
            sc = third("i-slint-compiler"),
        ));
        std::fs::write(work.join("Cargo.toml"), m).map_err(io(&work))?;
    }
    std::fs::write(work.join("src/main.rs"), "fn main() {}\n").map_err(io(&work))?;
    let cargo = perox_build::tools::cargo().ok_or("no cargo")?;
    let run = |args: &[&str]| -> Res<()> {
        let o = Command::new(&cargo)
            .args(args)
            .current_dir(&work)
            .envs(perox_build::tools::env())
            .output()
            .map_err(|e| e.to_string())?;
        if o.status.success() {
            Ok(())
        } else {
            Err(format!(
                "cargo {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&o.stderr)
            ))
        }
    };
    // `{{NAME}}` isn't a valid package name: lock as `app`, then put the placeholder back.
    let manifest = std::fs::read_to_string(work.join("Cargo.toml")).map_err(io(&work))?;
    std::fs::write(
        work.join("Cargo.toml"),
        manifest.replace("{{NAME}}", "peroxide-template-app"),
    )
    .map_err(io(&work))?;
    run(&["generate-lockfile"])?;
    run(&["fetch"])?;
    let lock = std::fs::read_to_string(work.join("Cargo.lock")).map_err(io(&work))?;
    std::fs::create_dir_all(&dir).map_err(io(&dir))?;
    std::fs::write(
        dir.join("gui.lock"),
        lock.replace("peroxide-template-app", "{{NAME}}"),
    )
    .map_err(io(&dir))?;
    // The .crate files and index entries cargo keeps for crates.io.
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cargo")))
        .ok_or("no CARGO_HOME")?;
    let registry = home.join("registry");
    let index_dir = std::fs::read_dir(registry.join("cache"))
        .map_err(io(&registry))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|n| n.starts_with("index.crates.io-"))
        .ok_or("no crates.io cache")?;
    let mut n = 0;
    let mut bytes = 0;
    let mut name = String::new();
    // And every sample's (samples/<name>/Cargo.lock).
    let mut all = lock.clone();
    if let Ok(rd) = std::fs::read_dir(out.join("samples")) {
        for e in rd.flatten() {
            if let Ok(l) = std::fs::read_to_string(e.path().join("Cargo.lock")) {
                all.push('\n');
                all.push_str(&l);
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    for line in all.lines() {
        if let Some(v) = line.strip_prefix("name = \"") {
            name = v.trim_end_matches('"').to_owned();
        } else if let Some(v) = line.strip_prefix("version = \"") {
            let version = v.trim_end_matches('"');
            let file = format!("{name}-{version}.crate");
            if !seen.insert(file.clone()) {
                continue;
            }
            let from = registry.join("cache").join(&index_dir).join(&file);
            if from.is_file() {
                let to = dir.join("cache").join(&index_dir).join(&file);
                std::fs::create_dir_all(to.parent().unwrap_or(&dir)).map_err(io(&dir))?;
                bytes += std::fs::copy(&from, &to).map_err(io(&from))?;
                n += 1;
                // Its index entry (sparse index cache layout: by name length).
                let lower = name.to_lowercase();
                let rel = match lower.len() {
                    1 => format!("1/{lower}"),
                    2 => format!("2/{lower}"),
                    3 => format!("3/{}/{lower}", &lower[..1]),
                    _ => format!("{}/{}/{lower}", &lower[..2], &lower[2..4]),
                };
                let idx = registry
                    .join("index")
                    .join(&index_dir)
                    .join(".cache")
                    .join(&rel);
                if idx.is_file() {
                    let to = dir.join("index").join(&index_dir).join(".cache").join(&rel);
                    std::fs::create_dir_all(to.parent().unwrap_or(&dir)).map_err(io(&dir))?;
                    std::fs::copy(&idx, &to).map_err(io(&idx))?;
                }
            }
        }
    }
    // The index's own settings: without them cargo won't use the cached entries offline.
    let config = registry.join("index").join(&index_dir).join("config.json");
    if config.is_file() {
        std::fs::copy(
            &config,
            dir.join("index").join(&index_dir).join("config.json"),
        )
        .map_err(io(&config))?;
    }
    let _ = std::fs::remove_dir_all(&work);
    let _ = root;
    println!("  crates: {n}, {} MB", bytes / 1_000_000);
    Ok(())
}

#[cfg(test)]
mod tests {

    #[test]
    fn samples_get_the_dev_profiles_of_crates_they_use() {
        let profiles: toml::Table = toml::from_str(
            "[candle-core]\nopt-level = 3\noverflow-checks = false\n[tract-core]\nopt-level = 3\n",
        )
        .unwrap();
        let used = ["candle-core".to_owned(), "serde".to_owned()].into();
        let got = super::dev_profiles_for(&profiles, &used);
        assert!(
            got.contains(
                "[profile.dev.package.candle-core]\nopt-level = 3\noverflow-checks = false\n"
            ),
            "{got}"
        );
        assert!(!got.contains("tract"), "{got}");
        assert_eq!(super::dev_profiles_for(&profiles, &Default::default()), "");
    }

    use super::*;

    /// perox-ui as the repository has it builds in its fonts; its `src` alone (what the
    /// SDK used to copy) is missing them.
    #[test]
    fn the_sdk_check_finds_missing_includes() {
        let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/perox-ui");
        assert!(
            missing_includes(&ui).is_empty(),
            "{:?}",
            missing_includes(&ui)
        );
        let tmp = std::env::temp_dir().join(format!("sdk-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        copy_tree(&ui.join("src"), &tmp.join("perox-ui/src"), &[]).unwrap();
        let missing = missing_includes(&tmp);
        assert!(
            missing.iter().any(|m| m.contains("NotoSans-Regular.ttf")),
            "{missing:?}"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
