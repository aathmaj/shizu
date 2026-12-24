//! Lightweight UI preferences kept strictly in `crates/app`.

/// Flat color theme mode.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    /// Crisp `#000000` pure-black dark mode (default).
    PureBlack,
    /// Neutral dark mode (`#161618`).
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

    /// Short display label for the bottom utility strip.
    #[allow(dead_code)]
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::PureBlack => "OLED",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

/// Persisted/session UI state that does not belong in `crates/core`.
#[derive(Clone, Debug)]
pub struct UiConfig {
    pub theme: ThemeMode,
    pub sidebar_collapsed: bool,
    pub adblock_enabled: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::PureBlack,
            sidebar_collapsed: false,
            adblock_enabled: true,
        }
    }
}
