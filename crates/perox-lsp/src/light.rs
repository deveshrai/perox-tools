//! Light analysis: rust-analyzer given only the crates a project's code can name.
//!
//! A window app's dependencies include its toolkit's whole platform layer: on macOS,
//! Slint brings AppKit and Foundation bindings (in two versions), winit, accessibility,
//! font shaping, GPU renderers and their shader compilers. Code in the app never names
//! them, but rust-analyzer loads and indexes every one, and a Starter app took 2.9 GB.
//! Phones and tablets (Android) have far less to spare, and stop apps that use much.
//!
//! So rust-analyzer is given a `rust-project.json` with the crate graph cargo reports,
//! less those layers: the project's own crates; every library they depend on directly,
//! always; and what those reach, except the platform and rendering crates in [`LEFT_OUT`]
//! (and not what a proc macro is built from: it's loaded built). Measured on a Starter
//! app: 44 crates of 349, 494 MB instead of 2,932 MB, with the same completions, hovers
//! and diagnostics. The compiler's check on save still builds everything, so its errors
//! are exactly cargo's.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// Crates left out when only reached through another library: name prefixes. They're
/// the layers under a GUI toolkit (windowing, OS bindings, renderers, fonts, image
/// codecs, accessibility, locale data), which app code doesn't name. A project that
/// depends on one of them directly keeps it.
pub const LEFT_OUT: &[&str] = &[
    // macOS and iOS bindings
    "objc2",
    "objc-sys",
    "block2",
    "dispatch",
    "core-foundation",
    "core-graphics",
    "core-text",
    "cocoa",
    "metal",
    "cgl",
    // Windows, Linux and Android platform layers
    "windows",
    "winapi",
    "wayland",
    "x11",
    "xkb",
    "zbus",
    "dbus",
    "android-activity",
    "ndk",
    "jni",
    // windowing and GL
    "winit",
    "glutin",
    "glow",
    "raw-window",
    "softbuffer",
    "libloading",
    "memmap2",
    "rustix",
    // renderers and GPU
    "femtovg",
    "skia",
    "wgpu",
    "naga",
    "ash",
    "gpu-alloc",
    "renderdoc",
    "spirv",
    "tiny-skia",
    "resvg",
    "usvg",
    "kurbo",
    "lyon",
    "i-slint-renderer-",
    "i-slint-backend-winit",
    "i-slint-backend-qt",
    "i-slint-backend-linuxkms",
    "i-slint-backend-android",
    "i-slint-backend-testing",
    // fonts and text shaping
    "read-fonts",
    "skrifa",
    "swash",
    "harfrust",
    "rustybuzz",
    "fontique",
    "parley",
    "ttf-parser",
    "fontdb",
    "font-types",
    "write-fonts",
    // images, colour management
    "image-webp",
    "moxcms",
    "pxfm",
    "zune",
    "fdeflate",
    // accessibility, menus, dialogs, clipboard
    "accesskit",
    "muda",
    "rfd",
    "arboard",
    "copypasta",
    "clipboard",
    // locale data and other large tables
    "icu",
    "unicode-",
    "chrono-tz",
    "rayon",
];

/// Whether `name` is in a left-out layer.
pub fn left_out(name: &str) -> bool {
    LEFT_OUT.iter().any(|p| name.starts_with(p)) || name.ends_with("_data")
}

/// What was written.
#[derive(Debug, Clone)]
pub struct Light {
    /// The `rust-project.json`.
    pub path: PathBuf,
    /// Crates rust-analyzer is given, and packages cargo reported.
    pub crates: usize,
    pub packages: usize,
    /// The project's generated code (its crates' build-script output folders): when it
    /// changes (a form edited, then built), rust-analyzer has to be told.
    pub generated: Vec<PathBuf>,
}

