use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InstrumentBuilderError {
    #[error("schema version mismatch: expected {expected}, found {found}")]
    SchemaVersionMismatch { expected: u32, found: u32 },
    #[error("too many keyzones: {count} exceeds maximum {max}")]
    TooManyKeyzones { count: usize, max: usize },
    #[error("too many keyswitch groups: {count} exceeds maximum {max}")]
    TooManyKeyswitchGroups { count: usize, max: usize },
    #[error("too many autosample steps: {count} exceeds maximum {max}")]
    TooManyAutosampleSteps { count: usize, max: usize },
    #[error("zone not found: {0}")]
    ZoneNotFound(u64),
    #[error("invalid MIDI key range: low {low} > high {high} or out of 0..=127")]
    InvalidKeyRange { low: u8, high: u8 },
    #[error("invalid MIDI key: {0} (must be 0..=127)")]
    InvalidMidiKey(u8),
    #[error("invalid velocity range: low {low} > high {high} or out of 0..=127")]
    InvalidVelocityRange { low: u8, high: u8 },
    #[error("invalid root key: {0} (must be 0..=127)")]
    InvalidRootKey(u8),
    #[error("invalid round-robin index {index} for total {total}")]
    InvalidRoundRobin { index: u8, total: u8 },
    #[error("invalid loop specification for zone {zone_id}: {reason}")]
    InvalidLoopSpec { zone_id: u64, reason: String },
    #[error("invalid non-finite float in field {field}")]
    NonFiniteFloat { field: String },
    #[error("invalid keyswitch group reference: {0}")]
    UnknownKeyswitchGroup(u8),
    #[error("invalid keyswitch range: low {low} > high {high} or out of 0..=127")]
    InvalidKeyswitchRange { low: u8, high: u8 },
    #[error("invalid autosampler plan: {0}")]
    InvalidScanPlan(String),
    #[error("invalid autosampler state transition: {0}")]
    InvalidStateTransition(String),
    #[error("SFZ parse error at line {line}: {reason}")]
    SfzParseError { line: usize, reason: String },
    #[error("serialization error: {0}")]
    Serialization(String),
    #[error("deserialization error: {0}")]
    Deserialization(String),
    #[error("corrupted extension payload: {0}")]
    CorruptedPayload(String),
}
