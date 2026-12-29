use unbound_daw_core::diff::GhostChangeKind;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::collab_proposal_review::copy::{
    COPY_SLOT_BASELINE, COPY_SLOT_PROPOSAL_A, COPY_SLOT_PROPOSAL_B, COPY_SLOT_PROPOSAL_C,
};

pub const fn proposal_review_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const fn indexed_review_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

pub const KEY_PROPOSAL_REVIEW_ROOT: u64 = proposal_review_key("daw_collab_review_root");
pub const KEY_AUDITION_BAR: u64 = proposal_review_key("daw_collab_review_audition_bar");
pub const KEY_AUDITION_SLOT_BTN_BASE: u64 =
    proposal_review_key("daw_collab_review_audition_slot_btn");
pub const KEY_PROPOSAL_CARDS_ROW: u64 = proposal_review_key("daw_collab_review_cards_row");
pub const KEY_PROPOSAL_CARD_BASE: u64 = proposal_review_key("daw_collab_review_card");
pub const KEY_PROPOSAL_CARD_SELECT_BTN_BASE: u64 =
    proposal_review_key("daw_collab_review_card_select_btn");
pub const KEY_DIFF_LIST_SCROLL: u64 = proposal_review_key("daw_collab_review_diff_scroll");
pub const KEY_DIFF_GROUP_PANEL_BASE: u64 = proposal_review_key("daw_collab_review_diff_group");
pub const KEY_DIFF_GROUP_EXPAND_BTN_BASE: u64 =
    proposal_review_key("daw_collab_review_diff_group_expand_btn");
pub const KEY_DIFF_GROUP_SELECT_BTN_BASE: u64 =
    proposal_review_key("daw_collab_review_diff_group_select_btn");
pub const KEY_DIFF_ITEM_SELECT_BTN_BASE: u64 =
    proposal_review_key("daw_collab_review_diff_item_select_btn");
pub const KEY_DIFF_ITEM_BAR_CANVAS_BASE: u64 =
    proposal_review_key("daw_collab_review_diff_item_bar_canvas");
pub const KEY_EMPTY_STATE_CARD: u64 = proposal_review_key("daw_collab_review_empty_card");
pub const KEY_FOOTER_BAR: u64 = proposal_review_key("daw_collab_review_footer_bar");
pub const KEY_SELECT_ALL_BTN: u64 = proposal_review_key("daw_collab_review_select_all_btn");
pub const KEY_SELECT_NONE_BTN: u64 = proposal_review_key("daw_collab_review_select_none_btn");
pub const KEY_ACCEPT_ALL_BTN: u64 = proposal_review_key("daw_collab_review_accept_all_btn");
pub const KEY_ACCEPT_SELECTED_BTN: u64 =
    proposal_review_key("daw_collab_review_accept_selected_btn");
pub const KEY_ROLLBACK_ALL_BTN: u64 = proposal_review_key("daw_collab_review_rollback_all_btn");
pub const KEY_STATUS_LINE: u64 = proposal_review_key("daw_collab_review_status_line");

pub type ProposalId = String;
pub type DiffItemId = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum AuditionSlot {
    #[default]
    Baseline,
    ProposalA,
    ProposalB,
    ProposalC,
}

impl AuditionSlot {
    pub const ALL: [Self; 4] = [
        Self::Baseline,
        Self::ProposalA,
        Self::ProposalB,
        Self::ProposalC,
    ];

    pub const PROPOSAL_SLOTS: [Self; 3] = [Self::ProposalA, Self::ProposalB, Self::ProposalC];

    pub const fn index(self) -> usize {
        match self {
            Self::Baseline => 0,
            Self::ProposalA => 1,
            Self::ProposalB => 2,
            Self::ProposalC => 3,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Baseline => COPY_SLOT_BASELINE,
            Self::ProposalA => COPY_SLOT_PROPOSAL_A,
            Self::ProposalB => COPY_SLOT_PROPOSAL_B,
            Self::ProposalC => COPY_SLOT_PROPOSAL_C,
        }
    }

