use serde::{Deserialize, Serialize};
use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_core::patch::ParamValue;
use unbound_daw_core::timebase::{SampleRate, TickRange};
use unbound_daw_dsp::RenderSeed;

use crate::error::McpError;
use crate::optimizer::features::{FeatureWeights, TargetAcousticFeatures};
use crate::telemetry_gate::{
    AcousticGatePolicy, AcousticGateVerdict, DetailedAcousticReport, GateVerdictStatus,
};

pub const DEFAULT_MAX_ITERATIONS: usize = 24;
pub const HARD_MAX_ITERATIONS: usize = 128;
pub const DEFAULT_TARGET_DISTANCE_THRESHOLD: f64 = 0.15;
pub const DEFAULT_PATIENCE: usize = 6;
pub const DEFAULT_MAX_TOTAL_RENDER_SECS: f64 = 120.0;
pub const DEFAULT_SINGLE_RENDER_MAX_SECS: f64 = 10.0;

pub(crate) const MIN_IMPROVEMENT: f64 = 1e-4;
pub(crate) const INITIAL_STEP_SIZE: f64 = 0.25;
pub(crate) const MIN_STEP_SIZE: f64 = 0.01;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationStopReason {
    Converged,
    BudgetExhausted,
    Stagnated,
    NoFeasibleCandidate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationApplyMode {
    #[default]
    Preview,
    Commit,
    DryRun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationStatus {
    Converged,
    AppliedBest,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptimizedParamChange {
    pub node_id: PatchNodeId,
    pub param_key: String,
    pub before: ParamValue,
    pub after: ParamValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizationTraceEntry {
    pub iteration: usize,
    pub distance: f64,
    pub best_distance_so_far: f64,
    pub gate_status: GateVerdictStatus,
    pub accepted: bool,
}

#[derive(Debug, Clone)]
pub struct OptimizationConfig {
    pub track_id: TrackId,
    pub node_ids: Option<Vec<PatchNodeId>>,
    pub param_keys: Option<Vec<String>>,
    pub target_features: TargetAcousticFeatures,
    pub weights: FeatureWeights,
    pub sample_rate: SampleRate,
    pub render_seed: RenderSeed,
    pub optimizer_seed: u64,
    pub tick_range: TickRange,
    pub max_iterations: usize,
    pub max_total_render_secs: f64,
    pub target_distance_threshold: f64,
    pub patience: usize,
    pub policy: AcousticGatePolicy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizationOutcome {
    pub stop_reason: OptimizationStopReason,
    pub evaluations: usize,
    pub optimizer_seed: u64,
    pub render_seed: u64,
    pub baseline_distance: f64,
    pub best_distance: f64,
    pub best_feasible: bool,
    pub baseline_report: DetailedAcousticReport,
    pub best_report: DetailedAcousticReport,
    pub best_verdict: AcousticGateVerdict,
    pub best_params: Vec<OptimizedParamChange>,
    pub trace: Vec<OptimizationTraceEntry>,
}

pub(crate) fn validate_config(config: &OptimizationConfig) -> Result<(), McpError> {
    config.target_features.validate()?;
    config.weights.validate()?;
    config.policy.validate()?;
    if config.max_iterations == 0 || config.max_iterations > HARD_MAX_ITERATIONS {
        return Err(McpError::invalid_field(
            "max_iterations",
            format!("max_iterations must be within 1..={HARD_MAX_ITERATIONS}"),
        ));
    }
    if !config.max_total_render_secs.is_finite() || config.max_total_render_secs <= 0.0 {
        return Err(McpError::invalid_field(
            "max_total_render_secs",
            "max_total_render_secs must be finite and greater than zero",
        ));
    }
    if !config.target_distance_threshold.is_finite() || config.target_distance_threshold < 0.0 {
        return Err(McpError::invalid_field(
            "target_distance_threshold",
            "target_distance_threshold must be finite and non-negative",
        ));
    }
    if config.patience == 0 {
        return Err(McpError::invalid_field(
            "patience",
            "patience must be at least 1",
        ));
    }
    Ok(())
}
