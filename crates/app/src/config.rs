//! Lightweight UI preferences kept strictly in `crates/app`.

/// Flat/translucent color theme mode.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    /// Crisp `#000000` pure-black translucent dark mode (default).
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

/// Highlight accent preset for active indicators and EVA-UI tactical ticks.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AccentPreset {
    /// Default cool blue (`#5E9BFF`).
    Default,
    /// Evangelion UI Amber (`#FF9A1F`).
    EvaAmber,
}

/// Default search engine for non-URL queries in the URL pill.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SearchEngine {
    DuckDuckGo,
    BraveSearch,
}

impl SearchEngine {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo",
            Self::BraveSearch => "Brave Search",
        }
    }

    #[must_use]
    pub fn search_url(self, encoded_query: &str) -> String {
        match self {
            Self::DuckDuckGo => format!("https://duckduckgo.com/?q={encoded_query}"),
            Self::BraveSearch => format!("https://search.brave.com/search?q={encoded_query}"),
        }
    }
}

/// Persisted/session UI state that does not belong in `crates/core`.
#[derive(Clone, Debug)]
pub struct UiConfig {
    pub theme: ThemeMode,
    pub accent: AccentPreset,
    pub search_engine: SearchEngine,
    pub lru_max_live_tabs: usize,
    pub restore_session: bool,
    pub sidebar_collapsed: bool,
    pub adblock_enabled: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::PureBlack,
            accent: AccentPreset::Default,
            search_engine: SearchEngine::DuckDuckGo,
            lru_max_live_tabs: 6,
            restore_session: true,
            sidebar_collapsed: false,
            adblock_enabled: true,
        }
    }
}
