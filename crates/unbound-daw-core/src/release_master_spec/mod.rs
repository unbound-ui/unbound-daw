pub mod codec;
pub mod model;
pub mod rules;
pub mod state;
pub mod validator;

#[cfg(test)]
mod tests;

pub use codec::{decode_master_manifest, encode_master_manifest};
pub use model::{
    MasterDeliveryFormat, MasterManifestError, MasterManifestValidationReport, MasterQcFinding,
    MasterSignOffState, MasterTrackSpec, QcIssueSeverity, RELEASE_MASTER_MANIFEST_EXT_KEY,
    RELEASE_MASTER_SCHEMA_V1, ReleaseMasterManifest,
};
pub use rules::{
    FormatSpecRule, format_spec_rule, validate_isrc, validate_relative_path, validate_sha256_hex,
    validate_upc_ean,
};
pub use state::{can_transition_sign_off, transition_sign_off_state};
pub use validator::{compute_manifest_digest, sha256_hex, validate_master_manifest};
