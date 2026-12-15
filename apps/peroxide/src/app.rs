//! The main window. One frame: answers from agents, rust-analyzer and cargo come in;
//! menus, toolbar, panes and shortcuts collect commands; everything runs through
//! `PeroxApp::run`, which logs it to Activity.

use crate::file_browser::{Kind, Request};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use eframe::egui;
use perox_core::{CommandBus, CommandError, Origin};
use serde_json::{Value, json};

use crate::commands::{self, AppState};
use crate::icons;
use crate::ide::{self, LayoutRequest};
use crate::keymap;
use crate::layout::{self, Pane, PaneUi};
use crate::lsp::Effect;
use crate::mcp_host::{Call, McpController};

/// How long a form's designer may be out of sight before its preview is freed.
const HIDDEN_FORM_RELEASE: std::time::Duration = std::time::Duration::from_secs(5);
use crate::mcp_page::{self, McpPage};
use crate::palette::Palette;
use crate::settings::Settings;
use perox_icons::Icon;

pub struct PeroxApp {
    /// PeroxIDE's own Open/Save window (Android), and what to do with its answer.
    browser: Option<(crate::file_browser::Browser, Picked)>,
    /// Showing "save before quitting?"; set when quitting with unsaved changes.
    quit_prompt: bool,
    /// The user chose to quit; don't ask again.
    quitting: bool,
    bus: CommandBus<AppState>,
    state: AppState,
    calls: Receiver<Call>,
    tree: egui_tiles::Tree<Pane>,
    /// Whether the layout was fitted to a narrow window yet (layout::fit_narrow): once,
    /// at the first frame that knows the window's size.
    fitted_narrow: bool,
    palette: Palette,
    mcp_page: McpPage,
    /// The opening animation, while it plays.
    intro: Option<crate::intro::Intro>,
    /// The icon, for the About box.
    about_icon: Option<egui::TextureHandle>,
    /// Where the Edit menu sends its keys.
    edit_target: crate::edit::Target,
    /// File › New App…: the template picked, while the picker is open.
    new_app: Option<usize>,
    /// File › Open from GitHub's fields, while its dialog is open.
    clone_form: Option<CloneForm>,
}

impl PeroxApp {
    /// `open`: a project folder (or file) to open at start, from the command line.
    pub fn new(ctx: &egui::Context, open: Option<std::path::PathBuf>) -> Self {
        egui_extras::install_image_loaders(ctx);
        // Builds left by earlier versions go (on Android, within the 8 GB limit).
        crate::build_cache::tidy_in_background();
        let mut bus = CommandBus::new();
        commands::register(&mut bus);
        ide::register(&mut bus);
        crate::edit::register(&mut bus);
        crate::github::register(&mut bus);
        crate::testing::register(&mut bus);
        crate::debug::register(&mut bus);
        crate::git::register(&mut bus);
        crate::devices::register(&mut bus);
        let (mcp, calls) = McpController::new(bus.specs().cloned().collect(), ctx.clone());
        let mut state = AppState::new(Settings::load(), mcp, ctx.clone());
        ctx.set_theme(state.settings.theme.preference());
        for name in &state.settings.collapsed {
            perox_designer::sidebar::set_collapsed(ctx, name, true);
        }
        if state.settings.mcp.start_on_launch {
            state.mcp.start(&state.settings.mcp);
            let note = match &state.mcp.error {
                Some(e) => e.clone(),
                None => format!("MCP server listening on port {}", state.settings.mcp.port),
            };
            state.activity.push(false, note.clone());
            state.status = note;
        }
        let mut app = Self {
            quit_prompt: false,
            quitting: false,
            bus,
            state,
            calls,
            tree: layout::default_tree(),
            fitted_narrow: false,
            palette: Palette::default(),
            mcp_page: McpPage::default(),
            intro: None,
            about_icon: None,
            edit_target: Default::default(),
            new_app: None,
            clone_form: None,
            browser: None,
        };
        // What building needs: checked in the background; Set Up opens if something
        // required is missing.
        // On Android the checks wait for the toolchain to be unpacked (android.rs).
        #[cfg(not(target_os = "android"))]
        app.state.setup.start(ctx);
        if !app.state.settings.skip_intro && std::env::var_os("PEROXIDE_NO_INTRO").is_none() {
            app.intro = Some(crate::intro::Intro::new(ctx, 560.0));
        }
        if let Some(path) = open {
            app.run_user("project.open", json!({ "path": path }));
            if path.is_file() {
                app.run_user("file.open", json!({ "path": path }));
            }
        }
        app
    }

    /// Runs a command and records it in the Activity panel.
    fn run(&mut self, id: &str, args: Value, origin: Origin) -> Result<Value, CommandError> {
        let agent = matches!(origin, Origin::Agent { .. });
        let result = self.bus.execute(&mut self.state, id, args, origin);
        let title = self.bus.spec(id).map_or(id, |s| s.title);
        let entry = match (&result, agent) {
            (Ok(_), false) => title.to_owned(),
            (Ok(_), true) => format!("{id}: ok"),
            (Err(e), _) => format!("{id} failed: {e}"),
        };
        self.state.activity.push(agent, entry);
        if agent && self.state.agent_awake.is_none() {
            self.state.agent_awake = Some(crate::recorder::keep_awake_for_agents());
        }
        if let (Err(e), false) = (&result, agent) {
            self.state.status = e.to_string();
        }
        result
    }

    fn run_user(&mut self, id: &str, args: Value) {
        let _ = self.run(id, args, Origin::User);
    }

    /// Acts on something rust-analyzer answered.
    fn effect(&mut self, effect: Effect) {
        match effect {
            Effect::Open { path, line, col } => {
                self.run_user(
                    "file.open",
                    json!({ "path": path, "line": line + 1, "column": col + 1 }),
                );
            }
            Effect::References(locs) => {
                let s = &mut self.state;
                s.references = locs
                    .into_iter()
                    .map(|l| {
                        let text = match s.docs.by_path(&l.path).and_then(|id| s.docs.get(id)) {
                            Some(d) => d.editor.core.doc.line_text(l.line),
                            None => std::fs::read_to_string(&l.path)
                                .ok()
                                .and_then(|t| t.lines().nth(l.line).map(str::to_owned))
                                .unwrap_or_default(),
                        };
                        (l.path, l.line + 1, l.col + 1, text)
                    })
                    .collect();
                s.status = format!("{} reference(s)", s.references.len());
                s.layout_requests.push(LayoutRequest::ShowReferences);
            }
            Effect::CodeActions { doc, items } => self.state.code_actions = Some((doc, items)),
            Effect::WorkspaceEdit(edit) => {
                let n = ide::apply_workspace_edit(&mut self.state, &edit);
                self.state.status = format!("Changed {n} file(s). Save to keep the changes.");
            }
            Effect::Save(doc) => match self.state.docs.save(doc) {
                Ok(path) => {
                    self.state.lsp.did_save(doc, &self.state.docs);
                    self.state.status = format!("Formatted and saved {}", path.display());
                }
                // Not silently: a failed save (a full disk) or a change on disk.
                Err(e) => {
                    if e.contains(crate::docs::CHANGED_ON_DISK) {
                        self.state.save_conflict = Some(doc);
                    }
                    self.state.status = e;
                }
            },
            Effect::Message(m) => self.state.status = m,
        }
    }

