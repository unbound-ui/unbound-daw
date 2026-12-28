pub mod batch_export;
pub mod profiler;
pub mod recovery_diag;
pub mod schema;
pub mod tools;

pub use batch_export::{
    BatchStemDeliveryReport, ExportedStemAudit, OfflineMixdownOptions, OfflineMixdownReport,
    StemExportMode, StemExportOptions, execute_batch_stem_export,
    execute_batch_stem_export_with_progress, execute_offline_mixdown,
    execute_offline_mixdown_with_progress, validate_offline_mixdown_options,
    validate_stem_export_options,
};
pub use profiler::{
    DEFAULT_BUFFER_FRAMES, DEFAULT_PROFILE_DURATION_SECS, DEFAULT_STRESS_MULTIPLIER,
    MAX_STRESS_MULTIPLIER, PerfOptimizationHint, PerfOptimizationKind, PerfProfileOptions,
    PerfStressGateOptions, PerfStressGateReport, ProjectPerfProfileReport, TrackHotspotEntry,
    percentile_us, profile_project, run_stress_gate,
};
pub use recovery_diag::{
    AutosaveAuditSummary, AutosaveSlotAudit, ProjectFileAudit, RecoveryAuditReport,
    RecoveryAuditStatus, audit_recovery,
};
pub use schema::{
    TOOL_EXPORT_MIXDOWN, TOOL_EXPORT_STEMS_DELIVERY, TOOL_PERF_PROFILE_PROJECT,
    TOOL_PERF_STRESS_GATE, TOOL_RECOVERY_AUDIT, perf_export_tool_descriptors,
};
pub use tools::{
    dispatch_perf_export_tool, export_mixdown, export_stems_delivery, perf_profile_project,
    perf_stress_gate, recovery_audit, register_tools,
};
