use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CompileError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(u32),
    #[error("invalid ppq: {0}")]
    InvalidPpq(u32),
    #[error("invalid MIDI value for {field}: {value} (max {max})")]
    InvalidMidiValue {
        field: &'static str,
        value: u32,
        max: u32,
    },
    #[error("invalid mutual exclusion group id {group_id} (max {max})")]
    InvalidGroupId { group_id: u8, max: u8 },
    #[error("duplicate articulation slot id: {0}")]
    DuplicateSlotId(u32),
    #[error("unknown articulation slot id: {0}")]
    UnknownSlotId(u32),
    #[error("slot {slot_id} exceeds maximum triggers ({count} > {max})")]
    TooManyTriggers {
        slot_id: u32,
        count: usize,
        max: usize,
    },
    #[error("tempo map must contain at least one segment")]
    EmptyTempoMap,
    #[error("invalid tempo segment at index {index}: {reason}")]
    InvalidTempoSegment { index: usize, reason: String },
    #[error("invalid note at index {index}: {reason}")]
    InvalidNote { index: usize, reason: String },
    #[error("invalid articulation span at index {index}: {reason}")]
    InvalidSpan { index: usize, reason: String },
    #[error("invalid lookahead spec for slot {slot_id}: {reason}")]
    InvalidLookahead { slot_id: u32, reason: String },
    #[error("invalid dynamic rule for slot {slot_id}: {reason}")]
    InvalidDynamicRule { slot_id: u32, reason: String },
    #[error("invalid legato config: {reason}")]
    InvalidLegatoConfig { reason: String },
    #[error("expressionmap XML parse error at byte {offset}: {message}")]
    XmlParseError { offset: usize, message: String },
    #[error("expressionmap JSON codec error: {0}")]
    JsonCodecError(String),
}
