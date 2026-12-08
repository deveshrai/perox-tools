//! A running cargo command: output lines, compiler diagnostics, and the result.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Check,
    Build,
    Run,
    Test,
    Clippy,
    /// `cargo fmt` (rustfmt over the whole project).
    Fmt,
}

impl Kind {
    pub fn verb(self) -> &'static str {
        match self {
            Kind::Check => "check",
            Kind::Build => "build",
            Kind::Run => "run",
            Kind::Test => "test",
            Kind::Clippy => "clippy",
            Kind::Fmt => "fmt",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error,
    Warning,
    Note,
}

/// A compiler message with its primary location.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub level: Level,
    pub message: String,
    pub file: Option<PathBuf>,
    /// 1-based, as rustc reports.
    pub line: usize,
    /// 1-based char column.
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
    /// rustc's full rendering, for the Output panel.
    pub rendered: String,
}

/// An executable cargo produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    pub package_id: String,
    pub target: String,
    /// `bin`, `example`, `test`, `lib` (for a library's test harness), …
    pub kind: String,
    /// Built as a test harness.
    pub test: bool,
    pub executable: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A line for the Output panel (cargo's progress, the program's output, test results).
    Line(String),
    Diagnostic(Diagnostic),
    /// A compiled executable (a binary, example or test harness).
    Artifact(Artifact),
    Finished {
        success: bool,
    },
}

pub struct Job {
    pub kind: Kind,
    child: Child,
    events: Receiver<Event>,
    /// Stopped on request (Stop): its ending isn't a failure.
    stopped: bool,
}

impl std::fmt::Debug for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Job").field("kind", &self.kind).finish()
    }
}