    pub const fn from_shortcut_digit(digit: u8) -> Option<Self> {
        match digit {
            1 => Some(Self::Baseline),
            2 => Some(Self::ProposalA),
            3 => Some(Self::ProposalB),
            4 => Some(Self::ProposalC),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuditionShortcutKey {
    Digit1,
    Digit2,
    Digit3,
    Digit4,
}

impl AuditionShortcutKey {
    pub const fn target_slot(self) -> AuditionSlot {
        match self {
            Self::Digit1 => AuditionSlot::Baseline,
            Self::Digit2 => AuditionSlot::ProposalA,
            Self::Digit3 => AuditionSlot::ProposalB,
            Self::Digit4 => AuditionSlot::ProposalC,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GhostDiffChangeKind {
    Added,
    Modified,
    Removed,
}

impl From<GhostChangeKind> for GhostDiffChangeKind {
    fn from(value: GhostChangeKind) -> Self {
        match value {
            GhostChangeKind::Added => Self::Added,
            GhostChangeKind::Modified => Self::Modified,
            GhostChangeKind::Removed => Self::Removed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiffEntryCategory {
    NoteAndClip,
    ToneAndMixParam,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AcousticTrend {
    Up,
    Neutral,
    Down,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcousticDeltaIndicator {
    pub label: String,
    pub trend: AcousticTrend,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamCompareMetrics {
    pub before_norm: f32,
    pub after_norm: f32,
    pub before_label: String,
    pub after_label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiffEntry {
    pub item_id: DiffItemId,
    pub track_id: u64,
    pub category: DiffEntryCategory,
    pub change_kind: GhostDiffChangeKind,
    pub title: String,
    pub detail: String,
    pub param_compare: Option<ParamCompareMetrics>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackDiffGroup {
    pub track_id: u64,
    pub track_name: String,
    pub added_count: usize,
    pub modified_count: usize,
    pub removed_count: usize,
    pub entries: Vec<DiffEntry>,
}

impl TrackDiffGroup {
    pub fn total_entries(&self) -> usize {
        self.entries.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalCardSummary {
    pub affected_tracks: usize,
    pub added_clips: usize,
    pub edited_clips: usize,
    pub note_changes: usize,
    pub param_changes: usize,
    pub total_diff_items: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProposalOption {
    pub proposal_id: ProposalId,
    pub slot: AuditionSlot,
    pub title: String,
    pub musical_summary: String,
    pub acoustic_indicators: Vec<AcousticDeltaIndicator>,
    pub track_groups: Vec<TrackDiffGroup>,
    pub card_summary: ProposalCardSummary,
}

impl ProposalOption {
    pub fn all_item_ids(&self) -> Vec<DiffItemId> {
        let mut ids = Vec::new();
        for group in &self.track_groups {
            for entry in &group.entries {
                ids.push(entry.item_id.clone());
            }
        }
        ids
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProposalReviewSnapshot {
    pub rollback_token: Option<String>,
    pub proposals: Vec<ProposalOption>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProposalReviewAction {
    LoadSnapshot(ProposalReviewSnapshot),
    SwitchAuditionSlot(AuditionSlot),
    HandleAuditionShortcut(AuditionShortcutKey),
    SetPlayheadTick(u64),
    ToggleTrackExpanded(u64),
    ToggleTrackSelected(u64),
    ToggleDiffItemSelected(DiffItemId),
    SelectAllItems,
    ClearSelectedItems,
    AcceptAllChanges,
    AcceptSelectedChanges,
    RollbackAllProposals,
    SetTheme(ThemeKind),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProposalReviewEvent {
    AuditionSlotSwitched {
        slot: AuditionSlot,
        proposal_id: Option<ProposalId>,
        playhead_tick: u64,
    },
    AcceptAllRequested {
        proposal_id: ProposalId,
        rollback_token: Option<String>,
    },
    AcceptPartialRequested {
        proposal_id: ProposalId,
        selected_item_ids: Vec<DiffItemId>,
        selected_track_ids: Vec<u64>,
        rollback_token: Option<String>,
    },
    RollbackAllRequested {
        rollback_token: Option<String>,
        preserved_playhead_tick: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProposalReviewError {
    SlotHasNoProposal(AuditionSlot),
    NoActiveProposalForAccept,
    NoSelectedDiffItems,
    UnknownTrackId(u64),
    UnknownDiffItemId(DiffItemId),
    NothingToRollback,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProposalReviewViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub narrow: bool,
    pub card_columns: usize,
    pub card_width_px: f32,
    pub ghost_strip_size: Vec2,
    pub param_bar_size: Vec2,
}

impl ProposalReviewViewportMetrics {
    pub fn from_viewport(width_logical: f32, height_logical: f32, scale_factor: f32) -> Self {
        let width = width_logical.max(640.0);
        let height = height_logical.max(480.0);
        let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor
        } else {
            1.0
        };
        let narrow = width < 1040.0 || height < 680.0;
        let card_columns = if narrow { 1 } else { 3 };
        let outer_pad = if narrow { 16.0 } else { 24.0 };
        let col_gap = if narrow { 0.0 } else { 8.0 };
        let usable_w = (width - outer_pad).max(300.0);
        let card_width_px = if card_columns == 3 {
            ((usable_w - col_gap * 2.0) / 3.0).max(200.0)
        } else {
            usable_w
        };
        let ghost_strip_w = (usable_w * 0.24).clamp(96.0, 180.0);
        let param_bar_w = (usable_w * 0.34).clamp(140.0, 320.0);
        Self {
            width_logical: width,
            height_logical: height,
            scale_factor: scale,
            narrow,
            card_columns,
            card_width_px,
            ghost_strip_size: Vec2::new(ghost_strip_w, 12.0),
            param_bar_size: Vec2::new(param_bar_w, 18.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProposalReviewLayoutRects {
    pub root: Rect,
    pub audition_bar: Rect,
    pub proposal_cards: Vec<Rect>,
    pub diff_list: Rect,
    pub footer_bar: Rect,
}
