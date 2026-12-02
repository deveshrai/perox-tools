//! Recording the IDE for tutorials and docs: `record.start` saves every frame the IDE
//! draws (PNG, at a steady rate), with the time each was drawn, until `record.stop`;
//! `demo.keys` and `demo.caption` show, on screen, the shortcut being pressed and a
//! caption, so a viewer sees what's happening. Frames come from the IDE's own drawing, so
//! a recording works with the screen locked and shows nothing but the IDE.

use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;

#[derive(Debug, Default)]
pub struct Recorder {
    active: Option<Active>,
    /// Keeps macOS from napping the IDE while it records (see `keep_awake`).
    awake: Option<Awake>,
    /// A shortcut shown in the corner, until then.
    keys: Option<(String, Instant)>,
    /// A caption along the bottom, until then.
    caption: Option<(String, Instant)>,
}

#[derive(Debug)]
struct Active {
    dir: PathBuf,
    interval: Duration,
    started: Instant,
    next: Instant,
    count: u64,
    send: Sender<(u64, f64, Arc<egui::ColorImage>)>,
    /// Frames written so far (by the encoder threads).
    written: Arc<Mutex<u64>>,
}

impl Recorder {
    pub fn is_recording(&self) -> bool {
        self.active.is_some()
    }

    /// Starts saving frames to `dir` (made if needed), `fps` a second.
    pub fn start(&mut self, dir: PathBuf, fps: f64) -> Result<(), String> {
        if self.active.is_some() {
            return Err("Already recording: record.stop first.".into());
        }
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let index = std::fs::File::create(dir.join("frames.txt"))
            .map_err(|e| format!("{}: {e}", dir.display()))?;
        let index = Arc::new(Mutex::new(index));
        let written = Arc::new(Mutex::new(0u64));
        let (send, recv) = mpsc::channel::<(u64, f64, Arc<egui::ColorImage>)>();
        let recv = Arc::new(Mutex::new(recv));
        // PNG encoding is the slow part: several threads, at low priority, so they
        // never take time from drawing the IDE (each frame's capture is copied out on
        // the UI thread, and a starved UI thread draws fewer frames).
        for _ in 0..8 {
            let (recv, index, written, dir) =
                (recv.clone(), index.clone(), written.clone(), dir.clone());
            std::thread::spawn(move || {
                loop {
                    let next = recv.lock().map(|r| r.recv());
                    let Ok(Ok((n, t, img))) = next else { break };
                    let [w, h] = img.size;
                    let bytes: Vec<u8> = img
                        .pixels
                        .iter()
                        .flat_map(|p| [p.r(), p.g(), p.b()])
                        .collect();
                    let path = dir.join(format!("frame-{n:06}.png"));
                    let ok = std::fs::File::create(&path).ok().and_then(|f| {
                        let enc = image::codecs::png::PngEncoder::new_with_quality(
                            std::io::BufWriter::new(f),
                            image::codecs::png::CompressionType::Fast,
                            image::codecs::png::FilterType::Sub,
                        );
                        image::ImageEncoder::write_image(
                            enc,
                            &bytes,
                            w as u32,
                            h as u32,
                            image::ExtendedColorType::Rgb8,
                        )
                        .ok()
                    });
                    if ok.is_some() {
                        if let Ok(mut f) = index.lock() {
                            let _ = writeln!(f, "{n} {t:.4}");
                        }
                        if let Ok(mut c) = written.lock() {
                            *c += 1;
                        }
                    }
                }
            });
        }
        if self.awake.is_none() {
            self.awake = Some(keep_awake());
        }
        let now = Instant::now();
        self.active = Some(Active {
            dir,
            interval: Duration::from_secs_f64(1.0 / fps.clamp(1.0, 60.0)),
            started: now,
            next: now,
            count: 0,
            send,
            written,
        });
        Ok(())
    }

    /// Stops; returns (frames asked for, seconds). The last frames finish writing just
    /// after.
    pub fn stop(&mut self) -> Option<(u64, f64, PathBuf)> {
        let a = self.active.take()?;
        Some((a.count, a.started.elapsed().as_secs_f64(), a.dir))
    }

    /// Seconds since recording started (to line narration up with what's shown).
    pub fn elapsed(&self) -> Option<f64> {
        self.active
            .as_ref()
            .map(|a| a.started.elapsed().as_secs_f64())
    }

    pub fn written(&self) -> Option<u64> {
        self.active
            .as_ref()
            .and_then(|a| a.written.lock().ok().map(|c| *c))
    }

    pub fn show_keys(&mut self, keys: &str, secs: f64) {
        self.keys = Some((keys.to_owned(), Instant::now() + shown_for(secs)));
    }

