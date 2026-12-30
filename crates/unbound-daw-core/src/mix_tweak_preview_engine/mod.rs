pub mod error;
pub mod model;
pub mod patch;
pub mod persistence;
pub mod stack;

#[cfg(test)]
mod tests;

pub use error::TweakRollbackError;
pub use model::{
    AuditionSlot, MAX_PATCH_ENTRIES, MAX_ROLLBACK_SNAPSHOTS, MIX_TWEAK_ROLLBACK_SCHEMA_VERSION,
    MIX_TWEAK_ROLLBACK_STORAGE_KEY, MixRollbackSnapshot, ParamAddress, ParamDiffRow,
    ParamPatchEntry, RollbackHistoryState, TweakPatchDraft,
};
pub use patch::{
    canonical_param_key, compute_param_diff_rows, preview_params_for_slot, switch_audition_slot,
    toggle_draft_entry_with_deps, validate_draft,
};
pub use persistence::{decode_rollback_state_json, encode_rollback_state_json};
pub use stack::{commit_draft_atomic, rollback_to_snapshot};
