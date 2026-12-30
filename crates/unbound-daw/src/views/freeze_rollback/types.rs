use unbound_daw_core::freeze_rollback::{
    BatchFreezeOperation, BatchQueueItemStatus, BounceSnapshotId,
};
use unbound_daw_core::id::{PatchNodeId, TrackId};

pub const fn freeze_rollback_key(name: &str) -> u64 {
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

pub const fn indexed_freeze_rollback_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64)
        .wrapping_add(1)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

pub const KEY_FR_ROOT: u64 = freeze_rollback_key("daw_fr_root");
pub const KEY_FR_HEADER: u64 = freeze_rollback_key("daw_fr_header");
pub const KEY_FR_AB_STRIP: u64 = freeze_rollback_key("daw_fr_ab_strip");
pub const KEY_FR_AB_TOGGLE_BTN: u64 = freeze_rollback_key("daw_fr_ab_toggle_btn");
pub const KEY_FR_AB_LOUDNESS_BTN: u64 = freeze_rollback_key("daw_fr_ab_loudness_btn");
pub const KEY_FR_AB_CANVAS: u64 = freeze_rollback_key("daw_fr_ab_canvas");
pub const KEY_FR_TAB_ROW: u64 = freeze_rollback_key("daw_fr_tab_row");
pub const KEY_FR_TAB_STACK_BTN: u64 = freeze_rollback_key("daw_fr_tab_stack_btn");
pub const KEY_FR_TAB_PARTIAL_BTN: u64 = freeze_rollback_key("daw_fr_tab_partial_btn");
pub const KEY_FR_TAB_BATCH_BTN: u64 = freeze_rollback_key("daw_fr_tab_batch_btn");
pub const KEY_FR_SCROLL: u64 = freeze_rollback_key("daw_fr_scroll");
pub const KEY_FR_STATUS_TEXT: u64 = freeze_rollback_key("daw_fr_status_text");

pub const KEY_FR_STACK_PANEL: u64 = freeze_rollback_key("daw_fr_stack_panel");
pub const KEY_FR_STACK_ROW_BASE: u64 = freeze_rollback_key("daw_fr_stack_row");
pub const KEY_FR_STACK_ROLLBACK_BTN_BASE: u64 = freeze_rollback_key("daw_fr_stack_rollback_btn");
pub const KEY_FR_STACK_DERIVE_BTN_BASE: u64 = freeze_rollback_key("daw_fr_stack_derive_btn");
pub const KEY_FR_ROLLBACK_CONFIRM_BANNER: u64 = freeze_rollback_key("daw_fr_rollback_confirm");
pub const KEY_FR_ROLLBACK_CONFIRM_YES_BTN: u64 = freeze_rollback_key("daw_fr_rollback_confirm_yes");
pub const KEY_FR_ROLLBACK_CONFIRM_NO_BTN: u64 = freeze_rollback_key("daw_fr_rollback_confirm_no");

pub const KEY_FR_PARTIAL_PANEL: u64 = freeze_rollback_key("daw_fr_partial_panel");
pub const KEY_FR_PARTIAL_CANVAS: u64 = freeze_rollback_key("daw_fr_partial_canvas");
pub const KEY_FR_SLOT_BTN_BASE: u64 = freeze_rollback_key("daw_fr_slot_btn");
pub const KEY_FR_APPLY_PARTIAL_BTN: u64 = freeze_rollback_key("daw_fr_apply_partial_btn");
pub const KEY_FR_UNFREEZE_PARTIAL_BTN: u64 = freeze_rollback_key("daw_fr_unfreeze_partial_btn");

pub const KEY_FR_BATCH_PANEL: u64 = freeze_rollback_key("daw_fr_batch_panel");
pub const KEY_FR_CACHE_CANVAS: u64 = freeze_rollback_key("daw_fr_cache_canvas");
pub const KEY_FR_BATCH_TRACK_BTN_BASE: u64 = freeze_rollback_key("daw_fr_batch_track_btn");
pub const KEY_FR_BATCH_FREEZE_BTN: u64 = freeze_rollback_key("daw_fr_batch_freeze_btn");
pub const KEY_FR_BATCH_UNFREEZE_BTN: u64 = freeze_rollback_key("daw_fr_batch_unfreeze_btn");
pub const KEY_FR_CACHE_CLEANUP_BTN: u64 = freeze_rollback_key("daw_fr_cache_cleanup_btn");
pub const KEY_FR_CACHE_CONFIRM_BANNER: u64 = freeze_rollback_key("daw_fr_cache_confirm");
pub const KEY_FR_CACHE_CONFIRM_YES_BTN: u64 = freeze_rollback_key("daw_fr_cache_confirm_yes");
pub const KEY_FR_CACHE_CONFIRM_NO_BTN: u64 = freeze_rollback_key("daw_fr_cache_confirm_no");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FreezeRollbackTab {
    #[default]
    RollbackStack,
    PartialSlotFreeze,
    BatchAndCache,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreezeRollbackViewportMetrics {
    pub width_px: f32,
    pub height_px: f32,
    pub scale_factor: f32,
    pub narrow: bool,
}

impl FreezeRollbackViewportMetrics {
    pub fn from_viewport(width_px: f32, height_px: f32, scale_factor: f32) -> Self {
        let clamped_w = width_px.max(360.0);
        let clamped_h = height_px.max(320.0);
        Self {
            width_px: clamped_w,
            height_px: clamped_h,
            scale_factor: scale_factor.clamp(1.0, 4.0),
            narrow: clamped_w < 1040.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackSnapshotRowUi {
    pub snapshot_id: BounceSnapshotId,
    pub version_number: u32,
    pub label: String,
    pub note: String,
    pub created_at_unix_secs: u64,
    pub midi_clip_count: usize,
    pub automation_lane_count: usize,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FxSlotRowUi {
    pub slot_index: usize,
    pub node_id: PatchNodeId,
    pub display_name: String,
    pub is_instrument: bool,
    pub is_frozen: bool,
    pub is_bypassed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchTrackRowUi {
    pub track_id: TrackId,
    pub track_name: String,
    pub selected: bool,
    pub is_frozen: bool,
    pub partial_freeze_slot: Option<usize>,
    pub active_cache_bytes: u64,
    pub rollback_cache_bytes: u64,
    pub snapshot_count: usize,
    pub last_operation: Option<BatchFreezeOperation>,
    pub queue_status: Option<BatchQueueItemStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreezeRollbackAction {
    SelectTab(FreezeRollbackTab),
    SelectSnapshot(BounceSnapshotId),
    RequestRollback(BounceSnapshotId),
    ConfirmRollback,
    CancelRollbackConfirm,
    RequestDeriveComparisonTrack(BounceSnapshotId),
    SelectFreezeSlot(usize),
    ApplyPartialSlotFreeze,
    UnfreezeTrack,
    ToggleAbSource,
    ToggleLoudnessMatch,
    ToggleBatchTrackSelection(TrackId),
    ExecuteBatchFreeze,
    ExecuteBatchUnfreeze,
    RequestOrphanCacheCleanup,
    ConfirmOrphanCacheCleanup,
    CancelOrphanCacheCleanup,
    TickPeakBallistics { delta_ms: u32 },
    ResetPeakBallistics,
}
