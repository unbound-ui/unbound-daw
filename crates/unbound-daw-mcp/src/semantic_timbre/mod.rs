pub mod descriptors;
pub mod lexicon;
pub mod macro_transform;
pub mod tools;
pub mod verify;

pub use descriptors::{
    AuditionMetrics, AuditionOptions, BottleneckHint, DEFAULT_AUDITION_DURATION_TICKS,
    DEFAULT_MAX_AUDITION_SECS, NodeWhiteboxSummary, SemanticDimensions, SemanticTimbreDescription,
    extract_track_semantic_description,
};
pub use lexicon::{
    ConflictPairSpec, ConflictPolicy, DEFAULT_MACRO_INTENSITY, MAX_MACRO_INTENSITY,
    MIN_MACRO_INTENSITY, ResolvedInstructionSet, ResolvedStyleInstruction, StyleConflictRecord,
    StyleInstructionInput, StyleMacroId, StyleMacroSpec, all_conflict_pairs,
    all_style_macro_specs, parse_and_resolve_instructions, resolve_style_macro,
    supported_semantic_node_kinds,
};
pub use macro_transform::{
    MacroTransformPlan, NodeDiagnostic, ParamChangeDetail, apply_plan_to_project_clone,
    build_commands_from_plan, plan_style_macro_transform,
};
pub use tools::{
    semantic_timbre_tool_descriptors, timbre_apply_style_macro, timbre_describe_semantic,
    timbre_list_style_macros,
};
pub use verify::{
    AcousticVerificationReport, DEFAULT_MAX_TRUE_PEAK_DBTP, TargetDimensionCheck,
    VerifiedPlanOutcome, verify_and_converge_style_plan,
};