    /// A save that didn't happen because the file changed on disk meanwhile: overwrite
    /// that change, reload (dropping the edits here), or leave it.
    fn save_conflict_prompt(&mut self, ctx: &egui::Context) {
        let Some(id) = self.state.save_conflict else {
            return;
        };
        let Some(name) = self.state.docs.get(id).map(|d| {
            d.path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        }) else {
            self.state.save_conflict = None;
            return;
        };
        let mut choice = None;
        egui::Modal::new(egui::Id::unique("save_conflict")).show(ctx, |ui| {
            ui.heading(format!("{name} changed on disk"));
            ui.label(
                "Another program or window changed it since you opened or last saved it here. \
                 Saving now would replace that change with yours.",
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Save Mine Anyway").clicked() {
                    choice = Some(0);
                }
                if ui.button("Reload (Discard Mine)").clicked() {
                    choice = Some(1);
                }
                if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    choice = Some(2);
                }
            });
        });
        match choice {
            Some(0) => {
                self.state.save_conflict = None;
                match self.state.docs.save_over(id) {
                    Ok(_) => {
                        self.state.lsp.did_save(id, &self.state.docs);
                        self.state.status = format!("Saved {name} over the change on disk");
                    }
                    Err(e) => self.state.status = e,
                }
            }
            Some(1) => {
                self.state.save_conflict = None;
                match self.state.docs.reload(id) {
                    Ok(()) => {
                        if let Some(d) = self.state.docs.get_mut(id) {
                            let edits = d.editor.take_lsp_edits();
                            self.state.lsp.did_change(id, &self.state.docs, &edits);
                        }
                        self.state.status = format!("Reloaded {name} from disk");
                    }
                    Err(e) => self.state.status = e,
                }
            }
            Some(_) => self.state.save_conflict = None,
            None => {}
        }
    }

    /// Quitting (menu, ⌘Q or the window's close button) asks first if there are unsaved changes.
    fn handle_quit(&mut self, ctx: &egui::Context) {
        // Asked to end from outside (SIGTERM): no one to ask, so no question; the same
        // tidying up as a quit.
        if TERMINATE.load(std::sync::atomic::Ordering::SeqCst) && !self.quitting {
            self.quitting = true;
            self.quit_prompt = false;
        }
        let close_button = ctx.input(|i| i.viewport().close_requested());
        let asked = std::mem::take(&mut self.state.quit_requested) || close_button;
        let dirty: Vec<String> = self
            .state
            .docs
            .list
            .iter()
            .filter(|d| d.is_dirty())
            .map(|d| {
                d.path
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
            })
            .collect();
        if asked && !self.quitting {
            if dirty.is_empty() {
                self.quitting = true;
            } else {
                self.quit_prompt = true;
                if close_button {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
            }
        }
        if self.quit_prompt {
            let mut choice = None;
            egui::Modal::new(egui::Id::unique("quit_prompt")).show(ctx, |ui| {
                ui.heading("Save changes before quitting?");
                ui.label(format!("Unsaved: {}", dirty.join(", ")));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Save All and Quit").clicked() {
                        choice = Some(0);
                    }
                    if ui.button("Don't Save").clicked() {
                        choice = Some(1);
                    }
                    if ui.button("Cancel").clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        choice = Some(2);
                    }
                });
            });
            match choice {
                Some(0) => {
                    self.run_user("file.save_all", json!({}));
                    self.quit_prompt = false;
                    self.quitting = self.state.docs.list.iter().all(|d| !d.is_dirty());
                }
                Some(1) => {
                    self.quit_prompt = false;
                    self.quitting = true;
                }
                Some(_) => self.quit_prompt = false,
                None => {}
            }
        }
        if self.quitting {
            self.state.save_session();
            self.state.lsp.stop();
            // The program it's running (an app's window, a console program) goes too:
            // left running, nothing could stop it any more.
            if let Some(job) = self.state.build.job.as_mut() {
                job.stop();
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// The rename prompt and the quick-fix menu.
    fn editor_dialogs(&mut self, ctx: &egui::Context) -> Vec<(&'static str, Value)> {
        let mut out = Vec::new();
        if let Some(name) = &mut self.state.rename {
            let mut open = true;
            let mut submit = false;
            egui::Window::new("Rename Symbol")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_TOP, [0.0, 80.0])
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.label("New name:");
                    let r = ui.add(egui::TextEdit::singleline(name).desired_width(320.0));
                    r.request_focus();
                    submit = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.weak("Enter renames everywhere it's used. Esc cancels.");
                });
            if submit {
                out.push(("editor.rename", json!({ "new_name": name.clone() })));
                self.state.rename = None;
            } else if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.state.rename = None;
            }
        }
        if let Some((_, items)) = &self.state.code_actions {
            let mut open = true;
            let mut pick = None;
            egui::Window::new("Quick Fix")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_TOP, [0.0, 80.0])
                .open(&mut open)
                .show(ctx, |ui| {
                    for (i, (title, _)) in items.iter().enumerate() {
                        if ui.button(title).clicked() {
                            pick = Some(i);
                        }
                    }
                });
            if let Some(i) = pick {
                out.push(("editor.apply_code_action", json!({ "index": i })));
            } else if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.state.code_actions = None;
            }
        }
        out
    }

    fn menu_bar(&self, ui: &mut egui::Ui, actions: &mut Vec<&'static str>) {
        let item = |ui: &mut egui::Ui, actions: &mut Vec<&'static str>, id: &'static str| {
            let title = self.bus.spec(id).map_or(id, |s| s.title);
            let shortcut = keymap::shortcut_for(id)
                .map(|s| keymap::label(ui.ctx(), &s))
                .unwrap_or_default();
            let resp = ui.add(perox_icons::button(
                ui,
                icons::for_command(id),
                title,
                &shortcut,
            ));
            // view.locate finds open menus' items: `menu.item.<command>`.
            crate::locate::note(ui.ctx(), format!("menu.item.{id}"), resp.rect);
            if resp.clicked() {
                actions.push(id);
                ui.close();
            }
        };
        egui::MenuBar::new().ui(ui, |ui| {
            let r = ui.menu_button("File", |ui| {
                item(ui, actions, "project.new_dialog");
                item(ui, actions, "project.open_dialog");
                item(ui, actions, "project.open_github_dialog");
                item(ui, actions, "project.samples");
                ui.separator();
                item(ui, actions, "file.new_dialog");
                item(ui, actions, "form.new_window_dialog");
                item(ui, actions, "form.new_dialog_dialog");
                item(ui, actions, "form.new_component_dialog");
                item(ui, actions, "form.new_inherited_dialog");
                ui.separator();
                item(ui, actions, "file.save");
                item(ui, actions, "file.save_all");
                item(ui, actions, "file.close");
                ui.separator();
                item(ui, actions, "app.settings");
                ui.separator();
                item(ui, actions, "app.quit");
            });
            crate::locate::note(ui.ctx(), "menu.File", r.response.rect);
            let r = ui.menu_button("Edit", |ui| {
                for group in [
                    &["edit.undo", "edit.redo"][..],
                    &["edit.cut", "edit.copy", "edit.paste", "edit.delete"],
                    &["edit.select_all", "edit.duplicate"],
                    &[
                        "edit.find",
                        "edit.replace",
                        "edit.find_next",
                        "edit.find_previous",
                    ],
                    &["edit.toggle_comment", "edit.indent", "edit.outdent"],
                ] {
                    if group[0] != "edit.undo" {
                        ui.separator();
                    }
                    for id in group {
                        item(ui, actions, id);
                    }
                }
            });
            crate::locate::note(ui.ctx(), "menu.Edit", r.response.rect);
            let r = ui.menu_button("Go", |ui| {
                item(ui, actions, "view.quick_open");
                item(ui, actions, "editor.goto_line_prompt");
                item(ui, actions, "editor.references");
            });
            crate::locate::note(ui.ctx(), "menu.Go", r.response.rect);
            let r = ui.menu_button("Code", |ui| {
                item(ui, actions, "editor.code_actions");
                item(ui, actions, "editor.rename_prompt");
                item(ui, actions, "editor.format");
                ui.separator();
                let label = if self.state.settings.format_on_save {
                    "Turn Off Format on Save"
                } else {
                    "Turn On Format on Save"
                };
                if ui
                    .add(perox_icons::button(ui, Icon::FileCheck, label, ""))
                    .clicked()
                {
                    actions.push("editor.toggle_format_on_save");
                    ui.close();
                }
                let label = if self.state.settings.plain_check_on_save {
                    "Lint with Clippy on Save"
                } else {
                    "Plain cargo check on Save"
                };
                if ui
                    .add(perox_icons::button(ui, Icon::ShieldCheck, label, ""))
                    .on_hover_text("What rust-analyzer runs when you save")
                    .clicked()
                {
                    actions.push("editor.toggle_clippy_on_save");
                    ui.close();
                }
                let label = if self.state.settings.full_analysis {
                    "Light Code Analysis"
                } else {
                    "Full Code Analysis"
                };
                if ui
                    .add(perox_icons::button(ui, Icon::Gauge, label, ""))
                    .on_hover_text(
                        "Light (the default): rust-analyzer reads the libraries your code can \
                         name, in a fraction of the memory. Full: every library, platform \
                         layers included.",
                    )
                    .clicked()
                {
                    actions.push("editor.toggle_full_analysis");
                    ui.close();
                }
                ui.separator();
                item(ui, actions, "build.clippy_fix");
                item(ui, actions, "build.fmt");
            });
            crate::locate::note(ui.ctx(), "menu.Code", r.response.rect);
            let r = ui.menu_button("View", |ui| {
                item(ui, actions, "view.command_palette");
                item(ui, actions, "terminal.show");
                item(ui, actions, "view.source_control");
                item(ui, actions, "view.tests");
                item(ui, actions, "view.debug");
                item(ui, actions, "view.reset_layout");
                ui.separator();
                let label = if self.state.perf.overlay {
                    "Hide Performance Overlay"
                } else {
                    "Show Performance Overlay"
                };
                if ui.button(label).clicked() {
                    actions.push("view.toggle_perf");
                    ui.close();
                }
                let label = if self.state.settings.skip_intro {
                    "Turn On Opening Animation"
                } else {
                    "Turn Off Opening Animation"
                };
                if ui.button(label).clicked() {
                    actions.push("view.toggle_intro");
                    ui.close();
                }
            });
            crate::locate::note(ui.ctx(), "menu.View", r.response.rect);
            let r = ui.menu_button("Build", |ui| {
                item(ui, actions, "build.check");
                item(ui, actions, "build.build");
                item(ui, actions, "build.run");
                item(ui, actions, "build.test");
                item(ui, actions, "build.clippy");
                item(ui, actions, "build.clippy_fix");
                item(ui, actions, "build.fmt");
                item(ui, actions, "build.fmt_check");
                ui.separator();
                item(ui, actions, "project.details");
                item(ui, actions, "build.package");
                if perox_platform::OS != perox_platform::Os::Android {
                    item(ui, actions, "build.package_android");
                }
                item(ui, actions, "build.export");
                ui.separator();
                item(ui, actions, "build.stop");
            });
            crate::locate::note(ui.ctx(), "menu.Build", r.response.rect);
            let r = ui.menu_button("Debug", |ui| {
                item(ui, actions, "debug.continue");
                item(ui, actions, "debug.step_over");
                item(ui, actions, "debug.step_in");
                item(ui, actions, "debug.step_out");
                item(ui, actions, "debug.pause");
                item(ui, actions, "debug.stop");
                ui.separator();
                item(ui, actions, "debug.toggle_breakpoint");
                item(ui, actions, "debug.clear_breakpoints");
            });
            crate::locate::note(ui.ctx(), "menu.Debug", r.response.rect);
            let r = ui.menu_button("Tools", |ui| {
                let label = if self.state.mcp.is_on() {
                    "Turn Off MCP Server"
                } else {
                    "Turn On MCP Server"
                };
                if ui
                    .add(perox_icons::button(ui, Icon::Plug, label, ""))
                    .clicked()
                {
                    actions.push("mcp.toggle");
                    ui.close();
                }
                if ui
                    .add(perox_icons::button(
                        ui,
                        Icon::Settings2,
                        "MCP Server Settings…",
                        "",
                    ))
                    .clicked()
                {
                    actions.push("app.settings");
                    ui.close();
                }
                ui.separator();
                item(ui, actions, "lsp.restart");
                item(ui, actions, "setup.show");
                ui.separator();
                item(ui, actions, "android.devices_window");
            });
            crate::locate::note(ui.ctx(), "menu.Tools", r.response.rect);
            let r = ui.menu_button("Help", |ui| item(ui, actions, "help.about"));
            crate::locate::note(ui.ctx(), "menu.Help", r.response.rect);
        });
    }

    fn toolbar(&self, ui: &mut egui::Ui, actions: &mut Vec<&'static str>) {
        ui.horizontal(|ui| {
            let has_project = self.state.project.is_some();
            let running = self.state.build.running().is_some()
                || (self.state.build.in_terminal.is_some()
                    && self.state.terminal.as_ref().is_some_and(|t| !t.exited));
            let ctx = ui.ctx().clone();
            let tip = |id: &str| {
                let s = keymap::shortcut_for(id)
                    .map(|s| crate::keymap::label(&ctx, &s))
                    .unwrap_or_default();
                format!("{} {s}", self.bus.spec(id).map_or(id, |c| c.title))
            };
            for (label, id) in [
                ("Run", "build.run"),
                ("Build", "build.build"),
                ("Check", "build.check"),
                ("Test", "build.test"),
            ] {
                let icon = icons::for_command(id).image(ui);
                let r = ui.add_enabled(has_project, egui::Button::image_and_text(icon, label));
                crate::locate::note(ui.ctx(), format!("toolbar.{id}"), r.rect);
                if r.on_hover_text(tip(id)).clicked() {
                    actions.push(id);
                }
            }
            let debugging = self.state.debug.is_live() || self.state.debug.is_preparing();
            if !debugging {
                let r = ui.add_enabled(
                    has_project,
                    egui::Button::image_and_text(Icon::BugPlay.image(ui), "Debug"),
                );
                crate::locate::note(ui.ctx(), "toolbar.debug.continue", r.rect);
                if r.on_hover_text(tip("debug.continue")).clicked() {
                    actions.push("debug.continue");
                }
            }
            let r = ui.add_enabled(
                running || debugging,
                egui::Button::image_and_text(Icon::Square.image(ui), "Stop"),
            );
            // One Stop for both: a run (build.stop) or a debug session.
            crate::locate::note(ui.ctx(), "toolbar.stop", r.rect);
            crate::locate::note(
                ui.ctx(),
                if debugging {
                    "toolbar.debug.stop"
                } else {
                    "toolbar.build.stop"
                },
                r.rect,
            );
            if r.on_hover_text(tip("debug.stop")).clicked() {
                actions.push("debug.stop");
            }
            if debugging {
                ui.separator();
                let stopped = self.state.debug.is_stopped();
                let (icon, id) = if stopped || !self.state.debug.is_live() {
                    (Icon::Play, "debug.continue")
                } else {
                    (Icon::Pause, "debug.pause")
                };
                let r = ui.add(egui::Button::image(icon.image(ui)));
                crate::locate::note(ui.ctx(), format!("toolbar.{id}"), r.rect);
                if r.on_hover_text(tip(id)).clicked() {
                    actions.push(id);
                }
                for id in ["debug.step_over", "debug.step_in", "debug.step_out"] {
                    let r = ui.add_enabled(
                        stopped,
                        egui::Button::image(icons::for_command(id).image(ui)),
                    );
                    crate::locate::note(ui.ctx(), format!("toolbar.{id}"), r.rect);
                    if r.on_hover_text(tip(id)).clicked() {
                        actions.push(id);
                    }
                }
            }
            ui.separator();
            match &self.state.project {
                Some(p) => ui.strong(&p.name),
                None => ui.weak("No project"),
            };
        });
    }
}

