//! Reactive `egui` 0.38.1 UI components and understated finite transition state.

pub mod command_palette;
pub mod icons;
pub mod internal_pages;
pub mod invaders;
pub mod settings_page;
pub mod sidebar;
pub mod topbar;
pub mod url_bar;
pub mod viewport;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use core::{TabId, WorkspaceId};
use egui::Pos2;

use crate::config::{
    AccentPreset, BookmarksBarMode, GradientTheme, OzonePlatform, SearchEngine, StartupBehavior,
    TabLayout, ThemeMode,
};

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

/// Essentials tile right-click / edit state.
#[derive(Clone, Debug)]
pub struct EssentialEditState {
    pub index: usize,
    pub title: String,
    pub url: String,
    pub screen_pos: Pos2,
}

/// Bookmark row / bar right-click context menu state.
#[derive(Clone, Debug)]
pub struct BookmarkContextMenu {
    pub url: String,
    pub screen_pos: Pos2,
}

/// Modal/popover state for editing an existing bookmark.
#[derive(Clone, Debug)]
pub struct BookmarkEditState {
    pub original_url: String,
    pub title: String,
    pub url: String,
    pub pinned_to_bar: bool,
    pub screen_pos: Option<Pos2>,
}

/// Zen-style colored collapsible tab group.
#[derive(Clone, Debug)]
pub struct TabGroup {
    pub id: u64,
    pub name: String,
    pub color: [u8; 3],
    pub collapsed: bool,
    pub tab_ids: Vec<TabId>,
}

/// Finite UI animation & sidebar interaction state (settles to `ControlFlow::Wait` at rest).
#[derive(Default, Debug)]
pub struct SidebarAnimState {
    pub closing_tabs: Vec<ClosingTabAnim>,
    pub menu_opened_at: Option<Instant>,
    pub menu_anchor: Option<egui::Rect>,
    pub dragging_tab: Option<TabId>,
    pub tab_context_menu: Option<TabContextMenu>,
    pub bookmark_context_menu: Option<BookmarkContextMenu>,
    pub bookmark_edit: Option<BookmarkEditState>,
    pub site_info_open: bool,
    pub site_info_anchor: Option<egui::Rect>,
    pub essential_edit: Option<EssentialEditState>,
    pub tab_groups: Vec<TabGroup>,
    pub next_group_id: u64,
    pub extensions_popover_open: bool,
    pub extensions_popover_anchor: Option<egui::Rect>,
    pub extensions_menu_for: Option<String>,
    pub downloads_popover_open: bool,
    pub downloads_popover_anchor: Option<egui::Rect>,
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
    pub src_url: String,
    pub selection_text: String,
    pub is_editable: bool,
    pub page_url: String,
}

/// Pending site permission prompt rendered below the URL bar lock/info icon.
#[derive(Clone, Debug)]
pub struct PermissionPromptPopup {
    pub id: u64,
    pub origin: String,
    pub perm_key: String,
    pub label: String,
}

/// Pending JavaScript alert/confirm/prompt/beforeunload modal.
#[derive(Clone, Debug)]
pub struct JsDialogPopup {
    pub id: u64,
    pub origin: String,
    pub kind: String,
    pub message: String,
    pub input_text: String,
}

