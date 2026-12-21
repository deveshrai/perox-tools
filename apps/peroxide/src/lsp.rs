//! The app's side of rust-analyzer: starts it for the open project, keeps open
//! documents in sync, sends the editor's requests and turns answers into editor state
//! (completion popup, hover, signature, diagnostics, semantic colours).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui;
use perox_editor::completion::{Item, Kind, Popup, Recency};
use perox_editor::syntax::Hl;
use perox_editor::{Change, Diagnostic, Edited, EditorState, Pos, Request, Severity, Signature};
use perox_lsp::{Event, RustAnalyzer, uri};
use serde_json::{Value, json};

use crate::docs::{DocId, Docs};

/// rust-analyzer, its events, and (light analysis) the folders of generated code to watch.
type Started = Result<(RustAnalyzer, Receiver<Event>, Vec<PathBuf>), String>;

enum State {
    Off,
    Starting(Receiver<Started>),
    Running {
        ra: RustAnalyzer,
        events: Receiver<Event>,
        /// Generated code rust-analyzer reads (a form's Rust), and when it was last
        /// told of a change in it: it isn't told otherwise (see [`Lsp::watch_generated`]).
        generated: Vec<PathBuf>,
        generated_at: std::time::SystemTime,
        looked: Instant,
    },
    Failed,
}

#[derive(Debug)]
enum Pending {
    Completion {
        doc: DocId,
        at: usize,
        sent: Instant,
    },
    Resolve {
        doc: DocId,
    },
    Hover {
        doc: DocId,
        at: usize,
    },
    Definition,
    Signature {
        doc: DocId,
    },
    Semantic {
        doc: DocId,
        version: i32,
    },
    Inlays {
        doc: DocId,
        version: i32,
    },
    References,
    Rename,
    CodeActions {
        doc: DocId,
    },
    CodeActionResolve,
    Format {
        doc: DocId,
        version: i32,
        then_save: bool,
    },
}

/// A place in a file (0-based line, char column).
#[derive(Debug, Clone)]
pub struct Location {
    pub path: PathBuf,
    pub line: usize,
    pub col: usize,
}

/// A diagnostic for the Problems panel (0-based line, char column).
#[derive(Debug, Clone)]
pub struct Problem {
    pub path: PathBuf,
    pub line: usize,
    pub col: usize,
    pub end_line: usize,
    pub end_col: usize,
    pub severity: Severity,
    pub message: String,
    pub source: String,
    /// The diagnostic as the server sent it (for code-action requests).
    pub raw: Value,
}

/// Something the app must do because of an answer.
#[derive(Debug)]
pub enum Effect {
    Open {
        path: PathBuf,
        line: usize,
        col: usize,
    },
    References(Vec<Location>),
    /// Code actions offered at the cursor: (title, raw action).
    CodeActions {
        doc: DocId,
        items: Vec<(String, Value)>,
    },
    /// A WorkspaceEdit to apply (rename, code action).
    WorkspaceEdit(Value),
    Save(DocId),
    Message(String),
}

pub struct Lsp {
    /// What rust-analyzer runs on save: `clippy` (lints as you save) or `check`.
    pub check_command: &'static str,
    /// Analyse every library (off: light analysis, see perox_lsp::light).
    pub full_analysis: bool,
    state: State,
    pending: HashMap<i64, Pending>,
    /// Open documents and the version last sent.
    opened: HashMap<DocId, i32>,
    /// Raw items of the latest completion answer, for `completionItem/resolve`.
    raw_items: Vec<Value>,
    completion_req: Option<i64>,
    semantic_due: HashMap<DocId, Instant>,
    pub diagnostics: BTreeMap<PathBuf, Vec<Problem>>,
    /// What rust-analyzer is doing, for the status bar.
    pub status: String,
    pub busy: bool,
    pub log: Vec<String>,
    /// Work in progress ($/progress tokens) and its titles.
    progress: BTreeMap<String, String>,
    quiescent: bool,
    /// rust-analyzer's own health when it isn't fine: `error` when it couldn't load the
    /// project (a broken Cargo.toml, a missing path dependency), `warning` when part of
    /// it failed (a build script). Its message is also shown under Problems.
    health: Option<(Severity, String)>,
    /// Recent completion round-trip times (ms), for the quality bar.
    pub completion_ms: Vec<f32>,
    /// The project rust-analyzer is for. It runs only while a Rust file is open: it
    /// starts when one opens, and stops a while after the last one closes.
    root: Option<PathBuf>,
    /// When the last Rust file was closed (rust-analyzer stops [`IDLE_STOP`] later).
    no_rust_since: Option<Instant>,
    /// When the IDE was last in use: its window focused, or an agent calling.
    last_use: Instant,
    /// The app (package) rust-analyzer's checks cover, when they cover one ([`Lsp::scoped`]).
    scope: Option<String>,
    /// Whether they cover one: worked out when the project is set.
    scoped: bool,
    /// The document the scope was last worked out for (the app updates it).
    pub scope_doc: Option<DocId>,
    ctx: egui::Context,
}

/// How long rust-analyzer keeps running with no Rust file open.
const IDLE_STOP: Duration = Duration::from_secs(90);
/// How long rust-analyzer keeps running while the IDE isn't used (in the background,
/// no agent calling). It starts again, in a few seconds, when the IDE is used.
const UNUSED_STOP: Duration = Duration::from_secs(10 * 60);

impl std::fmt::Debug for Lsp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lsp")
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

fn severity(n: Option<u64>) -> Severity {
    match n {
        Some(1) => Severity::Error,
        Some(2) => Severity::Warning,
        Some(3) => Severity::Info,
        _ => Severity::Hint,
    }
}

/// LSP (line, character) → char index. With utf-32 a character is a char.
fn to_char(ed: &EditorState, pos: &Value, utf32: bool) -> usize {
    let line = pos["line"].as_u64().unwrap_or(0) as usize;
    let ch = pos["character"].as_u64().unwrap_or(0) as usize;
    let col = if utf32 {
        ch
    } else {
        utf16_to_col(&ed.core.doc.line_text(line), ch)
    };
    ed.core.doc.char_of(Pos { line, col })
}

fn utf16_to_col(line: &str, units: usize) -> usize {
    let mut n = 0;
    for (i, c) in line.chars().enumerate() {
        if n >= units {
            return i;
        }
        n += c.len_utf16();
    }
    line.chars().count()
}

fn to_lsp(ed: &EditorState, at: usize, utf32: bool) -> Value {
    let p = ed.core.doc.pos_of(at);
    let ch = if utf32 {
        p.col
    } else {
        ed.core
            .doc
            .line_text(p.line)
            .chars()
            .take(p.col)
            .map(char::len_utf16)
            .sum()
    };
    json!({ "line": p.line, "character": ch })
}

fn markup(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Object(o) => o
            .get("value")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        Value::Array(a) => {
            let parts: Vec<String> = a.iter().filter_map(markup).collect();
            (!parts.is_empty()).then(|| parts.join("\n\n"))
        }
        _ => None,
    }
}

fn kind(n: Option<u64>, label: &str) -> Kind {
    if label.contains("!(") || label.contains("! {") || label.contains("![") {
        return Kind::Macro;
    }
    match n {
        Some(2) => Kind::Method,
        Some(3 | 4) => Kind::Function,
        Some(5 | 10) => Kind::Field,
        Some(6) => Kind::Variable,
        Some(7 | 22) => Kind::Struct,
        Some(8) => Kind::Trait,
        Some(9) => Kind::Module,
        Some(13) => Kind::Enum,
        Some(14) => Kind::Keyword,
        Some(15) => Kind::Snippet,
        Some(20) => Kind::EnumMember,
        Some(21) => Kind::Constant,
        Some(25) => Kind::TypeParam,
        _ => Kind::Other,
    }
}

