//! File › Open from GitHub: a repository link is cloned (with the user's own git and its
//! credentials) into a folder, on a thread, and opened as the project when it's done.
//! `project.open_github` starts it, `project.clone_status` follows it.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

use perox_core::{Access, CommandBus, CommandError, CommandSpec};
use serde_json::{Value, json};

use crate::commands::AppState;

/// A GitHub link, understood.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// What git clones: `https://github.com/owner/repo.git`, or the SSH link as given.
    pub url: String,
    pub owner: String,
    pub repo: String,
    /// A branch, tag or commit the link names (`/tree/<ref>`, `/commit/<sha>`).
    pub reference: Option<String>,
}

/// Reads `https://github.com/owner/repo` (with `.git`, `/tree/<branch>`,
/// `/commit/<sha>`, `/releases/tag/<tag>`), `github.com/owner/repo`, `owner/repo`, or
/// `git@github.com:owner/repo.git`.
pub fn parse(link: &str) -> Result<Link, String> {
    let t = link.trim().trim_end_matches('/');
    let bad = || {
        format!(
            "`{t}` isn't a GitHub repository link: paste one such as https://github.com/owner/repo, or owner/repo."
        )
    };
    let (ssh, rest) = if let Some(r) = t.strip_prefix("git@github.com:") {
        (true, r)
    } else {
        let r = t
            .strip_prefix("https://")
            .or_else(|| t.strip_prefix("http://"))
            .unwrap_or(t);
        let r = r.strip_prefix("www.").unwrap_or(r);
        match r.strip_prefix("github.com/") {
            Some(r) => (false, r),
            None if !r.contains('.') || r.split('/').count() == 2 => (false, r),
            None => return Err(bad()),
        }
    };
    let parts: Vec<&str> = rest.split('/').collect();
    let [owner, repo, more @ ..] = &parts[..] else {
        return Err(bad());
    };
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    let ok = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    if !ok(owner) || !ok(repo) || repo == "." || repo == ".." {
        return Err(bad());
    }
    let reference = match more {
        [] => None,
        ["tree" | "commit", r @ ..] | ["releases", "tag", r @ ..] if !r.is_empty() => {
            Some(r.join("/"))
        }
        _ => return Err(bad()),
    };
    let url = if ssh {
        format!("git@github.com:{owner}/{repo}.git")
    } else {
        format!("https://github.com/{owner}/{repo}.git")
    };
    Ok(Link {
        url,
        owner: (*owner).to_owned(),
        repo: repo.to_owned(),
        reference,
    })
}

/// A commit id rather than a branch or tag name.
fn is_commit(r: &str) -> bool {
    (7..=40).contains(&r.len()) && r.chars().all(|c| c.is_ascii_hexdigit())
}

/// `owner/repo` of a remote URL, lower-cased, to tell whether a folder is already a
/// clone of the link.
fn repo_of(url: &str) -> Option<String> {
    parse(url)
        .ok()
        .map(|l| format!("{}/{}", l.owner, l.repo).to_lowercase())
}

/// A clone going on.
#[derive(Debug)]
pub struct Cloning {
    pub folder: PathBuf,
    pub link: Link,
    /// git's last progress line.
    pub progress: String,
    rx: Receiver<Msg>,
    child: Arc<Mutex<Option<std::process::Child>>>,
}

#[derive(Debug)]
enum Msg {
    Progress(String),
    Done(Result<(), String>),
}

/// What the last clone came to (for `project.clone_status`).
#[derive(Debug, Clone)]
pub enum Outcome {
    Opened(PathBuf),
    Failed(String),
    Cancelled,
}

/// git's words for a refused or missing repository, in ours.
fn explain(stderr: &str, link: &Link) -> String {
    let s = stderr.to_lowercase();
    if s.contains("could not read username")
        || s.contains("authentication failed")
        || s.contains("repository not found")
        || s.contains("permission denied (publickey)")
    {
        return format!(
            "GitHub didn't give access to {}/{}: it doesn't exist, or it's private and git isn't signed in to an account that can see it. Sign git in (for example `gh auth login` then `gh auth setup-git`, or a credential helper), or use the SSH link (git@github.com:{}/{}.git) with a key GitHub knows, then try again.",
            link.owner, link.repo, link.owner, link.repo
        );
    }
    if s.contains("remote branch") && s.contains("not found") {
        return format!(
            "{}/{} has no branch or tag `{}`.",
            link.owner,
            link.repo,
            link.reference.as_deref().unwrap_or_default()
        );
    }
    if s.contains("could not resolve host") {
        return "Couldn't reach GitHub: check the internet connection.".into();
    }
    let last = stderr
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("git clone failed");
    last.trim().trim_start_matches("fatal: ").to_owned()
}

