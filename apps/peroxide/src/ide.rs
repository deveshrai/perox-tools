//! IDE commands: projects, files, editing, building, problems. Menus, shortcuts, the
//! palette and agents all use these. Agents' file access is limited to the project.
//! Lines and columns in arguments and results are 1-based, as people count them.

use std::path::{Path, PathBuf};

use perox_build::{Job, Kind};
use perox_core::{Access, CommandBus, CommandError, CommandSpec, Invocation, Origin};
use perox_editor::{Change, Pos, Request};
use perox_project::Project;
use serde_json::{Value, json};

use crate::commands::AppState;
use crate::docs::DocId;

/// Something only the layout can do; queued by commands, done by the app after them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutRequest {
    ShowDoc(DocId),
    CloseDoc(DocId),
    ShowOutput,
    ShowReferences,
    ShowTerminal,
    ShowSourceControl,
    ShowPane(crate::layout::Pane),
}

/// The current cargo job and what it printed.
/// From the packaging thread: `Ok(log line)`, then `Err(result)` at the end.
pub type PackMsg = Result<String, Result<Vec<PathBuf>, String>>;

#[derive(Debug, Default)]
pub struct BuildState {
    pub job: Option<Job>,
    pub output: Vec<String>,
    pub diagnostics: Vec<perox_build::Diagnostic>,
    /// The last finished job and whether it succeeded.
    pub last: Option<(Kind, bool)>,
    /// The last job was stopped on request (so its ending isn't reported as a failure).
    pub stopped: bool,
    /// The Test Explorer; it reads the output of test runs.
    pub tests: crate::testing::Tests,
    /// Executables the current (or last) job built.
    pub artifacts: Vec<perox_build::Artifact>,
    /// Package these once the release build that's running succeeds (Build › Package App).
    pub package_after: Option<(PathBuf, Vec<perox_package::Format>)>,
    /// Run of a console program: the build is going, then this binary (and its
    /// arguments) starts in the terminal panel (see [`run_built`]).
    pub run_in_terminal: Option<(String, Vec<String>)>,
    /// The console program Run started in the terminal (Stop sends it Ctrl+C).
    pub in_terminal: Option<String>,
    /// Android: Run's build of an app's library is going; then it's packaged as an
    /// APK and handed to Android's installer (android.rs).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub install_after: Option<perox_package::AppInfo>,
    /// Package App with an APK on a desktop: the app's library is being built for
    /// Android; then the rest (see [`android_built`]).
    pub android_package: Option<AndroidPackage>,
    /// That library, stripped, for the packager.
    pub android_lib: Option<PathBuf>,
    /// Packaging running on a thread: its log lines, then the result.
    pub packaging: Option<std::sync::mpsc::Receiver<PackMsg>>,
    /// What the last packaging made, or why it failed.
    pub packaged: Option<Result<Vec<PathBuf>, String>>,
}

/// Package App's Android build on a desktop: what to package once it's done.
#[derive(Debug)]
pub struct AndroidPackage {
    pub app: PathBuf,
    pub formats: Vec<perox_package::Format>,
    pub ndk: perox_build::ndk::Ndk,
}

impl BuildState {
    pub fn running(&self) -> Option<Kind> {
        self.job.as_ref().map(|j| j.kind)
    }

    /// Collects packaging's log; returns the result when it finished this frame.
    pub fn poll_packaging(&mut self) -> Option<Result<Vec<PathBuf>, String>> {
        let rx = self.packaging.as_ref()?;
        let mut done = None;
        while let Ok(m) = rx.try_recv() {
            match m {
                Ok(line) => self.output.push(line),
                Err(result) => done = Some(result),
            }
        }
        let result = done?;
        self.packaging = None;
        match &result {
            Ok(files) => self
                .output
                .push(format!("── packaged: {} file(s) ──", files.len())),
            Err(e) => {
                self.output.push(e.clone());
                self.output.push("── packaging failed ──".into());
            }
        }
        self.packaged = Some(result.clone());
        Some(result)
    }

    /// Collects new output; returns `Some(success)` when the job finished this frame.
    pub fn poll(&mut self) -> Option<(Kind, bool)> {
        let job = self.job.as_mut()?;
        let kind = job.kind;
        let mut finished = None;
        for e in job.poll() {
            match e {
                perox_build::Event::Line(l) => {
                    if kind == Kind::Test {
                        self.tests.feed(&l);
                    }
                    if self.output.len() >= 20_000 {
                        self.output.drain(..5_000);
                    }
                    self.output.push(l);
                }
                // The same message at the same place once (Slint repeats some).
                perox_build::Event::Diagnostic(d) => {
                    if !self.diagnostics.iter().any(|x| {
                        x.file == d.file
                            && x.line == d.line
                            && x.column == d.column
                            && x.message == d.message
                    }) {
                        self.diagnostics.push(d)
                    }
                }
                perox_build::Event::Artifact(a) => self.artifacts.push(a),
                perox_build::Event::Finished { success } => finished = Some(success),
            }
        }
        let success = finished?;
        // Stopped on request: not a failure, whatever cargo's exit code says.
        let stopped = self.job.as_ref().is_some_and(|j| j.was_stopped());
        self.stopped = stopped;
        self.job = None;
        if kind == Kind::Test {
            self.tests.finish();
        }
        self.last = Some((kind, success));
        // Old builds go (a profile still building is left alone).
        crate::build_cache::tidy_in_background();
        self.output.push(String::new());
        self.output.push(format!(
            "── cargo {} {} ──",
            kind.verb(),
            if stopped {
                "stopped"
            } else if success {
                "finished"
            } else {
                "failed"
            }
        ));
        Some((kind, success))
    }
}

/// A save's error; if the file changed on disk, the window also asks the person what
/// to do (overwrite or reload).
pub(crate) fn conflict(s: &mut AppState, id: DocId, e: String) -> CommandError {
    if e.contains(crate::docs::CHANGED_ON_DISK) {
        s.save_conflict = Some(id);
    }
    err(e)
}

fn err(msg: impl Into<String>) -> CommandError {
    CommandError::Failed(msg.into())
}

fn opt_usize(inv: &Invocation, name: &str) -> Option<usize> {
    inv.args
        .get(name)
        .and_then(Value::as_u64)
        .map(|n| n as usize)
}

/// Resolves a path argument against the project. Agents may only reach inside it.
pub fn resolve(s: &AppState, inv: &Invocation, name: &str) -> Result<PathBuf, CommandError> {
    let raw = inv.str_arg(name)?;
    let root = s.project.as_ref().map(|p| p.root.clone());
    let path = match (&root, Path::new(raw).is_absolute()) {
        (_, true) => PathBuf::from(raw),
        (Some(r), false) => r.join(raw),
        (None, false) => {
            return Err(err(
                "No project is open; use an absolute path or open a project first.",
            ));
        }
    };
    if matches!(inv.origin, Origin::Agent { .. }) {
        let Some(root) = root else {
            return Err(err(
                "No project is open. Agents can only use files inside the open project.",
            ));
        };
        // Compared as real paths: the same folder reached through a symlink (macOS's
        // /tmp, a linked home or projects folder) is inside, and a symlink in the
        // project that leads out of it isn't.
        if !real_path(&path).starts_with(real_path(&root)) {
            return Err(err(format!(
                "{} is outside the project ({}).",
                path.display(),
                root.display()
            )));
        }
    }
    Ok(path)
}

/// `path` with `.`, `..` and symlinks resolved: its nearest existing ancestor's real
/// path, and the rest (not made yet) as written.
pub fn real_path(path: &Path) -> PathBuf {
    let normal = normalize(path);
    let mut existing = normal.as_path();
    let mut rest = Vec::new();
    loop {
        if let Ok(real) = existing.canonicalize() {
            return rest.iter().rev().fold(real, |p, c| p.join(c));
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_owned());
                existing = parent;
            }
            _ => return normal,
        }
    }
}

/// Removes `.` and `..` without touching the disk (the file may not exist yet).
/// Resolves `.` and `..` without touching the disk.
pub fn normalize_path(p: &Path) -> PathBuf {
    normalize(p)
}

fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

fn rel(s: &AppState, p: &Path) -> String {
    s.project
        .as_ref()
        .and_then(|pr| p.strip_prefix(&pr.root).ok())
        .unwrap_or(p)
        .display()
        .to_string()
}

/// Opens (or focuses) a file and optionally moves the cursor to a 1-based line/column.
pub fn open_file(
    s: &mut AppState,
    path: &Path,
    line: Option<usize>,
    col: Option<usize>,
) -> Result<DocId, CommandError> {
    let (id, new) = s.docs.open(path).map_err(err)?;
    if new {
        s.lsp.did_open(id, &s.docs);
    }
    if let (Some(line), Some(doc)) = (line, s.docs.get_mut(id)) {
        doc.editor
            .goto(line.saturating_sub(1), col.unwrap_or(1).saturating_sub(1));
    }
    if let Some(doc) = s.docs.get_mut(id) {
        doc.editor.focus_requested = true;
    }
    s.active_doc = Some(id);
    s.layout_requests.push(LayoutRequest::ShowDoc(id));
    Ok(id)
}

pub fn open_project(s: &mut AppState, path: &Path) -> Result<Value, CommandError> {
    // Without a working cargo (none yet, a broken one, or a Cargo.toml with a mistake
    // in it) the project still opens from its folder, so it can be edited and fixed.
    let (project, limited) = match perox_build::tools::cargo() {
        Some(cargo) => match Project::open(path, &cargo) {
            Ok(p) => (p, None),
            Err(e) => (Project::open_without_cargo(path).map_err(err)?, Some(e)),
        },
        None => (
            Project::open_without_cargo(path).map_err(err)?,
            Some("Rust isn't installed".to_owned()),
        ),
    };
    // The project being left: its session is saved, then its files close (opening it
    // again brings them back). Ones with unsaved changes stay open.
    s.save_session();
    if let Some(old) = s.project.as_ref().map(|p| p.root.clone())
        && old != project.root
    {
        let leaving: Vec<DocId> = s
            .docs
            .list
            .iter()
            .filter(|d| d.path.starts_with(&old) && !d.is_dirty())
            .map(|d| d.id)
            .collect();
        for id in leaving {
            let _ = close_doc(s, id, false);
        }
    }
    // Ready-made parts an older PeroxIDE copied in, unchanged since, are brought up to date.
    let upgraded = perox_designer::ready::upgrade(&project.root);
    s.tree = Some(project.file_tree(20_000));
    s.files = project.files(50_000);
    s.lsp.start(&project.root);
    s.build.diagnostics.clear();
    s.build.tests.reset();
    let saved = s
        .settings
        .sessions
        .get(&project.root)
        .map(|x| x.breakpoints.clone())
        .unwrap_or_default();
    s.debug.reset(saved);
    let mut info = project_info(&project);
    if let Some(why) = &limited {
        info["without_cargo"] = json!(why);
    }
    s.status = match &limited {
        None => format!("Opened {}", project.name),
        Some(why) => format!(
            "Opened {} without cargo ({}): editing and designing work; to build, fix Cargo.toml or use Tools › Set Up",
            project.name,
            why.lines().next().unwrap_or("cargo couldn't read it")
        ),
    };
    if !upgraded.is_empty() {
        s.status.push_str(&format!(
            " · updated the navigation part ({} file{})",
            upgraded.len(),
            if upgraded.len() == 1 { "" } else { "s" }
        ));
    }
    s.settings.remember_project(&project.root);
    s.watcher = crate::watcher::Watcher::new(&project.root, s.ctx.clone());
    s.git = crate::git::Git::open(&project.root);
    s.git.refresh(&s.ctx);
    let session = s
        .settings
        .sessions
        .get(&project.root)
        .cloned()
        .unwrap_or_default();
    s.project = Some(project);
    for path in session.open.iter().filter(|p| p.is_file()) {
        let _ = open_file(s, path, None, None);
    }
    if let Some(active) = session.active.filter(|p| p.is_file()) {
        let _ = open_file(s, &active, None, None);
    }
    Ok(info)
}

fn project_info(p: &Project) -> Value {
    json!({
        "root": p.root,
        "name": p.name,
        "packages": p.packages.iter().map(|pk| json!({
            "name": pk.name,
            "targets": pk.targets.iter().map(|t| json!({ "name": t.name, "kind": t.kind, "src": t.src_path })).collect::<Vec<_>>()
        })).collect::<Vec<_>>()
    })
}

/// On Android, refuses while the toolchain the APK carries is still being unpacked.
fn toolchain_ready() -> Result<(), CommandError> {
    #[cfg(target_os = "android")]
    if let Some(why) = crate::android::bundle_not_ready() {
        return Err(err(why));
    }
    Ok(())
}

fn start_build(s: &mut AppState, kind: Kind) -> Result<Value, CommandError> {
    start_build_with(s, kind, &[])
}

/// Starts `cargo <kind> <args…>` after saving every file.
pub fn start_build_with(
    s: &mut AppState,
    kind: Kind,
    args: &[String],
) -> Result<Value, CommandError> {
    start_build_env(s, kind, args, &[])
}

/// [`start_build_with`], with environment variables for cargo and the program.
pub fn start_build_env(
    s: &mut AppState,
    kind: Kind,
    args: &[String],
    env: &[(String, String)],
) -> Result<Value, CommandError> {
    toolchain_ready()?;
    let root = s
        .project
        .as_ref()
        .map(|p| p.root.clone())
        .ok_or_else(|| err("No project is open."))?;
    let cargo = perox_build::tools::cargo().ok_or_else(|| {
        err("Rust isn't installed, so there's no cargo to build with: Tools › Set Up installs it.")
    })?;
    // Save everything first, as people expect.
    let dirty: Vec<DocId> = s
        .docs
        .list
        .iter()
        .filter(|d| d.is_dirty())
        .map(|d| d.id)
        .collect();
    for id in dirty {
        s.docs.save(id).map_err(|e| conflict(s, id, e))?;
        s.lsp.did_save(id, &s.docs);
        s.git.refresh(&s.ctx);
    }
    if let Some(job) = &mut s.build.job {
        job.stop();
    }
    s.build.tests.finish(); // a test run that was going on has ended
    // Not while the shared build folder is being tidied (after the last build).
    crate::build_cache::wait_idle();
    let ctx = s.ctx.clone();
    let job = Job::start_env(&cargo, &root, kind, args, env, move || {
        ctx.request_repaint_after(crate::perf::WAKE)
    })
    .map_err(|e| err(e.to_string()))?;
    s.build.job = Some(job);
    s.build.output.clear();
    s.build.diagnostics.clear();
    s.build.artifacts.clear();
    s.build.output.push(format!("── cargo {} ──", kind.verb()));
    s.layout_requests.push(LayoutRequest::ShowOutput);
    s.status = format!("cargo {}…", kind.verb());
    Ok(
        json!({ "started": format!("cargo {}", kind.verb()), "hint": "Call build.output (or problems.list) for results; build.status says when it's done." }),
    )
}

fn has_package(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("Cargo.toml"))
        .is_ok_and(|t| t.lines().any(|l| l.trim() == "[package]"))
}

/// In a workspace (no `[package]` of its own), the app of the file being edited: its
/// folder and what its manifest says. `None` for a single-package project, or when the
/// file being edited isn't in one of the workspace's packages.
pub fn active_app(s: &AppState) -> Option<(PathBuf, perox_package::AppInfo)> {
    let root = s.project.as_ref()?.root.clone();
    if has_package(&root) {
        return None;
    }
    let dir = s.active_doc.and_then(|id| s.docs.get(id)).and_then(|d| {
        d.path
            .ancestors()
            .take_while(|a| a.starts_with(&root) && *a != root)
            .find(|a| has_package(a))
            .map(Path::to_path_buf)
    })?;
    let info = perox_package::AppInfo::load(&dir, &root.join("target")).ok()?;
    Some((dir, info))
}

/// The samples installed with PeroxIDE: (folder name, title, description).
pub fn samples_list() -> Vec<(String, String, String)> {
    let Some(dir) = perox_build::tools::bundled("samples") else {
        return Vec::new();
    };
    let mut out: Vec<(String, String, String)> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let info = perox_package::AppInfo::load(&p, &p.join("target")).ok()?;
            Some((
                e.file_name().to_string_lossy().into_owned(),
                info.display_name,
                info.description,
            ))
        })
        .collect();
    out.sort();
    out
}

/// Where new copies of samples go: Projects in PeroxIDE's storage on Android,
/// Documents/PeroxIDE on desktops. On Windows, when Documents is in OneDrive, the
/// home folder's PeroxIDE instead: OneDrive would upload every build's `target`.
fn projects_root() -> PathBuf {
    if cfg!(target_os = "android") {
        return crate::file_browser::default_dir();
    }
    let Some(u) = directories::UserDirs::new() else {
        return PathBuf::from(".").join("PeroxIDE");
    };
    let synced = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from);
    match u.document_dir() {
        Some(d) if !in_any(d, synced) => d.join("PeroxIDE"),
        _ => u.home_dir().join("PeroxIDE"),
    }
}

/// Whether `dir` is in one of `roots`.
fn in_any(dir: &Path, mut roots: impl Iterator<Item = PathBuf>) -> bool {
    roots.any(|r| !r.as_os_str().is_empty() && dir.starts_with(&r))
}

/// A sample copied out of the bundle, its SDK paths (`../../sdk/…`) made absolute.
fn copy_sample(src: &Path, dir: &Path, sdk: &Path) -> Result<(), String> {
    fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)?.flatten() {
            let (f, t) = (e.path(), to.join(e.file_name()));
            if f.is_dir() {
                if e.file_name() != "target" {
                    copy(&f, &t)?;
                }
            } else {
                std::fs::copy(&f, &t)?;
            }
        }
        Ok(())
    }
    copy(src, dir).map_err(|e| format!("Couldn't copy the sample to {}: {e}", dir.display()))?;
    let m = dir.join("Cargo.toml");
    let text = std::fs::read_to_string(&m).map_err(|e| e.to_string())?;
    let sdk = sdk.to_string_lossy().replace('\\', "/");
    std::fs::write(&m, text.replace("\"../../sdk/", &format!("\"{sdk}/")))
        .map_err(|e| e.to_string())
}

/// The app whose details are meant: `path`, else the one being edited, else the project.
fn details_dir(s: &AppState, inv: &Invocation) -> Result<PathBuf, CommandError> {
    if inv.args.get("path").is_some() {
        return resolve(s, inv, "path");
    }
    if let Some((dir, _)) = active_app(s) {
        return Ok(dir);
    }
    s.project
        .as_ref()
        .map(|p| p.root.clone())
        .ok_or_else(|| err("Open an app first."))
}

/// `-p <package>` for the app being edited, in a workspace (else nothing: cargo's
/// default).
fn package_args(s: &AppState) -> Vec<String> {
    active_app(s).map_or_else(Vec::new, |(_, i)| vec!["-p".into(), i.name])
}

/// Run: the app being edited, in a workspace; says so when it can't tell which.
fn start_run(s: &mut AppState, program_args: &[String]) -> Result<Value, CommandError> {
    let args = package_args(s);
    let workspace = s.project.as_ref().is_some_and(|p| !has_package(&p.root));
    if workspace && args.is_empty() {
        let msg = "This is a workspace of several apps: open a file of the one to run.";
        s.status = msg.into();
        return Err(err(msg));
    }
    // Android: an app runs once it's installed. Build its library (Android starts apps
    // as libraries), then package and install it (android::install_built).
    #[cfg(target_os = "android")]
    if let Some(info) = run_target(s).filter(|i| !i.console) {
        let mut build_args = args.clone();
        build_args.push("--lib".into());
        let r = start_build_with(s, Kind::Build, &build_args)?;
        s.build.install_after = Some(info);
        let hint = if s.settings.android.install_with == crate::settings::InstallWith::Adb {
            "On Android: builds the app's library, packages it as an APK on this device, then installs and starts it with Wireless debugging (Android's installer if that can't). build.status shows `packaging`, then `packaged`."
        } else {
            "On Android: builds the app's library, packages it as an APK on this device and opens Android's installer for it (Open starts it). build.status shows `packaging`, then `packaged`."
        };
        return Ok(json!({ "started": r["started"], "hint": hint }));
    }
    // A console program reads what's typed and may draw with colours: it runs in the
    // terminal panel, after a build that reports its errors as usual.
    if let Some(info) = run_target(s).filter(|i| i.console) {
        let mut build_args = args.clone();
        build_args.extend(["--bin".to_owned(), info.bin.clone()]);
        let mut r = start_build_with(s, Kind::Build, &build_args)?;
        s.build.run_in_terminal = Some((info.bin.clone(), program_args.to_vec()));
        r["console"] = json!(true);
        r["hint"] = json!(
            "A console program: when the build is done it starts in the terminal panel (terminal.read shows it; terminal.run types to it)."
        );
        return Ok(r);
    }
    let mut args = args;
    if !program_args.is_empty() {
        args.push("--".into());
        args.extend(program_args.iter().cloned());
    }
    let mut r = start_build_with(s, Kind::Run, &args)?;
    if let Some(p) = args.get(1) {
        r["package"] = json!(p);
    }
    Ok(r)
}

/// The app Run starts: in a workspace, the one being edited; else the project's own.
fn run_target(s: &AppState) -> Option<perox_package::AppInfo> {
    if let Some((_, info)) = active_app(s) {
        return Some(info);
    }
    let root = &s.project.as_ref()?.root;
    has_package(root)
        .then(|| perox_package::AppInfo::load(root, &root.join("target")).ok())
        .flatten()
}

/// A command line for the terminal's shell that starts `exe` with `args`.
fn shell_line(exe: &Path, args: &[String]) -> String {
    let words = std::iter::once(exe.to_string_lossy().into_owned()).chain(args.iter().cloned());
    if cfg!(windows) {
        // PowerShell: `&` runs a quoted path.
        let q: Vec<String> = words
            .map(|w| format!("\"{}\"", w.replace('"', "`\"")))
            .collect();
        format!("& {}", q.join(" "))
    } else {
        let q: Vec<String> = words
            .map(|w| format!("'{}'", w.replace('\'', "'\\''")))
            .collect();
        q.join(" ")
    }
}

/// Called when a build finishes: if it was Run's build of a console program, starts it
/// in the terminal panel.
pub fn run_built(s: &mut AppState, ok: bool) {
    let Some((bin, args)) = s.build.run_in_terminal.take() else {
        return;
    };
    if !ok {
        return;
    }
    let Some(exe) = s
        .build
        .artifacts
        .iter()
        .find(|a| a.kind == "bin" && !a.test && a.target == bin)
        .map(|a| a.executable.clone())
    else {
        s.status = format!("The build made no program named {bin}.");
        return;
    };
    // From the folder the shell is in, a short path: ./target/debug/hello.
    let shown = s
        .terminal_cwd
        .as_ref()
        .filter(|_| s.terminal.as_ref().is_some_and(|t| !t.exited))
        .and_then(|cwd| exe.strip_prefix(cwd).ok())
        .map(|rel| Path::new(".").join(rel))
        .unwrap_or_else(|| exe.clone());
    let line = shell_line(&shown, &args);
    let was_open = s.terminal.as_ref().is_some_and(|t| !t.exited);
    match terminal(s) {
        Ok(t) => {
            // In a terminal already open: Ctrl+C first, which stops the last run if it's
            // still going and clears a half-typed line. Not in a new one: there Ctrl+C
            // arrives while the shell starts and throws away what follows it.
            if was_open {
                t.write(b"\x03".to_vec());
            }
            t.write(format!("{line}\r").into_bytes());
            s.build.in_terminal = Some(bin.clone());
            s.layout_requests.push(LayoutRequest::ShowTerminal);
            s.status = format!("Running {bin} in the terminal");
        }
        Err(e) => s.status = e.to_string(),
    }
}

