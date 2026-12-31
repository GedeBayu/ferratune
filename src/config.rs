use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub tab: usize,
    /// Soundboard tab inserted before Pengaturan in alpha.11; old
    /// saved tab 7 meant Pengaturan, now 8.
    pub tab_migrated_soundboard: bool,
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
            tab_migrated_soundboard: true,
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
        let mut cfg: Self = config_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if !cfg.tab_migrated_soundboard {
            if cfg.tab == 7 {
                cfg.tab = 8;
            }
            cfg.tab_migrated_soundboard = true;
            cfg.save();
        }
        cfg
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
/// One canonical sink: an in-memory ring every panel reads, mirrored to
/// ferratune.log in the app data folder. No handle is held open, so the
/// writer and the UI reader never lock each other out.
pub const LOG_MAX_LINES: usize = 50;

static LOG_LINES: std::sync::Mutex<Option<std::collections::VecDeque<String>>> =
    std::sync::Mutex::new(None);

fn log_ring() -> std::sync::MutexGuard<'static, Option<std::collections::VecDeque<String>>> {
    let mut guard = LOG_LINES.lock().unwrap();
    if guard.is_none() {
        let existing = log_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        let mut ring: std::collections::VecDeque<String> =
            existing.lines().map(|l| l.to_string()).collect();
        while ring.len() > LOG_MAX_LINES {
            ring.pop_front();
        }
        *guard = Some(ring);
    }
    guard
}

pub fn log_line(msg: &str) {
    let snapshot = {
        let mut guard = log_ring();
        let ring = guard.as_mut().unwrap();
        ring.push_back(msg.to_string());
        while ring.len() > LOG_MAX_LINES {
            ring.pop_front();
        }
        ring.iter().cloned().collect::<Vec<_>>().join("\n")
    };
    if let Some(path) = log_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&path, format!("{snapshot}\n"));
    }
}

pub fn log_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("FerraTune").join("ferratune.log"))
}

pub fn read_log() -> String {
    let guard = log_ring();
    guard
        .as_ref()
        .map(|ring| ring.iter().cloned().collect::<Vec<_>>().join("\n"))
        .unwrap_or_default()
}

pub fn clear_log() {
    {
        let mut guard = log_ring();
        if let Some(ring) = guard.as_mut() {
            ring.clear();
        }
    }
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