fn run(
    program: &Path,
    args: &[&str],
    dir: &Path,
    env: &[(String, String)],
) -> Result<String, String> {
    let out = perox_platform::command(program)
        .args(args)
        .current_dir(dir)
        .envs(env.iter().map(|(k, v)| (k, v)))
        .output()
        .map_err(|e| format!("{}: {e}", program.display()))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Writes `target_dir/rust-project.json` for the cargo project at `root`. `cargo` and
/// `env` are the toolchain's; `target_dir` is where rust-analyzer's own checks build
/// (its build scripts and proc macros are run and built there); `check` is the cargo
/// command the check on save runs (`check` or `clippy`): the same, so the generated
/// code it remakes is the code rust-analyzer reads (clippy's builds are kept apart).
/// `scope`: what the check covers, as cargo's arguments (`-p <package>`, on a device
/// with little room, for the app being edited in a workspace of several); empty for
/// cargo's default.
pub fn write(
    root: &Path,
    cargo: &Path,
    env: &[(String, String)],
    target_dir: &Path,
    check: &str,
    scope: &[String],
) -> Result<Light, String> {
    if let Some(l) = reuse(root, cargo, target_dir, check, scope) {
        return Ok(l);
    }
    let rustc = cargo.with_file_name(perox_platform::exe("rustc"));
    let host = run(&rustc, &["-vV"], root, env)?
        .lines()
        .find_map(|l| l.strip_prefix("host: ").map(str::to_owned))
        .ok_or("rustc didn't say its host")?;
    let sysroot = run(&rustc, &["--print", "sysroot"], root, env)?
        .trim()
        .to_owned();
    let meta: Value = serde_json::from_str(&run(
        cargo,
        &[
            "metadata",
            "--format-version",
            "1",
            "--filter-platform",
            &host,
        ],
        root,
        env,
    )?)
    .map_err(|e| format!("cargo metadata: {e}"))?;
    // Build scripts' results (OUT_DIR, cfgs, env) and built proc macros, from a check.
    let td = target_dir.to_string_lossy().into_owned();
    let out = run(cargo, &check_args(check, &td, scope), root, env)?;
    let (scripts, macros) = build_outputs(&out);
    let project = graph(&meta, &scripts, &macros, &sysroot)?;
    std::fs::create_dir_all(target_dir).map_err(|e| format!("{}: {e}", target_dir.display()))?;
    let path = target_dir.join("rust-project.json");
    let crates = project["crates"].as_array().map_or(0, Vec::len);
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&project).unwrap_or_default(),
    )
    .map_err(|e| format!("{}: {e}", path.display()))?;
    let generated = meta["workspace_members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| scripts.get(m.as_str()?)?["out_dir"].as_str())
        .map(PathBuf::from)
        .collect();
    let light = Light {
        path,
        crates,
        packages: meta["packages"].as_array().map_or(0, Vec::len),
        generated,
    };
    // What it was made from, so the next start can use it without the check.
    let manifests: Vec<String> = meta["workspace_members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| pkgs_manifest(&meta, m.as_str()?))
        .collect();
    let _ = std::fs::write(
        target_dir.join(MADE_FROM),
        json!({
            "check": check,
            "scope": scope,
            "cargo": cargo.to_string_lossy(),
            "manifests": manifests,
            "crates": light.crates,
            "packages": light.packages,
            "generated": light.generated,
        })
        .to_string(),
    );
    Ok(light)
}

/// Beside rust-project.json: what it was made from ([`reuse`]).
const MADE_FROM: &str = "light-made-from.json";

/// A check's arguments: `check` (`check` or `clippy`) of `scope` (cargo's own default
/// when empty), every target, JSON messages, in `target_dir`.
fn check_args<'a>(check: &'a str, target_dir: &'a str, scope: &'a [String]) -> Vec<&'a str> {
    let mut args = vec![check, "--message-format=json", "--all-targets"];
    args.extend(scope.iter().map(String::as_str));
    args.extend(["--target-dir", target_dir]);
    args
}

fn pkgs_manifest(meta: &Value, id: &str) -> Option<String> {
    meta["packages"]
        .as_array()?
        .iter()
        .find(|p| p["id"] == id)?["manifest_path"]
        .as_str()
        .map(str::to_owned)
}

