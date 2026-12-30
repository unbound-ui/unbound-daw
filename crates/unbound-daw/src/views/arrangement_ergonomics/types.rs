use unbound_daw_core::arrangement_ergonomics::{
    ArrangerChainEntryId, CrossfadeCurveKind, RippleEditMode,
};
use unbound_daw_core::id::TrackId;
use unbound_ui::theme::ThemeKind;

pub const fn arrangement_ergonomics_key(name: &str) -> u64 {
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

pub const fn indexed_arrangement_ergonomics_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64)
        .wrapping_add(1)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

pub const KEY_AE_ROOT: u64 = arrangement_ergonomics_key("ae_root");
pub const KEY_AE_HEADER: u64 = arrangement_ergonomics_key("ae_header");
pub const KEY_AE_TAB_RIPPLE: u64 = arrangement_ergonomics_key("ae_tab_ripple");
pub const KEY_AE_TAB_CROSSFADE: u64 = arrangement_ergonomics_key("ae_tab_crossfade");
pub const KEY_AE_TAB_CHAIN: u64 = arrangement_ergonomics_key("ae_tab_chain");
pub const KEY_AE_RIPPLE_CANVAS: u64 = arrangement_ergonomics_key("ae_ripple_canvas");
pub const KEY_AE_CROSSFADE_CANVAS: u64 = arrangement_ergonomics_key("ae_crossfade_canvas");
pub const KEY_AE_CHAIN_CANVAS: u64 = arrangement_ergonomics_key("ae_chain_canvas");

pub const KEY_AE_UNDO_BTN: u64 = arrangement_ergonomics_key("ae_undo_btn");
pub const KEY_AE_REDO_BTN: u64 = arrangement_ergonomics_key("ae_redo_btn");
pub const KEY_AE_THEME_BTN: u64 = arrangement_ergonomics_key("ae_theme_btn");

pub const KEY_AE_MODE_OFF_BTN: u64 = arrangement_ergonomics_key("ae_mode_off_btn");
pub const KEY_AE_MODE_SINGLE_BTN: u64 = arrangement_ergonomics_key("ae_mode_single_btn");
pub const KEY_AE_MODE_ALL_BTN: u64 = arrangement_ergonomics_key("ae_mode_all_btn");
pub const KEY_AE_INSERT_GAP_BTN: u64 = arrangement_ergonomics_key("ae_insert_gap_btn");
pub const KEY_AE_DELETE_RANGE_BTN: u64 = arrangement_ergonomics_key("ae_delete_range_btn");
pub const KEY_AE_TRACK_LOCK_BASE: u64 = arrangement_ergonomics_key("ae_track_lock_base");

pub const KEY_AE_CURVE_EQ_BTN: u64 = arrangement_ergonomics_key("ae_curve_eq_btn");
pub const KEY_AE_CURVE_LIN_BTN: u64 = arrangement_ergonomics_key("ae_curve_lin_btn");
pub const KEY_AE_CURVE_S_BTN: u64 = arrangement_ergonomics_key("ae_curve_s_btn");
pub const KEY_AE_APPLY_FADE_BTN: u64 = arrangement_ergonomics_key("ae_apply_fade_btn");
pub const KEY_AE_MICRO_FADE_BTN: u64 = arrangement_ergonomics_key("ae_micro_fade_btn");
pub const KEY_AE_BIAS_LEFT_BTN: u64 = arrangement_ergonomics_key("ae_bias_left_btn");
pub const KEY_AE_BIAS_CENTER_BTN: u64 = arrangement_ergonomics_key("ae_bias_center_btn");
pub const KEY_AE_BIAS_RIGHT_BTN: u64 = arrangement_ergonomics_key("ae_bias_right_btn");

pub const KEY_AE_FLATTEN_BTN: u64 = arrangement_ergonomics_key("ae_flatten_btn");
pub const KEY_AE_CHAIN_ROW_BASE: u64 = arrangement_ergonomics_key("ae_chain_row_base");
pub const KEY_AE_CHAIN_UP_BASE: u64 = arrangement_ergonomics_key("ae_chain_up_base");
pub const KEY_AE_CHAIN_DOWN_BASE: u64 = arrangement_ergonomics_key("ae_chain_down_base");
pub const KEY_AE_CHAIN_INC_BASE: u64 = arrangement_ergonomics_key("ae_chain_inc_base");
pub const KEY_AE_CHAIN_DEC_BASE: u64 = arrangement_ergonomics_key("ae_chain_dec_base");
pub const KEY_AE_CHAIN_MUTE_BASE: u64 = arrangement_ergonomics_key("ae_chain_mute_base");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ArrangementErgonomicsTab {
    #[default]
    RippleEdit,
    AutoCrossfade,
    ArrangerChain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrangementErgonomicsViewportMetrics {
    pub width_px: f32,
    pub height_px: f32,
    pub scale_factor: f32,
    pub compact: bool,
}

impl ArrangementErgonomicsViewportMetrics {
    pub fn from_viewport(width_px: f32, height_px: f32, scale_factor: f32) -> Self {
        let width_px = width_px.max(640.0);
        let height_px = height_px.max(480.0);
        Self {
            width_px,
            height_px,
            scale_factor: scale_factor.clamp(1.0, 3.0),
            compact: width_px <= 1080.0 || height_px <= 740.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArrangementErgonomicsAction {
    SelectTab(ArrangementErgonomicsTab),
    SetTheme(ThemeKind),
    SetRippleMode(RippleEditMode),
    ToggleTrackLock(TrackId),
    ApplyRippleInsertTwoBars,
    ApplyRippleDeleteTwoBars,
    SetCrossfadeCurve(CrossfadeCurveKind),
    SetCrossfadeCenterBias(f64),
    ApplyAutoCrossfades,
    ApplyMicroCrossfades,
    MoveChainEntryUp(ArrangerChainEntryId),
    MoveChainEntryDown(ArrangerChainEntryId),
    IncrementChainRepeat(ArrangerChainEntryId),
    DecrementChainRepeat(ArrangerChainEntryId),
    ToggleChainMute(ArrangerChainEntryId),
    FlattenArrangerChain,
    Undo,
    Redo,
}