impl PeroxApp {
    /// One frame of the whole window (timed by `ui`, below).
    fn frame_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !self.fitted_narrow {
            let w = ctx.content_rect().width();
            if w > 0.0 {
                self.fitted_narrow = true;
                if w < crate::layout::NARROW {
                    crate::layout::fit_narrow(&mut self.tree, &ctx);
                }
            }
        }

        // Files changed by other programs, before anyone reads them.
        {
            let _s = perox_designer::prof::scope("ide: disk changes + git");
            self.state.apply_disk_changes();
            self.state.update_git();
        }
        let background = perox_designer::prof::scope("ide: mcp, lsp, cargo, debug");
        // A repository being cloned: its progress, and the project once it's done.
        crate::github::poll(&mut self.state);
        // Agent calls next: they wait on a reply. An agent may have just written a file
        // the IDE has open, sooner than the watcher reports it: what's open is brought up
        // to date first, so the call sees what's on disk.
        let mut checked = false;
        while let Ok(call) = self.calls.try_recv() {
            if !std::mem::replace(&mut checked, true) {
                let open: Vec<_> = self
                    .state
                    .docs
                    .list
                    .iter()
                    .map(|d| d.path.clone())
                    .collect();
                for path in &open {
                    self.state.take_disk_change(path);
                }
            }
            if call.abandoned.load(std::sync::atomic::Ordering::Relaxed) {
                continue;
            }
            let result = self.run(&call.id, call.args, call.origin);
            let _ = call.reply.send(result);
            self.state.lsp.touch();
        }
        // In use: the window has focus (or an agent called, above).
        if ctx.input(|i| i.viewport().focused != Some(false)) {
            self.state.lsp.touch();
        }
        // Forms whose designer isn't showing let go of their live preview.
        let pass = ui.ctx().cumulative_pass_nr();
        for doc in &mut self.state.docs.list {
            if let Some(d) = &mut doc.designer
                && let Some(left) = d.release_if_hidden(pass, HIDDEN_FORM_RELEASE)
            {
                ui.ctx().request_repaint_after(left);
            }
        }
        // On a device with little room, rust-analyzer checks only the app being edited
        // in a workspace of several (Lsp::set_scope): which one, when the file changes.
        if self.state.lsp.scoped() && self.state.lsp.scope_doc != self.state.active_doc {
            self.state.lsp.scope_doc = self.state.active_doc;
            let app = crate::ide::active_app(&self.state).map(|(_, i)| i.name);
            self.state.lsp.set_scope(app);
        }
        // rust-analyzer answers.
        let effects = self
            .state
            .lsp
            .poll(&mut self.state.docs, &self.state.recency);
        for effect in effects {
            self.effect(effect);
        }
        // cargo.
        self.state.build.tests.poll();
        if let Some((kind, ok)) = self.state.build.poll() {
            crate::debug::build_finished(&mut self.state, ok);
            crate::ide::package_built(&mut self.state, ok);
            crate::ide::android_built(&mut self.state, ok);
            crate::ide::run_built(&mut self.state, ok);
            #[cfg(target_os = "android")]
            crate::android::install_built(&mut self.state, ok);
            if kind == perox_build::Kind::Test
                && let Some(root) = self.state.project.as_ref().map(|p| p.root.clone())
            {
                // The run built the tests, so this is quick, and picks up new ones.
                self.state.build.tests.discover(root, &self.state.ctx);
            }
            self.state.status = format!(
                "cargo {} {}",
                kind.verb(),
                if self.state.build.stopped {
                    "stopped"
                } else if ok {
                    "finished"
                } else {
                    "failed"
                }
            );
        }

