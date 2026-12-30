use thiserror::Error;

#[derive(Debug, Error)]
pub enum TuningError {
    #[error("tuning scale id must not be empty")]
    EmptyScaleId,
    #[error("tuning scale name must not be empty")]
    EmptyScaleName,
    #[error("tuning scale must contain at least one degree")]
    EmptyDegrees,
    #[error("invalid period cents: {value}")]
    InvalidPeriodCents { value: f64 },
    #[error("invalid interval cents at degree {index}: {value}")]
    InvalidIntervalCents { index: usize, value: f64 },
    #[error("invalid interval ratio at degree {index}: {numerator}/{denominator}")]
    InvalidIntervalRatio {
        index: usize,
        numerator: u64,
        denominator: u64,
    },
    #[error(
        "scale degrees are not strictly increasing at index {index}: {prev_cents} >= {current_cents}"
    )]
    NonMonotonicDegrees {
        index: usize,
        prev_cents: f64,
        current_cents: f64,
    },
    #[error(
        "last scale degree ({last_degree_cents} cents) does not match period ({period_cents} cents)"
    )]
    PeriodMismatch {
        last_degree_cents: f64,
        period_cents: f64,
    },
    #[error("degree index {index} out of bounds for scale with {len} degrees")]
    DegreeIndexOutOfBounds { index: usize, len: usize },
    #[error("degree labels length ({labels_len}) does not match degrees length ({degrees_len})")]
    DegreeLabelsLengthMismatch {
        labels_len: usize,
        degrees_len: usize,
    },
    #[error("reference frequency {value} Hz is outside valid range [380.0, 480.0]")]
    InvalidReferenceFreqHz { value: f64 },
    #[error("invalid MIDI key {key}: must be in 0..=127")]
    InvalidMidiKey { key: u8 },
    #[error("invalid MIDI key range: {first}..={last}")]
    InvalidMidiRange { first: u8, last: u8 },
    #[error("keyboard map length mismatch: expected {expected}, got {actual}")]
    KeyboardMapLengthMismatch { expected: usize, actual: usize },
    #[error(
        "invalid formal octave degree {formal_octave_degree} for scale with {scale_degrees} degrees"
    )]
    InvalidFormalOctaveDegree {
        formal_octave_degree: usize,
        scale_degrees: usize,
    },
    #[error(
        "keyboard map entry {map_index} references degree {degree}, out of range for {scale_degrees} degrees"
    )]
    KeyboardMapDegreeOutOfRange {
        map_index: usize,
        degree: usize,
        scale_degrees: usize,
    },
    #[error("reference MIDI key {reference_midi_key} is outside mapped range {first}..={last}")]
    ReferenceKeyOutOfRange {
        reference_midi_key: u8,
        first: u8,
        last: u8,
    },
    #[error("reference MIDI key {reference_midi_key} is unmapped")]
    ReferenceKeyUnmapped { reference_midi_key: u8 },
    #[error("invalid adaptive just depth {value}: must be finite and in 0.0..=1.0")]
    InvalidAdaptiveJustDepth { value: f32 },
    #[error("unsupported tuning system schema version {found} (expected {expected})")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("tuning system serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}
