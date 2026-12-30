pub mod ops;
pub mod types;
pub mod validate;

pub use ops::{
    ModMatrixHistory, apply_mod_matrix_command, load_project_mod_matrix, redo_mod_matrix_record,
    store_project_mod_matrix, track_mod_matrix, undo_mod_matrix_record,
};
pub use types::{
    MAX_ENV_ATTACK_MS, MAX_ENV_FILTER_HZ, MAX_ENV_RELEASE_MS, MAX_ENV_SENSITIVITY_DB,
    MAX_LFO_RATE_HZ, MAX_MOD_ROUTE_DEPTH, MAX_PHASE_OFFSET, MAX_RANDOM_WALK_RATE_HZ,
    MAX_RANDOM_WALK_SLEW_MS, MAX_SMOOTH_MS, MAX_STEP_MOD_BIPOLAR_VALUE, MAX_STEP_MOD_STEPS,
    MAX_STEP_MOD_STEPS_U8, MAX_STEP_MOD_SWING, MAX_STEP_MOD_UNIPOLAR_VALUE, MAX_TRACK_MOD_ROUTES,
    MAX_TRACK_MOD_SOURCES, MIN_ENV_ATTACK_MS, MIN_ENV_FILTER_HZ, MIN_ENV_RELEASE_MS,
    MIN_ENV_SENSITIVITY_DB, MIN_LFO_RATE_HZ, MIN_MOD_ROUTE_DEPTH, MIN_PHASE_OFFSET,
    MIN_RANDOM_WALK_RATE_HZ, MIN_RANDOM_WALK_SLEW_MS, MIN_SMOOTH_MS, MIN_STEP_MOD_BIPOLAR_VALUE,
    MIN_STEP_MOD_STEPS, MIN_STEP_MOD_SWING, MIN_STEP_MOD_UNIPOLAR_VALUE, MOD_MATRIX_EXTENSION_KEY,
    MOD_MATRIX_SCHEMA_VERSION_V1, MOD_TELEMETRY_SLOTS, ModCurveKind, ModMatrixCommand,
    ModMatrixError, ModMatrixUndoRecord, ModPolarity, ModScope, MpeAxis, ProjectModMatrixState,
    SyncDivision, TrackModMatrixSpec, UniversalModRouteSpec, UniversalModSource,
    UniversalModSourceSpec,
};
pub use validate::{
    ensure_track_not_frozen, find_referencing_routes, validate_automation_target_exists,
    validate_finite_range, validate_mod_route, validate_mod_source_spec,
    validate_project_mod_matrix, validate_track_mod_matrix, validate_track_mod_matrix_acyclic,
};
