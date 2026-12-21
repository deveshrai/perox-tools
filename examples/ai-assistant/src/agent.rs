//! A turn of the conversation, on a thread: the model answers, calling tools as it needs
//! (up to six rounds), and everything it does is sent back to the window as it happens.
//! With "plan, do, review", three roles take turns: a planner, the assistant, a reviewer.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::llm::{self, Msg, Opts, Reply, Role, ToolSpec};
use crate::{mcp, tools};

/// What happens during a turn.
#[derive(Debug)]
pub enum Event {
    /// A new speaker starts (`Assistant`, `Planner`, `Reviewer`).
    Speaker(String),
    /// What the current speaker has said so far.
    Text(String),
    Call(String, serde_json::Value),
    Result(String, String),
    /// Loading the model, and the like.
    Note(String),
    /// The messages to keep, each with its note (`who|model · speed`).
    Finished(Vec<(Msg, String)>),
    Error(String),
}

/// What the engines share between turns: the loaded model and the MCP servers.
#[derive(Default)]
pub struct Shared {
    pub local: Mutex<Option<llm::Local>>,
    pub servers: Mutex<Vec<mcp::Server>>,
    pub stop: AtomicBool,
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shared")
    }
}

#[derive(Debug, Clone)]
pub struct Job {
    pub engine: i32,
    /// The built-in engine's model: its file, the tokenizer, its name.
    pub model: Option<(PathBuf, PathBuf, String)>,
    pub server_url: String,
    pub server_model: String,
    pub history: Vec<Msg>,
    pub tools: Vec<ToolSpec>,
    pub project: Option<PathBuf>,
    pub agents: bool,
    pub opts: Opts,
}

impl Job {
    fn engine_name(&self) -> String {
        match self.engine {
            0 => self
                .model
                .as_ref()
                .map_or("no model".into(), |m| m.2.clone()),
            _ => self.server_model.clone(),
        }
    }

    fn generate(
        &self,
        sh: &Shared,
        msgs: &[Msg],
        tools: &[ToolSpec],
        emit: &dyn Fn(Event),
    ) -> Result<Reply, String> {
        let mut on = |t: &str| emit(Event::Text(t.to_owned()));
        match self.engine {
            0 => {
                let (gguf, tok, name) = self
                    .model
                    .clone()
                    .ok_or("Download a model first (the Model tab).")?;
                let mut guard = sh
                    .local
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if guard.as_ref().map(|l| l.name.as_str()) != Some(name.as_str()) {
                    emit(Event::Note(format!("Loading {name}…")));
                    *guard = None;
                    *guard = Some(llm::Local::load(&gguf, &tok, &name)?);
                    emit(Event::Note(String::new()));
                }
                let local = guard.as_mut().ok_or("no model")?;
                local.generate(msgs, tools, self.opts, &sh.stop, &mut on)
            }
            1 => llm::ollama(
                &self.server_url,
                &self.server_model,
                msgs,
                tools,
                self.opts,
                &sh.stop,
                &mut on,
            ),
            _ => llm::openai(
                &self.server_url,
                &self.server_model,
                msgs,
                tools,
                self.opts,
                &sh.stop,
                &mut on,
            ),
        }
    }

    fn call(&self, sh: &Shared, c: &llm::Call) -> String {
        if c.name.is_empty() {
            return format!(
                "Error: that tool call can't be run: {} ({}). Write it as {{\"name\": \"<tool>\", \"arguments\": {{…}}}}.",
                c.args["why"].as_str().unwrap_or("it isn't valid JSON"),
                c.args["text"].as_str().unwrap_or_default()
            );
        }
        if let Some(r) = tools::run(&c.name, &c.args, self.project.as_deref()) {
            return r.unwrap_or_else(|e| format!("Error: {e}"));
        }
        let mut servers = sh
            .servers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for s in servers.iter_mut() {
            if let Some(t) = s
                .tools
                .iter()
                .find(|t| mcp::exposed(&s.name, &t.name) == c.name)
                .map(|t| t.name.clone())
            {
                return s
                    .call(&t, &c.args)
                    .unwrap_or_else(|e| format!("Error: {e}"));
            }
        }
        let names: Vec<&str> = self.tools.iter().map(|t| t.name.as_str()).collect();
        format!(
            "Error: there's no tool called {}. The tools are: {}.",
            c.name,
            names.join(", ")
        )
    }

    fn meta(&self, who: &str, r: &Reply) -> String {
        let speed = if r.seconds > 0.0 && r.tokens > 0 {
            format!(" · {:.0} tok/s", r.tokens as f64 / r.seconds)
        } else {
            String::new()
        };
        format!("{who}|{} · {} tokens{speed}", self.engine_name(), r.tokens)
    }

