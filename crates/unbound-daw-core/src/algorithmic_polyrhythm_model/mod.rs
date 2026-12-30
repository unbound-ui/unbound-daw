pub mod euclidean;
pub mod harmony_variation;
pub mod lsystem;
pub mod markov;
pub mod persistence;

#[cfg(test)]
mod tests;

pub use euclidean::{
    EuclideanRingSpec, PolymeterRatio, RatchetDecayCurve, RatchetSpec, StepProbabilityOverride,
};
pub use harmony_variation::{
    AlgorithmicLaneSpec, ChordProgressionSlot, EvolutionSpec, HumanizeSpec, ScaleConstraintSpec,
    ScaleMode, SeedFreezeMask, VariationSlotId, VariationSnapshot,
};
pub use lsystem::{LSystemGrammarSpec, LSystemRule, LSystemTurtleParams};
pub use markov::{MarkovMatrixSpec, MarkovOrder, MarkovTargetKind};
pub use persistence::AlgorithmicPolyrhythmStudioState;

pub const MAX_POLYRHYTHM_LANES: usize = 8;
pub const MAX_EUCLIDEAN_STEPS: usize = 64;
pub const MAX_MARKOV_STATES: usize = 16;
pub const MAX_LSYSTEM_RULES: usize = 16;
pub const MAX_LSYSTEM_DEPTH: u8 = 6;
pub const MAX_LSYSTEM_EXPANDED_SYMBOLS: usize = 2048;
pub const SCHEMA_VERSION: u32 = 1;
pub const EXTRA_FIELD_KEY: &str = "algorithmic_polyrhythm_v1";

pub const MIN_POLYMETER_VALUE: u8 = 1;
pub const MAX_POLYMETER_VALUE: u8 = 32;
pub const MIN_RATCHET_MULTIPLIER: u8 = 1;
pub const MAX_RATCHET_MULTIPLIER: u8 = 4;
pub const MIN_MARKOV_TEMPERATURE: f32 = 0.05;
pub const MAX_MARKOV_TEMPERATURE: f32 = 4.0;
pub const MAX_HUMANIZE_TIMING_MS: f32 = 35.0;
pub const MAX_MIDI_PITCH: u8 = 127;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ModelValidationError {
    #[error("euclidean steps {steps} out of range 1..={max}")]
    InvalidEuclideanSteps { steps: u8, max: usize },
    #[error("euclidean pulses {pulses} exceeds steps {steps}")]
    InvalidEuclideanPulses { pulses: u8, steps: u8 },
    #[error("euclidean rotation {rotation} must be less than steps {steps}")]
    InvalidEuclideanRotation { rotation: u8, steps: u8 },
    #[error("invalid probability for {field}: {value}")]
    InvalidProbability { field: &'static str, value: f32 },
    #[error("step override index {step} out of range 0..{steps}")]
    InvalidStepOverrideIndex { step: u8, steps: u8 },
    #[error("ratchet multiplier {multiplier} out of range {min}..={max}")]
    InvalidRatchetMultiplier { multiplier: u8, min: u8, max: u8 },
    #[error("ratchet decay amount {decay} out of range 0.0..=1.0")]
    InvalidRatchetDecay { decay: f32 },
    #[error("polymeter ratio {numerator}/{denominator} out of range 1..=32")]
    InvalidPolymeterRatio { numerator: u8, denominator: u8 },
    #[error("markov state count {count} out of range 1..={max}")]
    InvalidMarkovStateCount { count: usize, max: usize },
    #[error("markov state index {state} out of range 0..{state_count}")]
    InvalidMarkovStateIndex { state: u8, state_count: u8 },
    #[error("markov weight at ({row}, {col}) must be finite and non-negative, got {weight}")]
    InvalidMarkovWeight { row: u8, col: u8, weight: f32 },
    #[error("markov temperature {temperature} out of range {min}..={max}")]
    InvalidMarkovTemperature {
        temperature: f32,
        min: f32,
        max: f32,
    },
    #[error("too many l-system rules: {count}, max is {max}")]
    TooManyLSystemRules { count: usize, max: usize },
    #[error("l-system depth {depth} out of range {min}..={max}")]
    InvalidLSystemDepth { depth: u8, min: u8, max: u8 },
    #[error("l-system max expanded symbols {max_symbols} out of range 1..={limit}")]
    InvalidLSystemMaxSymbols { max_symbols: usize, limit: usize },
    #[error("l-system axiom must be non-empty and within symbol limit")]
    InvalidLSystemAxiom,
    #[error("invalid l-system rule symbol: {symbol:?}")]
    InvalidLSystemRuleSymbol { symbol: char },
    #[error("invalid l-system parameter {field}: {value}")]
    InvalidLSystemParam { field: &'static str, value: f32 },
    #[error("invalid midi pitch range: min={min_pitch}, max={max_pitch}")]
    InvalidMidiPitchRange { min_pitch: u8, max_pitch: u8 },
    #[error("invalid midi value for {field}: {value}")]
    InvalidMidiValue { field: &'static str, value: u8 },
    #[error("invalid scale constraint: {reason}")]
    InvalidScaleConstraint { reason: &'static str },
    #[error("invalid chord progression slot at bar {bar_offset}: {reason}")]
    InvalidChordSlot {
        bar_offset: u16,
        reason: &'static str,
    },
    #[error("evolution mutation amount {mutation_amount} out of range 0.0..=1.0")]
    InvalidEvolutionMutation { mutation_amount: f32 },
    #[error("evolution cycle bars {cycle_bars} must be in 1..=256")]
    InvalidEvolutionCycleBars { cycle_bars: u16 },
    #[error("humanize micro timing {timing_ms} ms exceeds limit +/-{max_abs_ms} ms")]
    InvalidHumanizeTiming { timing_ms: f32, max_abs_ms: f32 },
    #[error("invalid humanize parameter {field}: {value}")]
    InvalidHumanizeParam { field: &'static str, value: f32 },
    #[error("too many polyrhythm lanes: {count}, max is {max}")]
    TooManyLanes { count: usize, max: usize },
    #[error("duplicate polyrhythm lane id: {lane_id}")]
    DuplicateLaneId { lane_id: u8 },
    #[error("variation snapshot key mismatch: expected {expected:?}, found {found:?}")]
    VariationSlotMismatch {
        expected: VariationSlotId,
        found: VariationSlotId,
    },
    #[error("unsupported schema version {found}, supported version is {supported}")]
    UnsupportedSchemaVersion { found: u32, supported: u32 },
    #[error("serialization failed: {0}")]
    SerializationError(String),
    #[error("deserialization failed: {0}")]
    DeserializationError(String),
}

pub fn validate_studio_state(
    state: &AlgorithmicPolyrhythmStudioState,
) -> Result<(), ModelValidationError> {
    state.validate()
}
