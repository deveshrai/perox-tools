//! The docking layout (egui_tiles): Explorer, editor tabs, Problems, Output, Activity.
//! Panes never change state directly: they collect commands in `actions`.

use eframe::egui::{self, RichText, WidgetText};
use egui_tiles::{Container, SimplificationOptions, Tile, TileId, Tiles, Tree, UiResponse};
use perox_editor::Severity;
use perox_editor::completion::Recency;
use perox_editor::view::{self, Request};
use perox_icons::Icon;
use serde_json::{Value, json};

use crate::commands::Activity;
use crate::docs::{DocId, Docs};
use crate::ide::BuildState;
use crate::keymap;
use crate::lsp::Lsp;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Explorer,
    Welcome,
    Editor(DocId),
    Problems,
    Output,
    Activity,
    References,
    Terminal,
    SourceControl,
    Tests,
    Debug,
    DebugConsole,
    Diff,
    AppProperties,
}

/// Explorer on the left; editors above, Problems / Output / Activity below.
pub fn default_tree() -> Tree<Pane> {
    let mut tiles = Tiles::default();
    let explorer = tiles.insert_pane(Pane::Explorer);
    let welcome = tiles.insert_pane(Pane::Welcome);
    let problems = tiles.insert_pane(Pane::Problems);
    let output = tiles.insert_pane(Pane::Output);
    let activity = tiles.insert_pane(Pane::Activity);
    let left = tiles.insert_tab_tile(vec![explorer]);
    let center = tiles.insert_tab_tile(vec![welcome]);
    let bottom = tiles.insert_tab_tile(vec![problems, output, activity]);
    let right = tiles.insert_vertical_tile(vec![center, bottom]);
    let root = tiles.insert_horizontal_tile(vec![left, right]);
    set_shares(&mut tiles, right, &[(center, 3.0), (bottom, 1.0)]);
    set_shares(&mut tiles, root, &[(left, 1.0), (right, 4.5)]);
    Tree::new(egui::Id::unique("main_layout"), root, tiles)
}

fn set_shares(tiles: &mut Tiles<Pane>, container: TileId, shares: &[(TileId, f32)]) {
    if let Some(Tile::Container(Container::Linear(linear))) = tiles.get_mut(container) {
        for (id, share) in shares {
            linear.shares.set_share(*id, *share);
        }
    }
}

/// Below this width (points), the window is a phone's (or a narrow window): see
/// [`fit_narrow`].
pub const NARROW: f32 = 700.0;

/// The layout for a narrow window, as PeroxIDE starts: the Explorer collapsed, the
/// editor the whole width; opened, the Explorer takes 40% (a fifth would leave its
/// names a few letters wide).
pub fn fit_narrow(tree: &mut Tree<Pane>, ctx: &egui::Context) {
    let Some(explorer) = find_pane(tree, |p| matches!(p, Pane::Explorer)) else {
        return;
    };
    // The Explorer's tab group, and the row it's in.
    let Some(left) = tree.tiles.parent_of(explorer) else {
        return;
    };
    if let Some(row) = tree.tiles.parent_of(left)
        && let Some(Tile::Container(Container::Linear(linear))) = tree.tiles.get_mut(row)
    {
        let others: Vec<TileId> = linear
            .children
            .iter()
            .copied()
            .filter(|c| *c != left)
            .collect();
        linear.shares.set_share(left, 2.0);
        for c in others {
            linear.shares.set_share(c, 3.0);
        }
    }
    perox_designer::sidebar::set_collapsed(ctx, perox_designer::sidebar::EXPLORER, true);
}

/// Hides the Explorer while it's collapsed (it's still in the layout, where it opens
/// again); true when it's collapsed.
pub fn sync_explorer(tree: &mut Tree<Pane>, ctx: &egui::Context) -> bool {
    let collapsed = perox_designer::sidebar::collapsed(ctx, perox_designer::sidebar::EXPLORER);
    if let Some(id) = find_pane(tree, |p| matches!(p, Pane::Explorer))
        && tree.tiles.is_visible(id) == collapsed
    {
        tree.tiles.set_visible(id, !collapsed);
    }
    collapsed
}

