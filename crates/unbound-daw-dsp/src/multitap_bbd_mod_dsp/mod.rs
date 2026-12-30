pub mod analog_color;
pub mod diffuser;
pub mod engine;
pub mod feedback_svf_duck;
pub mod mod_chain;
pub mod plan_dto;
pub mod ring_delay;
pub mod telemetry;

#[cfg(test)]
mod tests;

pub use analog_color::compute_bbd_cutoff_hz;
pub use engine::MultiTapBbdModDspEngine;
pub use feedback_svf_duck::compute_feedback_filter_mag_db;
pub use plan_dto::{
    AnalogColorMode, AnalogColorSnapshot, DelayInterpolationMode, DuckingSnapshot,
    FeedbackMatrixSnapshot, FeedbackTopology, LfoWaveform, MODFX_DSP_MAX_TAPS,
    MODFX_DSP_MOD_STAGES, MODFX_MAX_DELAY_SECS, MODFX_MAX_SAMPLE_RATE, MODFX_MIN_DELAY_SAMPLES,
    MODFX_MIN_SAMPLE_RATE, ModEffectKind, ModFxCompiledRuntimePlan, ModFxDspError,
    ModFxDspPatchSnapshot, ModInsertionPoint, ModStageSnapshot, PlannedModLfoPhase,
    PlannedTapRuntime,
};
pub use telemetry::{MODFX_FREQ_RESPONSE_BINS, MODFX_LISSAJOUS_POINTS, ModFxTelemetrySnapshot};
