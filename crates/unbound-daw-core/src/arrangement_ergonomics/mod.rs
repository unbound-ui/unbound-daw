pub mod arranger_chain;
pub mod crossfade;
pub mod ripple;
pub mod types;

#[cfg(test)]
mod tests;

pub use arranger_chain::{flatten_arranger_chain, resolve_playback_position};
pub use crossfade::{
    adjust_crossfade_boundary, apply_auto_crossfades_to_project,
    apply_micro_crossfade_at_abutments, detect_project_crossfades, detect_track_crossfades,
    evaluate_crossfade_gains, sample_crossfade_curve, verify_crossfade_click_free,
};
pub use ripple::{
    apply_ripple_operation, preview_ripple_operation, redo_arrangement, restore_project_snapshot,
    snapshot_project, undo_arrangement,
};
pub use types::{
    ArrangementErgonomicsError, ArrangementHistory, ArrangementProjectSnapshot,
    ArrangementUndoRecord, ArrangerChainEntry, ArrangerChainEntryId, ArrangerChainPlan,
    ArrangerFlattenReport, ArrangerPlaybackStep, AudioCrossfadeZone, AutoCrossfadeConfig,
    ClickFreeVerificationReport, CrossfadeCurveKind, CrossfadeGainSample, CrossfadeSymmetry,
    DEFAULT_ARRANGEMENT_HISTORY_DEPTH, DEFAULT_MICRO_FADE_MS, DEFAULT_MIN_OVERLAP_MS,
    MAX_ARRANGER_REPEAT_COUNT, MAX_CENTER_BIAS, MAX_CROSSFADE_TENSION, MAX_MICRO_FADE_MS,
    MIN_ARRANGER_REPEAT_COUNT, MIN_CENTER_BIAS, MIN_CROSSFADE_TENSION, MIN_MICRO_FADE_MS,
    RippleEditConfig, RippleEditMode, RippleImpactPreview, RippleOperation,
};
