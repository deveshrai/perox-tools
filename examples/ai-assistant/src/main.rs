//! Assistant: a chat assistant that runs on this device. Its built-in engine runs GGUF
//! models (Qwen2.5, downloaded in the app) in this process with candle, in pure Rust: no
//! server, nothing sent away. It can also use Ollama or any OpenAI-compatible server
//! (llama.cpp's llama-server). It streams its answers, calls tools (a calculator, the clock,
//! a web page reader, a project's files, and any MCP server's tools), keeps chats, and can
//! work as a project assistant or as a planner, doer and reviewer.
//!
//! A PeroxIDE showcase sample. The window (`ui/main_window.slint`) and its parts
//! (`ui/parts/`) were made in PeroxIDE's form designer; each `callback` the window
//! declares is a method of `MainWindowHandlers` below. `BUILDING.md` tells how.

mod agent;
mod llm;
mod mcp;
mod models;
mod store;
mod tools;

perox_ui::include_ui!();

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use agent::Event;
use llm::{Msg, Role};
use store::{Settings, Store};

/// What threads send the window.
enum Up {
    Agent(Event),
    Download(usize, f32),
    Downloaded(usize, Result<(), String>),
    ServerTest(Result<String, String>),
    McpAdded(Result<String, String>),
}

struct App {
    store: Store,
    settings: Settings,
    settings_path: PathBuf,
    models_dir: PathBuf,
    shared: Arc<agent::Shared>,
    /// The chat on show, and its messages with their notes.
    session: Option<i64>,
    shown: Vec<(Msg, String)>,
    busy: bool,
    downloads: HashMap<usize, (Arc<AtomicBool>, f32)>,
    tx: Sender<Up>,
    rx: Receiver<Up>,
    /// Set while a poke to `background_done` is on its way.
    poked: Arc<AtomicBool>,
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

/// Sends `up` to the window and pokes it, once until it has looked.
fn send(ui: &slint::Weak<MainWindow>, tx: &Sender<Up>, poked: &Arc<AtomicBool>, up: Up) {
    let _ = tx.send(up);
    if !poked.swap(true, Ordering::SeqCst) {
        let _ = ui.upgrade_in_event_loop(|ui| ui.invoke_background_done());
    }
}

/// Prose as plain text: Markdown's headings and bold markers dropped.
fn plain(text: &str) -> String {
    text.lines()
        .map(|l| l.trim_start_matches('#').trim_start_matches(' ').to_owned())
        .collect::<Vec<_>>()
        .join("\n")
        .replace("**", "")
}

/// A message's text as blocks: prose and fenced code.
fn blocks(text: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("```") {
        let before = rest[..start].trim();
        if !before.is_empty() {
            out.push(Block {
                kind: 0,
                text: plain(before).into(),
                lang: "".into(),
                title: "".into(),
            });
        }
        let after = &rest[start + 3..];
        let (lang, body_start) = match after.find('\n') {
            Some(n) => (after[..n].trim(), n + 1),
            None => ("", 0),
        };
        let body = &after[body_start..];
        let (code, next) = match body.find("```") {
            Some(end) => (&body[..end], &body[end + 3..]),
            None => (body, ""),
        };
        out.push(Block {
            kind: 1,
            text: code.trim_end().into(),
            lang: lang.into(),
            title: "".into(),
        });
        rest = next;
    }
    let tail = rest.trim();
    if !tail.is_empty() {
        out.push(Block {
            kind: 0,
            text: plain(tail).into(),
            lang: "".into(),
            title: "".into(),
        });
    }
    out
}

/// The window's messages: each user message, and each speaker's run of answers and tool
/// calls and results together.
fn view(shown: &[(Msg, String)], streaming: bool) -> Vec<Message> {
    let mut out: Vec<Message> = Vec::new();
    let mut last_who = String::new();
    for (i, (m, meta)) in shown.iter().enumerate() {
        let (who, note) = meta
            .split_once('|')
            .map_or(("Assistant", meta.as_str()), |(w, n)| (w, n));
        match m.role {
            Role::User => {
                out.push(Message {
                    id: i as i32,
                    role: 0,
                    who: "You".into(),
                    meta: "".into(),
                    blocks: model(blocks(&m.content)),
                    streaming: false,
                });
                last_who.clear();
            }
            Role::Assistant | Role::Tool => {
                let mut bl: Vec<Block> = Vec::new();
                if m.role == Role::Assistant {
                    bl.extend(blocks(&m.content));
                    for c in &m.calls {
                        bl.push(Block {
                            kind: 2,
                            text: c.args.to_string().into(),
                            lang: "".into(),
                            title: if c.name.is_empty() {
                                "a tool (a call it wrote wrong)".into()
                            } else {
                                c.name.clone().into()
                            },
                        });
                    }
                } else {
                    let t: String = m.content.chars().take(1200).collect();
                    bl.push(Block {
                        kind: 3,
                        text: t.into(),
                        lang: "".into(),
                        title: if m.name.is_empty() {
                            "a call it wrote wrong".into()
                        } else {
                            m.name.clone().into()
                        },
                    });
                }
                if meta == "error" {
                    bl = vec![Block {
                        kind: 4,
                        text: m.content.clone().into(),
                        lang: "".into(),
                        title: "".into(),
                    }];
                }
                let same = m.role == Role::Tool || who == last_who;
                if let Some(prev) = out.last_mut().filter(|p| same && p.role == 1) {
                    let mut all: Vec<Block> = (0..prev.blocks.row_count())
                        .filter_map(|k| prev.blocks.row_data(k))
                        .collect();
                    all.extend(bl);
                    prev.blocks = model(all);
                    if !note.is_empty() {
                        prev.meta = note.into();
                    }
                } else {
                    out.push(Message {
                        id: i as i32,
                        role: 1,
                        who: who.into(),
                        meta: note.into(),
                        blocks: model(bl),
                        streaming: false,
                    });
                }
                if m.role == Role::Assistant {
                    last_who = who.to_owned();
                }
            }
            Role::System => {}
        }
    }
    if streaming && let Some(m) = out.last_mut().filter(|m| m.role == 1) {
        m.streaming = true;
    }
    out
}

use slint::Model as _;

impl App {
    fn toast(&self, ui: &MainWindow, msg: impl Into<String>) {
        ui.set_toast(msg.into().into());
        let weak = ui.as_weak();
        slint::Timer::single_shot(Duration::from_secs(3), move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_toast("".into());
            }
        });
    }

    fn save(&self) {
        self.settings.save(&self.settings_path);
    }

    fn render_messages(&self, ui: &MainWindow) {
        ui.set_messages(model(view(&self.shown, self.busy)));
        ui.set_busy(self.busy);
    }

    fn render_sessions(&self, ui: &MainWindow) {
        let today = chrono::Local::now().date_naive();
        let rows: Vec<Session> = self
            .store
            .sessions()
            .unwrap_or_default()
            .into_iter()
            .map(|(id, title, created)| {
                let when =
                    chrono::DateTime::parse_from_rfc3339(&created).map_or(String::new(), |d| {
                        let d = d.with_timezone(&chrono::Local);
                        match (today - d.date_naive()).num_days() {
                            0 => format!("Today, {}", d.format("%H:%M")),
                            1 => "Yesterday".into(),
                            n if n < 7 => d.format("%A").to_string(),
                            _ => d.format("%b %-d").to_string(),
                        }
                    });
                Session {
                    id: id as i32,
                    title: title.into(),
                    when: when.into(),
                }
            })
            .collect();
        ui.set_sessions(model(rows));
        ui.set_current(self.session.map_or(-1, |s| s as i32));
        let title = self
            .store
            .sessions()
            .unwrap_or_default()
            .into_iter()
            .find(|s| Some(s.0) == self.session)
            .map_or("New chat".into(), |s| s.1);
        ui.set_chat_title(title.into());
    }

    fn render_models(&self, ui: &MainWindow) {
        let rows: Vec<ModelInfo> = models::MODELS
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let ready = models::ready(&self.models_dir, m);
                let dl = self.downloads.get(&i);
                ModelInfo {
                    id: i as i32,
                    name: m.name.into(),
                    detail: m.detail.into(),
                    size: models::size(m.bytes).into(),
                    state: if dl.is_some() {
                        1
                    } else if ready {
                        2
                    } else {
                        0
                    },
                    progress: dl.map_or(0.0, |d| d.1),
                    active: ready && self.settings.model == i && self.settings.engine == 0,
                }
            })
            .collect();
        ui.set_models(model(rows));
        let home = std::env::var("HOME").unwrap_or_default();
        let dir = self.models_dir.display().to_string();
        let dir = match dir.strip_prefix(&home) {
            Some(rest) if !home.is_empty() => format!("~{rest}"),
            _ => dir,
        };
        ui.set_models_dir(dir.into());
        let status = match self.settings.engine {
            0 => {
                let m = &models::MODELS[self.settings.model.min(models::MODELS.len() - 1)];
                if models::ready(&self.models_dir, m) {
                    format!("{} · on this device", m.name)
                } else {
                    format!("{}: download it (Model tab)", m.name)
                }
            }
            1 => format!("Ollama · {}", self.settings.server_model),
            _ => format!("Server · {}", self.settings.server_model),
        };
        ui.set_status(status.into());
    }

    fn all_tools(&self) -> Vec<(llm::ToolSpec, String)> {
        let project = self.settings.project_mode && !self.settings.project_dir.is_empty();
        // In project mode, the web reader only tempts a small model away from the files.
        let mut out: Vec<(llm::ToolSpec, String)> = tools::general()
            .into_iter()
            .filter(|t| !(project && t.name == "read_web_page"))
            .map(|t| (t, "built in".into()))
            .collect();
        if project {
            out.extend(tools::project().into_iter().map(|t| (t, "project".into())));
        }
        let servers = self
            .shared
            .servers
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for s in servers.iter() {
            for t in &s.tools {
                let mut t = t.clone();
                t.name = mcp::exposed(&s.name, &t.name);
                out.push((t, s.name.clone()));
            }
        }
        out
    }

    fn render_tools(&self, ui: &MainWindow) {
        let rows: Vec<ToolInfo> = self
            .all_tools()
            .into_iter()
            .map(|(t, src)| ToolInfo {
                enabled: !self.settings.disabled_tools.contains(&t.name),
                name: t.name.into(),
                detail: t.description.chars().take(120).collect::<String>().into(),
                source: src.into(),
            })
            .collect();
        ui.set_tools(model(rows));
        let servers = self
            .shared
            .servers
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        ui.set_servers(model(
            servers
                .iter()
                .map(|s| Server {
                    name: s.name.clone().into(),
                    address: s.address.split_whitespace().next().unwrap_or("").into(),
                    status: format!("{} tools", s.tools.len()).into(),
                    ok: true,
                    tools: s.tools.len() as i32,
                })
                .collect(),
        ));
    }

    fn render_project(&self, ui: &MainWindow) {
        let home = std::env::var("HOME").unwrap_or_default();
        let shown = match self.settings.project_dir.strip_prefix(&home) {
            Some(rest) if !home.is_empty() => format!("~{rest}"),
            _ => self.settings.project_dir.clone(),
        };
        ui.set_project_dir(shown.into());
        ui.set_project_mode(self.settings.project_mode);
        let summary = if self.settings.project_dir.is_empty() {
            "Choose a folder to talk about its code.".to_owned()
        } else {
            let dir = PathBuf::from(&self.settings.project_dir);
            let n = std::fs::read_dir(&dir).map(|r| r.count()).unwrap_or(0);
            format!(
                "{} entries at the top. {}",
                n,
                if self.settings.project_mode {
                    "The assistant can list, read and search its files."
                } else {
                    "Turn this on to let the assistant read them."
                }
            )
        };
        ui.set_project_summary(summary.into());
    }

    fn load_session(&mut self, ui: &MainWindow, id: Option<i64>) {
        self.session = id;
        self.shown = id
            .map(|s| self.store.messages(s).unwrap_or_default())
            .unwrap_or_default();
        self.render_messages(ui);
        self.render_sessions(ui);
    }

    fn system_prompt(&self) -> String {
        let mut s = format!(
            "You are a helpful assistant running on the user's own device. Today is {}. Be clear and concise; use Markdown code blocks for code. Use a tool when it helps. For any arithmetic, even adding two numbers, call the calculator: don't work it out yourself. Never guess what a tool will return: call it, then answer from its result. If a result doesn't answer the question yet, call another tool; don't ask the user for what a tool can find. If a call fails, fix it and try again.",
            chrono::Local::now().format("%A, %B %-d, %Y")
        );
        if self.settings.project_mode && !self.settings.project_dir.is_empty() {
            s.push_str("\n\nYou are the project assistant for a folder of code. Look at the files with list_files, read_file and search_files before answering about them; say which files you looked at.\n\n");
            s.push_str(&tools::overview(&PathBuf::from(&self.settings.project_dir)));
        }
        s
    }

    fn send(&mut self, ui: &MainWindow, text: String) {
        if self.busy || text.trim().is_empty() {
            return;
        }
        let session = match self.session {
            Some(s) => s,
            None => {
                let title: String = text.trim().chars().take(48).collect();
                let id = self.store.new_session(&title).unwrap_or(0);
                self.session = Some(id);
                id
            }
        };
        let user = Msg::new(Role::User, text.trim());
        let _ = self.store.add(session, &user, "");
        self.shown.push((user, String::new()));
        ui.set_composing("".into());
        let m = &models::MODELS[self.settings.model.min(models::MODELS.len() - 1)];
        let mut history = vec![Msg::new(Role::System, self.system_prompt())];
        history.extend(
            self.shown
                .iter()
                .filter(|(_, meta)| meta != "error")
                .map(|(m, _)| m.clone()),
        );
        let job = agent::Job {
            engine: self.settings.engine,
            model: models::ready(&self.models_dir, m).then(|| {
                (
                    models::path(&self.models_dir, m),
                    models::tokenizer(&self.models_dir),
                    m.name.to_owned(),
                )
            }),
            server_url: self.settings.server_url.clone(),
            server_model: self.settings.server_model.clone(),
            history,
            // At most 24: a long list of tools fills a small model's prompt.
            tools: self
                .all_tools()
                .into_iter()
                .map(|t| t.0)
                .filter(|t| !self.settings.disabled_tools.contains(&t.name))
                .take(24)
                .collect(),
            project: (self.settings.project_mode && !self.settings.project_dir.is_empty())
                .then(|| PathBuf::from(&self.settings.project_dir)),
            agents: self.settings.agents,
            opts: llm::Opts {
                temperature: self.settings.temperature,
                max_tokens: self.settings.max_tokens,
            },
        };
        self.busy = true;
        self.render_messages(ui);
        self.render_sessions(ui);
        let (weak, tx, poked, shared) = (
            ui.as_weak(),
            self.tx.clone(),
            self.poked.clone(),
            self.shared.clone(),
        );
        std::thread::spawn(move || {
            job.run(&shared, &|e| send(&weak, &tx, &poked, Up::Agent(e)));
        });
    }

    fn on_event(&mut self, ui: &MainWindow, e: Event) {
        match e {
            Event::Speaker(who) => self
                .shown
                .push((Msg::new(Role::Assistant, ""), format!("{who}|writing…"))),
            Event::Text(t) => {
                if let Some(last) = self
                    .shown
                    .last_mut()
                    .filter(|m| m.0.role == Role::Assistant)
                {
                    last.0.content = t;
                }
            }
            Event::Call(name, args) => {
                // The latest answer's (results of its earlier calls may come after it).
                if let Some(last) = self
                    .shown
                    .iter_mut()
                    .rev()
                    .find(|m| m.0.role == Role::Assistant)
                {
                    last.0.calls.push(llm::Call { name, args });
                }
            }
            Event::Result(name, text) => {
                let mut t = Msg::new(Role::Tool, text);
                t.name = name;
                self.shown.push((t, String::new()));
            }
            Event::Note(n) => {
                ui.set_status(if n.is_empty() {
                    "Thinking…".into()
                } else {
                    n.into()
                });
                return;
            }
            Event::Finished(kept) => {
                self.busy = false;
                if let Some(s) = self.session {
                    for (m, meta) in &kept {
                        let _ = self.store.add(s, m, meta);
                    }
                    self.shown = self.store.messages(s).unwrap_or_default();
                }
                self.render_models(ui);
            }
            Event::Error(e) => {
                self.busy = false;
                // Drop the empty message being written; say what went wrong.
                if self.shown.last().is_some_and(|m| {
                    m.0.role == Role::Assistant && m.0.content.is_empty() && m.0.calls.is_empty()
                }) {
                    self.shown.pop();
                }
                self.shown.push((
                    Msg::new(Role::Assistant, format!("Couldn't answer: {e}")),
                    "error".into(),
                ));
                self.render_models(ui);
            }
        }
        self.render_messages(ui);
    }
}