/// Clones `link` into `parent/<repo>` (or opens that folder when it's already a clone
/// of it). `shallow`: the latest version only, without history.
pub fn start(s: &mut AppState, link: Link, parent: &Path, shallow: bool) -> Result<Value, String> {
    if s.cloning.is_some() {
        return Err("A repository is being cloned already: wait for it, or cancel it.".into());
    }
    let folder = parent.join(&link.repo);
    if folder.exists() {
        let same = crate::git::remote_url(&folder)
            .and_then(|u| repo_of(&u))
            .is_some_and(|r| Some(r) == repo_of(&link.url));
        if !same {
            return Err(format!(
                "{} already exists and isn't a clone of {}/{}: choose another folder.",
                folder.display(),
                link.owner,
                link.repo
            ));
        }
        let project = rust_project(&folder).ok_or_else(|| {
            format!(
                "{} is already a clone of {}/{}, but it isn't a Rust project (there's no Cargo.toml in it), so PeroxIDE can't open it.",
                folder.display(),
                link.owner,
                link.repo
            )
        })?;
        crate::ide::open_project(s, &project).map_err(|e| e.to_string())?;
        s.status = format!(
            "{}/{} was cloned here already: opened it (Source Control › Pull brings it up to date).",
            link.owner, link.repo
        );
        s.cloned = Some(Outcome::Opened(project.clone()));
        return Ok(json!({ "opened": project, "already_cloned": true }));
    }
    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let commit = link.reference.as_deref().filter(|r| is_commit(r));
    let mut cmd = perox_platform::command("git");
    cmd.args(["clone", "--progress"]);
    // A commit needs the history to check it out.
    if shallow && commit.is_none() {
        cmd.args(["--depth", "1"]);
    }
    if let (Some(r), None) = (&link.reference, commit) {
        cmd.args(["--branch", r]);
    }
    cmd.arg(&link.url)
        .arg(&folder)
        // No password prompt nobody can see: a private repository fails with a reason.
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("git isn't available, so nothing can be cloned: {e}"))?;
    let mut stderr = child.stderr.take();
    let child = Arc::new(Mutex::new(Some(child)));
    let (tx, rx) = mpsc::channel();
    let (held, ctx, l, dir) = (child.clone(), s.ctx.clone(), link.clone(), folder.clone());
    let commit = commit.map(str::to_owned);
    std::thread::spawn(move || {
        // git's progress is lines ended by \r as it counts: each is passed on.
        let mut all = String::new();
        let mut line = Vec::new();
        let mut buf = [0u8; 4096];
        while let Some(n) = stderr
            .as_mut()
            .and_then(|e| e.read(&mut buf).ok())
            .filter(|n| *n > 0)
        {
            for &b in &buf[..n] {
                if b == b'\r' || b == b'\n' {
                    let text = String::from_utf8_lossy(&line).trim().to_owned();
                    if !text.is_empty() {
                        all.push_str(&text);
                        all.push('\n');
                        let _ = tx.send(Msg::Progress(text));
                        ctx.request_repaint();
                    }
                    line.clear();
                } else {
                    line.push(b);
                }
            }
        }
        all.push_str(&String::from_utf8_lossy(&line));
        let status = held
            .lock()
            .ok()
            .and_then(|mut c| c.take())
            .map(|mut c| c.wait());
        let result = match status {
            // Cancelled: the child was taken (and killed) by `cancel`.
            None => Err(String::new()),
            Some(Ok(st)) if st.success() => match commit {
                Some(sha) => {
                    let _ = tx.send(Msg::Progress(format!("Checking out {sha}…")));
                    let out = perox_platform::command("git")
                        .args(["checkout", "--detach", &sha])
                        .current_dir(&dir)
                        .output();
                    match out {
                        Ok(o) if o.status.success() => Ok(()),
                        Ok(o) => Err(format!(
                            "Cloned, but commit {sha} isn't in it: {}",
                            String::from_utf8_lossy(&o.stderr).trim()
                        )),
                        Err(e) => Err(e.to_string()),
                    }
                }
                None => Ok(()),
            },
            Some(Ok(_)) => Err(explain(&all, &l)),
            Some(Err(e)) => Err(e.to_string()),
        };
        let _ = tx.send(Msg::Done(result));
        ctx.request_repaint();
    });
    s.status = format!("Cloning {}/{}…", link.owner, link.repo);
    s.cloned = None;
    s.cloning = Some(Cloning {
        folder: folder.clone(),
        link,
        progress: String::new(),
        rx,
        child,
    });
    Ok(json!({
        "started": "git clone",
        "folder": folder,
        "hint": "project.clone_status says how it's going; the project opens when it's done."
    }))
}

