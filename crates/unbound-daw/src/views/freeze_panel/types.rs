use unbound_daw_core::id::TrackId;
use unbound_ui::theme::ThemeKind;

use crate::bridge::{BounceInPlaceUiRequest, FreezeTrackUiSnapshot, StemTelemetryUiSummary};

pub const BOUNCE_TAIL_MIN_SECS: f32 = 0.0;
pub const BOUNCE_TAIL_MAX_SECS: f32 = 10.0;
pub const BOUNCE_TAIL_DEFAULT_SECS: f32 = 2.0;
pub const BOUNCE_TAIL_STEP_SECS: f32 = 0.5;
pub const STEM_CLIPPING_THRESHOLD_DBTP: f32 = -0.1;
pub const STEM_IDLE_LOUDNESS_THRESHOLD_LUFS: f32 = -70.0;
pub const STEM_NARROW_VIEWPORT_WIDTH_PX: f32 = 1100.0;

pub const KEY_FREEZE_BADGE_ROOT: u64 = 0xD8F0_0001;
pub const KEY_FREEZE_LOCK_BANNER: u64 = 0xD8F0_0002;
pub const KEY_FREEZE_LOCK_UNFREEZE_BTN: u64 = 0xD8F0_0003;
pub const KEY_FREEZE_LOCK_DISMISS_BTN: u64 = 0xD8F0_0004;
pub const KEY_FREEZE_OVERLAY_CANVAS: u64 = 0xD8F0_0005;

pub const KEY_BOUNCE_DIALOG_ROOT: u64 = 0xD8F1_0001;
pub const KEY_BOUNCE_MODE_REPLACE_BTN: u64 = 0xD8F1_0002;
pub const KEY_BOUNCE_MODE_NEW_TRACK_BTN: u64 = 0xD8F1_0003;
pub const KEY_BOUNCE_TAIL_DEC_BTN: u64 = 0xD8F1_0004;
pub const KEY_BOUNCE_TAIL_INC_BTN: u64 = 0xD8F1_0005;
pub const KEY_BOUNCE_RANGE_FULL_BTN: u64 = 0xD8F1_0006;
pub const KEY_BOUNCE_RANGE_LOOP_BTN: u64 = 0xD8F1_0007;
pub const KEY_BOUNCE_NORMALIZE_BTN: u64 = 0xD8F1_0008;
pub const KEY_BOUNCE_CONFIRM_BTN: u64 = 0xD8F1_0009;
pub const KEY_BOUNCE_CANCEL_BTN: u64 = 0xD8F1_000A;

pub const KEY_STEM_DRAWER_ROOT: u64 = 0xD8F2_0001;
pub const KEY_STEM_REFRESH_BTN: u64 = 0xD8F2_0002;
pub const KEY_STEM_RECOMMEND_CARD: u64 = 0xD8F2_0003;
pub const KEY_STEM_LIST_SCROLL: u64 = 0xD8F2_0004;

