//! The app's commands and the state they act on. Every menu item, shortcut,
//! palette entry, settings control and agent call runs one of these.

use std::collections::VecDeque;

use perox_core::{Access, CommandBus, CommandError, CommandSpec, Invocation};
use serde_json::{Value, json};

use eframe::egui;
use perox_editor::completion::Recency;
use perox_project::{Node, Project};

use crate::docs::{DocId, Docs};
use crate::ide::{BuildState, LayoutRequest};
use crate::lsp::Lsp;
use crate::mcp_host::McpController;
use crate::settings::{ConnectFrom, Settings};

/// Everything the commands can change.
#[derive(Debug)]
pub struct AppState {
    pub settings: Settings,
    pub mcp: McpController,
    pub activity: Activity,
    pub status: String,
    pub quit_requested: bool,
    pub show_about: bool,
    /// Frame timings (View → Performance Overlay, `perf.stats`).
    pub perf: crate::perf::Perf,
    pub show_settings: bool,
    pub show_palette: bool,
    /// File › Open from GitHub's dialog is showing.
    pub show_clone_dialog: bool,
    /// A repository being cloned (github.rs), and how the last clone ended.
    pub cloning: Option<crate::github::Cloning>,
    pub cloned: Option<crate::github::Outcome>,
    /// Open the palette in this mode on the next frame.
    pub palette_request: Option<crate::palette::Mode>,
    pub reset_layout: bool,
    /// Project files (relative), for quick open.
    pub files: Vec<std::path::PathBuf>,
    /// Results of the last Find References: (path, 1-based line, column, line text).
    pub references: Vec<(std::path::PathBuf, usize, usize, String)>,
    /// The quick-fix menu: document and (title, action).
    pub code_actions: Option<(DocId, Vec<(String, Value)>)>,
    /// The rename prompt's text while it's open.
    pub rename: Option<String>,
    /// Keeps macOS from napping the IDE once an agent has called it (recorder.rs).
    pub agent_awake: Option<crate::recorder::Awake>,
    /// A save that didn't happen because the file changed on disk: the window asks
    /// whether to overwrite that change or reload.
    pub save_conflict: Option<DocId>,
    pub watcher: Option<crate::watcher::Watcher>,
    pub terminal: Option<perox_terminal::Terminal>,
    pub git: crate::git::Git,
    pub devices: crate::devices::Devices,
    /// The Source Control panel's commit message.
    pub commit_message: String,
    /// (document version, git refresh count) the gutter marks were computed for.
    pub marks_for: std::collections::HashMap<DocId, (i32, u64)>,
    pub git_generation: u64,
    pub project: Option<Project>,
    /// The Explorer's file tree.
    pub tree: Option<Node>,
    pub docs: Docs,
    pub active_doc: Option<DocId>,
    pub lsp: Lsp,
    pub build: BuildState,
    pub debug: crate::debug::Debug,
    pub recency: Recency,
    pub layout_requests: Vec<LayoutRequest>,
    pub open_dialog_requested: bool,
    /// File › Open Sample…: the window listing the samples.
    pub samples_window: bool,
    /// Export Package: ask where to save this file (desktops; Android has ExportActivity).
    pub export_requested: Option<std::path::PathBuf>,
    /// The App Details window: the app's folder, the details being edited, and why the
    /// last save didn't happen.
    pub properties: Option<crate::app_properties::Page>,
    /// App Properties' Choose… was pressed: the app opens its picker.
    pub icon_pick_requested: bool,
    pub new_dialog_requested: bool,
    /// Tools › Set Up: what building needs, and whether it's there.
    pub setup: crate::setup_ui::Setup,
    /// record.start / demo.*: recording the IDE for tutorials.
    pub recorder: crate::recorder::Recorder,
    /// demo.new_app: show the New App picker with this template picked.
    pub show_new_app: Option<usize>,
    /// The folder the terminal's shell started in.
    pub terminal_cwd: Option<std::path::PathBuf>,
    /// File > New Window… / New Dialog…: ask where to save it.
    pub new_form_requested: Option<crate::templates::FormKind>,
    /// File > New File…: ask where to save it.
    pub new_file_requested: bool,
    /// New Inherited Form…: the forms to pick a base from, while the picker is open.
    pub inherit_picker: Option<Vec<(String, std::path::PathBuf)>>,
    /// An Edit menu item to carry out on the next frame (see edit.rs).
    pub edit_request: Option<&'static str>,
    pub ctx: egui::Context,
}

