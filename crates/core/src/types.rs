//! Core identifiers, tab lifecycle state, protection flags, and Essentials slots.

/// Unique identifier for a browser tab.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(pub u64);

/// Unique identifier for a browser workspace.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkspaceId(pub u64);

/// Lifecycle state of a tab's backing renderer.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TabLifecycle {
    /// Tab has a live renderer/view (or is actively loading).
    Live,
    /// Tab renderer has been evicted to save memory; metadata remains in sidebar.
    Discarded,
}

/// Flags that protect a tab from being evicted by the LRU discard scheduler.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct TabProtectionFlags {
    /// Tab is currently the active/focused tab.
    pub is_active: bool,
    /// Tab is currently playing audio.
    pub playing_audio: bool,
    /// Tab audio is explicitly muted by the user.
    pub is_muted: bool,
    /// Tab is currently loading navigation/resources.
    pub is_loading: bool,
    /// Tab has an active WebRTC session (call, screen share, data channel).
    pub has_webrtc: bool,
    /// Tab has active downloads in progress.
    pub has_active_downloads: bool,
    /// Tab has unsaved/dirty form input.
    pub has_dirty_forms: bool,
    /// Tab is explicitly protected from LRU discard by the user.
    pub is_user_protected: bool,
}

impl TabProtectionFlags {
    /// Returns `true` if any active protection flag prevents LRU eviction.
    ///
    /// Unmuted audio protects the tab; muted audio does not unless `protect_muted_audio` is set.
    #[must_use]
    pub fn is_protected(&self, protect_muted_audio: bool) -> bool {
        let audio_protected = self.playing_audio && (!self.is_muted || protect_muted_audio);
        self.is_active
            || audio_protected
            || self.is_loading
            || self.has_webrtc
            || self.has_active_downloads
            || self.has_dirty_forms
            || self.is_user_protected
    }
}

/// Metadata and runtime state for a single vertical tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabState {
    pub id: TabId,
    pub workspace_id: WorkspaceId,
    pub title: String,
    pub url: String,
    pub lifecycle: TabLifecycle,
    pub protection: TabProtectionFlags,
    /// Number of blocked requests on the current navigation.
    pub blocked_count: u32,
    /// Monotonic access sequence number; higher means more recently used.
    pub last_accessed_seq: u64,
}

impl TabState {
    /// Creates a new live tab with default protection flags.
    #[must_use]
    pub fn new(
        id: TabId,
        workspace_id: WorkspaceId,
        title: impl Into<String>,
        url: impl Into<String>,
        last_accessed_seq: u64,
    ) -> Self {
        Self {
            id,
            workspace_id,
            title: title.into(),
            url: url.into(),
            lifecycle: TabLifecycle::Live,
            protection: TabProtectionFlags::default(),
            blocked_count: 0,
            last_accessed_seq,
        }
    }

    /// Returns `true` if this tab is currently discarded.
    #[must_use]
    pub fn is_discarded(&self) -> bool {
        self.lifecycle == TabLifecycle::Discarded
    }
}

/// A pinned Essential slot in the 3-across sidebar grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EssentialSlot {
    /// Zero-based grid slot index (0..max_slots).
    pub index: usize,
    pub title: String,
    pub url: String,
    /// Live or discarded tab currently bound to this Essential slot, if opened.
    pub tab_id: Option<TabId>,
}

impl EssentialSlot {
    /// Creates a new Essential slot with an optional bound tab.
    #[must_use]
    pub fn new(
        index: usize,
        title: impl Into<String>,
        url: impl Into<String>,
        tab_id: Option<TabId>,
    ) -> Self {
        Self {
            index,
            title: title.into(),
            url: url.into(),
            tab_id,
        }
    }
}
