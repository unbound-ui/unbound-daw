pub mod ducking;
pub mod error;
pub mod modulation;
pub mod patch;
pub mod persistence;
pub mod saturation;
pub mod tap;

#[cfg(test)]
mod tests;

pub const MODFX_MAX_TAPS: usize = 16;
pub const MODFX_MOD_STAGE_COUNT: usize = 2;
pub const MODFX_SCHEMA_VERSION: u32 = 1;
pub const MODFX_EXTENSION_KEY: &str = "multitap_bbd_mod_fx_v1";

pub use ducking::{
    DUCKING_ATTACK_MS_MAX, DUCKING_ATTACK_MS_MIN, DUCKING_MAX_DEPTH_DB_MAX,
    DUCKING_MAX_DEPTH_DB_MIN, DUCKING_RATIO_MAX, DUCKING_RATIO_MIN, DUCKING_RELEASE_MS_MAX,
    DUCKING_RELEASE_MS_MIN, DUCKING_SIDECHAIN_HPF_HZ_MAX, DUCKING_SIDECHAIN_HPF_HZ_MIN,
    DUCKING_THRESHOLD_DB_MAX, DUCKING_THRESHOLD_DB_MIN, DuckingSpec,
};
pub use error::ModFxModelError;
pub use modulation::{
    ALLOWED_PHASER_STAGES, LfoWaveform, MOD_CHORUS_VOICES_MAX, MOD_CHORUS_VOICES_MIN,
    MOD_FEEDBACK_MAX, MOD_FEEDBACK_MIN, MOD_RATE_HZ_MAX, MOD_RATE_HZ_MIN, MOD_STEREO_PHASE_DEG_MAX,
    MOD_STEREO_PHASE_DEG_MIN, MOD_UNIT_MAX, MOD_UNIT_MIN, ModEffectKind, ModInsertionPoint,
    ModStageSpec,
};
pub use patch::{
    DRY_WET_MIX_MAX, DRY_WET_MIX_MIN, ModFxStudioPatch, OUTPUT_TRIM_DB_MAX, OUTPUT_TRIM_DB_MIN,
    STEREO_WIDTH_MAX, STEREO_WIDTH_MIN,
};
pub use persistence::{ModFxProjectState, load_from_project, save_to_project};
pub use saturation::{
    ALLOWED_BBD_STAGES, AnalogColorMode, AnalogColorSpec, COLOR_DRIVE_DB_MAX, COLOR_DRIVE_DB_MIN,
    COLOR_NOISE_FLOOR_DB_MAX, COLOR_NOISE_FLOOR_DB_MIN, COLOR_UNIT_MAX, COLOR_UNIT_MIN,
};
pub use tap::{
    DelayInterpolationMode, DelayTapSpec, FEEDBACK_DIFFUSION_AMOUNT_MAX,
    FEEDBACK_DIFFUSION_AMOUNT_MIN, FEEDBACK_DIFFUSION_SIZE_MS_MAX, FEEDBACK_DIFFUSION_SIZE_MS_MIN,
    FEEDBACK_MATRIX_MAX, FEEDBACK_MATRIX_MIN, FEEDBACK_RESONANCE_Q_MAX, FEEDBACK_RESONANCE_Q_MIN,
    FeedbackMatrixSpec, FeedbackTopology, SyncNoteDivision, TAP_DELAY_MS_MAX, TAP_DELAY_MS_MIN,
    TAP_FEEDBACK_SEND_MAX, TAP_FEEDBACK_SEND_MIN, TAP_GAIN_DB_MAX, TAP_GAIN_DB_MIN,
    TAP_GROOVE_OFFSET_PCT_MAX, TAP_GROOVE_OFFSET_PCT_MIN, TAP_HIGH_CUT_HZ_MAX, TAP_HIGH_CUT_HZ_MIN,
    TAP_LOW_CUT_HZ_MAX, TAP_LOW_CUT_HZ_MIN, TAP_PAN_MAX, TAP_PAN_MIN, TapTimeMode,
};

pub(crate) fn canonical_zero(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

pub(crate) fn sanitize_finite_clamp(value: f32, min: f32, max: f32, default: f32) -> f32 {
    if value.is_finite() {
        canonical_zero(value.clamp(min, max))
    } else {
        canonical_zero(default.clamp(min, max))
    }
}
