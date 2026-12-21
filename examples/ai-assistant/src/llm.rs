//! What every engine shares: chat messages, tool calls and tool descriptions, and the
//! three engines: the built-in one (a GGUF model run in this process by candle, pure Rust),
//! Ollama, and any OpenAI-compatible server (llama.cpp's llama-server, LM Studio…).

use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use candle_core::quantized::gguf_file;
use candle_core::{Device, Tensor};
use candle_transformers::generation::{LogitsProcessor, Sampling};
use candle_transformers::models::quantized_qwen2::ModelWeights;
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub name: String,
    pub args: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Msg {
    pub role: Role,
    pub content: String,
    /// An assistant's tool calls.
    pub calls: Vec<Call>,
    /// A tool result's tool.
    pub name: String,
}

impl Msg {
    pub fn new(role: Role, content: impl Into<String>) -> Msg {
        Msg {
            role,
            content: content.into(),
            calls: Vec::new(),
            name: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    /// A JSON Schema object.
    pub parameters: Value,
}

/// What a generation produced.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reply {
    pub text: String,
    pub calls: Vec<Call>,
    pub tokens: usize,
    pub seconds: f64,
}

/// Generation settings.
#[derive(Debug, Clone, Copy)]
pub struct Opts {
    pub temperature: f64,
    pub max_tokens: usize,
}

// --- The built-in engine ---

/// A new seed each time, so asking again can give a different answer.
fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(7, |d| d.as_nanos() as u64)
}

/// A Qwen2-family GGUF model loaded in memory.
pub struct Local {
    model: ModelWeights,
    tok: tokenizers::Tokenizer,
    eos: Vec<u32>,
    pub name: String,
}

impl std::fmt::Debug for Local {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Local({})", self.name)
    }
}

/// The prompt's tool instructions, as Qwen2.5 was trained on them.
fn tools_prompt(tools: &[ToolSpec]) -> String {
    let list: Vec<String> = tools
        .iter()
        .map(|t| json!({ "type": "function", "function": { "name": t.name, "description": t.description, "parameters": t.parameters } }).to_string())
        .collect();
    format!(
        "\n\n# Tools\n\nYou may call one or more functions to assist with the user query.\n\nYou are provided with function signatures within <tools></tools> XML tags:\n<tools>\n{}\n</tools>\n\nFor each function call, return a json object with function name and arguments within <tool_call></tool_call> XML tags:\n<tool_call>\n{{\"name\": <function-name>, \"arguments\": <args-json-object>}}\n</tool_call>",
        list.join("\n")
    )
}

/// ChatML, Qwen's chat format, with tool calls and results the way Qwen2.5 writes them.
pub fn chatml(msgs: &[Msg], tools: &[ToolSpec]) -> String {
    let mut out = String::new();
    for (i, m) in msgs.iter().enumerate() {
        match m.role {
            Role::System => {
                let extra = if tools.is_empty() {
                    String::new()
                } else {
                    tools_prompt(tools)
                };
                out.push_str(&format!(
                    "<|im_start|>system\n{}{extra}<|im_end|>\n",
                    m.content
                ));
            }
            Role::User => out.push_str(&format!("<|im_start|>user\n{}<|im_end|>\n", m.content)),
            Role::Assistant => {
                let mut body = m.content.clone();
                for c in &m.calls {
                    body.push_str(&format!(
                        "\n<tool_call>\n{}\n</tool_call>",
                        json!({ "name": c.name, "arguments": c.args })
                    ));
                }
                out.push_str(&format!(
                    "<|im_start|>assistant\n{}<|im_end|>\n",
                    body.trim()
                ));
            }
            Role::Tool => {
                // Consecutive results share one user turn.
                let first = i == 0 || msgs[i - 1].role != Role::Tool;
                let last = i + 1 == msgs.len() || msgs[i + 1].role != Role::Tool;
                if first {
                    out.push_str("<|im_start|>user");
                }
                out.push_str(&format!(
                    "\n<tool_response>\n{}\n</tool_response>",
                    m.content
                ));
                if last {
                    out.push_str("<|im_end|>\n");
                }
            }
        }
    }
    out.push_str("<|im_start|>assistant\n");
    out
}