/// Stops the clone going on, and removes what it had made.
pub fn cancel(s: &mut AppState) -> bool {
    let Some(c) = s.cloning.take() else {
        return false;
    };
    if let Some(mut child) = c.child.lock().ok().and_then(|mut g| g.take()) {
        let _ = child.kill();
        let _ = child.wait();
    }
    // Only the folder this clone made (it didn't exist before it started).
    let _ = std::fs::remove_dir_all(&c.folder);
    s.status = format!("Cancelled cloning {}/{}.", c.link.owner, c.link.repo);
    s.cloned = Some(Outcome::Cancelled);
    true
}

/// Each frame: takes the clone's progress, and opens the project when it's done.
pub fn poll(s: &mut AppState) {
    let Some(c) = &mut s.cloning else {
        return;
    };
    let mut done = None;
    for m in c.rx.try_iter() {
        match m {
            Msg::Progress(p) => c.progress = p,
            Msg::Done(r) => done = Some(r),
        }
    }
    let Some(result) = done else {
        return;
    };
    let Some(c) = s.cloning.take() else {
        return;
    };
    let name = format!("{}/{}", c.link.owner, c.link.repo);
    match result {
        Ok(()) => {
            let Some(project) = rust_project(&c.folder) else {
                s.status = format!(
                    "Cloned {name} into {}, but it isn't a Rust project (there's no Cargo.toml in it), so PeroxIDE can't open it.",
                    c.folder.display()
                );
                s.cloned = Some(Outcome::Failed(s.status.clone()));
                return;
            };
            match crate::ide::open_project(s, &project) {
                Ok(_) => {
                    s.status = format!("Cloned {name} into {}", c.folder.display());
                    s.cloned = Some(Outcome::Opened(project));
                }
                Err(e) => {
                    s.status = format!("Cloned {name}, but couldn't open it: {e}");
                    s.cloned = Some(Outcome::Failed(s.status.clone()));
                }
            }
        }
        Err(e) => {
            let _ = std::fs::remove_dir_all(&c.folder);
            s.status = format!("Couldn't clone {name}: {e}");
            s.cloned = Some(Outcome::Failed(e));
        }
    }
}

/// The Rust project in a cloned repository: its top folder when that has a Cargo.toml,
/// else the shallowest folder below that has one (a repository holding more than the
/// Rust code). `None`: no Rust in it.
fn rust_project(repo: &Path) -> Option<PathBuf> {
    let mut level = vec![repo.to_owned()];
    for _ in 0..3 {
        let mut found: Vec<PathBuf> = level
            .iter()
            .filter(|d| d.join("Cargo.toml").is_file())
            .cloned()
            .collect();
        if !found.is_empty() {
            found.sort();
            return found.into_iter().next();
        }
        level = level
            .iter()
            .filter_map(|d| std::fs::read_dir(d).ok())
            .flat_map(|rd| rd.flatten().map(|e| e.path()))
            .filter(|p| {
                p.is_dir()
                    && p.file_name().is_some_and(|n| {
                        let n = n.to_string_lossy();
                        !n.starts_with('.') && n != "target" && n != "node_modules"
                    })
            })
            .collect();
    }
    None
}

