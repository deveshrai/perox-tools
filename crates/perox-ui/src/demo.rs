//! Recording the running app for tutorial videos. PeroxIDE's recorder runs apps with
//! `PEROX_DEMO_DIR=<folder>`; each run gets a folder of its own in it (`run-<ms>`), and
//! the first window
//!
//! - saves a frame of itself `PEROX_DEMO_FPS` times a second (default 30) as
//!   `frame-000000.png`…, listed in `frames.txt` with the wall-clock time each was taken
//!   (seconds since 1970, so the video can line it up with the IDE's own recording);
//! - follows `PEROX_DEMO_INPUT` (a text file the recorder appends to, one command a
//!   line), so a video can click and type in the real app:
//!   (from where the file ends when the app starts: an earlier run's commands aren't
//!   replayed) `move X Y`, `click X Y`, `press X Y`, `release X Y`, `scroll X Y DY`,
//!   `text WORDS…` and `key NAME` (Return, Tab, Backspace, Escape, Left, Right, Up,
//!   Down, Home, End, Delete). X and Y are fractions of the window (0..1, from its top
//!   left), so a script doesn't depend on the window's size;
//! - writes what it did, with times, to `input.txt` (for the drawn mouse pointer), and
//!   its size to `window.txt`.
//!
//! The generated `connect` calls [`arm`]; without the variable it does nothing.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};

static ARMED: AtomicBool = AtomicBool::new(false);

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// Starts recording `ui`'s window, if asked for (once per run).
pub fn arm<C: ComponentHandle + 'static>(ui: &C) {
    let Some(base) = std::env::var_os("PEROX_DEMO_DIR").map(PathBuf::from) else {
        return;
    };
    if ARMED.swap(true, Ordering::SeqCst) {
        return;
    }
    let dir = base.join(format!("run-{}", (now() * 1000.0) as u64));
    keep_awake();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("demo: {}: {e}", dir.display());
        return;
    }
    let fps: f64 = std::env::var("PEROX_DEMO_FPS")
        .ok()
        .and_then(|f| f.parse().ok())
        .unwrap_or(30.0_f64)
        .clamp(1.0, 60.0);
    let input = std::env::var_os("PEROX_DEMO_INPUT").map(PathBuf::from);

    // Frames are encoded off the UI thread, by a few threads (PNG encoding is the slow
    // part: one thread manages about 15 a second, and frames still queued when the app
    // is stopped are lost), with fast compression.
    type Shot = (u64, f64, slint::SharedPixelBuffer<slint::Rgba8Pixel>);
    let (send, recv) = mpsc::channel::<Shot>();
    let recv = std::sync::Arc::new(std::sync::Mutex::new(recv));
    let index = std::fs::File::create(dir.join("frames.txt"))
        .ok()
        .map(|f| std::sync::Arc::new(std::sync::Mutex::new(f)));
    for _ in 0..4 {
        let (recv, index, frames_dir) = (recv.clone(), index.clone(), dir.clone());
        std::thread::spawn(move || {
            loop {
                let next = recv.lock().map(|r| r.recv());
                let Ok(Ok((n, t, shot))) = next else { break };
                let path = frames_dir.join(format!("frame-{n:06}.png"));
                let saved = std::fs::File::create(&path).ok().and_then(|f| {
                    let enc = image::codecs::png::PngEncoder::new_with_quality(
                        std::io::BufWriter::new(f),
                        image::codecs::png::CompressionType::Fast,
                        image::codecs::png::FilterType::Sub,
                    );
                    image::ImageEncoder::write_image(
                        enc,
                        shot.as_bytes(),
                        shot.width(),
                        shot.height(),
                        image::ExtendedColorType::Rgba8,
                    )
                    .ok()
                });
                if saved.is_some()
                    && let Some(index) = &index
                    && let Ok(mut f) = index.lock()
                {
                    let _ = writeln!(f, "{n} {t:.4}");
                }
            }
        });
    }

    let log = std::fs::File::create(dir.join("input.txt")).ok();
    let mut state = State {
        n: 0,
        send,
        input,
        offset: 0,
        log,
        dir,
        sized: false,
        errors: 0,
        ticks: 0,
        snap_ms: 0.0,
    };
    if let Some(path) = &state.input {
        state.offset = std::fs::metadata(path).map_or(0, |m| m.len());
    }
    let weak = ui.as_weak();
    let timer = Box::leak(Box::new(slint::Timer::default()));
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_secs_f64(1.0 / fps),
        move || {
            if let Some(ui) = weak.upgrade() {
                state.tick(ui.window());
            }
        },
    );
}

struct State {
    n: u64,
    send: mpsc::Sender<(u64, f64, slint::SharedPixelBuffer<slint::Rgba8Pixel>)>,
    input: Option<PathBuf>,
    offset: u64,
    log: Option<std::fs::File>,
    dir: PathBuf,
    sized: bool,
    errors: u64,
    ticks: u64,
    /// Time spent taking snapshots, for the log.
    snap_ms: f64,
}

