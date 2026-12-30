use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VocalHarmonyError {
    #[error("vocal harmony serialization failed: {reason}")]
    SerializationFailed { reason: String },
    #[error("vocal harmony deserialization failed: {reason}")]
    DeserializationFailed { reason: String },
    #[error("unsupported vocal harmony schema version: {version}")]
    UnsupportedSchemaVersion { version: u32 },
    #[error("unknown vocal harmony preset: {preset_id}")]
    UnknownPreset { preset_id: String },
    #[error("invalid harmony voice slot: {slot}")]
    InvalidVoiceSlot { slot: u8 },
}