/// The panes that live in the panel below the editors.
fn in_panel(p: &Pane) -> bool {
    matches!(
        p,
        Pane::Problems
            | Pane::Output
            | Pane::Activity
            | Pane::References
            | Pane::Terminal
            | Pane::Tests
            | Pane::DebugConsole
    )
}

/// The panel's tab group: the one with Problems (or another panel pane), when it holds
/// nothing else (moved next to the editors, it isn't a panel any more).
fn panel_tabs(tiles: &Tiles<Pane>) -> Option<TileId> {
    let pane = tiles
        .iter()
        .find(|(_, t)| matches!(t, Tile::Pane(Pane::Problems)))
        .or_else(|| {
            tiles
                .iter()
                .find(|(_, t)| matches!(t, Tile::Pane(p) if in_panel(p)))
        })
        .map(|(id, _)| *id)?;
    let parent = tiles.parent_of(pane)?;
    match tiles.get(parent) {
        Some(Tile::Container(Container::Tabs(tabs)))
            if tabs
                .children
                .iter()
                .all(|c| matches!(tiles.get(*c), Some(Tile::Pane(p)) if in_panel(p))) =>
        {
            Some(parent)
        }
        _ => None,
    }
}

/// Hides the panel below the editors while it's collapsed, so the editors (and the
/// designer's canvas) get its room; true when it's collapsed.
pub fn sync_panel(tree: &mut Tree<Pane>, ctx: &egui::Context) -> bool {
    let collapsed = perox_designer::sidebar::collapsed(ctx, perox_designer::sidebar::PANEL);
    match panel_tabs(&tree.tiles) {
        Some(id) => {
            if tree.tiles.is_visible(id) == collapsed {
                tree.tiles.set_visible(id, !collapsed);
            }
            collapsed
        }
        None => false,
    }
}

/// Shows a pane, opening the panel first if it's there and collapsed (a build's output,
/// the references found).
pub fn reveal(tree: &mut Tree<Pane>, ctx: &egui::Context, pane: Pane) {
    if in_panel(&pane) {
        perox_designer::sidebar::set_collapsed(ctx, perox_designer::sidebar::PANEL, false);
    }
    show_pane(tree, pane);
}

fn find_pane(tree: &Tree<Pane>, want: impl Fn(&Pane) -> bool) -> Option<TileId> {
    tree.tiles
        .iter()
        .find(|(_, t)| matches!(t, Tile::Pane(p) if want(p)))
        .map(|(id, _)| *id)
}

/// Shows a pane in its tab group; adds an editor tab next to the other editors.
pub fn show_pane(tree: &mut Tree<Pane>, pane: Pane) {
    let tile = match find_pane(tree, |p| *p == pane) {
        Some(t) => t,
        None => {
            // Editors go next to editors (or Welcome); panels next to the other panels.
            let sibling = if in_panel(&pane) {
                find_pane(tree, in_panel)
            } else if matches!(pane, Pane::Debug | Pane::SourceControl) {
                find_pane(tree, |p| *p == Pane::Explorer)
            } else {
                find_pane(tree, |p| matches!(p, Pane::Editor(_)))
                    .or_else(|| find_pane(tree, |p| *p == Pane::Welcome))
            }
            .or_else(|| find_pane(tree, |p| *p != Pane::Explorer));
            let new = tree.tiles.insert_pane(pane);
            match sibling.and_then(|s| tree.tiles.parent_of(s)) {
                Some(parent) => {
                    if let Some(Tile::Container(Container::Tabs(tabs))) = tree.tiles.get_mut(parent)
                    {
                        tabs.add_child(new);
                    } else if let Some(Tile::Container(c)) = tree.tiles.get_mut(parent) {
                        c.add_child(new);
                    }
                }
                None => {
                    *tree = default_tree();
                    return show_pane(tree, pane);
                }
            }
            new
        }
    };
    tree.make_active(|id, _| id == tile);
}

pub fn remove_pane(tree: &mut Tree<Pane>, pane: Pane) {
    if let Some(t) = find_pane(tree, |p| *p == pane) {
        tree.remove_recursively(t);
    }
}

