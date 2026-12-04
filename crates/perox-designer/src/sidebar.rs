//! Collapsible sidebars: the IDE's Explorer, and the designer's widgets library and its
//! Objects and properties. A collapsed sidebar isn't closed: it leaves a thin strip with
//! a button that opens it again. Which are collapsed is kept in egui's memory under
//! [`id`]; the IDE saves it in its settings and sets it at start.
use eframe::egui::{self, Id};
use perox_icons::Icon;

/// The sidebars, by the names the IDE's `view.collapse` and settings use.
pub const EXPLORER: &str = "explorer";
pub const WIDGETS: &str = "widgets";
pub const OBJECTS: &str = "objects";
pub const ALL: [&str; 3] = [EXPLORER, WIDGETS, OBJECTS];

/// How wide a collapsed sidebar's strip is, in points.
pub const STRIP: f32 = 28.0;

pub fn id(name: &str) -> Id {
    Id::unique(("perox_sidebar_collapsed", name))
}

pub fn collapsed(ctx: &egui::Context, name: &str) -> bool {
    ctx.data(|d| d.get_temp(id(name))).unwrap_or(false)
}

pub fn set_collapsed(ctx: &egui::Context, name: &str, collapsed: bool) {
    ctx.data_mut(|d| d.insert_temp(id(name), collapsed));
    ctx.request_repaint();
}

/// What a sidebar is called in tooltips.
pub fn label(name: &str) -> &'static str {
    match name {
        EXPLORER => "Explorer",
        WIDGETS => "Widgets",
        OBJECTS => "Objects and properties",
        _ => "sidebar",
    }
}

/// The small button at the top of an open sidebar that collapses it (towards `left` or
/// the right).
pub fn collapse_button(ui: &mut egui::Ui, name: &str, left: bool) {
    let icon = if left {
        Icon::PanelLeftClose
    } else {
        Icon::PanelRightClose
    };
    let r = ui
        .add(egui::Button::image(icon.image(ui)).frame(false))
        .on_hover_text(format!("Collapse {}", label(name)));
    if r.clicked() {
        set_collapsed(ui.ctx(), name, true);
    }
}

/// A collapsed sidebar: the strip's contents, a button that opens it.
pub fn strip(ui: &mut egui::Ui, name: &str, left: bool) {
    ui.add_space(4.0);
    ui.vertical_centered(|ui| {
        let icon = if left {
            Icon::PanelLeftOpen
        } else {
            Icon::PanelRightOpen
        };
        let r = ui
            .add(egui::Button::image(icon.image(ui)).frame(false))
            .on_hover_text(format!("Show {}", label(name)));
        if r.clicked() {
            set_collapsed(ui.ctx(), name, false);
        }
    });
}