/// Full analysis: the project's generated code to watch (as light analysis does).
fn full_generated(
    root: &Path,
    check: &str,
    env: &[(String, String)],
    scope: &[String],
) -> Vec<PathBuf> {
    use perox_lsp::rust_analyzer::{analyzer_env, analyzer_target_dir};
    let Some(cargo) = perox_build::tools::cargo() else {
        return Vec::new();
    };
    let mut env = env.to_vec();
    if let Some((k, v)) = analyzer_env(root) {
        env.push((k.into(), v.into()));
    }
    perox_lsp::light::generated(root, &cargo, &env, &analyzer_target_dir(root), check, scope)
}

/// Light analysis for the project at `root` (perox_lsp::light): writes its crate graph
/// for rust-analyzer, and the check on save's command line (through this program, which
/// makes cargo's file names absolute). `None` (full analysis) if that can't be done.
fn light_setup(
    root: &Path,
    check: &str,
    env: &[(String, String)],
    scope: &[String],
) -> Option<perox_lsp::rust_analyzer::LightSetup> {
    use perox_lsp::rust_analyzer::{LightSetup, analyzer_env, analyzer_target_dir};
    let cargo = perox_build::tools::cargo()?;
    let mut env = env.to_vec();
    if let Some((k, v)) = analyzer_env(root) {
        env.push((k.into(), v.into()));
    }
    let target = analyzer_target_dir(root);
    let light = match perox_lsp::light::write(root, &cargo, &env, &target, check, scope) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("light analysis unavailable, analysing everything: {e}");
            return None;
        }
    };
    eprintln!(
        "light analysis: {} crates of {}",
        light.crates, light.packages
    );
    let s = |p: &Path| p.to_string_lossy().into_owned();
    // The helper that makes cargo's file names absolute: the IDE itself, or (where
    // it can't be run as a program, on Android) the one the toolchain carries.
    let wrapper: Vec<String> = if perox_platform::IDE_IS_A_PROGRAM {
        vec![
            s(&std::env::current_exe().ok()?),
            "--absolute-cargo-messages".into(),
        ]
    } else {
        let helper = perox_build::tools::toolchain_dir()?
            .join("bin")
            .join(perox_platform::exe("perox-cargo-paths"));
        if !helper.is_file() {
            eprintln!(
                "light analysis unavailable: {} is missing",
                helper.display()
            );
            return None;
        }
        vec![s(&helper)]
    };
    Some(LightSetup {
        project: light.path,
        generated: light.generated,
        check: [wrapper, vec![s(root)]]
            .concat()
            .into_iter()
            .chain([
                "--".into(),
                s(&cargo),
                check.into(),
                "--message-format=json".into(),
                "--all-targets".into(),
            ])
            .chain(scope.iter().cloned())
            .chain([
                "--manifest-path".into(),
                s(&root.join("Cargo.toml")),
                "--target-dir".into(),
                s(&target),
            ])
            .collect(),
    })
}

/// Whether the project at `root` is a workspace with no package of its own.
fn is_workspace(root: &Path) -> bool {
    std::fs::read_to_string(root.join("Cargo.toml")).is_ok_and(|t| {
        let has = |h: &str| t.lines().any(|l| l.trim() == h);
        has("[workspace]") && !has("[package]")
    })
}

/// The `source` of the problem that shows rust-analyzer's own health.
const HEALTH_SOURCE: &str = "rust-analyzer (project)";

impl Lsp {
    pub fn new(ctx: egui::Context) -> Self {
        Self {
            check_command: "clippy",
            full_analysis: false,
            state: State::Off,
            pending: HashMap::new(),
            opened: HashMap::new(),
            raw_items: Vec::new(),
            completion_req: None,
            semantic_due: HashMap::new(),
            diagnostics: BTreeMap::new(),
            status: String::new(),
            busy: false,
            log: Vec::new(),
            progress: BTreeMap::new(),
            quiescent: false,
            health: None,
            completion_ms: Vec::new(),
            root: None,
            no_rust_since: None,
            last_use: Instant::now(),
            scope: None,
            scoped: false,
            scope_doc: None,
            ctx,
        }
    }

    /// Whether rust-analyzer's checks cover only the app being edited: on Android, in a
    /// workspace (a project with no package of its own), where checking every app would
    /// build all of them a second time, beside the builds, and PeroxIDE stays within
    /// 8 GB there. It starts once a file of one of the apps is open.
    pub fn scoped(&self) -> bool {
        self.scoped
    }

    /// The app being edited ([`Lsp::scoped`]): rust-analyzer restarts for another one.
    /// `None` (a file in no app, like the README) keeps the last.
    pub fn set_scope(&mut self, app: Option<String>) {
        let Some(app) = app else {
            return;
        };
        if self.scope.as_deref() == Some(app.as_str()) {
            return;
        }
        self.scope = Some(app);
        if matches!(self.state, State::Running { .. } | State::Starting(_)) {
            self.stop();
        }
        self.ctx.request_repaint();
    }

    /// Sets the project and (re)starts rust-analyzer for it as soon as a Rust file is
    /// open (see [`Lsp::poll`]): a project worked on only in the designer doesn't pay
    /// for it.
    pub fn start(&mut self, root: &Path) {
        self.stop();
        self.root = Some(root.to_owned());
        self.scope = None;
        self.scope_doc = None;
        self.scoped = cfg!(target_os = "android") && is_workspace(root);
        self.status = "rust-analyzer: starts when a Rust file is opened".into();
        self.ctx.request_repaint();
    }