/// The project file written last time, if it's still right: written by the same cargo
/// and check, after every manifest, Cargo.lock and cargo config last changed, with its
/// generated code and proc macros still there. Then rust-analyzer starts without waiting
/// for a check (the check on save keeps the generated code current).
fn reuse(
    root: &Path,
    cargo: &Path,
    target_dir: &Path,
    check: &str,
    scope: &[String],
) -> Option<Light> {
    let path = target_dir.join("rust-project.json");
    let made: Value =
        serde_json::from_slice(&std::fs::read(target_dir.join(MADE_FROM)).ok()?).ok()?;
    // (`scope` is missing from files written before it was: cargo's default.)
    let made_scope = made.get("scope").cloned().unwrap_or_else(|| json!([]));
    if made["check"] != check
        || made["cargo"] != json!(cargo.to_string_lossy())
        || made_scope != json!(scope)
    {
        return None;
    }
    let written = path.metadata().and_then(|m| m.modified()).ok()?;
    // At or after: a change in the same instant (coarse timestamps) counts as a change.
    let newer = |p: &Path| {
        p.metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t >= written)
    };
    let mut inputs: Vec<PathBuf> = vec![
        root.join("Cargo.toml"),
        root.join("Cargo.lock"),
        root.join(".cargo").join("config.toml"),
    ];
    inputs.extend(
        made["manifests"]
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .map(PathBuf::from),
    );
    if inputs.iter().any(|p| newer(p)) {
        return None;
    }
    let generated: Vec<PathBuf> = made["generated"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .map(PathBuf::from)
        .collect();
    if !generated.iter().all(|d| d.is_dir()) {
        return None;
    }
    let project: Value = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
    let macros_there = project["crates"].as_array()?.iter().all(|c| {
        c["proc_macro_dylib_path"]
            .as_str()
            .is_none_or(|p| Path::new(p).is_file())
    });
    macros_there.then(|| Light {
        path,
        crates: made["crates"].as_u64().unwrap_or(0) as usize,
        packages: made["packages"].as_u64().unwrap_or(0) as usize,
        generated,
    })
}

/// The project's generated code (its members' build-script output folders), found
/// with the check on save's command: for full analysis, which reads it but, like light
/// analysis, isn't told when it changes.
pub fn generated(
    root: &Path,
    cargo: &Path,
    env: &[(String, String)],
    target_dir: &Path,
    check: &str,
    scope: &[String],
) -> Vec<PathBuf> {
    let td = target_dir.to_string_lossy().into_owned();
    let Ok(out) = run(cargo, &check_args(check, &td, scope), root, env) else {
        return Vec::new();
    };
    let root_manifest = root.join("Cargo.toml");
    out.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|m| m["reason"] == "build-script-executed")
        .filter(|m| {
            // A member's: its package's manifest is in the project.
            m["package_id"]
                .as_str()
                .is_some_and(|id| id.starts_with("path+file://"))
                && m["out_dir"].as_str().is_some()
        })
        .filter_map(|m| m["out_dir"].as_str().map(PathBuf::from))
        .filter(|_| root_manifest.is_file())
        .collect()
}

/// Build-script results by package id, and proc-macro libraries by package id.
fn build_outputs(check: &str) -> (HashMap<String, Value>, HashMap<String, String>) {
    let mut scripts = HashMap::new();
    let mut macros = HashMap::new();
    for line in check.lines() {
        let Ok(m) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let id = m["package_id"].as_str().unwrap_or_default().to_owned();
        match m["reason"].as_str() {
            Some("build-script-executed") => {
                scripts.insert(id, m);
            }
            Some("compiler-artifact") if is_kind(&m["target"], "proc-macro") => {
                if let Some(f) = m["filenames"].as_array().and_then(|f| {
                    f.iter().filter_map(Value::as_str).find(|f| {
                        f.ends_with(".dylib") || f.ends_with(".so") || f.ends_with(".dll")
                    })
                }) {
                    macros.insert(id, f.to_owned());
                }
            }
            _ => {}
        }
    }
    (scripts, macros)
}

fn is_kind(target: &Value, kind: &str) -> bool {
    target["kind"]
        .as_array()
        .is_some_and(|k| k.iter().any(|x| x == kind))
}

