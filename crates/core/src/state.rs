//! Top-level browser state managing workspaces, tabs, Essentials, and discarding.

use std::collections::HashMap;

use crate::scheduler::{DiscardPolicy, LruDiscardScheduler};
use crate::types::{EssentialSlot, TabId, TabLifecycle, TabState, WorkspaceId};
use crate::workspace::Workspace;

/// Default maximum number of Essentials slots (3 columns × 3 rows).
pub const DEFAULT_MAX_ESSENTIALS: usize = 9;

/// Pure-Rust browser state container.
#[derive(Clone, Debug)]
pub struct BrowserState {
    workspaces: HashMap<WorkspaceId, Workspace>,
    workspace_order: Vec<WorkspaceId>,
    active_workspace: WorkspaceId,
    tabs: HashMap<TabId, TabState>,
    essentials: Vec<EssentialSlot>,
    max_essentials: usize,
    access_seq: u64,
    next_tab_id: u64,
    next_workspace_id: u64,
}

impl BrowserState {
    /// Initializes browser state with a single default workspace.
    #[must_use]
    pub fn new(default_workspace_name: impl Into<String>) -> Self {
        let default_id = WorkspaceId(1);
        let default_ws = Workspace::new(default_id, default_workspace_name);

        let mut workspaces = HashMap::new();
        workspaces.insert(default_id, default_ws);

        Self {
            workspaces,
            workspace_order: vec![default_id],
            active_workspace: default_id,
            tabs: HashMap::new(),
            essentials: Vec::new(),
            max_essentials: DEFAULT_MAX_ESSENTIALS,
            access_seq: 0,
            next_tab_id: 1,
            next_workspace_id: 2,
        }
    }

    fn bump_seq(&mut self) -> u64 {
        self.access_seq += 1;
        self.access_seq
    }

    /// Returns the currently active workspace ID.
    #[must_use]
    pub fn active_workspace_id(&self) -> WorkspaceId {
        self.active_workspace
    }

    /// Returns the currently active workspace.
    #[must_use]
    pub fn active_workspace(&self) -> &Workspace {
        &self.workspaces[&self.active_workspace]
    }

    /// Returns the currently active tab ID in the active workspace, if any.
    #[must_use]
    pub fn active_tab_id(&self) -> Option<TabId> {
        self.active_workspace().active_tab
    }

    /// Returns a workspace by ID.
    #[must_use]
    pub fn workspace(&self, id: WorkspaceId) -> Option<&Workspace> {
        self.workspaces.get(&id)
    }

    /// Returns workspaces in display order.
    pub fn workspaces(&self) -> impl Iterator<Item = &Workspace> {
        self.workspace_order
            .iter()
            .filter_map(|id| self.workspaces.get(id))
    }

    /// Returns a tab by ID.
    #[must_use]
    pub fn tab(&self, id: TabId) -> Option<&TabState> {
        self.tabs.get(&id)
    }

    /// Returns a mutable reference to a tab by ID.
    pub fn tab_mut(&mut self, id: TabId) -> Option<&mut TabState> {
        self.tabs.get_mut(&id)
    }

    /// Iterates over all tabs across all workspaces.
    pub fn tabs(&self) -> impl Iterator<Item = &TabState> {
        self.tabs.values()
    }

    /// Returns the configured Essentials slots.
    #[must_use]
    pub fn essentials(&self) -> &[EssentialSlot] {
        &self.essentials
    }

    /// Creates a new workspace and returns its ID.
    pub fn create_workspace(&mut self, name: impl Into<String>) -> WorkspaceId {
        let id = WorkspaceId(self.next_workspace_id);
        self.next_workspace_id += 1;
        self.workspaces.insert(id, Workspace::new(id, name));
        self.workspace_order.push(id);
        id
    }

    /// Switches to `workspace_id`, updating `is_active` flags and LRU access sequence.
    pub fn switch_workspace(&mut self, workspace_id: WorkspaceId) -> bool {
        if !self.workspaces.contains_key(&workspace_id) {
            return false;
        }
        if self.active_workspace == workspace_id {
            return true;
        }

        if let Some(prev_tab) = self.active_tab_id() {
            if let Some(tab) = self.tabs.get_mut(&prev_tab) {
                tab.protection.is_active = false;
            }
        }

        self.active_workspace = workspace_id;
        if let Some(next_tab) = self.workspaces[&workspace_id].active_tab {
            let seq = self.bump_seq();
            if let Some(tab) = self.tabs.get_mut(&next_tab) {
                tab.protection.is_active = true;
                tab.lifecycle = TabLifecycle::Live;
                tab.last_accessed_seq = seq;
            }
        }
        true
    }