    /// Starts rust-analyzer now, in the background.
    fn spawn(&mut self, root: &Path) {
        let Some(program) = perox_build::tools::rust_analyzer() else {
            self.state = State::Failed;
            self.status = "rust-analyzer not found".into();
            return;
        };
        let (tx, rx) = mpsc::channel();
        let root = root.to_owned();
        let ctx = self.ctx.clone();
        let check = self.check_command;
        let full = self.full_analysis;
        let scope: Vec<String> = self
            .scope
            .iter()
            .flat_map(|p| ["-p".to_owned(), p.clone()])
            .collect();
        std::thread::spawn(move || {
            let wake_ctx = ctx.clone();
            let env = perox_build::tools::env();
            let light = if full {
                None
            } else {
                light_setup(&root, check, &env, &scope)
            };
            let generated = match &light {
                Some(l) => l.generated.clone(),
                None => full_generated(&root, check, &env, &scope),
            };
            let result = perox_lsp::rust_analyzer::start(
                &program,
                &root,
                &env,
                check,
                light.as_ref(),
                &scope,
                move || wake_ctx.request_repaint_after(crate::perf::WAKE),
            )
            .map(|(ra, events)| (ra, events, generated));
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.state = State::Starting(rx);
        self.status = "rust-analyzer: starting".into();
        self.busy = true;
    }

    pub fn stop(&mut self) {
        if let State::Running { ra, .. } = std::mem::replace(&mut self.state, State::Off) {
            std::thread::spawn(move || ra.client.shutdown());
        }
        self.pending.clear();
        self.opened.clear();
        self.diagnostics.clear();
        self.status.clear();
        self.busy = false;
        self.progress.clear();
        self.quiescent = false;
        self.health = None;
    }

    fn ra(&self) -> Option<&RustAnalyzer> {
        match &self.state {
            State::Running { ra, .. } => Some(ra),
            _ => None,
        }
    }

    fn utf32(&self) -> bool {
        self.ra().is_none_or(|ra| ra.utf32)
    }

    // ── document sync ─────────────────────────────────────────────────────

    fn is_rust(path: &Path) -> bool {
        path.extension().is_some_and(|e| e == "rs")
    }

    pub fn did_open(&mut self, id: DocId, docs: &Docs) {
        let Some(doc) = docs.get(id) else { return };
        let Some(ra) = self.ra() else { return };
        if !Self::is_rust(&doc.path) || self.opened.contains_key(&id) {
            return;
        }
        let version = doc.editor.core.doc.version();
        ra.client.notify(
            "textDocument/didOpen",
            json!({ "textDocument": {
                "uri": uri::from_path(&doc.path), "languageId": "rust",
                "version": version, "text": doc.editor.core.text()
            }}),
        );
        self.opened.insert(id, version);
        self.semantic_due.insert(id, Instant::now());
    }

    pub fn did_change(&mut self, id: DocId, docs: &Docs, edits: &[Edited]) {
        if edits.is_empty() || !self.opened.contains_key(&id) {
            return;
        }
        let (Some(doc), Some(ra)) = (docs.get(id), self.ra()) else {
            return;
        };
        let version = doc.editor.core.doc.version();
        let changes: Vec<Value> = if ra.utf32 {
            edits
                .iter()
                .map(|e| {
                    json!({
                        "range": {
                            "start": { "line": e.start.line, "character": e.start.col },
                            "end": { "line": e.old_end.line, "character": e.old_end.col }
                        },
                        "text": e.new_text
                    })
                })
                .collect()
        } else {
            vec![json!({ "text": doc.editor.core.text() })]
        };
        ra.client.notify(
            "textDocument/didChange",
            json!({ "textDocument": { "uri": uri::from_path(&doc.path), "version": version }, "contentChanges": changes }),
        );
        self.opened.insert(id, version);
        self.semantic_due
            .insert(id, Instant::now() + Duration::from_millis(350));
    }

    pub fn did_save(&mut self, id: DocId, docs: &Docs) {
        // Light analysis reads the crate graph once, when rust-analyzer starts: a changed
        // Cargo.toml (a dependency added) starts it again, as full analysis reloads.
        if !self.full_analysis
            && self.ra().is_some()
            && let Some(doc) = docs.get(id)
            && doc.path.file_name().is_some_and(|n| n == "Cargo.toml")
            && let Some(root) = self.root.clone()
        {
            self.start(&root);
            return;
        }
        // A saved form: its Rust is made by the build script, which the check runs. The
        // new code reaches rust-analyzer through watch_generated.
        if let (Some(doc), Some(ra)) = (docs.get(id), self.ra())
            && doc.path.extension().is_some_and(|e| e == "slint")
        {
            ra.client
                .notify("rust-analyzer/runFlycheck", json!({ "textDocument": null }));
            return;
        }
        if let (Some(doc), Some(ra)) = (docs.get(id), self.ra())
            && self.opened.contains_key(&id)
        {
            ra.client.notify(
                "textDocument/didSave",
                json!({ "textDocument": { "uri": uri::from_path(&doc.path) } }),
            );
            self.semantic_due
                .insert(id, Instant::now() + Duration::from_millis(200));
        }
    }

    pub fn did_close(&mut self, id: DocId, path: &Path) {
        if self.opened.remove(&id).is_some()
            && let Some(ra) = self.ra()
        {
            ra.client.notify(
                "textDocument/didClose",
                json!({ "textDocument": { "uri": uri::from_path(path) } }),
            );
        }
    }

    // ── requests ──────────────────────────────────────────────────────────

    /// Formats a document, then saves it (format on save).
    pub fn format_then_save(&mut self, id: DocId, docs: &Docs) -> bool {
        let (Some(doc), State::Running { ra, .. }) = (docs.get(id), &self.state) else {
            return false;
        };
        if !self.opened.contains_key(&id) {
            return false;
        }
        let rid = ra.client.request(
            "textDocument/formatting",
            json!({ "textDocument": { "uri": uri::from_path(&doc.path) }, "options": { "tabSize": 4, "insertSpaces": true } }),
        );
        self.pending.insert(
            rid,
            Pending::Format {
                doc: id,
                version: doc.editor.core.doc.version(),
                then_save: true,
            },
        );
        true
    }

    /// Resolves and applies a code action chosen from the menu.
    pub fn run_code_action(&mut self, action: Value, effects: &mut Vec<Effect>) {
        if action["edit"].is_object() {
            effects.push(Effect::WorkspaceEdit(action["edit"].clone()));
        } else if action.get("data").is_some()
            && let State::Running { ra, .. } = &self.state
        {
            let rid = ra.client.request("codeAction/resolve", action);
            self.pending.insert(rid, Pending::CodeActionResolve);
        } else {
            effects.push(Effect::Message("That action can't be applied here.".into()));
        }
    }

    pub fn request(&mut self, id: DocId, docs: &Docs, req: &Request) {
        if !self.opened.contains_key(&id) {
            return;
        }
        let ra = match &self.state {
            State::Running { ra, .. } => ra,
            _ => return,
        };
        let Some(doc) = docs.get(id) else { return };
        let ed = &doc.editor;
        let utf32 = ra.utf32;
        let td = json!({ "uri": uri::from_path(&doc.path) });
        let (method, params, pending) = match req {
            Request::Completion { at, trigger } => {
                if let Some(old) = self.completion_req.take() {
                    ra.client.cancel(old);
                    self.pending.remove(&old);
                }
                let context = match trigger {
                    Some(c) => json!({ "triggerKind": 2, "triggerCharacter": c.to_string() }),
                    None => json!({ "triggerKind": 1 }),
                };
                (
                    "textDocument/completion",
                    json!({ "textDocument": td, "position": to_lsp(ed, *at, utf32), "context": context }),
                    Pending::Completion {
                        doc: id,
                        at: *at,
                        sent: Instant::now(),
                    },
                )
            }
            Request::ResolveCompletion { server_index } => {
                let Some(item) = self.raw_items.get(*server_index).cloned() else {
                    return;
                };
                ("completionItem/resolve", item, Pending::Resolve { doc: id })
            }
            Request::Hover { at } => (
                "textDocument/hover",
                json!({ "textDocument": td, "position": to_lsp(ed, *at, utf32) }),
                Pending::Hover { doc: id, at: *at },
            ),
            Request::Definition { at } => (
                "textDocument/definition",
                json!({ "textDocument": td, "position": to_lsp(ed, *at, utf32) }),
                Pending::Definition,
            ),
            Request::SignatureHelp { at } => (
                "textDocument/signatureHelp",
                json!({ "textDocument": td, "position": to_lsp(ed, *at, utf32) }),
                Pending::Signature { doc: id },
            ),
            Request::References { at } => (
                "textDocument/references",
                json!({ "textDocument": td, "position": to_lsp(ed, *at, utf32), "context": { "includeDeclaration": true } }),
                Pending::References,
            ),
            Request::Rename { at, new_name } => (
                "textDocument/rename",
                json!({ "textDocument": td, "position": to_lsp(ed, *at, utf32), "newName": new_name }),
                Pending::Rename,
            ),
            Request::CodeActions { range } => {
                let (start, end) = (to_lsp(ed, range.start, utf32), to_lsp(ed, range.end, utf32));
                // Diagnostics touching the range, so quick fixes for them are offered.
                let diags: Vec<Value> = self
                    .diagnostics
                    .get(&doc.path)
                    .into_iter()
                    .flatten()
                    .filter(|p| {
                        let l = start["line"].as_u64().unwrap_or(0) as usize;
                        let e = end["line"].as_u64().unwrap_or(0) as usize;
                        p.line <= e && p.end_line >= l
                    })
                    .map(|p| p.raw.clone())
                    .collect();
                (
                    "textDocument/codeAction",
                    json!({ "textDocument": td, "range": { "start": start, "end": end }, "context": { "diagnostics": diags } }),
                    Pending::CodeActions { doc: id },
                )
            }
            Request::Format => (
                "textDocument/formatting",
                json!({ "textDocument": td, "options": { "tabSize": 4, "insertSpaces": true } }),
                Pending::Format {
                    doc: id,
                    version: ed.core.doc.version(),
                    then_save: false,
                },
            ),
        };
        let rid = ra.client.request(method, params);
        if matches!(pending, Pending::Completion { .. }) {
            self.completion_req = Some(rid);
        }
        self.pending.insert(rid, pending);
    }

    // ── answers ───────────────────────────────────────────────────────────

    /// Call every frame: finishes startup, applies answers, sends due semantic requests.
    /// Tells rust-analyzer when generated code it reads has changed (once a second at
    /// most): with light analysis it doesn't watch the build folder, so a form's new
    /// properties and callbacks wouldn't complete until it restarted.
    fn watch_generated(&mut self) {
        let State::Running {
            ra,
            generated,
            generated_at,
            looked,
            ..
        } = &mut self.state
        else {
            return;
        };
        if generated.is_empty() || looked.elapsed() < Duration::from_secs(1) {
            return;
        }
        *looked = Instant::now();
        let Some(now) = newest(generated) else { return };
        if now <= *generated_at {
            return;
        }
        *generated_at = now;
        let changes: Vec<Value> = generated
            .iter()
            .flat_map(|d| rust_files(d))
            .map(|f| json!({ "uri": uri::from_path(&f), "type": 2 }))
            .collect();
        ra.client.notify(
            "workspace/didChangeWatchedFiles",
            json!({ "changes": changes }),
        );
    }

    pub fn poll(&mut self, docs: &mut Docs, recency: &Recency) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.start_or_stop(docs);
        if let State::Starting(rx) = &self.state
            && let Ok(result) = rx.try_recv()
        {
            match result {
                Ok((ra, events, generated)) => {
                    let generated_at = newest(&generated).unwrap_or(std::time::UNIX_EPOCH);
                    self.state = State::Running {
                        ra,
                        events,
                        generated,
                        generated_at,
                        looked: Instant::now(),
                    };
                    self.status = "rust-analyzer: loading the project".into();
                    let ids: Vec<DocId> = docs.list.iter().map(|d| d.id).collect();
                    for id in ids {
                        self.did_open(id, docs);
                    }
                }
                Err(e) => {
                    self.status = format!("rust-analyzer failed: {e}");
                    self.log.push(e);
                    self.busy = false;
                    self.state = State::Failed;
                }
            }
        }
        self.watch_generated();
        let events: Vec<Event> = match &self.state {
            State::Running { events, .. } => events.try_iter().collect(),
            _ => Vec::new(),
        };
        for event in events {
            match event {
                Event::Response { id, result } => {
                    let Some(p) = self.pending.remove(&id) else {
                        continue;
                    };
                    match result {
                        Ok(v) => self.answer(p, v, docs, recency, &mut effects),
                        Err(e) => {
                            // Cancelled completions are routine; anything else is worth saying.
                            if !matches!(
                                p,
                                Pending::Completion { .. }
                                    | Pending::Semantic { .. }
                                    | Pending::Inlays { .. }
                                    | Pending::Hover { .. }
                            ) {
                                effects.push(Effect::Message(format!("rust-analyzer: {e}")));
                            }
                            self.log.push(format!("{p:?} failed: {e}"));
                        }
                    }
                }
                Event::Notification { method, params } => self.notification(&method, &params, docs),
                Event::Request { id, .. } => {
                    if let Some(ra) = self.ra() {
                        ra.client.respond(id, Value::Null);
                    }
                }
                Event::Stderr(line) => {
                    if self.log.len() > 2000 {
                        self.log.drain(..1000);
                    }
                    self.log.push(line);
                }
                Event::Exited => {
                    self.status = "rust-analyzer stopped".into();
                    self.busy = false;
                    self.state = State::Failed;
                }
            }
        }
        self.send_due_semantic(docs);
        effects
    }

    /// Whether rust-analyzer already reports this compiler diagnostic (same file,
    /// place and message): rust-analyzer passes on cargo's own check, so a build's
    /// errors would otherwise be listed twice.
    pub fn already_reports(&self, d: &perox_build::Diagnostic) -> bool {
        let Some(file) = &d.file else { return false };
        let first = |m: &str| m.lines().next().unwrap_or("").trim().to_owned();
        // The same kind of problem at the same place is the same problem, even worded
        // a little differently ("doesn't implement `std::fmt::Debug`" from one,
        // "doesn't implement `Debug`" from the other).
        let same_kind = |s: Severity| match d.level {
            perox_build::Level::Error => s == Severity::Error,
            perox_build::Level::Warning => s == Severity::Warning,
            perox_build::Level::Note => !matches!(s, Severity::Error | Severity::Warning),
        };
        self.diagnostics.get(file).is_some_and(|ps| {
            ps.iter().any(|p| {
                p.line + 1 == d.line
                    && p.col + 1 == d.column
                    && (same_kind(p.severity) || first(&p.message) == first(&d.message))
            })
        })
    }

    /// The IDE is in use (its window has focus, or an agent called).
    pub fn touch(&mut self) {
        self.last_use = Instant::now();
    }

    /// Runs rust-analyzer only while a Rust file is open and the IDE is in use: it
    /// takes hundreds of megabytes (more with big dependencies), and nothing at all
    /// when stopped.
    fn start_or_stop(&mut self, docs: &Docs) {
        let rust_open = docs.list.iter().any(|d| Self::is_rust(&d.path));
        let running = matches!(self.state, State::Running { .. } | State::Starting(_));
        let unused = UNUSED_STOP.saturating_sub(self.last_use.elapsed());
        if running && unused.is_zero() {
            self.stop();
            self.status = "rust-analyzer: stopped while PeroxIDE isn't in use".into();
            return;
        }
        if running {
            // Look again when it would be unused long enough.
            self.ctx.request_repaint_after(unused);
        }
        if rust_open && !unused.is_zero() {
            self.no_rust_since = None;
            if self.scoped() && self.scope.is_none() {
                self.status =
                    "rust-analyzer: starts when a file of one of the workspace's apps is open"
                        .into();
                return;
            }
            if matches!(self.state, State::Off)
                && let Some(root) = self.root.clone()
            {
                self.spawn(&root);
            }
            return;
        }
        if !matches!(self.state, State::Running { .. } | State::Starting(_)) {
            return;
        }
        let since = *self.no_rust_since.get_or_insert_with(Instant::now);
        let left = IDLE_STOP.saturating_sub(since.elapsed());
        if left.is_zero() {
            self.stop();
            self.no_rust_since = None;
            self.status = "rust-analyzer: stopped while no Rust file is open".into();
        } else {
            self.ctx.request_repaint_after(left);
        }
    }

    fn notification(&mut self, method: &str, params: &Value, docs: &mut Docs) {
        match method {
            "textDocument/publishDiagnostics" => {
                let Some(path) = params["uri"].as_str().and_then(uri::to_path) else {
                    return;
                };
                let utf32 = self.utf32();
                let problems: Vec<Problem> = params["diagnostics"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|d| {
                        let n = |v: &Value| v.as_u64().unwrap_or(0) as usize;
                        let r = &d["range"];
                        let empty = r["start"] == r["end"];
                        let message = d["message"].as_str().unwrap_or_default();
                        Problem {
                            path: path.clone(),
                            line: n(&r["start"]["line"]),
                            col: n(&r["start"]["character"]),
                            end_line: n(&r["end"]["line"]),
                            end_col: n(&r["end"]["character"]),
                            severity: severity(d["severity"].as_u64()),
                            message: readable_suggestion(message, empty),
                            source: d["source"].as_str().unwrap_or("rust-analyzer").to_owned(),
                            raw: d.clone(),
                        }
                    })
                    .collect();
                if let Some(id) = docs.by_path(&path)
                    && let Some(doc) = docs.get_mut(id)
                {
                    let ed = &doc.editor;
                    let diags = problems
                        .iter()
                        .map(|p| {
                            let s =
                                to_char(ed, &json!({"line": p.line, "character": p.col}), utf32);
                            let e = to_char(
                                ed,
                                &json!({"line": p.end_line, "character": p.end_col}),
                                utf32,
                            );
                            Diagnostic {
                                range: s..e.max(s),
                                severity: p.severity,
                                message: p.message.clone(),
                                source: p.source.clone(),
                            }
                        })
                        .collect();
                    doc.editor.deco.diagnostics = diags;
                }
                if problems.is_empty() {
                    self.diagnostics.remove(&path);
                } else {
                    self.diagnostics.insert(path, problems);
                }
            }
            "experimental/serverStatus" => {
                let was = self.quiescent;
                self.quiescent = params["quiescent"].as_bool().unwrap_or(true);
                if self.quiescent && !was {
                    // Finished (re)analysing: answers given while loading may have been
                    // empty, so refresh colours and hints for every open file.
                    let now = Instant::now();
                    for id in self.opened.keys() {
                        self.semantic_due.insert(*id, now);
                    }
                }
                let health = match params["health"].as_str() {
                    Some("error") => Some(Severity::Error),
                    Some("warning") => Some(Severity::Warning),
                    _ => None,
                };
                let message = params["message"].as_str().unwrap_or_default().trim();
                if health.is_some() && !message.is_empty() {
                    self.log.push(message.to_owned());
                }
                self.set_health(health.map(|h| (h, message.to_owned())));
                self.update_status();
            }
            "$/progress" => {
                let token = params["token"].to_string();
                let v = &params["value"];
                match v["kind"].as_str() {
                    Some("end") => {
                        self.progress.remove(&token);
                    }
                    Some("begin") => {
                        let title = v["title"].as_str().unwrap_or("working").to_owned();
                        self.progress.insert(token, title);
                    }
                    _ => {
                        if let (Some(t), Some(pct)) =
                            (self.progress.get_mut(&token), v["percentage"].as_u64())
                        {
                            let base = t.split(" — ").next().unwrap_or_default().to_owned();
                            *t = format!("{base} — {pct}%");
                        }
                    }
                }
                self.update_status();
            }
            _ => {}
        }
    }

    fn update_status(&mut self) {
        self.busy = !self.progress.is_empty() || !self.quiescent;
        self.status = match (self.progress.values().next_back(), &self.health) {
            (Some(t), _) => format!("rust-analyzer: {t}"),
            (None, Some((Severity::Error, _))) if self.quiescent => {
                "rust-analyzer: couldn't load the project (see Problems)".into()
            }
            (None, Some(_)) if self.quiescent => {
                "rust-analyzer: ready, with problems (see Problems)".into()
            }
            (None, _) if self.quiescent => "rust-analyzer: ready".into(),
            (None, _) => "rust-analyzer: loading".into(),
        };
    }

    /// Shows (or clears) rust-analyzer's health under Problems, on the project's
    /// Cargo.toml: without it a project rust-analyzer couldn't load looks fine, only
    /// with no completions or errors for anything outside the standard library.
    fn set_health(&mut self, health: Option<(Severity, String)>) {
        if self.health == health {
            return;
        }
        let Some(root) = &self.root else {
            return;
        };
        let manifest = root.join("Cargo.toml");
        // The last health's problems, wherever they were (a form's errors are in its file).
        for problems in self.diagnostics.values_mut() {
            problems.retain(|p| p.source != HEALTH_SOURCE);
        }
        self.diagnostics.retain(|_, v| !v.is_empty());
        if let Some((severity, message)) = &health {
            // A form that doesn't compile stops the build script, so rust-analyzer can't
            // load the project: each of the form's errors, at its line, as the build
            // shows them (`error: app@0.1.0: /p/ui/main_window.slint:269: …`).
            // (One per `error: `, with or without line breaks between them.)
            let errors = message.split("error: ").skip(1).filter_map(|e| {
                slint_error(&format!("error: {}", e.lines().next().unwrap_or("").trim()))
            });
            for (file, line, text) in errors {
                let path = if Path::new(&file).is_absolute() {
                    PathBuf::from(&file)
                } else {
                    root.join(&file)
                };
                self.diagnostics
                    .entry(path.clone())
                    .or_default()
                    .push(Problem {
                        path,
                        line: line.saturating_sub(1),
                        col: 0,
                        end_line: line.saturating_sub(1),
                        end_col: 0,
                        severity: Severity::Error,
                        message: text,
                        source: HEALTH_SOURCE.into(),
                        raw: Value::Null,
                    });
            }
            let message = message
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let message: String = message.chars().take(1200).collect();
            self.diagnostics
                .entry(manifest.clone())
                .or_default()
                .push(Problem {
                    path: manifest.clone(),
                    line: 0,
                    col: 0,
                    end_line: 0,
                    end_col: 0,
                    severity: *severity,
                    message: format!("rust-analyzer couldn't fully load the project: {message}"),
                    source: HEALTH_SOURCE.into(),
                    raw: Value::Null,
                });
        }
        if self.diagnostics.get(&manifest).is_some_and(Vec::is_empty) {
            self.diagnostics.remove(&manifest);
        }
        self.health = health;
    }

    fn answer(
        &mut self,
        p: Pending,
        v: Value,
        docs: &mut Docs,
        recency: &Recency,
        effects: &mut Vec<Effect>,
    ) {
        let utf32 = self.utf32();
        match p {
            Pending::Completion { doc, at, sent } => {
                self.completion_req = None;
                let ms = sent.elapsed().as_secs_f32() * 1000.0;
                if self.completion_ms.len() >= 50 {
                    self.completion_ms.remove(0);
                }
                self.completion_ms.push(ms);
                let Some(d) = docs.get_mut(doc) else { return };
                let (items, incomplete) = match &v {
                    Value::Array(a) => (a.clone(), false),
                    Value::Object(_) => (
                        v["items"].as_array().cloned().unwrap_or_default(),
                        v["isIncomplete"].as_bool().unwrap_or(false),
                    ),
                    _ => (Vec::new(), false),
                };
                let ed = &d.editor;
                let converted = items
                    .iter()
                    .enumerate()
                    .map(|(i, it)| convert_item(ed, it, i, at, utf32))
                    .collect();
                self.raw_items = items;
                d.editor
                    .set_completions(Popup::new(converted, at, incomplete), at, recency);
            }
            Pending::Resolve { doc } => {
                let Some(d) = docs.get_mut(doc) else { return };
                let changes = text_edits(&d.editor, &v["additionalTextEdits"], utf32);
                d.editor.apply_extra_edits(changes);
            }
            Pending::Hover { doc, at } => {
                if let Some(d) = docs.get_mut(doc) {
                    d.editor.deco.hover = markup(&v["contents"]).map(|t| (at, t));
                }
            }
            Pending::Definition => {
                let loc = match &v {
                    Value::Array(a) => a.first().cloned(),
                    Value::Object(_) => Some(v.clone()),
                    _ => None,
                };
                if let Some(loc) = loc {
                    let uri = loc["uri"].as_str().or_else(|| loc["targetUri"].as_str());
                    let range = if loc["targetSelectionRange"].is_object() {
                        &loc["targetSelectionRange"]
                    } else {
                        &loc["range"]
                    };
                    if let Some(path) = uri.and_then(uri::to_path) {
                        effects.push(Effect::Open {
                            path,
                            line: range["start"]["line"].as_u64().unwrap_or(0) as usize,
                            col: range["start"]["character"].as_u64().unwrap_or(0) as usize,
                        });
                    }
                }
            }
            Pending::Signature { doc } => {
                let Some(d) = docs.get_mut(doc) else { return };
                d.editor.deco.signature = signature(&v);
            }
            Pending::Inlays { doc, version } => {
                let Some(d) = docs.get_mut(doc) else { return };
                if d.editor.core.doc.version() != version {
                    return;
                }
                let mut inlays: Vec<perox_editor::Inlay> = v
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|h| {
                        let label = match &h["label"] {
                            Value::String(s) => s.clone(),
                            Value::Array(parts) => {
                                parts.iter().filter_map(|p| p["value"].as_str()).collect()
                            }
                            _ => String::new(),
                        };
                        let pad = |k: &str| if h[k] == true { " " } else { "" };
                        perox_editor::Inlay {
                            at: to_char(&d.editor, &h["position"], utf32),
                            label: format!("{}{label}{}", pad("paddingLeft"), pad("paddingRight")),
                        }
                    })
                    .filter(|i| !i.label.trim().is_empty())
                    .collect();
                inlays.sort_by_key(|i| i.at);
                d.editor.deco.inlays = inlays;
            }
            Pending::References => {
                let locs = v
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|l| {
                        Some(Location {
                            path: uri::to_path(l["uri"].as_str()?)?,
                            line: l["range"]["start"]["line"].as_u64()? as usize,
                            col: l["range"]["start"]["character"].as_u64()? as usize,
                        })
                    })
                    .collect();
                effects.push(Effect::References(locs));
            }
            Pending::Rename | Pending::CodeActionResolve => {
                if v["edit"].is_object() {
                    effects.push(Effect::WorkspaceEdit(v["edit"].clone()));
                } else if v.is_object() {
                    effects.push(Effect::WorkspaceEdit(v));
                } else {
                    effects.push(Effect::Message("Nothing to change.".into()));
                }
            }
            Pending::CodeActions { doc } => {
                let items: Vec<(String, Value)> = v
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|a| a["disabled"].is_null())
                    .filter_map(|a| Some((a["title"].as_str()?.to_owned(), a.clone())))
                    .collect();
                if items.is_empty() {
                    effects.push(Effect::Message(
                        "No quick fixes or refactorings here.".into(),
                    ));
                } else {
                    effects.push(Effect::CodeActions { doc, items });
                }
            }
            Pending::Format {
                doc,
                version,
                then_save,
            } => {
                if let Some(d) = docs.get_mut(doc)
                    && d.editor.core.doc.version() == version
                {
                    let changes = text_edits(&d.editor, &v, utf32);
                    d.editor.apply_extra_edits(changes);
                }
                if then_save {
                    effects.push(Effect::Save(doc));
                }
            }
            Pending::Semantic { doc, version } => {
                let Some(d) = docs.get_mut(doc) else { return };
                if d.editor.core.doc.version() != version {
                    return; // stale; a new request is due
                }
                if let Some(ra) = self.ra() {
                    d.editor.deco.semantic = semantic(&d.editor, &v["data"], ra);
                }
            }
        }
    }

    fn send_due_semantic(&mut self, docs: &Docs) {
        let now = Instant::now();
        let due: Vec<DocId> = self
            .semantic_due
            .iter()
            .filter(|(_, t)| **t <= now)
            .map(|(id, _)| *id)
            .collect();
        if let Some(next) = self.semantic_due.values().filter(|t| **t > now).min() {
            self.ctx.request_repaint_after(*next - now);
        }
        for id in due {
            if self
                .pending
                .values()
                .any(|p| matches!(p, Pending::Semantic { doc, .. } if *doc == id))
            {
                continue;
            }
            self.semantic_due.remove(&id);
            let (Some(doc), Some(ra)) = (docs.get(id), self.ra()) else {
                continue;
            };
            let rid = ra.client.request(
                "textDocument/semanticTokens/full",
                json!({ "textDocument": { "uri": uri::from_path(&doc.path) } }),
            );
            let end = doc.editor.core.doc.len_chars();
            let inlay_id = ra.client.request(
                "textDocument/inlayHint",
                json!({
                    "textDocument": { "uri": uri::from_path(&doc.path) },
                    "range": { "start": { "line": 0, "character": 0 }, "end": to_lsp(&doc.editor, end, ra.utf32) }
                }),
            );
            self.pending.insert(
                inlay_id,
                Pending::Inlays {
                    doc: id,
                    version: doc.editor.core.doc.version(),
                },
            );
            self.pending.insert(
                rid,
                Pending::Semantic {
                    doc: id,
                    version: doc.editor.core.doc.version(),
                },
            );
        }
    }
}

