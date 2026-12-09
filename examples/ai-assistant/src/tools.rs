//! The tools the model can call that come with the app: a calculator, the clock, a web
//! page reader, and, in project assistant mode, files in the chosen folder (and nothing
//! outside it).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::llm::ToolSpec;

fn spec(name: &str, description: &str, parameters: Value) -> ToolSpec {
    ToolSpec {
        name: name.into(),
        description: description.into(),
        parameters,
    }
}

/// The general tools.
pub fn general() -> Vec<ToolSpec> {
    vec![
        spec(
            "calculator",
            "Works out an arithmetic expression exactly: + - * / ^, parentheses, sqrt, sin, cos, tan, ln, log, abs, pi, e.",
            json!({ "type": "object", "properties": { "expression": { "type": "string" } }, "required": ["expression"] }),
        ),
        spec(
            "current_time",
            "Today's date, the day of the week and the time here.",
            json!({ "type": "object", "properties": {} }),
        ),
        spec(
            "read_web_page",
            "Fetches a web page and returns its text (the first 4,000 characters).",
            json!({ "type": "object", "properties": { "url": { "type": "string" } }, "required": ["url"] }),
        ),
    ]
}

/// The project tools (project assistant mode).
pub fn project() -> Vec<ToolSpec> {
    vec![
        spec(
            "list_files",
            "Lists the files and folders in a folder of the project (default: its top).",
            json!({ "type": "object", "properties": { "path": { "type": "string", "description": "Relative to the project" } } }),
        ),
        spec(
            "read_file",
            "Reads a text file of the project, up to 400 lines from start_line.",
            json!({ "type": "object", "properties": { "path": { "type": "string" }, "start_line": { "type": "integer" } }, "required": ["path"] }),
        ),
        spec(
            "search_files",
            "Finds lines containing some text in the project's text files (up to 40).",
            json!({ "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] }),
        ),
    ]
}

/// Runs a built-in tool; `None` if `name` isn't one.
pub fn run(name: &str, args: &Value, project: Option<&Path>) -> Option<Result<String, String>> {
    let s = |k: &str| args[k].as_str().unwrap_or("").to_owned();
    Some(match name {
        "calculator" if s("expression").trim().is_empty() => {
            Err("Give the whole sum as one expression, like {\"expression\": \"38 + 905\"}.".into())
        }
        "calculator" => calc(&s("expression")).map(|v| {
            if v.fract() == 0.0 && v.abs() < 1e15 {
                format!("{}", v as i64)
            } else {
                format!("{v}")
            }
        }),
        "current_time" => {
            let now = chrono::Local::now();
            Ok(now.format("%A, %B %-d, %Y, %H:%M (UTC%:z)").to_string())
        }
        "read_web_page" => read_page(&s("url")),
        "list_files" | "read_file" | "search_files" => {
            let Some(root) = project else {
                return Some(Err("No project folder is chosen.".into()));
            };
            match name {
                "list_files" => list(root, &s("path")),
                "read_file" => read(
                    root,
                    &s("path"),
                    args["start_line"].as_u64().unwrap_or(1) as usize,
                ),
                _ => search(root, &s("text")),
            }
        }
        _ => return None,
    })
}

// --- The calculator: a small recursive-descent parser ---

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expr(&mut self) -> Result<f64, String> {
        let mut v = self.term()?;
        loop {
            if self.eat(b'+') {
                v += self.term()?;
            } else if self.eat(b'-') {
                v -= self.term()?;
            } else {
                return Ok(v);
            }
        }
    }
    fn term(&mut self) -> Result<f64, String> {
        let mut v = self.power()?;
        loop {
            if self.eat(b'*') {
                v *= self.power()?;
            } else if self.eat(b'/') {
                let d = self.power()?;
                if d == 0.0 {
                    return Err("Division by zero.".into());
                }
                v /= d;
            } else if self.eat(b'%') {
                v %= self.power()?;
            } else {
                return Ok(v);
            }
        }
    }
    /// `-2^2` is -4: the sign applies to the power.
    fn power(&mut self) -> Result<f64, String> {
        if self.eat(b'-') {
            return Ok(-self.power()?);
        }
        if self.eat(b'+') {
            return self.power();
        }
        let b = self.atom()?;
        if self.eat(b'^') {
            Ok(b.powf(self.power()?))
        } else {
            Ok(b)
        }
    }
    fn atom(&mut self) -> Result<f64, String> {
        self.ws();
        if self.eat(b'(') {
            let v = self.expr()?;
            if !self.eat(b')') {
                return Err("A ( isn't closed.".into());
            }
            return Ok(v);
        }
        let start = self.i;
        while self.i < self.s.len()
            && (self.s[self.i].is_ascii_digit()
                || self.s[self.i] == b'.'
                || self.s[self.i] == b'_'
                || self.s[self.i] == b',')
        {
            self.i += 1;
        }
        if self.i > start {
            let t: String = String::from_utf8_lossy(&self.s[start..self.i]).replace(['_', ','], "");
            return t.parse().map_err(|_| format!("{t} isn't a number."));
        }
        while self.i < self.s.len() && self.s[self.i].is_ascii_alphabetic() {
            self.i += 1;
        }
        let word = String::from_utf8_lossy(&self.s[start..self.i]).to_lowercase();
        match word.as_str() {
            "pi" => Ok(std::f64::consts::PI),
            "e" => Ok(std::f64::consts::E),
            "" => Err("Expected a number.".into()),
            f => {
                let x = self.atom()?;
                Ok(match f {
                    "sqrt" => x.sqrt(),
                    "sin" => x.sin(),
                    "cos" => x.cos(),
                    "tan" => x.tan(),
                    "ln" => x.ln(),
                    "log" => x.log10(),
                    "abs" => x.abs(),
                    "exp" => x.exp(),
                    _ => return Err(format!("Unknown function {f}.")),
                })
            }
        }
    }
}

pub fn calc(expr: &str) -> Result<f64, String> {
    let e = expr.replace('×', "*").replace('÷', "/").replace("**", "^");
    let mut p = P {
        s: e.as_bytes(),
        i: 0,
    };
    let v = p.expr()?;
    p.ws();
    if p.i != p.s.len() {
        return Err(format!("Couldn't read {expr:?} past {:?}.", &e[p.i..]));
    }
    if !v.is_finite() {
        return Err("The result isn't a finite number.".into());
    }
    Ok(v)
}

// --- Web pages ---

fn read_page(url: &str) -> Result<String, String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("Give a full address, starting with https://".into());
    }
    let html = ureq::Agent::config_builder()
        .user_agent("PeroxIDE Assistant sample")
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .build()
        .new_agent()
        .get(url)
        .call()
        .map_err(|e| format!("Couldn't fetch it: {e}"))?
        .body_mut()
        .with_config()
        .limit(4 << 20)
        .read_to_string()
        .map_err(|e| e.to_string())?;
    Ok(text_of(&html).chars().take(4000).collect())
}