fn lib_target(pkg: &Value) -> Option<&Value> {
    pkg["targets"].as_array()?.iter().find(|t| {
        ["lib", "rlib", "proc-macro", "dylib", "cdylib", "staticlib"]
            .iter()
            .any(|k| is_kind(t, k))
    })
}

fn dep_is(d: &Value, kinds: &[Option<&str>]) -> bool {
    d["dep_kinds"]
        .as_array()
        .is_some_and(|ks| ks.iter().any(|k| kinds.contains(&k["kind"].as_str())))
}

/// The rust-project.json: the members' targets, and the libraries they reach.
fn graph(
    meta: &Value,
    scripts: &HashMap<String, Value>,
    macros: &HashMap<String, String>,
    sysroot: &str,
) -> Result<Value, String> {
    let pkgs: HashMap<&str, &Value> = meta["packages"]
        .as_array()
        .ok_or("no packages")?
        .iter()
        .filter_map(|p| Some((p["id"].as_str()?, p)))
        .collect();
    let nodes: HashMap<&str, &Value> = meta["resolve"]["nodes"]
        .as_array()
        .ok_or("no resolve graph")?
        .iter()
        .filter_map(|n| Some((n["id"].as_str()?, n)))
        .collect();
    let members: BTreeSet<&str> = meta["workspace_members"]
        .as_array()
        .ok_or("no workspace members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let name = |id: &str| {
        pkgs.get(id)
            .and_then(|p| p["name"].as_str())
            .unwrap_or_default()
    };
    let deps_of = |id: &str| -> Vec<&Value> {
        nodes
            .get(id)
            .and_then(|n| n["deps"].as_array())
            .map(|d| d.iter().collect())
            .unwrap_or_default()
    };

    // What's kept: members, their direct dependencies (dev ones too), and what normal
    // dependencies reach outside the left-out layers. A proc macro's own dependencies
    // aren't followed: it's loaded built.
    let mut keep: BTreeSet<&str> = members.clone();
    let mut todo: Vec<&str> = Vec::new();
    for m in &members {
        for d in deps_of(m) {
            if dep_is(d, &[None, Some("dev")])
                && let Some(id) = d["pkg"].as_str()
                && keep.insert(id)
            {
                todo.push(id);
            }
        }
    }
    while let Some(id) = todo.pop() {
        if pkgs
            .get(id)
            .is_some_and(|p| lib_target(p).is_some_and(|t| is_kind(t, "proc-macro")))
        {
            continue;
        }
        for d in deps_of(id) {
            let Some(dep) = d["pkg"].as_str() else {
                continue;
            };
            if dep_is(d, &[None]) && !left_out(name(dep)) && keep.insert(dep) {
                todo.push(dep);
            }
        }
    }

    // One crate per library (and per member target), in a stable order.
    let mut crates: Vec<Value> = Vec::new();
    let mut lib_index: HashMap<&str, usize> = HashMap::new();
    // (package, crate, uses the package's library, takes dev-dependencies)
    let mut member_targets: Vec<(&str, usize, bool, bool)> = Vec::new();
    for id in &keep {
        let Some(p) = pkgs.get(id) else { continue };
        let member = members.contains(id);
        let mut targets: Vec<&Value> = lib_target(p).into_iter().collect();
        if member {
            for t in p["targets"].as_array().into_iter().flatten() {
                if ["bin", "example", "test", "bench"]
                    .iter()
                    .any(|k| is_kind(t, k))
                {
                    targets.push(t);
                }
            }
        }
        for t in targets {
            let is_lib = lib_target(p).is_some_and(|l| std::ptr::eq(l, t));
            let dev = ["example", "test", "bench"].iter().any(|k| is_kind(t, k));
            let i = crates.len();
            crates.push(crate_json(
                p,
                t,
                member,
                dev,
                nodes.get(id),
                scripts.get(*id),
                macros.get(*id),
            ));
            if is_lib {
                lib_index.insert(id, i);
            }
            if member {
                member_targets.push((id, i, !is_lib, dev));
            }
        }
    }
    // Dependencies between them.
    for id in &keep {
        let lib = lib_index.get(id).copied();
        let own: Vec<(usize, bool, bool)> = member_targets
            .iter()
            .filter(|(p, ..)| p == id)
            .map(|(_, i, uses_lib, dev)| (*i, *uses_lib, *dev))
            .collect();
        let targets: Vec<(usize, bool, bool)> = if own.is_empty() {
            lib.map(|i| vec![(i, false, false)]).unwrap_or_default()
        } else {
            own
        };
        for (i, uses_lib, dev) in targets {
            let mut list = Vec::new();
            // A member's binaries, examples and tests use its library.
            if uses_lib && let Some(l) = lib {
                let n = crates[l]["display_name"].clone();
                list.push(json!({ "crate": l, "name": n }));
            }
            for d in deps_of(id) {
                let kinds: &[Option<&str>] = if dev { &[None, Some("dev")] } else { &[None] };
                if !dep_is(d, kinds) {
                    continue;
                }
                if let Some(j) = d["pkg"].as_str().and_then(|p| lib_index.get(p)) {
                    list.push(json!({ "crate": j, "name": d["name"] }));
                }
            }
            crates[i]["deps"] = Value::Array(list);
        }
    }
    Ok(json!({
        "sysroot": sysroot,
        "sysroot_src": format!("{sysroot}/lib/rustlib/src/rust/library"),
        "crates": crates,
    }))
}

