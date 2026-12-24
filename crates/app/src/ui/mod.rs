//! Reactive `egui` 0.38.1 UI components.

pub mod icons;
pub mod sidebar;
pub mod viewport;

use core::{TabId, WorkspaceId};

/// Actions emitted by the sidebar and viewport to mutate `BrowserState` / `UiConfig`.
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
    ToggleShield,
    CycleTheme,
    DiscardIdleNow,
}