/// Actions emitted by the sidebar and viewport to mutate `BrowserState` / `UiConfig` / `AdblockEngine`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiAction {
    Back,
    Forward,
    Reload,
    ToggleSidebar,
    SetSidebarWidth(u16),
    NavigateUrl(String),
    ActivateEssential(usize),
    SwitchWorkspace(WorkspaceId),
    CreateWorkspace(String),
    CloseWorkspace(WorkspaceId),
    ToggleWorkspaceDiscardExempt(WorkspaceId),
    ExportSession,
    ImportSession,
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
    MinimizeWindow,
    ToggleMaximizeWindow,
    DragWindow,
    Quit,
    ToggleSiteBlocking,
    ToggleAdblockDefault,
    ToggleCosmeticFiltering,
    UpdateFilterListsNow,
    ToggleBookmarksBar,
    SetBookmarksBarMode(BookmarksBarMode),
    ToggleHomeButton,
    ToggleAutocompleteEnabled,
    ToggleAutocompleteHistory,
    ToggleAutocompleteBookmarks,
    ToggleAutocompleteOpenTabs,
    ToggleAlwaysShowFullUrls,
    ToggleWideAddressBar,
    SetPreferredLanguage(String),
    SetOzonePlatform(OzonePlatform),
    ToggleBackgroundThrottling,
    LoadUnpackedExtension(String),
    InstallWebstoreExtension(String),
    PickExtensionFolder,
    RemoveUnpackedExtension(String),
    TogglePinExtension(String),
    ToggleEnableExtension(String),
    SetMemorySaverMode(crate::config::MemorySaverMode),
    TogglePreloadPages,
    SetCpuPerfTierOverride(crate::config::CpuPerfTierOverride),
    ToggleTabLayout,
    SetTabLayout(TabLayout),
    SetWindowControlsPosition(crate::config::WindowControlsPosition),
    SetWindowControlsStyle(crate::config::WindowControlsStyle),
    ToggleBookmarkCurrent,
    ToggleBookmarkPinned(String),
    SetTheme(ThemeMode),
    SetAccent(AccentPreset),
    SetGradientTheme(GradientTheme),
    ToggleAdaptiveGradient,
    UpdateCustomGradient(crate::config::CustomGradient),
    LoadFirefoxTheme(String),
    ClearFirefoxTheme,
    SetDefaultZoom(i32),
    ToggleCompactMode,
    ToggleWindowBlur,
    SetStartupBehavior(StartupBehavior),
    SetStartupUrl(String),
    SetSearchEngine(SearchEngine),
    SetCustomSearchUrl(String),
    ToggleSearchSuggestions,
    #[allow(dead_code)]
    SetLruLimit(usize),
    ToggleMemorySaver,
    #[allow(dead_code)]
    SetAutoDiscardMinutes(u32),
    ToggleDoNotTrack,
    ToggleHttpsFirst,
    SetDownloadDir(String),
    ToggleHardwareAccel,
    ToggleExperimentalWebgpu,
    ResetAllSettings,
    EditEssential { index: usize, title: String, url: String },
    RemoveEssential(usize),
    ClearSiteCookiesAndReload(String),
    ClearBrowsingDataSelective {
        history: bool,
        bookmarks: bool,
        downloads: bool,
        favicons: bool,
        cef_cache: bool,
    },
    #[allow(dead_code)]
    DiscardIdleNow,
    DiscardTab(TabId),
    ToggleTabProtect(TabId),
    AddBookmark { title: String, url: String },
    UpdateBookmark {
        original_url: String,
        title: String,
        url: String,
        pinned_to_bar: bool,
    },
    RemoveBookmark(String),
    OpenNewTabWithUrl(String),
    RemoveDownload(u32),
    DownloadPause(u32),
    DownloadResume(u32),
    DownloadCancel(u32),
    ToggleAskWhereToSave,
    RespondPermissionPrompt {
        id: u64,
        allow: bool,
        remember: bool,
    },
    RevokeSitePermission {
        origin: String,
        key: String,
    },
    ClearAllSitePermissions,
    CheckAppUpdate,
    CheckCefUpdate,
    CheckAllUpdates,
    CompleteOnboarding,
    SetNewTabBgPath(String),
    SetNewTabBgDim(u8),
    PickNewTabBgImage,
    RespondJsDialog {
        id: u64,
        accept: bool,
        input: String,
    },
    ConfirmExternalProtocol {
        url: String,
        allow: bool,
    },
    ContextSaveImage(String),
    ContextInspect,
    OpenDownloadFile(PathBuf),
    OpenDownloadFolder(PathBuf),
    CreateProfile {
        name: String,
        color_hex: String,
    },
    RenameProfile {
        id: String,
        name: String,
    },
    DeleteProfile(String),
    SwitchProfile(String),
    ClearHistory,
    RemoveHistoryEntries(Vec<usize>),
    ClearDownloads,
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
