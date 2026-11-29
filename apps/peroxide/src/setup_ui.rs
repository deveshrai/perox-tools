//! Tools › Set Up: what building apps needs, whether it's there, and one button that
//! gets what's missing (see `perox_build::setup`). Checked in the background at start;
//! the window opens by itself when something builds can't do without is missing.

use std::sync::mpsc::{self, Receiver};

use eframe::egui;
use perox_build::setup::{self, Check, Fix};
use serde_json::{Value, json};

use crate::commands::AppState;

#[derive(Debug, Default)]
pub struct Setup {
    /// The last checks, if they've run.
    pub checks: Option<Vec<Check>>,
    running: Option<Receiver<Vec<Check>>>,
    /// The window is open.
    pub open: bool,
    /// Open it when the first checks find something required missing.
    open_if_missing: bool,
    /// What the last Install did.
    pub note: String,
}

impl Setup {
    /// Runs the checks on another thread (they start programs: a second or so).
    pub fn refresh(&mut self, ctx: &egui::Context) {
        if self.running.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(setup::checks());
            ctx.request_repaint();
        });
        self.running = Some(rx);
    }

    /// At start: check, and open the window if something required is missing.
    pub fn start(&mut self, ctx: &egui::Context) {
        self.open_if_missing = true;
        self.refresh(ctx);
    }

    pub fn is_checking(&self) -> bool {
        self.running.is_some()
    }

    /// Picks up finished checks.
    pub fn poll(&mut self) {
        if let Some(rx) = &self.running
            && let Ok(c) = rx.try_recv()
        {
            if std::mem::take(&mut self.open_if_missing) && c.iter().any(|c| c.required && !c.ok) {
                self.open = true;
            }
            self.checks = Some(c);
            self.running = None;
        }
    }

    pub fn status_json(&self) -> Value {
        json!({
            "checking": self.is_checking(),
            "checks": self.checks.as_ref().map(|c| c.iter().map(|c| json!({
                "id": c.id, "title": c.title, "required": c.required, "ok": c.ok,
                "detail": c.detail, "fix": c.fix.as_ref().map(Fix::describe),
            })).collect::<Vec<_>>()),
        })
    }
}

/// Install What's Missing: the crates are copied here; Apple's installer is started;
/// everything else is typed into the terminal panel, one line, where it can ask for a
/// password. Returns what it did.
pub fn install(s: &mut AppState) -> Result<Vec<String>, String> {
    let checks = s.setup.checks.clone().unwrap_or_else(setup::checks);
    let mut did = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    let mut opened: Vec<(String, Vec<String>)> = Vec::new();
    for c in checks.iter().filter(|c| !c.ok) {
        match &c.fix {
            Some(Fix::SeedCrates) => {
                let n = setup::seed_crates()?;
                did.push(format!("{}: copied {n} files", c.title));
            }
            Some(Fix::Open { program, args }) => {
                // Once: the command line tools give both the linker and the debugger.
                if !opened.iter().any(|(p, a)| p == program && a == args) {
                    std::process::Command::new(program)
                        .args(args)
                        .spawn()
                        .map_err(|e| format!("Couldn't run {program}: {e}"))?;
                    opened.push((program.clone(), args.clone()));
                    did.push(format!("{}: started {program} {}", c.title, args.join(" ")));
                }
            }
            Some(Fix::Terminal(line)) => {
                if !lines.contains(line) {
                    lines.push(line.clone());
                }
                did.push(format!("{}: in the terminal", c.title));
            }
            None => did.push(format!("{}: nothing to install it with here", c.title)),
        }
    }
    if !lines.is_empty() {
        let sep = if cfg!(windows) { "; " } else { " && " };
        let line = lines.join(sep);
        crate::ide::type_in_terminal(s, &line).map_err(|e| e.to_string())?;
    }
    s.setup.note = if did.is_empty() {
        "Everything's there.".into()
    } else {
        format!("{}. Check Again when they've finished.", did.join("; "))
    };
    Ok(did)
}

/// The window.
pub fn show(ctx: &egui::Context, s: &mut AppState) {
    s.setup.poll();
    if !s.setup.open {
        return;
    }
    let mut open = true;
    let mut install_clicked = false;
    let mut refresh = false;
    egui::Window::new("Set Up")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(520.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.label("What building apps needs on this computer.");
            ui.add_space(6.0);
            match &s.setup.checks {
                None => {
                    ui.horizontal(|ui| {
                        crate::perf::spinner(ui);
                        ui.label("Checking…");
                    });
                }
                Some(checks) => {
                    egui::Grid::new("setup-checks")
                        .num_columns(2)
                        .spacing([10.0, 8.0])
                        .show(ui, |ui| {
                            for c in checks {
                                let (mark, color) = if c.ok {
                                    ("✓", egui::Color32::from_rgb(46, 158, 91))
                                } else if c.required {
                                    ("✗", egui::Color32::from_rgb(208, 69, 58))
                                } else {
                                    ("–", ui.visuals().weak_text_color())
                                };
                                ui.label(egui::RichText::new(mark).color(color).strong());
                                ui.vertical(|ui| {
                                    ui.strong(c.title);
                                    ui.weak(&c.detail);
                                    if let Some(f) = c.fix.as_ref().filter(|_| !c.ok) {
                                        ui.small(f.describe());
                                    }
                                });
                                ui.end_row();
                            }
                        });
                    ui.add_space(8.0);
                    let missing = checks.iter().any(|c| !c.ok && c.fix.is_some());
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(missing, egui::Button::new("Install What's Missing"))
                            .clicked()
                        {
                            install_clicked = true;
                        }
                        if ui.button("Check Again").clicked() {
                            refresh = true;
                        }
                    });
                    if !s.setup.note.is_empty() {
                        ui.add_space(4.0);
                        ui.label(&s.setup.note);
                    }
                }
            }
        });
    s.setup.open = open;
    if install_clicked {
        if let Err(e) = install(s) {
            s.setup.note = e;
        }
        refresh = true;
    }
    if refresh {
        s.setup.checks = None;
        s.setup.refresh(ctx);
    }
}