/// Splits a model's output into what it says and the tool calls it makes.
pub fn split_calls(text: &str) -> (String, Vec<Call>) {
    let mut said = String::new();
    let mut calls = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("<tool_call>") {
        said.push_str(&rest[..start]);
        let after = &rest[start + "<tool_call>".len()..];
        let (body, next) = match after.find("</tool_call>") {
            Some(end) => (&after[..end], &after[end + "</tool_call>".len()..]),
            None => (after, ""),
        };
        let parsed = serde_json::from_str::<Value>(body.trim()).ok();
        if let Some(v) = &parsed
            && let Some(name) = v["name"].as_str()
        {
            {
                let args = match &v["arguments"] {
                    Value::String(s) => {
                        serde_json::from_str(s).unwrap_or(Value::Object(Default::default()))
                    }
                    Value::Null => Value::Object(Default::default()),
                    a => a.clone(),
                };
                calls.push(Call {
                    name: name.to_owned(),
                    args,
                });
            }
        } else if parsed.is_some() {
            calls.push(Call {
                name: String::new(),
                args: json!({ "text": body.trim(), "why": "it has no \"name\"" }),
            });
        } else if !body.trim().is_empty() {
            // A call the model got wrong is still a call: it's told so, and tries again.
            calls.push(Call {
                name: String::new(),
                args: json!({ "text": body.trim() }),
            });
        }
        rest = next;
    }
    said.push_str(rest);
    (said.trim().to_owned(), calls)
}

impl Local {
    /// Loads a GGUF model and its tokenizer.
    pub fn load(
        gguf: &std::path::Path,
        tokenizer: &std::path::Path,
        name: &str,
    ) -> Result<Local, String> {
        let mut f = std::fs::File::open(gguf)
            .map_err(|e| format!("Couldn't open {}: {e}", gguf.display()))?;
        let content =
            gguf_file::Content::read(&mut f).map_err(|e| format!("Not a GGUF model: {e}"))?;
        let arch = match content.metadata.get("general.architecture") {
            Some(gguf_file::Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        if arch != "qwen2" {
            return Err(format!(
                "The built-in engine runs Qwen2-family models; this one is {arch:?}."
            ));
        }
        let model = ModelWeights::from_gguf(content, &mut f, &Device::Cpu)
            .map_err(|e| format!("Couldn't load the model: {e}"))?;
        let tok = tokenizers::Tokenizer::from_file(tokenizer)
            .map_err(|e| format!("Couldn't load the tokenizer: {e}"))?;
        let eos = ["<|im_end|>", "<|endoftext|>"]
            .iter()
            .filter_map(|t| tok.token_to_id(t))
            .collect();
        Ok(Local {
            model,
            tok,
            eos,
            name: name.to_owned(),
        })
    }

    /// Generates a reply, streaming what it says (tool calls held back) to `on_text`.
    pub fn generate(
        &mut self,
        msgs: &[Msg],
        tools: &[ToolSpec],
        o: Opts,
        stop: &AtomicBool,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<Reply, String> {
        let e = |e: candle_core::Error| e.to_string();
        // Keep within ~6,000 tokens: first shorten the longest tool results, then drop the
        // oldest turns after the system prompt, but never the question being answered.
        let mut msgs = msgs.to_vec();
        let mut ids = self
            .tok
            .encode(chatml(&msgs, tools), false)
            .map_err(|e| e.to_string())?
            .get_ids()
            .to_vec();
        while ids.len() > 6000 {
            let longest = msgs
                .iter_mut()
                .filter(|m| m.role == Role::Tool && m.content.chars().count() > 800)
                .max_by_key(|m| m.content.len());
            if let Some(m) = longest {
                let keep: String = m
                    .content
                    .chars()
                    .take(m.content.chars().count() / 2)
                    .collect();
                m.content = format!("{keep}\n… (shortened)");
            } else if msgs.iter().rposition(|m| m.role == Role::User).unwrap_or(0) > 1 {
                msgs.remove(1);
            } else {
                break;
            }
            ids = self
                .tok
                .encode(chatml(&msgs, tools), false)
                .map_err(|e| e.to_string())?
                .get_ids()
                .to_vec();
        }
        // Qwen2.5's own settings: the 20 likeliest tokens, then the top 80% of those.
        let sampling = if o.temperature <= 0.01 {
            Sampling::ArgMax
        } else {
            Sampling::TopKThenTopP {
                k: 20,
                p: 0.8,
                temperature: o.temperature,
            }
        };
        let mut lp = LogitsProcessor::from_sampling(seed(), sampling);
        let dev = Device::Cpu;
        // The prompt is read 256 tokens at a time, so Stop works while a long one is read.
        let mut logits = None;
        for (n, chunk) in ids.chunks(256).enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Ok(Reply {
                    text: String::new(),
                    calls: Vec::new(),
                    tokens: 0,
                    seconds: 0.0,
                });
            }
            let input = Tensor::new(chunk, &dev)
                .map_err(e)?
                .unsqueeze(0)
                .map_err(e)?;
            logits = Some(
                self.model
                    .forward(&input, n * 256)
                    .map_err(e)?
                    .squeeze(0)
                    .map_err(e)?,
            );
        }
        let mut logits = logits.ok_or("The prompt is empty.")?;
        // Speed is generation's: from after the prompt is read.
        let started = std::time::Instant::now();
        let mut out: Vec<u32> = Vec::new();
        let mut shown = String::new();
        for pos in ids.len()..ids.len() + o.max_tokens {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let recent = &out[out.len().saturating_sub(64)..];
            let l = if recent.is_empty() {
                logits.clone()
            } else {
                candle_transformers::utils::apply_repeat_penalty(&logits, 1.05, recent)
                    .map_err(e)?
            };
            let next = lp.sample(&l).map_err(e)?;
            if self.eos.contains(&next) {
                break;
            }
            out.push(next);
            let text = self.tok.decode(&out, true).map_err(|e| e.to_string())?;
            // What it says, up to a tool call.
            let visible = text
                .split("<tool_call>")
                .next()
                .unwrap_or("")
                .trim_end_matches('<')
                .to_owned();
            if visible.len() > shown.len() && !visible.ends_with('\u{fffd}') {
                on_text(&visible);
                shown = visible;
            }
            let input = Tensor::new(&[next], &dev)
                .map_err(e)?
                .unsqueeze(0)
                .map_err(e)?;
            logits = self
                .model
                .forward(&input, pos)
                .map_err(e)?
                .squeeze(0)
                .map_err(e)?;
        }
        let text = self.tok.decode(&out, true).map_err(|e| e.to_string())?;
        let (said, calls) = split_calls(&text);
        Ok(Reply {
            text: said,
            calls,
            tokens: out.len(),
            seconds: started.elapsed().as_secs_f64(),
        })
    }
}

// --- Servers ---

fn agent(secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(secs)))
        .build()
        .into()
}

