pub mod compiler;
pub mod error;
pub mod lfo_phase;
pub mod patch_dto;
pub mod preset_bank;
pub mod rhythm_grid;

#[cfg(test)]
mod tests;

pub use compiler::{
    CompiledModFxPlan, MAX_BBD_CUTOFF_HZ, MAX_SAMPLE_RATE_HZ, MIN_BBD_CUTOFF_HZ,
    MIN_SAMPLE_RATE_HZ, PlannedTapRuntime, compile_mod_fx_plan,
};
pub use error::ModFxPlannerError;
pub use lfo_phase::{PlannedModLfoPhase, plan_synced_lfo_phases};
pub use patch_dto::{
    MODFX_PLANNER_MAX_TAPS, MODFX_PLANNER_MOD_STAGES, MODFX_PLANNER_SCHEMA_VERSION,
    PlannerAnalogColorMode, PlannerAnalogColorSpec, PlannerDelayInterpolationMode,
    PlannerDelayTapSpec, PlannerDuckingSpec, PlannerFeedbackMatrixSpec, PlannerFeedbackTopology,
    PlannerLfoWaveform, PlannerModEffectKind, PlannerModFxPatch, PlannerModInsertionPoint,
    PlannerModStageSpec, PlannerSyncNoteDivision, PlannerTapTimeMode,
};
pub use preset_bank::{MODFX_FACTORY_PRESET_COUNT, factory_preset_bank_24};
pub use rhythm_grid::{
    GOLDEN_RATIO, MAX_TAP_DELAY_MS, MAX_TAP_GAIN_DB, MIN_TAP_DELAY_MS, MIN_TAP_GAIN_DB,
    RhythmGridRequest, TapRhythmPattern, generate_rhythm_taps,
};
