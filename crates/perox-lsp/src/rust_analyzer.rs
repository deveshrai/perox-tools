//! Starting rust-analyzer with the capabilities PeroxIDE uses.

use std::path::Path;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use serde_json::{Value, json};

use crate::client::{Client, Event};
use crate::uri;

/// A running, initialised rust-analyzer.
#[derive(Debug)]
pub struct RustAnalyzer {
    pub client: Client,
    /// Columns are chars (utf-32). If false the server chose utf-16.
    pub utf32: bool,
    /// Semantic token legend.
    pub token_types: Vec<String>,
    pub token_modifiers: Vec<String>,
}

pub const TOKEN_TYPES: &[&str] = &[
    "namespace",
    "type",
    "class",
    "enum",
    "interface",
    "struct",
    "typeParameter",
    "parameter",
    "variable",
    "property",
    "enumMember",
    "event",
    "function",
    "method",
    "macro",
    "keyword",
    "modifier",
    "comment",
    "string",
    "number",
    "regexp",
    "operator",
    "decorator",
    "lifetime",
    "selfKeyword",
    "builtinType",
    "typeAlias",
    "union",
    "trait",
    "attribute",
    "constParameter",
    "label",
    "boolean",
    "generic",
];
pub const TOKEN_MODIFIERS: &[&str] = &[
    "declaration",
    "definition",
    "readonly",
    "static",
    "deprecated",
    "abstract",
    "async",
    "modification",
    "documentation",
    "defaultLibrary",
    "mutable",
    "unsafe",
    "consuming",
    "callable",
    "constant",
    "library",
];

/// Where rust-analyzer's own cargo runs build. Its checks go to a folder of their own
/// (target/rust-analyzer), so a check after a save never holds the lock a Run or a Build
/// is waiting for ("Blocking waiting for file lock on build directory"). PeroxIDE apps
/// share their compiled libraries in one build folder (.cargo/config.toml): the checks
/// get a shared folder of their own beside it, so they're shared between apps too.
fn cargo_options(root: &Path) -> Value {
    let mut o = json!({ "buildScripts": { "enable": true }, "targetDir": true });
    if let Some((k, v)) = analyzer_env(root) {
        o["extraEnv"] = json!({ k: v });
    }
    o
}

/// The environment rust-analyzer's own cargo runs need: for PeroxIDE apps, which share
/// their compiled libraries, the shared build folder of its own. On Android every
/// project builds in a shared folder (PeroxIDE sets `CARGO_BUILD_BUILD_DIR`: programs
/// start only from its own storage), so rust-analyzer always gets its own there.
pub fn analyzer_env(root: &Path) -> Option<(&'static str, &'static str)> {
    (cfg!(target_os = "android")
        || std::fs::read_to_string(root.join(".cargo").join("config.toml"))
            .is_ok_and(|c| c.contains("build/peroxide-apps")))
    .then_some(("CARGO_BUILD_BUILD_DIR", ANALYZER_BUILD_DIR))
}

/// Where rust-analyzer's own checks build: `target/rust-analyzer`, as with `targetDir`.
pub fn analyzer_target_dir(root: &Path) -> std::path::PathBuf {
    root.join("target").join("rust-analyzer")
}

/// Light analysis ([`crate::light`]): the project file to load, and the command line
/// of the check on save (cargo's JSON with absolute file names).
#[derive(Debug, Clone)]
pub struct LightSetup {
    pub project: std::path::PathBuf,
    pub check: Vec<String>,
    /// Folders of generated code to watch ([`crate::light::Light::generated`]).
    pub generated: Vec<std::path::PathBuf>,
}

/// The build folder rust-analyzer's checks of PeroxIDE apps share (cargo fills in the
/// `{cargo-cache-home}`).
pub const ANALYZER_BUILD_DIR: &str = "{cargo-cache-home}/build/peroxide-apps-analyzer";

