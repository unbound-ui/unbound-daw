pub mod arbitrator;
pub mod curve;
pub mod graph;
pub mod types;

pub use arbitrator::{arbitrate_param, detect_binding_conflicts, resolve_conflict};
pub use curve::{
    clamp_unit_f64, flush_subnormal, inverse_shape_curve, map_norm_to_output, map_norm_to_physical,
    map_output_to_f32, map_physical_to_norm, sanitize_finite, shape_curve, validate_curve,
    validate_param_range,
};
pub use graph::{
    detect_macro_cycles, validate_macro_dependency_graph, validate_macro_slot_capacity,
};
pub use types::{
    ArbitrationInput, ArbitrationOutcome, ConflictResolutionOption, CycleDetectionResult,
    MAX_BINDINGS_PER_MACRO, MAX_UNIFIED_BINDINGS, MacroDependencyEdge, MacroNodeId,
    ModulationOffset, ParamConflictKind, ParamConflictReport, ParamSourceKind, ParamTargetId,
    PhysicalDomainMode, PhysicalValueRange, SUBNORMAL_FLUSH_THRESHOLD, SourcePriority,
    TRACK_MACRO_SLOT_COUNT, UNIFIED_PARAM_MAP_SCHEMA_VERSION, UnifiedCurveKind,
    UnifiedParamBinding, UnifiedParamMapError, UnifiedParamRange,
};

#[cfg(test)]
mod tests;