/// Stops what Run or a build started: the cargo command (and its program), else the
/// console program running in the terminal (Ctrl+C). What was stopped, if anything.
pub fn stop_run(s: &mut AppState) -> Option<&'static str> {
    if let Some(job) = &mut s.build.job {
        job.stop();
        return Some("build");
    }
    s.build.in_terminal.take()?;
    let t = s.terminal.as_mut().filter(|t| !t.exited)?;
    t.write(b"\x03".to_vec());
    Some("program")
}

/// Build › Package App: a release build, then the packages (see [`package_built`]).
fn start_package(
    s: &mut AppState,
    app: Option<PathBuf>,
    formats: Vec<perox_package::Format>,
) -> Result<Value, CommandError> {
    let root = s
        .project
        .as_ref()
        .map(|p| p.root.clone())
        .ok_or_else(|| err("No project is open."))?;
    // The app: the one named, else the project, else (in a workspace) the package of
    // the file being edited.
    let app = match app {
        Some(a) => a,
        None if has_package(&root) => root.clone(),
        None => active_app(s)
            .map(|(dir, _)| dir)
            .ok_or_else(|| {
                err("This is a workspace: open a file of the app to package (or pass `path`, its folder).")
            })?,
    };
    // Fail early on an app that can't be packaged.
    let info = perox_package::AppInfo::load(&app, &root.join("target")).map_err(err)?;
    // None asked for: what this OS makes for this kind of app.
    let formats = if formats.is_empty() {
        perox_package::host_formats_for(&info)
    } else {
        formats
    };
    // An APK on a desktop: the app's library is built for Android first, with the
    // Android NDK's compilers (then the release build for the other formats).
    if formats.contains(&perox_package::Format::Apk)
        && perox_platform::OS != perox_platform::Os::Android
    {
        return start_android_package(s, &root, app, info, formats);
    }
    let mut args: Vec<String> = vec!["--release".into()];
    if app != root {
        args.extend(["-p".into(), info.name.clone()]);
    }
    let started = start_build_with(s, Kind::Build, &args)?;
    s.build.package_after = Some((app, formats.clone()));
    s.build.packaged = None;
    let names: Vec<&str> = formats.iter().map(|f| f.name()).collect();
    Ok(json!({
        "started": started["started"],
        "app": info.display_name,
        "formats": names,
        "hint": "A release build, then packaging. build.status shows `packaging` while it runs and `packaged` (the files, in target/peroxide/package) when done."
    }))
}

/// Where an APK can be made from a desktop: macOS, where it's been tried. Windows and
/// Linux hosts wait until it's tested there (their NDK file names differ).
pub const APK_FROM_DESKTOP: bool = matches!(perox_platform::OS, perox_platform::Os::MacOs);

/// Package App with an APK, on a desktop: builds the app's library for Android.
fn start_android_package(
    s: &mut AppState,
    root: &Path,
    app: PathBuf,
    info: perox_package::AppInfo,
    formats: Vec<perox_package::Format>,
) -> Result<Value, CommandError> {
    use perox_build::ndk;
    if !APK_FROM_DESKTOP {
        return Err(err(
            "Making an Android APK on Windows or Linux isn't available yet (it works on a Mac, and in PeroxIDE on Android).",
        ));
    }
    if info.console {
        return Err(err(format!(
            "{} is a console program: an APK is for windowed apps.",
            info.display_name
        )));
    }
    let manifest = std::fs::read_to_string(app.join("Cargo.toml")).unwrap_or_default();
    if !manifest.contains("cdylib") {
        return Err(err(
            "Cargo.toml has no library section for Android ([lib] with crate-type = [\"cdylib\"]), so there's nothing to put in an APK. New apps have one; copy it from an app made with File › New App.",
        ));
    }
    let ndk = ndk::find().map_err(err)?;
    ndk::target_installed().map_err(err)?;
    let env = ndk.env().map_err(err)?;
    let mut args: Vec<String> = ["--release", "--lib", "--target", ndk::TARGET]
        .map(String::from)
        .to_vec();
    if app != root {
        args.extend(["-p".into(), info.name.clone()]);
    }
    let started = start_build_env(s, Kind::Build, &args, &env)?;
    s.build.output.push(format!(
        "Building {} for Android ({}) with NDK {}",
        info.display_name,
        ndk::TARGET,
        ndk.version
    ));
    let names: Vec<&str> = formats.iter().map(|f| f.name()).collect();
    let names = json!(names);
    s.build.android_package = Some(AndroidPackage { app, formats, ndk });
    s.build.android_lib = None;
    s.build.packaged = None;
    Ok(json!({
        "started": started["started"],
        "app": info.display_name,
        "formats": names,
        "hint": "A release build of the app's library for Android (with the Android NDK), then the other formats' release build, then packaging. build.status shows `packaging` while it runs and `packaged` (the files, in target/peroxide/package) when done."
    }))
}

/// Called when a build finishes, after [`package_built`]: if it was Package App's
/// Android build, strips the library and goes on to the other formats' release build,
/// or (an APK alone) to packaging.
pub fn android_built(s: &mut AppState, ok: bool) {
    let Some(p) = s.build.android_package.take() else {
        return;
    };
    if !ok {
        s.build.packaged = Some(Err(
            "The Android build failed, so nothing was packaged.".into()
        ));
        return;
    }
    let root = s.project.as_ref().map_or(p.app.clone(), |r| r.root.clone());
    let name = match perox_package::AppInfo::load(&p.app, &root.join("target")) {
        Ok(i) => i.name,
        Err(e) => {
            s.build.packaged = Some(Err(e));
            return;
        }
    };
    let Some(lib) = perox_build::ndk::built_library(&p.app, &root, &name) else {
        s.build.packaged = Some(Err(format!(
            "The Android build finished, but lib{}.so isn't in target/{}/release.",
            name.replace('-', "_"),
            perox_build::ndk::TARGET
        )));
        return;
    };
    if let Err(e) = p.ndk.strip(&lib) {
        s.build.packaged = Some(Err(e));
        return;
    }
    s.build.android_lib = Some(lib);
    let others = p.formats.iter().any(|f| *f != perox_package::Format::Apk);
    if !others {
        s.build.package_after = Some((p.app, p.formats));
        package_built(s, true);
        return;
    }
    let mut args: Vec<String> = vec!["--release".into()];
    if p.app != root {
        args.extend(["-p".into(), name]);
    }
    match start_build_with(s, Kind::Build, &args) {
        Ok(_) => s.build.package_after = Some((p.app, p.formats)),
        Err(e) => {
            s.build.android_lib = None;
            s.build.packaged = Some(Err(e.to_string()));
        }
    }
}

/// Called when a build finishes: if it was Package App's release build, packages it.
pub fn package_built(s: &mut AppState, ok: bool) {
    let Some((app, formats)) = s.build.package_after.take() else {
        return;
    };
    if !ok {
        s.build.android_lib = None;
        s.build.packaged = Some(Err(
            "The release build failed, so nothing was packaged.".into()
        ));
        return;
    }
    let mut info = match perox_package::AppInfo::load(&app, &app.join("target")) {
        Ok(i) => i,
        Err(e) => {
            s.build.output.push(e.clone());
            s.build.packaged = Some(Err(e));
            return;
        }
    };
    // Built for Android beforehand (a desktop's APK).
    info.android_lib = s.build.android_lib.take();
    // The build says where it put the executable (a workspace's target folder, say).
    if let Some(a) = s
        .build
        .artifacts
        .iter()
        .find(|a| a.kind == "bin" && !a.test && a.target == info.bin)
    {
        info.binary = a.executable.clone();
    }
    let root = s.project.as_ref().map_or(app.clone(), |p| p.root.clone());
    let out = root.join("target").join("peroxide").join("package");
    let (tx, rx) = std::sync::mpsc::channel();
    s.build.packaging = Some(rx);
    s.build.output.push(String::new());
    s.build.output.push(format!(
        "── packaging {} {} ──",
        info.display_name, info.version
    ));
    s.status = "Packaging…".into();
    let ctx = s.ctx.clone();
    std::thread::spawn(move || {
        let log_tx = tx.clone();
        let log_ctx = ctx.clone();
        let mut log = move |l: &str| {
            let _ = log_tx.send(Ok(l.to_owned()));
            log_ctx.request_repaint();
        };
        let result = perox_package::package(&info, &out, &formats, &mut log);
        let _ = tx.send(Err(result));
        ctx.request_repaint();
    });
}

type Handler = fn(&mut AppState, &Invocation) -> Result<Value, CommandError>;

fn path_schema(extra: Value) -> Value {
    let mut props = json!({ "path": { "type": "string", "description": "File path, relative to the project root or absolute." } });
    if let (Some(p), Some(e)) = (props.as_object_mut(), extra.as_object()) {
        p.extend(e.clone());
    }
    json!({ "type": "object", "required": ["path"], "properties": props })
}

pub fn register(bus: &mut CommandBus<AppState>) {
    register_where(bus, APK_FROM_DESKTOP);
}

/// Every command, also those this platform doesn't offer: the manual lists them all, the
/// same wherever it's made.
#[cfg(test)]
pub fn register_all(bus: &mut CommandBus<AppState>) {
    register_where(bus, true);
}

