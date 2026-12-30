pub mod codec;
pub mod compiler;
pub mod diff;
pub mod extension;
pub mod macros;
pub mod model;

#[cfg(test)]
mod tests;

pub use codec::{
    PatchCodecError, compute_patch_checksum, deserialize_patch_json, fnv1a_64, serialize_patch_json,
};
pub use compiler::{
    CompiledCable, CompiledPatchPlan, ExecutionStage, FeedbackDomainSegment, PatchGraphError,
    compile_patch_plan, compile_patch_plan_with_constraints,
};
pub use diff::{CableChange, MacroSlotChange, ModuleChange, ParamDelta, PatchDiff, diff_patches};
pub use extension::{
    MODULAR_ISOLATED_SIBLING_KEYS, ModularExtensionDescriptor, ModularExtensionHealth,
    modular_cv_extension_descriptor, modular_cv_health_check,
};
pub use macros::{
    EvaluatedMacroTarget, MacroError, evaluate_all_macros, evaluate_macro_binding,
    evaluate_macro_curve, evaluate_macro_slot, normalize_macro_input, validate_macro_bank,
    validate_macro_binding, validate_macro_slot,
};
pub use model::{
    CableId, DEFAULT_RACK_ROW_HP, DEFAULT_RACK_ROWS, MACRO_SLOT_COUNT, MODULAR_CV_EXTENSION_KEY,
    MODULAR_PATCH_SCHEMA_VERSION_V1, MacroBinding, MacroCurve, MacroSlot, ModularPatch, ModuleId,
    ModuleInstance, PatchCable, PortDirection, PortSpec, RackLayoutConstraints, RackLayoutError,
    RackPosition, SignalDomain, default_macro_slots, load_project_modular_patch,
    store_project_modular_patch, validate_rack_layout,
};
