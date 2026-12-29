pub mod ops;
pub mod recorder;
pub mod types;

pub use ops::{
    apply_comping_command, compute_seams, load_project_comping, redo_comping_record,
    store_project_comping, swipe_select_on_group, undo_comping_record, validate_project_comping,
    validate_take_lane_group,
};
pub use recorder::{CycleRecordingInput, CycleTakeRecorder};
pub use types::{
    COMPING_SCHEMA_VERSION_V1, CompRegion, CompingCommand, CompingError, CompingHistory,
    CompingUndoRecord, DEFAULT_MICRO_CROSSFADE_MS, FlattenCompResult, FlattenedCompClip,
    MAX_MICRO_CROSSFADE_MS, MAX_TAKE_RATING, MIN_MICRO_CROSSFADE_MS,
    MULTI_TAKE_COMPING_EXTENSION_KEY, MicroCrossfadeSeam, ProjectCompingState, TakeLane,
    TakeLaneGroup, TakeLaneGroupId, TakeLaneId, TakeMediaRef,
};
