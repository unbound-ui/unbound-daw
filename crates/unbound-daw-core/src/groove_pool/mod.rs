pub mod ops;
pub mod presets;
pub mod types;
pub mod validate;

pub use ops::{
    GroovePoolHistory, apply_groove_pool_command, clip_groove_binding, load_project_groove_pool,
    redo_groove_pool_record, resolve_clip_groove_template, store_project_groove_pool,
    undo_groove_pool_record,
};
pub use presets::{
    FACTORY_GROOVE_COUNT, factory_groove_by_id, factory_groove_presets, groove_pool_with_factory,
};
pub use types::{
    GROOVE_POOL_EXTENSION_KEY, GrooveBinding, GrooveGrid, GrooveId, GroovePoint, GroovePoolCommand,
    GroovePoolError, GroovePoolState, GroovePoolUndoRecord, GrooveSourceKind, GrooveTemplate,
    MAX_DURATION_SCALE, MAX_GROOVE_ID_LEN, MAX_GROOVE_NAME_LEN, MAX_GROOVE_STEPS,
    MAX_HUMANIZE_TIMING_TICKS, MAX_HUMANIZE_VELOCITY, MAX_TIMING_OFFSET_TICKS, MAX_VELOCITY_SCALE,
    MIN_DURATION_SCALE, MIN_GROOVE_STEPS, MIN_VELOCITY_SCALE,
};
pub use validate::{
    ensure_track_not_frozen, find_midi_clip_with_track, validate_groove_binding,
    validate_groove_point, validate_groove_pool_state, validate_groove_template,
};
