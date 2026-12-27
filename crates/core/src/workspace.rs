//! Workspace model grouping vertical tabs and tracking per-workspace active tab.

use crate::types::{TabId, WorkspaceId};

/// A named workspace containing an ordered list of tabs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub name: String,
    pub tab_ids: Vec<TabId>,
    pub active_tab: Option<TabId>,
    /// When `true`, tabs in this workspace are skipped by the LRU discard scheduler.
    pub exempt_from_discard: bool,
}

impl Workspace {
    /// Creates an empty workspace with the given ID and display name.
    #[must_use]
    pub fn new(id: WorkspaceId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            tab_ids: Vec::new(),
            active_tab: None,
            exempt_from_discard: false,
        }
    }

    /// Appends a tab to this workspace if not already present.
    pub fn add_tab(&mut self, tab_id: TabId) {
        if !self.tab_ids.contains(&tab_id) {
            self.tab_ids.push(tab_id);
        }
    }

    /// Removes a tab from this workspace and updates `active_tab` if needed.
    pub fn remove_tab(&mut self, tab_id: TabId) -> bool {
        let Some(pos) = self.tab_ids.iter().position(|&id| id == tab_id) else {
            return false;
        };
        self.tab_ids.remove(pos);

        if self.active_tab == Some(tab_id) {
            self.active_tab = if self.tab_ids.is_empty() {
                None
            } else {
                let next_idx = pos.min(self.tab_ids.len() - 1);
                Some(self.tab_ids[next_idx])
            };
        }
        true
    }

    /// Moves `tab_id` to `target_index` within this workspace's tab list.
    pub fn move_tab(&mut self, tab_id: TabId, target_index: usize) -> bool {
        let Some(from_idx) = self.tab_ids.iter().position(|&id| id == tab_id) else {
            return false;
        };
        let clamped = target_index.min(self.tab_ids.len().saturating_sub(1));
        if from_idx == clamped {
            return false;
        }
        let id = self.tab_ids.remove(from_idx);
        self.tab_ids.insert(clamped, id);
        true
    }
}
