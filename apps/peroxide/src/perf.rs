//! How fast the IDE draws: each frame's time, how many frames, and memory. Shown by
//! View → Performance Overlay and reported by `perf.stats` over MCP, so slowdowns are
//! measured, not guessed.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::{Value, json};

/// When the process started (as near as `main` knows), and how long until the first
/// frame was drawn and the IDE could be used.
static STARTED: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
static FIRST_FRAME: std::sync::OnceLock<Duration> = std::sync::OnceLock::new();

/// Call first thing in `main`.
pub fn started() {
    STARTED.get_or_init(Instant::now);
}

/// Frames kept: the last few seconds' worth at most.
const KEEP: Duration = Duration::from_secs(10);

#[derive(Debug, Default)]
pub struct Perf {
    /// When each frame started and how long it took to build.
    frames: VecDeque<(Instant, Duration)>,
    pub overlay: bool,
    /// The slowest frame since `perf.stats { reset: true }`, and when.
    worst: Option<(Duration, Instant)>,
    since: Option<Instant>,
    /// Who asked for each recent frame (egui's repaint causes: file and line).
    causes: VecDeque<(Instant, Vec<String>)>,
    /// Frames still to force (`perf.bench`), to measure what drawing the window costs.
    pub bench_left: u32,
    /// The overlay's memory line, refreshed every couple of seconds (asking costs a `ps`).
    memory_line: std::cell::RefCell<Option<(Instant, String)>>,
}

/// How often background work (rust-analyzer, cargo, tests) may wake the window: often
/// enough to look live, rarely enough not to redraw hundreds of times a second while
/// rust-analyzer indexes a big workspace.
pub const WAKE: Duration = Duration::from_millis(50);

/// A busy indicator that turns at 10 frames a second (egui's own asks for every frame,
/// which kept the IDE redrawing as fast as the screen allows while anything was busy).
pub fn spinner(ui: &mut egui::Ui) -> egui::Response {
    let size = ui.text_style_height(&egui::TextStyle::Body);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        let t = ui.input(|i| i.time);
        let step = (t * 10.0).floor();
        let start = step * 0.6;
        let radius = rect.height() / 2.0 - 2.0;
        let points: Vec<egui::Pos2> = (0..=16)
            .map(|i| {
                let a = start + i as f64 / 16.0 * std::f64::consts::PI * 1.4;
                rect.center() + radius * egui::vec2(a.cos() as f32, a.sin() as f32)
            })
            .collect();
        ui.painter().add(egui::Shape::line(
            points,
            egui::Stroke::new(2.0, ui.visuals().strong_text_color()),
        ));
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
    response
}

/// The process's resident memory, in megabytes.
pub fn resident_mb() -> Option<f64> {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()?;
    let kb: f64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    Some(kb / 1024.0)
}

/// Memory of the processes the IDE started and still runs (rust-analyzer and its
/// macro servers, cargo, the app being run), in megabytes, by program name. They count
/// toward what the IDE costs: rust-analyzer usually far more than the window.
pub fn helpers_mb() -> Vec<(String, f64)> {
    let Ok(out) = std::process::Command::new("ps")
        .args(["-axo", "pid=,ppid=,rss=,comm="])
        .output()
    else {
        return Vec::new();
    };
    let rows: Vec<(u32, u32, f64, String)> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let pid = f.next()?.parse().ok()?;
            let ppid = f.next()?.parse().ok()?;
            let kb: f64 = f.next()?.parse().ok()?;
            let comm = f.collect::<Vec<_>>().join(" ");
            let name = comm.rsplit('/').next().unwrap_or(&comm).to_owned();
            Some((pid, ppid, kb / 1024.0, name))
        })
        .collect();
    // Descendants of this process, any depth.
    let mut ours = vec![std::process::id()];
    let mut i = 0;
    while i < ours.len() {
        let parent = ours[i];
        ours.extend(rows.iter().filter(|r| r.1 == parent).map(|r| r.0));
        i += 1;
    }
    let mut by_name: std::collections::BTreeMap<String, f64> = Default::default();
    for (pid, _, mb, name) in &rows {
        if *pid != std::process::id() && ours.contains(pid) {
            *by_name.entry(name.clone()).or_default() += mb;
        }
    }
    let mut v: Vec<(String, f64)> = by_name.into_iter().filter(|(_, mb)| *mb >= 1.0).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}

impl Perf {
    /// Notes what asked for the frame that just ran.
    pub fn record_causes(&mut self, ctx: &egui::Context, at: Instant) {
        let c: Vec<String> = ctx
            .repaint_causes()
            .iter()
            .map(|c| format!("{}:{}", c.file, c.line))
            .collect();
        self.causes.push_back((at, c));
        while self
            .causes
            .front()
            .is_some_and(|(t, _)| at.duration_since(*t) > KEEP)
        {
            self.causes.pop_front();
        }
    }

