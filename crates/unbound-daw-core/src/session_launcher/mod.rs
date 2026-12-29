pub mod engine;
pub mod error;
pub mod persistence;
pub mod quantize;
pub mod recorder;
pub mod transaction;
pub mod types;

pub use engine::{
    SessionEvent, advance_to_tick, next_deterministic_u64, queue_launch_slot, queue_stop_track,
    stop_all_clips, trigger_scene,
};
pub use error::SessionLauncherError;
pub use persistence::{load_session_document, save_session_document, validate_session_document};
pub use quantize::{
    next_quantize_boundary_tick, resolve_launch_quantize, strictly_next_quantize_boundary_tick,
};
pub use recorder::{
    ArrangementCommitReceipt, ArrangementWritePlan, PlannedAudioClip, PlannedMidiClip,
    PlannedMidiNote, RecordedPerformanceSegment, SessionToArrangementRecorder, apply_write_plan,
    revert_write_plan,
};
pub use transaction::{SessionCommand, SessionCommitOutcome, SessionHistory, SessionTransaction};
pub use types::{
    ClipSlot, DEFAULT_PRNG_SEED, FollowAction, FollowActionConfig, FollowActionDuration,
    LaunchQuantize, MAX_SCENE_BPM, MAX_SCENE_COLOR_INDEX, MIN_SCENE_BPM, QueuedTrackAction,
    SESSION_LAUNCHER_EXTENSION_KEY, SESSION_LAUNCHER_SCHEMA_VERSION_V1, SceneId, SessionDocument,
    SessionScene, SlotClipRef, SlotClipSource, SlotKey, SlotPlayState, TrackLaunchState,
};