    /// One speaker's turn, with tools: what it said and did.
    fn turn(
        &self,
        sh: &Shared,
        who: &str,
        mut msgs: Vec<Msg>,
        tools: &[ToolSpec],
        emit: &dyn Fn(Event),
    ) -> Result<Vec<(Msg, String)>, String> {
        let mut out = Vec::new();
        // Calls made this turn, with their results: a repeat gets the same result back.
        let mut made: Vec<(String, String)> = Vec::new();
        emit(Event::Speaker(who.into()));
        for round in 0..=6 {
            // After six rounds of calls, it answers from what it has, with no more tools.
            let tools = if round == 6 { &[][..] } else { tools };
            let r = self.generate(sh, &msgs, tools, emit)?;
            let mut text = r.text.clone();
            if text.trim().is_empty() && sh.stop.load(Ordering::Relaxed) {
                text = "(Stopped.)".into();
            } else if text.trim().is_empty() && (r.calls.is_empty() || round == 6) {
                // Never an empty bubble: say so, so the user knows to ask again.
                text = "(No answer: the model stopped without writing one. Ask again, or try a larger model.)".into();
            }
            let mut a = Msg::new(Role::Assistant, text);
            if round < 6 {
                a.calls = r.calls.clone();
            }
            out.push((a.clone(), self.meta(who, &r)));
            // What a small model writes before its calls is often a guess at their results
            // ("1234 * 5678 is 7098312"); it goes on from the calls and their results alone.
            if !a.calls.is_empty() {
                a.content.clear();
            }
            let calls = a.calls.clone();
            msgs.push(a);
            if calls.is_empty() || sh.stop.load(Ordering::Relaxed) {
                break;
            }
            for c in &calls {
                emit(Event::Call(c.name.clone(), c.args.clone()));
                let key = format!("{}{}", c.name, c.args);
                let result = match made.iter().find(|m| m.0 == key) {
                    Some((_, earlier)) => format!(
                        "{earlier}\n(This call was made already, with the same arguments, and that was its result. Use it.)"
                    ),
                    None => {
                        let r = shorten(self.call(sh, c));
                        made.push((key, r.clone()));
                        r
                    }
                };
                emit(Event::Result(c.name.clone(), result.clone()));
                let mut t = Msg::new(Role::Tool, result);
                t.name = c.name.clone();
                out.push((t.clone(), String::new()));
                msgs.push(t);
            }
            emit(Event::Speaker(who.into()));
        }
        Ok(out)
    }

    pub fn run(&self, sh: &Shared, emit: &dyn Fn(Event)) {
        sh.stop.store(false, Ordering::Relaxed);
        let result = if self.agents {
            self.three(sh, emit)
        } else {
            self.turn(sh, "Assistant", self.history.clone(), &self.tools, emit)
        };
        match result {
            Ok(kept) => emit(Event::Finished(kept)),
            Err(e) => emit(Event::Error(e)),
        }
    }

    /// Plan, do, review.
    fn three(&self, sh: &Shared, emit: &dyn Fn(Event)) -> Result<Vec<(Msg, String)>, String> {
        let request = self
            .history
            .iter()
            .rev()
            .find(|m| m.role == Role::User)
            .map(|m| m.content.clone())
            .unwrap_or_default();
        let mut kept = Vec::new();
        let names: Vec<String> = self
            .tools
            .iter()
            .map(|t| {
                format!(
                    "{}: {}",
                    t.name,
                    t.description.chars().take(80).collect::<String>()
                )
            })
            .collect();
        let plan_msgs = vec![
            Msg::new(
                Role::System,
                format!(
                    "You are the planner. Write a short numbered plan, three to five steps, for answering the user's request well. The assistant who follows it can use only these tools:\n{}\nSay which tool each step uses. Don't answer the request itself, and don't work out or guess any results: the assistant gets them from the tools.",
                    names.join("\n")
                ),
            ),
            Msg::new(Role::User, request.clone()),
        ];
        let plan = self.turn(sh, "Planner", plan_msgs, &[], emit)?;
        let plan_text = plan
            .first()
            .map(|p| p.0.content.clone())
            .unwrap_or_default();
        kept.extend(plan);
        let mut doing = self.history.clone();
        if let Some(sys) = doing.first_mut().filter(|m| m.role == Role::System) {
            sys.content
                .push_str(&format!("\n\nFollow this plan:\n{plan_text}"));
        }
        let done = self.turn(sh, "Assistant", doing, &self.tools, emit)?;
        let answer = done
            .iter()
            .rev()
            .find(|m| m.0.role == Role::Assistant && !m.0.content.is_empty())
            .map(|m| m.0.content.clone())
            .unwrap_or_default();
        // The reviewer sees what the tools returned, to check the answer's facts against.
        let results: Vec<String> = done
            .iter()
            .filter(|m| m.0.role == Role::Tool)
            .map(|m| {
                let r: String = m.0.content.chars().take(600).collect();
                format!("{}: {r}", m.0.name)
            })
            .collect();
        let results = if results.is_empty() {
            String::new()
        } else {
            format!("\n\nWhat the tools returned:\n{}", results.join("\n"))
        };
        kept.extend(done);
        let review = vec![
            Msg::new(
                Role::System,
                "You are the reviewer. Check the answer against the request, and against what the tools returned, for mistakes, gaps and unclear parts. Where the answer and a tool's result differ, the tool is right. Then give the final answer, improved, in full. Start with one line saying what you changed (or that it was right).",
            ),
            Msg::new(
                Role::User,
                format!("The request:\n{request}{results}\n\nThe answer:\n{answer}"),
            ),
        ];
        kept.extend(self.turn(sh, "Reviewer", review, &[], emit)?);
        Ok(kept)
    }
}

/// A tool's result as the model gets it: at most 4,000 characters. A whole command list or
/// web page would fill a small model's prompt, and on a CPU every character costs time.
fn shorten(r: String) -> String {
    let n = r.chars().count();
    if n <= 4000 {
        return r;
    }
    let keep: String = r.chars().take(4000).collect();
    format!("{keep}\n… ({} more characters not shown)", n - 4000)
}

#[cfg(test)]
mod tests {
    use super::shorten;

    #[test]
    fn long_results_are_shortened() {
        assert_eq!(shorten("short".into()), "short");
        let long = shorten("x".repeat(4500));
        assert!(long.starts_with(&"x".repeat(4000)));
        assert!(long.ends_with("… (500 more characters not shown)"));
    }
}
