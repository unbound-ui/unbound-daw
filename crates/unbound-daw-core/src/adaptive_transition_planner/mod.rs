pub mod bridge_splicer;
pub mod error;
pub mod export;
pub mod fade_window;
pub mod graph_audit;
pub mod scenario_runner;
pub mod sync_resolver;

#[cfg(test)]
mod tests;

pub use bridge_splicer::{
    PlannedSegmentTransition, TransitionPlanRequest, plan_horizontal_transition,
    splice_bridge_span, validate_segment_summary,
};
pub use error::TransitionPlannerError;
pub use export::{
    compute_scenario_timeline_checksum, export_scenario_timeline_csv,
    export_scenario_timeline_json, verify_scenario_timeline_checksum,
};
pub use fade_window::{
    FADE_CURVE_EQUAL_POWER_COS_SIN, FADE_CURVE_LINEAR, FADE_CURVE_LOGARITHMIC, FADE_CURVE_S_CURVE,
    PlannedFadeWindow, PlannerFadeConfig, plan_dest_fade_in_window, plan_source_fade_out_window,
    validate_fade_config,
};
pub use graph_audit::{
    GraphDiagnostic, GraphDiagnosticKind, PlannerCustomCue, PlannerRuleSummary,
    PlannerSegmentMatcher, PlannerSegmentSummary, audit_transition_graph,
};
pub use scenario_runner::{
    PlannerGraphSnapshot, PlannerStateSwitchRoute, PlannerStingerSummary, ScenarioEventAction,
    ScenarioReplayRecord, ScenarioReplayTimeline, ScenarioScriptEvent,
    run_deterministic_scenario_script,
};
pub use sync_resolver::{
    PlannerSyncPolicy, SYNC_POLICY_CUSTOM_CUE, SYNC_POLICY_ENTRY_CUE, SYNC_POLICY_EXIT_CUE,
    SYNC_POLICY_GRID_TICKS, SYNC_POLICY_IMMEDIATE, SYNC_POLICY_NEXT_BAR, SYNC_POLICY_NEXT_BEAT,
    bar_duration_ticks, beat_duration_ticks, ms_to_samples, resolve_next_sync_tick,
    samples_to_ticks, ticks_to_samples,
};