impl AppState {
    pub fn new(settings: Settings, mcp: McpController, ctx: egui::Context) -> Self {
        Self {
            project: None,
            tree: None,
            docs: Docs::default(),
            active_doc: None,
            lsp: {
                let mut lsp = Lsp::new(ctx.clone());
                lsp.check_command = if settings.plain_check_on_save {
                    "check"
                } else {
                    "clippy"
                };
                lsp.full_analysis = settings.full_analysis;
                lsp
            },
            build: BuildState::default(),
            perf: Default::default(),
            debug: Default::default(),
            recency: Recency::default(),
            layout_requests: Vec::new(),
            open_dialog_requested: false,
            new_dialog_requested: false,
            setup: Default::default(),
            recorder: Default::default(),
            show_new_app: None,
            terminal_cwd: None,
            new_form_requested: None,
            new_file_requested: false,
            inherit_picker: None,
            edit_request: None,
            ctx,
            settings,
            mcp,
            activity: Activity::default(),
            status: "Ready".into(),
            quit_requested: false,
            show_about: false,
            show_settings: false,
            show_palette: false,
            show_clone_dialog: false,
            cloning: None,
            cloned: None,
            palette_request: None,
            reset_layout: false,
            files: Vec::new(),
            references: Vec::new(),
            code_actions: None,
            rename: None,
            save_conflict: None,
            agent_awake: None,
            properties: None,
            icon_pick_requested: false,
            samples_window: false,
            export_requested: None,
            watcher: None,
            terminal: None,
            git: Default::default(),
            devices: Default::default(),
            commit_message: String::new(),
            marks_for: Default::default(),
            git_generation: 0,
        }
    }
}

impl AppState {
    /// Remembers the open project's open files, for next time.
    pub fn save_session(&mut self) {
        let Some(root) = self.project.as_ref().map(|p| p.root.clone()) else {
            return;
        };
        let open: Vec<_> = self
            .docs
            .list
            .iter()
            .filter(|d| d.path.starts_with(&root))
            .map(|d| d.path.clone())
            .collect();
        let active = self
            .active_doc
            .and_then(|id| self.docs.get(id))
            .map(|d| d.path.clone());
        self.settings.sessions.insert(
            root,
            crate::settings::Session {
                open,
                active,
                breakpoints: self.debug.breakpoints.clone(),
            },
        );
        self.settings.save();
    }

    /// Acts on files changed by other programs.
    pub fn apply_disk_changes(&mut self) {
        let Some(root) = self.project.as_ref().map(|p| p.root.clone()) else {
            return;
        };
        let Some(changes) = self.watcher.as_mut().and_then(|w| w.poll(&root)) else {
            return;
        };
        for path in &changes.files {
            self.take_disk_change(path);
        }
        if changes.structure {
            self.refresh_tree();
        }
        self.git.refresh(&self.ctx);
    }

    /// Brings an open file up to date with the disk when another program changed it:
    /// reloads it, unless it has unsaved edits here (those are kept, and the status
    /// says so). Returns true when another program's change was left out for them.
    pub fn take_disk_change(&mut self, path: &std::path::Path) -> bool {
        let Some(id) = self.docs.by_path(path) else {
            return false;
        };
        let Ok(disk) = std::fs::read_to_string(path) else {
            return false;
        };
        let Some(doc) = self.docs.get_mut(id) else {
            return false;
        };
        if doc.editor.core.text() == disk {
            // Our own save, or no real change: what's on disk is what's shown.
            doc.on_disk = crate::docs::content_hash(disk.as_bytes());
            return false;
        }
        if crate::docs::content_hash(disk.as_bytes()) == doc.on_disk {
            // The same as when it was read or saved here (another program only
            // looked at it, or touched it): not a change.
            return false;
        }
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        if doc.is_dirty() {
            self.status =
                format!("{name} changed on disk; your unsaved edits are kept. Save to overwrite.");
            return true;
        }
        doc.editor.set_text(&disk);
        doc.editor.core.doc.mark_saved();
        doc.on_disk = crate::docs::content_hash(disk.as_bytes());
        let edits = doc.editor.take_lsp_edits();
        self.lsp.did_change(id, &self.docs, &edits);
        self.status = format!("Reloaded {name} (changed on disk)");
        false
    }