/// Posts JSON. A refusal (a 4xx or 5xx) is an error with the server's own reason
/// ("model \"llama3.2\" not found, try pulling it first"), not just its status.
fn post(url: &str, body: &Value) -> Result<ureq::http::Response<ureq::Body>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(600)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut resp = agent
        .post(url)
        .header("Content-Type", "application/json")
        .send(body.to_string())
        .map_err(|e| format!("no answer ({e})"))?;
    let status = resp.status().as_u16();
    if status < 400 {
        return Ok(resp);
    }
    let text = resp.body_mut().read_to_string().unwrap_or_default();
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let why = v["error"]["message"]
        .as_str()
        .or(v["error"].as_str())
        .map_or_else(|| text.trim().chars().take(300).collect(), str::to_owned);
    Err(if why.is_empty() {
        format!("it refused (HTTP {status})")
    } else {
        why
    })
}

fn base(url: &str) -> String {
    url.trim()
        .trim_end_matches('/')
        .trim_end_matches("/api")
        .trim_end_matches("/v1")
        .to_owned()
}

fn tool_json(tools: &[ToolSpec]) -> Value {
    Value::Array(
        tools
            .iter()
            .map(|t| json!({ "type": "function", "function": { "name": t.name, "description": t.description, "parameters": t.parameters } }))
            .collect(),
    )
}

