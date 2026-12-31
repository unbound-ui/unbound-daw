use crate::views::studio_theme::ssot::DawThemeId;

pub const COLLAB_REVIEW_TIMELINE_MAX_PRIMITIVES: usize = 1150;
pub const MAX_VISIBLE_PEERS: usize = 8;
pub const MAX_VISIBLE_PINS: usize = 24;

pub const STATUS_OPEN: u8 = 0;
pub const STATUS_CHANGES_REQUESTED: u8 = 1;
pub const STATUS_APPROVED: u8 = 2;
pub const STATUS_RESOLVED: u8 = 3;
pub const STATUS_ARCHIVED: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadFilterTab {
    All,
    OpenOnly,
    ChangesRequested,
    Approved,
    Resolved,
}

impl ThreadFilterTab {
    #[must_use]
    pub const fn all() -> [Self; 5] {
        [
            Self::All,
            Self::OpenOnly,
            Self::ChangesRequested,
            Self::Approved,
            Self::Resolved,
        ]
    }

    #[must_use]
    pub const fn matches_status(self, status_code: u8) -> bool {
        match self {
            Self::All => true,
            Self::OpenOnly => status_code == STATUS_OPEN,
            Self::ChangesRequested => status_code == STATUS_CHANGES_REQUESTED,
            Self::Approved => status_code == STATUS_APPROVED,
            Self::Resolved => status_code == STATUS_RESOLVED,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerChipSnapshot {
    pub peer_id: String,
    pub display_name: String,
    pub role_label_zh: String,
    pub is_playing: bool,
    pub is_followed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineThreadPinSnapshot {
    pub thread_id: String,
    pub timecode_label: String,
    pub position_ratio: u16,
    pub title: String,
    pub reply_count: u16,
    pub status_code: u8,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollabTimelineUiSnapshot {
    pub active_filter: ThreadFilterTab,
    pub follow_enabled: bool,
    pub followed_peer_name: Option<String>,
    pub peers: Vec<PeerChipSnapshot>,
    pub pins: Vec<TimelineThreadPinSnapshot>,
    pub selected_thread_id: Option<String>,
    pub open_count: u32,
    pub changes_requested_count: u32,
    pub approved_count: u32,
}

impl Default for CollabTimelineUiSnapshot {
    fn default() -> Self {
        Self {
            active_filter: ThreadFilterTab::All,
            follow_enabled: false,
            followed_peer_name: None,
            peers: Vec::new(),
            pins: Vec::new(),
            selected_thread_id: None,
            open_count: 0,
            changes_requested_count: 0,
            approved_count: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollabTimelineUiCommand {
    SelectFilter(ThreadFilterTab),
    ToggleFollowMode(bool),
    FollowPeer(String),
    SelectThread(String),
    JumpToThreadTimecode(String),
    SetThreadStatus { thread_id: String, status_code: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollabTimelineRenderStats {
    pub total_primitives: usize,
    pub peer_strip_primitives: usize,
    pub timeline_primitives: usize,
    pub detail_card_primitives: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollabReviewTimelineView {
    pub state: CollabTimelineUiSnapshot,
}

impl CollabReviewTimelineView {
    #[must_use]
    pub const fn new(state: CollabTimelineUiSnapshot) -> Self {
        Self { state }
    }

    #[must_use]
    pub fn filtered_pins(&self) -> Vec<&TimelineThreadPinSnapshot> {
        self.state
            .pins
            .iter()
            .filter(|pin| self.state.active_filter.matches_status(pin.status_code))
            .take(MAX_VISIBLE_PINS)
            .collect()
    }

    #[must_use]
    pub fn selected_pin(&self) -> Option<&TimelineThreadPinSnapshot> {
        let target_id = self.state.selected_thread_id.as_deref()?;
        self.state
            .pins
            .iter()
            .find(|pin| pin.thread_id == target_id)
    }

    pub fn recompute_counts(&mut self) {
        let mut open = 0u32;
        let mut changes = 0u32;
        let mut approved = 0u32;
        for pin in &self.state.pins {
            match pin.status_code {
                STATUS_OPEN => open = open.saturating_add(1),
                STATUS_CHANGES_REQUESTED => changes = changes.saturating_add(1),
                STATUS_APPROVED => approved = approved.saturating_add(1),
                _ => {}
            }
        }
        self.state.open_count = open;
        self.state.changes_requested_count = changes;
        self.state.approved_count = approved;
    }

    pub fn apply_command(&mut self, cmd: &CollabTimelineUiCommand) {
        match cmd {
            CollabTimelineUiCommand::SelectFilter(tab) => {
                self.state.active_filter = *tab;
            }
            CollabTimelineUiCommand::ToggleFollowMode(enabled) => {
                self.state.follow_enabled = *enabled;
                if !*enabled {
                    for peer in &mut self.state.peers {
                        peer.is_followed = false;
                    }
                    self.state.followed_peer_name = None;
                }
            }
            CollabTimelineUiCommand::FollowPeer(peer_id) => {
                let mut found_name = None;
                for peer in &mut self.state.peers {
                    let matched = peer.peer_id == *peer_id;
                    peer.is_followed = matched;
                    if matched {
                        found_name = Some(peer.display_name.clone());
                    }
                }
                if found_name.is_some() {
                    self.state.follow_enabled = true;
                    self.state.followed_peer_name = found_name;
                }
            }
            CollabTimelineUiCommand::SelectThread(thread_id) => {
                let mut exists = false;
                for pin in &mut self.state.pins {
                    let matched = pin.thread_id == *thread_id;
                    pin.selected = matched;
                    if matched {
                        exists = true;
                    }
                }
                self.state.selected_thread_id = if exists {
                    Some(thread_id.clone())
                } else {
                    None
                };
            }
            CollabTimelineUiCommand::JumpToThreadTimecode(thread_id) => {
                self.apply_command(&CollabTimelineUiCommand::SelectThread(thread_id.clone()));
            }
            CollabTimelineUiCommand::SetThreadStatus {
                thread_id,
                status_code,
            } => {
                let clamped = (*status_code).min(STATUS_ARCHIVED);
                for pin in &mut self.state.pins {
                    if pin.thread_id == *thread_id {
                        pin.status_code = clamped;
                    }
                }
                self.recompute_counts();
            }
        }
    }

    #[must_use]
    pub fn render_stats(
        &self,
        theme_id: DawThemeId,
        width_px: f32,
        height_px: f32,
    ) -> CollabTimelineRenderStats {
        crate::views::collab_review_timeline_ui::render::count_collab_timeline_primitives(
            &self.state,
            theme_id,
            width_px,
            height_px,
        )
    }
}