fn text_edits(ed: &EditorState, edits: &Value, utf32: bool) -> Vec<Change> {
    edits
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            let s = to_char(ed, &e["range"]["start"], utf32);
            let t = to_char(ed, &e["range"]["end"], utf32);
            Change::replace(s..t.max(s), e["newText"].as_str().unwrap_or_default())
        })
        .collect()
}

fn convert_item(ed: &EditorState, it: &Value, index: usize, at: usize, utf32: bool) -> Item {
    let label = it["label"].as_str().unwrap_or_default().to_owned();
    let (insert, start, end) = if it["textEdit"].is_object() {
        let te = &it["textEdit"];
        let range = if te["range"].is_object() {
            &te["range"]
        } else {
            &te["insert"]
        };
        (
            te["newText"].as_str().unwrap_or(&label).to_owned(),
            to_char(ed, &range["start"], utf32),
            to_char(ed, &range["end"], utf32),
        )
    } else {
        let (s, _) = ed.core.word_before_cursor();
        (
            it["insertText"].as_str().unwrap_or(&label).to_owned(),
            s.min(at),
            at,
        )
    };
    let deprecated =
        it["deprecated"] == true || it["tags"].as_array().is_some_and(|t| t.contains(&json!(1)));
    let additional = text_edits(ed, &it["additionalTextEdits"], utf32);
    Item {
        label_detail: it["labelDetails"]["detail"].as_str().map(str::to_owned),
        detail: it["labelDetails"]["description"]
            .as_str()
            .or_else(|| it["detail"].as_str())
            .map(str::to_owned),
        kind: kind(it["kind"].as_u64(), &label),
        filter_text: it["filterText"].as_str().unwrap_or(&label).to_owned(),
        sort_text: it["sortText"].as_str().unwrap_or(&label).to_owned(),
        is_snippet: it["insertTextFormat"].as_u64() == Some(2),
        insert_text: insert,
        prefix_len: at.saturating_sub(start),
        suffix_len: end.saturating_sub(at),
        resolved: it.get("data").is_none() || !additional.is_empty(),
        additional_edits: additional,
        documentation: markup(&it["documentation"]),
        deprecated,
        preselect: it["preselect"] == true,
        server_index: index,
        label,
    }
}

