pub mod additive;
pub mod error;
pub mod mseg;
pub mod operator;
pub mod patch;
pub mod persistence;

#[cfg(test)]
mod tests;

pub const FM_OPERATOR_COUNT: usize = 8;
pub const ADDITIVE_HARMONIC_COUNT: usize = 128;
pub const MSEG_CHANNEL_COUNT: usize = 8;
pub const MSEG_MAX_POINTS: usize = 32;
pub const FM_ADDITIVE_SCHEMA_VERSION: u32 = 1;
pub const FM_ADDITIVE_EXTRA_KEY: &str = "fm_additive_synth_v1";

pub use additive::{
    ADDITIVE_FORMANT_Q_MAX, ADDITIVE_FORMANT_Q_MIN, ADDITIVE_FORMANT_SHIFT_MAX,
    ADDITIVE_FORMANT_SHIFT_MIN, ADDITIVE_INHARM_MAX, ADDITIVE_INHARM_MIN, ADDITIVE_ODD_EVEN_MAX,
    ADDITIVE_ODD_EVEN_MIN, ADDITIVE_PRISM_MAX, ADDITIVE_PRISM_MIN, ADDITIVE_TILT_MAX,
    ADDITIVE_TILT_MIN, AdditiveHarmonicTemplate,
};
pub use error::FmAdditiveModelError;
pub use mseg::{
    MSEG_MAX_TIME_SEC, MSEG_MIN_POINTS, MSEG_MIN_TIME_STEP_SEC, MsegChannelSpec, MsegLoopMode,
    MsegPoint, MsegTarget,
};
pub use operator::{
    FM_CARRIER_MIX_MAX, FM_CARRIER_MIX_MIN, FM_DETUNE_CENTS_MAX, FM_DETUNE_CENTS_MIN,
    FM_FEEDBACK_DAMPING_MAX, FM_FEEDBACK_DAMPING_MIN, FM_FEEDBACK_MAX, FM_FEEDBACK_MIN,
    FM_FIXED_HZ_MAX, FM_FIXED_HZ_MIN, FM_MOD_DEPTH_MAX, FM_MOD_DEPTH_MIN, FM_OUTPUT_LEVEL_MAX,
    FM_OUTPUT_LEVEL_MIN, FM_PAN_MAX, FM_PAN_MIN, FM_RATIO_MAX, FM_RATIO_MIN, FmModulationMode,
    FmOperatorSpec, FmRoutingMatrix, OperatorFreqMode, OperatorWaveform,
};
pub use patch::{
    FM_MASTER_GAIN_DB_MAX, FM_MASTER_GAIN_DB_MIN, FM_POLYPHONY_MAX, FM_POLYPHONY_MIN,
    FmAdditivePatch, OversampleFactor,
};
pub use persistence::{FmAdditiveProjectState, load_from_project};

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

pub(crate) fn sanitize_phase_norm(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let wrapped = value.rem_euclid(1.0);
    if wrapped >= 1.0 || wrapped == 0.0 {
        0.0
    } else {
        wrapped
    }
}
