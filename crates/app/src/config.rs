//! Lightweight UI and browser preferences kept strictly in `crates/app`.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Flat/translucent color theme mode.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    /// Crisp `#000000` pure-black translucent dark mode (default).
    #[default]
    PureBlack,
    /// Neutral translucent dark mode (`#0E0E10`).
    Dark,
    /// Flat light mode (`#F5F5F7`).
    Light,
}

impl ThemeMode {
    /// Cycles through `PureBlack -> Dark -> Light -> PureBlack`.
    #[allow(dead_code)]
    pub fn cycle(&mut self) {
        *self = match self {
            Self::PureBlack => Self::Dark,
            Self::Dark => Self::Light,
            Self::Light => Self::PureBlack,
        };
    }

    /// Short display label.
    #[allow(dead_code)]
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::PureBlack => "Pure Black",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

/// Highlight accent preset for active indicators and tactical ticks.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccentPreset {
    /// Default cool blue (`#5E9BFF`).
    #[default]
    Default,
    /// Evangelion UI Amber (`#FF9A1F`).
    EvaAmber,
}

/// Tab bar layout mode.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabLayout {
    /// Zen-inspired slim vertical left sidebar (default).
    #[default]
    VerticalSidebar,
    /// Classic Brave Origin horizontal top tab strip + navigation toolbar.
    HorizontalTopBar,
}

impl TabLayout {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::VerticalSidebar => "Vertical sidebar",
            Self::HorizontalTopBar => "Horizontal top bar",
        }
    }
}

/// Startup behavior when launching the browser.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupBehavior {
    NewTab,
    #[default]
    RestoreSession,
    SpecificUrl,
}

impl StartupBehavior {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NewTab => "Open New Tab page",
            Self::RestoreSession => "Restore previous session",
            Self::SpecificUrl => "Open a specific page",
        }
    }
}

/// Default search engine for non-URL queries in the URL pill.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchEngine {
    #[default]
    DuckDuckGo,
    BraveSearch,
    Startpage,
    Google,
    Custom,
}

impl SearchEngine {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo",
            Self::BraveSearch => "Brave Search",
            Self::Startpage => "Startpage",
            Self::Google => "Google",
            Self::Custom => "Custom",
        }
    }

    #[must_use]
    pub fn search_url_with_template(self, encoded_query: &str, custom_template: &str) -> String {
        match self {
            Self::DuckDuckGo => format!("https://duckduckgo.com/?q={encoded_query}"),
            Self::BraveSearch => format!("https://search.brave.com/search?q={encoded_query}"),
            Self::Startpage => format!("https://www.startpage.com/sp/search?query={encoded_query}"),
            Self::Google => format!("https://www.google.com/search?q={encoded_query}"),
            Self::Custom => {
                if custom_template.contains("{q}") {
                    custom_template.replace("{q}", encoded_query)
                } else if !custom_template.trim().is_empty() {
                    format!("{}{}", custom_template.trim(), encoded_query)
                } else {
                    format!("https://duckduckgo.com/?q={encoded_query}")
                }
            }
        }
    }

    #[must_use]
    pub fn search_url(self, encoded_query: &str) -> String {
        self.search_url_with_template(encoded_query, "")
    }
}

/// Persisted UI & browser settings (`settings.json`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub theme: ThemeMode,
    pub accent: AccentPreset,
    pub tab_layout: TabLayout,
    pub startup_behavior: StartupBehavior,
    pub startup_url: String,
    pub show_bookmarks_bar: bool,
    pub default_zoom_percent: i32,
    pub compact_mode: bool,
    pub search_engine: SearchEngine,
    pub custom_search_url: String,
    pub search_suggestions: bool,
    pub lru_max_live_tabs: usize,
    pub memory_saver_enabled: bool,
    pub auto_discard_minutes: u32,
    pub restore_session: bool,
    pub sidebar_collapsed: bool,
    pub adblock_enabled: bool,
    pub cosmetic_filtering: bool,
    pub do_not_track: bool,
    pub https_first: bool,
    pub custom_download_dir: String,
    pub hardware_accel: bool,
    pub experimental_webgpu: bool,
    pub site_zoom: HashMap<String, i32>,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::PureBlack,
            accent: AccentPreset::Default,
            tab_layout: TabLayout::VerticalSidebar,
            startup_behavior: StartupBehavior::RestoreSession,
            startup_url: String::new(),
            show_bookmarks_bar: false,
            default_zoom_percent: 100,
            compact_mode: false,
            search_engine: SearchEngine::DuckDuckGo,
            custom_search_url: String::from("https://duckduckgo.com/?q={q}"),
            search_suggestions: true,
            lru_max_live_tabs: 6,
            memory_saver_enabled: true,
            auto_discard_minutes: 30,
            restore_session: true,
            sidebar_collapsed: false,
            adblock_enabled: true,
            cosmetic_filtering: true,
            do_not_track: false,
            https_first: false,
            custom_download_dir: String::new(),
            hardware_accel: true,
            experimental_webgpu: true,
            site_zoom: HashMap::new(),
        }
    }
}

impl UiConfig {
    /// Returns the effective zoom percentage for `host`, falling back to `default_zoom_percent`.
    #[must_use]
    pub fn zoom_for_host(&self, host: &str) -> i32 {
        if !host.is_empty() {
            if let Some(&z) = self.site_zoom.get(host) {
                return z.clamp(25, 300);
            }
        }
        self.default_zoom_percent.clamp(25, 300)
    }

    /// Sets per-host zoom percentage (removes override if equal to `default_zoom_percent`).
    pub fn set_zoom_for_host(&mut self, host: &str, percent: i32) {
        let clamped = percent.clamp(25, 300);
        if host.is_empty() {
            return;
        }
        if clamped == self.default_zoom_percent {
            self.site_zoom.remove(host);
        } else {
            self.site_zoom.insert(host.to_owned(), clamped);
        }
    }

    /// Converts a zoom percentage (e.g. `100`, `125`) to CEF's logarithmic `zoom_level` (`1.2^level = pct/100`).
    #[allow(dead_code)]
    #[must_use]
    pub fn percent_to_cef_zoom(percent: i32) -> f64 {
        let ratio = (percent.clamp(25, 300) as f64) / 100.0;
        ratio.log(1.2)
    }
}

/// Loads `UiConfig` from `path`, falling back cleanly to defaults if missing or invalid JSON.
#[must_use]
pub fn load_settings_from(path: &Path) -> UiConfig {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return UiConfig::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

/// Persists `UiConfig` as pretty JSON to `path`.
pub fn save_settings_to(path: &Path, config: &UiConfig) {
    if let Some(parent) = path.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            return;
        }
    }
    if let Ok(json) = serde_json::to_string_pretty(config) {
        let _ = std::fs::write(path, json);
    }
}