fn signature(v: &Value) -> Option<Signature> {
    let sigs = v["signatures"].as_array()?;
    let active_sig = v["activeSignature"].as_u64().unwrap_or(0) as usize;
    let sig = sigs.get(active_sig).or(sigs.first())?;
    let label = sig["label"].as_str()?.to_owned();
    let active_param = sig["activeParameter"]
        .as_u64()
        .or(v["activeParameter"].as_u64())
        .unwrap_or(0) as usize;
    let active = sig["parameters"]
        .as_array()
        .and_then(|ps| ps.get(active_param))
        .and_then(|p| {
            match &p["label"] {
                Value::Array(r) if r.len() == 2 => {
                    // Offsets are UTF-16 units into the label.
                    let (a, b) = (r[0].as_u64()? as usize, r[1].as_u64()? as usize);
                    Some(utf16_to_col(&label, a)..utf16_to_col(&label, b))
                }
                Value::String(s) => {
                    let byte = label.find(s.as_str())?;
                    let start = label[..byte].chars().count();
                    Some(start..start + s.chars().count())
                }
                _ => None,
            }
        });
    Some(Signature {
        label,
        active,
        documentation: markup(&sig["documentation"]),
    })
}

fn semantic(
    ed: &EditorState,
    data: &Value,
    ra: &RustAnalyzer,
) -> Vec<(std::ops::Range<usize>, Hl)> {
    let Some(data) = data.as_array() else {
        return Vec::new();
    };
    // The token types and modifiers by index, worked out once (a big file has a million
    // tokens: per-token string work made typing in it slow).
    let bit = |name: &str| {
        ra.token_modifiers
            .iter()
            .position(|m| m == name)
            .map_or(0, |i| 1usize << i)
    };
    let (unsafe_, mutable, static_or_const) = (
        bit("unsafe"),
        bit("mutable"),
        bit("static") | bit("constant"),
    );
    #[derive(Clone, Copy)]
    enum Rule {
        Fixed(Option<Hl>),
        /// function / method: unsafe, or this.
        Callable(Hl),
        /// variable / parameter: mutable; a variable static or constant; else this.
        Binding {
            variable: bool,
            otherwise: Option<Hl>,
        },
        /// keyword: highlighted only when unsafe.
        Keyword,
    }
    let rules: Vec<Rule> = ra
        .token_types
        .iter()
        .map(|ty| match ty.as_str() {
            "function" => Rule::Callable(Hl::Function),
            "method" => Rule::Callable(Hl::Method),
            "macro" => Rule::Fixed(Some(Hl::Macro)),
            "struct" | "enum" | "interface" | "trait" | "typeAlias" | "union" | "class"
            | "type" | "typeParameter" => Rule::Fixed(Some(Hl::Type)),
            "builtinType" => Rule::Fixed(Some(Hl::BuiltinType)),
            "enumMember" | "constParameter" => Rule::Fixed(Some(Hl::Constant)),
            "variable" => Rule::Binding {
                variable: true,
                otherwise: None,
            },
            "parameter" => Rule::Binding {
                variable: false,
                otherwise: Some(Hl::Parameter),
            },
            "property" => Rule::Fixed(Some(Hl::Property)),
            "namespace" => Rule::Fixed(Some(Hl::Namespace)),
            "lifetime" => Rule::Fixed(Some(Hl::Lifetime)),
            "selfKeyword" => Rule::Fixed(Some(Hl::SelfKw)),
            "keyword" => Rule::Keyword,
            "attribute" | "decorator" => Rule::Fixed(Some(Hl::Attribute)),
            _ => Rule::Fixed(None),
        })
        .collect();
    let mut out = Vec::with_capacity(data.len() / 5);
    let (mut line, mut col) = (0usize, 0usize);
    let num = |v: &Value| v.as_u64().unwrap_or(0) as usize;
    for t in data.as_chunks::<5>().0 {
        let (dl, dc, len, ty, mods) = (num(&t[0]), num(&t[1]), num(&t[2]), num(&t[3]), num(&t[4]));
        if dl > 0 {
            line += dl;
            col = dc;
        } else {
            col += dc;
        }
        let hl = match rules.get(ty).copied().unwrap_or(Rule::Fixed(None)) {
            Rule::Fixed(h) => h,
            Rule::Callable(h) => Some(if mods & unsafe_ != 0 { Hl::Unsafe } else { h }),
            Rule::Binding {
                variable,
                otherwise,
            } => {
                if mods & mutable != 0 {
                    Some(Hl::Mutable)
                } else if variable && mods & static_or_const != 0 {
                    Some(Hl::Constant)
                } else {
                    otherwise
                }
            }
            Rule::Keyword => (mods & unsafe_ != 0).then_some(Hl::Unsafe),
        };
        if let Some(hl) = hl {
            let start = ed.core.doc.char_of(Pos { line, col });
            out.push((start..start + len, hl));
        }
    }
    out
}

