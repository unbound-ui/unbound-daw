pub mod matrix;
pub mod serialize;
pub mod types;

#[cfg(test)]
mod tests;

pub use matrix::{
    register_intercom_port, register_partyline_group, resolve_mix_minus_feeds, set_crosspoint,
    validate_intercom_matrix,
};
pub use serialize::{
    compute_matrix_checksum, deserialize_intercom_matrix, serialize_intercom_matrix,
};
pub use types::{
    CrosspointMode, INTERCOM_MATRIX_SCHEMA_KEY, INTERCOM_MATRIX_SCHEMA_VERSION,
    IntercomEndpointKind, IntercomMatrixError, IntercomMatrixPlan, IntercomPort, KeyLatchMode,
    KeypanelAssignment, MAX_INTERCOM_PORTS, MAX_PARTYLINE_GROUPS, MatrixCrosspoint, PartylineGroup,
    ResolvedBusFeed,
};