/// Draws the panes for one frame.
pub struct PaneUi<'a> {
    pub docs: &'a mut Docs,
    pub recency: &'a mut Recency,
    pub activity: &'a Activity,
    pub lsp: &'a Lsp,
    pub build: &'a mut BuildState,
    pub debug: &'a mut crate::debug::Debug,
    pub tree: Option<&'a perox_project::Node>,
    pub project_root: Option<&'a std::path::Path>,
    pub recent: &'a [std::path::PathBuf],
    pub references: &'a [(std::path::PathBuf, usize, usize, String)],
    pub terminal: Option<&'a mut perox_terminal::Terminal>,
    pub git: &'a mut crate::git::Git,
    pub commit_message: &'a mut String,
    pub active_doc: Option<DocId>,
    /// Commands to run after drawing.
    pub actions: Vec<(&'static str, Value)>,
    /// Language-server requests from editors.
    pub requests: Vec<(DocId, Request)>,
    /// The editor that has focus (becomes the active document).
    pub focused: Option<DocId>,
    /// Tabs closed with their ✕.
    pub closed: Vec<DocId>,
    /// The App Properties page, when it's open.
    pub properties: Option<&'a mut crate::app_properties::Page>,
    /// Its tab was closed.
    pub properties_closed: bool,
}