/// HTML's readable text: no scripts, styles or tags, spaces collapsed.
pub fn text_of(html: &str) -> String {
    let mut out = String::new();
    let lower = html.to_ascii_lowercase();
    let mut i = 0;
    let b = html.as_bytes();
    while i < b.len() {
        if b[i] == b'<' {
            for skip in ["script", "style"] {
                if lower[i..].starts_with(&format!("<{skip}"))
                    && let Some(end) = lower[i..].find(&format!("</{skip}>"))
                {
                    i += end;
                }
            }
            match html[i..].find('>') {
                Some(end) => i += end + 1,
                None => break,
            }
            out.push(' ');
        } else {
            let next = html[i..].find('<').map_or(html.len(), |n| i + n);
            out.push_str(&html[i..next]);
            i = next;
        }
    }
    let out = out
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

// --- Project files ---

const SKIP: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".venv",
    "build",
    "dist",
    ".idea",
];

/// `rel` inside `root`, or an error if it would leave it.
fn inside(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let p = root
        .join(rel.trim_start_matches('/'))
        .canonicalize()
        .map_err(|_| format!("There's no {rel} in the project."))?;
    if p.starts_with(&root) {
        Ok(p)
    } else {
        Err("That's outside the project.".into())
    }
}

fn list(root: &Path, rel: &str) -> Result<String, String> {
    let dir = inside(root, if rel.is_empty() { "." } else { rel })?;
    let mut rows: Vec<String> = std::fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter(|e| !SKIP.contains(&e.file_name().to_string_lossy().as_ref()))
        .map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            if e.path().is_dir() {
                format!("{n}/")
            } else {
                format!("{n} ({} bytes)", e.metadata().map_or(0, |m| m.len()))
            }
        })
        .collect();
    rows.sort();
    rows.truncate(200);
    Ok(rows.join("\n"))
}