impl Job {
    /// Starts `cargo <kind>` in `root`. `wake` runs whenever there's something new.
    pub fn start(
        cargo: &Path,
        root: &Path,
        kind: Kind,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<Self> {
        Self::start_with(cargo, root, kind, &[], wake)
    }

    /// Starts `cargo <kind> <args…>`. cargo's stdout and stderr share one pipe, so
    /// lines arrive in the order they were written (a test's results after the
    /// "Running" line that names its harness).
    pub fn start_with(
        cargo: &Path,
        root: &Path,
        kind: Kind,
        args: &[String],
        wake: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<Self> {
        Self::start_env(cargo, root, kind, args, &[], wake)
    }

    /// [`Job::start_with`], with extra environment variables for cargo and what it runs.
    pub fn start_env(
        cargo: &Path,
        root: &Path,
        kind: Kind,
        args: &[String],
        env: &[(String, String)],
        wake: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<Self> {
        let (reader, writer) = std::io::pipe()?;
        let mut cmd = perox_platform::command(cargo);
        cmd.arg(kind.verb());
        if kind != Kind::Fmt {
            // cargo fmt has no JSON output; it prints diffs and file names.
            cmd.arg("--message-format=json-diagnostic-rendered-ansi");
        }
        cmd.args(args)
            .current_dir(root)
            .env("CARGO_TERM_COLOR", "never")
            .envs(crate::tools::env())
            .envs(env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::null())
            .stdout(writer.try_clone()?)
            .stderr(writer);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0); // so Stop also ends the program cargo started
        }
        let child = cmd.spawn()?;
        drop(cmd); // closes our copies of the write end, so reading ends at exit
        let (tx, rx) = mpsc::channel();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        let root = root.to_owned();
        thread::spawn(move || {
            let mut plain = PlainErrors::default();
            for line in BufReader::new(reader).lines().map_while(Result::ok) {
                for e in parse_stdout_line(&line, &root) {
                    let _ = tx.send(e);
                }
                if let Some(d) = plain.feed(&line, &root) {
                    let _ = tx.send(Event::Diagnostic(d));
                }
                wake();
            }
            wake();
        });
        Ok(Self {
            kind,
            child,
            events: rx,
            stopped: false,
        })
    }

    /// New events since the last call. Includes `Finished` once the process has exited
    /// and all output has been read.
    pub fn poll(&mut self) -> Vec<Event> {
        let mut out: Vec<Event> = self.events.try_iter().collect();
        if let Ok(Some(status)) = self.child.try_wait() {
            // Drain anything written just before exit.
            out.extend(self.events.try_iter());
            if self.events.try_recv().is_err() {
                out.push(Event::Finished {
                    success: status.success(),
                });
            }
        }
        out
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Stops cargo and whatever it started.
    /// Whether it was stopped on request, rather than ending by itself.
    pub fn was_stopped(&self) -> bool {
        self.stopped
    }

    pub fn stop(&mut self) {
        // Only while cargo is still running: until it's waited for, its process id (and
        // so its process group's) can't be given to another program. Once it has exited
        // (and been waited for), the number may belong to someone else's group, and
        // signalling it would stop an unrelated program. `cargo run` waits for the
        // program it starts, so nothing of ours is left by then.
        if !matches!(self.child.try_wait(), Ok(None)) {
            return;
        }
        self.stopped = true;
        let pid = self.child.id();
        #[cfg(unix)]
        {
            let _ = perox_platform::command("kill")
                .args(["-TERM", &format!("-{pid}")])
                .status();
        }
        #[cfg(windows)]
        {
            let _ = perox_platform::command("taskkill")
                .args(["/T", "/F", "/PID", &pid.to_string()])
                .status();
        }
        let _ = self.child.kill();
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        if self.is_running() {
            self.stop();
        }
    }
}

/// Errors cargo prints as text, not JSON, made into Problems with a place: a form
/// that doesn't compile (the build script's `error: ui/x.slint:2: message`), and a
/// Cargo.toml that can't be read (`failed to parse manifest at …`, then a few lines
/// later `TOML parse error at line N, column M`, then what's wrong). Without them a
/// failed build showed nothing in Problems.
#[derive(Debug, Default)]
pub struct PlainErrors {
    /// A plain `error: message`, waiting for its `--> file:line:column`.
    last_error: Option<String>,
    manifest: Option<PathBuf>,
    /// The manifest's error place, waiting for the line that says what's wrong.
    toml_at: Option<(usize, usize)>,
    /// A build script that failed (`ring v0.17.14`), waiting for the line in its output
    /// that says why.
    build_script: Option<String>,
    /// A build script's warning (Slint's, from `build.rs`), waiting for its `-->` place.
    script_warning: Option<String>,
    /// Build-script warnings already reported: cargo prints them once per target.
    seen: std::collections::HashSet<(PathBuf, usize, String)>,
}

impl PlainErrors {
    pub fn feed(&mut self, raw: &str, root: &Path) -> Option<Diagnostic> {
        let line = strip_ansi(raw);
        let text = line.trim();
        let diag = |file: PathBuf, l: usize, c: usize, message: String| Diagnostic {
            level: Level::Error,
            message,
            file: Some(file),
            line: l,
            column: c,
            end_line: l,
            end_column: c + 1,
            rendered: line.clone(),
        };
        // A build script's warning with a place, as Slint's compiler gives them from
        // build.rs: `warning: app@0.1.0: The binding for … is part of a binding loop`,
        // indented lines of detail, then `warning: app@0.1.0:    --> /p/ui/x.slint:57:34`.
        if let Some(rest) = text.strip_prefix("warning: ")
            && let Some((pkg, _)) = rest.split_once(':')
            && pkg.contains('@')
            && !pkg.contains(' ')
        {
            let after = &rest[pkg.len() + 1..];
            let body = after.trim();
            if let Some(place) = body.strip_prefix("--> ") {
                let message = self.script_warning.take()?;
                let mut parts = place.rsplitn(3, ':');
                let c: usize = parts.next()?.trim().parse().ok()?;
                let l: usize = parts.next()?.trim().parse().ok()?;
                let file = root.join(parts.next()?.trim());
                if !self.seen.insert((file.clone(), l, message.clone())) {
                    return None;
                }
                return Some(Diagnostic {
                    level: Level::Warning,
                    ..diag(file, l, c, message)
                });
            }
            // A new message starts one space in; its detail and the source excerpt are
            // indented further, and a `note:` belongs to the message before it.
            let one_space = after.starts_with(' ') && !after.starts_with("  ");
            if one_space && !body.is_empty() && !body.starts_with('|') && !body.starts_with("note:")
            {
                self.script_warning = Some(body.to_owned());
            } else if body.starts_with("note:") {
                self.script_warning = None;
            }
            return None;
        }
        // error: /path/ui/main_window.slint:2: Parse error
        if let Some(rest) = text.strip_prefix("error: ")
            && let Some(i) = rest.find(".slint:")
        {
            // cargo names the package first: `error: app@0.1.0: /p/ui/x.slint:2: …`.
            let (rest, i) = match rest.split_once(": ") {
                Some((pkg, after)) if pkg.contains('@') && !pkg.contains('/') => {
                    (after, i - pkg.len() - 2)
                }
                _ => (rest, i),
            };
            let file = &rest[..i + 6];
            let after = &rest[i + 7..];
            let (num, message) = after.split_once(": ")?;
            let l: usize = num.trim().parse().ok()?;
            return Some(diag(root.join(file), l, 1, message.trim().to_owned()));
        }
        // error: unquoted keys cannot be empty…
        //   --> Cargo.toml:19:3          (cargo's own errors, in rustc's layout)
        if let Some(place) = text.strip_prefix("--> ")
            && let Some(message) = self.last_error.take()
        {
            let mut parts = place.rsplitn(3, ':');
            let (c, l, file) = (parts.next()?, parts.next()?, parts.next()?);
            let (l, c) = (l.parse().ok()?, c.parse().ok()?);
            let name = Path::new(file)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned());
            let message = match name.as_deref() {
                Some("Cargo.toml") => format!("Cargo.toml: {message}"),
                _ => message,
            };
            return Some(diag(root.join(file), l, c, message));
        }
        // A dependency's build script failed: the package, with the first error in
        // what it printed (a C compiler's, say), else a pointer to Output.
        if let Some(rest) = text.strip_prefix("error: failed to run custom build command for `") {
            self.build_script = Some(rest.trim_end_matches('`').to_owned());
            return None;
        }
        if let Some(pkg) = &self.build_script {
            let said = text.strip_prefix("cargo:warning=").unwrap_or(text);
            let why = said
                .find("error: ")
                .map(|i| said[i + 7..].trim().to_owned())
                .filter(|w| !w.is_empty());
            let end = text.starts_with("warning: build failed")
                || text.starts_with("error: could not compile");
            if why.is_some() || end {
                let message = match why {
                    Some(w) => format!("{pkg}'s build script failed: {w}"),
                    None => format!("{pkg}'s build script failed (its output is in Output)"),
                };
                self.build_script = None;
                return Some(Diagnostic {
                    level: Level::Error,
                    message,
                    file: None,
                    line: 0,
                    column: 0,
                    end_line: 0,
                    end_column: 0,
                    rendered: line.clone(),
                });
            }
            return None;
        }
        if let Some(message) = text.strip_prefix("error: ") {
            self.last_error = Some(message.to_owned());
        } else if !text.is_empty() {
            self.last_error = None;
        }
        if let Some(rest) = text.strip_prefix("error: failed to parse manifest at `") {
            self.manifest = rest.strip_suffix('`').map(PathBuf::from);
            return None;
        }
        if let Some(rest) = text.strip_prefix("TOML parse error at line ")
            && self.manifest.is_some()
        {
            let (l, c) = rest.split_once(", column ")?;
            self.toml_at = Some((l.trim().parse().ok()?, c.trim().parse().ok()?));
            return None;
        }
        // The message: the first line after the place that isn't the source excerpt.
        if let Some((l, c)) = self.toml_at
            && !text.is_empty()
            && !text.starts_with('|')
            && !text.chars().next().is_some_and(|ch| ch.is_ascii_digit())
        {
            self.toml_at = None;
            let file = self.manifest.take()?;
            return Some(diag(file, l, c, format!("Cargo.toml: {text}")));
        }
        None
    }
}

/// cargo's warning that `src/main.rs` is both the program and the library: every
/// PeroxIDE app is both (the library is what Android starts), so it says nothing.
fn expected_noise(line: &str) -> bool {
    let t = line.trim_start();
    (line.contains("found to be present in multiple build targets") && line.contains("main.rs"))
        || ((t.starts_with("* `lib` target `") || t.starts_with("* `bin` target `"))
            && line.starts_with("  "))
        || (t.starts_with("warning: `") && t.ends_with("(manifest) generated 1 warning"))
}

/// cargo's JSON messages, its progress lines, and with `run`/`test`, the program's own output.
pub fn parse_stdout_line(line: &str, root: &Path) -> Vec<Event> {
    if !line.starts_with('{') {
        let plain = strip_ansi(line);
        if expected_noise(&plain) {
            return Vec::new();
        }
        return vec![Event::Line(plain)];
    }
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return vec![Event::Line(strip_ansi(line))];
    };
    match v["reason"].as_str() {
        Some("compiler-message") => {
            let m = &v["message"];
            let level = match m["level"].as_str() {
                Some("error" | "error: internal compiler error") => Level::Error,
                Some("warning") => Level::Warning,
                _ => Level::Note,
            };
            let rendered = strip_ansi(m["rendered"].as_str().unwrap_or_default());
            let primary = m["spans"]
                .as_array()
                .and_then(|s| s.iter().find(|s| s["is_primary"] == true));
            let n = |v: &Value| v.as_u64().unwrap_or(1) as usize;
            let diag = Diagnostic {
                level,
                message: m["message"].as_str().unwrap_or_default().to_owned(),
                file: primary
                    .and_then(|p| p["file_name"].as_str())
                    .map(|f| root.join(f)),
                line: primary.map_or(1, |p| n(&p["line_start"])),
                column: primary.map_or(1, |p| n(&p["column_start"])),
                end_line: primary.map_or(1, |p| n(&p["line_end"])),
                end_column: primary.map_or(1, |p| n(&p["column_end"])),
                rendered: rendered.clone(),
            };
            let mut out = vec![Event::Diagnostic(diag)];
            out.extend(rendered.lines().map(|l| Event::Line(l.to_owned())));
            out
        }
        Some("compiler-artifact") => match v["executable"].as_str() {
            Some(exe) => vec![Event::Artifact(Artifact {
                package_id: v["package_id"].as_str().unwrap_or_default().to_owned(),
                target: v["target"]["name"].as_str().unwrap_or_default().to_owned(),
                kind: v["target"]["kind"][0]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                test: v["profile"]["test"] == true,
                executable: PathBuf::from(exe),
            })],
            None => Vec::new(),
        },
        // Build-script output isn't interesting in the Output panel.
        Some(_) => Vec::new(),
        None => vec![Event::Line(line.to_owned())],
    }
}

pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod build_script_tests {
    use super::*;

    #[test]
    fn a_slint_warning_from_build_rs_is_a_problem_once() {
        let mut p = PlainErrors::default();
        let root = Path::new("/p");
        let block = [
            "warning: music-player@0.1.0: The binding for the property 'compact' is part of a binding loop (root.compact -> page)",
            "warning: music-player@0.1.0:          Compute 'compact' without depending on a size or a position the layout produces",
            "warning: music-player@0.1.0:          This was allowed in previous version of Slint, but is deprecated and may cause panic at runtime",
            "warning: music-player@0.1.0:    --> /p/ui/main_window.slint:12:34",
            "warning: music-player@0.1.0:     |",
            "warning: music-player@0.1.0:  12 |     out property <bool> compact: self.width < 860px;",
            "warning: music-player@0.1.0: note: setting an 'x' or a 'y' here takes 'VerticalLayout' out of its parent's size",
            "warning: music-player@0.1.0:    --> /p/ui/main_window.slint:716:9",
        ];
        let mut got: Vec<Diagnostic> = block.iter().filter_map(|l| p.feed(l, root)).collect();
        // cargo prints it again for the next target: not a second problem.
        got.extend(block.iter().filter_map(|l| p.feed(l, root)));
        assert_eq!(got.len(), 1, "{got:?}");
        let d = &got[0];
        assert_eq!(d.level, Level::Warning);
        assert_eq!((d.line, d.column), (12, 34));
        assert_eq!(
            d.file.as_deref(),
            Some(Path::new("/p/ui/main_window.slint"))
        );
        assert!(
            d.message
                .starts_with("The binding for the property 'compact'")
        );
        assert!(
            p.feed("warning: `x` (manifest) generated 1 warning", root)
                .is_none()
        );
    }

    #[test]
    fn a_failed_build_script_is_a_problem_with_its_reason() {
        let mut p = PlainErrors::default();
        let root = Path::new("/p");
        let lines = [
            "error: failed to run custom build command for `ring v0.17.14`",
            "",
            "Caused by:",
            "  --- stdout",
            "  cargo:rerun-if-env-changed=CC",
            "  cargo:warning=/s/sysroot/usr/include/sys/cdefs.h:365:2: error: Unversioned target triples are not supported!",
            "  cargo:warning=1 error generated.",
        ];
        let got: Vec<Diagnostic> = lines.iter().filter_map(|l| p.feed(l, root)).collect();
        assert_eq!(got.len(), 1);
        assert_eq!(
            got[0].message,
            "ring v0.17.14's build script failed: Unversioned target triples are not supported!"
        );
        assert!(got[0].file.is_none());
        // Without a line that says why: still a problem, at the end.
        let mut p = PlainErrors::default();
        assert!(
            p.feed(
                "error: failed to run custom build command for `x v1.0.0`",
                root
            )
            .is_none()
        );
        assert!(p.feed("  --- stderr", root).is_none());
        let d = p
            .feed(
                "warning: build failed, waiting for other jobs to finish...",
                root,
            )
            .unwrap();
        assert!(d.message.contains("x v1.0.0's build script failed"));
    }
}

