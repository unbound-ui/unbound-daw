pub mod copy;
pub mod diff_model;
pub mod panel;
pub mod state;
pub mod types;

#[cfg(test)]
mod tests;

pub use diff_model::{
    build_proposal_from_diff_overlay, compute_review_layout_rects, sample_single_proposal_snapshot,
    sample_three_proposals_snapshot, summarize_proposal_card,
};
pub use panel::{
    build_collab_proposal_review_panel, build_ghost_change_strip_commands,
    build_param_compare_bar_commands,
};
pub use state::{ProposalReviewState, apply_proposal_review_action};
pub use types::{
    AcousticDeltaIndicator, AcousticTrend, AuditionShortcutKey, AuditionSlot, DiffEntry,
    DiffEntryCategory, DiffItemId, GhostDiffChangeKind, KEY_ACCEPT_ALL_BTN,
    KEY_ACCEPT_SELECTED_BTN, KEY_AUDITION_BAR, KEY_AUDITION_SLOT_BTN_BASE,
    KEY_DIFF_GROUP_EXPAND_BTN_BASE, KEY_DIFF_GROUP_PANEL_BASE, KEY_DIFF_GROUP_SELECT_BTN_BASE,
    KEY_DIFF_ITEM_BAR_CANVAS_BASE, KEY_DIFF_ITEM_SELECT_BTN_BASE, KEY_DIFF_LIST_SCROLL,
    KEY_EMPTY_STATE_CARD, KEY_FOOTER_BAR, KEY_PROPOSAL_CARD_BASE,
    KEY_PROPOSAL_CARD_SELECT_BTN_BASE, KEY_PROPOSAL_CARDS_ROW, KEY_PROPOSAL_REVIEW_ROOT,
    KEY_ROLLBACK_ALL_BTN, KEY_SELECT_ALL_BTN, KEY_SELECT_NONE_BTN, KEY_STATUS_LINE,
    ParamCompareMetrics, ProposalCardSummary, ProposalId, ProposalOption, ProposalReviewAction,
    ProposalReviewError, ProposalReviewEvent, ProposalReviewLayoutRects, ProposalReviewSnapshot,
    ProposalReviewViewportMetrics, TrackDiffGroup, indexed_review_key, proposal_review_key,
};
