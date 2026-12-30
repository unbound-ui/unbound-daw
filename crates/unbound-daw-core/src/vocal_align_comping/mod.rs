pub mod align_model;
pub mod clean_segments;
pub mod comping_model;
pub mod persistence;
pub mod transaction;
pub mod types;

#[cfg(test)]
mod tests;

pub use align_model::validate_warp_anchors;
pub use clean_segments::{
    effective_clean_gain_linear, set_clean_segment_gain, summarize_clean_segment_counts,
    upsert_clean_segment, validate_clean_segment, validate_clean_segments,
};
pub use comping_model::{
    apply_move_swipe_boundary, apply_quick_swipe_select, apply_swipe_to_region_list,
    move_boundary_in_region_list, recompute_clamped_crossfades, validate_swipe_regions,
};
pub use persistence::{
    VocalWorkbenchEnvelopeV1, decode_vocal_workbench_json, encode_vocal_workbench_json,
    load_from_extra_fields, load_project_vocal_workbench, remove_from_extra_fields,
    store_in_extra_fields, store_project_vocal_workbench, validate_workbench_group,
    validate_workbench_state,
};
pub use transaction::VocalWorkbenchHistory;
pub use types::{
    DEFAULT_BREATH_GAIN_DB, DEFAULT_CROSSFADE_MS, DEFAULT_HISTORY_CAPACITY, DEFAULT_MAX_WARP_MS,
    DEFAULT_SIBILANCE_GAIN_DB, MAX_CLEAN_GAIN_DB, MAX_CROSSFADE_MS, MAX_FORMANT_PRESERVE,
    MAX_MAX_WARP_MS, MAX_SAMPLE_RATE_HZ, MAX_TIGHTNESS, MIN_CLEAN_GAIN_DB, MIN_CROSSFADE_MS,
    MIN_FORMANT_PRESERVE, MIN_MAX_WARP_MS, MIN_SAMPLE_RATE_HZ, MIN_TIGHTNESS, QuickSwipeRegion,
    VOCAL_ALIGN_COMPING_EXT_KEY, VOCAL_ALIGN_COMPING_SCHEMA_VERSION, VocalAlignCompGroup,
    VocalAlignTrackConfig, VocalAuditionMode, VocalCleanSegmentOverride, VocalGroupId,
    VocalSegmentId, VocalSegmentKind, VocalTakeLane, VocalWorkbenchCommand, VocalWorkbenchError,
    VocalWorkbenchState, WarpAnchorPoint, crossfade_ms_to_frames, validate_finite_in_range,
};
