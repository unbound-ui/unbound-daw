use thiserror::Error;

use crate::id::TrackId;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SessionLauncherModelError {
    #[error("unsupported live session schema version: {version}")]
    UnsupportedSchemaVersion { version: u32 },
    #[error("global quantize grid cannot be set to Global")]
    InvalidGlobalQuantize,
    #[error("tick arithmetic overflow")]
    TickOverflow,
    #[error("loop length must be greater than zero")]
    ZeroLoopLength,
    #[error("track capacity exceeded: {count} > {max}")]
    TrackLimitExceeded { count: usize, max: usize },
    #[error("scene capacity exceeded: {count} > {max}")]
    SceneLimitExceeded { count: usize, max: usize },
    #[error("scene index {scene_index} out of range (max {max_index})")]
    SceneIndexOutOfRange { scene_index: u16, max_index: u16 },
    #[error("scene name cannot be empty for scene {scene_index}")]
    EmptySceneName { scene_index: u16 },
    #[error("scene map key {key} does not match spec scene_index {field}")]
    SceneKeyMismatch { key: u16, field: u16 },
    #[error("slot references unknown track {track_id:?}")]
    UnknownTrack { track_id: TrackId },
    #[error("slot references unknown scene {scene_index}")]
    UnknownScene { scene_index: u16 },
    #[error("slot track key {key:?} does not match slot track_id {field:?}")]
    SlotTrackKeyMismatch { key: TrackId, field: TrackId },
    #[error("slot scene key {key} does not match slot scene_index {field}")]
    SlotSceneKeyMismatch { key: u16, field: u16 },
    #[error("legato crossfade samples {samples} out of range [{min}, {max}]")]
    InvalidLegatoCrossfadeSamples { samples: u32, min: u32, max: u32 },
    #[error("follow action chance {chance} exceeds 100 percent")]
    InvalidFollowActionChance { chance: u8 },
    #[error("enabled follow action must have non-zero bars or beats duration")]
    ZeroFollowActionDuration,
    #[error("follow action jump target scene {scene_index} out of range (max {max_index})")]
    FollowActionJumpOutOfRange { scene_index: u16, max_index: u16 },
    #[error("color index {color_index} exceeds maximum {max_index}")]
    InvalidColorIndex { color_index: u8, max_index: u8 },
    #[error("serialization failed: {reason}")]
    SerializationFailed { reason: String },
    #[error("checksum mismatch: expected {expected:#018x}, actual {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
}