impl egui_tiles::Behavior<Pane> for PaneUi<'_> {
    fn tab_title_for_pane(&mut self, pane: &Pane) -> WidgetText {
        match pane {
            Pane::Explorer => "Explorer".into(),
            Pane::Welcome => "Welcome".into(),
            Pane::Editor(id) => self
                .docs
                .get(*id)
                .map_or("(closed)".into(), |d| {
                    // A file of another project (left open with unsaved changes when
                    // that project was closed) says which.
                    let other = self
                        .project_root
                        .is_some_and(|root| !d.path.starts_with(root));
                    match d
                        .path
                        .parent()
                        .and_then(other_project_name)
                        .filter(|_| other)
                    {
                        Some(project) => format!("{} · {project}", d.title()),
                        None => d.title(),
                    }
                })
                .into(),
            Pane::Problems => {
                let n: usize = self.lsp.diagnostics.values().map(Vec::len).sum::<usize>()
                    + self
                        .build
                        .diagnostics
                        .iter()
                        // As the list shows them: with a file (not cargo's "could
                        // not compile" summary), and not reported already.
                        .filter(|d| d.file.is_some() && !self.lsp.already_reports(d))
                        .count();
                if n == 0 {
                    "Problems".into()
                } else {
                    format!("Problems ({n})").into()
                }
            }
            Pane::Output => "Output".into(),
            Pane::Activity => "Activity".into(),
            Pane::References => format!("References ({})", self.references.len()).into(),
            Pane::Terminal => self
                .terminal
                .as_ref()
                .map_or("Terminal".to_owned(), |t| t.title.clone())
                .into(),
            Pane::Debug => "Debug".into(),
            Pane::Diff => "Diff".into(),
            Pane::AppProperties => match &self.properties {
                Some(p) if p.is_dirty() => "App Properties •".into(),
                _ => "App Properties".into(),
            },
            Pane::DebugConsole => "Debug Console".into(),
            Pane::Tests => match self.build.tests.counts().1 {
                0 => "Tests".into(),
                n => format!("Tests ({n} failed)").into(),
            },
            Pane::SourceControl => match self.git.status.files.len() {
                0 => "Source Control".into(),
                n => format!("Source Control ({n})").into(),
            },
        }
    }

    fn is_tab_closable(&self, tiles: &Tiles<Pane>, tile_id: TileId) -> bool {
        matches!(
            tiles.get(tile_id),
            Some(Tile::Pane(Pane::Editor(_) | Pane::AppProperties))
        )
    }

    fn on_tab_close(&mut self, tiles: &mut Tiles<Pane>, tile_id: TileId) -> bool {
        if let Some(Tile::Pane(Pane::AppProperties)) = tiles.get(tile_id) {
            // Unsaved changes stay open until they're saved or reverted.
            if let Some(p) = self.properties.as_deref_mut()
                && p.is_dirty()
            {
                p.message = "Save or Revert the changes before closing.".into();
                return false;
            }
            self.properties_closed = true;
            return true;
        }
        if let Some(Tile::Pane(Pane::Editor(id))) = tiles.get(tile_id) {
            let id = *id;
            if self.docs.get(id).is_some_and(|d| d.is_dirty()) {
                // Ask through the command, which explains how to proceed.
                let path = self
                    .docs
                    .get(id)
                    .map(|d| d.path.display().to_string())
                    .unwrap_or_default();
                self.actions.push(("file.close", json!({ "path": path })));
                return false;
            }
            self.closed.push(id);
        }
        true
    }

    fn pane_ui(&mut self, ui: &mut egui::Ui, _tile: TileId, pane: &mut Pane) -> UiResponse {
        let key = match &*pane {
            Pane::Editor(_) => "editor".to_owned(),
            other => format!("{other:?}").to_lowercase(),
        };
        crate::locate::note(ui.ctx(), format!("panel.{key}"), ui.max_rect());
        match pane {
            Pane::Terminal => match self.terminal.as_deref_mut() {
                Some(t) if !t.exited => t.show(ui, "terminal"),
                _ => {
                    egui::Frame::new().inner_margin(8).show(ui, |ui| {
                        ui.weak("The shell has exited.");
                        if ui.button("Start a New Shell").clicked() {
                            self.actions.push(("terminal.show", json!({})));
                        }
                    });
                }
            },
            Pane::Editor(id) => {
                let id = *id;
                if let Some(doc) = self.docs.get_mut(id)
                    && doc.designer.is_some()
                {
                    form_header(ui, doc);
                    if doc.design_view {
                        self.design(ui, id);
                        return UiResponse::None;
                    }
                }
                if let Some(doc) = self.docs.get_mut(id) {
                    let out = view::show(ui, &mut doc.editor, self.recency, ("editor", id.0));
                    for r in out.requests {
                        self.requests.push((id, r));
                    }
                    if out.has_focus {
                        self.focused = Some(id);
                    }
                } else {
                    ui.weak("This file was closed.");
                }
            }
            other => {
                egui::Frame::new().inner_margin(8).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    match other {
                        Pane::Explorer => self.explorer(ui),
                        Pane::Welcome => self.welcome(ui),
                        Pane::Problems => self.problems(ui),
                        Pane::Output => self.output(ui),
                        Pane::Activity => activity(ui, self.activity),
                        Pane::References => self.references_ui(ui),
                        Pane::SourceControl => self.source_control(ui),
                        Pane::Tests => self.tests_ui(ui),
                        Pane::Debug => self.debug_ui(ui),
                        Pane::DebugConsole => crate::debug::console(ui, self.debug),
                        Pane::Diff => crate::git::diff_pane(ui, self.git),
                        Pane::AppProperties => match self.properties.as_deref_mut() {
                            Some(p) => crate::app_properties::ui(ui, p, &mut self.actions),
                            None => {
                                ui.weak("No app's properties are open: Build › App Properties….");
                            }
                        },
                        Pane::Editor(_) | Pane::Terminal => {}
                    }
                });
            }
        }
        UiResponse::None
    }

    /// The Explorer's tab bar, and the panel's, have the button that collapses it
    /// (perox_designer::sidebar).
    fn top_bar_right_ui(
        &mut self,
        tiles: &Tiles<Pane>,
        ui: &mut egui::Ui,
        _tile_id: TileId,
        tabs: &egui_tiles::Tabs,
        _scroll_offset: &mut f32,
    ) {
        let explorer = tabs
            .active
            .and_then(|a| tiles.get(a))
            .is_some_and(|t| matches!(t, Tile::Pane(Pane::Explorer)));
        use perox_designer::sidebar;
        if explorer {
            ui.add_space(4.0);
            sidebar::collapse_button(ui, sidebar::EXPLORER, true);
        } else if tabs
            .children
            .first()
            .is_some_and(|c| panel_tabs(tiles) == tiles.parent_of(*c))
        {
            ui.add_space(4.0);
            sidebar::collapse_button(ui, sidebar::PANEL, false);
        }
    }

    fn simplification_options(&self) -> SimplificationOptions {
        SimplificationOptions {
            all_panes_must_have_tabs: true,
            ..Default::default()
        }
    }
}