/// `check_command`: what rust-analyzer runs on save, `"clippy"` or `"check"`.
/// `scope`: what full analysis's checks cover, as cargo's arguments (`-p <package>`);
/// empty for the whole workspace.
pub fn initialize_params(
    root: &Path,
    check_command: &str,
    light: Option<&LightSetup>,
    scope: &[String],
) -> Value {
    let root_uri = uri::from_path(root);
    let mut params = json!({
        "processId": std::process::id(),
        "clientInfo": { "name": "PeroxIDE", "version": env!("CARGO_PKG_VERSION") },
        "rootUri": root_uri,
        "workspaceFolders": [{ "uri": root_uri, "name": root.file_name().and_then(|n| n.to_str()).unwrap_or("project") }],
        "capabilities": {
            "general": { "positionEncodings": ["utf-32", "utf-16"] },
            "window": { "workDoneProgress": true },
            "workspace": { "configuration": false, "workspaceFolders": true, "applyEdit": false,
                "workspaceEdit": { "documentChanges": true } },
            "textDocument": {
                "synchronization": { "didSave": true, "dynamicRegistration": false },
                "completion": {
                    "contextSupport": true,
                    "completionItem": {
                        "snippetSupport": true,
                        "commitCharactersSupport": false,
                        "documentationFormat": ["markdown", "plaintext"],
                        "deprecatedSupport": true,
                        "preselectSupport": true,
                        "labelDetailsSupport": true,
                        "insertReplaceSupport": false,
                        // rust-analyzer offers auto-import items only if their `use`
                        // edits can be resolved lazily, when the item is accepted.
                        "resolveSupport": { "properties": ["additionalTextEdits"] },
                        "tagSupport": { "valueSet": [1] }
                    },
                    "completionItemKind": { "valueSet": (1..=25).collect::<Vec<u8>>() }
                },
                "hover": { "contentFormat": ["markdown", "plaintext"] },
                "signatureHelp": {
                    "contextSupport": true,
                    "signatureInformation": {
                        "documentationFormat": ["markdown", "plaintext"],
                        "parameterInformation": { "labelOffsetSupport": true },
                        "activeParameterSupport": true
                    }
                },
                "definition": { "linkSupport": false },
                "references": {},
                "rename": { "prepareSupport": false },
                "formatting": {},
                "inlayHint": { "resolveSupport": { "properties": [] } },
                "codeAction": {
                    "codeActionLiteralSupport": { "codeActionKind": { "valueSet": [
                        "", "quickfix", "refactor", "refactor.extract", "refactor.inline", "refactor.rewrite", "source", "source.organizeImports"
                    ] } },
                    "resolveSupport": { "properties": ["edit"] },
                    "dataSupport": true,
                    "isPreferredSupport": true
                },
                "publishDiagnostics": { "relatedInformation": false, "versionSupport": true },
                "semanticTokens": {
                    "requests": { "full": true, "range": false },
                    "tokenTypes": TOKEN_TYPES,
                    "tokenModifiers": TOKEN_MODIFIERS,
                    "formats": ["relative"],
                    "multilineTokenSupport": false,
                    "overlappingTokenSupport": false
                }
            },
            "experimental": { "serverStatusNotification": true }
        },
        "initializationOptions": {
            "check": { "command": check_command },
            "checkOnSave": true,
            "cargo": cargo_options(root),
            "procMacro": { "enable": true },
            "completion": {
                "autoimport": { "enable": true },
                "postfix": { "enable": true },
                "callable": { "snippets": "fill_arguments" },
                "privateEditable": { "enable": true },
                "limit": 200,
                // PeroxIDE app snippets; each only appears where its crate is a dependency.
                "snippets": { "custom": perox_snippets() }
            },
            "imports": { "granularity": { "group": "module" }, "prefix": "plain" },
            "semanticHighlighting": { "strings": { "enable": false } },
            "inlayHints": {
                "typeHints": { "enable": true, "hideClosureInitialization": true },
                "parameterHints": { "enable": true },
                "chainingHints": { "enable": true },
                "closingBraceHints": { "enable": false },
                "maxLength": 25
            },
            // Off: rust-analyzer's experimental diagnostics report false errors (e.g. an
            // "unresolved import" on `std` in a crate that compiles). Type errors come from
            // the compiler check on save instead.
            "diagnostics": { "experimental": { "enable": false } }
        }
    });
    if light.is_none() {
        // Full analysis: build scripts run with the check on save's own command, so the
        // generated code it remakes (a form's Rust) is the code rust-analyzer reads.
        // clippy's builds are kept apart from check's, in other folders.
        let td = analyzer_target_dir(root).to_string_lossy().into_owned();
        let mut cmd: Vec<String> = ["cargo", check_command, "--quiet"].map(String::from).into();
        if scope.is_empty() {
            cmd.push("--workspace".into());
        } else {
            cmd.extend(scope.iter().cloned());
        }
        cmd.extend(
            [
                "--message-format=json",
                "--all-targets",
                "--keep-going",
                "--target-dir",
                &td,
            ]
            .map(String::from),
        );
        params["initializationOptions"]["cargo"]["buildScripts"]["overrideCommand"] = json!(cmd);
    }
    if let Some(l) = light {
        let o = &mut params["initializationOptions"];
        o["linkedProjects"] = json!([l.project.to_string_lossy()]);
        o["check"]["overrideCommand"] = json!(l.check);
        if let Some((k, v)) = analyzer_env(root) {
            o["check"]["extraEnv"] = json!({ k: v });
        }
    }
    params
}

