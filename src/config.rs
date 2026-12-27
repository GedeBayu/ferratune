use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub tab: usize,
    /// Long lists start closed; the open/closed state is remembered.
    pub processes_expanded: bool,
    pub minimize_to_tray: bool,
    pub auto_update_check: bool,
    pub auto_boost: bool,
    pub boost_notify: bool,
    pub boost_close_apps: Vec<String>,
    pub boost_auto_standby: bool,
    pub boost_clean_webcache: bool,
    pub boost_clean_shader: bool,
    pub profiles_auto: bool,
    pub kuliah_close_apps: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            tab: 0,
            processes_expanded: false,
            minimize_to_tray: true,
            auto_update_check: true,
            auto_boost: true,
            boost_notify: true,
            // Empty by default: the user chooses which apps Boost may
            // close, so a fresh install never closes anything by itself.
            boost_close_apps: Vec::new(),
            boost_auto_standby: true,
            boost_clean_webcache: true,
            boost_clean_shader: false,
            profiles_auto: true,
            kuliah_close_apps: Vec::new(),
        }
    }
}

fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("FerraTune").join("config.json"))
}

impl Config {
    pub fn load() -> Self {
        config_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(path) = config_path() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(s) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(path, s);
            }
        }
    }
}

/// Log keeps only the newest 50 lines so it never grows unbounded.
pub const LOG_MAX_LINES: usize = 50;

pub fn log_line(msg: &str) {
    if let Some(dir) = dirs::data_local_dir().map(|d| d.join("FerraTune")) {
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("ferratune.log");
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        let mut lines: Vec<&str> = existing.lines().collect();
        lines.push(msg);
        let start = lines.len().saturating_sub(LOG_MAX_LINES);
        let mut out = lines[start..].join("\n");
        out.push('\n');
        let _ = std::fs::write(&path, out);
    }
}

pub fn log_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("FerraTune").join("ferratune.log"))
}

pub fn read_log() -> String {
    log_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
}

pub fn clear_log() {
    if let Some(path) = log_path() {
        let _ = std::fs::write(path, "");
    }
}

/// Fixed path the elevated clean helper writes its report to. The helper
/// never accepts a free path argument.
pub fn helper_clean_result_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("FerraTune").join("helper-clean-result.json"))
}

/// Fixed path the elevated startup helper reads its request from.
pub fn helper_startup_request_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("FerraTune").join("helper-startup-request.json"))
}