    pub fn show_caption(&mut self, text: &str, secs: f64) {
        self.caption =
            (!text.is_empty()).then(|| (text.to_owned(), Instant::now() + shown_for(secs)));
    }

    /// Each frame, after everything else is drawn: the overlays, then (when it's time)
    /// the frame is asked for.
    pub fn frame(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if self.keys.as_ref().is_some_and(|(_, until)| now > *until) {
            self.keys = None;
        }
        if self.caption.as_ref().is_some_and(|(_, until)| now > *until) {
            self.caption = None;
        }
        if let Some((keys, until)) = &self.keys {
            egui::Area::new(egui::Id::unique("demo-keys"))
                .order(egui::Order::Tooltip)
                .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-28.0, -64.0))
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(egui::Color32::from_black_alpha(215))
                        .corner_radius(10.0)
                        .inner_margin(egui::Margin::symmetric(18, 10))
                        .show(ui, |ui| {
                            // One line, as wide as it needs (an Area would otherwise wrap it narrow).
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            ui.label(
                                egui::RichText::new(keys)
                                    .size(30.0)
                                    .color(egui::Color32::WHITE)
                                    .strong(),
                            );
                        });
                });
            ctx.request_repaint_after(until.saturating_duration_since(now));
        }
        if let Some((text, until)) = &self.caption {
            egui::Area::new(egui::Id::unique("demo-caption"))
                .order(egui::Order::Tooltip)
                .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -64.0))
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(egui::Color32::from_rgba_unmultiplied(194, 96, 47, 235))
                        .corner_radius(10.0)
                        .inner_margin(egui::Margin::symmetric(22, 12))
                        .show(ui, |ui| {
                            // One line, as wide as it needs (an Area would otherwise wrap it narrow).
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            ui.label(
                                egui::RichText::new(text)
                                    .size(24.0)
                                    .color(egui::Color32::WHITE)
                                    .strong(),
                            );
                        });
                });
            ctx.request_repaint_after(until.saturating_duration_since(now));
        }
        let Some(a) = &mut self.active else { return };
        if now >= a.next {
            let n = a.count;
            a.count += 1;
            let t = now.duration_since(a.started).as_secs_f64();
            let send = a.send.clone();
            ctx.request_screenshot(move |img| {
                let _ = send.send((n, t, img));
            });
            // Steady: the next one a fixed step after this one was due.
            a.next += a.interval;
            if a.next < now {
                a.next = now + a.interval;
            }
        }
        ctx.request_repaint_after(a.next.saturating_duration_since(now));
    }
}

/// macOS naps an app that isn't in front: after half a minute or so its timers slow
/// and it draws a few frames a second, and a recording made in the background (as the
/// tutorial videos are) turns choppy. While the IDE records, it tells macOS it's doing
/// work a person is waiting for. Kept until the IDE quits (ending it early is unsafe
/// in the bindings, and a recording IDE quits when it's done).
#[cfg(target_os = "macos")]
pub(crate) struct Awake(
    #[allow(dead_code)]
    objc2::rc::Retained<objc2::runtime::ProtocolObject<dyn objc2::runtime::NSObjectProtocol>>,
);

#[cfg(not(target_os = "macos"))]
pub(crate) struct Awake;

impl std::fmt::Debug for Awake {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Awake")
    }
}

#[cfg(target_os = "macos")]
fn keep_awake() -> Awake {
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};
    Awake(
        NSProcessInfo::processInfo().beginActivityWithOptions_reason(
            NSActivityOptions::UserInitiated | NSActivityOptions::LatencyCritical,
            &NSString::from_str("Recording the IDE"),
        ),
    )
}

#[cfg(not(target_os = "macos"))]
fn keep_awake() -> Awake {
    Awake
}

/// While agents work through the IDE: no napping, so their commands run at full speed
/// with the window in the background (napped, each designer edit took seven times as
/// long, measured: 8-10 s for twenty edits, 1.1-1.5 s held awake). The Mac may still
/// sleep. Held until the IDE quits; an idle IDE draws
/// nothing, so it costs next to nothing.
#[cfg(target_os = "macos")]
pub(crate) fn keep_awake_for_agents() -> Awake {
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};
    Awake(
        NSProcessInfo::processInfo().beginActivityWithOptions_reason(
            NSActivityOptions::UserInitiatedAllowingIdleSystemSleep
                | NSActivityOptions::LatencyCritical,
            &NSString::from_str("An agent is using PeroxIDE"),
        ),
    )
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn keep_awake_for_agents() -> Awake {
    Awake
}

/// How long a caption or key badge shows: `secs`, kept to 0–10 minutes (a negative or
/// endless time from an agent panicked in Duration).
fn shown_for(secs: f64) -> Duration {
    Duration::from_secs_f64(if secs.is_finite() {
        secs.clamp(0.0, 600.0)
    } else {
        0.0
    })
}
