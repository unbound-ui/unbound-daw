pub mod conflict;
pub mod persistence;
pub mod presets;
pub mod types;

#[cfg(test)]
mod tests;

pub use conflict::{
    KeymapMatrix, MatrixAuditReport, PresetSwitchReport, RebindOutcome,
    check_reserved_accessibility_key,
};
pub use persistence::{
    KeymapMatrixPatchDocument, MatrixLoadOutcome, MatrixLoadStatus, build_patch_document,
    compute_patch_checksum, decode_matrix_patch_json_strict,
    decode_matrix_patch_json_with_fallback, encode_matrix_patch_json,
    load_matrix_file_with_fallback, save_matrix_atomic,
};
pub use presets::build_preset_matrix;
pub use types::{
    ConflictKind, ConflictResolutionStrategy, ConflictSeverity, DeltaOverrideAction,
    KEYMAP_MATRIX_SCHEMA_VERSION, KeymapMatrixError, MatrixBindingEntry, MatrixCommandId,
    MatrixConflict, MatrixKeyChord, MatrixKeyCode, MatrixModifiers, MatrixPresetId, MatrixScope,
    ReservedKeyKind,
};
