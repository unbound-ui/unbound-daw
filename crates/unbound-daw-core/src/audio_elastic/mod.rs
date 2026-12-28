pub mod baseline;
pub mod ops;
pub mod types;
pub mod validate;

pub use baseline::{
    M2_AUDIO_ELASTIC_BASELINE_SCENARIO_ID, M2ElasticBaselineSummary, M2ElasticVisualBaseline,
    build_m2_audio_elastic_baseline,
};
pub use ops::{
    AudioElasticHistory, apply_audio_elastic_command, clip_elastic_state,
    load_project_audio_elastic, redo_audio_elastic_record, store_project_audio_elastic,
    undo_audio_elastic_record,
};
pub use types::{
    AUDIO_ELASTIC_EXTENSION_KEY, AudioElasticCommand, AudioElasticError, AudioElasticUndoRecord,
    ClipElasticState, ClipFadeEnvelope, ClipFadeMirror, CrossfadeOverlap, FadeCurvature,
    MAX_ELASTIC_STRETCH_RATIO, MAX_FADE_CURVATURE, MAX_TRANSIENT_CONFIDENCE,
    MIN_ELASTIC_STRETCH_RATIO, MIN_FADE_CURVATURE, MIN_TRANSIENT_CONFIDENCE,
    ProjectAudioElasticState, TransientMarker, WarpMarker, WarpMarkerId,
};
pub use validate::{
    ensure_track_not_frozen, find_clip_with_track, validate_clip_fade_envelope,
    validate_crossfade_overlap, validate_project_audio_elastic, validate_transients,
    validate_warp_markers,
};
