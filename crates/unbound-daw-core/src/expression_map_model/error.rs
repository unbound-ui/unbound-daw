use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ExpressionMapError {
    #[error("unsupported expression maps schema version: {version}")]
    UnsupportedSchemaVersion { version: u32 },

    #[error("expression map preset id must not be empty")]
    EmptyPresetId,

    #[error("expression map preset name must not be empty")]
    EmptyPresetName,

    #[error("articulation group {group_id} name must not be empty")]
    EmptyGroupName { group_id: u8 },

    #[error("articulation slot {slot_id} name must not be empty")]
    EmptySlotName { slot_id: u32 },

    #[error("articulation slot {slot_id} short label must not be empty")]
    EmptySlotShortLabel { slot_id: u32 },

    #[error("articulation group id {group_id} must be less than {max_exclusive}")]
    GroupIdOutOfRange { group_id: u8, max_exclusive: usize },

    #[error("articulation group count {count} exceeds limit {max}")]
    GroupLimitExceeded { count: usize, max: usize },

    #[error("articulation group map key {key} does not match group id {field}")]
    GroupKeyMismatch { key: u8, field: u8 },

    #[error("articulation slot map key {key} does not match slot id {field}")]
    SlotKeyMismatch { key: u32, field: u32 },

    #[error("articulation slot {slot_id} references unknown group {group_id}")]
    UnknownGroupReference { slot_id: u32, group_id: u8 },

    #[error("articulation group {group_id} references unknown default slot {slot_id}")]
    UnknownDefaultSlot { group_id: u8, slot_id: u32 },

    #[error(
        "articulation group {group_id} default slot {slot_id} belongs to group {actual_group_id}"
    )]
    DefaultSlotGroupMismatch {
        group_id: u8,
        slot_id: u32,
        actual_group_id: u8,
    },

    #[error("articulation slot {slot_id} mode {mode} is disallowed by group {group_id} policy")]
    SlotModeDisallowedByGroup {
        slot_id: u32,
        group_id: u8,
        mode: &'static str,
    },

    #[error("articulation slot {slot_id} {kind} count {count} exceeds limit {max}")]
    TooManyTriggers {
        slot_id: u32,
        kind: &'static str,
        count: usize,
        max: usize,
    },

    #[error("MIDI field {field} value {value} exceeds maximum {max}")]
    InvalidMidiValue {
        field: &'static str,
        value: u8,
        max: u8,
    },

    #[error("MIDI channel {channel} exceeds maximum {max}")]
    InvalidMidiChannel { channel: u8, max: u8 },

    #[error("field {field} must be finite")]
    NonFiniteValue { field: &'static str },

    #[error("field {field} value {value} must not be negative")]
    NegativeValue { field: &'static str, value: f64 },

    #[error("field {field} value {value} is outside valid range [{min}, {max}]")]
    ValueOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },

    #[error("CC11 range floor {floor} must be less than or equal to ceil {ceil}")]
    InvalidCc11Range { floor: u8, ceil: u8 },

    #[error("preset map key '{key}' does not match preset_id '{field}'")]
    PresetKeyMismatch { key: String, field: String },

    #[error("track {track_id} references unknown preset '{preset_id}'")]
    UnknownPresetReference { track_id: u64, preset_id: String },

    #[error("track {track_id} references unknown active direction slot {slot_id}")]
    UnknownActiveDirectionSlot { track_id: u64, slot_id: u32 },

    #[error("track {track_id} active direction slot {slot_id} is not in direction mode")]
    ActiveDirectionSlotWrongMode { track_id: u64, slot_id: u32 },

    #[error(
        "track {track_id} active direction slot {slot_id} for group {group_id} belongs to group {actual_group_id}"
    )]
    ActiveDirectionSlotGroupMismatch {
        track_id: u64,
        group_id: u8,
        slot_id: u32,
        actual_group_id: u8,
    },

    #[error(
        "expression maps state checksum mismatch: expected {expected:#018x}, actual {actual:#018x}"
    )]
    ChecksumMismatch { expected: u64, actual: u64 },

    #[error("expression maps serialization failed: {reason}")]
    SerializationFailed { reason: String },
}
