pub mod codec;
pub mod error;
pub mod history;
pub mod matrix;
pub mod model;

#[cfg(test)]
mod tests;

pub use codec::{decode_matrix_state, encode_matrix_state};
pub use error::MidSideMatrixError;
pub use history::{
    copy_slot_a_to_b, redo_matrix_edit, remove_band, remove_route, rollback_to_snapshot,
    swap_ab_slots, switch_audition_slot, undo_matrix_edit, upsert_band, upsert_route,
};
pub use matrix::{
    active_bands, active_routes, any_band_solo_active, band_effective_gains,
    canonical_state_digest_bytes, compute_state_fnv1a64, db_to_linear, decode_ms,
    default_four_band_configs, default_four_band_matrix, default_stem_routes, encode_ms,
    fnv1a_64_bytes, process_band_ms_sample, route_effective_gain, route_matrix_for_lane,
    sanitize_sample, validate_band_config, validate_bands, validate_matrix_state,
    validate_route_rule, validate_routes,
};
pub use model::{
    AuditionSlot, DEFAULT_BAND_COUNT, MAX_BAND_COUNT, MAX_FREQ_HZ, MAX_GAIN_DB, MAX_PAN,
    MAX_PHASE_OFFSET_DEG, MAX_ROUTING_SNAPSHOTS, MAX_STEM_ROUTES, MAX_STEREO_WIDTH,
    MID_SIDE_BAND_MATRIX_EXTRA_FIELD_KEY, MID_SIDE_BAND_MATRIX_SCHEMA_VERSION, MIN_FREQ_HZ,
    MIN_GAIN_DB, MIN_PAN, MIN_PHASE_OFFSET_DEG, MIN_STEREO_WIDTH, MatrixBandConfig, MatrixSnapshot,
    MidSideBandMatrixState, MsChannel, RouteDestination, StemLane, StemRouteRule, UI_COPY_CATALOG,
};