fn read(root: &Path, rel: &str, start: usize) -> Result<String, String> {
    if rel.trim().is_empty() || rel.trim() == "." {
        return Err("Give a file's path, like src/main.rs (list_files shows them).".into());
    }
    let f = inside(root, rel)?;
    let text = std::fs::read_to_string(&f).map_err(|_| format!("{rel} isn't a text file."))?;
    let lines: Vec<&str> = text.lines().collect();
    let from = start.max(1) - 1;
    let to = (from + 400).min(lines.len());
    let mut out: String = lines[from.min(lines.len())..to]
        .iter()
        .enumerate()
        .map(|(k, l)| format!("{:>4} {l}\n", from + k + 1))
        .collect();
    if to < lines.len() {
        out.push_str(&format!(
            "… {} more lines (start_line {} reads on)",
            lines.len() - to,
            to + 1
        ));
    }
    Ok(out)
}

fn search(root: &Path, text: &str) -> Result<String, String> {
    if text.trim().is_empty() {
        return Err("Say what to search for.".into());
    }
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let needle = text.to_lowercase();
    let mut hits = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.filter_map(Result::ok) {
            let p = e.path();
            let n = e.file_name().to_string_lossy().into_owned();
            if SKIP.contains(&n.as_str()) || n.starts_with('.') {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else if e.metadata().is_ok_and(|m| m.len() < 1_000_000)
                && let Ok(t) = std::fs::read_to_string(&p)
            {
                for (k, l) in t.lines().enumerate() {
                    if l.to_lowercase().contains(&needle) {
                        // With / between folders on every system, as the model writes paths.
                        let rel: Vec<String> = p
                            .strip_prefix(&root)
                            .unwrap_or(&p)
                            .components()
                            .map(|c| c.as_os_str().to_string_lossy().into_owned())
                            .collect();
                        let rel = rel.join("/");
                        hits.push(format!("{rel}:{}: {}", k + 1, l.trim()));
                        if hits.len() >= 40 {
                            return Ok(hits.join("\n"));
                        }
                    }
                }
            }
        }
    }
    Ok(if hits.is_empty() {
        format!("No line contains {text:?}.")
    } else {
        hits.join("\n")
    })
}

/// A few lines about a project, for the system prompt: its name, what's at the top, and
/// the start of its README.
pub fn overview(root: &Path) -> String {
    let name = root.file_name().map_or_else(
        || root.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let top = list(root, ".").unwrap_or_default();
    let readme = ["README.md", "README", "readme.md"]
        .iter()
        .find_map(|r| std::fs::read_to_string(root.join(r)).ok())
        .map(|t| t.chars().take(1500).collect::<String>())
        .unwrap_or_default();
    format!("The project is {name}. At its top:\n{top}\n\nIts README begins:\n{readme}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculator_and_files() {
        assert_eq!(calc("2 + 3 * 4").unwrap(), 14.0);
        assert_eq!(calc("(2 + 3) * 4").unwrap(), 20.0);
        assert_eq!(calc("2^3^2").unwrap(), 512.0);
        assert_eq!(calc("-2^2").unwrap(), -4.0);
        assert_eq!(calc("2^-1").unwrap(), 0.5);
        assert!((calc("sqrt(2) * sqrt 2").unwrap() - 2.0).abs() < 1e-12);
        assert_eq!(calc("1,000 × 3").unwrap(), 3000.0);
        assert!(calc("1/0").is_err());
        assert!(calc("2 +").is_err());
        assert!(calc("foo(2)").is_err());
        assert_eq!(
            run("calculator", &json!({ "expression": "21*2" }), None)
                .unwrap()
                .unwrap(),
            "42"
        );
        assert!(run("nope", &json!({}), None).is_none());
        assert_eq!(
            text_of("<p>Hi <b>there</b></p><script>x()</script> &amp; bye"),
            "Hi there & bye"
        );
        let dir = std::env::temp_dir().join(format!("assistant-tools-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("src/main.rs"),
            "fn main() {\n    // TODO: greet\n}\n",
        )
        .unwrap();
        assert!(list(&dir, "").unwrap().contains("src/"));
        assert!(
            read(&dir, "src/main.rs", 1)
                .unwrap()
                .contains("   2     // TODO: greet")
        );
        assert!(search(&dir, "todo").unwrap().starts_with("src/main.rs:2:"));
        assert!(read(&dir, "../../etc/passwd", 1).is_err());
        assert!(
            read(&dir, "", 1)
                .unwrap_err()
                .starts_with("Give a file's path")
        );
        assert!(
            run("read_file", &json!({ "path": "x" }), None)
                .unwrap()
                .is_err()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
