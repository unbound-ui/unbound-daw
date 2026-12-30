pub mod error;
pub mod follow_action;
pub mod model;
pub mod persistence;
pub mod quantize;
pub mod state_machine;

#[cfg(test)]
mod tests;

pub use error::SessionLauncherModelError;
pub use follow_action::{
    DeterministicFollowRng, FollowActionResolution, FollowActionSpec, FollowActionTarget,
    MAX_FOLLOW_ACTION_JUMP_DEPTH, MAX_FOLLOW_ACTION_SCENE_INDEX, resolve_follow_action_chain,
    resolve_follow_action_target, select_follow_action_branch,
};
pub use model::{
    ClipLaunchMode, LIVE_SESSION_EXTENSION_KEY, LIVE_SESSION_SCHEMA_VERSION,
    MAX_SESSION_SCENE_INDEX, MAX_SESSION_SCENES, MAX_SESSION_TRACKS, SessionClipRef,
    SessionClipSlot, SessionMatrixModel, SessionSceneSpec, SlotPlaybackState,
};
pub use persistence::{
    decode_session_matrix_json, encode_session_matrix_json, load_session_matrix_from_project,
    save_session_matrix_to_project,
};
pub use quantize::{
    DEFAULT_LEGATO_CROSSFADE_SAMPLES, LaunchQuantizeGrid, LegatoPolicy,
    MAX_LEGATO_CROSSFADE_SAMPLES, MIN_LEGATO_CROSSFADE_SAMPLES, compute_legato_phase_offset,
    next_quantized_tick, quantize_countdown_ticks,
};
pub use state_machine::{
    PendingTrackAction, SessionLauncherEvent, SessionLauncherStateMachine, TrackRuntimeState,
};
