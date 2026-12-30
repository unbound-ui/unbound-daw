pub mod engine;
pub mod formant_shaper;
pub mod grain_pool;
pub mod mod_eval;
pub mod telemetry;
pub mod window_lut;

#[cfg(test)]
mod tests;

pub use engine::{
    GRANMORPH_MAX_VOICES, GRANMORPH_NORM_TAU_MS, GranularMorphDspConfig, GranularMorphParamBlock,
    GranularMorphSynthEngine,
};
pub use formant_shaper::FormantShaper;
pub use grain_pool::{
    GRANMORPH_SOFT_STEAL_MS, GrainPool, GrainSpawnSpec, MorphGrainSlot, sample_frame_hermite,
    sample_wavetable_morph,
};
pub use mod_eval::{
    EvaluatedModOffsets, ModMatrixEvaluator, ModSlotSpec, ModSourceId, ModTargetId,
};
pub use telemetry::{
    GRANMORPH_FORMANT_BANDS, GRANMORPH_FRAME_SAMPLES, GRANMORPH_MACRO_COUNT, GRANMORPH_MAX_GRAINS,
    GRANMORPH_MOD_SLOTS, GRANMORPH_WAVETABLE_FRAMES, GrainTelemetryItem,
    GranMorphTelemetrySnapshot,
};
pub use window_lut::{
    GRANMORPH_GAUSSIAN_TIERS, GRANMORPH_TUKEY_TIERS, GRANMORPH_WINDOW_LUT_LEN, GrainWindowKind,
    WindowLutBank,
};
