pub mod formant_params;
pub mod grain_params;
pub mod mod_routing;
pub mod patch;
pub mod persistence;
pub mod presets;

#[cfg(test)]
mod tests;

use thiserror::Error;

pub const GRANMORPH_EXTENSION_KEY: &str = "granular_morph_v1";
pub const GRANMORPH_SCHEMA_VERSION: u32 = 1;
pub const GRANMORPH_WAVETABLE_FRAMES: usize = 256;
pub const GRANMORPH_MAX_GRAINS: usize = 64;
pub const GRANMORPH_MAX_MOD_SLOTS: usize = 16;
pub const GRANMORPH_MACRO_COUNT: usize = 8;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum GranMorphModelError {
    #[error("不支持的补丁架构版本: found={found}, expected={expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("必填文本字段为空: {field}")]
    EmptyField { field: &'static str },
    #[error("参数存在非有限浮点值: {field}")]
    NonFiniteValue { field: String },
    #[error("参数超出合法闭区间: {field}={value} (allowed [{min}, {max}])")]
    OutOfRange {
        field: String,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("调制槽位数量无效: found={found}, expected={expected}")]
    InvalidModSlotCount { found: usize, expected: usize },
    #[error("调制槽位索引无效: index={index}, max_exclusive={max_exclusive}")]
    InvalidModSlotIndex { index: usize, max_exclusive: usize },
    #[error("宏控旋钮数量无效: found={found}, expected={expected}")]
    InvalidMacroCount { found: usize, expected: usize },
    #[error("宏控旋钮索引无效: index={index}, max_exclusive={max_exclusive}")]
    InvalidMacroIndex { index: usize, max_exclusive: usize },
    #[error("扩展参数键名无效: {key}")]
    InvalidExtraParamKey { key: String },
    #[error("补丁序列化失败: {0}")]
    Serialization(String),
    #[error("补丁反序列化失败: {0}")]
    Deserialization(String),
}

pub(crate) fn canonical_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub(crate) fn sanitize_finite_in_range(value: f64, default: f64, min: f64, max: f64) -> f64 {
    let finite = if value.is_finite() { value } else { default };
    canonical_f64(finite.clamp(min, max))
}

pub(crate) fn validate_finite_in_range(
    field: &str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), GranMorphModelError> {
    if !value.is_finite() {
        return Err(GranMorphModelError::NonFiniteValue {
            field: field.to_owned(),
        });
    }
    if value < min || value > max {
        return Err(GranMorphModelError::OutOfRange {
            field: field.to_owned(),
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub use formant_params::{
    FORMANT_PRESERVE_MAX, FORMANT_PRESERVE_MIN, FORMANT_SCALE_MAX, FORMANT_SCALE_MIN,
    FORMANT_SHIFT_MAX_SEMITONES, FORMANT_SHIFT_MIN_SEMITONES, FormantParams,
};
pub use grain_params::{
    GRAIN_DENSITY_MAX_HZ, GRAIN_DENSITY_MIN_HZ, GRAIN_ENERGY_NORM_MAX, GRAIN_ENERGY_NORM_MIN,
    GRAIN_PAN_SPREAD_MAX, GRAIN_PAN_SPREAD_MIN, GRAIN_PITCH_MAX_SEMITONES,
    GRAIN_PITCH_MIN_SEMITONES, GRAIN_PITCH_SPRAY_MAX_CENTS, GRAIN_PITCH_SPRAY_MIN_CENTS,
    GRAIN_POSITION_MAX, GRAIN_POSITION_MIN, GRAIN_POSITION_SPRAY_MAX, GRAIN_POSITION_SPRAY_MIN,
    GRAIN_REVERSE_PROB_MAX, GRAIN_REVERSE_PROB_MIN, GRAIN_SIZE_MAX_MS, GRAIN_SIZE_MIN_MS,
    GRAIN_WINDOW_SHAPE_MAX, GRAIN_WINDOW_SHAPE_MIN, GrainCloudParams, GrainWindowKind,
    HARMONIC_TILT_MAX, HARMONIC_TILT_MIN, HarmonicWarpOp, ODD_EVEN_BALANCE_MAX,
    ODD_EVEN_BALANCE_MIN, SpectralInterpMode, WARP_AMOUNT_MAX, WARP_AMOUNT_MIN,
    WAVETABLE_MORPH_POS_MAX, WAVETABLE_MORPH_POS_MIN, WavetableMorphParams,
};
pub use mod_routing::{
    DEFAULT_MACRO_NAMES, MACRO_VALUE_MAX, MACRO_VALUE_MIN, MOD_DEPTH_MAX, MOD_DEPTH_MIN, MacroKnob,
    ModSlot, ModSource, ModTarget, default_macro_knobs, default_mod_slots,
};
pub use patch::GranularMorphPatch;
pub use persistence::{
    decode_patch_json, encode_patch_canonical_json, hash_patch_fnv1a64,
    load_project_granular_morph, store_project_granular_morph,
};
pub use presets::factory_presets;
