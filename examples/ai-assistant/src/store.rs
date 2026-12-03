//! Chats, kept in SQLite (perox-ui's `Database`), and the settings in `settings.json`.

use perox_ui::data::{Database, Error};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::llm::{Call, Msg, Role};

#[derive(Debug)]
pub struct Store {
    db: Database,
}

impl Store {
    pub fn open(url: &str) -> Result<Store, Error> {
        let db = Database::open(url)?;
        db.execute("CREATE TABLE IF NOT EXISTS sessions (id INTEGER PRIMARY KEY, title TEXT NOT NULL, created TEXT NOT NULL)")?;
        db.execute("CREATE TABLE IF NOT EXISTS messages (id INTEGER PRIMARY KEY, session INTEGER NOT NULL, role INTEGER NOT NULL, content TEXT NOT NULL, name TEXT NOT NULL DEFAULT '', calls TEXT NOT NULL DEFAULT '[]', meta TEXT NOT NULL DEFAULT '')")?;
        Ok(Store { db })
    }

    pub fn new_session(&self, title: &str) -> Result<i64, Error> {
        self.db.insert_with(
            "INSERT INTO sessions (title, created) VALUES (?, ?)",
            &[title.into(), chrono::Local::now().to_rfc3339().into()],
        )
    }

    pub fn remove(&self, id: i64) -> Result<(), Error> {
        self.db
            .execute_with("DELETE FROM messages WHERE session = ?", &[id.into()])?;
        self.db
            .execute_with("DELETE FROM sessions WHERE id = ?", &[id.into()])
            .map(|_| ())
    }

    /// (id, title, created), newest first.
    pub fn sessions(&self) -> Result<Vec<(i64, String, String)>, Error> {
        Ok(self
            .db
            .query("SELECT id, title, created FROM sessions ORDER BY id DESC")?
            .rows
            .into_iter()
            .map(|r| (r[0].parse().unwrap_or(0), r[1].clone(), r[2].clone()))
            .collect())
    }

    pub fn add(&self, session: i64, m: &Msg, meta: &str) -> Result<i64, Error> {
        let role: i64 = match m.role {
            Role::System => 9,
            Role::User => 0,
            Role::Assistant => 1,
            Role::Tool => 2,
        };
        let calls = Value::Array(
            m.calls
                .iter()
                .map(|c| serde_json::json!({ "name": c.name, "args": c.args }))
                .collect(),
        )
        .to_string();
        self.db.insert_with(
            "INSERT INTO messages (session, role, content, name, calls, meta) VALUES (?, ?, ?, ?, ?, ?)",
            &[session.into(), role.into(), m.content.clone().into(), m.name.clone().into(), calls.into(), meta.into()],
        )
    }

    /// A chat's messages, with each one's note (model, speed).
    pub fn messages(&self, session: i64) -> Result<Vec<(Msg, String)>, Error> {
        Ok(self
            .db
            .query_with("SELECT role, content, name, calls, meta FROM messages WHERE session = ? ORDER BY id", &[session.into()])?
            .rows
            .into_iter()
            .map(|r| {
                let role = match r[0].as_str() {
                    "0" => Role::User,
                    "1" => Role::Assistant,
                    "2" => Role::Tool,
                    _ => Role::System,
                };
                let calls = serde_json::from_str::<Value>(&r[3])
                    .ok()
                    .and_then(|v| v.as_array().cloned())
                    .unwrap_or_default()
                    .into_iter()
                    .map(|c| Call { name: c["name"].as_str().unwrap_or("").to_owned(), args: c["args"].clone() })
                    .collect();
                (Msg { role, content: r[1].clone(), calls, name: r[2].clone() }, r[4].clone())
            })
            .collect())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// 0 built in, 1 Ollama, 2 an OpenAI-compatible server.
    pub engine: i32,
    /// The built-in engine's model (an index into `models::MODELS`).
    pub model: usize,
    pub server_url: String,
    pub server_model: String,
    pub temperature: f64,
    pub max_tokens: usize,
    pub disabled_tools: Vec<String>,
    pub servers: Vec<String>,
    pub project_dir: String,
    pub project_mode: bool,
    pub agents: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            engine: 0,
            model: 1,
            server_url: "http://127.0.0.1:11434".into(),
            server_model: "llama3.2".into(),
            temperature: 0.7,
            max_tokens: 1024,
            disabled_tools: Vec::new(),
            servers: Vec::new(),
            project_dir: String::new(),
            project_mode: false,
            agents: false,
        }
    }
}

impl Settings {
    pub fn load(path: &std::path::Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &std::path::Path) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_chats() {
        let s = Store::open("sqlite::memory:").unwrap();
        let id = s.new_session("New chat").unwrap();
        let mut a = Msg::new(Role::Assistant, "Working it out");
        a.calls.push(Call {
            name: "calculator".into(),
            args: serde_json::json!({ "expression": "6*7" }),
        });
        s.add(id, &Msg::new(Role::User, "6×7? It's \"maths\""), "")
            .unwrap();
        s.add(id, &a, "qwen · 20 tok/s").unwrap();
        let mut t = Msg::new(Role::Tool, "42");
        t.name = "calculator".into();
        s.add(id, &t, "").unwrap();
        let back = s.messages(id).unwrap();
        assert_eq!(back.len(), 3);
        assert_eq!(back[0].0.content, "6×7? It's \"maths\"");
        assert_eq!(back[1].0.calls[0].args["expression"], "6*7");
        assert_eq!(back[1].1, "qwen · 20 tok/s");
        assert_eq!(back[2].0.name, "calculator");
        assert_eq!(s.sessions().unwrap()[0].1, "New chat");
        s.remove(id).unwrap();
        assert!(s.sessions().unwrap().is_empty());
    }
}