        if let Some(r) = self.state.build.poll_packaging() {
            self.state.status = match r {
                Ok(files) => format!(
                    "Packaged: {}",
                    files
                        .iter()
                        .filter_map(|f| f.file_name())
                        .map(|n| n.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                Err(_) => "Packaging failed: see Output".into(),
            };
        }
        crate::debug::update(&mut self.state);

        drop(background);
        let mut actions: Vec<&'static str> = keymap::pressed(&ctx);

        let bars = perox_designer::prof::scope("ide: menu, toolbar, status");
        #[cfg(target_os = "android")]
        {
            crate::android::reserve_system_bars(ui);
            crate::android::bundle_progress(&ctx);
            if crate::android::bundle_became_ready() {
                self.state.setup.start(&ctx);
            }
        }
        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui, &mut actions));
        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui, &mut actions));

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                // Right to left, the status message last in what's left (shortened with
                // "…"): on a phone's width the parts would otherwise be drawn over it.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Not in recordings: the recorder itself is the connected agent.
                    if !self.state.recorder.is_recording() {
                        if ui
                            .link(mcp_page::indicator(&self.state))
                            .on_hover_text("MCP server settings")
                            .clicked()
                        {
                            actions.push("app.settings");
                        }
                        ui.separator();
                    }
                    if !self.state.lsp.status.is_empty() {
                        if self.state.lsp.busy {
                            crate::perf::spinner(ui);
                        }
                        // At most a third of the bar: its messages can be long.
                        let w = (ui.available_width() / 3.0).max(40.0);
                        ui.scope(|ui| {
                            ui.set_max_width(w);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&self.state.lsp.status).weak(),
                                )
                                .truncate(),
                            )
                            .on_hover_text(&self.state.lsp.status);
                        });
                        ui.separator();
                    }
                    if !self.state.git.status.branch.is_empty() {
                        let branch = egui::Button::image_and_text(
                            Icon::GitBranch.image(ui),
                            self.state.git.status.branch.as_str(),
                        )
                        .frame(false);
                        if ui.add(branch).on_hover_text("Source Control").clicked() {
                            actions.push("view.source_control");
                        }
                        ui.separator();
                    }
                    if let Some(doc) = self.state.active_doc.and_then(|id| self.state.docs.get(id))
                    {
                        let p = doc
                            .editor
                            .core
                            .doc
                            .pos_of(doc.editor.core.sels.primary().head);
                        let n = doc.editor.core.sels.len();
                        let cursors = if n > 1 {
                            format!("  ({n} cursors)")
                        } else {
                            String::new()
                        };
                        ui.weak(format!("Ln {}, Col {}{cursors}", p.line + 1, p.col + 1));
                        ui.separator();
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(&self.state.status).truncate())
                            .on_hover_text(&self.state.status);
                    });
                });
            });
        });

        let mut pane_actions = Vec::new();
        let mut requests = Vec::new();
        let mut closed = Vec::new();
        drop(bars);
        let panes_scope = perox_designer::prof::scope("ide: panes (explorer, editors, panels)");
        // A collapsed Explorer leaves a strip at the left with the button that opens it.
        if crate::layout::sync_explorer(&mut self.tree, ui.ctx()) {
            use perox_designer::sidebar;
            egui::Panel::left("explorer-collapsed")
                .resizable(false)
                .exact_size(sidebar::STRIP)
                .show(ui, |ui| sidebar::strip(ui, sidebar::EXPLORER, true));
        }
        // A collapsed panel leaves a strip along the bottom with the button that opens it.
        if crate::layout::sync_panel(&mut self.tree, ui.ctx()) {
            use perox_designer::sidebar;
            egui::Panel::bottom("panel-collapsed")
                .resizable(false)
                .exact_size(sidebar::STRIP)
                .show(ui, sidebar::panel_strip);
        }
        egui::CentralPanel::default().show(ui, |ui| {
            let s = &mut self.state;
            let mut panes = PaneUi {
                docs: &mut s.docs,
                recency: &mut s.recency,
                activity: &s.activity,
                lsp: &s.lsp,
                build: &mut s.build,
                debug: &mut s.debug,
                tree: s.tree.as_ref(),
                project_root: s.project.as_ref().map(|p| p.root.as_path()),
                recent: &s.settings.recent_projects,
                references: &s.references,
                terminal: s.terminal.as_mut(),
                git: &mut s.git,
                commit_message: &mut s.commit_message,
                active_doc: s.active_doc,
                actions: Vec::new(),
                requests: Vec::new(),
                focused: None,
                closed: Vec::new(),
                properties: s.properties.as_mut(),
                properties_closed: false,
            };
            self.tree.ui(&mut panes, ui);
            if let Some(f) = panes.focused {
                s.active_doc = Some(f);
            }
            pane_actions = panes.actions;
            let properties_closed = panes.properties_closed;
            requests = panes.requests;
            closed = panes.closed;
            if properties_closed {
                s.properties = None;
            }
        });
        drop(panes_scope);
        // The sidebars' collapse and open buttons, for view.locate (`sidebar.<name>`).
        for name in perox_designer::sidebar::ALL {
            if let Some(r) = perox_designer::sidebar::button_rect(ui.ctx(), name) {
                crate::locate::note(ui.ctx(), format!("sidebar.{name}"), r);
            }
        }
        let _after = perox_designer::prof::scope("ide: lsp sync, palette, dialogs");

        // Keep rust-analyzer in step with every editor, then send their requests.
        let ids: Vec<_> = self.state.docs.list.iter().map(|d| d.id).collect();
        for id in ids {
            let edits = self
                .state
                .docs
                .get_mut(id)
                .map(|d| d.editor.take_lsp_edits())
                .unwrap_or_default();
            self.state.lsp.did_change(id, &self.state.docs, &edits);
        }
        for (id, req) in requests {
            self.state.lsp.request(id, &self.state.docs, &req);
        }
        for id in closed {
            let _ = ide::close_doc(&mut self.state, id, true);
        }

        if let Some(mode) = self.state.palette_request.take() {
            self.palette.open(mode);
            self.state.show_palette = true;
        }
        let mut palette_open = self.state.show_palette;
        let lines = self
            .state
            .active_doc
            .and_then(|id| self.state.docs.get(id))
            .map(|d| d.editor.core.doc.len_lines());
        let picked = self
            .palette
            .ui(&ctx, &self.bus, &self.state.files, lines, &mut palette_open);
        self.state.show_palette = palette_open;

        let dialog_actions = self.editor_dialogs(&ctx);
        let mut page_actions = Vec::new();
        if self.state.show_settings {
            let mut open = true;
            egui::Window::new("Settings")
                .open(&mut open)
                .default_width(560.0)
                .collapsible(false)
                .show(&ctx, |ui| {
                    ui.heading("Appearance");
                    ui.separator();
                    let now = self.state.settings.theme;
                    let mut theme_pick = None;
                    ui.horizontal(|ui| {
                        ui.label("Theme:");
                        for t in crate::settings::Theme::ALL {
                            if ui.radio(now == t, t.label()).clicked() && now != t {
                                theme_pick = Some(t);
                            }
                        }
                    });
                    let now = self.state.settings.zoom;
                    let mut zoom_pick = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Size:");
                        for (z, label) in crate::settings::ZOOMS {
                            if ui.radio(now == z, label).clicked() && now != z {
                                zoom_pick = Some(z);
                            }
                        }
                    });
                    // The on-screen keyboard (PeroxIDE on Android).
                    #[cfg(target_os = "android")]
                    {
                        use crate::settings::OnScreenKeyboard;
                        let now = self.state.settings.android.on_screen_keyboard;
                        ui.horizontal_wrapped(|ui| {
                            ui.label("On-screen keyboard:");
                            for (k, label) in [
                                (OnScreenKeyboard::Automatic, "When a text field is tapped"),
                                (OnScreenKeyboard::Off, "Off (I use a keyboard)"),
                            ] {
                                if ui.radio(now == k, label).clicked() && now != k {
                                    self.state.settings.android.on_screen_keyboard = k;
                                    self.state.settings.save();
                                }
                            }
                        });
                    }
                    // The phone's shared storage (PeroxIDE on Android): Android's own
                    // switch, which only Android's page can change; this one opens it.
                    #[cfg(target_os = "android")]
                    {
                        let on = crate::android::all_files_access();
                        ui.add_space(8.0);
                        ui.heading("Phone storage");
                        ui.separator();
                        let mut want = on;
                        let r = ui.checkbox(
                            &mut want,
                            "Use the phone's Documents, Download and other shared folders",
                        );
                        crate::locate::note(ui.ctx(), "settings.storage", r.rect);
                        if want != on
                            && let Err(e) = crate::android::open_all_files_settings()
                        {
                            self.state.status = format!("Couldn't open Android's settings: {e}");
                        }
                        ui.weak(if on {
                            "On: open and save files anywhere on the phone (File › Open, the terminal, git). Android's \"All files access\" for PeroxIDE; turn it off there."
                        } else {
                            "Off: PeroxIDE sees only its own folders. Ticking this opens Android's \"All files access\" page: turn it on there for PeroxIDE, then come back."
                        });
                        // Android's page changes it while PeroxIDE waits: look again soon.
                        ctx.request_repaint_after(Duration::from_secs(1));
                    }
                    ui.add_space(8.0);
                    ui.heading("MCP server");
                    ui.separator();
                    page_actions = self.mcp_page.ui(ui, &self.state);
                    if let Some(t) = theme_pick {
                        page_actions.push(("view.theme", json!({ "theme": t.id() })));
                    }
                    if let Some(z) = zoom_pick {
                        page_actions.push(("view.zoom", json!({ "factor": z })));
                    }
                });
            // Escape closes it, as it does the other dialogs.
            self.state.show_settings = open && !ctx.input(|i| i.key_pressed(egui::Key::Escape));
            if self.state.mcp.is_on() {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        }

        crate::devices::window(&ctx, &mut self.state);

        if self.state.show_about {
            egui::Window::new("About PeroxIDE")
                .collapsible(false)
                .resizable(false)
                .open(&mut self.state.show_about)
                .show(&ctx, |ui| {
                    let icon = self.about_icon.get_or_insert_with(|| {
                        ctx.load_texture(
                            "about-icon",
                            crate::intro::image(&perox_brand::icon(256)),
                            egui::TextureOptions::LINEAR,
                        )
                    });
                    ui.add(egui::Image::new((icon.id(), egui::vec2(96.0, 96.0))));
                    ui.label(concat!("PeroxIDE ", env!("PEROX_VERSION")));
                    ui.label("GPL-3.0-or-later");
                });
        }

        if let Some(intro) = &mut self.intro
            && !intro.show(&ctx)
        {
            self.intro = None;
        }

        // Commands change what's on screen: draw the next frame now, not on the next input.
        let ran_any = !actions.is_empty();
        for id in actions {
            self.run_user(id, json!({}));
        }
        if ran_any {
            ctx.request_repaint();
        }
        let more = !page_actions.is_empty()
            || !pane_actions.is_empty()
            || picked.is_some()
            || !dialog_actions.is_empty();
        if more {
            ctx.request_repaint();
        }
        for (id, args) in page_actions
            .into_iter()
            .chain(pane_actions)
            .chain(picked)
            .chain(dialog_actions)
        {
            self.run_user(id, args);
        }
        if std::mem::take(&mut self.state.new_dialog_requested) {
            self.new_app = Some(0);
        }
        // demo.new_app: the picker, open on a template (None closes it).
        if let Some(pick) = self.state.show_new_app.take() {
            self.new_app = (pick != usize::MAX).then_some(pick);
        }
        self.new_app_picker(&ctx);
        self.clone_dialog(&ctx);
        crate::setup_ui::show(&ctx, &mut self.state);
        if let Some(forms) = self.state.inherit_picker.clone() {
            let mut open = true;
            let mut picked = None;
            egui::Window::new("New Inherited Form")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(&ctx, |ui| {
                    ui.label(
                        "The new form starts with everything the one you pick has, and adds to it.",
                    );
                    ui.add_space(4.0);
                    if forms.is_empty() {
                        ui.weak("No exported components in ui/.");
                    }
                    for (name, file) in &forms {
                        let rel = file
                            .file_name()
                            .map(|f| f.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        if ui
                            .add(egui::Button::image_and_text(
                                perox_icons::Icon::AppWindow.image(ui),
                                format!("{name}  ({rel})"),
                            ))
                            .clicked()
                        {
                            picked = Some((name.clone(), file.clone()));
                        }
                    }
                });
            if !open {
                self.state.inherit_picker = None;
            }
            if let Some((base, file)) = picked {
                self.state.inherit_picker = None;
                let suggested = format!("custom_{}.slint", perox_designer::catalog::snake(&base));
                self.pick(
                    Request::new(
                        Kind::Save,
                        "New inherited form: its file name becomes the type name",
                    )
                    .file_name(suggested)
                    .filter("Slint", &["slint"])
                    .dir(file.parent().unwrap_or(std::path::Path::new("."))),
                    Picked::FormInheriting(base),
                );
            }
        }
        if let Some(kind) = self.state.new_form_requested.take() {
            let (title, file) = match kind {
                crate::templates::FormKind::Window => (
                    "New window: its file name becomes the type name",
                    "tool_window.slint",
                ),
                crate::templates::FormKind::Dialog => (
                    "New dialog: its file name becomes the type name",
                    "settings_dialog.slint",
                ),
                crate::templates::FormKind::Component => (
                    "New component: its file name becomes the type name",
                    "info_card.slint",
                ),
            };
            let mut req = Request::new(Kind::Save, title)
                .file_name(file)
                .filter("Slint", &["slint"]);
            if let Some(p) = &self.state.project {
                req = req.dir(p.root.join("ui"));
            }
            let kind = match kind {
                crate::templates::FormKind::Window => "window",
                crate::templates::FormKind::Dialog => "dialog",
                crate::templates::FormKind::Component => "component",
            };
            self.pick(req, Picked::Form(kind));
        }
        if std::mem::take(&mut self.state.new_file_requested) {
            // In the folder of the file being edited (a module next to main.rs, a part
            // next to its form), else the project's src.
            let dir = self
                .state
                .active_doc
                .and_then(|id| self.state.docs.get(id))
                .and_then(|d| d.path.parent().map(|p| p.to_owned()))
                .or_else(|| self.state.project.as_ref().map(|p| p.root.join("src")));
            let mut req = Request::new(Kind::Save, "New file").file_name("untitled.rs");
            if let Some(dir) = dir {
                req = req.dir(dir);
            }
            self.pick(req, Picked::File);
        }
        if std::mem::take(&mut self.state.open_dialog_requested) {
            self.pick(
                Request::new(Kind::OpenFolder, "Open a Cargo project"),
                Picked::Project,
            );
        }
        if std::mem::take(&mut self.state.icon_pick_requested)
            && let Some(dir) = self.state.properties.as_ref().map(|p| p.dir.clone())
        {
            let start = dir.join("ui/images");
            self.pick(
                Request::new(
                    Kind::OpenFile,
                    "The app's icon (a square SVG, or a PNG of 512 px or more)",
                )
                .filter("Images", &["svg", "png", "jpg", "jpeg", "webp"])
                .dir(if start.is_dir() { start } else { dir }),
                Picked::DetailsIcon,
            );
        }
        self.samples_window(&ctx);
        if let Some(file) = self.state.export_requested.take() {
            let name = file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.pick(
                Request::new(Kind::Save, "Export the package").file_name(name),
                Picked::Export(file),
            );
        }
        // PeroxIDE's own Open/Save window, where it stands in for the system's.
        if let Some((b, _)) = &mut self.browser {
            let answer = b.show(&ctx);
            // Its name field and buttons, for view.locate (`files.name`, `files.ok`…).
            for (key, rect) in &b.located {
                crate::locate::note(&ctx, key.clone(), *rect);
            }
            if let Some(answer) = answer
                && let Some((_, then)) = self.browser.take()
                && let Some(path) = answer
            {
                self.picked(then, path);
            }
        }
        for req in std::mem::take(&mut self.state.layout_requests) {
            match req {
                LayoutRequest::ShowDoc(id) => layout::show_pane(&mut self.tree, Pane::Editor(id)),
                LayoutRequest::CloseDoc(id) => {
                    layout::remove_pane(&mut self.tree, Pane::Editor(id))
                }
                LayoutRequest::ShowOutput => layout::reveal(&mut self.tree, &ctx, Pane::Output),
                LayoutRequest::ShowReferences => {
                    layout::reveal(&mut self.tree, &ctx, Pane::References)
                }
                LayoutRequest::ShowTerminal => layout::reveal(&mut self.tree, &ctx, Pane::Terminal),
                LayoutRequest::ShowSourceControl => {
                    layout::show_pane(&mut self.tree, Pane::SourceControl)
                }
                LayoutRequest::ShowPane(pane) => layout::reveal(&mut self.tree, &ctx, pane),
            }
        }
        if std::mem::take(&mut self.state.reset_layout) {
            self.tree = layout::default_tree();
            for d in &self.state.docs.list {
                layout::show_pane(&mut self.tree, Pane::Editor(d.id));
            }
        }
        if self.state.build.running().is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        self.handle_quit(&ctx);
        self.save_conflict_prompt(&ctx);
    }
}

