//! Settings saved between runs, as JSON in the OS config folder
//! (`PEROXIDE_CONFIG_DIR` overrides the folder, for tests and portable installs).

use std::path::PathBuf;

use perox_core::Access;
use serde::{Deserialize, Serialize};

/// Default MCP port: SolidCraft uses 27880, so the two can run side by side.
pub const DEFAULT_MCP_PORT: u16 = 27890;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub mcp: McpSettings,
    /// Most recent first.
    pub recent_projects: Vec<PathBuf>,
    /// Where the last new app was made: New App's folder dialog starts there.
    pub new_app_folder: Option<PathBuf>,
    /// Run rustfmt (through rust-analyzer) when saving Rust files.
    pub format_on_save: bool,
    /// rust-analyzer runs plain `cargo check` on save instead of clippy (off: clippy).
    pub plain_check_on_save: bool,
    /// rust-analyzer analyses every library, platform layers included (off: light
    /// analysis, which leaves out what app code can't name and uses a fraction of the
    /// memory; see perox_lsp::light).
    pub full_analysis: bool,
    /// Open files per project root, restored when the project opens again.
    pub sessions: std::collections::BTreeMap<PathBuf, Session>,
    /// Don't play the opening animation.
    pub skip_intro: bool,
    /// The debug adapter to use instead of the lldb-dap PeroxIDE finds (ADR 0012).
    pub debugger_adapter: Option<PathBuf>,
    /// How Run puts an app on an Android device (PeroxIDE on Android).
    pub android: AndroidSettings,
    /// Light or dark, or as the system is.
    pub theme: Theme,
    /// The interface's size (1.0 is normal); `None` is 100 %.
    pub zoom: Option<f32>,
    /// The sidebars that are collapsed (`explorer`, `widgets`, `objects`:
    /// perox_designer::sidebar).
    pub collapsed: Vec<String>,
    /// Where these settings are saved. `None` (defaults, tests) never touches disk.
    #[serde(skip)]
    pub file: Option<PathBuf>,
}

/// How Run installs an app on Android.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AndroidSettings {
    pub install_with: InstallWith,
    /// The device to run on, by its Wireless debugging name (`adb-<serial>-<id>`);
    /// `None`: the device PeroxIDE runs on.
    pub device: Option<String>,
    /// When the on-screen keyboard comes up for a text field.
    pub on_screen_keyboard: OnScreenKeyboard,
}

/// When the on-screen keyboard comes up (PeroxIDE on Android).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnScreenKeyboard {
    /// When a text field is tapped, unless a keyboard is attached.
    #[default]
    Automatic,
    /// Never: keys come from a keyboard Android doesn't report (or another program).
    Off,
}

/// The IDE's colours (Settings › Appearance).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Light when the system is light, dark when it's dark.
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::System, Theme::Light, Theme::Dark];

    pub fn id(self) -> &'static str {
        match self {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    pub fn from_id(id: &str) -> Option<Theme> {
        Theme::ALL.into_iter().find(|t| t.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            Theme::System => "As the system",
            Theme::Light => "Light",
            Theme::Dark => "Dark",
        }
    }

    pub fn preference(self) -> eframe::egui::ThemePreference {
        match self {
            Theme::System => eframe::egui::ThemePreference::System,
            Theme::Light => eframe::egui::ThemePreference::Light,
            Theme::Dark => eframe::egui::ThemePreference::Dark,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallWith {
    /// Android's installer: Install, then Open (Play Protect may ask about a new app).
    #[default]
    Installer,
    /// Wireless debugging (adb): installed and started with no screens in between; the
    /// device has to be paired once.
    Adb,
}

/// A project's open files.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub open: Vec<PathBuf>,
    pub active: Option<PathBuf>,
    /// Breakpoints by file, 1-based lines.
    pub breakpoints: std::collections::BTreeMap<PathBuf, Vec<usize>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectFrom {
    /// `127.0.0.1` only.
    ThisComputer,
    /// The local network too.
    AnotherDevice,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct McpSettings {
    pub start_on_launch: bool,
    pub connect_from: ConnectFrom,
    pub port: u16,
    pub token: String,
    pub max_access: Access,
}

impl Default for McpSettings {
    fn default() -> Self {
        Self {
            start_on_launch: false,
            connect_from: ConnectFrom::ThisComputer,
            port: DEFAULT_MCP_PORT,
            token: String::new(),
            max_access: Access::Execute,
        }
    }
}

fn dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("PEROXIDE_CONFIG_DIR") {
        return Some(PathBuf::from(d));
    }
    directories::ProjectDirs::from("dev", "PeroxIDE", "PeroxIDE").map(|d| d.config_dir().to_owned())
}

fn path() -> Option<PathBuf> {
    dir().map(|d| d.join("settings.json"))
}

impl Settings {
    /// Loads settings; missing or unreadable files give defaults. Makes sure a token exists.
    pub fn load() -> Self {
        let file = path();
        let bytes = file.as_ref().and_then(|p| std::fs::read(p).ok());
        let parsed = bytes.as_deref().map(serde_json::from_slice::<Settings>);
        // A settings file that can't be read (cut short by a crash, edited by hand) is
        // kept beside the new one, not silently replaced: settings.json.unreadable.
        if let (Some(Err(_)), Some(p), Some(b)) = (&parsed, &file, &bytes)
            && !b.iter().all(u8::is_ascii_whitespace)
        {
            let _ = std::fs::write(p.with_extension("json.unreadable"), b);
        }
        let mut s: Settings = parsed.and_then(Result::ok).unwrap_or_default();
        s.file = file;
        if s.mcp.token.len() < 32 {
            s.mcp.token = perox_mcp::generate_token();
            s.save();
        }
        s
    }

    /// Puts a project at the top of the recent list and saves.
    pub fn remember_project(&mut self, root: &std::path::Path) {
        self.recent_projects.retain(|p| p != root);
        self.recent_projects.insert(0, root.to_owned());
        self.recent_projects.truncate(10);
        self.save();
    }

    /// Saves settings. The file holds the MCP token, so on Unix only the owner can read it.
    pub fn save(&self) {
        let Some(path) = &self.file else { return };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let Ok(json) = serde_json::to_vec_pretty(self) else {
            return;
        };
        let _ = crate::atomic::write_private(path, &json);
    }
}

/// The sizes Settings offers, with their labels (`None` is 100 %).
pub const ZOOMS: [(Option<f32>, &str); 4] = [
    (Some(0.75), "75 %"),
    (Some(0.9), "90 %"),
    (None, "100 %"),
    (Some(1.25), "125 %"),
];