#[cfg(test)]
mod noise_tests {
    use super::*;

    #[test]
    fn the_shared_main_warning_is_left_out() {
        let root = Path::new("/p");
        for l in [
            "warning: Cargo.toml: file `/p/src/main.rs` found to be present in multiple build targets:",
            "  * `lib` target `my_app`",
            "  * `bin` target `my-app`",
            "warning: `my-app` (manifest) generated 1 warning",
        ] {
            assert!(parse_stdout_line(l, root).is_empty(), "{l}");
        }
        assert_eq!(
            parse_stdout_line("   Compiling my-app v0.1.0", root).len(),
            1
        );
        assert_eq!(
            parse_stdout_line("warning: unused manifest key: foo", root).len(),
            1
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn plain_text_errors_become_problems() {
        let root = Path::new("/p");
        let mut p = PlainErrors::default();
        let d = p
            .feed(
                "error: app@0.1.0: /p/ui/main_window.slint:2: Parse error",
                root,
            )
            .unwrap();
        assert_eq!(
            (d.file.as_deref(), d.line, d.message.as_str()),
            (Some(Path::new("/p/ui/main_window.slint")), 2, "Parse error")
        );
        let lines = [
            "error: failed to parse manifest at `/p/Cargo.toml`",
            "",
            "Caused by:",
            "  TOML parse error at line 30, column 1",
            "     |",
            "  30 | [[[broken",
            "     |  ^",
            "  invalid table header",
        ];
        let got: Vec<Diagnostic> = lines.iter().filter_map(|l| p.feed(l, root)).collect();
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(
            (got[0].file.as_deref(), got[0].line, got[0].column),
            (Some(Path::new("/p/Cargo.toml")), 30, 1)
        );
        assert_eq!(got[0].message, "Cargo.toml: invalid table header");
        // cargo 1.100's layout for its own errors.
        let got: Vec<Diagnostic> = [
            "error: unquoted keys cannot be empty, expected letters",
            "  --> Cargo.toml:19:3",
            "   |",
        ]
        .iter()
        .filter_map(|l| p.feed(l, root))
        .collect();
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(
            (got[0].file.as_deref(), got[0].line, got[0].column),
            (Some(Path::new("/p/Cargo.toml")), 19, 3)
        );
        assert!(got[0].message.starts_with("Cargo.toml: unquoted keys"));
        // Ordinary output isn't an error.
        assert!(p.feed("   Compiling app v0.1.0", root).is_none());
    }

    use super::*;

    #[test]
    fn parses_compiler_message() {
        let line = r#"{"reason":"compiler-message","message":{"level":"error","message":"mismatched types","rendered":"\u001b[31merror\u001b[0m: mismatched types\n --> src/main.rs:2:18\n","spans":[{"file_name":"src/main.rs","line_start":2,"column_start":18,"line_end":2,"column_end":20,"is_primary":true}]}}"#;
        let ev = parse_stdout_line(line, Path::new("/p"));
        let Event::Diagnostic(d) = &ev[0] else {
            panic!("{ev:?}")
        };
        assert_eq!(d.level, Level::Error);
        assert_eq!(d.file.as_deref(), Some(Path::new("/p/src/main.rs")));
        assert_eq!((d.line, d.column), (2, 18));
        assert!(d.rendered.starts_with("error: mismatched"));
        assert!(matches!(&ev[1], Event::Line(l) if l == "error: mismatched types"));
    }

    #[test]
    fn program_output_passes_through() {
        assert_eq!(
            parse_stdout_line("Hello, world!", Path::new("/")),
            vec![Event::Line("Hello, world!".into())]
        );
        assert!(parse_stdout_line(r#"{"reason":"compiler-artifact"}"#, Path::new("/")).is_empty());
        let a = parse_stdout_line(
            r#"{"reason":"compiler-artifact","package_id":"p","target":{"kind":["bin"],"name":"app"},"profile":{"test":false},"executable":"/t/debug/app"}"#,
            Path::new("/"),
        );
        assert!(
            matches!(&a[..], [Event::Artifact(x)] if x.kind == "bin" && x.executable == Path::new("/t/debug/app"))
        );
    }

    #[test]
    fn real_cargo_fmt_checks_and_formats() {
        let Some(cargo) = crate::tools::cargo() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("perox-fmt-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"f\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("src/main.rs"),
            "fn main(){let x=1;println!(\"{x}\");}\n",
        )
        .unwrap();
        let run = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            let mut job = Job::start_with(&cargo, &dir, Kind::Fmt, &args, || {}).unwrap();
            let mut events = Vec::new();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
            while !events.iter().any(|e| matches!(e, Event::Finished { .. }))
                && std::time::Instant::now() < deadline
            {
                events.extend(job.poll());
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            events
        };
        let check = run(&["--all", "--", "--check"]);
        assert!(
            check.contains(&Event::Finished { success: false }),
            "{check:?}"
        );
        assert!(
            check
                .iter()
                .any(|e| matches!(e, Event::Line(l) if l.contains("let x = 1;")))
        );
        let fmt = run(&["--all"]);
        assert!(fmt.contains(&Event::Finished { success: true }), "{fmt:?}");
        let text = std::fs::read_to_string(dir.join("src/main.rs")).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(text.contains("    let x = 1;"), "{text}");
    }

    #[test]
    fn real_cargo_build_reports_errors() {
        let Some(cargo) = crate::tools::cargo() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("perox-build-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"t\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("src/main.rs"),
            "fn main() {\n    let x: u8 = \"no\";\n}\n",
        )
        .unwrap();
        let mut job = Job::start(&cargo, &dir, Kind::Check, || {}).unwrap();
        let mut events = Vec::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        while !events.iter().any(|e| matches!(e, Event::Finished { .. }))
            && std::time::Instant::now() < deadline
        {
            events.extend(job.poll());
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(events.contains(&Event::Finished { success: false }));
        let d = events
            .iter()
            .find_map(|e| match e {
                Event::Diagnostic(d) if d.level == Level::Error => Some(d),
                _ => None,
            })
            .expect("an error diagnostic");
        assert_eq!((d.line, d.column), (2, 17));
    }
}
