//! Model Context Protocol servers: their tools become the model's. Over HTTP (Streamable
//! HTTP, as PeroxIDE's own server speaks it) everywhere, and over a command's standard input
//! and output on desktops (`npx -y @modelcontextprotocol/server-filesystem ~/notes`).

use std::io::{BufRead, Write};
use std::time::Duration;

use serde_json::{Value, json};

use crate::llm::ToolSpec;

enum Link {
    Http {
        url: String,
        token: Option<String>,
        session: Option<String>,
        agent: ureq::Agent,
    },
    Stdio {
        child: std::process::Child,
        out: std::io::BufReader<std::process::ChildStdout>,
    },
}

pub struct Server {
    pub name: String,
    pub address: String,
    /// Its tools, under their own names.
    pub tools: Vec<ToolSpec>,
    link: Link,
    next: u64,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Server({})", self.name)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Link::Stdio { child, .. } = &mut self.link {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// The JSON-RPC answer in a reply that's JSON or server-sent events.
fn answer(text: &str, id: u64) -> Result<Value, String> {
    let candidates: Vec<&str> = if text.trim_start().starts_with('{') {
        vec![text]
    } else {
        text.lines()
            .filter_map(|l| l.strip_prefix("data:").map(str::trim))
            .collect()
    };
    for c in candidates {
        if let Ok(v) = serde_json::from_str::<Value>(c)
            && v["id"].as_u64() == Some(id)
        {
            if let Some(e) = v.get("error") {
                return Err(e["message"].as_str().unwrap_or("error").to_owned());
            }
            return Ok(v["result"].clone());
        }
    }
    Err("The server's answer had no result.".into())
}

impl Server {
    /// Connects: `http(s)://…/mcp [token]`, or a command to start.
    pub fn connect(address: &str) -> Result<Server, String> {
        let address = address.trim();
        let link = if address.starts_with("http://") || address.starts_with("https://") {
            let mut parts = address.split_whitespace();
            let url = parts.next().unwrap_or_default().to_owned();
            let token = parts.next().map(str::to_owned);
            let agent = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(60)))
                .build()
                .into();
            Link::Http {
                url,
                token,
                session: None,
                agent,
            }
        } else {
            if !perox_platform_can_spawn() {
                return Err("On this device, MCP servers are reached over HTTP: give an http(s):// address.".into());
            }
            let (shell, flag) = if cfg!(windows) {
                ("cmd", "/C")
            } else {
                ("sh", "-c")
            };
            let mut child = std::process::Command::new(shell)
                .args([flag, address])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|e| format!("Couldn't start {address}: {e}"))?;
            let out = std::io::BufReader::new(child.stdout.take().ok_or("no output")?);
            Link::Stdio { child, out }
        };
        let mut s = Server {
            name: address.into(),
            address: address.into(),
            tools: Vec::new(),
            link,
            next: 0,
        };
        let init = s.request(
            "initialize",
            json!({ "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": { "name": "PeroxIDE Assistant sample", "version": "1.0" } }),
        )?;
        if let Some(n) = init["serverInfo"]["name"].as_str() {
            s.name = n.to_owned();
        }
        s.notify("notifications/initialized")?;
        let list = s.request("tools/list", json!({}))?;
        s.tools = list["tools"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| {
                Some(ToolSpec {
                    name: t["name"].as_str()?.to_owned(),
                    description: t["description"]
                        .as_str()
                        .unwrap_or("")
                        .chars()
                        .take(300)
                        .collect(),
                    parameters: t
                        .get("inputSchema")
                        .cloned()
                        .unwrap_or(json!({ "type": "object" })),
                })
            })
            .collect();
        Ok(s)
    }

    fn send(&mut self, body: &Value, id: Option<u64>) -> Result<Value, String> {
        match &mut self.link {
            Link::Http {
                url,
                token,
                session,
                agent,
            } => {
                let mut req = agent
                    .post(url.as_str())
                    .header("Content-Type", "application/json")
                    .header("Accept", "application/json, text/event-stream");
                if let Some(t) = token {
                    req = req.header("Authorization", &format!("Bearer {t}"));
                }
                if let Some(sid) = session {
                    req = req.header("Mcp-Session-Id", sid.as_str());
                }
                let mut resp = req
                    .send(body.to_string())
                    .map_err(|e| format!("{url}: {e}"))?;
                if let Some(sid) = resp
                    .headers()
                    .get("mcp-session-id")
                    .and_then(|v| v.to_str().ok())
                {
                    *session = Some(sid.to_owned());
                }
                let text = resp
                    .body_mut()
                    .read_to_string()
                    .map_err(|e| e.to_string())?;
                match id {
                    Some(id) => answer(&text, id),
                    None => Ok(Value::Null),
                }
            }
            Link::Stdio { child, out } => {
                let stdin = child.stdin.as_mut().ok_or("the server's input is closed")?;
                writeln!(stdin, "{body}").map_err(|e| e.to_string())?;
                stdin.flush().map_err(|e| e.to_string())?;
                let Some(id) = id else { return Ok(Value::Null) };
                let mut line = String::new();
                loop {
                    line.clear();
                    if out.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
                        return Err("The server stopped.".into());
                    }
                    if let Ok(r) = answer(&line, id) {
                        return Ok(r);
                    }
                    if line.contains("\"error\"") && line.contains(&format!("\"id\":{id}")) {
                        return answer(&line, id);
                    }
                }
            }
        }
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        self.send(
            &json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }),
            Some(id),
        )
    }

    fn notify(&mut self, method: &str) -> Result<(), String> {
        self.send(&json!({ "jsonrpc": "2.0", "method": method }), None)
            .map(|_| ())
    }

    /// Calls a tool; its text content.
    pub fn call(&mut self, tool: &str, args: &Value) -> Result<String, String> {
        let r = self.request("tools/call", json!({ "name": tool, "arguments": args }))?;
        let text: Vec<String> = r["content"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| {
                c["text"]
                    .as_str()
                    .map_or_else(|| c.to_string(), str::to_owned)
            })
            .collect();
        let text = text.join("\n");
        if r["isError"].as_bool() == Some(true) {
            Err(text)
        } else {
            Ok(text)
        }
    }
}