/// Ollama's `/api/chat`, streamed.
pub fn ollama(
    url: &str,
    model: &str,
    msgs: &[Msg],
    tools: &[ToolSpec],
    o: Opts,
    stop: &AtomicBool,
    on_text: &mut dyn FnMut(&str),
) -> Result<Reply, String> {
    let messages: Vec<Value> = msgs
        .iter()
        .map(|m| match m.role {
            Role::System => json!({ "role": "system", "content": m.content }),
            Role::User => json!({ "role": "user", "content": m.content }),
            Role::Assistant => json!({ "role": "assistant", "content": m.content,
                "tool_calls": m.calls.iter().map(|c| json!({ "function": { "name": c.name, "arguments": c.args } })).collect::<Vec<_>>() }),
            Role::Tool => json!({ "role": "tool", "content": m.content, "tool_name": m.name }),
        })
        .collect();
    let mut body = json!({ "model": model, "messages": messages, "stream": true,
        "options": { "temperature": o.temperature, "num_predict": o.max_tokens } });
    if !tools.is_empty() {
        body["tools"] = tool_json(tools);
    }
    let started = std::time::Instant::now();
    let resp = post(&format!("{}/api/chat", base(url)), &body)
        .map_err(|e| format!("Ollama at {}: {e}", base(url)))?;
    let mut reply = Reply::default();
    let reader = std::io::BufReader::new(resp.into_body().into_reader());
    for line in reader.lines() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let line = line.map_err(|e| e.to_string())?;
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(err) = v["error"].as_str() {
            return Err(format!("Ollama: {err}"));
        }
        if let Some(t) = v["message"]["content"].as_str() {
            reply.text.push_str(t);
            reply.tokens += 1;
            on_text(&reply.text);
        }
        for c in v["message"]["tool_calls"].as_array().into_iter().flatten() {
            reply.calls.push(Call {
                name: c["function"]["name"].as_str().unwrap_or("").to_owned(),
                args: c["function"]["arguments"].clone(),
            });
        }
        if v["done"].as_bool() == Some(true) {
            reply.tokens = v["eval_count"]
                .as_u64()
                .map_or(reply.tokens, |n| n as usize);
            break;
        }
    }
    reply.seconds = started.elapsed().as_secs_f64();
    Ok(reply)
}

/// An OpenAI-compatible `/v1/chat/completions`, streamed (server-sent events).
pub fn openai(
    url: &str,
    model: &str,
    msgs: &[Msg],
    tools: &[ToolSpec],
    o: Opts,
    stop: &AtomicBool,
    on_text: &mut dyn FnMut(&str),
) -> Result<Reply, String> {
    let mut n = 0;
    let mut messages = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    for m in msgs {
        messages.push(match m.role {
            Role::System => json!({ "role": "system", "content": m.content }),
            Role::User => json!({ "role": "user", "content": m.content }),
            Role::Assistant if m.calls.is_empty() => json!({ "role": "assistant", "content": m.content }),
            Role::Assistant => {
                ids.clear();
                let calls: Vec<Value> = m
                    .calls
                    .iter()
                    .map(|c| {
                        n += 1;
                        let id = format!("call_{n}");
                        ids.push(id.clone());
                        json!({ "id": id, "type": "function", "function": { "name": c.name, "arguments": c.args.to_string() } })
                    })
                    .collect();
                json!({ "role": "assistant", "content": m.content, "tool_calls": calls })
            }
            Role::Tool => {
                let id = if ids.is_empty() { "call_0".to_owned() } else { ids.remove(0) };
                json!({ "role": "tool", "tool_call_id": id, "content": m.content })
            }
        });
    }
    let mut body = json!({ "model": model, "messages": messages, "stream": true, "temperature": o.temperature, "max_tokens": o.max_tokens });
    if !tools.is_empty() {
        body["tools"] = tool_json(tools);
    }
    let started = std::time::Instant::now();
    let resp = post(&format!("{}/v1/chat/completions", base(url)), &body)
        .map_err(|e| format!("The server at {}: {e}", base(url)))?;
    let mut reply = Reply::default();
    // Tool calls arrive in pieces, by index.
    let mut parts: Vec<(String, String)> = Vec::new();
    let reader = std::io::BufReader::new(resp.into_body().into_reader());
    for line in reader.lines() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let line = line.map_err(|e| e.to_string())?;
        let Some(data) = line.strip_prefix("data:").map(str::trim) else {
            continue;
        };
        if data == "[DONE]" {
            break;
        }
        let Ok(v) = serde_json::from_str::<Value>(data) else {
            continue;
        };
        let delta = &v["choices"][0]["delta"];
        if let Some(t) = delta["content"].as_str() {
            reply.text.push_str(t);
            reply.tokens += 1;
            on_text(&reply.text);
        }
        for c in delta["tool_calls"].as_array().into_iter().flatten() {
            let i = c["index"].as_u64().unwrap_or(0) as usize;
            while parts.len() <= i {
                parts.push((String::new(), String::new()));
            }
            if let Some(nm) = c["function"]["name"].as_str() {
                parts[i].0.push_str(nm);
            }
            if let Some(a) = c["function"]["arguments"].as_str() {
                parts[i].1.push_str(a);
            }
        }
    }
    reply.calls = parts
        .into_iter()
        .filter(|(n, _)| !n.is_empty())
        .map(|(name, a)| Call {
            name,
            args: serde_json::from_str(&a).unwrap_or(Value::Object(Default::default())),
        })
        .collect();
    // Some servers write the call into the text the Qwen way.
    if reply.calls.is_empty() && reply.text.contains("<tool_call>") {
        let (said, calls) = split_calls(&reply.text);
        reply.text = said;
        reply.calls = calls;
    }
    reply.seconds = started.elapsed().as_secs_f64();
    Ok(reply)
}

