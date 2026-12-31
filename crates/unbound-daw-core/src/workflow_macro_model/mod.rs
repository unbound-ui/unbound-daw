pub mod error;
pub mod model;
pub mod persistence;
pub mod validation;

pub use error::WorkflowMacroError;
pub use model::{
    CALL_MACRO_COMMAND_PREFIX, MAX_CALL_DEPTH, MAX_DESC_LEN, MAX_GUARDS_PER_MACRO, MAX_ID_LEN,
    MAX_LABEL_LEN, MAX_MACROS_PER_LIBRARY, MAX_NAME_LEN, MAX_PARAM_TEXT_LEN, MAX_PARAMS_PER_STEP,
    MAX_STEPS_PER_MACRO, MAX_UNDO_HISTORY, MacroGuard, MacroId, MacroParamValue, MacroScope,
    MacroStep, WORKFLOW_MACRO_SCHEMA_VERSION, WORKFLOW_MACRO_STORAGE_KEY, WorkflowMacro,
    WorkflowMacroLibrary,
};
pub use persistence::{
    compute_library_digest_hex, compute_macro_digest_hex, fnv1a64_hex, from_json,
    from_storage_envelope, to_json, to_storage_envelope,
};
pub use validation::{topological_step_order, validate_library, validate_macro, validate_macro_id};

#[cfg(test)]
mod tests;
