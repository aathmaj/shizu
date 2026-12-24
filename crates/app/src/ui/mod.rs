//! Reactive `egui` 0.38.1 UI components.

pub mod icons;
pub mod sidebar;
pub mod viewport;

use core::{TabId, WorkspaceId};

use crate::config::ThemeMode;

/// Which bottom-strip utility popover is currently open, if any.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum UtilityPopover {
    Downloads,
    History,
    Settings,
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
    DiscardIdleNow,
}