    /// Takes finished git refreshes and keeps every open file's gutter marks current.
    pub fn update_git(&mut self) {
        if std::mem::take(&mut self.git.stale) {
            self.git.refresh(&self.ctx);
        }
        if self.git.poll() {
            self.git_generation += 1;
        }
        if self.git.root.is_none() {
            return;
        }
        let ids: Vec<DocId> = self.docs.list.iter().map(|d| d.id).collect();
        for id in ids {
            let Some(doc) = self.docs.get(id) else {
                continue;
            };
            let key = (doc.editor.core.doc.version(), self.git_generation);
            if self.marks_for.get(&id) == Some(&key) {
                continue;
            }
            let path = doc.path.clone();
            let current = doc.editor.core.text();
            let untracked = self.git.state_of(&path) == Some(crate::git::FileState::Untracked);
            let marks = match self.git.base(&path) {
                Some(base) => crate::git::line_marks(base, &current),
                None if untracked => (0..current.lines().count())
                    .map(|l| (l, perox_editor::LineMark::Added))
                    .collect(),
                None => Vec::new(),
            };
            if let Some(doc) = self.docs.get_mut(id) {
                doc.editor.deco.line_marks = marks;
            }
            self.marks_for.insert(id, key);
        }
    }

    /// Re-reads the Explorer tree (after files are added or removed).
    pub fn refresh_tree(&mut self) {
        if let Some(p) = &self.project {
            self.tree = Some(p.file_tree(20_000));
            self.files = p.files(50_000);
        }
    }
}

/// The recent-activity list shown in the Activity panel.
#[derive(Debug, Default)]
pub struct Activity {
    entries: VecDeque<ActivityEntry>,
}

#[derive(Debug, Clone)]
pub struct ActivityEntry {
    pub time: String,
    pub agent: bool,
    pub text: String,
}

impl Activity {
    const MAX: usize = 500;

    pub fn push(&mut self, agent: bool, text: String) {
        if self.entries.len() == Self::MAX {
            self.entries.pop_front();
        }
        let time = chrono::Local::now().format("%H:%M:%S").to_string();
        self.entries.push_back(ActivityEntry { time, agent, text });
    }

    pub fn iter(&self) -> std::collections::vec_deque::Iter<'_, ActivityEntry> {
        self.entries.iter()
    }
}

type Handler = fn(&mut AppState, &Invocation) -> Result<Value, CommandError>;

/// "ready", or why the toolchain can't be used yet (Android unpacks it after an update).
fn toolchain_state() -> String {
    #[cfg(target_os = "android")]
    if let Some(why) = crate::android::bundle_not_ready() {
        return why;
    }
    "ready".into()
}

