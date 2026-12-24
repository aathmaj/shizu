//! Reactive `egui` 0.38.1 UI components and finite EVA-UI transition state.

pub mod icons;
pub mod internal_pages;
pub mod invaders;
pub mod sidebar;
pub mod viewport;

use std::time::{Duration, Instant};

use core::{TabId, WorkspaceId};
use egui::Pos2;

use crate::config::{AccentPreset, SearchEngine, ThemeMode};

/// Which bottom-strip utility popover is currently open, if any.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum UtilityPopover {
    Downloads,
    History,
    Settings,
}

/// Finite 160ms tab-close "poof" animation entry.
#[derive(Clone, Debug)]
pub struct ClosingTabAnim {
    pub title: String,
    pub started_at: Instant,
    pub burst_origin: Pos2,
}

/// Finite UI animation state (always settles to `ControlFlow::Wait` at rest).
#[derive(Default, Debug)]
pub struct SidebarAnimState {
    pub closing_tabs: Vec<ClosingTabAnim>,
    pub shield_pulse_at: Option<Instant>,
    pub popover_opened_at: Option<Instant>,
    pub trim_pulse_at: Option<Instant>,
}

impl SidebarAnimState {
    /// Prunes completed finite animations and returns `true` if any are still active.
    pub fn prune_and_is_active(&mut self, now: Instant) -> bool {
        self.closing_tabs
            .retain(|c| now.duration_since(c.started_at) < Duration::from_millis(160));
        if self
            .shield_pulse_at
            .is_some_and(|t| now.duration_since(t) >= Duration::from_millis(160))
        {
            self.shield_pulse_at = None;
        }
        if self
            .popover_opened_at
            .is_some_and(|t| now.duration_since(t) >= Duration::from_millis(120))
        {
            self.popover_opened_at = None;
        }
        if self
            .trim_pulse_at
            .is_some_and(|t| now.duration_since(t) >= Duration::from_millis(160))
        {
            self.trim_pulse_at = None;
        }

        !self.closing_tabs.is_empty()
            || self.shield_pulse_at.is_some()
            || self.popover_opened_at.is_some()
            || self.trim_pulse_at.is_some()
    }
}

/// State for the `Ctrl+F` find-in-page bar.
#[derive(Clone, Debug, Default)]
pub struct FindBarState {
    pub open: bool,
    pub query: String,
    pub focus_requested: bool,
    pub active_match: i32,
    pub total_matches: i32,
}

/// Native right-click context menu popup state.
#[derive(Clone, Debug)]
pub struct ContextMenuPopup {
    pub screen_pos: Pos2,
    pub link_url: String,
    pub selection_text: String,
    pub is_editable: bool,
    pub page_url: String,
}

/// Actions emitted by the sidebar and viewport to mutate `BrowserState` / `UiConfig` / `AdblockEngine`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiAction {
    Back,
    Forward,
    Reload,
    ToggleSidebar,
    NavigateUrl(String),
    ActivateEssential(usize),
    SwitchWorkspace(WorkspaceId),
    NewTab,
    ActivateTab(TabId),
    CloseTab(TabId),
    ToggleSiteBlocking,
    ToggleAdblockDefault,
    SetTheme(ThemeMode),
    SetAccent(AccentPreset),
    SetSearchEngine(SearchEngine),
    SetLruLimit(usize),
    ToggleRestoreSession,
    DiscardIdleNow,
    DiscardTab(TabId),
    ToggleTabProtect(TabId),
    AddBookmark { title: String, url: String },
    RemoveBookmark(String),
    ClearHistory,
    ClearDownloads,
    ClearBrowsingData,
    FindQueryChanged,
    FindNext,
    FindPrev,
    FindClose,
    ContextOpenLink(String),
    ContextCopyText(String),
    ContextCut,
    ContextCopySelection,
    ContextPaste,
    ContextSelectAll,
    ContextBookmarkPage,
}