/// rust-analyzer shows a rustc suggestion as its text after the message: "you might
/// have meant to compare for equality: `=`". Where the suggestion is an insertion (an
/// empty range), that reads as if `=` were the fix, when `=` is to be added (making
/// `==`): say so.
fn readable_suggestion(message: &str, insertion: bool) -> String {
    if insertion
        && let Some(i) = message.rfind(": `")
        && message.ends_with('`')
        && !message[i + 3..message.len() - 1].contains('`')
    {
        return format!(
            "{}: add `{}`",
            &message[..i],
            &message[i + 3..message.len() - 1]
        );
    }
    message.to_owned()
}

/// The Rust files in a folder of generated code (and its folders).
fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_owned()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    out
}

/// When the newest of those files was written.
fn newest(dirs: &[PathBuf]) -> Option<std::time::SystemTime> {
    dirs.iter()
        .flat_map(|d| rust_files(d))
        .filter_map(|f| f.metadata().and_then(|m| m.modified()).ok())
        .max()
}

#[cfg(test)]
mod tests {
    use super::*;
    use perox_editor::syntax::Lang;

    #[test]
    fn a_project_rust_analyzer_couldnt_load_shows_under_problems() {
        let mut lsp = Lsp::new(egui::Context::default());
        let mut docs = Docs::default();
        lsp.start(Path::new("/p"));
        let manifest = PathBuf::from("/p/Cargo.toml");
        let status = |health: &str, message: &str| json!({ "health": health, "quiescent": true, "message": message });
        lsp.notification(
            "experimental/serverStatus",
            &status(
                "error",
                "Failed to load workspaces.\n\ncargo metadata exited with an error",
            ),
            &mut docs,
        );
        let shown = &lsp.diagnostics[&manifest];
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].severity, Severity::Error);
        assert!(
            shown[0]
                .message
                .contains("Failed to load workspaces. cargo metadata")
        );
        assert!(lsp.status.contains("couldn't load the project"));
        // Fixed (the Cargo.toml reloaded): gone again.
        lsp.notification("experimental/serverStatus", &status("ok", ""), &mut docs);
        assert!(!lsp.diagnostics.contains_key(&manifest));
        assert_eq!(lsp.status, "rust-analyzer: ready");
    }

    #[test]
    fn insertion_suggestions_say_add() {
        assert_eq!(
            readable_suggestion("you might have meant to compare for equality: `=`", true),
            "you might have meant to compare for equality: add `=`"
        );
        // A replacement (a range to change) keeps its text; so does a plain message.
        assert_eq!(readable_suggestion("use `x`: `y`", false), "use `x`: `y`");
        assert_eq!(
            readable_suggestion("remove this semicolon", true),
            "remove this semicolon"
        );
    }

    #[test]
    fn one_mistake_is_one_problem() {
        let mut lsp = Lsp::new(egui::Context::default());
        let file = PathBuf::from("/p/src/main.rs");
        let problem = |severity, message: &str| Problem {
            path: file.clone(),
            line: 8,
            col: 14,
            end_line: 8,
            end_col: 25,
            severity,
            message: message.into(),
            source: "rustc".into(),
            raw: Value::Null,
        };
        lsp.diagnostics.insert(
            file.clone(),
            vec![problem(
                Severity::Error,
                "`Room` doesn't implement `std::fmt::Debug`",
            )],
        );
        let built = |level, message: &str, column| perox_build::Diagnostic {
            level,
            message: message.into(),
            file: Some(file.clone()),
            line: 9,
            column,
            end_line: 9,
            end_column: 26,
            rendered: String::new(),
        };
        // cargo's wording differs a little: still the same problem.
        assert!(lsp.already_reports(&built(
            perox_build::Level::Error,
            "`Room` doesn't implement `Debug`",
            15
        )));
        // A warning there, or an error elsewhere, is another.
        assert!(!lsp.already_reports(&built(perox_build::Level::Warning, "unused", 15)));
        assert!(!lsp.already_reports(&built(
            perox_build::Level::Error,
            "`Room` doesn't implement `Debug`",
            3
        )));
    }

    #[test]
    fn converts_a_rust_analyzer_completion_item() {
        let ed = EditorState::new("fn f() {\n    let m = HashMa\n}\n", Lang::Rust);
        let at = ed.core.doc.char_of(Pos { line: 1, col: 18 });
        let item = json!({
            "label": "HashMap",
            "labelDetails": { "detail": " (use std::collections::HashMap)", "description": "HashMap<{unknown}, {unknown}>" },
            "kind": 22,
            "sortText": "ffffffef",
            "filterText": "HashMap",
            "textEdit": { "range": { "start": { "line": 1, "character": 12 }, "end": { "line": 1, "character": 18 } }, "newText": "HashMap" },
            "data": { "imports": [] }
        });
        let it = convert_item(&ed, &item, 3, at, true);
        assert_eq!(it.prefix_len, 6);
        assert_eq!(it.suffix_len, 0);
        assert_eq!(it.kind, Kind::Struct);
        assert!(!it.resolved, "import items need a resolve on accept");
        assert_eq!(it.server_index, 3);
    }

    #[test]
    fn signature_active_parameter() {
        let v = json!({ "signatures": [{ "label": "fn push(&mut self, value: T)", "parameters": [{ "label": [8, 17] }, { "label": [19, 27] }] }], "activeParameter": 1 });
        let s = signature(&v).unwrap();
        assert_eq!(&s.label[s.active.clone().unwrap()], "value: T");
    }

    /// The completion quality benchmark: real rust-analyzer, PeroxIDE's conversion and
    /// ranking; the expected item must be in the top 3. Slow (indexes std), so ignored:
    /// `cargo test -p peroxide completion_benchmark -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn completion_benchmark() {
        use std::time::{Duration, Instant};
        let Some(ra) = perox_build::tools::rust_analyzer() else {
            eprintln!("rust-analyzer not installed; skipping");
            return;
        };
        let fixture = "use std::collections::HashMap;\n\nstruct Point {\n    x: f64,\n    y: f64,\n}\n\nimpl Point {\n    fn norm(&self) -> f64 {\n        (self.x * self.x + self.y * self.y).sqrt()\n    }\n    fn scale(&mut self, k: f64) {\n        self.x *= k;\n        self.y *= k;\n    }\n}\n\nfn main() {\n    let mut v: Vec<i32> = Vec::new();\n    let s = String::from(\"hi\");\n    let mut m: HashMap<String, i32> = HashMap::new();\n    let mut p = Point { x: 1.0, y: 2.0 };\n    let o: Option<i32> = Some(1);\n    CASE\n}\n";
        let cases: &[(&str, &str)] = &[
            ("v.pu", "push"),
            ("v.le", "len"),
            ("v.it", "iter"),
            ("v.sort_u", "sort_unstable"),
            ("s.to_up", "to_uppercase"),
            ("s.as_s", "as_str"),
            ("s.len", "len"),
            ("m.ins", "insert"),
            ("m.get", "get"),
            ("m.cont", "contains_key"),
            ("p.no", "norm"),
            ("p.sc", "scale"),
            ("p.x", "x"),
            ("o.unw", "unwrap"),
            ("o.is_s", "is_some"),
            ("o.ma", "map"),
            ("Vec::wi", "with_capacity"),
            ("String::fr", "from"),
            ("HashMap::ne", "new"),
            ("let q = Opt", "Option"),
            ("pri", "println!"),
            ("let w = ve", "vec!"),
            ("HashSe", "HashSet"),
            ("BTreeM", "BTreeMap"),
            ("Arc", "Arc"),
        ];
        let dir = std::env::temp_dir().join(format!("perox-bench-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"bench\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        )
        .unwrap();
        let file = dir.join("src/main.rs");
        let initial = fixture.replace("CASE", "");
        std::fs::write(&file, &initial).unwrap();
        let (ra, events) = perox_lsp::rust_analyzer::start(
            &ra,
            &dir,
            &perox_build::tools::env(),
            "check",
            None,
            &[],
            || {},
        )
        .unwrap();
        let uri = uri::from_path(&file);
        ra.client.notify("textDocument/didOpen", json!({ "textDocument": { "uri": uri, "languageId": "rust", "version": 0, "text": initial } }));
        let wait = |id: i64| -> Value {
            let deadline = Instant::now() + Duration::from_secs(60);
            while Instant::now() < deadline {
                if let Ok(Event::Response { id: got, result }) =
                    events.recv_timeout(Duration::from_millis(100))
                    && got == id
                {
                    return result.unwrap_or(Value::Null);
                }
            }
            Value::Null
        };
        let mut version = 0;
        let mut failures = Vec::new();
        let mut times = Vec::new();
        for (typed, want) in cases {
            let text = fixture.replace("CASE", typed);
            let mut ed = EditorState::new(&text, Lang::Rust);
            let line = fixture.lines().position(|l| l.contains("CASE")).unwrap();
            let col = text.lines().nth(line).unwrap().chars().count();
            let at = ed.core.doc.char_of(Pos { line, col });
            ed.core.set_cursor(at, false);
            let mut top: Vec<String>;
            // Auto-import items appear once std is indexed: retry for a while.
            let deadline = Instant::now() + Duration::from_secs(120);
            loop {
                version += 1;
                ra.client.notify("textDocument/didChange", json!({ "textDocument": { "uri": uri, "version": version }, "contentChanges": [{ "text": text }] }));
                let sent = Instant::now();
                let id = ra.client.request("textDocument/completion", json!({
                    "textDocument": { "uri": uri }, "position": { "line": line, "character": col }, "context": { "triggerKind": 1 }
                }));
                let v = wait(id);
                times.push(sent.elapsed().as_secs_f32() * 1000.0);
                let items = v["items"]
                    .as_array()
                    .or(v.as_array())
                    .cloned()
                    .unwrap_or_default();
                let converted: Vec<Item> = items
                    .iter()
                    .enumerate()
                    .map(|(i, it)| convert_item(&ed, it, i, at, true))
                    .collect();
                let (_, word) = ed.core.word_before_cursor();
                let mut popup = Popup::new(converted, at, false);
                popup.filter(&word, &Recency::default());
                top = popup
                    .shown
                    .iter()
                    .take(3)
                    .map(|i| popup.items[*i].label.clone())
                    .collect();
                // Compare the name part of labels like `push(…)`, `vec![…]`, `HashSet (use …)`.
                let hit = top
                    .iter()
                    .any(|l| l.split(['(', '[', ' ']).next() == Some(*want));
                if hit || Instant::now() > deadline {
                    if !hit {
                        failures.push(format!("{typed:>12} → want {want}, top 3: {top:?}"));
                    }
                    break;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            eprintln!("{typed:>12}  {:<14} {top:?}", want);
        }
        times.sort_by(f32::total_cmp);
        eprintln!(
            "\n{}/{} in the top 3; completion median {:.0} ms, p90 {:.0} ms",
            cases.len() - failures.len(),
            cases.len(),
            times[times.len() / 2],
            times[times.len() * 9 / 10]
        );
        ra.client.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            failures.is_empty(),
            "not in the top 3:\n{}",
            failures.join("\n")
        );
    }

    #[test]
    fn utf16_columns() {
        assert_eq!(utf16_to_col("a😀b", 3), 2);
        assert_eq!(utf16_to_col("abc", 9), 3);
    }
}