/// Where clones go when no folder is given: the folder new apps went in last, else
/// `Projects` in the home folder.
pub fn default_parent(s: &AppState) -> PathBuf {
    s.settings
        .new_app_folder
        .clone()
        .filter(|d| d.is_dir())
        .or_else(|| {
            std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .map(|h| PathBuf::from(h).join("Projects"))
        })
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn register(bus: &mut CommandBus<AppState>) {
    let err = |m: String| CommandError::Failed(m);
    bus.register(
        CommandSpec::new(
            "project.open_github_dialog",
            "Open from GitHub…",
            Access::Edit,
        )
        .ui_only(),
        |s: &mut AppState, _| {
            s.show_clone_dialog = true;
            Ok(json!({}))
        },
    )
    .expect("valid");
    bus.register(
        CommandSpec::new("project.open_github", "Open from GitHub", Access::Execute)
            .description("Clones a GitHub repository with the user's own git (its credential helper or SSH keys sign in to private ones; nothing is asked for or stored) into `dest`/<repo>, then opens it as the project, PeroxIDE app or not. `url`: https://github.com/owner/repo (a /tree/<branch>, /commit/<sha> or /releases/tag/<tag> link checks that out), github.com/owner/repo, owner/repo or git@github.com:owner/repo.git. If that folder is already a clone of the repository it's opened as it is. Runs in the background: project.clone_status follows it.")
            .params(json!({ "type": "object", "required": ["url"], "properties": {
                "url": { "type": "string", "description": "The repository link" },
                "dest": { "type": "string", "description": "The folder to clone into (absolute; the repository gets its own folder inside it). Default: where new apps go, else ~/Projects" },
                "ref": { "type": "string", "description": "A branch, tag or commit to check out (default: the link's, else the repository's default branch)" },
                "shallow": { "type": "boolean", "description": "The latest version only, without history (faster); default false" }
            } })),
        move |s: &mut AppState, inv| {
            let mut link = parse(inv.str_arg("url")?).map_err(err)?;
            if let Some(r) = inv.args["ref"].as_str().filter(|r| !r.is_empty()) {
                link.reference = Some(r.to_owned());
            }
            let parent = match inv.args["dest"].as_str() {
                Some(d) if Path::new(d).is_absolute() => PathBuf::from(d),
                Some(_) => return Err(err("Give `dest` as an absolute path.".into())),
                None => default_parent(s),
            };
            let shallow = inv.bool_arg("shallow")?.unwrap_or(false);
            start(s, link, &parent, shallow).map_err(err)
        },
    )
    .expect("valid");
    bus.register(
        CommandSpec::new("project.clone_status", "Clone Status", Access::Read)
            .description("How the clone project.open_github started is going: `running` with git's last progress line, else how the last one ended (`opened` folder, `error`, or `cancelled`).")
            .params(json!({ "type": "object", "properties": {} })),
        |s: &mut AppState, _| {
            if let Some(c) = &s.cloning {
                return Ok(json!({ "running": true, "folder": c.folder, "progress": c.progress }));
            }
            Ok(match &s.cloned {
                None => json!({ "running": false }),
                Some(Outcome::Opened(f)) => json!({ "running": false, "opened": f }),
                Some(Outcome::Failed(e)) => json!({ "running": false, "error": e }),
                Some(Outcome::Cancelled) => json!({ "running": false, "cancelled": true }),
            })
        },
    )
    .expect("valid");
    bus.register(
        CommandSpec::new("project.cancel_clone", "Cancel Cloning", Access::Execute)
            .description("Stops the clone going on and removes the folder it was making."),
        |s: &mut AppState, _| Ok(json!({ "cancelled": cancel(s) })),
    )
    .expect("valid");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_of_every_shape() {
        let l = parse("https://github.com/deveshrai/perox-tools").unwrap();
        assert_eq!(l.url, "https://github.com/deveshrai/perox-tools.git");
        assert_eq!(
            (l.owner.as_str(), l.repo.as_str(), l.reference),
            ("deveshrai", "perox-tools", None)
        );
        assert_eq!(
            parse("owner/repo").unwrap().url,
            "https://github.com/owner/repo.git"
        );
        assert_eq!(parse("github.com/owner/repo.git/").unwrap().repo, "repo");
        assert_eq!(
            parse("https://github.com/o/r/tree/feature/login")
                .unwrap()
                .reference
                .as_deref(),
            Some("feature/login")
        );
        assert_eq!(
            parse("https://github.com/o/r/releases/tag/v1.2")
                .unwrap()
                .reference
                .as_deref(),
            Some("v1.2")
        );
        let c = parse("https://github.com/o/r/commit/0a5579eb649d").unwrap();
        assert!(is_commit(c.reference.as_deref().unwrap()));
        assert!(!is_commit("main"));
        assert_eq!(
            parse("git@github.com:o/r.git").unwrap().url,
            "git@github.com:o/r.git"
        );
        for bad in [
            "",
            "https://gitlab.com/o/r",
            "o",
            "https://github.com/o/r/issues/3",
            "o/..",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_folder_is_the_same_repository_whatever_the_link() {
        assert_eq!(
            repo_of("git@github.com:Owner/Repo.git"),
            repo_of("https://github.com/owner/repo")
        );
        assert_ne!(
            repo_of("https://github.com/owner/other"),
            repo_of("https://github.com/owner/repo")
        );
    }

    #[test]
    fn the_rust_project_may_be_in_a_folder_below() {
        let dir = std::env::temp_dir().join(format!("perox-gh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        assert_eq!(rust_project(&dir), None);
        std::fs::create_dir_all(dir.join("app/core")).unwrap();
        std::fs::write(dir.join("app/core/Cargo.toml"), "").unwrap();
        assert_eq!(rust_project(&dir), Some(dir.join("app/core")));
        std::fs::write(dir.join("Cargo.toml"), "").unwrap();
        assert_eq!(rust_project(&dir), Some(dir.clone()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_refused_repository_says_how_to_sign_in() {
        let l = parse("o/r").unwrap();
        let m = explain(
            "fatal: could not read Username for 'https://github.com': terminal prompts disabled",
            &l,
        );
        assert!(
            m.contains("gh auth login") && m.contains("git@github.com:o/r.git"),
            "{m}"
        );
        assert_eq!(explain("fatal: something odd\n", &l), "something odd");
    }
}