impl PeroxApp {
    /// File › New App…: pick a template, then the new app's folder.
    fn new_app_picker(&mut self, ctx: &egui::Context) {
        let Some(mut picked) = self.new_app else {
            return;
        };
        let templates = crate::templates::TEMPLATES;
        let mut open = true;
        let mut create = false;
        egui::Window::new("New App")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label("Start from:");
                ui.add_space(4.0);
                // Taller than the room (a small screen): the list scrolls, the button stays.
                let room = (ctx.content_rect().height() - 160.0).max(200.0);
                egui::ScrollArea::vertical()
                    .max_height(room)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (i, t) in templates.iter().enumerate() {
                            let selected = picked == i;
                            let r = egui::Frame::group(ui.style())
                                .fill(if selected {
                                    ui.visuals().selection.bg_fill.gamma_multiply(0.35)
                                } else {
                                    egui::Color32::TRANSPARENT
                                })
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.add(t.icon.sized(ui, 28.0));
                                        ui.add_space(6.0);
                                        ui.vertical(|ui| {
                                            ui.strong(t.title);
                                            ui.label(t.summary);
                                        });
                                    });
                                })
                                .response
                                .interact(egui::Sense::click());
                            crate::locate::note(ctx, format!("newapp.{}", t.id), r.rect);
                            if r.clicked() {
                                picked = i;
                            }
                            if r.double_clicked() {
                                create = true;
                            }
                        }
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let r = ui.button("Choose Folder and Create…");
                    crate::locate::note(ctx, "newapp.create", r.rect);
                    if r.clicked() {
                        create = true;
                    }
                });
            });
        self.new_app = open.then_some(picked);
        if create {
            self.new_app = None;
            let t = &templates[picked];
            let id = t.id;
            let mut req = Request::new(
                Kind::Save,
                format!("New {} app: its folder name and location", t.title),
            )
            .file_name("my_app");
            if let Some(dir) = self
                .state
                .settings
                .new_app_folder
                .clone()
                .filter(|d| d.is_dir())
            {
                req = req.dir(dir);
            }
            self.pick(req, Picked::NewApp(id));
        }
    }
}