/// The Design / Source switch above a form.
fn form_header(ui: &mut egui::Ui, doc: &mut crate::docs::OpenDoc) {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for (design, icon, label, tip) in [
                    (true, Icon::PencilRuler, "Design", "Edit the form visually"),
                    (false, Icon::Code, "Source", "Edit the .slint text"),
                ] {
                    let b = egui::Button::selectable(
                        doc.design_view == design,
                        (icon.image(ui), label),
                    );
                    let r = ui.add(b);
                    crate::locate::note(ui.ctx(), format!("designer.tab.{label}"), r.rect);
                    if r.on_hover_text(tip).clicked() {
                        doc.design_view = design;
                        if !design {
                            doc.editor.focus_requested = true;
                        }
                    }
                }
            });
        });
    ui.separator();
}

impl PaneUi<'_> {
    /// The form designer for a `.slint` document. Its edits go into the document.
    fn design(&mut self, ui: &mut egui::Ui, id: DocId) {
        let Some(doc) = self.docs.get_mut(id) else {
            return;
        };
        let Some(designer) = doc.designer.as_mut() else {
            return;
        };
        let source = doc.editor.core.text();
        if ui.rect_contains_pointer(ui.max_rect()) && ui.input(|i| i.pointer.any_pressed()) {
            self.focused = Some(id);
        }
        let actions = designer.show(ui, &source, &doc.path);
        // Where the designer drew things, for view.locate (the video narrator points at
        // them, an agent reads a screenshot with them): designer.palette.Button,
        // designer.element.#0.1 (a path, as designer.tree gives it), designer.prop.text,
        // designer.field.text (its value editor; also expose.text, #id, #header, #action),
        // designer.window, designer.component.<Name>, designer.object.#0.1 (its row in
        // the Objects tree), designer.add.Menu (the inspector's Add menu, Add item…).
        {
            let ctx = ui.ctx();
            let l = &designer.layout;
            let path = crate::ide::path_key;
            for (kind, r) in &l.palette {
                crate::locate::note(ctx, format!("designer.palette.{kind}"), *r);
            }
            for (name, r) in &l.components {
                crate::locate::note(ctx, format!("designer.component.{name}"), *r);
            }
            for (p, r) in l.elements.iter().chain(&l.tray) {
                crate::locate::note(ctx, format!("designer.element.{}", path(p)), *r);
            }
            for (name, r) in &l.props {
                crate::locate::note(ctx, format!("designer.prop.{name}"), *r);
            }
            for (name, r) in &l.fields {
                crate::locate::note(ctx, format!("designer.field.{name}"), *r);
            }
            for (name, r) in &l.panels {
                crate::locate::note(ctx, format!("designer.panel.{name}"), *r);
            }
            for (p, r) in &l.objects {
                crate::locate::note(ctx, format!("designer.object.{}", path(p)), *r);
            }
            for (kind, r) in &l.adds {
                crate::locate::note(ctx, format!("designer.add.{kind}"), *r);
            }
            if let Some(r) = l.window {
                crate::locate::note(ctx, "designer.window", r);
            }
        }
        for action in actions {
            match action {
                perox_designer::Action::Edit(edits) => {
                    let edits: Vec<_> = edits.into_iter().map(|e| (e.range, e.text)).collect();
                    doc.editor.apply_byte_edits(&edits);
                }
                perox_designer::Action::Undo => doc.editor.undo(),
                perox_designer::Action::Redo => doc.editor.redo(),
                perox_designer::Action::OpenHandler {
                    form,
                    method,
                    params,
                } => {
                    self.actions.push((
                        "designer.open_handler",
                        json!({ "form": form, "method": method, "params": params }),
                    ));
                }
                perox_designer::Action::Renamed {
                    form,
                    callbacks,
                    properties,
                } => {
                    self.actions.push((
                        "designer.rename_in_code",
                        json!({ "form": form, "callbacks": callbacks, "properties": properties }),
                    ));
                }
            }
        }
    }

    fn explorer(&mut self, ui: &mut egui::Ui) {
        let Some(tree) = self.tree else {
            ui.weak("No project open.");
            if ui.button("Open Project…").clicked() {
                self.actions.push(("project.open_dialog", json!({})));
            }
            return;
        };
        let active = self
            .active_doc
            .and_then(|id| self.docs.get(id))
            .map(|d| d.path.clone());
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            // Names stay on one line, however narrow the panel (it scrolls sideways):
            // wrapped, they split mid-word ("Cargo." over "toml").
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.strong(&tree.name);
            for child in tree.children.iter().flatten() {
                self.node(ui, child, active.as_deref());
            }
        });
    }

    fn node(
        &mut self,
        ui: &mut egui::Ui,
        node: &perox_project::Node,
        active: Option<&std::path::Path>,
    ) {
        match &node.children {
            Some(children) => {
                let id = ui.make_persistent_id(("tree", &node.path));
                let default_open = node.name == "src";
                egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    id,
                    default_open,
                )
                .show_header(ui, |ui| {
                    ui.add(perox_icons::Icon::Folder.image(ui));
                    ui.label(&node.name);
                })
                .body(|ui| {
                    for c in children {
                        self.node(ui, c, active);
                    }
                });
            }
            None => {
                let is_active = active == Some(node.path.as_path());
                let state = self.git.state_of(&node.path);
                let icon = crate::icons::for_file(&node.path);
                let r = ui.add(egui::Button::selectable(
                    is_active,
                    egui::Atoms::new((
                        icon.image(ui),
                        match state {
                            Some(st) => egui::RichText::new(node.name.as_str())
                                .color(crate::git::color(ui, st)),
                            None => egui::RichText::new(node.name.as_str()),
                        },
                    )),
                ));
                if let Some(root) = self.tree.as_ref().map(|t| t.path.clone())
                    && let Ok(rel) = node.path.strip_prefix(&root)
                {
                    let rel = rel.to_string_lossy().replace('\\', "/");
                    crate::locate::note(ui.ctx(), format!("explorer.{rel}"), r.rect);
                }
                if r.clicked() {
                    self.actions
                        .push(("file.open", json!({ "path": node.path })));
                }
            }
        }
    }

    fn welcome(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let shortcut = |id| {
            keymap::shortcut_for(id)
                .map(|s| crate::keymap::label(&ctx, &s))
                .unwrap_or_default()
        };
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.15);
            ui.heading(RichText::new("PeroxIDE").size(32.0));
            ui.label("The Rust RAD IDE");
            ui.add_space(16.0);
            if ui.button("New App…").clicked() {
                self.actions.push(("project.new_dialog", json!({})));
            }
            if ui
                .button(format!(
                    "Open Project…   {}",
                    shortcut("project.open_dialog")
                ))
                .clicked()
            {
                self.actions.push(("project.open_dialog", json!({})));
            }
            if !self.recent.is_empty() && self.project_root.is_none() {
                ui.add_space(12.0);
                ui.weak("Recent");
                for p in self.recent.iter().take(6) {
                    if ui.link(p.display().to_string()).clicked() {
                        self.actions.push(("project.open", json!({ "path": p })));
                    }
                }
            }
            ui.add_space(16.0);
            // A grid doesn't centre itself: it's indented by half the room it leaves,
            // from its width the frame before.
            let width_id = ui.scope_id().with("welcome_keys_width");
            let width: f32 = ctx.data(|d| d.get_temp(width_id)).unwrap_or(0.0);
            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
                let shown = ui.vertical(|ui| {
                    egui::Grid::new("welcome_keys")
                        .num_columns(2)
                        .spacing([24.0, 6.0])
                        .show(ui, |ui| {
                            for (label, id) in [
                                ("Command palette", "view.command_palette"),
                                ("Save", "file.save"),
                                ("Build", "build.build"),
                                ("Run", "build.run"),
                                ("Settings", "app.settings"),
                            ] {
                                ui.label(label);
                                ui.monospace(shortcut(id));
                                ui.end_row();
                            }
                            ui.label("Connect Claude Code");
                            ui.label("Tools › MCP Server");
                            ui.end_row();
                        })
                        .response
                        .rect
                        .width()
                });
                if (shown.inner - width).abs() > 0.5 {
                    ctx.data_mut(|d| d.insert_temp(width_id, shown.inner));
                    ctx.request_repaint();
                }
            });
        });
    }

    fn problems(&mut self, ui: &mut egui::Ui) {
        let root = self.project_root;
        let show = |p: &std::path::Path| crate::shown_path::shown(p, root);
        let mut rows: Vec<(
            Severity,
            String,
            usize,
            usize,
            String,
            String,
            std::path::PathBuf,
        )> = Vec::new();
        for p in self.lsp.diagnostics.values().flatten() {
            rows.push((
                p.severity,
                show(&p.path),
                p.line + 1,
                p.col + 1,
                p.message.clone(),
                p.source.clone(),
                p.path.clone(),
            ));
        }
        for d in self
            .build
            .diagnostics
            .iter()
            .filter(|d| !self.lsp.already_reports(d))
        {
            let sev = match d.level {
                perox_build::Level::Error => Severity::Error,
                perox_build::Level::Warning => Severity::Warning,
                perox_build::Level::Note => Severity::Info,
            };
            if let Some(f) = &d.file {
                rows.push((
                    sev,
                    show(f),
                    d.line,
                    d.column,
                    d.message.clone(),
                    "cargo".into(),
                    f.clone(),
                ));
            }
        }
        // Errors first; then notes in the project's own files; notes pointing into Rust's
        // library or a crate last (the help that says what to change is in the project,
        // and must not drop below the fold behind them).
        let outside = |p: &std::path::Path| root.is_some_and(|r| !p.starts_with(r));
        rows.sort_by(|a, b| {
            (a.0 != Severity::Error)
                .cmp(&(b.0 != Severity::Error))
                .then(outside(&a.6).cmp(&outside(&b.6)))
                .then(a.0.cmp(&b.0))
                .then(a.1.cmp(&b.1))
                .then(a.2.cmp(&b.2))
        });
        if rows.is_empty() {
            ui.weak("No problems.");
            return;
        }
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                for (sev, file, line, col, msg, source, path) in rows {
                    let icon = match sev {
                        Severity::Error => perox_icons::Icon::CircleX,
                        Severity::Warning => perox_icons::Icon::TriangleAlert,
                        _ => perox_icons::Icon::Info,
                    };
                    let first = msg.lines().next().unwrap_or_default().to_owned();
                    let resp = ui
                        .horizontal(|ui| {
                            ui.add(icon.image(ui));
                            let r = ui.add(
                                egui::Label::new(first)
                                    .sense(egui::Sense::click())
                                    .truncate(),
                            );
                            ui.weak(format!("{file}:{line}:{col}  {source}"));
                            r
                        })
                        .inner;
                    if resp.on_hover_text(&msg).clicked() {
                        self.actions.push((
                            "file.open",
                            json!({ "path": path, "line": line, "column": col }),
                        ));
                    }
                }
            });
    }

    fn source_control(&mut self, ui: &mut egui::Ui) {
        let actions = crate::git::show(ui, self.git, self.commit_message);
        self.actions.extend(actions);
    }

    fn tests_ui(&mut self, ui: &mut egui::Ui) {
        use crate::testing::{PaneAction, Scope};
        let open = self.project_root.is_some();
        for a in crate::testing::show(ui, &mut self.build.tests, open) {
            let harness = |id: &crate::testing::TestId| json!({ "harness": id.0, "name": id.1 });
            match a {
                PaneAction::Run(Scope::All) => self.actions.push(("test.run", json!({}))),
                PaneAction::Run(Scope::Failed) => {
                    self.actions.push(("test.run", json!({ "failed": true })))
                }
                PaneAction::Run(Scope::Binary(k)) => {
                    self.actions.push(("test.run", json!({ "harness": k })))
                }
                PaneAction::Run(Scope::Prefix { binary, prefix }) => self
                    .actions
                    .push(("test.run", json!({ "harness": binary, "prefix": prefix }))),
                PaneAction::Run(Scope::Test(id)) => self.actions.push(("test.run", harness(&id))),
                PaneAction::Discover => self.actions.push(("test.discover", json!({}))),
                PaneAction::Stop => self.actions.push(("build.stop", json!({}))),
                PaneAction::Open(id) => self.actions.push(("test.go_to", harness(&id))),
                PaneAction::Debug(id) => self
                    .actions
                    .push(("debug.start", json!({ "harness": id.0, "test": id.1 }))),
                PaneAction::Select(id) => self.build.tests.selected = Some(id),
                PaneAction::OpenAt(file, line) => {
                    // Paths in panics are relative to the package; try the project root.
                    let path = match self.project_root {
                        Some(r) if file.is_relative() => r.join(file),
                        _ => file,
                    };
                    self.actions
                        .push(("file.open", json!({ "path": path, "line": line })));
                }
            }
        }
    }

    fn debug_ui(&mut self, ui: &mut egui::Ui) {
        for a in crate::debug::show(ui, self.debug, self.project_root) {
            match a {
                crate::debug::PaneAction::Command(id, args) => self.actions.push((id, args)),
                crate::debug::PaneAction::Open(path, line) => self
                    .actions
                    .push(("file.open", json!({ "path": path, "line": line }))),
            }
        }
    }

    fn references_ui(&mut self, ui: &mut egui::Ui) {
        if self.references.is_empty() {
            ui.weak("No references. Put the cursor on a name and press ⇧F12.");
            return;
        }
        let root = self.project_root;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                for (path, line, col, text) in self.references {
                    let shown = crate::shown_path::shown(path, root);
                    let resp = ui
                        .horizontal(|ui| {
                            ui.weak(format!("{shown}:{line}"));
                            ui.add(
                                egui::Label::new(RichText::new(text.trim()).monospace())
                                    .sense(egui::Sense::click())
                                    .truncate(),
                            )
                        })
                        .inner;
                    if resp.clicked() {
                        self.actions.push((
                            "file.open",
                            json!({ "path": path, "line": line, "column": col }),
                        ));
                    }
                }
            });
    }

    fn output(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| match self.build.running() {
            Some(k) => {
                crate::perf::spinner(ui);
                ui.label(format!("cargo {}", k.verb()));
                if ui
                    .add(egui::Button::image_and_text(
                        perox_icons::Icon::Square.image(ui),
                        "Stop",
                    ))
                    .clicked()
                {
                    self.actions.push(("build.stop", json!({})));
                }
            }
            None => match self.build.last {
                Some((k, _)) if self.build.stopped => {
                    ui.add(perox_icons::Icon::Square.image(ui));
                    ui.label(format!("cargo {} stopped", k.verb()));
                }
                Some((k, true)) => {
                    ui.add(perox_icons::Icon::CircleCheck.image(ui));
                    ui.label(format!("cargo {} finished", k.verb()));
                }
                Some((k, false)) => {
                    ui.add(perox_icons::Icon::CircleX.image(ui));
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        format!("cargo {} failed", k.verb()),
                    );
                }
                None => {
                    ui.weak("Build output appears here.");
                }
            },
        });
        ui.separator();
        egui::ScrollArea::both()
            .stick_to_bottom(true)
            .auto_shrink(false)
            .show(ui, |ui| {
                for line in &self.build.output {
                    ui.add(egui::Label::new(RichText::new(line).monospace()).extend());
                }
            });
    }
}

fn activity(ui: &mut egui::Ui, log: &Activity) {
    egui::ScrollArea::vertical()
        .stick_to_bottom(true)
        .auto_shrink(false)
        .show(ui, |ui| {
            for e in log.iter() {
                ui.horizontal(|ui| {
                    ui.weak(&e.time);
                    if e.agent {
                        ui.colored_label(ui.visuals().warn_fg_color, "agent");
                    } else {
                        ui.weak("you");
                    }
                    ui.monospace(&e.text);
                });
            }
        });
}

/// The name of the project folder a file is in (the nearest folder with a Cargo.toml).
fn other_project_name(dir: &std::path::Path) -> Option<String> {
    dir.ancestors()
        .find(|d| d.join("Cargo.toml").is_file())
        .or(Some(dir))
        .and_then(|d| d.file_name())
        .map(|n| n.to_string_lossy().into_owned())
}
