//! Reactive `egui` 0.38.1 UI components and understated finite transition state.

pub mod icons;
pub mod internal_pages;
pub mod invaders;
pub mod sidebar;
pub mod viewport;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use core::{TabId, WorkspaceId};
use egui::Pos2;

use crate::config::{AccentPreset, SearchEngine, ThemeMode};

/// Finite ~140ms tab-close vertical shrink + fade entry.
#[derive(Clone, Debug)]
pub struct ClosingTabAnim {
    pub title: String,
    pub started_at: Instant,
}

/// Tab row right-click context menu state.
#[derive(Clone, Debug)]
pub struct TabContextMenu {
    pub tab_id: TabId,
    pub screen_pos: Pos2,
}

/// Finite UI animation & sidebar interaction state (settles to `ControlFlow::Wait` at rest).
#[derive(Default, Debug)]
pub struct SidebarAnimState {
    pub closing_tabs: Vec<ClosingTabAnim>,
    pub menu_opened_at: Option<Instant>,
    pub dragging_tab: Option<TabId>,
    pub tab_context_menu: Option<TabContextMenu>,
}

impl SidebarAnimState {
    /// Prunes completed finite animations and returns `true` if any are still active.
    pub fn prune_and_is_active(&mut self, now: Instant) -> bool {
        self.closing_tabs
            .retain(|c| now.duration_since(c.started_at) < Duration::from_millis(140));
        if self
            .menu_opened_at
            .is_some_and(|t| now.duration_since(t) >= Duration::from_millis(100))
        {
            self.menu_opened_at = None;
        }
        !self.closing_tabs.is_empty() || self.menu_opened_at.is_some()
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
    ReopenClosedTab,
    ActivateTab(TabId),
    CloseTab(TabId),
    ReorderTab { tab_id: TabId, target_index: usize },
    PinEssential(TabId),
    UnpinEssential(TabId),
    DuplicateTab(TabId),
    ToggleMuteTab(TabId),
    OpenInternal { url: &'static str, title: &'static str },
    OpenFind,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ToggleFullscreen,
    Quit,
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
    RemoveDownload(u32),
    OpenDownloadFolder(PathBuf),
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
