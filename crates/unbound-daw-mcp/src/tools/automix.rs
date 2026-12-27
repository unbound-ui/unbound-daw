use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::automix::{AutoMixTarget, AutoMixTrackRole};
use unbound_daw_core::id::{AutoMixSessionId, ProjectRevision, TrackId};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{SampleRate, Tick, TickRange};
use unbound_daw_dsp::RenderSeed;

use crate::automix::{
    AutoMixSessionConfig, AutoMixSpaceOptions, DEFAULT_AUTOMIX_MAX_ITERATIONS,
    DEFAULT_AUTOMIX_MAX_TOTAL_RENDER_SECS, DEFAULT_AUTOMIX_PATIENCE,
    DEFAULT_AUTOMIX_STEP_BATCH_SIZE, DEFAULT_AUTOMIX_TARGET_LOSS_THRESHOLD,
};
use crate::error::McpError;
use crate::service::McpSessionHost;
use crate::telemetry_gate::AcousticGatePolicy;
use crate::tools::parse_args;
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct AutoMixStartArgs {
    #[serde(default)]
    target: AutoMixTarget,
    #[serde(default)]
    track_ids: Option<Vec<TrackId>>,
    #[serde(default)]
    locked_track_ids: Vec<TrackId>,
    #[serde(default)]
    track_roles: BTreeMap<TrackId, AutoMixTrackRole>,
    #[serde(default)]
    allow_pan_adjust: bool,
    #[serde(default = "default_true")]
    allow_eq_adjust: bool,
    #[serde(default = "default_true")]
    allow_send_adjust: bool,
    #[serde(default = "default_true")]
    allow_master_fx_adjust: bool,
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
    #[serde(default = "default_target_loss_threshold")]
    target_loss_threshold: f64,
    #[serde(default = "default_patience")]
    patience: usize,
    #[serde(default)]
    policy: AcousticGatePolicy,
    #[serde(default = "default_true")]
    rollback_on_non_convergence: bool,
    #[serde(default = "default_true")]
    run_immediately: bool,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct AutoMixStepArgs {
    #[serde(default)]
    session_id: Option<AutoMixSessionId>,
    #[serde(default = "default_step_batch_size")]
    max_steps: usize,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AutoMixStatusArgs {
    #[serde(default)]
    session_id: Option<AutoMixSessionId>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct AutoMixPreviewArgs {
    #[serde(default)]
    session_id: Option<AutoMixSessionId>,
    slot: PreviewSlot,
    #[serde(default)]
    candidate_index: Option<usize>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AutoMixApplyArgs {
    #[serde(default)]
    session_id: Option<AutoMixSessionId>,
    #[serde(default)]
    candidate_index: Option<usize>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    label: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AutoMixRollbackArgs {
    #[serde(default)]
    session_id: Option<AutoMixSessionId>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    label: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_sample_rate() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

fn default_max_iterations() -> usize {
    DEFAULT_AUTOMIX_MAX_ITERATIONS
}

fn default_max_total_render_secs() -> f64 {
    DEFAULT_AUTOMIX_MAX_TOTAL_RENDER_SECS
}

fn default_target_loss_threshold() -> f64 {
    DEFAULT_AUTOMIX_TARGET_LOSS_THRESHOLD
}

fn default_patience() -> usize {
    DEFAULT_AUTOMIX_PATIENCE
}

fn default_step_batch_size() -> usize {
    DEFAULT_AUTOMIX_STEP_BATCH_SIZE
}

pub fn automix_start(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let mut args: AutoMixStartArgs = parse_args(arguments)?;
    for (track_id, role) in args.track_roles {
        args.target.track_roles.insert(track_id, role);
    }
    let sample_rate = SampleRate::new(args.sample_rate_hz)
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid sample_rate_hz: {err}")))?;
    let tick_range = TickRange::new(Tick::new(args.start_tick), Tick::new(args.end_tick))
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid tick range: {err}")))?;
    if let Some(ref raw_label) = args.label {
        NonEmptyString::new(raw_label.clone())
            .map_err(|err| McpError::invalid_field("label", err.to_string()))?;
    }

    let config = AutoMixSessionConfig {
        target: args.target,
        track_ids: args.track_ids,
        locked_track_ids: args.locked_track_ids,
        options: AutoMixSpaceOptions {
            allow_pan_adjust: args.allow_pan_adjust,
            allow_eq_adjust: args.allow_eq_adjust,
            allow_send_adjust: args.allow_send_adjust,
            allow_master_fx_adjust: args.allow_master_fx_adjust,
        },
        sample_rate,
        render_seed: RenderSeed::new(args.render_seed),
        optimizer_seed: args.optimizer_seed,
        tick_range,
        max_iterations: args.max_iterations,
        max_total_render_secs: args.max_total_render_secs,
        target_loss_threshold: args.target_loss_threshold,
        patience: args.patience,
        policy: args.policy,
        rollback_on_non_convergence: args.rollback_on_non_convergence,
    };

    let snapshot = host.automix_start(config, args.run_immediately, args.expected_revision)?;
    serde_json::to_value(snapshot).map_err(McpError::Serde)
}

pub fn automix_step(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: AutoMixStepArgs = parse_args(arguments)?;
    let snapshot = host.automix_step(args.session_id, args.max_steps)?;
    serde_json::to_value(snapshot).map_err(McpError::Serde)
}

pub fn automix_status(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: AutoMixStatusArgs = parse_args(arguments)?;
    let snapshot = host.automix_status(args.session_id)?;
    Ok(json!({
        "available": snapshot.is_some(),
        "session": snapshot,
    }))
}

pub fn automix_preview(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: AutoMixPreviewArgs = parse_args(arguments)?;
    host.automix_preview(args.session_id, args.slot, args.candidate_index)
}

pub fn automix_apply(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: AutoMixApplyArgs = parse_args(arguments)?;
    let label = match args.label {
        Some(raw) => Some(
            NonEmptyString::new(raw)
                .map_err(|err| McpError::invalid_field("label", err.to_string()))?,
        ),
        None => None,
    };
    host.automix_apply(
        args.session_id,
        args.candidate_index,
        args.expected_revision,
        label,
    )
}

pub fn automix_rollback(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: AutoMixRollbackArgs = parse_args(arguments)?;
    let label = match args.label {
        Some(raw) => Some(
            NonEmptyString::new(raw)
                .map_err(|err| McpError::invalid_field("label", err.to_string()))?,
        ),
        None => None,
    };
    host.automix_rollback(args.session_id, args.expected_revision, label)
}