pub const fn track_scoped_key(base: u64, track_id: TrackId) -> u64 {
    base ^ track_id.get().wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

#[derive(Debug, Clone, PartialEq)]
pub enum FreezePanelAction {
    FreezeTrack { track_id: TrackId },
    UnfreezeTrack { track_id: TrackId },
    OpenBounceDialog { track_id: TrackId },
    SetBounceReplaceInPlace(bool),
    AdjustBounceTailSeconds(f32),
    SetBounceUseLoopRange(bool),
    SetBounceNormalize(bool),
    ConfirmBounceInPlace,
    CancelBounceInPlace,
    DismissWriteGuard,
    RefreshStemTelemetry,
    SelectStemTrack { track_id: TrackId },
}

#[derive(Debug, Clone, PartialEq)]
pub struct FreezeBadgeProps {
    pub track_id: TrackId,
    pub track_name: String,
    pub snapshot: FreezeTrackUiSnapshot,
    pub compact: bool,
    pub theme: ThemeKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrozenLockBannerProps {
    pub track_id: TrackId,
    pub track_name: String,
    pub snapshot: FreezeTrackUiSnapshot,
    pub write_guard_active: bool,
    pub theme: ThemeKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceInPlaceDialogProps {
    pub track_id: TrackId,
    pub track_name: String,
    pub replace_in_place: bool,
    pub tail_seconds: f32,
    pub use_loop_range: bool,
    pub loop_range_ticks: Option<(u64, u64)>,
    pub normalize_enabled: bool,
    pub is_rendering: bool,
    pub theme: ThemeKind,
}

impl BounceInPlaceDialogProps {
    pub fn new(track_id: TrackId, track_name: impl Into<String>, theme: ThemeKind) -> Self {
        Self {
            track_id,
            track_name: track_name.into(),
            replace_in_place: true,
            tail_seconds: BOUNCE_TAIL_DEFAULT_SECS,
            use_loop_range: false,
            loop_range_ticks: None,
            normalize_enabled: false,
            is_rendering: false,
            theme,
        }
    }

    pub fn clamp_tail_seconds(secs: f32) -> f32 {
        if !secs.is_finite() {
            return BOUNCE_TAIL_DEFAULT_SECS;
        }
        let clamped = secs.clamp(BOUNCE_TAIL_MIN_SECS, BOUNCE_TAIL_MAX_SECS);
        (clamped * 2.0).round() / 2.0
    }

    pub fn apply_action(&mut self, action: &FreezePanelAction) -> bool {
        match action {
            FreezePanelAction::SetBounceReplaceInPlace(replace) => {
                if self.replace_in_place == *replace {
                    return false;
                }
                self.replace_in_place = *replace;
                true
            }
            FreezePanelAction::AdjustBounceTailSeconds(delta) => {
                let next = Self::clamp_tail_seconds(self.tail_seconds + *delta);
                if (next - self.tail_seconds).abs() < f32::EPSILON {
                    return false;
                }
                self.tail_seconds = next;
                true
            }
            FreezePanelAction::SetBounceUseLoopRange(use_loop) => {
                let target = *use_loop && self.has_valid_loop_range();
                if self.use_loop_range == target {
                    return false;
                }
                self.use_loop_range = target;
                true
            }
            FreezePanelAction::SetBounceNormalize(enabled) => {
                if self.normalize_enabled == *enabled {
                    return false;
                }
                self.normalize_enabled = *enabled;
                true
            }
            _ => false,
        }
    }

    pub fn has_valid_loop_range(&self) -> bool {
        matches!(self.loop_range_ticks, Some((start, end)) if end > start)
    }

    pub fn to_bridge_request(&self) -> BounceInPlaceUiRequest {
        let range_ticks = if self.use_loop_range {
            self.loop_range_ticks.filter(|(start, end)| end > start)
        } else {
            None
        };
        BounceInPlaceUiRequest {
            track_id: self.track_id,
            replace_in_place: self.replace_in_place,
            tail_seconds: Self::clamp_tail_seconds(self.tail_seconds),
            range_ticks,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemTelemetryItemProps {
    pub track_id: TrackId,
    pub track_name: String,
    pub summary: StemTelemetryUiSummary,
    pub freeze_snapshot: Option<FreezeTrackUiSnapshot>,
}

impl StemTelemetryItemProps {
    pub fn is_clipping(&self) -> bool {
        self.summary.true_peak_dbtp.is_finite()
            && self.summary.true_peak_dbtp > STEM_CLIPPING_THRESHOLD_DBTP
    }

    pub fn is_idle(&self) -> bool {
        self.summary.active_dsp_nodes == 0
            && (!self.summary.lufs_integrated.is_finite()
                || self.summary.lufs_integrated <= STEM_IDLE_LOUDNESS_THRESHOLD_LUFS)
    }

    pub fn is_frozen(&self) -> bool {
        self.freeze_snapshot
            .as_ref()
            .is_some_and(|snap| snap.is_frozen)
    }

    pub fn is_freeze_recommended(&self) -> bool {
        self.freeze_snapshot
            .as_ref()
            .is_some_and(|snap| !snap.is_frozen && snap.freeze_recommended)
    }

    pub fn estimated_cpu_saving_pct(&self) -> u8 {
        self.freeze_snapshot
            .as_ref()
            .map_or(0, |snap| snap.estimated_cpu_saving_pct.min(100))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemTelemetryDrawerProps {
    pub items: Vec<StemTelemetryItemProps>,
    pub selected_track_id: Option<TrackId>,
    pub viewport_width: f32,
    pub scale_factor: f32,
    pub theme: ThemeKind,
}

impl StemTelemetryDrawerProps {
    pub fn is_narrow_viewport(&self) -> bool {
        let w = if self.viewport_width.is_finite() && self.viewport_width > 0.0 {
            self.viewport_width
        } else {
            1280.0
        };
        w < STEM_NARROW_VIEWPORT_WIDTH_PX
    }

    pub fn recommended_tracks(&self) -> Vec<&StemTelemetryItemProps> {
        self.items
            .iter()
            .filter(|item| item.is_freeze_recommended())
            .collect()
    }
}
