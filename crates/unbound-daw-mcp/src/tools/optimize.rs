use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::audio_to_patch::{AudioToPatchPreviewMode, AudioToPatchSessionId};
use unbound_daw_core::id::{PatchNodeId, ProjectRevision, TrackId};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{SampleRate, Tick, TickRange};
use unbound_daw_dsp::{ReferenceWavImportConfig, RenderSeed};

use crate::error::McpError;
use crate::optimizer::features::{FeatureWeights, TargetAcousticFeatures};
use crate::optimizer::{
    AudioToPatchInputSource, AudioToPatchSessionConfig, DEFAULT_MAX_ITERATIONS,
    DEFAULT_MAX_TOTAL_RENDER_SECS, DEFAULT_PATIENCE, DEFAULT_STEP_BATCH_SIZE,
    DEFAULT_TARGET_DISTANCE_THRESHOLD, OptimizationApplyMode, OptimizationConfig,
};
use crate::protocol::{ResourceDescriptor, ToolDescriptor};
use crate::service::McpSessionHost;
use crate::telemetry_gate::AcousticGatePolicy;
use crate::tools::parse_args;
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;

pub const RESOURCE_AUDIO_TO_PATCH_SESSION: &str = "daw://audio_to_patch/session";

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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct AudioToPatchStartArgs {
    track_id: TrackId,
    #[serde(default)]
    node_ids: Option<Vec<PatchNodeId>>,
    #[serde(default)]
    param_keys: Option<Vec<String>>,
    #[serde(default)]
    reference_wav_path: Option<String>,
    #[serde(default)]
    target_features: Option<TargetAcousticFeatures>,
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
    #[serde(default = "default_rollback_on_non_convergence")]
    rollback_on_non_convergence: bool,
    #[serde(default = "default_run_immediately")]
    run_immediately: bool,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct AudioToPatchStepArgs {
    #[serde(default)]
    session_id: Option<AudioToPatchSessionId>,
    #[serde(default = "default_step_batch_size")]
    max_steps: usize,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AudioToPatchStatusArgs {
    #[serde(default)]
    session_id: Option<AudioToPatchSessionId>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct AudioToPatchPreviewArgs {
    #[serde(default)]
    session_id: Option<AudioToPatchSessionId>,
    preview_mode: AudioToPatchPreviewMode,
    #[serde(default)]
    candidate_index: Option<usize>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AudioToPatchApplyArgs {
    #[serde(default)]
    session_id: Option<AudioToPatchSessionId>,
    #[serde(default)]
    candidate_index: Option<usize>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    label: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AudioToPatchRollbackArgs {
    #[serde(default)]
    session_id: Option<AudioToPatchSessionId>,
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

fn default_run_immediately() -> bool {
    true
}

fn default_step_batch_size() -> usize {
    DEFAULT_STEP_BATCH_SIZE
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

pub fn audio_to_patch_start(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: AudioToPatchStartArgs = parse_args(arguments)?;
    let input_source = match (args.reference_wav_path, args.target_features) {
        (Some(path), None) => {
            if path.trim().is_empty() {
                return Err(McpError::invalid_field(
                    "reference_wav_path",
                    "reference_wav_path must not be empty",
                ));
            }
            AudioToPatchInputSource::ReferenceWavPath {
                path: PathBuf::from(path),
                import_config: ReferenceWavImportConfig::default(),
            }
        }
        (None, Some(target_features)) => AudioToPatchInputSource::TargetFeatures(target_features),
        (Some(_), Some(_)) => {
            return Err(McpError::invalid_params(
                "reference_wav_path and target_features are mutually exclusive",
            ));
        }
        (None, None) => {
            return Err(McpError::invalid_params(
                "exactly one of reference_wav_path or target_features must be provided",
            ));
        }
    };

    let sample_rate = SampleRate::new(args.sample_rate_hz)
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid sample_rate_hz: {err}")))?;
    let tick_range = TickRange::new(Tick::new(args.start_tick), Tick::new(args.end_tick))
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid tick range: {err}")))?;
    if let Some(ref raw_label) = args.label {
        NonEmptyString::new(raw_label.clone())
            .map_err(|err| McpError::invalid_field("label", err.to_string()))?;
    }

    let config = AudioToPatchSessionConfig {
        track_id: args.track_id,
        node_ids: args.node_ids,
        param_keys: args.param_keys,
        input_source,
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
        rollback_on_non_convergence: args.rollback_on_non_convergence,
    };

    let snapshot =
        host.audio_to_patch_start(config, args.run_immediately, args.expected_revision)?;
    serde_json::to_value(snapshot).map_err(McpError::Serde)
}

pub fn audio_to_patch_step(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: AudioToPatchStepArgs = parse_args(arguments)?;
    let snapshot = host.audio_to_patch_step(args.session_id, args.max_steps)?;
    serde_json::to_value(snapshot).map_err(McpError::Serde)
}

pub fn audio_to_patch_status(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: AudioToPatchStatusArgs = parse_args(arguments)?;
    let snapshot = host.audio_to_patch_status(args.session_id)?;
    Ok(json!({
        "available": snapshot.is_some(),
        "session": snapshot,
    }))
}

pub fn audio_to_patch_preview(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: AudioToPatchPreviewArgs = parse_args(arguments)?;
    host.audio_to_patch_preview(args.session_id, args.preview_mode, args.candidate_index)
}

pub fn audio_to_patch_apply(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: AudioToPatchApplyArgs = parse_args(arguments)?;
    let label = match args.label {
        Some(raw) => Some(
            NonEmptyString::new(raw)
                .map_err(|err| McpError::invalid_field("label", err.to_string()))?,
        ),
        None => None,
    };
    host.audio_to_patch_apply(
        args.session_id,
        args.candidate_index,
        args.expected_revision,
        label,
    )
}

pub fn audio_to_patch_rollback(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: AudioToPatchRollbackArgs = parse_args(arguments)?;
    let label = match args.label {
        Some(raw) => Some(
            NonEmptyString::new(raw)
                .map_err(|err| McpError::invalid_field("label", err.to_string()))?,
        ),
        None => None,
    };
    host.audio_to_patch_rollback(args.session_id, args.expected_revision, label)
}

pub fn audio_to_patch_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: "daw_audio_to_patch_start".to_string(),
            description: "Start a bounded Audio-to-Patch optimization session from a reference WAV file or target acoustic features.".to_string(),
            input_schema: json!({
                "type": "object",
                "required": ["track_id", "start_tick", "end_tick"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "node_ids": { "type": "array", "items": { "type": "integer", "minimum": 1 } },
                    "param_keys": { "type": "array", "items": { "type": "string" } },
                    "reference_wav_path": { "type": "string" },
                    "target_features": { "type": "object" },
                    "weights": { "type": "object" },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 },
                    "render_seed": { "type": "integer", "minimum": 0 },
                    "optimizer_seed": { "type": "integer", "minimum": 0 },
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "max_iterations": { "type": "integer", "minimum": 1, "maximum": 128 },
                    "max_total_render_secs": { "type": "number", "exclusiveMinimum": 0 },
                    "target_distance_threshold": { "type": "number", "minimum": 0 },
                    "patience": { "type": "integer", "minimum": 1 },
                    "policy": { "type": "object" },
                    "rollback_on_non_convergence": { "type": "boolean" },
                    "run_immediately": { "type": "boolean" },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "label": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        ToolDescriptor {
            name: "daw_audio_to_patch_step".to_string(),
            description: "Advance an active Audio-to-Patch optimization session by up to max_steps bounded iterations.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "session_id": { "type": "integer", "minimum": 1 },
                    "max_steps": { "type": "integer", "minimum": 1, "maximum": 32 }
                },
                "additionalProperties": false
            }),
        },
        ToolDescriptor {
            name: "daw_audio_to_patch_status".to_string(),
            description: "Query the current or latest Audio-to-Patch session snapshot without side effects.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "session_id": { "type": "integer", "minimum": 1 }
                },
                "additionalProperties": false
            }),
        },
        ToolDescriptor {
            name: "daw_audio_to_patch_preview".to_string(),
            description: "Switch Audio-to-Patch A/B/Reference preview mode or selected candidate index.".to_string(),
            input_schema: json!({
                "type": "object",
                "required": ["preview_mode"],
                "properties": {
                    "session_id": { "type": "integer", "minimum": 1 },
                    "preview_mode": {
                        "type": "string",
                        "enum": ["original_patch", "candidate_patch", "reference_audio"]
                    },
                    "candidate_index": { "type": "integer", "minimum": 0, "maximum": 2 }
                },
                "additionalProperties": false
            }),
        },
        ToolDescriptor {
            name: "daw_audio_to_patch_apply".to_string(),
            description: "Atomically apply the selected feasible Audio-to-Patch candidate with optimistic concurrency verification.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "session_id": { "type": "integer", "minimum": 1 },
                    "candidate_index": { "type": "integer", "minimum": 0, "maximum": 2 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "label": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        ToolDescriptor {
            name: "daw_audio_to_patch_rollback".to_string(),
            description: "Discard an uncommitted Audio-to-Patch session with zero pollution or roll back an applied session to its base revision.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "session_id": { "type": "integer", "minimum": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "label": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
    ]
}

pub fn audio_to_patch_session_resource_descriptor() -> ResourceDescriptor {
    ResourceDescriptor {
        uri: RESOURCE_AUDIO_TO_PATCH_SESSION.to_string(),
        name: "Audio-to-Patch Session".to_string(),
        description: "Current or latest Audio-to-Patch optimization session snapshot, progress, Top-3 candidates, and diff overlay.".to_string(),
        mime_type: "application/json".to_string(),
    }
}
