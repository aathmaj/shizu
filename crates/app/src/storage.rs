//! Persistent user profile data (bookmarks, high score, session history/downloads).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// A saved bookmark entry persisted to `bookmarks.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    #[serde(default = "default_pinned_to_bar")]
    pub pinned_to_bar: bool,
}

const fn default_pinned_to_bar() -> bool {
    true
}

/// A session history entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    pub title: String,
    pub url: String,
}

/// Download lifecycle status.
#[allow(dead_code)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DownloadState {
    InProgress,
    Completed,
    Canceled,
}

/// A session download entry tracked from `cef::DownloadHandler`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadEntry {
    pub id: u32,
    pub filename: String,
    pub url: String,
    pub path: PathBuf,
    pub received_bytes: i64,
    pub total_bytes: i64,
    pub speed_bps: i64,
    pub is_paused: bool,
    pub state: DownloadState,
}

impl DownloadEntry {
    #[allow(dead_code)]
    #[must_use]
    pub fn percent(&self) -> f32 {
        if self.total_bytes <= 0 {
            0.0
        } else {
            ((self.received_bytes as f32 / self.total_bytes as f32) * 100.0).clamp(0.0, 100.0)
        }
    }
}

/// Resolves `$XDG_DOWNLOAD_DIR` or `$HOME/Downloads`.
#[allow(dead_code)]
#[must_use]
pub fn downloads_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DOWNLOAD_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg);
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home).join("Downloads");
    }
    std::env::temp_dir()
}

/// Generates a non-colliding file path inside `dir` (e.g. `file (1).zip`).
#[allow(dead_code)]
#[must_use]
pub fn unique_download_path(dir: &std::path::Path, suggested_name: &str) -> PathBuf {
    let clean_name = std::path::Path::new(suggested_name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("download.bin");
    let candidate = dir.join(clean_name);
    if !candidate.exists() {
        return candidate;
    }

    let p = std::path::Path::new(clean_name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("download");
    let ext = p.extension().and_then(|e| e.to_str());
    for i in 1..10_000 {
        let name = match ext {
            Some(e) => format!("{stem} ({i}).{e}"),
            None => format!("{stem} ({i})"),
        };
        let next = dir.join(name);
        if !next.exists() {
            return next;
        }
    }
    dir.join(format!("{stem}-overflow"))
}

/// Returns `$XDG_DATA_HOME/browser-profile` (or `~/.local/share/browser-profile`).
#[must_use]
pub fn profile_data_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("browser-profile");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home).join(".local/share/browser-profile");
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        return PathBuf::from(local).join("browser-profile");
    }
    std::env::temp_dir().join("browser-profile")
}

/// Loads `UiConfig` from `$XDG_DATA_HOME/browser-profile/settings.json`.
#[must_use]
pub fn load_settings() -> crate::config::UiConfig {
    crate::config::load_settings_from(&profile_data_dir().join("settings.json"))
}

/// Saves `UiConfig` to `$XDG_DATA_HOME/browser-profile/settings.json`.
pub fn save_settings(config: &crate::config::UiConfig) {
    crate::config::save_settings_to(&profile_data_dir().join("settings.json"), config);
}

#[must_use]
pub fn load_bookmarks() -> Vec<Bookmark> {
    let path = profile_data_dir().join("bookmarks.json");
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_bookmarks(bookmarks: &[Bookmark]) {
    let dir = profile_data_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(json) = serde_json::to_string_pretty(bookmarks) {
        let _ = std::fs::write(dir.join("bookmarks.json"), json);
    }
}

#[must_use]
pub fn load_high_score() -> u32 {
    let path = profile_data_dir().join("invaders_highscore.txt");
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

/// A saved tab in `session.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionTab {
    pub title: String,
    pub url: String,
    pub protected: bool,
}

/// A saved workspace in `session.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionWorkspace {
    pub name: String,
    pub tabs: Vec<SessionTab>,
    pub active_tab_index: Option<usize>,
}

/// A saved Essential slot in `session.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionEssential {
    pub index: usize,
    pub title: String,
    pub url: String,
}

/// Persistent browser session snapshot (`session.json`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionSnapshot {
    pub workspaces: Vec<SessionWorkspace>,
    pub active_workspace_index: usize,
    pub essentials: Vec<SessionEssential>,
    pub restore_on_startup: bool,
}

#[must_use]
pub fn load_session() -> Option<SessionSnapshot> {
    let path = profile_data_dir().join("session.json");
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn save_session(snapshot: &SessionSnapshot) {
    let dir = profile_data_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(json) = serde_json::to_string_pretty(snapshot) {
        let _ = std::fs::write(dir.join("session.json"), json);
    }
}

pub fn save_high_score(score: u32) {
    let dir = profile_data_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let _ = std::fs::write(dir.join("invaders_highscore.txt"), score.to_string());
}