    /// Opens a new tab in `workspace_id`. Returns `None` if the workspace does not exist.
    pub fn open_tab(
        &mut self,
        workspace_id: WorkspaceId,
        title: impl Into<String>,
        url: impl Into<String>,
        activate: bool,
    ) -> Option<TabId> {
        if !self.workspaces.contains_key(&workspace_id) {
            return None;
        }

        let tab_id = TabId(self.next_tab_id);
        self.next_tab_id += 1;
        let seq = self.bump_seq();

        let mut tab = TabState::new(tab_id, workspace_id, title, url, seq);
        if activate {
            if workspace_id == self.active_workspace {
                if let Some(prev_tab) = self.active_tab_id() {
                    if let Some(prev) = self.tabs.get_mut(&prev_tab) {
                        prev.protection.is_active = false;
                    }
                }
                tab.protection.is_active = true;
            }
            if let Some(ws) = self.workspaces.get_mut(&workspace_id) {
                ws.active_tab = Some(tab_id);
            }
        }

        if let Some(ws) = self.workspaces.get_mut(&workspace_id) {
            ws.add_tab(tab_id);
        }
        self.tabs.insert(tab_id, tab);
        Some(tab_id)
    }

    /// Activates `tab_id` (switching workspace if needed and restoring if discarded).
    pub fn activate_tab(&mut self, tab_id: TabId) -> bool {
        let Some(target_ws) = self.tabs.get(&tab_id).map(|t| t.workspace_id) else {
            return false;
        };

        if let Some(prev_tab) = self.active_tab_id() {
            if let Some(prev) = self.tabs.get_mut(&prev_tab) {
                prev.protection.is_active = false;
            }
        }

        self.active_workspace = target_ws;
        if let Some(ws) = self.workspaces.get_mut(&target_ws) {
            ws.active_tab = Some(tab_id);
        }

        let seq = self.bump_seq();
        if let Some(tab) = self.tabs.get_mut(&tab_id) {
            tab.protection.is_active = true;
            tab.lifecycle = TabLifecycle::Live;
            tab.last_accessed_seq = seq;
        }
        true
    }

    /// Closes and removes `tab_id` from its workspace and any Essential binding.
    pub fn close_tab(&mut self, tab_id: TabId) -> Option<TabState> {
        let removed = self.tabs.remove(&tab_id)?;
        let ws_id = removed.workspace_id;

        if let Some(ws) = self.workspaces.get_mut(&ws_id) {
            ws.remove_tab(tab_id);
            if ws_id == self.active_workspace {
                if let Some(new_active) = ws.active_tab {
                    let seq = self.bump_seq();
                    if let Some(tab) = self.tabs.get_mut(&new_active) {
                        tab.protection.is_active = true;
                        tab.lifecycle = TabLifecycle::Live;
                        tab.last_accessed_seq = seq;
                    }
                }
            }
        }

        for slot in &mut self.essentials {
            if slot.tab_id == Some(tab_id) {
                slot.tab_id = None;
            }
        }

        Some(removed)
    }

    /// Sets or updates an Essential slot at `index` (must be `< max_essentials`).
    pub fn set_essential(
        &mut self,
        index: usize,
        title: impl Into<String>,
        url: impl Into<String>,
        tab_id: Option<TabId>,
    ) -> bool {
        if index >= self.max_essentials {
            return false;
        }

        let title = title.into();
        let url = url.into();

        if let Some(existing) = self.essentials.iter_mut().find(|s| s.index == index) {
            existing.title = title;
            existing.url = url;
            existing.tab_id = tab_id;
        } else {
            self.essentials
                .push(EssentialSlot::new(index, title, url, tab_id));
            self.essentials.sort_by_key(|s| s.index);
        }
        true
    }

    /// Activates an Essential slot: focuses its bound tab, or opens a new tab in the
    /// active workspace if unbound.
    pub fn activate_essential(&mut self, index: usize) -> Option<TabId> {
        let slot_idx = self.essentials.iter().position(|s| s.index == index)?;
        let bound_tab = self.essentials[slot_idx].tab_id;

        if let Some(tab_id) = bound_tab {
            if self.activate_tab(tab_id) {
                return Some(tab_id);
            }
        }

        let title = self.essentials[slot_idx].title.clone();
        let url = self.essentials[slot_idx].url.clone();
        let active_ws = self.active_workspace;
        let new_tab = self.open_tab(active_ws, title, url, true)?;
        self.essentials[slot_idx].tab_id = Some(new_tab);
        Some(new_tab)
    }

    /// Runs a proactive LRU discard pass and marks selected candidates as `Discarded`.
    pub fn run_discard_pass(&mut self, policy: DiscardPolicy) -> Vec<TabId> {
        let candidates = LruDiscardScheduler::select_candidates(self, policy);
        for &tab_id in &candidates {
            if let Some(tab) = self.tabs.get_mut(&tab_id) {
                tab.lifecycle = TabLifecycle::Discarded;
            }
        }
        candidates
    }
}