/// File › Open from GitHub's fields.
#[derive(Debug, Clone)]
struct CloneForm {
    link: String,
    folder: String,
    shallow: bool,
    error: String,
    /// A clone this form started is going (or just ended).
    started: bool,
}

impl PeroxApp {
    /// File › Open from GitHub: a link and a folder, then the clone's progress.
    fn clone_dialog(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.state.show_clone_dialog) && self.clone_form.is_none() {
            self.clone_form = Some(CloneForm {
                link: String::new(),
                folder: crate::github::default_parent(&self.state)
                    .to_string_lossy()
                    .into_owned(),
                shallow: false,
                error: String::new(),
                started: false,
            });
        }
        let Some(form) = &mut self.clone_form else {
            return;
        };
        let mut open = true;
        let (mut clone, mut cancel, mut browse) = (false, false, false);
        let cloning = self.state.cloning.as_ref().map(|c| {
            (
                format!("{}/{}", c.link.owner, c.link.repo),
                c.progress.clone(),
            )
        });
        egui::Window::new("Open from GitHub")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                if let Some((name, progress)) = &cloning {
                    ui.label(format!("Cloning {name}…"));
                    ui.add(egui::Spinner::new());
                    ui.label(egui::RichText::new(progress).weak());
                    let r = ui.button("Cancel");
                    crate::locate::note(ctx, "clone.cancel", r.rect);
                    cancel = r.clicked();
                    return;
                }
                ui.label("The repository's link (https://github.com/owner/repo, or owner/repo):");
                let r = ui.add(
                    egui::TextEdit::singleline(&mut form.link)
                        .hint_text("https://github.com/owner/repo")
                        .desired_width(420.0),
                );
                crate::locate::note(ctx, "clone.link", r.rect);
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    clone = true;
                }
                ui.add_space(6.0);
                ui.label("Clone into (the repository gets its own folder inside):");
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut form.folder).desired_width(330.0));
                    crate::locate::note(ctx, "clone.folder", r.rect);
                    let b = ui.button("Browse…");
                    crate::locate::note(ctx, "clone.browse", b.rect);
                    browse = b.clicked();
                });
                ui.checkbox(&mut form.shallow, "Latest version only (faster, without the history)");
                ui.label(
                    egui::RichText::new(
                        "Private repositories use git's own sign-in (a credential helper, gh auth, or SSH keys).",
                    )
                    .weak(),
                );
                if !form.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &form.error);
                }
                ui.add_space(6.0);
                let ok = ui.add_enabled(!form.link.trim().is_empty(), egui::Button::new("Clone and Open"));
                crate::locate::note(ctx, "clone.start", ok.rect);
                clone |= ok.clicked();
            });
        if cancel {
            crate::github::cancel(&mut self.state);
        }
        // Done: the project is open (or it failed, said in the form).
        if cloning.is_none() && std::mem::take(&mut form.started) {
            match self.state.cloned.clone() {
                Some(crate::github::Outcome::Opened(_)) => {
                    self.clone_form = None;
                    return;
                }
                Some(crate::github::Outcome::Failed(e)) => form.error = e,
                _ => {}
            }
        }
        if browse {
            let req = Request::new(Kind::OpenFolder, "Where to clone the repository")
                .dir(std::path::PathBuf::from(&form.folder));
            self.pick(req, Picked::CloneFolder);
            return;
        }
        if clone {
            let parent = std::path::PathBuf::from(form.folder.trim());
            let shallow = form.shallow;
            match crate::github::parse(&form.link) {
                Err(e) => form.error = e,
                Ok(_) if !parent.is_absolute() => {
                    form.error = "Choose the folder to clone into (Browse…).".into();
                }
                Ok(link) => match crate::github::start(&mut self.state, link, &parent, shallow) {
                    Ok(_) => {
                        form.error.clear();
                        form.started = true;
                    }
                    Err(e) => form.error = e,
                },
            }
        }
        if !open {
            if self.state.cloning.is_some() {
                crate::github::cancel(&mut self.state);
            }
            self.clone_form = None;
        }
    }
}