impl MainWindowHandlers for App {
    fn new_chat(&mut self, ui: &MainWindow) {
        if !self.busy {
            self.load_session(ui, None);
        }
    }

    fn session_clicked(&mut self, ui: &MainWindow, id: i32) {
        if !self.busy {
            self.load_session(ui, Some(id.into()));
        }
    }

    fn session_removed(&mut self, ui: &MainWindow, id: i32) {
        if self.busy {
            return;
        }
        let _ = self.store.remove(id.into());
        let next = self
            .store
            .sessions()
            .unwrap_or_default()
            .first()
            .map(|s| s.0);
        self.load_session(ui, next);
    }

    fn send_clicked(&mut self, ui: &MainWindow) {
        let text = ui.get_composing().to_string();
        self.send(ui, text);
    }

    fn stop_clicked(&mut self, _ui: &MainWindow) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }

    fn copy_text(&mut self, ui: &MainWindow, _text: SharedString) {
        self.toast(ui, "Copied");
    }

    fn save_code(&mut self, ui: &MainWindow, text: SharedString, lang: SharedString) {
        let ext = match lang.as_str() {
            "rust" | "rs" => "rs",
            "python" | "py" => "py",
            "javascript" | "js" => "js",
            "typescript" | "ts" => "ts",
            "bash" | "sh" | "shell" => "sh",
            "json" => "json",
            "toml" => "toml",
            "html" => "html",
            "css" => "css",
            "c" => "c",
            "cpp" | "c++" => "cpp",
            "slint" => "slint",
            _ => "txt",
        };
        let name = format!("snippet.{ext}");
        if let Some(path) =
            perox_ui::files::save(ui, "Save the code", &name, &[("Code", &[ext][..])])
        {
            match std::fs::write(&path, text.as_str()) {
                Ok(()) => self.toast(ui, format!("Saved {}", path.display())),
                Err(e) => self.toast(ui, format!("Couldn't save it: {e}")),
            }
        }
    }

    fn engine_changed(&mut self, ui: &MainWindow, engine: i32) {
        self.settings.engine = engine;
        if engine == 1 && !self.settings.server_url.contains("11434") {
            self.settings.server_url = "http://127.0.0.1:11434".into();
        } else if engine == 2 && self.settings.server_url.contains("11434") {
            self.settings.server_url = "http://127.0.0.1:8080".into();
        }
        ui.set_server_url(self.settings.server_url.clone().into());
        ui.set_server_status("".into());
        self.save();
        self.render_models(ui);
    }

    fn model_action(&mut self, ui: &MainWindow, id: i32) {
        let i = (id.max(0) as usize).min(models::MODELS.len() - 1);
        if let Some((stop, _)) = self.downloads.get(&i) {
            stop.store(true, Ordering::Relaxed);
            return;
        }
        let m = models::MODELS[i];
        if models::ready(&self.models_dir, &m) {
            self.settings.model = i;
            self.settings.engine = 0;
            ui.set_engine(0);
            self.save();
            self.render_models(ui);
            self.toast(ui, format!("Using {}", m.name));
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.downloads.insert(i, (stop.clone(), 0.0));
        self.render_models(ui);
        let (weak, tx, poked, dir) = (
            ui.as_weak(),
            self.tx.clone(),
            self.poked.clone(),
            self.models_dir.clone(),
        );
        std::thread::spawn(move || {
            let r = models::download(&dir, &m, &stop, &mut |p| {
                send(&weak, &tx, &poked, Up::Download(i, p))
            });
            send(&weak, &tx, &poked, Up::Downloaded(i, r));
        });
    }

    fn server_test(&mut self, ui: &MainWindow) {
        self.settings_changed(ui);
        ui.set_server_status("Trying…".into());
        let (url, m, ollama) = (
            self.settings.server_url.clone(),
            self.settings.server_model.clone(),
            self.settings.engine == 1,
        );
        let (weak, tx, poked) = (ui.as_weak(), self.tx.clone(), self.poked.clone());
        std::thread::spawn(move || {
            send(
                &weak,
                &tx,
                &poked,
                Up::ServerTest(llm::test_server(&url, &m, ollama)),
            )
        });
    }

    fn tool_toggled(&mut self, ui: &MainWindow, name: SharedString, on: bool) {
        self.settings.disabled_tools.retain(|t| t != name.as_str());
        if !on {
            self.settings.disabled_tools.push(name.to_string());
        }
        self.save();
        self.render_tools(ui);
    }

    fn mcp_add(&mut self, ui: &MainWindow, address: SharedString) {
        let address = address.trim().to_owned();
        if address.is_empty() {
            return;
        }
        if self
            .shared
            .servers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|s| s.address == address)
        {
            return;
        }
        ui.set_mcp_status(
            format!(
                "Connecting to {}…",
                address.split_whitespace().next().unwrap_or("")
            )
            .into(),
        );
        let (weak, tx, poked, shared) = (
            ui.as_weak(),
            self.tx.clone(),
            self.poked.clone(),
            self.shared.clone(),
        );
        if !self.settings.servers.contains(&address) {
            self.settings.servers.push(address.clone());
            self.save();
        }
        std::thread::spawn(move || {
            let r = mcp::Server::connect(&address).map(|s| {
                let msg = format!("Connected to {}: {} tools", s.name, s.tools.len());
                shared
                    .servers
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(s);
                msg
            });
            send(&weak, &tx, &poked, Up::McpAdded(r));
        });
    }

    fn mcp_removed(&mut self, ui: &MainWindow, index: i32) {
        let mut servers = self
            .shared
            .servers
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if (index as usize) < servers.len() {
            let s = servers.remove(index as usize);
            self.settings.servers.retain(|a| *a != s.address);
        }
        drop(servers);
        self.save();
        self.render_tools(ui);
    }

    fn choose_project(&mut self, ui: &MainWindow) {
        if let Some(dir) = perox_ui::files::folder(ui, "Choose the project folder") {
            self.settings.project_dir = dir.display().to_string();
            self.settings.project_mode = true;
            self.save();
            self.render_project(ui);
            self.render_tools(ui);
        }
    }

    fn project_toggled(&mut self, ui: &MainWindow, on: bool) {
        self.settings.project_mode = on && !self.settings.project_dir.is_empty();
        self.save();
        self.render_project(ui);
        self.render_tools(ui);
    }

    fn quick_prompt(&mut self, ui: &MainWindow, text: SharedString) {
        self.send(ui, text.to_string());
    }

    fn settings_changed(&mut self, ui: &MainWindow) {
        self.settings.server_url = ui.get_server_url().trim().to_owned();
        self.settings.server_model = ui.get_server_model().trim().to_owned();
        self.settings.temperature = f64::from(ui.get_temperature());
        self.settings.agents = ui.get_agents();
        self.save();
        self.render_models(ui);
    }

    fn background_done(&mut self, ui: &MainWindow) {
        self.poked.store(false, Ordering::SeqCst);
        // The latest text replaces the earlier: only the last Text of a run matters.
        let pending: Vec<Up> = self.rx.try_iter().collect();
        for up in pending {
            match up {
                Up::Agent(e) => self.on_event(ui, e),
                Up::Download(i, p) => {
                    if let Some(d) = self.downloads.get_mut(&i) {
                        d.1 = p;
                    }
                    self.render_models(ui);
                }
                Up::Downloaded(i, r) => {
                    self.downloads.remove(&i);
                    match r {
                        Ok(()) => {
                            self.settings.model = i;
                            self.settings.engine = 0;
                            ui.set_engine(0);
                            self.save();
                            self.toast(ui, format!("{} is ready", models::MODELS[i].name));
                        }
                        Err(e) => self.toast(ui, e),
                    }
                    self.render_models(ui);
                }
                Up::ServerTest(r) => ui.set_server_status(r.unwrap_or_else(|e| e).into()),
                Up::McpAdded(r) => {
                    ui.set_mcp_status(r.unwrap_or_else(|e| e).into());
                    self.render_tools(ui);
                }
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = perox_ui::data_dir("Assistant");
    let store = Store::open(&format!("sqlite:{}", dir.join("chats.db").display()))?;
    let settings_path = dir.join("settings.json");
    let mut settings = Settings::load(&settings_path);
    let args: Vec<String> = std::env::args().collect();
    let arg = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    if let Some(p) = arg("--project") {
        settings.project_dir = p;
        settings.project_mode = true;
    }
    let ui = MainWindow::new()?;
    // The design shows sample rows; the app starts from its own.
    ui.set_messages(model(Vec::new()));
    let (tx, rx) = channel();
    let mut app = App {
        store,
        settings,
        settings_path,
        models_dir: dir.join("models"),
        shared: Arc::new(agent::Shared::default()),
        session: None,
        shown: Vec::new(),
        busy: false,
        downloads: HashMap::new(),
        tx,
        rx,
        poked: Arc::new(AtomicBool::new(false)),
    };
    let s = &app.settings;
    ui.set_engine(s.engine);
    ui.set_server_url(s.server_url.clone().into());
    ui.set_server_model(s.server_model.clone().into());
    ui.set_temperature(s.temperature as f32);
    ui.set_agents(s.agents);
    // Saved MCP servers: connected in the background.
    for address in app.settings.servers.clone() {
        if arg("--mcp").as_deref() != Some(address.as_str()) {
            app.mcp_add(&ui, address.into());
        }
    }
    let latest = app
        .store
        .sessions()
        .unwrap_or_default()
        .first()
        .map(|s| s.0);
    app.load_session(&ui, latest);
    app.render_models(&ui);
    app.render_tools(&ui);
    app.render_project(&ui);
    // `--mcp "http://…/mcp token"`: connects to a server at the start.
    // (Connected before going on, so a question asked with --ask can use it.)
    if let Some(a) = arg("--mcp") {
        match mcp::Server::connect(&a) {
            Ok(s) => {
                ui.set_mcp_status(
                    format!("Connected to {}: {} tools", s.name, s.tools.len()).into(),
                );
                app.shared
                    .servers
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(s);
            }
            Err(e) => ui.set_mcp_status(e.into()),
        }
        app.render_tools(&ui);
    }
    if let Some(t) = arg("--tab").and_then(|t| t.parse().ok()) {
        ui.set_right_tab(t);
    }
    // `--ask "…"`: a new chat with that question (for screenshots and trying it).
    if let Some(q) = arg("--ask") {
        app.load_session(&ui, None);
        app.send(&ui, q);
    }
    ui.connect(app);
    ui.run()?;
    Ok(())
}
