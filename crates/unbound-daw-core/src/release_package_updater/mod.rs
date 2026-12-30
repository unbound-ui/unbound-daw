pub mod delta_patch;
pub mod ed25519_verify;
pub mod error;
pub mod manifest;
pub mod persistence;
pub mod state_machine;

#[cfg(test)]
mod tests;

pub use delta_patch::{DeltaPatchOp, DeltaPatchPlan, build_delta_patch_plan};
pub use ed25519_verify::{
    decode_signature_hex, sha512, verify_ed25519_signature, verify_manifest_signature,
};
pub use error::UpdaterError;
pub use manifest::{
    FileDigestEntry, MAX_ROLLBACK_SLOTS, PlatformTarget, RELEASE_PACKAGE_SCHEMA_KEY,
    RELEASE_PACKAGE_SCHEMA_VERSION, ReleaseBundleManifest, ReleaseChannel, TrustedKeyRing,
    canonical_manifest_signing_bytes, is_valid_sha256_hex, validate_manifest_structure,
    validate_relative_path,
};
pub use persistence::{
    decode_updater_snapshot_json, encode_updater_snapshot_json, load_release_package_updater,
    remove_release_package_updater, save_release_package_updater,
};
pub use state_machine::{
    RollbackSlot, UpdateState, UpdaterEvent, UpdaterStateSnapshot, advance_update_state,
};