/// What a chosen path is for.
#[derive(Debug, Clone)]
enum Picked {
    CloneFolder,
    FormInheriting(String),
    Form(&'static str),
    File,
    Project,
    NewApp(&'static str),
    DetailsIcon,
    Export(std::path::PathBuf),
}

impl PeroxApp {
    /// Asks for a path: the system's dialog where there is one (it answers now), else
    /// PeroxIDE's own window (it answers in a later frame). Either way `then` follows.
    fn pick(&mut self, req: Request, then: Picked) {
        if crate::file_browser::native() {
            if let Some(path) = req.ask_native() {
                self.picked(then, path);
            }
        } else {
            self.browser = Some((crate::file_browser::Browser::new(req), then));
        }
    }

    fn picked(&mut self, then: Picked, path: std::path::PathBuf) {
        match then {
            Picked::FormInheriting(base) => {
                self.run_user("form.new", json!({ "path": path, "inherits": base }));
            }
            Picked::Form(kind) => {
                self.run_user("form.new", json!({ "path": path, "kind": kind }));
            }
            Picked::File => {
                self.run_user("file.new", json!({ "path": path }));
            }
            Picked::Project => {
                self.run_user("project.open", json!({ "path": path }));
            }
            Picked::CloneFolder => {
                if let Some(f) = &mut self.clone_form {
                    f.folder = path.to_string_lossy().into_owned();
                }
            }
            Picked::NewApp(template) => {
                if let Some(dir) = path.parent() {
                    self.state.settings.new_app_folder = Some(dir.to_owned());
                    self.state.settings.save();
                }
                self.run_user("project.new", json!({ "path": path, "template": template }));
            }
            Picked::Export(file) => {
                self.run_user("build.export", json!({ "file": file, "to": path }));
            }
            Picked::DetailsIcon => {
                if let Some(page) = &mut self.state.properties {
                    let (dir, d, error) = (&page.dir, &mut page.edit, &mut page.message);
                    // Inside the project: by its path there. Elsewhere: copied in, so
                    // the project carries it.
                    match path.strip_prefix(dir) {
                        Ok(rel) => d.icon = rel.to_string_lossy().replace('\\', "/"),
                        Err(_) => {
                            let ext = path
                                .extension()
                                .map_or("png".into(), |e| e.to_string_lossy().to_lowercase());
                            let rel = format!("ui/images/app-icon.{ext}");
                            let to = dir.join(&rel);
                            let copied = to
                                .parent()
                                .map_or(Ok(()), std::fs::create_dir_all)
                                .and_then(|()| std::fs::copy(&path, &to).map(|_| ()));
                            match copied {
                                Ok(()) => d.icon = rel,
                                Err(e) => *error = format!("Couldn't copy the icon in: {e}"),
                            }
                        }
                    }
                }
            }
        }
    }

    /// File › Open Sample…: the samples installed with PeroxIDE, to open a copy of.
    fn samples_window(&mut self, ctx: &egui::Context) {
        if !self.state.samples_window {
            return;
        }
        let samples = crate::ide::samples_list();
        let mut open = true;
        let mut chosen = None;
        egui::Window::new("Open Sample")
            .open(&mut open)
            .collapsible(false)
            .default_width(560.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                if samples.is_empty() {
                    ui.label("No samples are installed with this PeroxIDE.");
                }
                ui.weak("A copy goes into your projects folder; the sample itself stays as it is.");
                egui::ScrollArea::vertical()
                    .max_height(420.0)
                    .show(ui, |ui| {
                        for (name, title, description) in &samples {
                            ui.add_space(4.0);
                            if ui.button(egui::RichText::new(title).strong()).clicked() {
                                chosen = Some(name.clone());
                            }
                            ui.label(egui::RichText::new(description).weak());
                        }
                    });
            });
        if let Some(name) = chosen {
            self.state.samples_window = false;
            self.run_user("project.open_sample", json!({ "name": name }));
        } else if !open {
            self.state.samples_window = false;
        }
    }
}

impl eframe::App for PeroxApp {
    /// The Edit menu's keys, for what had the keyboard (edit.rs).
    ///
    /// Android: the strips the system bars and a desktop window's caption bar cover
    /// are egui's safe area, so windows (Settings, dialogs) open and stay below them;
    /// the panels leave them empty themselves (`android::reserve_system_bars`). A
    /// keyboard's Ctrl+V pastes Android's clipboard (egui has no clipboard there).
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.edit_target.frame(ctx, &mut self.state, raw_input);
        #[cfg(target_os = "android")]
        {
            crate::android::log_input(raw_input);
            let (top, bottom) = crate::android::insets(ctx);
            raw_input.safe_area_insets = Some(egui::SafeAreaInsets(egui::epaint::MarginF32 {
                left: 0.0,
                right: 0.0,
                top,
                bottom,
            }));
            let paste_key = raw_input.events.iter().any(|e| {
                matches!(e, egui::Event::Key { key: egui::Key::V, pressed: true, modifiers, .. }
                    if modifiers.command && !modifiers.shift)
            });
            let pasted = raw_input
                .events
                .iter()
                .any(|e| matches!(e, egui::Event::Paste(_)));
            if paste_key
                && !pasted
                && let Some(text) = crate::android::clipboard_text()
            {
                raw_input.events.push(egui::Event::Paste(text));
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let _frame = crate::mcp_host::FrameGuard::start();
        let start = std::time::Instant::now();
        self.state.perf.record_causes(ui.ctx(), start);
        // The interface's size, as chosen in Settings (100 % unless one is).
        let ctx = ui.ctx().clone();
        let zoom = self.state.settings.zoom.unwrap_or(1.0);
        if (ctx.zoom_factor() - zoom).abs() > 0.005 {
            ctx.set_zoom_factor(zoom);
        }
        // Collapsed sidebars (their buttons set egui's memory): kept in the settings.
        let collapsed: Vec<String> = perox_designer::sidebar::ALL
            .iter()
            .filter(|n| perox_designer::sidebar::collapsed(&ctx, n))
            .map(|n| (*n).to_owned())
            .collect();
        if collapsed != self.state.settings.collapsed {
            self.state.settings.collapsed = collapsed;
            self.state.settings.save();
        }
        self.frame_ui(ui);
        // Android: what Copy and Cut put on egui's clipboard goes on the system's.
        #[cfg(target_os = "android")]
        for c in ctx.output(|o| o.commands.clone()) {
            if let egui::OutputCommand::CopyText(text) = c {
                crate::android::set_clipboard_text(&text);
            }
        }
        // The on-screen keyboard only for a tap on a text field (see android.rs).
        #[cfg(target_os = "android")]
        crate::android::soft_keyboard(ui.ctx(), self.state.settings.android.on_screen_keyboard);
        self.state.perf.record(start, start.elapsed());
        self.state.perf.tick(ui.ctx());
        self.state.perf.show(ui.ctx());
        self.state.recorder.frame(ui.ctx());
        #[cfg(target_os = "android")]
        crate::android::pointer(ui.ctx());
    }
}

/// Set when the IDE is asked to end from outside (SIGTERM).
static TERMINATE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Ending from outside (logging out, shutting down, `kill`) quits as the menu does, so
/// the program the IDE is running is stopped rather than left behind with nothing to
/// stop it.
pub fn on_terminate(ctx: &egui::Context) {
    #[cfg(unix)]
    {
        let Ok(mut signals) = signal_hook::iterator::Signals::new([signal_hook::consts::SIGTERM])
        else {
            return;
        };
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for _ in signals.forever() {
                TERMINATE.store(true, std::sync::atomic::Ordering::SeqCst);
                ctx.request_repaint();
            }
        });
    }
    #[cfg(not(unix))]
    let _ = ctx;
}
