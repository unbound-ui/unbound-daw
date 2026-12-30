pub mod error;
pub mod macros;
pub mod matrix;
pub mod sources;
pub mod telemetry;
pub mod types;

pub use error::{ModMatrixRtError, validate_finite, validate_range};
pub use macros::{
    CompiledTrackMacroBank, CompiledTrackMacroBinding, CompiledTrackMacroSlot,
    TrackMacroBindingConfig, TrackMacroSlotConfig,
};
pub use matrix::{CompiledModRoute, CompiledModTargetState, CompiledTrackModMatrix};
pub use sources::{
    CompiledEnvelopeFollower, CompiledLfo, CompiledModSourceRuntime, CompiledMpeModulator,
    CompiledRandomWalk, CompiledStepModulator,
};
pub use telemetry::{
    ModTargetTelemetrySlot, ModTelemetryConsumer, ModTelemetryProducer, ModTelemetrySnapshot,
    ModTelemetryTripleBuffer,
};
pub use types::{
    DEFAULT_TARGET_SMOOTH_MS, MAX_BINDINGS_PER_MACRO, MAX_BPM, MAX_ENV_SENSITIVITY_DB,
    MAX_ENV_TIME_MS, MAX_LFO_RATE_HZ, MAX_MOD_DEPTH, MAX_SAMPLE_RATE_HZ, MAX_SMOOTH_MS,
    MAX_STEP_MOD_STEPS, MAX_STEP_SWING, MAX_TRACK_MOD_ROUTES, MAX_TRACK_MOD_SOURCES, MIN_BPM,
    MIN_ENV_SENSITIVITY_DB, MIN_ENV_TIME_MS, MIN_LFO_RATE_HZ, MIN_MOD_DEPTH, MIN_SAMPLE_RATE_HZ,
    MIN_SMOOTH_MS, MOD_TELEMETRY_SLOTS, MPE_AXIS_COUNT, ModCurveKind, ModPolarity, ModRouteConfig,
    ModScope, ModSourceConfig, ModTargetDescriptor, ModTargetKey, MpeAxis, MpeInputFrame,
    NO_VIA_SOURCE, SyncDivision, TRACK_MACRO_SLOT_COUNT, sanitize_bipolar, sanitize_range,
    sanitize_unit,
};