pub fn register(bus: &mut CommandBus<AppState>) {
    let commands: [(CommandSpec, Handler); 18] = [
        (
            CommandSpec::new("app.info", "About This IDE", Access::Read)
                .description("Name and version of the running PeroxIDE, whether a project is open, and whether its toolchain is ready (on Android it's unpacked once after installing or updating; until then builds wait)."),
            |s, _| {
                Ok(json!({
                    "name": "PeroxIDE",
                    "version": env!("PEROX_VERSION"),
                    "project": s.project.as_ref().map(|p| p.root.display().to_string()),
                    "toolchain": toolchain_state(),
                }))
            },
        ),
        (
            CommandSpec::new("app.platform", "Platform Facts", Access::Read)
                .description("How this system does the basics the IDE and its apps depend on: the OS (macos, windows, linux, android), the executable suffix, the shell commands run in, how commands are chained, the shortcut modifier (Cmd or Ctrl), whether there are native file dialogs, whether the executable bit and read-only files matter, and whether file names ignore case.")
                .params(json!({ "type": "object", "properties": {} })),
            |_, _| {
                let facts: serde_json::Map<String, Value> = perox_platform::facts()
                    .into_iter()
                    .map(|(k, v)| {
                        let v = match v.as_str() {
                            "true" => Value::Bool(true),
                            "false" => Value::Bool(false),
                            _ => Value::String(v),
                        };
                        (k.to_owned(), v)
                    })
                    .collect();
                Ok(Value::Object(facts))
            },
        ),
        (
            CommandSpec::new("status.show_message", "Show Status Message", Access::Edit)
                .description("Shows a short message in the IDE's status bar, where the user can see it.")
                .params(json!({ "type": "object", "required": ["text"], "properties": {
                    "text": { "type": "string", "description": "The message, one line." }
                }})),
            |s, inv| {
                s.status = inv.str_arg("text")?.lines().next().unwrap_or("").to_owned();
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("activity.recent", "Recent Activity", Access::Read)
                .description("The most recent entries of the IDE's Activity panel, newest last: commands run by the user and by agents.")
                .params(json!({ "type": "object", "properties": {
                    "limit": { "description": "How many entries, newest first", "type": "integer", "minimum": 1, "maximum": 500, "default": 50 }
                }})),
            |s, inv| {
                let limit = inv.args.get("limit").and_then(Value::as_u64).unwrap_or(50) as usize;
                let entries: Vec<Value> = s
                    .activity
                    .iter()
                    .rev()
                    .take(limit)
                    .rev()
                    .map(|e| json!({ "time": e.time, "by": if e.agent { "agent" } else { "user" }, "text": e.text }))
                    .collect();
                Ok(json!(entries))
            },
        ),
        (
            CommandSpec::new("view.screenshot", "Screenshot of the IDE", Access::Read)
                .description("Saves a PNG of the IDE window and returns its path, so you can look at what's on screen. The file is written with the next frame the window draws, a moment after the call; wait for it before reading. A window that isn't being drawn (the screen locked, the window hidden) writes nothing until it's drawn again.")
                .params(json!({ "type": "object", "properties": {
                    "path": { "type": "string", "description": "Where to save; default: a temporary file." }
                }})),
            |s, inv| {
                let path = match inv.args.get("path").and_then(Value::as_str) {
                    Some(p) => std::path::PathBuf::from(p),
                    // To the millisecond, and numbered: two in one second were one file.
                    None => {
                        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        std::env::temp_dir().join(format!(
                            "peroxide-screenshot-{}-{n}.png",
                            chrono::Local::now().format("%Y%m%d-%H%M%S%.3f")
                        ))
                    }
                };
                let target = path.clone();
                let save = egui::ScreenshotCallback::new(move |img| {
                    let [w, h] = img.size;
                    let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                    if let Some(png) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                        let _ = png.save(&target);
                    }
                });
                s.ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(save));
                s.ctx.request_repaint();
                Ok(json!({ "path": path }))
            },
        ),
        (
            CommandSpec::new("app.quit", "Quit PeroxIDE", Access::Execute).ui_only(),
            |s, _| {
                s.quit_requested = true;
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("help.about", "About PeroxIDE", Access::Read).ui_only(),
            |s, _| {
                s.show_about = true;
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("app.settings", "Settings…", Access::Read).ui_only(),
            |s, _| {
                s.show_settings = true;
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("view.command_palette", "Command Palette…", Access::Read).ui_only(),
            |s, _| {
                s.palette_request = Some(crate::palette::Mode::Commands);
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("view.quick_open", "Go to File…", Access::Read).ui_only(),
            |s, _| {
                s.palette_request = Some(crate::palette::Mode::Files);
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("editor.goto_line_prompt", "Go to Line…", Access::Read).ui_only(),
            |s, _| {
                s.palette_request = Some(crate::palette::Mode::Line);
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("view.reset_layout", "Reset Layout", Access::Edit).ui_only(),
            |s, _| {
                s.reset_layout = true;
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("mcp.toggle", "Turn MCP Server On or Off", Access::Execute).ui_only(),
            |s, _| {
                if s.mcp.is_on() {
                    s.mcp.stop();
                    s.status = "MCP server off".into();
                } else {
                    s.mcp.start(&s.settings.mcp);
                    s.status = match &s.mcp.error {
                        Some(e) => e.clone(),
                        None => format!("MCP server listening on port {}", s.settings.mcp.port),
                    };
                }
                Ok(json!(s.mcp.is_on()))
            },
        ),
        (
            CommandSpec::new("mcp.set_connect_from", "MCP: Connect From", Access::Execute)
                .ui_only()
                .params(json!({ "type": "object", "required": ["value"], "properties": {
                    "value": { "enum": ["this_computer", "another_device"] }
                }})),
            |s, inv| {
                s.settings.mcp.connect_from = match inv.str_arg("value")? {
                    "this_computer" => ConnectFrom::ThisComputer,
                    "another_device" => ConnectFrom::AnotherDevice,
                    _ => return Err(CommandError::InvalidArgs("`value` must be this_computer or another_device".into())),
                };
                save_and_restart(s)
            },
        ),
        (
            CommandSpec::new("mcp.set_port", "MCP: Set Port", Access::Execute)
                .ui_only()
                .params(json!({ "type": "object", "required": ["port"], "properties": {
                    "port": { "type": "integer", "minimum": 1024, "maximum": 65535 }
                }})),
            |s, inv| {
                let port = inv
                    .args
                    .get("port")
                    .and_then(Value::as_u64)
                    .filter(|p| (1024..=65535).contains(p))
                    .ok_or_else(|| CommandError::InvalidArgs("`port` must be 1024 to 65535".into()))?;
                s.settings.mcp.port = port as u16;
                save_and_restart(s)
            },
        ),
        (
            CommandSpec::new("mcp.new_token", "MCP: New Access Token", Access::Execute).ui_only(),
            |s, _| {
                s.settings.mcp.token = perox_mcp::generate_token();
                s.status = "New MCP token: copy the Claude Code command again".into();
                save_and_restart(s)
            },
        ),
        (
            CommandSpec::new("mcp.set_start_on_launch", "MCP: Turn On When PeroxIDE Starts", Access::Execute)
                .ui_only()
                .params(json!({ "type": "object", "required": ["value"], "properties": {
                    "value": { "type": "boolean" }
                }})),
            |s, inv| {
                s.settings.mcp.start_on_launch = inv
                    .bool_arg("value")?
                    .ok_or_else(|| CommandError::InvalidArgs("`value` is required".into()))?;
                s.settings.save();
                Ok(Value::Null)
            },
        ),
        (
            CommandSpec::new("mcp.set_access", "MCP: What Agents May Do", Access::Execute)
                .ui_only()
                .params(json!({ "type": "object", "required": ["value"], "properties": {
                    "value": { "enum": ["read", "edit", "execute"] }
                }})),
            |s, inv| {
                s.settings.mcp.max_access = match inv.str_arg("value")? {
                    "read" => Access::Read,
                    "edit" => Access::Edit,
                    "execute" => Access::Execute,
                    _ => return Err(CommandError::InvalidArgs("`value` must be read, edit or execute".into())),
                };
                save_and_restart(s)
            },
        ),
    ];
    for (spec, handler) in commands {
        bus.register(spec, handler)
            .expect("app command ids are valid and unique");
    }
}

fn save_and_restart(s: &mut AppState) -> Result<Value, CommandError> {
    s.settings.save();
    let was_on = s.mcp.is_on();
    s.mcp.restart_if_on(&s.settings.mcp);
    if was_on && !s.mcp.is_on() {
        let why = s
            .mcp
            .error
            .clone()
            .unwrap_or_else(|| "the MCP server stopped".into());
        s.status = why.clone();
        return Err(CommandError::Failed(why));
    }
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use perox_core::Origin;

    fn setup() -> (CommandBus<AppState>, AppState) {
        let mut bus = CommandBus::new();
        register(&mut bus);
        let ctx = eframe::egui::Context::default();
        let (mcp, _rx) = McpController::new(Vec::new(), ctx.clone());
        (bus, AppState::new(Settings::default(), mcp, ctx))
    }

    #[test]
    fn agents_see_only_the_safe_commands() {
        let (bus, _) = setup();
        let ids: Vec<_> = bus.agent_specs(Access::Execute).map(|c| c.id).collect();
        assert_eq!(
            ids,
            [
                "activity.recent",
                "app.info",
                "app.platform",
                "status.show_message",
                "view.screenshot"
            ]
        );
    }

    #[test]
    fn status_message_and_activity() {
        let (bus, mut s) = setup();
        let agent = Origin::Agent {
            max_access: Access::Edit,
        };
        bus.execute(
            &mut s,
            "status.show_message",
            json!({"text": "hello\nignored"}),
            agent,
        )
        .unwrap();
        assert_eq!(s.status, "hello");
        s.activity.push(true, "one".into());
        s.activity.push(false, "two".into());
        let recent = bus
            .execute(&mut s, "activity.recent", json!({"limit": 1}), agent)
            .unwrap();
        assert_eq!(recent[0]["text"], "two");
        assert_eq!(recent[0]["by"], "user");
    }

    #[test]
    fn mcp_settings_validate() {
        let (bus, mut s) = setup();
        assert!(
            bus.execute(&mut s, "mcp.set_port", json!({"port": 80}), Origin::User)
                .is_err()
        );
        assert!(
            bus.execute(
                &mut s,
                "mcp.set_access",
                json!({"value": "root"}),
                Origin::User
            )
            .is_err()
        );
    }
}
