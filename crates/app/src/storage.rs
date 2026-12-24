//! Persistent user profile data (bookmarks, high score, session history/downloads).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// A saved bookmark entry persisted to `bookmarks.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
}

/// A session history entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    pub title: String,
    pub url: String,
}

/// A session download entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadEntry {
    pub filename: String,
    pub url: String,
    pub status: String,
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

pub fn save_high_score(score: u32) {
    let dir = profile_data_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let _ = std::fs::write(dir.join("invaders_highscore.txt"), score.to_string());
}