/// Merges `extra` into `base`: objects key by key, anything else replaced.
pub fn merge(base: &mut Value, extra: &Value) {
    match (base, extra) {
        (Value::Object(b), Value::Object(e)) => {
            for (k, v) in e {
                merge(b.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (b, e) => *b = e.clone(),
    }
}

/// Snippets for PeroxIDE apps (rust-analyzer's custom snippet format). `requires`
/// keeps them out of projects that don't use `perox_ui`.
fn perox_snippets() -> serde_json::Value {
    let snip = |prefix: &str, body: &str, description: &str| {
        serde_json::json!({
            "prefix": prefix,
            "body": body,
            "description": description,
            "requires": "perox_ui",
            "scope": "expr"
        })
    };
    serde_json::json!({
        "Message box": snip("msgbox", "perox_ui::msgbox::info(ui, \"${1:Title}\", \"${2:Message}\");", "A native information message box"),
        "Message box: warning": snip("msgwarn", "perox_ui::msgbox::warning(ui, \"${1:Title}\", \"${2:Message}\");", "A native warning message box"),
        "Message box: error": snip("msgerror", "perox_ui::msgbox::error(ui, \"${1:Title}\", \"${2:Message}\");", "A native error message box"),
        "Message box: OK/Cancel": snip("msgconfirm", "if perox_ui::msgbox::confirm(ui, \"${1:Title}\", \"${2:Are you sure?}\") {\n    $0\n}", "OK / Cancel; true for OK"),
        "Message box: Yes/No": snip("msgask", "if perox_ui::msgbox::ask(ui, \"${1:Title}\", \"${2:Question?}\") {\n    $0\n}", "Yes / No; true for Yes"),
        "Show dialog": snip("dialog", "if let Ok(dialog) = ${1:SettingsDialog}::new() {\n    let _ = dialog.exec(Some(slint::ComponentHandle::window(ui)), move |result| {\n        if result.accepted() {\n            $0\n        }\n    });\n}", "Show a .slint Dialog over this window and handle OK")
    })
}

/// Starts rust-analyzer for `root` and completes the handshake. Blocks up to a minute:
/// call from a background thread.
pub fn start(
    program: &Path,
    root: &Path,
    env: &[(String, String)],
    check_command: &str,
    light: Option<&LightSetup>,
    scope: &[String],
    wake: impl Fn() + Send + Sync + 'static,
) -> Result<(RustAnalyzer, Receiver<Event>), String> {
    let (client, events) = Client::spawn(program, &[], root, env, wake)
        .map_err(|e| format!("couldn't start rust-analyzer: {e}"))?;
    let mut params = initialize_params(root, check_command, light, scope);
    // `PEROXIDE_RA_OPTIONS`: JSON merged over the options (for measuring, and for users
    // who want rust-analyzer set differently).
    if let Some(extra) = std::env::var("PEROXIDE_RA_OPTIONS")
        .ok()
        .and_then(|v| serde_json::from_str::<Value>(&v).ok())
    {
        merge(&mut params["initializationOptions"], &extra);
    }
    let init = client.request_blocking("initialize", params, Duration::from_secs(60))?;
    client.notify("initialized", json!({}));
    let caps = &init["capabilities"];
    let utf32 = caps["positionEncoding"].as_str() == Some("utf-32");
    let legend = &caps["semanticTokensProvider"]["legend"];
    let strings = |v: &Value| -> Vec<String> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };
    Ok((
        RustAnalyzer {
            client,
            utf32,
            token_types: strings(&legend["tokenTypes"]),
            token_modifiers: strings(&legend["tokenModifiers"]),
        },
        events,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_build_in_a_folder_of_their_own() {
        let dir = std::env::temp_dir().join(format!("perox-ra-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".cargo")).unwrap();
        let o = cargo_options(&dir);
        assert_eq!(o["targetDir"], true);
        assert!(
            o.get("extraEnv").is_none(),
            "an ordinary project keeps its build folder"
        );
        std::fs::write(
            dir.join(".cargo").join("config.toml"),
            "[build]\nbuild-dir = \"{cargo-cache-home}/build/peroxide-apps\"\n",
        )
        .unwrap();
        let o = cargo_options(&dir);
        assert_eq!(o["extraEnv"]["CARGO_BUILD_BUILD_DIR"], ANALYZER_BUILD_DIR);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