/// A form's error in cargo's build output: `error: app@0.1.0: /p/ui/x.slint:2: message`
/// (the package part is optional) as (file, line from 1, message).
fn slint_error(line: &str) -> Option<(String, usize, String)> {
    let rest = line.trim().strip_prefix("error: ")?;
    let rest = match rest.split_once(": ") {
        Some((pkg, after)) if pkg.contains('@') && !pkg.contains('/') && !pkg.contains('\\') => {
            after
        }
        _ => rest,
    };
    let i = rest.find(".slint:")?;
    let file = rest[..i + 6].to_owned();
    let (num, message) = rest[i + 7..].split_once(": ")?;
    Some((file, num.trim().parse().ok()?, message.trim().to_owned()))
}

#[cfg(test)]
mod slint_error_tests {
    use super::slint_error;

    #[test]
    fn a_forms_error_in_the_build_output_is_found() {
        assert_eq!(
            slint_error(
                "error: barista@0.1.0: /w/barista/ui/main_window.slint:269: 'clicked' is not a callback in HorizontalLayout"
            ),
            Some((
                "/w/barista/ui/main_window.slint".into(),
                269,
                "'clicked' is not a callback in HorizontalLayout".into()
            ))
        );
        assert_eq!(
            slint_error(r"error: app@0.1.0: C:\w\app\ui\x.slint:2: Parse error"),
            Some((r"C:\w\app\ui\x.slint".into(), 2, "Parse error".into()))
        );
        assert_eq!(slint_error("error: build script logged errors"), None);
        assert_eq!(
            slint_error("warning: Cargo.toml: file found in multiple targets"),
            None
        );
    }
}