/// Whether this system lets an app start other programs (not Android or iOS apps).
fn perox_platform_can_spawn() -> bool {
    !cfg!(any(target_os = "android", target_os = "ios"))
}

/// A server's tool as the model sees it: `server__tool`, letters, digits and _.
pub fn exposed(server: &str, tool: &str) -> String {
    let clean = |s: &str| {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect::<String>()
    };
    format!("{}__{}", clean(server), clean(tool))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_and_names() {
        assert_eq!(
            answer(r#"{"jsonrpc":"2.0","id":3,"result":{"ok":true}}"#, 3).unwrap()["ok"],
            true
        );
        let sse =
            "event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"tools\":[]}}\n\n";
        assert!(answer(sse, 2).unwrap()["tools"].is_array());
        assert!(answer(r#"{"jsonrpc":"2.0","id":4,"error":{"message":"nope"}}"#, 4).is_err());
        assert_eq!(exposed("PeroxIDE", "file.read"), "peroxide__file_read");
        // A server that speaks MCP over stdio: a tiny one in sh, answering canned lines.
        if cfg!(unix) {
            let script = r#"read a; echo '{"jsonrpc":"2.0","id":1,"result":{"serverInfo":{"name":"echo"}}}'; read b; read c; echo '{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"say","description":"Says it","inputSchema":{"type":"object"}}]}}'; read d; echo '{"jsonrpc":"2.0","id":3,"result":{"content":[{"type":"text","text":"hello"}]}}'"#;
            let mut s = Server::connect(script).unwrap();
            assert_eq!(s.name, "echo");
            assert_eq!(s.tools[0].name, "say");
            assert_eq!(s.call("say", &json!({})).unwrap(), "hello");
        }
    }
}