fn crate_json(
    p: &Value,
    t: &Value,
    member: bool,
    dev: bool,
    node: Option<&&Value>,
    script: Option<&Value>,
    proc_macro: Option<&String>,
) -> Value {
    let src = t["src_path"].as_str().unwrap_or_default();
    let mut cfg: Vec<String> = node
        .and_then(|n| n["features"].as_array())
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|f| format!("feature=\"{f}\""))
        .collect();
    cfg.push("debug_assertions".into());
    if dev && !is_kind(t, "example") {
        cfg.push("test".into());
    }
    let mut env: BTreeMap<String, String> = BTreeMap::new();
    let manifest = p["manifest_path"].as_str().unwrap_or_default();
    env.insert(
        "CARGO_PKG_NAME".into(),
        p["name"].as_str().unwrap_or_default().into(),
    );
    env.insert(
        "CARGO_PKG_VERSION".into(),
        p["version"].as_str().unwrap_or_default().into(),
    );
    env.insert(
        "CARGO_MANIFEST_DIR".into(),
        Path::new(manifest)
            .parent()
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    let target_name = t["name"].as_str().unwrap_or_default().replace('-', "_");
    env.insert("CARGO_CRATE_NAME".into(), target_name.clone());
    let mut include = vec![
        Path::new(src)
            .parent()
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_default(),
    ];
    if let Some(s) = script {
        if let Some(out) = s["out_dir"].as_str() {
            env.insert("OUT_DIR".into(), out.into());
            include.push(out.into());
        }
        for kv in s["env"].as_array().into_iter().flatten() {
            if let (Some(k), Some(v)) = (kv[0].as_str(), kv[1].as_str()) {
                env.insert(k.into(), v.into());
            }
        }
        cfg.extend(
            s["cfgs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned),
        );
    }
    let mut c = json!({
        "display_name": target_name,
        "root_module": src,
        "edition": t["edition"].as_str().unwrap_or("2021"),
        "deps": [],
        "cfg": cfg,
        "env": env,
        "is_workspace_member": member,
        "is_proc_macro": is_kind(t, "proc-macro"),
        "source": { "include_dirs": include, "exclude_dirs": [] },
    });
    if let Some(dylib) = proc_macro {
        c["proc_macro_dylib_path"] = json!(dylib);
    }
    c
}

/// A cargo JSON message with every span's `file_name` made absolute (from `root`).
/// rust-analyzer resolves a check's file names against its project file's folder, which
/// for light analysis isn't the project's.
/// `<root> -- <program> <args…>`: runs the program (cargo check or clippy with JSON
/// messages), passing its output on with every file name made absolute against
/// `root`. Rust-analyzer's check on save under light analysis runs through this, as
/// `peroxide --absolute-cargo-messages` or, where the IDE can't be run as a program
/// (Android), as `perox-cargo-paths`. Returns the exit code.
pub fn run_with_absolute_paths(args: &[std::ffi::OsString]) -> i32 {
    use std::io::{BufRead, Write};
    let (Some(root), Some(program)) = (args.first(), args.get(2)) else {
        eprintln!("usage: perox-cargo-paths <root> -- <program> <args…>");
        return 2;
    };
    let root = std::path::PathBuf::from(root);
    let mut child = match perox_platform::command(program)
        .args(&args[3..])
        .stdout(std::process::Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}: {e}", program.to_string_lossy());
            return 1;
        }
    };
    if let Some(out) = child.stdout.take() {
        let mut stdout = std::io::stdout().lock();
        for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
            let _ = writeln!(stdout, "{}", absolute_spans(&line, &root));
        }
    }
    child.wait().ok().and_then(|s| s.code()).unwrap_or(1)
}