    pub fn record(&mut self, start: Instant, took: Duration) {
        if let Some(t) = STARTED.get() {
            FIRST_FRAME.get_or_init(|| t.elapsed());
        }
        self.frames.push_back((start, took));
        while self
            .frames
            .front()
            .is_some_and(|(t, _)| start.duration_since(*t) > KEEP)
        {
            self.frames.pop_front();
        }
        if self.worst.is_none_or(|(w, _)| took > w) {
            self.worst = Some((took, start));
        }
        self.since.get_or_insert(start);
    }

    pub fn reset(&mut self) {
        self.frames.clear();
        self.causes.clear();
        self.worst = None;
        self.since = Some(Instant::now());
    }

    /// Frames in the last `window`, with their times in milliseconds, sorted.
    fn recent(&self, window: Duration) -> Vec<f64> {
        let now = Instant::now();
        let mut ms: Vec<f64> = self
            .frames
            .iter()
            .filter(|(t, _)| now.duration_since(*t) <= window)
            .map(|(_, d)| d.as_secs_f64() * 1000.0)
            .collect();
        ms.sort_by(f64::total_cmp);
        ms
    }

    pub fn stats(&self, window: Duration) -> Value {
        let ms = self.recent(window);
        let pct = |p: f64| {
            ms.get(((ms.len() as f64 - 1.0) * p).round() as usize)
                .copied()
                .unwrap_or(0.0)
        };
        let mean = if ms.is_empty() {
            0.0
        } else {
            ms.iter().sum::<f64>() / ms.len() as f64
        };
        let r = |v: f64| (v * 100.0).round() / 100.0;
        // What kept asking for frames, most often first.
        let now = Instant::now();
        let mut counts: std::collections::HashMap<&str, usize> = Default::default();
        for (_, cs) in self
            .causes
            .iter()
            .filter(|(t, _)| now.duration_since(*t) <= window)
        {
            for c in cs {
                *counts.entry(c.as_str()).or_default() += 1;
            }
        }
        let mut causes: Vec<(&str, usize)> = counts.into_iter().collect();
        causes.sort_by_key(|c| std::cmp::Reverse(c.1));
        causes.truncate(8);
        json!({
            "repaint_causes": causes.iter().map(|(c, n)| json!({ "at": c, "frames": n })).collect::<Vec<_>>(),
            "window_s": window.as_secs_f64(),
            "frames": ms.len(),
            "fps": r(ms.len() as f64 / window.as_secs_f64()),
            "frame_ms": { "mean": r(mean), "p50": r(pct(0.5)), "p95": r(pct(0.95)), "max": r(pct(1.0)) },
            "slowest_since_reset_ms": self.worst.map(|(d, _)| r(d.as_secs_f64() * 1000.0)),
            "startup_ms": FIRST_FRAME.get().map(|d| r(d.as_secs_f64() * 1000.0)),
            "memory_mb": resident_mb().map(r),
            "helpers_mb": helpers_mb().into_iter().map(|(n, mb)| (n, json!(r(mb)))).collect::<serde_json::Map<_, _>>(),
        })
    }

    /// While benchmarking: asks for the next frame.
    pub fn tick(&mut self, ctx: &egui::Context) {
        if self.bench_left > 0 {
            self.bench_left -= 1;
            ctx.request_repaint();
        }
    }

    /// A small panel in the corner: frame time and frames per second, live.
    pub fn show(&self, ctx: &egui::Context) {
        if !self.overlay {
            return;
        }
        let ms = self.recent(Duration::from_secs(1));
        let last = self
            .frames
            .back()
            .map_or(0.0, |(_, d)| d.as_secs_f64() * 1000.0);
        let max = ms.last().copied().unwrap_or(0.0);
        egui::Area::new(egui::Id::unique("perf-overlay"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-8.0, 40.0))
            .interactable(false)
            .show(ctx, |ui| {
                let mut line = self.memory_line.borrow_mut();
                if line
                    .as_ref()
                    .is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(2))
                {
                    let ide = resident_mb().unwrap_or(0.0);
                    let helpers: f64 = helpers_mb().iter().map(|(_, mb)| mb).sum();
                    *line = Some((
                        Instant::now(),
                        format!("{ide:>5.0} MB IDE\n{helpers:>5.0} MB helpers"),
                    ));
                }
                let memory = line.as_ref().map_or("", |(_, l)| l.as_str());
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.monospace(format!(
                        "{:>5.1} ms frame\n{:>5.1} ms max (1 s)\n{:>5} fps\n{memory}",
                        last,
                        max,
                        ms.len()
                    ));
                });
            });
        // While shown, keep measuring.
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}
