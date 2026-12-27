use serde::Deserialize;
use serde_json::Value;
use unbound_daw_core::id::{PatchNodeId, ProjectRevision, TrackId};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{SampleRate, Tick, TickRange};
use unbound_daw_dsp::RenderSeed;

use crate::error::McpError;
use crate::optimizer::features::{FeatureWeights, TargetAcousticFeatures};
use crate::optimizer::{
    DEFAULT_MAX_ITERATIONS, DEFAULT_MAX_TOTAL_RENDER_SECS, DEFAULT_PATIENCE,
    DEFAULT_TARGET_DISTANCE_THRESHOLD, OptimizationApplyMode, OptimizationConfig,
};
use crate::service::McpSessionHost;
use crate::telemetry_gate::AcousticGatePolicy;
use crate::tools::parse_args;
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct AutoPatchOptimizeArgs {
    track_id: TrackId,
    #[serde(default)]
    node_ids: Option<Vec<PatchNodeId>>,
    #[serde(default)]
    param_keys: Option<Vec<String>>,
    target_features: TargetAcousticFeatures,
    #[serde(default)]
    weights: FeatureWeights,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    render_seed: u64,
    #[serde(default)]
    optimizer_seed: u64,
    start_tick: u64,
    end_tick: u64,
    #[serde(default = "default_max_iterations")]
    max_iterations: usize,
    #[serde(default = "default_max_total_render_secs")]
    max_total_render_secs: f64,
    #[serde(default = "default_target_distance_threshold")]
    target_distance_threshold: f64,
    #[serde(default = "default_patience")]
    patience: usize,
    #[serde(default)]
    policy: AcousticGatePolicy,
    #[serde(default)]
    apply_mode: OptimizationApplyMode,
    #[serde(default = "default_rollback_on_non_convergence")]
    rollback_on_non_convergence: bool,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    label: Option<String>,
}

fn default_sample_rate() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

fn default_max_iterations() -> usize {
    DEFAULT_MAX_ITERATIONS
}

fn default_max_total_render_secs() -> f64 {
    DEFAULT_MAX_TOTAL_RENDER_SECS
}

fn default_target_distance_threshold() -> f64 {
    DEFAULT_TARGET_DISTANCE_THRESHOLD
}

fn default_patience() -> usize {
    DEFAULT_PATIENCE
}

fn default_rollback_on_non_convergence() -> bool {
    true
}

pub fn auto_patch_optimize(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: AutoPatchOptimizeArgs = parse_args(arguments)?;
    let sample_rate = SampleRate::new(args.sample_rate_hz)
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid sample_rate_hz: {err}")))?;
    let tick_range = TickRange::new(Tick::new(args.start_tick), Tick::new(args.end_tick))
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid tick range: {err}")))?;
    let label = NonEmptyString::new(
        args.label
            .unwrap_or_else(|| format!("Auto patch optimize track {}", args.track_id.get())),
    )
    .map_err(|err| McpError::invalid_field("label", err.to_string()))?;

    let config = OptimizationConfig {
        track_id: args.track_id,
        node_ids: args.node_ids,
        param_keys: args.param_keys,
        target_features: args.target_features,
        weights: args.weights,
        sample_rate,
        render_seed: RenderSeed::new(args.render_seed),
        optimizer_seed: args.optimizer_seed,
        tick_range,
        max_iterations: args.max_iterations,
        max_total_render_secs: args.max_total_render_secs,
        target_distance_threshold: args.target_distance_threshold,
        patience: args.patience,
        policy: args.policy,
    };

    host.auto_patch_optimize(
        config,
        args.apply_mode,
        args.rollback_on_non_convergence,
        args.expected_revision,
        label,
    )
}