/// Whether a server answers, and its models.
pub fn test_server(url: &str, model: &str, is_ollama: bool) -> Result<String, String> {
    let path = if is_ollama { "/api/tags" } else { "/v1/models" };
    let text = agent(5)
        .get(&format!("{}{path}", base(url)))
        .call()
        .map_err(|e| format!("No answer from {}: {e}", base(url)))?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let names: Vec<String> = if is_ollama {
        v["models"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["name"].as_str().map(str::to_owned))
            .collect()
    } else {
        v["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["id"].as_str().map(str::to_owned))
            .collect()
    };
    if names
        .iter()
        .any(|n| n == model || n.split(':').next() == Some(model))
    {
        Ok(format!("Connected: {model} is ready."))
    } else if names.is_empty() {
        Err("Connected, but it has no models.".into())
    } else {
        Err(format!(
            "Connected, but there's no {model}. It has: {}.",
            names.join(", ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chatml_and_tool_calls() {
        let tools = vec![ToolSpec {
            name: "calculator".into(),
            description: "maths".into(),
            parameters: json!({ "type": "object" }),
        }];
        let mut a = Msg::new(Role::Assistant, "");
        a.calls.push(Call {
            name: "calculator".into(),
            args: json!({ "expression": "2+2" }),
        });
        let msgs = vec![
            Msg::new(Role::System, "Be brief."),
            Msg::new(Role::User, "2+2?"),
            a,
            Msg::new(Role::Tool, "4"),
        ];
        let p = chatml(&msgs, &tools);
        assert!(p.starts_with("<|im_start|>system\nBe brief.\n\n# Tools"));
        assert!(p.contains("<tool_call>\n{\"arguments\":{\"expression\":\"2+2\"},\"name\":\"calculator\"}\n</tool_call>"));
        assert!(p.contains("<|im_start|>user\n<tool_response>\n4\n</tool_response><|im_end|>"));
        assert!(p.ends_with("<|im_start|>assistant\n"));
        let (said, calls) = split_calls(
            "Let me work it out.\n<tool_call>\n{\"name\": \"calculator\", \"arguments\": {\"expression\": \"21*2\"}}\n</tool_call>",
        );
        assert_eq!(said, "Let me work it out.");
        assert_eq!(calls[0].args["expression"], "21*2");
        let (_, calls) = split_calls(
            "<tool_call>{\"name\": \"clock\", \"arguments\": \"{}\"}</tool_call><tool_call>{\"name\": \"x\"}",
        );
        assert_eq!(calls.len(), 2);
        assert_eq!(split_calls("plain").0, "plain");
        // A call that isn't JSON comes back as one with no name, to tell the model.
        let (said, calls) = split_calls("<tool_call>{\"name\": \"clock\", oops}</tool_call>");
        assert_eq!((said.as_str(), calls[0].name.as_str()), ("", ""));
        assert_eq!(calls[0].args["text"], "{\"name\": \"clock\", oops}");
    }
}