pub fn absolute_spans(line: &str, root: &Path) -> String {
    let Ok(mut m) = serde_json::from_str::<Value>(line) else {
        return line.to_owned();
    };
    if m["reason"] != "compiler-message" {
        return line.to_owned();
    }
    fn fix(v: &mut Value, root: &Path) {
        if let Some(spans) = v["spans"].as_array_mut() {
            for s in spans {
                if let Some(f) = s["file_name"].as_str()
                    && Path::new(f).is_relative()
                {
                    s["file_name"] = json!(root.join(f).to_string_lossy());
                }
                if s["expansion"].is_object() {
                    let mut e = s["expansion"]["span"].take();
                    let mut wrap = json!({ "spans": [e.take()] });
                    fix(&mut wrap, root);
                    s["expansion"]["span"] = wrap["spans"][0].take();
                }
            }
        }
        if let Some(children) = v["children"].as_array_mut() {
            for c in children {
                fix(c, root);
            }
        }
    }
    fix(&mut m["message"], root);
    m.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_layers_are_left_out() {
        for n in [
            "objc2-app-kit",
            "winit",
            "accesskit_macos",
            "icu_decimal_data",
            "i-slint-renderer-skia",
        ] {
            assert!(left_out(n), "{n}");
        }
        for n in [
            "slint",
            "i-slint-core",
            "perox-ui",
            "serde",
            "image",
            "tokio",
        ] {
            assert!(!left_out(n), "{n}");
        }
    }

    #[test]
    fn spans_become_absolute() {
        // Paths as the OS writes them: a relative one is joined to the root; an absolute
        // one (a library's) is kept.
        let root = std::env::temp_dir().join("p");
        let lib = std::env::temp_dir().join("abs").join("lib.rs");
        let rel = Path::new("src").join("main.rs");
        let line = json!({ "reason": "compiler-message", "message": {
            "spans": [{ "file_name": rel.to_string_lossy() }],
            "children": [{ "spans": [{ "file_name": lib.to_string_lossy() }] }] } })
        .to_string();
        let out: Value = serde_json::from_str(&absolute_spans(&line, &root)).unwrap();
        assert_eq!(
            out["message"]["spans"][0]["file_name"],
            json!(root.join(&rel).to_string_lossy())
        );
        assert_eq!(
            out["message"]["children"][0]["spans"][0]["file_name"],
            json!(lib.to_string_lossy())
        );
        // Anything else passes through as it was.
        assert_eq!(absolute_spans("not json", &root), "not json");
    }

    #[test]
    fn the_last_project_file_is_reused_until_an_input_changes() {
        use std::time::{Duration, SystemTime};
        let dir = std::env::temp_dir().join(format!("perox-light-reuse-{}", std::process::id()));
        let target = dir.join("target").join("rust-analyzer");
        let out = dir.join("out");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        let old = SystemTime::now() - Duration::from_secs(60);
        for f in ["Cargo.toml", "Cargo.lock"] {
            std::fs::write(dir.join(f), "").unwrap();
            std::fs::File::options()
                .write(true)
                .open(dir.join(f))
                .unwrap()
                .set_modified(old)
                .unwrap();
        }
        std::fs::write(target.join("rust-project.json"), r#"{"crates":[]}"#).unwrap();
        let half = SystemTime::now() - Duration::from_secs(30);
        std::fs::File::options()
            .write(true)
            .open(target.join("rust-project.json"))
            .unwrap()
            .set_modified(half)
            .unwrap();
        let cargo = Path::new("/toolchain/bin/cargo");
        let made = json!({ "check": "clippy", "cargo": cargo.to_string_lossy(),
            "manifests": [dir.join("Cargo.toml").to_string_lossy()], "crates": 44, "packages": 349,
            "generated": [out.to_string_lossy()] });
        std::fs::write(target.join(MADE_FROM), made.to_string()).unwrap();

        let l = reuse(&dir, cargo, &target, "clippy", &[]).expect("nothing changed");
        assert_eq!((l.crates, l.packages, l.generated.len()), (44, 349, 1));
        // Another check command, or another cargo: made again.
        assert!(reuse(&dir, cargo, &target, "check", &[]).is_none());
        assert!(reuse(&dir, Path::new("/other/cargo"), &target, "clippy", &[]).is_none());
        // Checks of one app of a workspace (Android), not all: made again.
        let one = ["-p".to_owned(), "app".to_owned()];
        assert!(reuse(&dir, cargo, &target, "clippy", &one).is_none());
        // A manifest changed since (a dependency added): made again.
        std::fs::write(dir.join("Cargo.toml"), "[dependencies]").unwrap();
        assert!(reuse(&dir, cargo, &target, "clippy", &[]).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn checks_cover_the_scope_given() {
        let one = ["-p".to_owned(), "app".to_owned()];
        assert_eq!(
            check_args("clippy", "/t", &one),
            [
                "clippy",
                "--message-format=json",
                "--all-targets",
                "-p",
                "app",
                "--target-dir",
                "/t"
            ]
        );
        assert!(!check_args("check", "/t", &[]).contains(&"-p"));
    }

    /// A small cargo graph: app → slint → (winit, i-slint-core); app → image (direct, kept
    /// though it's left out when only reached); a proc macro whose deps aren't followed.
    #[test]
    fn the_graph_keeps_what_code_can_name() {
        let pkg = |id: &str, kind: &str| {
            json!({ "id": id, "name": id, "version": "1.0.0", "manifest_path": format!("/r/{id}/Cargo.toml"),
                    "targets": [{ "name": id, "kind": [kind], "src_path": format!("/r/{id}/src/lib.rs"), "edition": "2021" }] })
        };
        let dep = |id: &str| json!({ "pkg": id, "name": id.replace('-', "_"), "dep_kinds": [{ "kind": null }] });
        let meta = json!({
            "packages": [pkg("app", "bin"), pkg("slint", "lib"), pkg("winit", "lib"), pkg("i-slint-core", "lib"),
                         pkg("image-webp", "lib"), pkg("mac", "proc-macro"), pkg("syn", "lib")],
            "workspace_members": ["app"],
            "resolve": { "nodes": [
                { "id": "app", "deps": [dep("slint"), dep("image-webp")], "features": [] },
                { "id": "slint", "deps": [dep("winit"), dep("i-slint-core"), dep("mac")], "features": ["std"] },
                { "id": "winit", "deps": [], "features": [] },
                { "id": "i-slint-core", "deps": [], "features": [] },
                { "id": "image-webp", "deps": [], "features": [] },
                { "id": "mac", "deps": [dep("syn")], "features": [] },
                { "id": "syn", "deps": [], "features": [] }
            ] }
        });
        let g = graph(&meta, &HashMap::new(), &HashMap::new(), "/sys").unwrap();
        let names: BTreeSet<String> = g["crates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["display_name"].as_str().unwrap().to_owned())
            .collect();
        let want: BTreeSet<String> = ["app", "slint", "i_slint_core", "image_webp", "mac"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(names, want);
    }
}