fn register_where(bus: &mut CommandBus<AppState>, apk_from_desktop: bool) {
    let line_col = json!({
        "line": { "type": "integer", "minimum": 1, "description": "Line to put the cursor at, from 1" },
        "column": { "type": "integer", "minimum": 1, "description": "Column, from 1" }
    });
    let build = |id: &'static str, title: &'static str, desc: &'static str| {
        CommandSpec::new(id, title, Access::Execute).description(desc)
    };
    let commands: Vec<(CommandSpec, Handler)> = vec![
        // ── form designer ──
        (
            CommandSpec::new("designer.open_handler", "Go to Event Handler", Access::Edit)
                .description("Shows a callback handler in the code-behind (the `impl <Component>Handlers for …` block), adding an empty method if it's missing.")
                .params(json!({
                    "type": "object",
                    "properties": {
                        "form": { "type": "string", "description": "Component, e.g. MainWindow" },
                        "method": { "description": "The handler method's name in Rust", "type": "string" },
                        "params": { "type": "array", "items": { "type": "array", "items": { "type": "string" } }, "description": "[[name, Rust type], …] for a new method" }
                    },
                    "required": ["form", "method"]
                })),
            |s, inv| {
                let form = inv.str_arg("form")?.to_owned();
                let method = inv.str_arg("method")?.to_owned();
                let params: Vec<(String, String)> = inv.args["params"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| Some((p[0].as_str()?.to_owned(), p[1].as_str()?.to_owned())))
                    .collect();
                open_handler(s, &form, &method, &params)
            },
        ),
        (
            CommandSpec::new("designer.rename_in_code", "Rename in Code", Access::Edit)
                .description("After a form's declarations were renamed (callbacks, properties), renames their uses in the project's Rust files: handler methods, on_/invoke_, get_/set_, a 3D View's _view(). Whole names only, outside strings and comments; files are left open with the change unsaved (Undo in each takes it back). The inspector's Name field does this itself.")
                .params(json!({
                    "type": "object",
                    "properties": {
                        "form": { "type": "string", "description": "Component, e.g. MainWindow" },
                        "callbacks": { "type": "array", "items": { "type": "array", "items": { "type": "string" } }, "description": "[[old, new], …] Slint callback names" },
                        "properties": { "type": "array", "items": { "type": "array", "items": { "type": "string" } }, "description": "[[old, new], …] Slint property names" }
                    },
                    "required": ["form"]
                })),
            |s, inv| {
                let pairs = |k: &str| -> Vec<(String, String)> {
                    inv.args[k]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|p| Some((p[0].as_str()?.to_owned(), p[1].as_str()?.to_owned())))
                        .collect()
                };
                rename_in_code(s, &pairs("callbacks"), &pairs("properties"))
            },
        ),
        (
            CommandSpec::new("designer.rename", "Rename Element", Access::Edit)
                .description("Renames an element (its id), as the inspector's Name field does: the callbacks its events call and the properties bound to it that carry its old name (`button1_clicked`, `line_edit1_text`, a 3D View's wiring) are renamed with it, in the form and in the project's Rust code (handler methods, get_/set_…). Names you chose, and ones already taken, stay. `name`: the new id (null removes it).")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }),
                    "name": { "description": "The new id", "type": ["string", "null"] }
                }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let path = widget_path(&doc, &comp, inv.str_arg("widget")?)?;
                let r = perox_designer::canvas::rename(&text, &comp, &path, inv.args["name"].as_str())
                    .map_err(|e| err(e.to_string()))?;
                apply_form_edits(s, id, perox_slint::edit::diff(&text, &r.text))?;
                let code = if r.callbacks.is_empty() && r.properties.is_empty() {
                    Value::Null
                } else {
                    rename_in_code(s, &r.callbacks, &r.properties)?
                };
                Ok(json!({ "callbacks": r.callbacks, "properties": r.properties, "code": code }))
            },
        ),
        (
            CommandSpec::new("designer.screenshot", "Form Screenshot", Access::Execute)
                .description("Renders a .slint component (the file's main window by default) to a PNG, exactly as Slint draws it, at its natural size or `width`×`height` points. `style` (fluent, cupertino, material, cosmic; default: the app's, else this OS's), `dark` (default: the app's scheme, else light), `scale` (pixels per point, default 2). Saved under target/peroxide/screenshots/ unless `out` (inside the project) is given; returns the path. Uses unsaved edits if the file is open. Tables bound to queries show the design database's rows.")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" }, "style": { "description": "`fluent`, `cupertino`, `material` or `cosmic` (default: the app's)", "type": "string" },
                    "dark": { "description": "The dark colour scheme (default: the app's, else light)", "type": "boolean" }, "scale": { "description": "Pixels per point (default 2)", "type": "number", "minimum": 0.5, "maximum": 4 },
                    "width": { "description": "Width in points (default: the form's preferred width)", "type": "number" }, "height": { "description": "Height in points (default: the form's preferred height)", "type": "number" },
                    "out": { "description": "Where to save the PNG (default: a temporary file, returned)", "type": "string" },
                    "language": { "type": "string", "description": "Show it translated (a language from i18n.strings)" }
                }))),
            |s, inv| {
                let path = resolve(s, inv, "path")?;
                if !crate::docs::is_form(&path) {
                    return Err(err("Not a .slint file."));
                }
                // Changed on disk but with unsaved edits here: those are what's drawn.
                let kept_edits = s.take_disk_change(&path);
                let text = match s.docs.list.iter().find(|d| d.path == path) {
                    Some(d) => d.editor.core.text(),
                    None => std::fs::read_to_string(&path).map_err(|e| err(e.to_string()))?,
                };
                let doc = perox_slint::parse(&text);
                let component = component_name(&doc, inv)?;
                let app = perox_slint::project::settings_for(path.parent().unwrap_or(std::path::Path::new(".")));
                let style = inv.args["style"]
                    .as_str()
                    .map(str::to_owned)
                    .or(app.style.clone())
                    .unwrap_or_else(|| perox_designer::preview::native_style().to_owned());
                if !perox_designer::preview::STYLES.contains(&style.as_str()) {
                    return Err(err(format!("`style` is one of {}", perox_designer::preview::STYLES.join(", "))));
                }
                let dark = inv.bool_arg("dark")?.unwrap_or(app.color_scheme.as_deref() == Some("dark"));
                let scale = inv.args["scale"].as_f64().unwrap_or(2.0).clamp(0.5, 4.0) as f32;
                let size = match (inv.args["width"].as_f64(), inv.args["height"].as_f64()) {
                    (Some(w), Some(h)) if w > 0.0 && h > 0.0 => Some(eframe::egui::vec2(w as f32, h as f32)),
                    (None, None) => None,
                    _ => return Err(err("Give both `width` and `height`, or neither.")),
                };
                let language = inv.args["language"].as_str().map(|l| {
                    let (dir, domain) = perox_designer::translations::location(path.parent().unwrap_or(std::path::Path::new(".")));
                    (dir.join(perox_slint::i18n::DIR), domain, l.to_owned())
                });
                let design_data = perox_designer::data::design_database(path.parent().unwrap_or(std::path::Path::new(".")))
                    .map(|db| perox_designer::data::design_rows(&mut perox_designer::data::Cache::default(), &db, &text, &component))
                    .unwrap_or_default();
                let (w, h, rgba) = perox_designer::preview::render_component_in(&text, &path, &component, &style, dark, size, scale, language, design_data)
                    .map_err(|e| err(format!("The form doesn't compile:\n{e}")))?;
                let root = s.project.as_ref().map(|p| p.root.clone()).ok_or_else(|| err("No project is open."))?;
                let out = match inv.args["out"].as_str() {
                    Some(o) => {
                        let o = normalize(&root.join(o));
                        if !o.starts_with(&root) {
                            return Err(err("`out` must be inside the project."));
                        }
                        o
                    }
                    None => {
                        let stem = path.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
                        root.join("target").join("peroxide").join("screenshots")
                            .join(format!("{stem}-{component}-{style}{}.png", if dark { "-dark" } else { "" }))
                    }
                };
                if let Some(dir) = out.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| err(e.to_string()))?;
                }
                image::save_buffer(&out, &rgba, w as u32, h as u32, image::ExtendedColorType::Rgba8)
                    .map_err(|e| err(format!("couldn't write the PNG: {e}")))?;
                let mut result = json!({ "path": out, "component": component, "style": style, "width": w, "height": h });
                if kept_edits {
                    result["note"] = json!("The file changed on disk, but it has unsaved edits in PeroxIDE: this is the IDE's version. Save it (file.save) or close it with `discard` (file.close) to use the disk's.");
                }
                Ok(result)
            },
        ),
        (
            CommandSpec::new("designer.tree", "Form Tree", Access::Read)
                .description("A .slint file's components, and the designed one as a tree: each element's kind, id, path (#0.1), properties (as .slint expressions) and callbacks; which element is selected in the designer. Also lists syntax errors and the preview's compile errors.")
                .params(path_schema(json!({ "component": { "type": "string", "description": "Default: the file's main window" } }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let c = doc.component(&comp).ok_or_else(|| err(format!("No component `{comp}`.")))?;
                let mut errors: Vec<String> = doc.errors.iter().map(|e| e.message.clone()).collect();
                // Compiled now, not the preview's last build: that waits for a pause in edits.
                if errors.is_empty()
                    && let Some(d) = s.docs.get(id)
                {
                    let style = perox_designer::preview::native_style();
                    errors.extend(
                        perox_designer::preview::compile_errors(&text, &d.path, style)
                            .into_iter()
                            .map(|(line, m)| format!("{line}: {m}")),
                    );
                }
                let callbacks: Vec<String> = c.callbacks.iter().map(|cb| s_slice(&text, &cb.span)).collect();
                // What's selected in the designer, as a path (`#0.1`; `#` the root).
                let selected = s
                    .docs
                    .get(id)
                    .and_then(|d| d.designer.as_ref())
                    .and_then(|d| d.selected.clone())
                    .map(|p| path_key(&p));
                Ok(json!({
                    "components": doc.components.iter().map(|c| &c.name).collect::<Vec<_>>(),
                    "component": comp,
                    "selected": selected,
                    "callbacks": callbacks,
                    "root": form_json(&c.root, &mut Vec::new()),
                    "errors": errors,
                }))
            },
        ),
        (
            CommandSpec::new("designer.add_widget", "Add Element", Access::Edit)
                .description("Adds an element to a component (in the editor, unsaved), importing it from std-widgets.slint if needed. Kinds: VerticalBox HorizontalBox GridBox Rectangle GroupBox TabWidget Tab ScrollView Text Button LineEdit TextEdit CheckBox Switch ComboBox SpinBox Slider ProgressIndicator Spinner StandardListView StandardTableView Path Image TouchArea; Canvas (an Image the Rust code draws into with perox_ui::canvas: declares <id>_image, <id>_width/<id>_height and callback <id>_resized(), wired to redraw on resize); ToolBar (a HorizontalBox named toolbar, for buttons that run actions: see designer.use_action); menus: MenuBar (in a Window, goes first) Menu (title) MenuItem (title, shortcut: \"@keys(Control + O)\", event activated) MenuSeparator ContextMenuArea (its Menu goes first, then the content it covers); non-visual: Timer (interval: \"500ms\", running, event triggered; goes at the top of the root); responsive (the form's sizes, see designer.size): AdaptiveNav (a sidebar on a wide window, a tab bar or menu on a narrow one; copies parts/adaptive_nav.slint into the project and adds a page per name, shown by `if nav.current == i`), ListAndDetails (a list beside its details, one at a time with Back on a narrow window; declares show-details and makes the form responsive if it isn't). Or any component (other std-widgets ones are imported too; the project's own and its libraries' are imported from their files). In a component, kind \"@children\" marks where the elements forms put inside it go. Property values are .slint expressions: \"\\\"Hello\\\"\", \"12px\", \"true\", \"#ff8800\", \"[\\\"a\\\", \\\"b\\\"]\".")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "parent": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }),
                    "index": { "type": "integer", "minimum": 0, "description": "Child position; default: last" },
                    "kind": { "description": "The element: `Button`, `VerticalBox`, a project component…", "type": "string" },
                    "id": { "description": "An id for the new element", "type": "string" },
                    "props": { "description": "Properties to set, as .slint expressions by name", "type": "object", "additionalProperties": { "type": "string" } },
                    "header": { "description": "Repeat it or show it only sometimes, from the start (as designer.set_header): `for t in root.items`, `if root.show`. Its properties can then use the loop's names (`t.name`), and it can go where only a `for` may (a ListView).", "type": "string" }
                }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let kind = inv.str_arg("kind")?;
                if kind == "@children" {
                    // Where a component shows what forms put inside it.
                    let parent = widget_path(&doc, &comp, inv.str_arg("parent")?)?;
                    let index = opt_usize(inv, "index").unwrap_or(usize::MAX);
                    let edits = perox_slint::edit::add_children_slot(&text, &comp, &parent, index).map_err(|e| err(e.to_string()))?;
                    apply_form_edits(s, id, edits)?;
                    return Ok(json!({ "added": "@children", "in": path_key(&parent) }));
                }
                // Like the designer: non-visual elements live at the top of the root.
                let (parent, default_index) = if perox_designer::catalog::is_non_visual(kind) {
                    let lead = doc.component(&comp).map_or(0, |c| {
                        c.root.children.iter().take_while(|e| perox_designer::catalog::is_non_visual(&e.kind)).count()
                    });
                    (Vec::new(), if kind == "MenuBar" { 0 } else { lead })
                } else {
                    (widget_path(&doc, &comp, inv.str_arg("parent")?)?, usize::MAX)
                };
                let index = opt_usize(inv, "index").unwrap_or(default_index);
                // Ready-made responsive pieces, as the designer's palette adds them.
                // (A project's own component of the navigation's name is added as itself.)
                let own_nav = kind == perox_designer::ready::NAV && {
                    let file = resolve(s, inv, "path")?;
                    let ui_dir = perox_designer::translations::location(file.parent().unwrap_or(std::path::Path::new("."))).0;
                    perox_designer::components::offers(&file, &text, &comp, &ui_dir)
                        .iter()
                        .any(perox_designer::ready::is_own_nav)
                };
                if perox_designer::ready::is_ready(kind) && !own_nav {
                    let file = resolve(s, inv, "path")?;
                    let dir = file.parent().unwrap_or(std::path::Path::new("."));
                    let bp = doc.component(&comp).and_then(|c| perox_designer::responsive::breakpoint(&text, c));
                    let (work, path) = perox_designer::ready::add(&text, &comp, &parent, index, kind, dir, bp.as_ref())
                        .map_err(err)?;
                    apply_form_edits(s, id, perox_slint::edit::diff(&text, &work))?;
                    return Ok(json!({ "added": path_key(&path) }));
                }
                let mut props = Vec::new();
                for (k, v) in inv.args["props"].as_object().into_iter().flatten() {
                    let src = v.as_str().ok_or_else(|| err(format!("`{k}` must be a string with a .slint expression")))?;
                    props.push((k.clone(), src.to_owned()));
                }
                // Templates (ToolBar): a real element with its defaults and name.
                let template = perox_designer::catalog::template(kind);
                if template.is_some() {
                    for (k, v) in perox_designer::catalog::defaults(kind).into_iter().rev() {
                        if !props.iter().any(|(p, _)| *p == k) {
                            props.insert(0, (k, v));
                        }
                    }
                }
                let canvas = kind == "Canvas";
                let view3d = kind == "View3D";
                let kind = template.map_or(kind, |(real, _)| real);
                // Like the designer: widgets code talks to get an id.
                let auto = match template {
                    Some((_, name)) => doc.component(&comp).map(|c| {
                        if c.find(name).is_none() { name.to_owned() } else { perox_designer::unique_id(c, name) }
                    }),
                    None => doc
                        .component(&comp)
                        .filter(|_| perox_designer::catalog::wants_id(kind))
                        .map(|c| perox_designer::unique_id(c, &perox_designer::catalog::snake(kind))),
                };
                let wid = inv.args["id"].as_str().or(auto.as_deref());
                let mut work = text.clone();
                perox_designer::free::step(&mut work, perox_slint::edit::add_element(&text, &comp, &parent, index, kind, wid, &props))
                    .map_err(|e| err(e.to_string()))?;
                perox_designer::free::import(&mut work, kind);
                // A project or library component: import it, as the designer does.
                let file = resolve(s, inv, "path")?;
                let ui_dir = perox_designer::translations::location(file.parent().unwrap_or(std::path::Path::new("."))).0;
                if let Some(from) = perox_designer::components::offers(&file, &text, &comp, &ui_dir)
                    .into_iter()
                    .find(|o| o.name == kind)
                    .and_then(|o| o.from)
                {
                    let e = perox_slint::edit::ensure_import(&work, kind, &from);
                    work = perox_slint::edit::apply(&work, &e);
                }
                if props.iter().any(|(_, v)| v.contains("Palette.")) {
                    let e = perox_slint::edit::ensure_import(&work, "Palette", perox_designer::catalog::STD_WIDGETS);
                    work = perox_slint::edit::apply(&work, &e);
                }
                let count = doc.component(&comp).and_then(|c| c.at(&parent)).map_or(0, |p| p.children.len());
                let mut path = parent;
                path.push(index.min(count));
                // `for`/`if` in the same change: the form is checked once, as a whole.
                if let Some(h) = inv.args["header"].as_str().filter(|h| !h.trim().is_empty()) {
                    let e = perox_slint::edit::set_header(&work, &comp, &path, Some(h)).map_err(|e| err(e.to_string()))?;
                    work = perox_slint::edit::apply(&work, &e);
                }
                // Wired after any `for`/`if`, which changes how (the window can't reach in).
                if let Some(w) = wid {
                    if canvas {
                        work = perox_designer::canvas::wire(&work, &comp, w).map_err(|e| err(e.to_string()))?;
                    } else if view3d {
                        work = perox_designer::canvas::wire_view3d(&work, &comp, w).map_err(|e| err(e.to_string()))?;
                    }
                }
                apply_form_edits(s, id, perox_slint::edit::diff(&text, &work))?;
                Ok(json!({ "added": path_key(&path), "id": wid }))
            },
        ),
        (
            CommandSpec::new("designer.app_style", "App Style", Access::Edit)
                .description("Gets or sets the style and colour scheme the app is built with, kept in ui/slint-project.json (metadata.peroxide) and applied by perox_slint::build::compile. style: fluent, cupertino, material, cosmic, or null for each OS's own. color_scheme: light, dark, or null to follow the system. Omit both to just read them. Rebuild for the running app to change.")
                .params(path_schema(json!({
                    "style": { "description": "`fluent`, `cupertino`, `material`, `cosmic`, or null for each system's own", "type": ["string", "null"] },
                    "color_scheme": { "description": "`light`, `dark`, or null to follow the system", "type": ["string", "null"] }
                }))),
            |s, inv| {
                let path = resolve(s, inv, "path")?;
                let dir = path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
                let mut ui_settings = perox_slint::project::settings_for(&dir);
                let obj = inv.args.as_object();
                let has = |k: &str| obj.is_some_and(|o| o.contains_key(k));
                if has("style") || has("color_scheme") {
                    if has("style") {
                        ui_settings.style = match inv.args["style"].as_str() {
                            Some(st) if perox_slint::project::STYLES.contains(&st) => Some(st.to_owned()),
                            Some(st) => return Err(err(format!("Unknown style `{st}`: one of {}", perox_slint::project::STYLES.join(", ")))),
                            None => None,
                        };
                    }
                    if has("color_scheme") {
                        ui_settings.color_scheme = match inv.args["color_scheme"].as_str() {
                            Some(c) if perox_slint::project::COLOR_SCHEMES.contains(&c) => Some(c.to_owned()),
                            Some(c) => return Err(err(format!("Unknown colour scheme `{c}`: light or dark"))),
                            None => None,
                        };
                    }
                    let file = perox_slint::project::find(&dir).unwrap_or_else(|| dir.join(perox_slint::project::FILE_NAME));
                    let old = std::fs::read_to_string(&file).unwrap_or_default();
                    crate::atomic::write(&file, perox_slint::project::write(&old, &ui_settings).as_bytes()).map_err(|e| err(e.to_string()))?;
                    // Open designers pick it up on their next read; make it now.
                    for d in s.docs.list.iter_mut() {
                        if let Some(des) = d.designer.as_mut() {
                            let _ = des.set_app_ui(&ui_settings);
                        }
                    }
                }
                Ok(json!({ "style": ui_settings.style, "color_scheme": ui_settings.color_scheme }))
            },
        ),
        (
            CommandSpec::new("i18n.strings", "Translatable Strings", Access::Read)
                .description("The translatable (@tr) strings of the .slint files in a form's ui/ folder, each with its context (the component) and its translation in every language (null: not translated yet). Files: ui/translations/<lang>/LC_MESSAGES/<crate>.po, bundled into the app by the build.")
                .params(path_schema(json!({}))),
            |s, inv| {
                let path = resolve(s, inv, "path")?;
                let (ui, domain) = perox_designer::translations::location(path.parent().unwrap_or(std::path::Path::new(".")));
                let langs = perox_slint::i18n::languages(&ui);
                let pos: Vec<_> = langs.iter().map(|l| {
                    std::fs::read_to_string(perox_slint::i18n::po_path(&ui, l, &domain)).map(|t| perox_slint::i18n::parse_po(&t)).unwrap_or_default()
                }).collect();
                let strings: Vec<_> = perox_slint::i18n::extract_dir(&ui).into_iter().map(|m| {
                    let tr: serde_json::Map<String, serde_json::Value> = langs.iter().zip(&pos)
                        .map(|(l, po)| (l.clone(), po.get(&m.context, &m.id).map_or(serde_json::Value::Null, |t| t.into())))
                        .collect();
                    json!({ "context": m.context, "text": m.id, "plural": m.plural, "translations": tr })
                }).collect();
                Ok(json!({ "domain": domain, "languages": langs, "strings": strings }))
            },
        ),
        (
            CommandSpec::new("i18n.add_language", "Add Language", Access::Edit)
                .description("Adds a language (de, fr, pt_BR, …): writes its .po with every translatable string, untranslated. Also brings existing languages up to date with the forms (new strings added, gone ones dropped). Save the forms first.")
                .params(path_schema(json!({ "language": { "description": "A language tag: `de`, `fr`, `pt-BR`", "type": "string" } }))),
            |s, inv| {
                let path = resolve(s, inv, "path")?;
                let lang = inv.str_arg("language")?;
                if !perox_slint::i18n::is_language_tag(lang) {
                    return Err(err("`language` is a tag like de, fr or pt_BR."));
                }
                let (ui, domain) = perox_designer::translations::location(path.parent().unwrap_or(std::path::Path::new(".")));
                let written = perox_slint::i18n::sync(&ui, &domain, Some(lang)).map_err(|e| err(e.to_string()))?;
                Ok(json!({ "written": written }))
            },
        ),
        (
            CommandSpec::new("i18n.translate", "Translate String", Access::Edit)
                .description("Sets one string's translation in a language and saves its .po. `context` is the component the text is in (see i18n.strings); default: the only string with that text.")
                .params(path_schema(json!({
                    "language": { "description": "The language tag", "type": "string" },
                    "text": { "type": "string", "description": "The text as written in the form" },
                    "context": { "description": "The string's context: its component, as i18n.strings lists it", "type": "string" },
                    "translation": { "description": "The translation (empty to clear it)", "type": "string" }
                }))),
            |s, inv| {
                let path = resolve(s, inv, "path")?;
                let lang = inv.str_arg("language")?;
                let text = inv.str_arg("text")?;
                let (ui, domain) = perox_designer::translations::location(path.parent().unwrap_or(std::path::Path::new(".")));
                if !perox_slint::i18n::languages(&ui).iter().any(|l| l == lang) {
                    return Err(err(format!("No `{lang}` yet: i18n.add_language first.")));
                }
                let msgs = perox_slint::i18n::extract_dir(&ui);
                let matching: Vec<_> = msgs.iter().filter(|m| m.id == text && inv.args["context"].as_str().is_none_or(|c| c == m.context)).collect();
                let m = match matching.as_slice() {
                    [one] => (*one).clone(),
                    [] => return Err(err(format!("No translatable string `{text}` (save the form, and is it @tr?)."))),
                    _ => return Err(err("That text is in several components: give `context`.")),
                };
                let po_path = perox_slint::i18n::po_path(&ui, lang, &domain);
                let mut po = std::fs::read_to_string(&po_path).map(|t| perox_slint::i18n::parse_po(&t)).unwrap_or_default();
                po.set(&m.context, &m.id, inv.str_arg("translation")?);
                crate::atomic::write(&po_path, perox_slint::i18n::write_po(lang, &msgs, &po).as_bytes()).map_err(|e| err(e.to_string()))?;
                Ok(json!({ "context": m.context, "saved": po_path }))
            },
        ),
        (
            CommandSpec::new("designer.make_translatable", "Make All Text Translatable", Access::Edit)
                .description("Wraps every plain text, title and placeholder-text string of a component in @tr(…), so it can be translated. Returns how many it changed.")
                .params(path_schema(json!({ "component": { "description": "The component in the file (default: its main window)", "type": "string" } }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let (new, n) = perox_designer::translations::make_translatable(&text, &comp).map_err(|e| err(e.to_string()))?;
                apply_form_edits(s, id, perox_slint::edit::diff(&text, &new))?;
                Ok(json!({ "changed": n }))
            },
        ),
        (
            CommandSpec::new("data.database", "Design Database", Access::Edit)
                .description("Gets or sets the SQLite file (relative to the crate root, created if missing) that the designer runs bound queries on, to show data while designing. Kept in ui/slint-project.json. The app opens its own database at run time with perox_ui::data::Database::open.")
                .params(path_schema(json!({ "file": { "type": "string", "description": "e.g. data/app.db; omit to read" } }))),
            |s, inv| {
                let path = resolve(s, inv, "path")?;
                let dir = path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
                let mut ui_settings = perox_slint::project::settings_for(&dir);
                if let Some(f) = inv.args["file"].as_str() {
                    let root = perox_designer::data::crate_root(&dir).ok_or_else(|| err("No Cargo.toml above the form."))?;
                    let full = normalize(&root.join(f));
                    if !full.starts_with(&root) {
                        return Err(err("The database must be inside the project."));
                    }
                    if let Some(d) = full.parent() {
                        std::fs::create_dir_all(d).map_err(|e| err(e.to_string()))?;
                    }
                    perox_ui::data::Database::open(&format!("sqlite:{}", full.display())).map_err(|e| err(e.to_string()))?;
                    ui_settings.database = Some(f.to_owned());
                    let file = perox_slint::project::find(&dir).unwrap_or_else(|| dir.join(perox_slint::project::FILE_NAME));
                    let old = std::fs::read_to_string(&file).unwrap_or_default();
                    crate::atomic::write(&file, perox_slint::project::write(&old, &ui_settings).as_bytes()).map_err(|e| err(e.to_string()))?;
                    for d in s.docs.list.iter_mut() {
                        if let Some(des) = d.designer.as_mut() {
                            let _ = des.set_app_ui(&ui_settings);
                        }
                    }
                }
                Ok(json!({ "database": ui_settings.database }))
            },
        ),
        (
            CommandSpec::new("data.query", "Query Design Database", Access::Read)
                .description("Runs a SELECT on the design database (data.database) and returns its columns and up to 200 rows as text.")
                .params(path_schema(json!({ "sql": { "description": "A query (SELECT…); its rows come back as text", "type": "string" } }))),
            |s, inv| {
                let db = design_db(s, inv)?;
                let t = db.query(inv.str_arg("sql")?).map_err(|e| err(e.to_string()))?;
                let total = t.len();
                Ok(json!({ "columns": t.columns, "rows": t.rows.into_iter().take(200).collect::<Vec<_>>(), "total": total }))
            },
        ),
        (
            CommandSpec::new("data.execute", "Change Design Database", Access::Execute)
                .description("Runs SQL that changes the design database (CREATE TABLE, INSERT, …; several statements are fine) and returns the rows changed.")
                .params(path_schema(json!({ "sql": { "description": "A statement that changes data (INSERT, UPDATE, CREATE TABLE…)", "type": "string" } }))),
            |s, inv| {
                let db = design_db(s, inv)?;
                let n = db.execute(inv.str_arg("sql")?).map_err(|e| err(e.to_string()))?;
                Ok(json!({ "changed": n }))
            },
        ),
        (
            CommandSpec::new("designer.bind_query", "Bind to Query", Access::Edit)
                .description("Binds a StandardTableView, StandardListView or ComboBox to a SQL query: exposes its data (<id>_rows / <id>_model), declares `<id>_query`, writes a table's columns from the query's, and turns on perox-ui's sqlite feature. The build then generates `<Window>::load_<id>(&db)`, which runs the query and fills the widget. The designer shows the rows from the design database.")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }),
                    "sql": { "description": "The query whose rows fill the widget", "type": "string" }
                }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let wpath = widget_path(&doc, &comp, inv.str_arg("widget")?)?;
                let sql = inv.str_arg("sql")?;
                let columns = design_db(s, inv).ok().and_then(|db| db.query(sql).ok()).map(|t| t.columns);
                let new = perox_designer::data::bind(&text, &comp, &wpath, sql, columns.as_deref()).map_err(|e| err(e.to_string()))?;
                apply_form_edits(s, id, perox_slint::edit::diff(&text, &new))?;
                let path = resolve(s, inv, "path")?;
                let mut cargo = None;
                if let Some(root) = perox_designer::data::crate_root(path.parent().unwrap_or(std::path::Path::new("."))) {
                    let f = root.join("Cargo.toml");
                    if let Ok(t) = std::fs::read_to_string(&f)
                        && let Some(n) = perox_designer::data::with_sqlite_feature(&t)
                    {
                        crate::atomic::write(&f, n.as_bytes()).map_err(|e| err(e.to_string()))?;
                        cargo = Some("perox-ui feature sqlite turned on");
                    }
                }
                let new_doc = perox_slint::parse(&new);
                let b = new_doc.component(&comp).map(|c| perox_slint::data::bindings(c, Some(&new))).unwrap_or_default();
                let bound = b.iter().find(|b| new_doc.component(&comp).and_then(|c| c.find(&b.id)) == Some(wpath.clone()));
                Ok(json!({
                    "query_property": bound.map(|b| &b.query_property),
                    "data_property": bound.map(|b| &b.data_property),
                    "load_method": bound.map(|b| format!("load_{}", b.id.replace('-', "_"))),
                    "columns": columns,
                    "cargo": cargo
                }))
            },
        ),
        (
            CommandSpec::new("designer.tab_order", "Tab Order", Access::Edit)
                .description("The focusable widgets in tab order (Slint uses the order of the .slint file), or with `widget` and `move` (\"earlier\" / \"later\"), moves one a place. Moving works within a freely placed container (nothing moves on screen); in a layout the tab order is the layout's order, so it says so instead.")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }),
                    "move": { "description": "Move it `earlier` or `later` in the tab order", "type": "string", "enum": ["earlier", "later"] },
                    "show": { "type": "boolean", "description": "Number the widgets on the designer's canvas (or stop)" }
                }))),
            |s, inv| {
                let (id, mut text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                if let (Some(w), Some(m)) = (inv.args["widget"].as_str(), inv.args["move"].as_str()) {
                    let path = widget_path(&doc, &comp, w)?;
                    let (new, _) = perox_designer::taborder::step(&text, &comp, &path, m == "earlier").map_err(err)?;
                    apply_form_edits(s, id, perox_slint::edit::diff(&text, &new))?;
                    text = new;
                }
                if let Some(show) = inv.args["show"].as_bool()
                    && let Some(d) = s.docs.get_mut(id).and_then(|d| d.designer.as_mut())
                {
                    d.show_tab_order = show;
                }
                let doc = perox_slint::parse(&text);
                let c = doc.component(&comp).ok_or_else(|| err("No such component."))?;
                let order: Vec<_> = perox_designer::taborder::order(c)
                    .iter()
                    .map(|p| {
                        let el = c.at(p);
                        json!({ "path": path_key(p), "id": el.and_then(|e| e.id.clone()), "kind": el.map(|e| e.kind.clone()) })
                    })
                    .collect();
                Ok(json!({ "order": order }))
            },
        ),
        (
            CommandSpec::new("designer.components", "Project Components", Access::Read)
                .description("Components a form can use besides Slint's own: reusable components in this file, exported ones from the project's other .slint files, and its libraries' (library-paths in ui/slint-project.json). Each with what designer.add_widget imports it from.")
                .params(path_schema(json!({ "component": { "description": "The component in the file (default: its main window)", "type": "string" } }))),
            |s, inv| {
                let (_, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let file = resolve(s, inv, "path")?;
                let ui_dir = perox_designer::translations::location(file.parent().unwrap_or(std::path::Path::new("."))).0;
                let list: Vec<_> = perox_designer::components::offers(&file, &text, &comp, &ui_dir)
                    .into_iter()
                    .map(|o| json!({ "name": o.name, "from": o.from, "group": o.group }))
                    .collect();
                Ok(json!({ "components": list }))
            },
        ),
        (
            CommandSpec::new("designer.add_library", "Add Component Library", Access::Edit)
                .description("Adds a .slint component library to the project (library-paths in ui/slint-project.json): a .slint file (import { X } from \"@name\") or a folder (import { X } from \"@name/file.slint\"). Its components appear in the palette and designer.components; the build and the preview find them.")
                .params(path_schema(json!({
                    "name": { "type": "string", "description": "Letters, digits, - and _" },
                    "library": { "type": "string", "description": "The library's .slint file or folder (absolute, or relative to the project)" }
                }))),
            |s, inv| {
                let path = resolve(s, inv, "path")?;
                let name = inv.str_arg("name")?;
                if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                    return Err(err("`name` is letters, digits, - and _."));
                }
                let root = s.project.as_ref().map(|p| p.root.clone()).ok_or_else(|| err("No project is open."))?;
                let lib = normalize(&root.join(inv.str_arg("library")?));
                if !lib.exists() {
                    return Err(err(format!("{} doesn't exist.", lib.display())));
                }
                let dir = path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
                let file = perox_slint::project::find(&dir).unwrap_or_else(|| dir.join(perox_slint::project::FILE_NAME));
                let json_dir = file.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
                let rel = pathdiff_rel(&lib, &json_dir);
                let old = std::fs::read_to_string(&file).unwrap_or_default();
                crate::atomic::write(&file, perox_slint::project::add_library(&old, name, &rel).as_bytes()).map_err(|e| err(e.to_string()))?;
                Ok(json!({ "library": name, "path": rel, "import_from": format!("@{name}") }))
            },
        ),
        (
            CommandSpec::new("designer.declare_property", "Declare Property", Access::Edit)
                .description("Declares a property on a component's root: `in` for what forms using a component set on it, `out` for what it reports, `in-out` for both (and what Rust can read and write on a window), `private` for its own use. Type is a Slint type (string, length, int, float, bool, color, brush, image, [string], a struct…); `default` is a .slint expression. Remove one with designer.remove_declaration.")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "name": { "description": "The property's name", "type": "string" },
                    "type": { "description": "Its .slint type: `string`, `int`, `bool`, `[string]`…", "type": "string" },
                    "visibility": { "type": "string", "enum": ["in", "out", "in-out", "private"], "description": "Default: in" },
                    "default": { "description": "Its default value, as a .slint expression", "type": "string" }
                }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let name = inv.str_arg("name")?;
                if doc.component(&comp).and_then(|c| c.property(name)).is_some() {
                    return Err(err(format!("`{name}` is declared already.")));
                }
                let vis = inv.args["visibility"].as_str().unwrap_or("in");
                let ty = inv.str_arg("type")?;
                let edits = perox_slint::edit::declare_property(&text, &comp, vis, name, ty, inv.args["default"].as_str())
                    .map_err(|e| err(e.to_string()))?;
                // A struct another file exports: imported, as dropping a component is.
                let file = resolve(s, inv, "path")?;
                let ui_dir = perox_designer::translations::location(file.parent().unwrap_or(std::path::Path::new("."))).0;
                let mut work = perox_slint::edit::apply(&text, &edits);
                let imports = perox_designer::components::struct_imports(&file, &text, ty, &ui_dir);
                for (n, from) in &imports {
                    let e = perox_slint::edit::ensure_import(&work, n, from);
                    work = perox_slint::edit::apply(&work, &e);
                }
                apply_form_edits(s, id, perox_slint::edit::diff(&text, &work))?;
                Ok(json!({ "declared": name, "imported": imports.iter().map(|(n, _)| n).collect::<Vec<_>>() }))
            },
        ),
        (
            CommandSpec::new("designer.declare_struct", "Declare Struct", Access::Edit)
                .description("Declares a struct type in the .slint file: `export struct Row { id: int, name: string }`, the shape of one item of a list or table that the Rust code fills in (as `[Row]` properties), and that the generated Rust gets as a struct. Declaring one that exists replaces its fields. Other forms that use it in a property get it imported (designer.declare_property).")
                .params(path_schema(json!({
                    "name": { "description": "The type's name, capitalised: `Transaction`", "type": "string" },
                    "fields": { "description": "Its fields as [name, type] pairs: [[\"id\", \"int\"], [\"payee\", \"string\"], [\"color\", \"color\"]]", "type": "array", "items": { "type": "array", "items": { "type": "string" } } }
                }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let name = inv.str_arg("name")?;
                if !name.starts_with(|c: char| c.is_ascii_uppercase())
                    || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                {
                    return Err(err("A struct's name is letters, digits and _, starting with a capital: `Transaction`."));
                }
                let fields: Vec<(String, String)> = inv.args["fields"]
                    .as_array()
                    .ok_or_else(|| err("Give `fields`: [[name, type], …]."))?
                    .iter()
                    .map(|f| {
                        let pair = f.as_array().filter(|a| a.len() == 2);
                        let get = |i: usize| pair.and_then(|a| a[i].as_str()).map(str::to_owned);
                        match (get(0), get(1)) {
                            (Some(n), Some(t)) if !n.is_empty() && !t.is_empty() => Ok((n, t)),
                            _ => Err(err("Each field is [name, type]: [\"amount\", \"string\"].")),
                        }
                    })
                    .collect::<Result<_, _>>()?;
                if fields.is_empty() {
                    return Err(err("A struct needs at least one field."));
                }
                let mut work = perox_slint::edit::apply(&text, &perox_slint::edit::declare_struct(&text, name, &fields));
                // Field types other files export (`items: [Entry]`): imported, as for properties.
                let file = resolve(s, inv, "path")?;
                let ui_dir = perox_designer::translations::location(file.parent().unwrap_or(std::path::Path::new("."))).0;
                let mut imported = Vec::new();
                for (_, ty) in &fields {
                    for (n, from) in perox_designer::components::struct_imports(&file, &work, ty, &ui_dir) {
                        let e = perox_slint::edit::ensure_import(&work, &n, &from);
                        work = perox_slint::edit::apply(&work, &e);
                        imported.push(n);
                    }
                }
                apply_form_edits(s, id, perox_slint::edit::diff(&text, &work))?;
                Ok(json!({ "declared": name, "fields": fields.len(), "imported": imported }))
            },
        ),
        (
            CommandSpec::new("designer.declare_callback", "Declare Callback", Access::Edit)
                .description("Declares a callback on a component's root: an event the component raises (`callback picked(index: int);`), which forms using it handle like a button's clicked, and which a window's Rust handlers trait gets as a method. `params` is a list of [name, type].")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "name": { "description": "The callback's name", "type": "string" },
                    "params": { "description": "Its parameters, as [name, type] pairs: [[\"index\", \"int\"]]", "type": "array", "items": { "type": "array", "items": { "type": "string" } } }
                }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let params: Vec<(String, String)> = inv.args["params"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| Some((p.get(0)?.as_str()?.to_owned(), p.get(1)?.as_str()?.to_owned())))
                    .collect();
                let decl: Vec<(Option<&str>, &str)> = params.iter().map(|(n, t)| (Some(n.as_str()), t.as_str())).collect();
                let edits = perox_slint::edit::add_callback(&text, &comp, inv.str_arg("name")?, &decl).map_err(|e| err(e.to_string()))?;
                apply_form_edits(s, id, edits)?;
                Ok(json!({ "ok": true }))
            },
        ),
        (
            CommandSpec::new("designer.remove_declaration", "Remove Declaration", Access::Edit)
                .description("Removes a property or callback declaration from a component's root (what code or other forms no longer use). Bindings that still use it will show as errors in designer.tree.")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "name": { "description": "The property or callback to remove", "type": "string" }
                }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let name = inv.str_arg("name")?;
                let c = doc.component(&comp).ok_or_else(|| err("No such component."))?;
                let edits = if c.property(name).is_some() {
                    perox_slint::edit::remove_property_decl(&text, &comp, name)
                } else if c.callback(name).is_some() {
                    perox_slint::edit::remove_callback(&text, &comp, name)
                } else {
                    return Err(err(format!("`{name}` isn't declared on {comp}.")));
                }
                .map_err(|e| err(e.to_string()))?;
                apply_form_edits(s, id, edits)?;
                Ok(json!({ "removed": name }))
            },
        ),
        (
            CommandSpec::new("designer.set_header", "Repeat or Show If", Access::Edit)
                .description("Makes an element repeat for each item of a model (`for item in root.items`, also `for item[i] in …`) or show only when a condition holds (`if root.show`), or, with null, a plain element again. Inside, `item` (and `i`) can be used in its properties.")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }),
                    "header": { "description": "The text above the component (imports and comments)", "type": ["string", "null"] }
                }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let path = widget_path(&doc, &comp, inv.str_arg("widget")?)?;
                let edits = perox_slint::edit::set_header(&text, &comp, &path, inv.args["header"].as_str())
                    .map_err(|_| err("`header` is `for item in model` or `if condition` (or null)."))?;
                apply_form_edits(s, id, edits)?;
                Ok(json!({ "ok": true }))
            },
        ),
        (
            CommandSpec::new("designer.resources", "Form Resources", Access::Read)
                .description("Images in a .slint file's folder (paths for @image-url, relative to the file) and the fonts it imports, with their family names.")
                .params(path_schema(json!({}))),
            |s, inv| {
                let (_, text) = form_text(s, inv)?;
                let path = resolve(s, inv, "path")?;
                let dir = path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
                let doc = perox_slint::parse(&text);
                let fonts: Vec<_> = perox_designer::resources::imported_fonts(&doc, &dir)
                    .into_iter()
                    .map(|(family, file)| json!({ "family": family, "file": file }))
                    .collect();
                Ok(json!({ "images": perox_designer::resources::images(&dir), "fonts": fonts }))
            },
        ),
        (
            CommandSpec::new("designer.add_resource", "Add Image or Font", Access::Edit)
                .description("Brings an image (png, jpg, svg, gif, webp) or font (ttf, otf) file into the .slint file's folder (copied to images/ or fonts/ unless it's already inside) so the app embeds it. Images: returns the `@image-url(...)` expression to set as `source` or `icon`. Fonts: adds `import \"fonts/X.ttf\";` to the file and returns the family name for `font-family` / `default-font-family`.")
                .params(path_schema(json!({ "file": { "type": "string", "description": "Absolute path of the image or font file" } }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let path = resolve(s, inv, "path")?;
                let dir = path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
                let file = std::path::PathBuf::from(inv.str_arg("file")?);
                use perox_designer::resources as r;
                // Only real images and fonts: this reads outside the project.
                if r::is_font(&file) {
                    let family = r::font_family(&file).ok_or_else(|| err("Not a font file Slint can read."))?;
                    let rel = r::import_file(&file, &dir, "fonts").map_err(|e| err(e.to_string()))?;
                    apply_form_edits(s, id, perox_slint::edit::ensure_file_import(&text, &rel))?;
                    Ok(json!({ "file": rel, "family": family }))
                } else if r::is_image(&file) {
                    let head = std::fs::read(&file).map_err(|e| err(e.to_string()))?;
                    let svg = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
                    let ok = if svg { String::from_utf8_lossy(&head[..head.len().min(512)]).contains("<svg") || String::from_utf8_lossy(&head[..head.len().min(512)]).contains("<?xml") } else { image::guess_format(&head).is_ok() };
                    if !ok {
                        return Err(err("Not an image file."));
                    }
                    let rel = r::import_file(&file, &dir, "images").map_err(|e| err(e.to_string()))?;
                    Ok(json!({ "file": rel, "expression": r::image_url(&rel) }))
                } else {
                    Err(err("Give an image (png, jpg, svg, gif, webp, bmp) or a font (ttf, otf, ttc)."))
                }
            },
        ),
        (
            CommandSpec::new("designer.icons", "Find Icons", Access::Read)
                .description("Searches the icon library that comes with PeroxIDE: all of Lucide (1,539 line icons, ISC licence), by name and by the words each is tagged with (`money` finds `wallet`). designer.add_icon puts one in the app.")
                .params(json!({ "type": "object", "properties": {
                    "query": { "type": "string", "description": "Words to look for (`chevron left`, `money`); empty lists them all" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 2000, "default": 40 }
                } })),
            |_, inv| {
                let q = inv.args.get("query").and_then(Value::as_str).unwrap_or("");
                let limit = inv.args.get("limit").and_then(Value::as_u64).unwrap_or(40) as usize;
                let found: Vec<Value> = perox_designer::icons::search(q, limit)
                    .into_iter()
                    .map(|i| json!({ "name": i.name, "tags": i.tags }))
                    .collect();
                Ok(json!(found))
            },
        ),
        (
            CommandSpec::new("designer.add_icon", "Add Icon", Access::Edit)
                .description("Puts an icon from PeroxIDE's library (designer.icons) beside the .slint file, as images/<name>.svg in black lines, and returns the `@image-url(...)` expression for `source` or `icon`. Recolour it in the form with `colorize` on an Image.")
                .params(path_schema(json!({ "name": { "type": "string", "description": "The icon's name, from designer.icons (`wallet`)" } }))),
            |s, inv| {
                let path = resolve(s, inv, "path")?;
                let name = inv.str_arg("name")?;
                let icon = perox_designer::icons::get(name).ok_or_else(|| {
                    let like: Vec<&str> = perox_designer::icons::search(name, 5).iter().map(|i| i.name).collect();
                    err(if like.is_empty() {
                        format!("No icon `{name}`: designer.icons finds them.")
                    } else {
                        format!("No icon `{name}`. Close: {}.", like.join(", "))
                    })
                })?;
                let dir = path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
                let rel = perox_designer::icons::add_to(&icon, &dir).map_err(|e| err(e.to_string()))?;
                s.status = format!("Added the {name} icon");
                Ok(json!({ "file": rel, "expression": perox_designer::resources::image_url(&rel) }))
            },
        ),
        (
            CommandSpec::new("designer.actions", "Form Actions", Access::Read)
                .description("A component's actions: callbacks without parameters, which menu items and buttons share. For each: name, its `<name>_enabled` property if it can be disabled, and the elements that run it (paths).")
                .params(path_schema(json!({ "component": { "description": "The component in the file (default: its main window)", "type": "string" } }))),
            |s, inv| {
                let (_, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let c = doc.component(&comp).ok_or_else(|| err(format!("No component `{comp}`.")))?;
                let list: Vec<_> = perox_designer::actions::list(c)
                    .into_iter()
                    .map(|a| json!({ "name": a.name, "enabled": a.enabled, "users": a.users.iter().map(|p| path_key(p)).collect::<Vec<_>>() }))
                    .collect();
                Ok(json!({ "actions": list }))
            },
        ),
        (
            CommandSpec::new("designer.set_action", "Set Form Action", Access::Edit)
                .description("Declares an action (`callback name();`, a method of the generated <Component>Handlers trait) if it's missing, and sets whether it can be disabled: `in-out property <bool> name_enabled: true;` that every element running it binds `enabled` to, so Rust's `set_name_enabled(false)` greys out its menu items and buttons together.")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "name": { "description": "The action's name (`save`)", "type": "string" },
                    "can_disable": { "type": "boolean", "description": "Default: false" }
                }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let name = inv.str_arg("name")?.replace('-', "_");
                let on = inv.args["can_disable"].as_bool().unwrap_or(false);
                let new = perox_designer::actions::add(&text, &comp, &name, false)
                    .and_then(|t| perox_designer::actions::set_can_disable(&t, &comp, &name, on))
                    .map_err(|e| err(e.to_string()))?;
                apply_form_edits(s, id, perox_slint::edit::diff(&text, &new))?;
                Ok(json!({ "action": name, "enabled": on.then(|| perox_designer::actions::enabled_name(&name)) }))
            },
        ),
        (
            CommandSpec::new("designer.use_action", "Use Form Action", Access::Edit)
                .description("Makes an element run an action: its trigger event (clicked, activated, …) forwards to the action's callback and its `enabled` follows the action's flag. Give `widget` for an existing element, or `parent` and `kind` (MenuItem in a Menu, Button in a toolbar) to add a new one captioned after the action.")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "action": { "description": "The action to use, or null to stop using one", "type": "string" },
                    "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }),
                    "parent": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }),
                    "kind": { "type": "string", "description": "With parent: MenuItem or Button" }
                }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let action = inv.str_arg("action")?;
                let (new, path) = if let Some(w) = inv.args["widget"].as_str() {
                    let path = widget_path(&doc, &comp, w)?;
                    // A project component (a custom button): its parameterless callback.
                    let file = resolve(s, inv, "path")?;
                    let custom = doc
                        .component(&comp)
                        .and_then(|c| c.at(&path))
                        .and_then(|el| perox_designer::components::definition(&file, &text, &el.kind))
                        .and_then(|d| perox_designer::actions::component_trigger(&d));
                    (perox_designer::actions::use_action_on(&text, &comp, &path, action, custom.as_deref()).map_err(|e| err(e.to_string()))?, path)
                } else {
                    let parent = widget_path(&doc, &comp, inv.str_arg("parent")?)?;
                    let kind = inv.args["kind"].as_str().unwrap_or("Button");
                    perox_designer::actions::add_user(&text, &comp, &parent, kind, action).map_err(|e| err(e.to_string()))?
                };
                apply_form_edits(s, id, perox_slint::edit::diff(&text, &new))?;
                Ok(json!({ "widget": path_key(&path) }))
            },
        ),
        (
            CommandSpec::new("designer.set_property", "Set Element Property", Access::Edit)
                .description("Sets an element property to a .slint expression (\"\\\"text\\\"\", \"12px\", \"true\", \"center\", \"root.width / 2\"), or removes it when value is null. Only that value's text changes. On a responsive form (see designer.size), `size` sets it for one window size: `compact` writes `root.compact ? value : wide value`, `wide` changes the wide side and keeps a compact one; null at `compact` drops the compact value.")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }),
                    "name": { "description": "The property: `text`, `width`…", "type": "string" },
                    "value": { "description": "A .slint expression (`\"\\\"Save\\\"\"`, `12px`, `true`), or null to remove the setting", "type": ["string", "null"] },
                    "size": { "description": "On a responsive form: the window size the value is for (default: every size, as written)", "type": "string", "enum": ["wide", "compact"] }
                }))),
            |s, inv| {
                use perox_designer::responsive::{self, Size};
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let path = widget_path(&doc, &comp, inv.str_arg("widget")?)?;
                let name = inv.str_arg("name")?;
                let mut value = inv.args["value"].as_str().map(str::to_owned);
                if let Some(size) = inv.args["size"].as_str() {
                    let size = if size == "compact" { Size::Compact } else { Size::Wide };
                    let c = doc.component(&comp).ok_or_else(|| err("No such component."))?;
                    let bp = responsive::breakpoint(&text, c).ok_or_else(|| {
                        err("This form isn't responsive: give its root `out property <bool> compact: self.width < 720px;` first (designer.declare_property).")
                    })?;
                    let el = c.at(&path).ok_or_else(|| err("No such element."))?;
                    let written = el
                        .props
                        .iter()
                        .find(|p| p.name == name)
                        .and_then(|p| text.get(p.value_span.clone()));
                    let at_root = path.is_empty();
                    value = match (value, size) {
                        (Some(v), _) => Some(
                            responsive::write(written, &v, size, name, &bp, at_root)
                                .map_err(|e| err(e.to_string()))?,
                        ),
                        // Null at compact: back to the wide value.
                        (None, Size::Compact) => written
                            .and_then(|w| {
                                let wide = responsive::split(w, &bp, at_root)?.1;
                                responsive::write(Some(w), wide, size, name, &bp, at_root).ok()
                            })
                            .or_else(|| written.map(str::to_owned)),
                        (None, Size::Wide) => None,
                    };
                }
                let edits = match value.as_deref() {
                    Some(v) => perox_slint::edit::set_property(&text, &comp, &path, name, v),
                    None => perox_slint::edit::remove_property(&text, &comp, &path, name),
                }
                .map_err(|e| err(e.to_string()))?;
                // Theme colours need `Palette` imported, as the designer does.
                let mut work = perox_slint::edit::apply(&text, &edits);
                if inv.args["value"].as_str().is_some_and(|v| v.contains("Palette.")) {
                    let e = perox_slint::edit::ensure_import(&work, "Palette", perox_designer::catalog::STD_WIDGETS);
                    work = perox_slint::edit::apply(&work, &e);
                }
                apply_form_edits(s, id, perox_slint::edit::diff(&text, &work))?;
                Ok(json!({ "ok": true }))
            },
        ),
        (
            CommandSpec::new("designer.remove_widget", "Remove Element", Access::Edit)
                .description("Removes an element (and its children) from a component.")
                .params(path_schema(json!({ "component": { "description": "The component in the file (default: its main window)", "type": "string" }, "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }) }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let path = widget_path(&doc, &comp, inv.str_arg("widget")?)?;
                // A Canvas or 3D View takes its wiring with it.
                let work = perox_designer::canvas::remove(&text, &comp, &path).map_err(|e| err(e.to_string()))?;
                apply_form_edits(s, id, perox_slint::edit::diff(&text, &work))?;
                Ok(json!({ "removed": path_key(&path) }))
            },
        ),
        (
            CommandSpec::new("designer.move_widget", "Move Element", Access::Edit)
                .description("Moves an element to child position `index` of `parent` (positions as before the move).")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }),
                    "parent": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }),
                    "index": { "description": "Its new position among the parent's children, from 0", "type": "integer", "minimum": 0 }
                }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let from = widget_path(&doc, &comp, inv.str_arg("widget")?)?;
                let parent = widget_path(&doc, &comp, inv.str_arg("parent")?)?;
                let index = opt_usize(inv, "index").unwrap_or(usize::MAX);
                let edits = perox_slint::edit::move_element(&text, &comp, &from, &parent, index).map_err(|e| err(e.to_string()))?;
                apply_form_edits(s, id, edits)?;
                Ok(json!({ "ok": true }))
            },
        ),
        (
            CommandSpec::new("designer.set_handler", "Set Event Handler", Access::Edit)
                .description("Wires an element's callback (clicked, edited, accepted, toggled, changed, selected, …) to a root callback `method` (declared if missing, and so a method of the generated <Component>Handlers trait), or unwires it when method is null. Or, with `code` instead of `method`, gives it .slint statements to run (`root.current = i; root.picked(i);`), for behaviour that stays in the form; `params` names the event's arguments.")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }),
                    "event": { "description": "The event: `clicked`, `edited`…", "type": "string" },
                    "method": { "description": "The root callback to call (default: `<id>_<event>`)", "type": ["string", "null"] },
                    "code": { "description": "The .slint code to run instead of a Rust handler", "type": "string" },
                    "params": { "description": "The event's parameter names, passed on to the callback", "type": "array", "items": { "type": "string" } }
                }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let path = widget_path(&doc, &comp, inv.str_arg("widget")?)?;
                let event = inv.str_arg("event")?;
                if let Some(code) = inv.args["code"].as_str() {
                    let params: Vec<&str> = inv.args["params"].as_array().into_iter().flatten().filter_map(|v| v.as_str()).collect();
                    let edits = perox_slint::edit::set_handler(&text, &comp, &path, event, &params, code).map_err(|e| err(e.to_string()))?;
                    let mut work = perox_slint::edit::apply(&text, &edits);
                    // Code that uses the style's Palette gets its import, as values do.
                    if code.contains("Palette.") {
                        let e = perox_slint::edit::ensure_import(&work, "Palette", perox_designer::catalog::STD_WIDGETS);
                        work = perox_slint::edit::apply(&work, &e);
                    }
                    apply_form_edits(s, id, perox_slint::edit::diff(&text, &work))?;
                    return Ok(json!({ "ok": true }));
                }
                // A project component's event: its parameters from its declaration, as the
                // designer's inspector has them.
                let kind = doc.component(&comp).and_then(|c| c.at(&path)).map(|e| e.kind.clone()).unwrap_or_default();
                let file = resolve(s, inv, "path")?;
                let own: Option<Vec<(String, String)>> = perox_designer::catalog::events(&kind).is_empty().then(|| {
                    perox_designer::components::definition(&file, &text, &kind)
                        .and_then(|d| d.callback(event).map(|cb| cb.params.iter().enumerate()
                            .map(|(i, (n, t))| (n.clone().unwrap_or_else(|| format!("arg{i}")), t.clone()))
                            .collect()))
                }).flatten();
                let edits = match inv.args["method"].as_str() {
                    Some(m) => match &own {
                        Some(params) => {
                            let p: Vec<(&str, &str)> = params.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
                            perox_designer::wire_event_with(&text, &comp, &path, event, &p, m)
                        }
                        None => perox_designer::wire_event(&text, &comp, &path, event, m),
                    }
                    .map(|new| perox_slint::edit::diff(&text, &new)),
                    None => perox_slint::edit::remove_handler(&text, &comp, &path, event),
                }
                .map_err(|e| err(e.to_string()))?;
                apply_form_edits(s, id, edits)?;
                Ok(json!({ "ok": true }))
            },
        ),
        (
            CommandSpec::new("designer.set_animation", "Animate Property", Access::Edit)
                .description("Makes an element's property change smoothly: `animate <property> { duration: …; easing: …; }`. duration like \"200ms\" or \"1s\" (an expression is fine); easing: linear, ease, ease-in, ease-out, ease-in-out, ease-out-back, ease-out-elastic, ease-out-bounce, cubic-bezier(…). remove: true stops animating it.")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }),
                    "property": { "description": "The property to animate", "type": "string" },
                    "duration": { "description": "How long changes take: `250ms`", "type": "string" },
                    "easing": { "description": "The easing curve: `ease-in-out`, `linear`…", "type": "string" },
                    "remove": { "description": "Stop animating it", "type": "boolean" }
                }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let path = widget_path(&doc, &comp, inv.str_arg("widget")?)?;
                let prop = inv.str_arg("property")?;
                let edits = if inv.args["remove"].as_bool() == Some(true) {
                    perox_slint::edit::remove_animation(&text, &comp, &path, prop)
                } else {
                    let duration = inv.args["duration"].as_str().unwrap_or("200ms");
                    perox_slint::edit::set_animation(&text, &comp, &path, prop, duration, inv.args["easing"].as_str())
                }
                .map_err(|e| err(e.to_string()))?;
                apply_form_edits(s, id, edits)?;
                Ok(json!({ "ok": true }))
            },
        ),
        (
            CommandSpec::new("designer.expose", "Use Property from Code", Access::Edit)
                .description("Makes an element's property readable and writable from Rust: names the element if needed and declares `in-out property <type> <id>_<prop> <=> <id>.<prop>;`, so the generated component gets get_<id>_<prop>() and set_<id>_<prop>(). With expose: false, removes that declaration.")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }),
                    "name": { "type": "string", "description": "The property, e.g. text, checked, value" },
                    "as": { "type": "string", "description": "The root property's name (default <id>_<prop>); e.g. a component passing its LineEdit's text through as `text`" },
                    "expose": { "type": "boolean", "description": "Default true" }
                }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let path = widget_path(&doc, &comp, inv.str_arg("widget")?)?;
                let prop = inv.str_arg("name")?;
                if inv.args["expose"].as_bool() == Some(false) {
                    let new = perox_designer::unexpose_property(&text, &comp, &path, prop).map_err(|e| err(e.to_string()))?;
                    apply_form_edits(s, id, perox_slint::edit::diff(&text, &new))?;
                    return Ok(json!({ "exposed": false }));
                }
                let as_name = inv.args["as"].as_str();
                // A project component's property: its type from the declaration.
                let file = resolve(s, inv, "path")?;
                let custom_ty = doc
                    .component(&comp)
                    .and_then(|c| c.at(&path))
                    .and_then(|el| perox_designer::components::definition(&file, &text, &el.kind))
                    .and_then(|d| d.properties.into_iter().find(|p| p.name == prop && p.visibility != "private"))
                    .and_then(|p| p.ty);
                let new = perox_designer::expose_property_as(&text, &comp, &path, prop, as_name, custom_ty.as_deref()).map_err(|e| err(e.to_string()))?;
                apply_form_edits(s, id, perox_slint::edit::diff(&text, &new))?;
                let doc = perox_slint::parse(&new);
                let name = as_name.map(str::to_owned).or_else(|| doc
                    .component(&comp)
                    .and_then(|c| {
                        let el = c.at(&path)?;
                        c.exposing(&format!("{}.{prop}", el.id.as_ref()?)).map(|p| p.name.clone())
                    }))
                    .unwrap_or_default();
                let r = perox_slint::codegen::rust_name(&name);
                Ok(json!({ "exposed": true, "property": name, "rust": [format!("get_{r}"), format!("set_{r}")] }))
            },
        ),
        (
            CommandSpec::new("designer.go_to_handler", "Go to Element Handler", Access::Edit)
                .description("Like double-clicking an event in the designer: wires the element's callback to `<id>_<event>` if it isn't yet, then shows the Rust method (adding it to the `impl <Component>Handlers` block).")
                .params(path_schema(json!({ "component": { "description": "The component in the file (default: its main window)", "type": "string" }, "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }), "event": { "description": "The event (`clicked`); default: the element's main one", "type": "string" } }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let path = widget_path(&doc, &comp, inv.str_arg("widget")?)?;
                let event = inv.str_arg("event")?;
                let mut d = perox_designer::Designer::new();
                d.component = Some(comp);
                let actions = d.go_to_handler(&text, &path, event);
                if let Some(e) = d.error {
                    return Err(err(e));
                }
                let mut opened = Value::Null;
                for a in actions {
                    match a {
                        perox_designer::Action::Edit(edits) => apply_form_edits(s, id, edits)?,
                        perox_designer::Action::OpenHandler { form, method, params } => {
                            opened = open_handler(s, &form, &method, &params)?;
                        }
                        _ => {}
                    }
                }
                Ok(opened)
            },
        ),
        (
            CommandSpec::new("designer.break_layout", "Break Layout", Access::Edit)
                .description("Qt-style Break Layout: a layout (VerticalBox, HorizontalBox, GridBox…) becomes a Rectangle, or a window/tab/rectangle holding a single layout takes over its children. Every element keeps its place, now as x, y, width, height. The form must be showing in the designer.")
                .params(path_schema(json!({ "component": { "description": "The component in the file (default: its main window)", "type": "string" }, "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }) }))),
            |s, inv| relayout_command(s, inv, None),
        ),
        (
            CommandSpec::new("designer.lay_out", "Lay Out", Access::Edit)
                .description("Puts a container's freely placed children into a layout, ordered by where they sit: direction vertical, horizontal or grid. A nested Rectangle becomes the layout; a window or tab gets a new layout inside. The form must be showing in the designer.")
                .params(path_schema(json!({
                    "component": { "description": "The component in the file (default: its main window)", "type": "string" },
                    "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }),
                    "direction": { "description": "`vertical`, `horizontal` or `grid`", "type": "string", "enum": ["vertical", "horizontal", "grid"] }
                }))),
            |s, inv| {
                let dir = match inv.str_arg("direction")? {
                    "vertical" => perox_designer::free::Direction::Vertical,
                    "horizontal" => perox_designer::free::Direction::Horizontal,
                    "grid" => perox_designer::free::Direction::Grid,
                    other => return Err(err(format!("Unknown direction `{other}`."))),
                };
                relayout_command(s, inv, Some(dir))
            },
        ),
        (
            CommandSpec::new("designer.select", "Select Element", Access::Read)
                .description("Shows a form in the designer with an element selected (for screenshots and pointing things out).")
                .params(path_schema(json!({ "component": { "description": "The component in the file (default: its main window)", "type": "string" }, "widget": json!({ "type": "string", "description": "Element id, or a path like #0.1 (# is the component root)" }) }))),
            |s, inv| {
                let (id, text) = form_text(s, inv)?;
                let doc = perox_slint::parse(&text);
                let comp = component_name(&doc, inv)?;
                let path = widget_path(&doc, &comp, inv.str_arg("widget")?)?;
                if let Some(doc) = s.docs.get_mut(id) {
                    doc.design_view = true;
                    if let Some(d) = doc.designer.as_mut() {
                        d.component = Some(comp);
                        d.selected = Some(path.clone());
                    }
                }
                Ok(json!({ "selected": path_key(&path) }))
            },
        ),
        (
            CommandSpec::new("designer.reveal_property", "Show Property", Access::Read)
                .description("Scrolls the designer's properties panel to a property of the selected element (as a person scrolls to find it), so it's on screen: for screenshots, and to point at it.")
                .params(path_schema(json!({ "name": { "type": "string", "description": "The property, e.g. text, placeholder-text" } }))),
            |s, inv| {
                let (id, _) = form_text(s, inv)?;
                let name = inv.str_arg("name")?.to_owned();
                if let Some(d) = s.docs.get_mut(id).and_then(|doc| doc.designer.as_mut()) {
                    d.reveal_prop = Some(name.clone());
                }
                s.ctx.request_repaint();
                Ok(json!({ "revealing": name }))
            },
        ),
        (
            CommandSpec::new("designer.view", "Design or Source", Access::Read)
                .description("Shows a form's Design view (the designer) or its Source (the .slint text), as the switch above the form does. `mode`: `design` (default) or `source`.")
                .params(path_schema(json!({ "mode": { "type": "string", "enum": ["design", "source"], "description": "Which view" } }))),
            |s, inv| {
                let (id, _) = form_text(s, inv)?;
                let design = inv.args["mode"].as_str() != Some("source");
                if let Some(doc) = s.docs.get_mut(id) {
                    doc.design_view = design;
                    if !design {
                        doc.editor.focus_requested = true;
                    }
                }
                Ok(json!({ "view": if design { "design" } else { "source" } }))
            },
        ),
        (
            CommandSpec::new("designer.size", "Design for Size", Access::Read)
                .description("The window size a responsive form is previewed and edited at, as the Wide / Compact buttons in the designer's toolbar. At `compact` the form shows at a phone's width, and property changes made in the designer apply at that size only (written as `root.compact ? compact : wide`); at `wide` they apply to every size unless changed for compact. Without `size`, says which it is. A form is responsive when its root has `out property <bool> compact: self.width < 720px;` (add it with designer.declare_property, or the toolbar's Make responsive).")
                .params(path_schema(json!({ "size": { "type": "string", "enum": ["wide", "compact"], "description": "The size to switch to" } }))),
            |s, inv| {
                use perox_designer::responsive::Size;
                let (id, _) = form_text(s, inv)?;
                let d = s
                    .docs
                    .get_mut(id)
                    .and_then(|doc| doc.designer.as_mut())
                    .ok_or_else(|| err("The form isn't open in the designer."))?;
                let Some(bp) = d.breakpoint().cloned() else {
                    return Err(err("This form isn't responsive: it has no `out property <bool> compact: self.width < 720px;` (or another bool property bound to the window's width)."));
                };
                match inv.args["size"].as_str() {
                    Some("compact") => d.set_size(Size::Compact),
                    Some("wide") => d.set_size(Size::Wide),
                    _ => {}
                }
                s.ctx.request_repaint();
                Ok(json!({
                    "size": if d.size() == Size::Compact { "compact" } else { "wide" },
                    "property": bp.prop,
                    "below": bp.below,
                }))
            },
        ),
        // ── projects ──
        (
            CommandSpec::new("project.open", "Open Project", Access::Edit)
                .description("Opens the Cargo project or workspace containing a folder or file. Starts rust-analyzer for it.")
                .params(json!({ "type": "object", "required": ["path"], "properties": { "path": { "type": "string", "description": "Absolute path" } } })),
            |s, inv| open_project(s, Path::new(inv.str_arg("path")?)),
        ),
        (
            CommandSpec::new("project.new", "New App", Access::Edit)
                .description("Creates an app from a template in a new folder and opens it: a GUI app shows its main window in the designer, a console program its main.rs. `path` is the new folder (absolute); its name becomes the package name. `template` is one of project.templates (default: starter).")
                .params(json!({ "type": "object", "required": ["path"], "properties": {
                    "path": { "type": "string", "description": "Absolute path of a folder that doesn't exist yet (or is empty)" },
                    "template": { "description": "The template: `empty` (an empty window), `starter`, `document`, `records`, `dashboard`, `drawing`, `folder-report` or `console`", "type": "string", "enum": crate::templates::TEMPLATES.iter().map(|t| t.id).collect::<Vec<_>>(), "default": "starter" }
                } })),
            |s, inv| {
                let dir = PathBuf::from(inv.str_arg("path")?);
                if !dir.is_absolute() {
                    return Err(err("Give an absolute path for the new app's folder."));
                }
                let id = inv.args["template"].as_str().unwrap_or("starter");
                let t = crate::templates::template(id).ok_or_else(|| {
                    let ids: Vec<&str> = crate::templates::TEMPLATES.iter().map(|t| t.id).collect();
                    err(format!("No template `{id}`. There are: {}.", ids.join(", ")))
                })?;
                toolchain_ready()?;
                let sdk = perox_build::tools::sdk_dir()
                    .ok_or_else(|| err("Can't find the PeroxIDE runtime crates (perox-ui). Reinstall, or set PEROXIDE_SDK."))?;
                let first = crate::templates::create_app(&dir, &sdk, t).map_err(err)?;
                // Its own icon from the start (App Properties replaces it), also as the
                // main window's icon.
                if let Ok(d) = crate::app_details::Details::read(&dir)
                    && let Ok(icon) = crate::app_properties::generate_icon(&dir, &d.display_name)
                {
                    let _ = crate::app_properties::sync_window_icon(&dir, &icon);
                }
                open_project(s, &dir)?;
                open_file(s, &first, None, None)?;
                Ok(json!({ "created": dir, "template": t.id, "opened": first }))
            },
        ),
        (
            CommandSpec::new("project.samples", "Open Sample…", Access::Read)
                .description("The sample apps installed with PeroxIDE (name, title, what it is), which project.open_sample opens. From the menu, shows them to pick from.")
                .params(json!({ "type": "object", "properties": {} })),
            |s, inv| {
                let list = samples_list();
                if !matches!(inv.origin, Origin::Agent { .. }) {
                    s.samples_window = true;
                }
                Ok(json!(list
                    .iter()
                    .map(|(n, t, d)| json!({ "name": n, "title": t, "description": d }))
                    .collect::<Vec<_>>()))
            },
        ),
        (
            CommandSpec::new("project.open_sample", "Open Sample App", Access::Edit)
                .description("Copies a sample app (see project.samples) into your projects folder (Projects in PeroxIDE's storage on Android, Documents/PeroxIDE elsewhere, or PeroxIDE in your home folder when Documents is in OneDrive; or `path`) and opens it. A copy already there is opened as it is.")
                .params(json!({ "type": "object", "required": ["name"], "properties": {
                    "name": { "type": "string", "description": "The sample, e.g. barista" },
                    "path": { "type": "string", "description": "Where to put the copy (absolute; default: the projects folder/<name>)" }
                } })),
            |s, inv| {
                let name = inv.str_arg("name")?.to_owned();
                toolchain_ready()?;
                let src = perox_build::tools::bundled("samples")
                    .map(|d| d.join(&name))
                    .filter(|d| d.join("Cargo.toml").is_file())
                    .ok_or_else(|| {
                        let names: Vec<String> = samples_list().into_iter().map(|(n, _, _)| n).collect();
                        err(format!("No sample `{name}`. There are: {}.", names.join(", ")))
                    })?;
                let dir = match inv.args.get("path").and_then(Value::as_str) {
                    Some(p) => PathBuf::from(p),
                    None => projects_root().join(&name),
                };
                let fresh = !dir.join("Cargo.toml").is_file();
                if fresh {
                    let sdk = perox_build::tools::sdk_dir()
                        .ok_or_else(|| err("Can't find the PeroxIDE runtime crates (perox-ui)."))?;
                    copy_sample(&src, &dir, &sdk).map_err(err)?;
                    let _ = perox_build::setup::seed_crates();
                }
                open_project(s, &dir)?;
                let first = ["ui/main_window.slint", "src/main.rs"]
                    .iter()
                    .map(|f| dir.join(f))
                    .find(|p| p.is_file());
                if let Some(f) = &first {
                    open_file(s, f, None, None)?;
                }
                Ok(json!({ "opened": dir, "copied": fresh, "file": first }))
            },
        ),
        (
            CommandSpec::new("project.templates", "App Templates", Access::Read)
                .description("The templates project.new can start an app from: id, title, what it is, and whether it's a console program."),
            |_, _| {
                Ok(json!(crate::templates::TEMPLATES.iter().map(|t| json!({
                    "id": t.id, "title": t.title, "summary": t.summary, "console": t.console
                })).collect::<Vec<_>>()))
            },
        ),
        (
            CommandSpec::new("form.new", "New Window or Dialog", Access::Edit)
                .description("Adds a window or dialog to the project: writes a new .slint file (the type name comes from the file name: settings_dialog.slint → SettingsDialog), exports it from the main .slint file so Rust can use it, and opens it in the designer. Dialogs get OK and Cancel and an `exec` method in Rust.")
                .params(path_schema(json!({
                    "kind": { "type": "string", "enum": ["window", "dialog", "component"], "description": "Default: dialog. A component is a reusable part for other forms (offered in the palette), not a window." },
                    "inherits": { "type": "string", "description": "Instead of a blank window or dialog: inherit this exported component (form inheritance). It starts with everything that form has; its own elements are added after them, and the base's properties can be set on it." }
                }))),
            |s, inv| {
                let path = resolve(s, inv, "path")?;
                if path.extension().is_none_or(|e| e != "slint") {
                    return Err(err("The file must end in .slint."));
                }
                let kind = match inv.args["kind"].as_str() {
                    Some("window") => crate::templates::FormKind::Window,
                    Some("component") => crate::templates::FormKind::Component,
                    _ => crate::templates::FormKind::Dialog,
                };
                let name = match inv.args["inherits"].as_str() {
                    Some(base) => {
                        let root = s.project.as_ref().map(|p| p.root.join("ui")).ok_or_else(|| err("No project is open."))?;
                        let file = crate::templates::exported_forms(&root)
                            .into_iter()
                            .find(|(n, _)| n == base)
                            .map(|(_, f)| f)
                            .ok_or_else(|| err(format!("No exported component `{base}` in ui/.")))?;
                        crate::templates::add_inherited_form(&path, base, &file).map_err(err)?
                    }
                    None => crate::templates::add_form(&path, kind).map_err(err)?,
                };
                if let Some(p) = &s.project {
                    s.tree = Some(p.file_tree(20_000));
                    s.files = p.files(50_000);
                }
                open_file(s, &path, None, None)?;
                Ok(json!({ "created": rel(s, &path), "component": name }))
            },
        ),
        (
            CommandSpec::new("file.new", "New File", Access::Edit)
                .description("Makes a new, empty file in the project (its folder too, if needed) and opens it in the editor. Fails if the file is there already. For a window, dialog or component, use form.new: it writes the form and exports it.")
                .params(path_schema(json!({}))),
            |s, inv| {
                let path = resolve(s, inv, "path")?;
                if path.exists() {
                    return Err(err(format!("{} is there already.", rel(s, &path))));
                }
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| err(e.to_string()))?;
                }
                crate::atomic::write(&path, b"").map_err(|e| err(e.to_string()))?;
                s.refresh_tree();
                open_file(s, &path, None, None)?;
                Ok(json!({ "created": rel(s, &path) }))
            },
        ),
        (CommandSpec::new("file.new_dialog", "New File…", Access::Edit).ui_only(), |s, _| {
            s.new_file_requested = true;
            Ok(Value::Null)
        }),
        (CommandSpec::new("form.new_window_dialog", "New Window…", Access::Edit).ui_only(), |s, _| {
            s.new_form_requested = Some(crate::templates::FormKind::Window);
            Ok(Value::Null)
        }),
        (CommandSpec::new("form.new_component_dialog", "New Component…", Access::Edit).ui_only(), |s, _| {
            s.new_form_requested = Some(crate::templates::FormKind::Component);
            Ok(Value::Null)
        }),
        (CommandSpec::new("form.new_inherited_dialog", "New Inherited Form…", Access::Edit).ui_only(), |s, _| {
            let root = s.project.as_ref().map(|p| p.root.join("ui")).ok_or_else(|| err("No project is open."))?;
            s.inherit_picker = Some(crate::templates::exported_forms(&root));
            Ok(Value::Null)
        }),
        (CommandSpec::new("form.new_dialog_dialog", "New Dialog…", Access::Edit).ui_only(), |s, _| {
            s.new_form_requested = Some(crate::templates::FormKind::Dialog);
            Ok(Value::Null)
        }),
        (CommandSpec::new("project.new_dialog", "New App…", Access::Edit).ui_only(), |s, _| {
            s.new_dialog_requested = true;
            Ok(Value::Null)
        }),
        (CommandSpec::new("project.open_dialog", "Open Project…", Access::Edit).ui_only(), |s, _| {
            s.open_dialog_requested = true;
            Ok(Value::Null)
        }),
        (
            CommandSpec::new("project.info", "Project Info", Access::Read)
                .description("The open project: root folder, name, packages and their targets (bin, lib, test…)."),
            |s, _| s.project.as_ref().map(project_info).ok_or_else(|| err("No project is open.")),
        ),
        (
            CommandSpec::new("project.files", "List Project Files", Access::Read)
                .description("Files in the project (relative paths), respecting .gitignore and skipping target/.")
                .params(json!({ "type": "object", "properties": { "limit": { "description": "At most this many files", "type": "integer", "default": 2000 } } })),
            |s, inv| {
                let p = s.project.as_ref().ok_or_else(|| err("No project is open."))?;
                Ok(json!(p.files(opt_usize(inv, "limit").unwrap_or(2000))))
            },
        ),
        // ── files ──
        (
            CommandSpec::new("file.open", "Open File", Access::Read)
                .description("Opens a file in an editor tab (or switches to it) and optionally moves the cursor to a line and column.")
                .params(path_schema(line_col.clone())),
            |s, inv| {
                let path = resolve(s, inv, "path")?;
                open_file(s, &path, opt_usize(inv, "line"), opt_usize(inv, "column"))?;
                Ok(json!({ "opened": rel(s, &path) }))
            },
        ),
        (
            CommandSpec::new("file.read", "Read File", Access::Read)
                .description("A file's text as the editor has it (including unsaved changes), optionally a range of lines, with line numbers.")
                .params(path_schema(json!({
                    "start_line": { "description": "First line, from 1 (default: 1)", "type": "integer", "minimum": 1 },
                    "end_line": { "description": "Last line, from 1 (default: the end)", "type": "integer", "minimum": 1 }
                }))),
            |s, inv| {
                let path = resolve(s, inv, "path")?;
                let text = match s.docs.by_path(&path).and_then(|id| s.docs.get(id)) {
                    Some(d) => d.editor.core.text(),
                    None => std::fs::read_to_string(&path).map_err(|e| err(format!("{}: {e}", path.display())))?,
                };
                let lines: Vec<&str> = text.lines().collect();
                let start = opt_usize(inv, "start_line").unwrap_or(1).max(1);
                let end = opt_usize(inv, "end_line").unwrap_or(lines.len()).min(lines.len());
                let body: String = (start..=end)
                    .filter_map(|n| lines.get(n - 1).map(|l| format!("{n:>5}  {l}\n")))
                    .collect();
                Ok(json!({ "path": rel(s, &path), "total_lines": lines.len(), "text": body }))
            },
        ),
        (
            CommandSpec::new("file.write", "Write File", Access::Edit)
                .description("Replaces a file's whole text. If it's open, the change goes into the editor (undoable, unsaved); otherwise the file is written (and created if needed).")
                .params(path_schema(json!({ "text": { "description": "The file's whole new contents", "type": "string" } }))),
            |s, inv| {
                let path = resolve(s, inv, "path")?;
                let text = inv.str_arg("text")?.to_owned();
                if let Some(id) = s.docs.by_path(&path) {
                    let doc = s.docs.get_mut(id).expect("by_path");
                    doc.editor.set_text(&text);
                    let edits = doc.editor.take_lsp_edits();
                    s.lsp.did_change(id, &s.docs, &edits);
                    return Ok(json!({ "updated_editor": rel(s, &path), "saved": false }));
                }
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| err(e.to_string()))?;
                }
                crate::atomic::write(&path, text.as_bytes()).map_err(|e| err(e.to_string()))?;
                s.refresh_tree();
                Ok(json!({ "written": rel(s, &path) }))
            },
        ),
        (
            CommandSpec::new("editor.replace", "Replace Text", Access::Edit)
                .description("Replaces text between two positions (1-based line and column; end is exclusive) in a file, opening it if needed. Undoable; the file isn't saved.")
                .params(path_schema(json!({
                    "start_line": { "description": "First line, from 1", "type": "integer" }, "start_column": { "description": "Start column, from 1", "type": "integer" },
                    "end_line": { "description": "Last line, from 1", "type": "integer" }, "end_column": { "description": "End column (exclusive), from 1", "type": "integer" },
                    "text": { "description": "The new text (empty to delete)", "type": "string" }
                }))),
            |s, inv| {
                let path = resolve(s, inv, "path")?;
                let id = open_file(s, &path, None, None)?;
                let num = |n: &str| opt_usize(inv, n).ok_or_else(|| CommandError::InvalidArgs(format!("`{n}` is required")));
                let (sl, sc, el, ec) = (num("start_line")?, num("start_column")?, num("end_line")?, num("end_column")?);
                let text = inv.str_arg("text")?.to_owned();
                let doc = s.docs.get_mut(id).expect("just opened");
                let d = &doc.editor.core.doc;
                let start = d.char_of(Pos { line: sl.saturating_sub(1), col: sc.saturating_sub(1) });
                let end = d.char_of(Pos { line: el.saturating_sub(1), col: ec.saturating_sub(1) });
                doc.editor.apply_extra_edits(vec![Change::replace(start..end.max(start), text)]);
                let edits = doc.editor.take_lsp_edits();
                s.lsp.did_change(id, &s.docs, &edits);
                Ok(json!({ "edited": rel(s, &path) }))
            },
        ),
        (
            CommandSpec::new("editor.type", "Type Text", Access::Edit)
                .description("Types text into the active editor at the cursor, keystroke by keystroke, as a person would: brackets auto-close, Enter indents, and the completion popup opens. Use editor.completions to see it. Optionally move the cursor first (1-based line/column).")
                .params(json!({ "type": "object", "required": ["text"], "properties": {
                    "text": { "description": "What to type, as if from the keyboard (brackets close themselves, as for a person)", "type": "string" }, "line": { "description": "Line to type at, from 1 (default: the cursor)", "type": "integer" }, "column": { "description": "Column to type at, from 1 (default: the cursor)", "type": "integer" }
                }})),
            |s, inv| {
                let id = s.active_doc.ok_or_else(|| err("No editor is active."))?;
                let text = inv.str_arg("text")?.to_owned();
                let doc = s.docs.get_mut(id).ok_or_else(|| err("No editor is active."))?;
                if let Some(line) = opt_usize(inv, "line") {
                    doc.editor.goto(line.saturating_sub(1), opt_usize(inv, "column").unwrap_or(1).saturating_sub(1));
                }
                let requests = doc.editor.type_text(&text, &s.recency);
                let edits = doc.editor.take_lsp_edits();
                s.lsp.did_change(id, &s.docs, &edits);
                for r in &requests {
                    s.lsp.request(id, &s.docs, r);
                }
                Ok(json!({ "typed": text.chars().count(), "requests": requests.len() }))
            },
        ),
        (
            CommandSpec::new("editor.completions", "Completion List", Access::Read)
                .description("What the active editor's completion popup offers right now, best first (empty if closed), and which one is selected (Enter or Tab takes it). Completions arrive a moment after typing.")
                .params(json!({ "type": "object", "properties": { "limit": { "description": "At most this many", "type": "integer", "default": 20 } } })),
            |s, inv| {
                let doc = s.active_doc.and_then(|id| s.docs.get(id)).ok_or_else(|| err("No editor is active."))?;
                let Some(p) = &doc.editor.popup else { return Ok(json!([])) };
                let n = opt_usize(inv, "limit").unwrap_or(20);
                Ok(json!(p.shown.iter().take(n).enumerate().map(|(row, i)| {
                    let it = &p.items[*i];
                    json!({ "label": it.label, "detail": it.detail, "kind": it.kind.tag(), "extra": it.label_detail, "selected": row == p.selected })
                }).collect::<Vec<_>>()))
            },
        ),
        (
            CommandSpec::new("editor.accept_completion", "Accept Completion", Access::Edit)
                .description("Accepts an item from the completion popup (index into editor.completions, default 0), exactly like pressing Enter on it.")
                .params(json!({ "type": "object", "properties": { "index": { "description": "Which completion, from 0, as editor.completions listed them", "type": "integer", "default": 0 } } })),
            |s, inv| {
                let id = s.active_doc.ok_or_else(|| err("No editor is active."))?;
                let doc = s.docs.get_mut(id).ok_or_else(|| err("No editor is active."))?;
                let requests = doc
                    .editor
                    .accept_completion_at(opt_usize(inv, "index").unwrap_or(0), &mut s.recency)
                    .ok_or_else(|| err("No completion popup, or no such item."))?;
                let edits = doc.editor.take_lsp_edits();
                s.lsp.did_change(id, &s.docs, &edits);
                for r in &requests {
                    s.lsp.request(id, &s.docs, r);
                }
                Ok(json!({ "accepted": true }))
            },
        ),
        (
            CommandSpec::new("editor.goto_line", "Go to Line", Access::Read)
                .description("Moves the active editor's cursor to a 1-based line (and column) and scrolls there.")
                .params(json!({ "type": "object", "required": ["line"], "properties": {
                    "line": { "description": "Line, from 1", "type": "integer", "minimum": 1 }, "column": { "description": "Column, from 1", "type": "integer", "minimum": 1 }
                }})),
            |s, inv| {
                let line = opt_usize(inv, "line").ok_or_else(|| CommandError::InvalidArgs("`line` is required".into()))?;
                let doc = s.active_doc.and_then(|id| s.docs.get_mut(id)).ok_or_else(|| err("No editor is active."))?;
                doc.editor.goto(line.saturating_sub(1), opt_usize(inv, "column").unwrap_or(1).saturating_sub(1));
                doc.editor.focus_requested = true;
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("editor.references", "Find All References", Access::Read)
                .description("Finds every use of the symbol at the cursor. Results appear in the References panel a moment later; read them with editor.reference_list."),
            |s, _| {
                let (id, _, head) = active(s)?;
                lsp_request(s, id, Request::References { at: head })?;
                Ok(json!({ "requested": true }))
            },
        ),
        (
            CommandSpec::new("editor.reference_list", "Reference List", Access::Read)
                .description("Results of the last Find All References: file, line, column, and the line's text."),
            |s, _| {
                Ok(json!(s.references.iter().map(|(p, l, c, t)| json!({ "path": rel(s, p), "line": l, "column": c, "text": t })).collect::<Vec<_>>()))
            },
        ),
        (CommandSpec::new("editor.rename_prompt", "Rename Symbol…", Access::Edit).ui_only(), |s, _| {
            let (id, _, head) = active(s)?;
            let doc = s.docs.get(id).expect("active");
            let (a, b) = perox_editor::core::word_at(&doc.editor.core.doc, head);
            s.rename = Some(doc.editor.core.doc.slice(a..b));
            Ok(Value::Null)
        }),
        (
            CommandSpec::new("editor.rename", "Rename Symbol", Access::Edit)
                .description("Renames the symbol at the active editor's cursor everywhere it's used (all files). Changes are unsaved and undoable.")
                .params(json!({ "type": "object", "required": ["new_name"], "properties": { "new_name": { "description": "The new name", "type": "string" } } })),
            |s, inv| {
                let (id, _, head) = active(s)?;
                let new_name = inv.str_arg("new_name")?.trim().to_owned();
                if new_name.is_empty() {
                    return Err(CommandError::InvalidArgs("`new_name` is empty".into()));
                }
                lsp_request(s, id, Request::Rename { at: head, new_name })?;
                Ok(json!({ "requested": true }))
            },
        ),
        (
            CommandSpec::new("editor.code_actions", "Quick Fix…", Access::Read)
                .description("Asks for quick fixes and refactorings at the cursor or selection. They appear as a menu a moment later; list them with editor.code_action_list and apply one with editor.apply_code_action."),
            |s, _| {
                let (id, range, _) = active(s)?;
                lsp_request(s, id, Request::CodeActions { range })?;
                Ok(json!({ "requested": true }))
            },
        ),
        (
            CommandSpec::new("editor.code_action_list", "Code Action List", Access::Read)
                .description("The quick fixes and refactorings currently offered (titles, by index)."),
            |s, _| Ok(json!(s.code_actions.as_ref().map(|(_, items)| items.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>()).unwrap_or_default())),
        ),
        (
            CommandSpec::new("editor.apply_code_action", "Apply Code Action", Access::Edit)
                .description("Applies a quick fix or refactoring from editor.code_action_list by index.")
                .params(json!({ "type": "object", "required": ["index"], "properties": { "index": { "description": "Which action, from 0, as editor.code_actions listed them", "type": "integer" } } })),
            |s, inv| {
                let i = opt_usize(inv, "index").ok_or_else(|| CommandError::InvalidArgs("`index` is required".into()))?;
                let (_, items) = s.code_actions.take().ok_or_else(|| err("No code actions are offered right now."))?;
                let (title, action) = items.into_iter().nth(i).ok_or_else(|| err("No such code action."))?;
                let mut effects = Vec::new();
                s.lsp.run_code_action(action, &mut effects);
                for e in effects {
                    match e {
                        crate::lsp::Effect::WorkspaceEdit(v) => {
                            apply_workspace_edit(s, &v);
                        }
                        crate::lsp::Effect::Message(m) => s.status = m,
                        _ => {}
                    }
                }
                Ok(json!({ "applied": title }))
            },
        ),
        (
            CommandSpec::new("editor.format", "Format Document", Access::Edit)
                .description("Formats the active file with rustfmt (through rust-analyzer). Undoable; not saved."),
            |s, _| {
                let (id, _, _) = active(s)?;
                lsp_request(s, id, Request::Format)?;
                Ok(json!({ "requested": true }))
            },
        ),
        (
            CommandSpec::new("view.toggle_perf", "Performance Overlay", Access::Read)
                .description("Shows or hides the frame-time overlay (top right)."),
            |s, _| {
                s.perf.overlay = !s.perf.overlay;
                Ok(json!({ "overlay": s.perf.overlay }))
            },
        ),
        (
            CommandSpec::new("perf.bench", "Performance Benchmark", Access::Read)
                .description("Forces `frames` frames in a row (default 120) and clears the history first, so perf.stats then says what drawing the window as it is now costs. Wait about frames/60 seconds before reading perf.stats.")
                .params(json!({ "type": "object", "properties": { "frames": { "description": "How many frames to time", "type": "integer", "minimum": 1, "maximum": 1000 } } })),
            |s, inv| {
                s.perf.reset();
                s.perf.bench_left = inv.args["frames"].as_u64().unwrap_or(120) as u32;
                s.ctx.request_repaint();
                Ok(json!({ "frames": s.perf.bench_left }))
            },
        ),
        (
            CommandSpec::new("perf.stats", "Performance Stats", Access::Read)
                .description("How fast the IDE draws: frames in the last `window_s` seconds (default 5), frames per second, frame build time (mean, p50, p95, max ms), the slowest frame since the last reset, resident memory, the memory of the programs it started (`helpers_mb`: rust-analyzer…), and forms open vs. forms holding a live preview. With nothing happening, fps should be about 0 (it only draws when something changes). `reset: true` clears the history first (then wait, do something, and ask again).")
                .params(json!({ "type": "object", "properties": { "window_s": { "description": "Report the last this-many seconds", "type": "number" }, "reset": { "description": "Start counting afresh after this report", "type": "boolean" } } })),
            |s, inv| {
                if inv.args["reset"].as_bool() == Some(true) {
                    s.perf.reset();
                }
                let w = inv.args["window_s"].as_f64().unwrap_or(5.0).clamp(0.5, 10.0);
                let mut out = s.perf.stats(std::time::Duration::from_secs_f64(w));
                // Forms open, and how many hold a live preview (the rest were freed while hidden).
                let forms: Vec<bool> = s.docs.list.iter().filter_map(|d| d.designer.as_ref()).map(|d| d.preview.is_built()).collect();
                out["forms_open"] = json!(forms.len());
                out["form_previews_live"] = json!(forms.iter().filter(|b| **b).count());
                // Textures egui holds (each a GPU texture): the font atlas, previews, icons.
                let tex = s.ctx.tex_manager();
                let tex = tex.read();
                let sizes: usize = tex.allocated().map(|(_, m)| m.bytes_used()).sum();
                out["textures"] = json!({ "count": tex.num_allocated(), "mb": (sizes as f64 / 1e5).round() / 10.0 });
                // Where the designer's time went since the last read: mean ms per run.
                let scopes: serde_json::Map<String, Value> = perox_designer::prof::take()
                    .into_iter()
                    .map(|(k, ms, n)| (k.to_owned(), json!({ "mean_ms": (ms * 100.0).round() / 100.0, "runs": n })))
                    .collect();
                if !scopes.is_empty() {
                    out["designer"] = Value::Object(scopes);
                }
                Ok(out)
            },
        ),
        (
            CommandSpec::new("view.theme", "Theme", Access::Edit)
                .description("Sets the IDE's colours: `light`, `dark`, or `system` (as the system is). Kept in the settings. The designer's preview has its own light or dark (designer.app_style).")
                .params(json!({ "type": "object", "required": ["theme"], "properties": { "theme": { "description": "`system`, `light` or `dark`", "type": "string", "enum": ["system", "light", "dark"] } } })),
            |s, inv| {
                let id = inv.str_arg("theme")?;
                let theme = crate::settings::Theme::from_id(id).ok_or_else(|| err(format!("No theme `{id}`: system, light or dark.")))?;
                s.settings.theme = theme;
                s.settings.save();
                s.ctx.set_theme(theme.preference());
                s.ctx.request_repaint();
                s.status = format!("Theme: {}", theme.label());
                Ok(json!({ "theme": theme.id() }))
            },
        ),
        (
            CommandSpec::new("view.collapse", "Collapse Sidebar", Access::Edit)
                .description("Collapses a sidebar to a strip at its edge, or opens it again: `explorer` (the project's files), `widgets` (the designer's widgets library) `objects` (the designer's Objects and properties) or `panel` (Problems, Output and the rest, below the editors). `collapsed` true or false; left out, it toggles. Kept in the settings. Returns which are collapsed.")
                .params(json!({ "type": "object", "required": ["sidebar"], "properties": {
                    "sidebar": { "description": "`explorer`, `widgets`, `objects` or `panel`", "type": "string", "enum": ["explorer", "widgets", "objects", "panel"] },
                    "collapsed": { "description": "true collapses, false opens; left out toggles", "type": "boolean" }
                } })),
            |s, inv| {
                use perox_designer::sidebar;
                let name = inv.str_arg("sidebar")?;
                let name = *sidebar::ALL.iter().find(|n| **n == name).ok_or_else(|| err(format!("No sidebar `{name}`: explorer, widgets, objects or panel.")))?;
                let now = sidebar::collapsed(&s.ctx, name);
                let want = inv.bool_arg("collapsed")?.unwrap_or(!now);
                sidebar::set_collapsed(&s.ctx, name, want);
                let collapsed: Vec<&str> = sidebar::ALL.iter().copied().filter(|n| sidebar::collapsed(&s.ctx, n)).collect();
                s.status = format!("{} {}", sidebar::label(name), if want { "collapsed" } else { "shown" });
                Ok(json!({ "collapsed": collapsed }))
            },
        ),
        (
            CommandSpec::new("view.toggle_intro", "Opening Animation", Access::Edit)
                .description("Turns the opening animation (shown when PeroxIDE starts) off or on."),
            |s, _| {
                s.settings.skip_intro = !s.settings.skip_intro;
                s.settings.save();
                s.status = format!("Opening animation {}", if s.settings.skip_intro { "off" } else { "on" });
                Ok(json!({ "opening_animation": !s.settings.skip_intro }))
            },
        ),
        (
            CommandSpec::new("editor.toggle_format_on_save", "Format on Save", Access::Edit)
                .description("Turns formatting Rust files on save on or off."),
            |s, _| {
                s.settings.format_on_save = !s.settings.format_on_save;
                s.settings.save();
                s.status = format!("Format on save {}", if s.settings.format_on_save { "on" } else { "off" });
                Ok(json!({ "format_on_save": s.settings.format_on_save }))
            },
        ),
        (
            CommandSpec::new("edit.undo", "Undo", Access::Edit)
                .description("Undoes the last edit in a file (default: the active one), whether typed, made by a command, or made in the designer. Not saved.")
                .params(json!({ "type": "object", "properties": { "path": { "description": "The file (default: the active one)", "type": "string" } } })),
            |s, inv| undo_redo(s, inv, true),
        ),
        (
            CommandSpec::new("edit.redo", "Redo", Access::Edit)
                .description("Redoes the last undone edit in a file (default: the active one).")
                .params(json!({ "type": "object", "properties": { "path": { "description": "The file (default: the active one)", "type": "string" } } })),
            |s, inv| undo_redo(s, inv, false),
        ),
        (
            CommandSpec::new("editor.cursor", "Cursor Position", Access::Read)
                .description("The active editor's file, cursor line and column (1-based) and selected text."),
            |s, _| {
                let doc = s.active_doc.and_then(|id| s.docs.get(id)).ok_or_else(|| err("No editor is active."))?;
                let sel = doc.editor.core.sels.primary();
                let p = doc.editor.core.doc.pos_of(sel.head);
                Ok(json!({
                    "path": rel(s, &doc.path), "line": p.line + 1, "column": p.col + 1,
                    "selection": doc.editor.core.doc.slice(sel.range())
                }))
            },
        ),
        (
            CommandSpec::new("file.save", "Save", Access::Edit)
                .description("Saves the active file, or the given one. If the file changed on disk since it was opened or last saved here (another program or window), it isn't saved: the error says so, and the window asks the person whether to overwrite or reload. `force: true` overwrites the change on disk.")
                .params(json!({ "type": "object", "properties": {
                    "path": { "description": "The file (default: the active one)", "type": "string" },
                    "force": { "description": "Save even if the file changed on disk since (its change is lost)", "type": "boolean" }
                } })),
            |s, inv| {
                let id = match inv.args.get("path") {
                    Some(_) => {
                        let p = resolve(s, inv, "path")?;
                        s.docs.by_path(&p).ok_or_else(|| err("That file isn't open."))?
                    }
                    None => s.active_doc.ok_or_else(|| err("No editor is active."))?,
                };
                let is_rust = s.docs.get(id).is_some_and(|d| d.path.extension().is_some_and(|e| e == "rs"));
                if s.settings.format_on_save && is_rust && s.lsp.format_then_save(id, &s.docs) {
                    return Ok(json!({ "saving": "after formatting" }));
                }
                let force = inv.args["force"].as_bool() == Some(true);
                let saved = if force { s.docs.save_over(id) } else { s.docs.save(id) };
                let path = saved.map_err(|e| conflict(s, id, e))?;
                s.lsp.did_save(id, &s.docs);
                    s.git.refresh(&s.ctx);
                s.status = format!("Saved {}", rel(s, &path));
                Ok(json!({ "saved": rel(s, &path) }))
            },
        ),
        (
            CommandSpec::new("file.save_all", "Save All", Access::Edit).description("Saves every file with unsaved changes."),
            |s, _| {
                let dirty: Vec<DocId> = s.docs.list.iter().filter(|d| d.is_dirty()).map(|d| d.id).collect();
                let mut saved = Vec::new();
                for id in dirty {
                    let p = s.docs.save(id).map_err(|e| conflict(s, id, e))?;
                    s.lsp.did_save(id, &s.docs);
                    s.git.refresh(&s.ctx);
                    saved.push(rel(s, &p));
                }
                s.status = format!("Saved {} file(s)", saved.len());
                Ok(json!({ "saved": saved }))
            },
        ),
        (
            CommandSpec::new("file.close", "Close Editor", Access::Edit)
                .description("Closes the active editor, or the given file's. Refuses if there are unsaved changes unless `discard` is true.")
                .params(json!({ "type": "object", "properties": { "path": { "description": "The file (default: the active one)", "type": "string" }, "discard": { "description": "Close even with unsaved changes, losing them", "type": "boolean" } } })),
            |s, inv| {
                let id = match inv.args.get("path") {
                    Some(_) => {
                        let p = resolve(s, inv, "path")?;
                        s.docs.by_path(&p).ok_or_else(|| err("That file isn't open."))?
                    }
                    None => s.active_doc.ok_or_else(|| err("No editor is active."))?,
                };
                close_doc(s, id, inv.bool_arg("discard")?.unwrap_or(false))
            },
        ),
        // ── build ──
        (build("build.check", "Check", "Runs `cargo check`: fast type checking without building."), |s, _| start_build(s, Kind::Check)),
        (build("build.build", "Build", "Runs `cargo build`."), |s, _| start_build(s, Kind::Build)),
        (
            build("build.run", "Run", "Runs `cargo run`: builds and starts the program. A GUI app's output appears in Output; a console program (no GUI toolkit among its dependencies, or `[package.metadata.peroxide] kind = \"console\"`) starts in the terminal panel, where it can be typed to. In a workspace, the app of the file being edited (`-p`).")
                .params(json!({ "type": "object", "properties": { "args": { "type": "array", "items": { "type": "string" }, "description": "Arguments for the program" } } })),
            |s, inv| {
                let args: Vec<String> = inv.args.get("args").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()).unwrap_or_default();
                start_run(s, &args)
            },
        ),
        (build("build.test", "Run Tests", "Runs `cargo test`; results also go to the Test Explorer (test.results)."), |s, _| crate::testing::run(s, crate::testing::Scope::All)),
        (build("build.clippy", "Clippy", "Runs `cargo clippy` for lints."), |s, _| start_build(s, Kind::Clippy)),
        (
            CommandSpec::new("build.snapshot", "Run and Screenshot", Access::Execute)
                .description("Desktop only. Runs the app (`cargo run`) and saves a PNG of its main window once it has settled (`delay_ms`, default 1500), then closes it: what the running app really looks like, data and all. Works with apps whose window is connected with perox-ui's generated `connect`. `out` (inside the project; default target/peroxide/screenshots/app.png); `args` are passed to the program. When build.status shows it finished, the PNG is there.")
                .params(json!({ "type": "object", "properties": {
                    "out": { "description": "Where to save the PNG (default: a temporary file, returned)", "type": "string" },
                    "delay_ms": { "description": "Milliseconds to let the window settle first (default 1500)", "type": "integer", "minimum": 0 },
                    "args": { "description": "Arguments for the app", "type": "array", "items": { "type": "string" } }
                } })),
            |s, inv| {
                if cfg!(target_os = "android") {
                    return Err(err("Run and Screenshot opens the app's window on this computer; on Android an app runs as an APK. Use build.run to install and start it, or designer.screenshot for a picture of a form."));
                }
                let out = match inv.args.get("out") {
                    Some(_) => resolve(s, inv, "out")?,
                    None => s
                        .project
                        .as_ref()
                        .map(|p| p.root.join("target/peroxide/screenshots/app.png"))
                        .ok_or_else(|| err("No project is open."))?,
                };
                let _ = std::fs::remove_file(&out);
                let mut env = vec![("PEROX_SNAPSHOT".to_owned(), out.to_string_lossy().into_owned())];
                if let Some(d) = inv.args.get("delay_ms").and_then(Value::as_u64) {
                    env.push(("PEROX_SNAPSHOT_DELAY".into(), d.to_string()));
                }
                let mut args = package_args(s);
                if let Some(a) = inv.args.get("args").and_then(Value::as_array) {
                    args.push("--".to_owned());
                    args.extend(a.iter().filter_map(|v| v.as_str().map(str::to_owned)));
                }
                let mut r = start_build_env(s, Kind::Run, &args, &env)?;
                r["out"] = json!(rel(s, &out));
                Ok(r)
            },
        ),
        (
            CommandSpec::new("project.details", "App Properties…", Access::Read)
                .description("The app's properties, used by every platform's package: name, version, description, publisher, copyright, category, identifier and icon; macOS { bundle_id, minimum_system_version }; Android { package, version_code, permissions }. From Cargo.toml ([package], [package.metadata.peroxide]). From the menu, opens the App Properties page to edit them.")
                .params(json!({ "type": "object", "properties": {
                    "path": { "type": "string", "description": "The app's folder, in a workspace (default: the project, else the package of the file being edited)" },
                    "open": { "type": "boolean", "description": "Also show the App Properties page (what the menu does)" }
                } })),
            |s, inv| {
                let dir = details_dir(s, inv)?;
                let d = crate::app_details::Details::read(&dir).map_err(err)?;
                let open = inv.args.get("open").and_then(Value::as_bool);
                if open.unwrap_or(!matches!(inv.origin, Origin::Agent { .. })) {
                    if s.properties.as_ref().is_none_or(|p| p.dir != dir) {
                        s.properties = Some(crate::app_properties::Page::open(&dir).map_err(err)?);
                    }
                    s.layout_requests
                        .push(LayoutRequest::ShowPane(crate::layout::Pane::AppProperties));
                }
                Ok(d.to_json())
            },
        ),
        (
            CommandSpec::new("project.set_details", "Set App Properties", Access::Edit)
                .description("Changes the app's properties in Cargo.toml, keeping the rest of the file (comments too). Takes any of project.details' fields: display_name, version (three numbers), description, identifier, publisher, copyright, category, icon (a path in the project), macos { bundle_id, minimum_system_version }, android { package, version_code, permissions }. Checked first; nothing is written if any is wrong. The icon also becomes the main form's window icon.")
                .params(json!({ "type": "object", "properties": {
                    "path": { "type": "string", "description": "The app's folder (default: as project.details)" },
                    "display_name": { "type": "string" },
                    "version": { "type": "string" },
                    "description": { "type": "string" },
                    "identifier": { "type": "string" },
                    "publisher": { "type": "string" },
                    "icon": { "type": "string" },
                    "copyright": { "type": "string" },
                    "category": { "type": "string", "enum": ["", "business", "developer-tools", "education", "entertainment", "finance", "games", "graphics-design", "health-fitness", "lifestyle", "music", "news", "photography", "productivity", "reference", "social-networking", "utilities", "video", "weather"] },
                    "macos": { "type": "object", "properties": {
                        "bundle_id": { "type": "string" },
                        "minimum_system_version": { "type": "string" }
                    } },
                    "android": { "type": "object", "properties": {
                        "package": { "type": "string" },
                        "version_code": { "type": "integer", "minimum": 1 },
                        "permissions": { "type": "array", "items": { "type": "string" } }
                    } }
                } })),
            |s, inv| {
                let dir = details_dir(s, inv)?;
                let mut d = crate::app_details::Details::read(&dir).map_err(err)?;
                d.apply_json(&inv.args).map_err(err)?;
                d.write(&dir).map_err(err)?;
                let form = crate::app_properties::sync_window_icon(&dir, &d.icon).map_err(err)?;
                s.status = format!("Saved {}'s properties", d.display_name);
                let message = match &form {
                    Some(f) => format!("Saved. The window icon is set in {}.", rel(s, f)),
                    None => "Saved.".into(),
                };
                if let Some(p) = s.properties.as_mut().filter(|p| p.dir == dir) {
                    p.reload();
                    p.message = message;
                }
                let mut out = crate::app_details::Details::read(&dir).map_err(err)?.to_json();
                if let Some(f) = form {
                    out["window_icon_set_in"] = json!(f.display().to_string());
                }
                Ok(out)
            },
        ),
        (
            CommandSpec::new("project.choose_icon", "Choose the App's Icon…", Access::Edit)
                .ui_only()
                .description("Opens a picker for the app's icon (App Properties' Choose…)."),
            |s, _| {
                if s.properties.is_none() {
                    return Err(err("Open App Properties first (project.details)."));
                }
                s.icon_pick_requested = true;
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("project.generate_icon", "Make the App's Icon from Its Name", Access::Edit)
                .description("Writes ui/images/app-icon.svg: the app name's first letter on a colour from the name. Refuses to replace an icon that wasn't made this way. Then set it with project.set_details { icon }.")
                .params(json!({ "type": "object", "properties": {
                    "path": { "type": "string", "description": "The app's folder (default: as project.details)" }
                } })),
            |s, inv| {
                let dir = details_dir(s, inv)?;
                let d = crate::app_details::Details::read(&dir).map_err(err)?;
                let icon = crate::app_properties::generate_icon(&dir, &d.display_name).map_err(err)?;
                Ok(json!({ "icon": icon }))
            },
        ),
        (
            CommandSpec::new("build.export", "Export Package…", Access::Execute)
                .description("Saves a copy of a package Package App made (by default the last one; an APK on Android) where you choose: on Android, Android's own picker (Downloads, a cloud drive, a USB stick); elsewhere, the Save dialog. With `to`, copies it there directly.")
                .params(json!({ "type": "object", "properties": {
                    "file": { "type": "string", "description": "The package (default: the first file the last Package App made)" },
                    "to": { "type": "string", "description": "Where to copy it (a file path; an agent's must be in the project). Without it, asks the person where; agents must give it" }
                } })),
            |s, inv| {
                let file = match inv.args.get("file") {
                    Some(_) => resolve(s, inv, "file")?,
                    None => match &s.build.packaged {
                        Some(Ok(files)) if !files.is_empty() => files[0].clone(),
                        _ => return Err(err("Nothing packaged yet: run Package App first.")),
                    },
                };
                if !file.is_file() {
                    return Err(err(format!("{} isn't there.", file.display())));
                }
                if inv.args.get("to").is_some() {
                    // Checked like any path: an agent's stays inside the project.
                    let to = resolve(s, inv, "to")?;
                    std::fs::copy(&file, &to)
                        .map_err(|e| err(format!("Couldn't copy to {}: {e}", to.display())))?;
                    s.status = format!("Exported to {}", to.display());
                    return Ok(json!({ "exported": to }));
                }
                if matches!(inv.origin, Origin::Agent { .. }) {
                    // The picker is for people; on a desktop it would hold up the IDE
                    // until someone answered it.
                    return Err(err(
                        "Give `to`: a path in the project to copy the package to. Where else to save it is the person's choice, from Build › Export Package….",
                    ));
                }
                #[cfg(target_os = "android")]
                {
                    crate::android::export_file(&file).map_err(err)?;
                    Ok(json!({ "asking": file, "hint": "Android's picker is open: choose where to save it." }))
                }
                #[cfg(not(target_os = "android"))]
                {
                    s.export_requested = Some(file.clone());
                    Ok(json!({ "asking": file }))
                }
            },
        ),
        (
            CommandSpec::new("build.package_android", "Package for Android (APK)", Access::Execute)
                .description("Makes an Android APK of the app (64-bit ARM phones and tablets, Android 11 and later) on a Mac (not yet on Windows or Linux): builds the app's library for aarch64-linux-android with the Android NDK (the newest installed, 30 or later; from ANDROID_NDK_HOME or the SDK's ndk folder), strips it, and packages it signed with this computer's app key, into target/peroxide/package. `build.package` with `formats: [\"apk\"]` does the same.")
                .params(json!({ "type": "object", "properties": {
                    "path": { "type": "string", "description": "The app's folder, in a workspace (default: the project, else the package of the file being edited)" }
                } })),
            |s, inv| {
                let app = match inv.args.get("path") {
                    Some(_) => Some(resolve(s, inv, "path")?),
                    None => None,
                };
                start_package(s, app, vec![perox_package::Format::Apk])
            },
        ),
        (
            CommandSpec::new("build.package", "Package App…", Access::Execute)
                .description("Makes installable packages of the app: a release build (`cargo build --release`), then, by default, what this OS makes: a .app and .dmg on macOS, a .deb (and an AppImage if appimagetool is installed) on Linux, an .msi (if WiX is installed) and a .zip on Windows; `apk` (also on a Mac, with the Android NDK) an Android APK. A console program gets a .zip of the program (and a .deb on Linux, an .msi that puts it on PATH on Windows). Into target/peroxide/package. Name, identifier, publisher and icon come from [package.metadata.peroxide] in Cargo.toml. Signs and notarizes on macOS when PEROX_MACOS_SIGN_IDENTITY / PEROX_MACOS_NOTARY_PROFILE are set.")
                .params(json!({ "type": "object", "properties": {
                    "formats": { "description": "Which packages to make (`app`, `dmg`, `deb`, `appimage`, `msi`, `zip`, `apk`); default: every one this system can make", "type": "array", "items": { "type": "string", "enum": ["app", "dmg", "deb", "appimage", "msi", "zip", "apk"] } },
                    "path": { "type": "string", "description": "The app's folder, in a workspace (default: the project, else the package of the file being edited)" }
                } })),
            |s, inv| {
                let formats = match inv.args.get("formats").and_then(Value::as_array) {
                    Some(a) => a
                        .iter()
                        .map(|f| {
                            f.as_str()
                                .and_then(perox_package::Format::parse)
                                .ok_or_else(|| err(format!("Unknown package format {f}")))
                        })
                        .collect::<Result<Vec<_>, _>>()?,
                    None => Vec::new(),
                };
                let app = match inv.args.get("path") {
                    Some(_) => Some(resolve(s, inv, "path")?),
                    None => None,
                };
                start_package(s, app, formats)
            },
        ),
        (
            build("build.clippy_fix", "Apply Clippy Fixes", "Saves all files and runs `cargo clippy --fix`, which applies the lints' machine-applicable suggestions to the files, in a git repository or not. Review the result with git.diff (or Undo in each file)."),
            |s, _| {
                let args: Vec<String> = ["--fix", "--allow-dirty", "--allow-staged", "--allow-no-vcs"].map(String::from).to_vec();
                start_build_with(s, Kind::Clippy, &args)
            },
        ),
        (
            build("build.fmt", "Format Project", "Saves all files and runs `cargo fmt --all` (rustfmt on every file); open files reload with the result."),
            |s, _| start_build_with(s, Kind::Fmt, &["--all".into()]),
        ),
        (
            build("build.fmt_check", "Check Formatting", "Runs `cargo fmt --all -- --check`: lists the files rustfmt would change, with the diff, and changes nothing."),
            |s, _| start_build_with(s, Kind::Fmt, &["--all".into(), "--".into(), "--check".into()]),
        ),
        (
            CommandSpec::new("editor.toggle_clippy_on_save", "Clippy on Save", Access::Edit)
                .description("Switches what rust-analyzer runs on save between clippy (lints, with quick fixes) and plain cargo check (faster). Restarts rust-analyzer."),
            |s, _| {
                s.settings.plain_check_on_save = !s.settings.plain_check_on_save;
                s.settings.save();
                s.lsp.check_command = if s.settings.plain_check_on_save { "check" } else { "clippy" };
                if let Some(root) = s.project.as_ref().map(|p| p.root.clone()) {
                    s.lsp.start(&root);
                }
                s.status = format!("On save: cargo {}", s.lsp.check_command);
                Ok(json!({ "on_save": s.lsp.check_command }))
            },
        ),
        (
            CommandSpec::new("editor.toggle_full_analysis", "Full Code Analysis", Access::Edit)
                .description("Switches rust-analyzer between light analysis (the default: the libraries your code can name, a fraction of the memory) and analysing every library, platform layers included. Restarts rust-analyzer."),
            |s, _| {
                s.settings.full_analysis = !s.settings.full_analysis;
                s.settings.save();
                s.lsp.full_analysis = s.settings.full_analysis;
                if let Some(root) = s.project.as_ref().map(|p| p.root.clone()) {
                    s.lsp.start(&root);
                }
                let mode = if s.settings.full_analysis { "full" } else { "light" };
                s.status = format!("Code analysis: {mode}");
                Ok(json!({ "analysis": mode }))
            },
        ),
        (build("build.stop", "Stop", "Stops the running cargo command and the program it started, or the console program Run started in the terminal (with Ctrl+C)."), |s, _| {
            match stop_run(s) {
                Some(what) => Ok(json!({ "stopped": true, "what": what })),
                None => Ok(json!({ "stopped": false, "note": "nothing was running" })),
            }
        }),
        (
            CommandSpec::new("build.status", "Build Status", Access::Read)
                .description("Whether a cargo command is running, and how the last one ended."),
            |s, _| {
                Ok(json!({
                    "running": s.build.running().map(Kind::verb),
                    "last": s.build.last.map(|(k, ok)| json!({ "command": k.verb(), "success": ok, "stopped": s.build.stopped })),
                    "packaging": s.build.packaging.is_some() || s.build.package_after.is_some() || s.build.android_package.is_some(),
                    "packaged": s.build.packaged.as_ref().map(|r| match r {
                        Ok(files) => json!({ "files": files.iter().map(|f| rel(s, f)).collect::<Vec<_>>() }),
                        Err(e) => json!({ "error": e }),
                    }),
                    "errors": s.build.diagnostics.iter().filter(|d| d.level == perox_build::Level::Error).count(),
                    "warnings": s.build.diagnostics.iter().filter(|d| d.level == perox_build::Level::Warning).count()
                }))
            },
        ),
        (
            CommandSpec::new("build.tidy_cache", "Tidy Build Cache", Access::Edit)
                .description("Removes old builds from the apps' shared build folder (each package's few newest stay), and on Android keeps PeroxIDE with its caches within 8 GB. Runs by itself after every build; returns what it removed and what's taken now.")
                .params(json!({ "type": "object", "properties": {} })),
            |_, _| {
                let t = crate::build_cache::tidy();
                let (used, limit) = crate::build_cache::usage();
                Ok(json!({ "removed": t.folders, "freed_mb": t.bytes >> 20, "used_mb": used >> 20, "limit_mb": limit.map(|l| l >> 20) }))
            },
        ),
        (
            CommandSpec::new("build.output", "Build Output", Access::Read)
                .description("The last lines of the Output panel: cargo's messages and the program's output.")
                .params(json!({ "type": "object", "properties": { "lines": { "description": "How many of the last lines to return", "type": "integer", "default": 100 } } })),
            |s, inv| {
                let n = opt_usize(inv, "lines").unwrap_or(100);
                let out = &s.build.output;
                Ok(json!(out[out.len().saturating_sub(n)..].join("\n")))
            },
        ),
        (
            CommandSpec::new("problems.list", "List Problems", Access::Read)
                .description("Errors and warnings: from rust-analyzer (live, as you type) and from the last cargo command."),
            |s, _| {
                let mut out = Vec::new();
                for p in s.lsp.diagnostics.values().flatten() {
                    out.push(json!({
                        "path": rel(s, &p.path), "line": p.line + 1, "column": p.col + 1,
                        "severity": format!("{:?}", p.severity).to_lowercase(), "message": p.message, "source": p.source
                    }));
                }
                for d in s.build.diagnostics.iter().filter(|d| !s.lsp.already_reports(d)) {
                    out.push(json!({
                        "path": d.file.as_ref().map(|f| rel(s, f)), "line": d.line, "column": d.column,
                        "severity": format!("{:?}", d.level).to_lowercase(), "message": d.message, "source": "cargo"
                    }));
                }
                Ok(json!(out))
            },
        ),
        (
            CommandSpec::new("lsp.status", "rust-analyzer Status", Access::Read)
                .description("What rust-analyzer is doing, and recent completion response times in milliseconds."),
            |s, _| {
                let ms = &s.lsp.completion_ms;
                let mut sorted = ms.clone();
                sorted.sort_by(f32::total_cmp);
                let pct = |p: f32| sorted.get(((sorted.len() as f32 - 1.0) * p).round() as usize).copied();
                Ok(json!({
                    "status": s.lsp.status, "busy": s.lsp.busy,
                    "completion_ms": { "count": ms.len(), "median": pct(0.5), "p90": pct(0.9), "max": sorted.last() }
                }))
            },
        ),
        (
            CommandSpec::new("terminal.show", "Terminal", Access::Read).ui_only(),
            |s, _| {
                terminal(s)?;
                s.layout_requests.push(LayoutRequest::ShowTerminal);
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("terminal.run", "Run in Terminal", Access::Execute)
                .description("Types a command line into the integrated terminal (a shell in the project folder) and presses Enter. Read the result with terminal.read after a moment.")
                .params(json!({ "type": "object", "required": ["command"], "properties": { "command": { "description": "The shell command line to run in the terminal panel", "type": "string" } } })),
            |s, inv| {
                let command = inv.str_arg("command")?.replace('\n', " ");
                type_in_terminal(s, &command)?;
                Ok(json!({ "sent": command }))
            },
        ),
        (
            CommandSpec::new("view.show", "Show Panel", Access::Read)
                .description("Brings a panel to the front: problems, output, activity, terminal, tests, debug, source_control.")
                .params(json!({ "type": "object", "required": ["panel"], "properties": { "panel": { "description": "The panel: `problems`, `output`, `activity`, `terminal`, `tests`, `debug`, `source_control`…", "type": "string", "enum": ["problems", "output", "activity", "terminal", "tests", "debug", "source_control"] } } })),
            |s, inv| {
                use crate::layout::Pane;
                let pane = match inv.str_arg("panel")? {
                    "problems" => Pane::Problems,
                    "output" => Pane::Output,
                    "activity" => Pane::Activity,
                    "terminal" => {
                        terminal(s)?;
                        Pane::Terminal
                    }
                    "tests" => Pane::Tests,
                    "debug" => Pane::Debug,
                    "source_control" => Pane::SourceControl,
                    p => return Err(err(format!("No panel `{p}`."))),
                };
                s.layout_requests.push(LayoutRequest::ShowPane(pane));
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("view.locate", "Locate on Screen", Access::Read)
                .description("Where something is in the IDE's window: `x`, `y`, `w`, `h` as fractions of the window (from its top left), and the same in points. `what` is a key such as `toolbar.build.run`, `menu.File`, `panel.terminal`, `panel.editor`, `sidebar.panel` (a sidebar's collapse or open button) or `explorer.src/main.rs`; or give `line` (and `column`, `end_column`) for text in the active editor. With neither, lists the keys drawn now.")
                .params(json!({ "type": "object", "properties": {
                    "what": { "type": "string", "description": "What to find: a key from the list this command gives with no arguments" },
                    "line": { "type": "integer", "minimum": 1, "description": "A line in the active editor, from 1" },
                    "column": { "type": "integer", "minimum": 1, "description": "Its first column, from 1 (default: 1)" },
                    "end_column": { "type": "integer", "minimum": 1, "description": "The column after the last (default: the end of the line)" }
                } })),
            |s, inv| {
                // Fractions of the whole window (safe areas included, as screenshots are).
                let screen = s.ctx.viewport_rect();
                let rect = if let Some(what) = inv.args["what"].as_str() {
                    crate::locate::get(&s.ctx, what)
                        .ok_or_else(|| err(format!("`{what}` isn't on screen. On screen now: {}", crate::locate::keys(&s.ctx).join(", "))))?
                } else if let Some(line) = opt_usize(inv, "line") {
                    let (id, _, _) = active(s)?;
                    let doc = s.docs.get(id).expect("active");
                    let line0 = line.saturating_sub(1);
                    let col0 = opt_usize(inv, "column").unwrap_or(1).saturating_sub(1);
                    let len = doc.editor.core.doc.line_text(line0).trim_end_matches(['\n', '\r']).chars().count();
                    let end0 = opt_usize(inv, "end_column").map_or(len, |c| c.saturating_sub(1));
                    doc.editor
                        .rect_of(line0, col0, end0)
                        .ok_or_else(|| err(format!("Line {line} isn't on screen in the editor.")))?
                } else {
                    return Ok(json!({ "keys": crate::locate::keys(&s.ctx) }));
                };
                let f = |v: f32, by: f32| ((v / by) * 10000.0).round() / 10000.0;
                Ok(json!({
                    "x": f(rect.min.x - screen.min.x, screen.width()),
                    "y": f(rect.min.y - screen.min.y, screen.height()),
                    "w": f(rect.width(), screen.width()),
                    "h": f(rect.height(), screen.height()),
                    "points": { "x": rect.min.x, "y": rect.min.y, "w": rect.width(), "h": rect.height() },
                    "window": { "w": screen.width(), "h": screen.height() },
                }))
            },
        ),
        (
            CommandSpec::new("view.zoom", "Zoom", Access::Read)
                .description("Scales the whole IDE: 1 is normal, 1.25 a quarter larger (for videos, presentations, or easier reading). Between 0.5 and 3. Kept in the settings (Settings > Appearance > Size); null goes back to 100 %.")
                .params(json!({ "type": "object", "required": ["factor"], "properties": { "factor": { "description": "The zoom: 1.0 is normal, 1.25 a quarter larger; null for 100 %", "type": ["number", "null"] } } })),
            |s, inv| {
                let f = match &inv.args["factor"] {
                    Value::Null => None,
                    v => Some(v.as_f64().ok_or_else(|| err("`factor` is a number, or null for 100 %"))?.clamp(0.5, 3.0) as f32),
                };
                s.settings.zoom = f;
                s.settings.save();
                // The next frame applies it.
                s.ctx.request_repaint();
                Ok(json!({ "zoom": f }))
            },
        ),
        (
            CommandSpec::new("record.start", "Start Recording", Access::Execute)
                .description("Records the IDE for tutorials: every frame it draws, as PNGs in `dir` (absolute; made if needed), `fps` a second (default 30), with frames.txt giving each frame's time in seconds. `width`/`height` (points) resize the window first. Works with the screen locked. Stop with record.stop.")
                .params(json!({ "type": "object", "required": ["dir"], "properties": {
                    "dir": { "description": "The folder to write the frames to", "type": "string" }, "fps": { "description": "Frames per second (default 30)", "type": "number" },
                    "width": { "description": "Width of the recording, in pixels", "type": "number" }, "height": { "description": "Height of the recording, in pixels", "type": "number" }
                } })),
            |s, inv| {
                let dir = PathBuf::from(inv.str_arg("dir")?);
                if !dir.is_absolute() {
                    return Err(err("Give an absolute folder for the frames."));
                }
                if let (Some(w), Some(h)) = (inv.args["width"].as_f64(), inv.args["height"].as_f64()) {
                    // In the window's own points: unscaled by the zoom.
                    let z = s.ctx.zoom_factor();
                    s.ctx.send_viewport_cmd(eframe::egui::ViewportCommand::InnerSize(eframe::egui::vec2(w as f32 / z, h as f32 / z)));
                }
                let fps = inv.args["fps"].as_f64().unwrap_or(30.0);
                s.recorder.start(dir.clone(), fps).map_err(err)?;
                s.ctx.request_repaint();
                Ok(json!({ "recording": dir, "fps": fps }))
            },
        ),
        (
            CommandSpec::new("record.stop", "Stop Recording", Access::Execute)
                .description("Stops recording; returns how many frames and seconds. The last frames finish writing a moment after."),
            |s, _| {
                let (frames, secs, dir) = s.recorder.stop().ok_or_else(|| err("Not recording."))?;
                Ok(json!({ "frames": frames, "seconds": secs, "dir": dir }))
            },
        ),
        (
            CommandSpec::new("record.status", "Recording Status", Access::Read)
                .description("Whether it's recording, the seconds since it started (to line narration up with what's shown), and frames written."),
            |s, _| Ok(json!({ "recording": s.recorder.is_recording(), "elapsed": s.recorder.elapsed(), "written": s.recorder.written() })),
        ),
        (
            CommandSpec::new("demo.keys", "Show Keys", Access::Read)
                .description("Shows a shortcut on screen, bottom right (\"⌘R\"), for `seconds` (default 1.5): what a viewer would press.")
                .params(json!({ "type": "object", "required": ["keys"], "properties": { "keys": { "description": "The keys to show, as written (`⌘R`)", "type": "string" }, "seconds": { "description": "How long to show them, in seconds", "type": "number" } } })),
            |s, inv| {
                s.recorder.show_keys(inv.str_arg("keys")?, inv.args["seconds"].as_f64().unwrap_or(1.5));
                s.ctx.request_repaint();
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("demo.caption", "Show Caption", Access::Read)
                .description("Shows a caption along the bottom for `seconds` (default 4); empty text hides it.")
                .params(json!({ "type": "object", "required": ["text"], "properties": { "text": { "description": "The caption", "type": "string" }, "seconds": { "description": "How long to show it, in seconds", "type": "number" } } })),
            |s, inv| {
                s.recorder.show_caption(inv.str_arg("text")?, inv.args["seconds"].as_f64().unwrap_or(4.0));
                s.ctx.request_repaint();
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("demo.new_app", "Show New App", Access::Read)
                .description("Shows File › New App's picker with `template` (an id from project.templates) picked, as a person would see it; `close: true` closes it. Making the app is project.new.")
                .params(json!({ "type": "object", "properties": { "template": { "description": "The template to highlight", "type": "string" }, "close": { "description": "Close the picker", "type": "boolean" } } })),
            |s, inv| {
                s.show_new_app = Some(if inv.args["close"].as_bool() == Some(true) {
                    usize::MAX
                } else {
                    let id = inv.args["template"].as_str().unwrap_or("starter");
                    crate::templates::TEMPLATES.iter().position(|t| t.id == id).ok_or_else(|| err(format!("No template `{id}`.")))?
                });
                s.ctx.request_repaint();
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("setup.show", "Set Up…", Access::Read).ui_only(),
            |s, _| {
                s.setup.open = true;
                if s.setup.checks.is_none() {
                    let ctx = s.ctx.clone();
                    s.setup.refresh(&ctx);
                }
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("setup.status", "Set Up Status", Access::Read)
                .description("What building apps needs on this computer (Rust, rust-analyzer, the C compiler and linker, on Linux the window and font libraries, the debugger, the crates installed with PeroxIDE), whether each is there, and how a missing one would be installed. Checks again first.")
                .params(json!({ "type": "object", "properties": {} })),
            |s, _| {
                s.setup.checks = Some(perox_build::setup::checks());
                Ok(s.setup.status_json())
            },
        ),
        (
            CommandSpec::new("setup.install", "Install What's Missing", Access::Execute)
                .description("Installs what setup.status says is missing: copies the crates installed with PeroxIDE into cargo's cache, starts Apple's command line tools installer, or types the install command (winget, apt, dnf…) into the terminal panel, where it may ask for a password. Call setup.status again when it's done.")
                .params(json!({ "type": "object", "properties": {} })),
            |s, _| {
                s.setup.checks = Some(perox_build::setup::checks());
                let did = crate::setup_ui::install(s).map_err(err)?;
                Ok(json!({ "did": did }))
            },
        ),
        (
            CommandSpec::new("terminal.read", "Read Terminal", Access::Read)
                .description("The text currently visible in the integrated terminal."),
            |s, _| {
                let t = s.terminal.as_ref().ok_or_else(|| err("The terminal isn't open."))?;
                Ok(json!(t.screen_text()))
            },
        ),
        (
            CommandSpec::new("view.source_control", "Source Control", Access::Read).ui_only(),
            |s, _| {
                s.git.refresh(&s.ctx);
                s.layout_requests.push(LayoutRequest::ShowSourceControl);
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("lsp.log", "rust-analyzer Log", Access::Read)
                .description("The last lines rust-analyzer wrote to its log, and failed requests.")
                .params(json!({ "type": "object", "properties": { "lines": { "description": "How many of the last lines to return", "type": "integer", "default": 50 } } })),
            |s, inv| {
                let n = opt_usize(inv, "lines").unwrap_or(50);
                let log = &s.lsp.log;
                Ok(json!(log[log.len().saturating_sub(n)..].join("\n")))
            },
        ),
        (
            CommandSpec::new("lsp.restart", "Restart rust-analyzer", Access::Execute).description("Restarts the language server."),
            |s, _| {
                let root = s.project.as_ref().map(|p| p.root.clone()).ok_or_else(|| err("No project is open."))?;
                s.lsp.start(&root);
                Ok(Value::Null)
            },
        ),
    ];
    // Not offered where it hasn't been tried (APK_FROM_DESKTOP).
    let commands = commands
        .into_iter()
        .filter(|(spec, _)| spec.id != "build.package_android" || apk_from_desktop);
    for (spec, h) in commands {
        bus.register(spec, h)
            .expect("ide command ids are valid and unique");
    }
}

/// The active document and its primary cursor (or selection).
fn active(s: &AppState) -> Result<(DocId, std::ops::Range<usize>, usize), CommandError> {
    let id = s.active_doc.ok_or_else(|| err("No editor is active."))?;
    let doc = s.docs.get(id).ok_or_else(|| err("No editor is active."))?;
    let sel = doc.editor.core.sels.primary();
    Ok((id, sel.range(), sel.head))
}

fn lsp_request(s: &mut AppState, id: DocId, req: Request) -> Result<(), CommandError> {
    if !s.lsp.status.contains("ready") && !s.lsp.status.contains("rust-analyzer") {
        return Err(err("rust-analyzer isn't running for this project."));
    }
    s.lsp.request(id, &s.docs, &req);
    Ok(())
}

/// Applies a WorkspaceEdit: opens each file it touches and edits it (undoable, unsaved).
/// Returns how many files changed.
pub fn apply_workspace_edit(s: &mut AppState, edit: &Value) -> usize {
    let mut per_file: Vec<(PathBuf, Value)> = Vec::new();
    if let Some(changes) = edit["changes"].as_object() {
        for (uri, edits) in changes {
            if let Some(p) = perox_lsp::uri::to_path(uri) {
                per_file.push((p, edits.clone()));
            }
        }
    }
    for dc in edit["documentChanges"].as_array().into_iter().flatten() {
        if let Some(p) = dc["textDocument"]["uri"]
            .as_str()
            .and_then(perox_lsp::uri::to_path)
        {
            per_file.push((p, dc["edits"].clone()));
        }
    }
    let mut n = 0;
    for (path, edits) in per_file {
        let Ok((id, new)) = s.docs.open(&path) else {
            continue;
        };
        if new {
            s.lsp.did_open(id, &s.docs);
            s.layout_requests.push(LayoutRequest::ShowDoc(id));
        }
        let Some(doc) = s.docs.get_mut(id) else {
            continue;
        };
        let changes: Vec<Change> = edits
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| {
                let at = |p: &Value| {
                    doc.editor.core.doc.char_of(Pos {
                        line: p["line"].as_u64().unwrap_or(0) as usize,
                        col: p["character"].as_u64().unwrap_or(0) as usize,
                    })
                };
                let (a, b) = (at(&e["range"]["start"]), at(&e["range"]["end"]));
                Change::replace(a..b.max(a), e["newText"].as_str().unwrap_or_default())
            })
            .collect();
        doc.editor.apply_extra_edits(changes);
        let lsp_edits = doc.editor.take_lsp_edits();
        s.lsp.did_change(id, &s.docs, &lsp_edits);
        n += 1;
    }
    n
}

/// Break Layout / Lay Out from an agent, using where the designer last drew things.
fn relayout_command(
    s: &mut AppState,
    inv: &Invocation,
    dir: Option<perox_designer::free::Direction>,
) -> Result<Value, CommandError> {
    let (id, text) = form_text(s, inv)?;
    let parsed = perox_slint::parse(&text);
    let comp = component_name(&parsed, inv)?;
    let path = widget_path(&parsed, &comp, inv.str_arg("widget")?)?;
    let doc = s
        .docs
        .get_mut(id)
        .ok_or_else(|| err("The form isn't open."))?;
    let designer = doc
        .designer
        .as_ref()
        .filter(|d| doc.design_view && d.component_name() == comp)
        .ok_or_else(|| err("Show the component in the designer first (designer.select)."))?;
    let drawn = perox_designer::free::Drawn {
        rects: &designer.layout.elements,
    };
    if drawn.rects.len() < 2 {
        return Err(err("The designer hasn't drawn this form yet; try again."));
    }
    if drawn.rect(&path).is_none() {
        // Break Layout and Lay Out keep things where they are on screen, so they need it
        // drawn: a part behind an `if` (a page that isn't showing) has no place yet.
        return Err(err(
            "That element isn't on the canvas (it may be behind an `if` that's false, like a page that isn't showing). Show it, select it (designer.select), then try again.",
        ));
    }
    let result = match dir {
        None => perox_designer::free::break_layout(&text, &comp, drawn, &path),
        Some(d) => perox_designer::free::lay_out(&text, &comp, drawn, &path, d),
    }
    .map_err(|e| err(e.to_string()))?;
    let edits = perox_slint::edit::diff(&text, &result);
    apply_form_edits(s, id, edits)?;
    Ok(json!({ "ok": true }))
}

/// Opens a `.slint` file (keeping the current view) and returns it with its text.
/// `to` relative to the folder `from`, with `/` and `..`.
fn pathdiff_rel(to: &std::path::Path, from: &std::path::Path) -> String {
    let to: Vec<_> = to.components().collect();
    let from: Vec<_> = from.components().collect();
    let common = to.iter().zip(&from).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> =
        std::iter::repeat_n("..".to_owned(), from.len() - common).collect();
    parts.extend(
        to[common..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    parts.join("/")
}

/// The design database of the form at `path` (data.database).
fn design_db(s: &mut AppState, inv: &Invocation) -> Result<perox_ui::data::Database, CommandError> {
    let path = resolve(s, inv, "path")?;
    let dir = path
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    let db = perox_slint::project::settings_for(&dir)
        .database
        .ok_or_else(|| err("No design database: data.database first."))?;
    let root = perox_designer::data::crate_root(&dir)
        .ok_or_else(|| err("No Cargo.toml above the form."))?;
    perox_ui::data::Database::open(&format!("sqlite:{}", root.join(db).display()))
        .map_err(|e| err(e.to_string()))
}

fn form_text(s: &mut AppState, inv: &Invocation) -> Result<(DocId, String), CommandError> {
    let path = resolve(s, inv, "path")?;
    if !crate::docs::is_form(&path) {
        return Err(err("Not a .slint file."));
    }
    let id = open_file(s, &path, None, None)?;
    let text = s
        .docs
        .get(id)
        .map(|d| d.editor.core.text())
        .unwrap_or_default();
    Ok((id, text))
}

/// The `component` argument, else the file's main component.
fn component_name(doc: &perox_slint::Document, inv: &Invocation) -> Result<String, CommandError> {
    match inv.args["component"].as_str() {
        Some(c) if doc.component(c).is_some() => Ok(c.to_owned()),
        Some(c) => Err(err(format!("No component `{c}` in this file."))),
        None => doc
            .main_component()
            .map(|i| doc.components[i].name.clone())
            .ok_or_else(|| err("This file has no component.")),
    }
}

fn s_slice(text: &str, r: &std::ops::Range<usize>) -> String {
    text.get(r.clone()).unwrap_or_default().to_owned()
}

fn apply_form_edits(
    s: &mut AppState,
    id: DocId,
    edits: Vec<perox_slint::edit::TextEdit>,
) -> Result<(), CommandError> {
    let Some(doc) = s.docs.get_mut(id) else {
        return Ok(());
    };
    // Refuse a change that breaks the form: one that brings a compile error it didn't
    // have (a property the element doesn't have, a value of the wrong type…). Errors it
    // already had don't count, so a half-made form can still be worked on.
    let before = doc.editor.core.text();
    let after = perox_slint::edit::apply(&before, &edits);
    let style = perox_designer::preview::native_style();
    let new_errors = perox_designer::preview::compile_errors(&after, &doc.path, style);
    if !new_errors.is_empty() {
        let old: std::collections::HashSet<String> =
            perox_designer::preview::compile_errors(&before, &doc.path, style)
                .into_iter()
                .map(|(_, m)| m)
                .collect();
        let added: Vec<String> = new_errors
            .into_iter()
            .filter(|(_, m)| !old.contains(m))
            .map(|(line, m)| format!("line {line}: {m}"))
            .collect();
        if !added.is_empty() {
            return Err(err(format!(
                "Not changed: it would break the form. {}",
                added.join("; ")
            )));
        }
    }
    let edits: Vec<_> = edits.into_iter().map(|e| (e.range, e.text)).collect();
    doc.editor.apply_byte_edits(&edits);
    Ok(())
}

/// `#0.1` for a path; `#` is the root.
pub(crate) fn path_key(path: &[usize]) -> String {
    let parts: Vec<String> = path.iter().map(usize::to_string).collect();
    format!("#{}", parts.join("."))
}

/// An element id or `#0.1` path.
fn widget_path(
    doc: &perox_slint::Document,
    comp: &str,
    w: &str,
) -> Result<Vec<usize>, CommandError> {
    let c = doc
        .component(comp)
        .ok_or_else(|| err(format!("No component `{comp}`.")))?;
    let path = if let Some(rest) = w.strip_prefix('#') {
        rest.split('.')
            .filter(|p| !p.is_empty())
            .map(|p| {
                p.parse::<usize>()
                    .map_err(|_| err(format!("`{w}` isn't a path like #0.1")))
            })
            .collect::<Result<Vec<_>, _>>()?
    } else {
        c.find(w)
            .ok_or_else(|| err(format!("No element named `{w}`.")))?
    };
    c.at(&path)
        .ok_or_else(|| err(format!("Nothing at `{w}`.")))?;
    Ok(path)
}

fn form_json(el: &perox_slint::Element, path: &mut Vec<usize>) -> Value {
    let props: serde_json::Map<String, Value> = el
        .props
        .iter()
        .map(|p| (p.name.clone(), Value::String(p.value.to_source())))
        .collect();
    let handlers: serde_json::Map<String, Value> = el
        .handlers
        .iter()
        .map(|h| (h.event.clone(), Value::String(h.body.clone())))
        .collect();
    let mut children = Vec::new();
    for (i, c) in el.children.iter().enumerate() {
        path.push(i);
        children.push(form_json(c, path));
        path.pop();
    }
    json!({
        "path": path_key(path),
        "kind": el.kind,
        "id": el.id,
        "props": props,
        "handlers": handlers,
        "children": children,
    })
}

/// Renames the Rust uses of renamed form declarations in every .rs file of the project,
/// through their editors (opened if they weren't, without taking the focus), unsaved.
fn rename_in_code(
    s: &mut AppState,
    callbacks: &[(String, String)],
    properties: &[(String, String)],
) -> Result<Value, CommandError> {
    let names = crate::code_behind::renamed_rust_names(callbacks, properties);
    let root = s
        .project
        .as_ref()
        .map(|p| p.root.clone())
        .ok_or_else(|| err("No project is open."))?;
    let files: Vec<PathBuf> = s
        .files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .map(|p| root.join(p))
        .collect();
    let mut changed = Vec::new();
    for path in files {
        let text = match s.docs.by_path(&path).and_then(|id| s.docs.get(id)) {
            Some(d) => d.editor.core.text(),
            None => match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(_) => continue,
            },
        };
        let edits = crate::code_behind::rename_idents(&text, &names);
        if edits.is_empty() {
            continue;
        }
        let (id, new) = s.docs.open(&path).map_err(err)?;
        if new {
            s.lsp.did_open(id, &s.docs);
        }
        if let Some(doc) = s.docs.get_mut(id) {
            doc.editor.apply_byte_edits(&edits);
        }
        changed.push(json!({ "path": rel(s, &path), "renamed": edits.len() }));
    }
    Ok(json!({ "files": changed }))
}

/// Finds `impl <form>Handlers for …` in the project, opens it at `method`, adding the
/// method if needed.
fn open_handler(
    s: &mut AppState,
    form: &str,
    method: &str,
    params: &[(String, String)],
) -> Result<Value, CommandError> {
    let trait_name = format!("{form}Handlers");
    let text_of = |s: &AppState, p: &Path| match s.docs.by_path(p).and_then(|id| s.docs.get(id)) {
        Some(d) => Some(d.editor.core.text()),
        None => std::fs::read_to_string(p).ok(),
    };
    let root = s
        .project
        .as_ref()
        .map(|p| p.root.clone())
        .ok_or_else(|| err("No project is open."))?;
    // `files` is relative to the project root.
    let found = s
        .files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .map(|p| root.join(p))
        .find_map(|p| {
            let text = text_of(s, &p)?;
            let body = crate::code_behind::find_impl(&text, &trait_name)?;
            Some((p, text, body))
        });
    let Some((path, text, body)) = found else {
        return Err(err(format!(
            "No `impl {trait_name} for …` in this project. Add one to your code (see examples/word-counter), then try again."
        )));
    };
    let line_of = |t: &str, off: usize| t[..off].matches('\n').count() + 1;
    if let Some(at) = crate::code_behind::find_method(&text, body.clone(), method) {
        open_file(s, &path, Some(line_of(&text, at)), None)?;
        return Ok(json!({ "path": rel(s, &path), "line": line_of(&text, at), "added": false }));
    }
    let (at, insert, cursor) = crate::code_behind::new_method(&text, body, form, method, params);
    let id = open_file(s, &path, None, None)?;
    if let Some(doc) = s.docs.get_mut(id) {
        doc.editor.apply_byte_edits(&[(at..at, insert.clone())]);
        let target = at + cursor;
        let mut new_text = text.clone();
        new_text.insert_str(at, &insert);
        let line = line_of(&new_text, target);
        let col = new_text[..target]
            .rsplit('\n')
            .next()
            .map_or(0, |l| l.chars().count());
        doc.editor.goto(line - 1, col);
        doc.editor.focus_requested = true;
        return Ok(json!({ "path": rel(s, &path), "line": line, "added": true }));
    }
    Ok(json!({ "path": rel(s, &path), "added": true }))
}

/// `edit.undo` / `edit.redo` in the file named, or the active one.
fn undo_redo(s: &mut AppState, inv: &Invocation, undo: bool) -> Result<Value, CommandError> {
    let id = match inv.args.get("path").and_then(Value::as_str) {
        Some(_) => {
            let path = resolve(s, inv, "path")?;
            s.docs
                .list
                .iter()
                .find(|d| d.path == path)
                .map(|d| d.id)
                .ok_or_else(|| err(format!("{} isn't open.", rel(s, &path))))?
        }
        None => s.active_doc.ok_or_else(|| err("No editor is active."))?,
    };
    let doc = s.docs.get_mut(id).ok_or_else(|| err("No such editor."))?;
    let text = &doc.editor.core.doc;
    let possible = if undo {
        text.can_undo()
    } else {
        text.can_redo()
    };
    if !possible {
        return Err(err(if undo {
            "Nothing to undo."
        } else {
            "Nothing to redo."
        }));
    }
    if undo {
        doc.editor.undo();
    } else {
        doc.editor.redo();
    }
    let text = &doc.editor.core.doc;
    let (can_undo, can_redo, path) = (text.can_undo(), text.can_redo(), doc.path.clone());
    Ok(json!({ "path": rel(s, &path), "can_undo": can_undo, "can_redo": can_redo }))
}

/// Types a command line into the terminal panel and presses Enter, showing the panel.
pub fn type_in_terminal(s: &mut AppState, line: &str) -> Result<(), CommandError> {
    terminal(s)?.write(format!("{line}\r").into_bytes());
    s.layout_requests.push(LayoutRequest::ShowTerminal);
    Ok(())
}

/// The terminal, started in the project folder (or home) on first use.
fn terminal(s: &mut AppState) -> Result<&mut perox_terminal::Terminal, CommandError> {
    if s.terminal.as_ref().is_some_and(|t| t.exited) {
        s.terminal = None;
    }
    if s.terminal.is_none() {
        let cwd = s
            .project
            .as_ref()
            .map(|p| p.root.clone())
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        let t = perox_terminal::Terminal::spawn(&cwd, &perox_build::tools::env(), s.ctx.clone())
            .map_err(|e| err(format!("Couldn't start a shell: {e}")))?;
        s.terminal_cwd = Some(cwd.clone());
        s.terminal = Some(t);
    }
    Ok(s.terminal.as_mut().expect("just set"))
}

pub fn close_doc(s: &mut AppState, id: DocId, discard: bool) -> Result<Value, CommandError> {
    let doc = s.docs.get(id).ok_or_else(|| err("No such editor."))?;
    if doc.is_dirty() && !discard {
        return Err(err(format!(
            "{} has unsaved changes. Save it first, or close with discard.",
            rel(s, &doc.path)
        )));
    }
    let path = doc.path.clone();
    s.docs.close(id);
    s.lsp.did_close(id, &path);
    if s.active_doc == Some(id) {
        s.active_doc = s.docs.list.last().map(|d| d.id);
    }
    s.layout_requests.push(LayoutRequest::CloseDoc(id));
    Ok(json!({ "closed": rel(s, &path) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn real_paths_see_through_symlinks() {
        let base = std::env::temp_dir().join(format!("perox-real-{}", std::process::id()));
        let project = base.join("project");
        let outside = base.join("outside");
        std::fs::create_dir_all(project.join("ui")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let linked = base.join("linked");
        std::os::unix::fs::symlink(&project, &linked).unwrap();
        std::os::unix::fs::symlink(&outside, project.join("escape")).unwrap();
        let root = real_path(&project);
        // The project through a link to it, a file not made yet: inside.
        assert!(real_path(&linked.join("ui/new.slint")).starts_with(&root));
        assert!(real_path(&project.join("ui/../ui/x.slint")).starts_with(&root));
        // Out through a link in the project, or by `..`: outside.
        assert!(!real_path(&project.join("escape/secret.txt")).starts_with(&root));
        assert!(!real_path(&project.join("../outside/x")).starts_with(&root));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_documents_folder_in_onedrive_is_seen() {
        let d = Path::new("/u/OneDrive/Documents");
        assert!(in_any(d, [PathBuf::from("/u/OneDrive")].into_iter()));
        assert!(!in_any(d, [PathBuf::from("/u/Other")].into_iter()));
        // An empty variable isn't a root of everything.
        assert!(!in_any(d, [PathBuf::new()].into_iter()));
    }

    #[test]
    fn normalizes_dot_dot() {
        assert_eq!(
            normalize(Path::new("/p/src/../../etc/passwd")),
            PathBuf::from("/etc/passwd")
        );
        assert!(!normalize(Path::new("/p/src/../../etc")).starts_with("/p"));
        assert!(normalize(Path::new("/p/./src/x.rs")).starts_with("/p"));
    }
}