impl State {
    fn tick(&mut self, window: &slint::Window) {
        self.ticks += 1;
        if self.ticks.is_multiple_of(150) {
            self.note(&format!(
                "{} ticks, {} frames, snapshots {:.1} ms on average",
                self.ticks,
                self.n,
                self.snap_ms / self.ticks as f64
            ));
        }
        for line in self.new_lines() {
            self.run(window, &line);
        }
        let t = now();
        let started = std::time::Instant::now();
        let shot = window.take_snapshot();
        self.snap_ms += started.elapsed().as_secs_f64() * 1000.0;
        if let Err(e) = &shot {
            self.errors += 1;
            if self.errors <= 3 || self.errors.is_multiple_of(100) {
                let msg = format!("no frame ({} so far): {e}", self.errors);
                self.note(&msg);
            }
        }
        if let Ok(shot) = shot {
            if !self.sized {
                let scale = window.scale_factor();
                let _ = std::fs::write(
                    self.dir.join("window.txt"),
                    format!(
                        "{} {} {scale}\n",
                        shot.width() as f32 / scale,
                        shot.height() as f32 / scale
                    ),
                );
                self.sized = true;
            }
            let _ = self.send.send((self.n, t, shot));
            self.n += 1;
        }
    }

    /// A line in the run's log.txt (the app's own output goes wherever its runner
    /// sends it).
    fn note(&self, msg: &str) {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("log.txt"))
        {
            let _ = writeln!(f, "{:.3} {msg}", now());
        }
    }

    /// Lines appended to the input file since last time.
    fn new_lines(&mut self) -> Vec<String> {
        let Some(path) = &self.input else {
            return Vec::new();
        };
        let Ok(mut f) = std::fs::File::open(path) else {
            return Vec::new();
        };
        use std::io::Seek;
        if f.seek(std::io::SeekFrom::Start(self.offset)).is_err() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut reader = std::io::BufReader::new(f);
        let mut line = String::new();
        // Only whole lines: a line still being written waits for the next tick.
        while let Ok(read) = reader.read_line(&mut line) {
            if read == 0 || !line.ends_with('\n') {
                break;
            }
            self.offset += read as u64;
            // Only the line ending: `text ` types a space.
            out.push(line.trim_end_matches(['\n', '\r']).to_owned());
            line.clear();
        }
        out
    }

    fn run(&mut self, window: &slint::Window, line: &str) {
        let (cmd, rest) = line.split_once(' ').unwrap_or((line, ""));
        // The app usually opens behind the recorder's windows, never active, and an
        // inactive window doesn't take keys: it's told it's active, as when clicked.
        window.dispatch_event(WindowEvent::WindowActiveChanged(true));
        let size = window.size().to_logical(window.scale_factor());
        let at = |rest: &str| -> Option<(LogicalPosition, Vec<f32>)> {
            let nums: Vec<f32> = rest
                .split_whitespace()
                .filter_map(|v| v.parse().ok())
                .collect();
            (nums.len() >= 2).then(|| {
                (
                    LogicalPosition::new(nums[0] * size.width, nums[1] * size.height),
                    nums,
                )
            })
        };
        let left = PointerEventButton::Left;
        match cmd {
            "move" | "click" | "press" | "release" | "scroll" => {
                let Some((position, nums)) = at(rest) else {
                    return;
                };
                window.dispatch_event(WindowEvent::PointerMoved { position });
                match cmd {
                    "click" => {
                        window.dispatch_event(WindowEvent::PointerPressed {
                            position,
                            button: left,
                        });
                        window.dispatch_event(WindowEvent::PointerReleased {
                            position,
                            button: left,
                        });
                    }
                    "press" => window.dispatch_event(WindowEvent::PointerPressed {
                        position,
                        button: left,
                    }),
                    "release" => window.dispatch_event(WindowEvent::PointerReleased {
                        position,
                        button: left,
                    }),
                    "scroll" => window.dispatch_event(WindowEvent::PointerScrolled {
                        position,
                        delta_x: 0.0,
                        delta_y: nums.get(2).copied().unwrap_or(0.0),
                    }),
                    _ => {}
                }
            }
            "text" => {
                for ch in rest.chars() {
                    let text = SharedString::from(ch.to_string());
                    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
                    window.dispatch_event(WindowEvent::KeyReleased { text });
                }
            }
            "key" => {
                let key = match rest.trim() {
                    "Return" | "Enter" => Key::Return,
                    "Tab" => Key::Tab,
                    "Backspace" => Key::Backspace,
                    "Escape" => Key::Escape,
                    "Left" => Key::LeftArrow,
                    "Right" => Key::RightArrow,
                    "Up" => Key::UpArrow,
                    "Down" => Key::DownArrow,
                    "Home" => Key::Home,
                    "End" => Key::End,
                    "Delete" => Key::Delete,
                    other => {
                        eprintln!("demo: no key {other}");
                        return;
                    }
                };
                let text: SharedString = key.into();
                window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
                window.dispatch_event(WindowEvent::KeyReleased { text });
            }
            _ => {
                eprintln!("demo: unknown command {line}");
                return;
            }
        }
        if let Some(log) = &mut self.log {
            let _ = writeln!(log, "{:.4} {line}", now());
        }
    }
}

/// macOS naps an app that isn't in front: after a few seconds its timers stop, and so
/// would the recording (the app opens behind the recorder's windows). While it's
/// recorded, the app tells macOS it's doing work someone is waiting for. Kept for the
/// rest of the run.
#[cfg(target_os = "macos")]
fn keep_awake() {
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};
    let activity = NSProcessInfo::processInfo().beginActivityWithOptions_reason(
        NSActivityOptions::UserInitiated | NSActivityOptions::LatencyCritical,
        &NSString::from_str("Recording the app for a video"),
    );
    std::mem::forget(activity);
}

#[cfg(not(target_os = "macos"))]
fn keep_awake() {}
