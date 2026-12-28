use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::audio_clip::{
    MAX_AUDIO_ASSET_SAMPLE_RATE_HZ, MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
};
use unbound_daw_core::freeze::BounceTargetMode;
use unbound_daw_core::id::{ProjectRevision, TrackId};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::RenderSeed;

use crate::error::McpError;
use crate::protocol::ToolDescriptor;
use crate::protocol::schema::gate_policy_schema;
use crate::service::McpSessionHost;
use crate::service::freeze_adapter::{
    DEFAULT_CPU_SAVING_THRESHOLD, DEFAULT_FREEZE_TAIL_SECONDS, MAX_FREEZE_TAIL_SECONDS,
    MAX_NORMALIZE_PEAK_DBFS, MIN_NORMALIZE_PEAK_DBFS,
};
use crate::service::freeze_service::{
    AnalyzeTrackStemsRequest, BounceInPlaceRequest, FreezeTrackRequest, UnfreezeTrackRequest,
};
use crate::telemetry_gate::{AcousticGatePolicy, DEFAULT_MAX_RENDER_DURATION_SECS};
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;
use crate::tools::{ExecutionMode, parse_args};

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct TickRangeArg {
    start_tick: u64,
    end_tick: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct FreezeTrackArgs {
    track_id: TrackId,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default = "default_tail_seconds")]
    tail_seconds: f32,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    mode: ExecutionMode,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    policy: AcousticGatePolicy,
    #[serde(default)]
    enforce_acoustic_gate: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnfreezeTrackArgs {
    track_id: TrackId,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
    #[serde(default)]
    label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct BounceInPlaceArgs {
    track_id: TrackId,
    target_mode: BounceTargetMode,
    #[serde(default)]
    range_ticks: Option<TickRangeArg>,
    #[serde(default = "default_tail_seconds")]
    tail_seconds: f32,
    #[serde(default)]
    normalize_peak_dbfs: Option<f32>,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    policy: AcousticGatePolicy,
    #[serde(default)]
    enforce_acoustic_gate: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnalyzeTrackStemsArgs {
    #[serde(default)]
    track_ids: Option<Vec<TrackId>>,
    #[serde(default)]
    mode: ExecutionMode,
    #[serde(default)]
    range_ticks: Option<TickRangeArg>,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    max_duration_secs: Option<f64>,
    #[serde(default = "default_cpu_saving_threshold")]
    cpu_saving_threshold: f32,
}

fn default_sample_rate() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

fn default_tail_seconds() -> f32 {
    DEFAULT_FREEZE_TAIL_SECONDS
}

fn default_cpu_saving_threshold() -> f32 {
    DEFAULT_CPU_SAVING_THRESHOLD
}

fn parse_asset_sample_rate(sample_rate_hz: u32) -> Result<SampleRate, McpError> {
    if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(McpError::invalid_field(
            "sample_rate_hz",
            format!(
                "sample_rate_hz must be in {MIN_AUDIO_ASSET_SAMPLE_RATE_HZ}..={MAX_AUDIO_ASSET_SAMPLE_RATE_HZ}"
            ),
        ));
    }
    SampleRate::new(sample_rate_hz)
        .map_err(|err| McpError::invalid_field("sample_rate_hz", err.to_string()))
}

fn parse_tail_seconds(tail_seconds: f32) -> Result<f32, McpError> {
    if !tail_seconds.is_finite() || !(0.0..=MAX_FREEZE_TAIL_SECONDS).contains(&tail_seconds) {
        return Err(McpError::invalid_field(
            "tail_seconds",
            format!("tail_seconds must be finite and in 0.0..={MAX_FREEZE_TAIL_SECONDS}"),
        ));
    }
    Ok(tail_seconds)
}

fn parse_normalize_peak(normalize_peak_dbfs: Option<f32>) -> Result<Option<f32>, McpError> {
    if let Some(peak) = normalize_peak_dbfs
        && (!peak.is_finite()
            || !(MIN_NORMALIZE_PEAK_DBFS..=MAX_NORMALIZE_PEAK_DBFS).contains(&peak))
    {
        return Err(McpError::invalid_field(
            "normalize_peak_dbfs",
            format!(
                "normalize_peak_dbfs must be finite and in {MIN_NORMALIZE_PEAK_DBFS}..={MAX_NORMALIZE_PEAK_DBFS}"
            ),
        ));
    }
    Ok(normalize_peak_dbfs)
}

fn parse_range_ticks(range: Option<TickRangeArg>) -> Result<Option<(u64, u64)>, McpError> {
    match range {
        Some(r) => {
            if r.start_tick >= r.end_tick {
                return Err(McpError::invalid_field(
                    "range_ticks",
                    "start_tick must be strictly less than end_tick",
                ));
            }
            Ok(Some((r.start_tick, r.end_tick)))
        }
        None => Ok(None),
    }
}

fn parse_label(label: Option<String>, fallback: String) -> Result<NonEmptyString, McpError> {
    let raw = label.unwrap_or(fallback);
    NonEmptyString::new(raw).map_err(|err| McpError::invalid_field("label", err.to_string()))
}

fn tick_range_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["start_tick", "end_tick"],
        "properties": {
            "start_tick": { "type": "integer", "minimum": 0 },
            "end_tick": { "type": "integer", "minimum": 1 }
        }
    })
}

pub fn e8_freeze_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: "daw_freeze_track".to_string(),
            description: "Deterministically render a track pre-fader into a SHA-256 verified lossless stereo PCM asset, evaluate the acoustic gate, and commit or preview a TrackFreezeState::Frozen transition.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "sample_rate_hz": {
                        "type": "integer",
                        "minimum": MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
                        "maximum": MAX_AUDIO_ASSET_SAMPLE_RATE_HZ
                    },
                    "tail_seconds": { "type": "number", "minimum": 0.0, "maximum": MAX_FREEZE_TAIL_SECONDS },
                    "seed": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] },
                    "label": { "type": "string", "minLength": 1 },
                    "policy": gate_policy_schema(),
                    "enforce_acoustic_gate": { "type": "boolean" }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_unfreeze_track".to_string(),
            description: "Unfreeze a previously frozen track atomically through TransactionBus, restoring full editability while preserving undo symmetry.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] },
                    "label": { "type": "string", "minLength": 1 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_bounce_in_place".to_string(),
            description: "Deterministically render a track or tick range pre-fader with tail trimming and optional peak normalization into a new audio clip, replacing clips in place or creating a new audio track while muting the source.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "target_mode"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "target_mode": {
                        "type": "string",
                        "enum": ["replace_clips_in_place", "new_audio_track_mute_source"]
                    },
                    "range_ticks": tick_range_schema(),
                    "tail_seconds": { "type": "number", "minimum": 0.0, "maximum": MAX_FREEZE_TAIL_SECONDS },
                    "normalize_peak_dbfs": {
                        "type": "number",
                        "minimum": MIN_NORMALIZE_PEAK_DBFS,
                        "maximum": MAX_NORMALIZE_PEAK_DBFS
                    },
                    "sample_rate_hz": {
                        "type": "integer",
                        "minimum": MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
                        "maximum": MAX_AUDIO_ASSET_SAMPLE_RATE_HZ
                    },
                    "seed": { "type": "integer", "minimum": 0 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] },
                    "label": { "type": "string", "minLength": 1 },
                    "policy": gate_policy_schema(),
                    "enforce_acoustic_gate": { "type": "boolean" }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_analyze_track_stems".to_string(),
            description: "Analyze per-track acoustic loudness, true peak, tail duration, and DSP load to return StemTelemetryReport entries and deterministically ranked freeze_recommendations.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "track_ids": {
                        "type": "array",
                        "minItems": 1,
                        "items": { "type": "integer", "minimum": 1 }
                    },
                    "mode": { "type": "string", "enum": ["commit", "preview"] },
                    "range_ticks": tick_range_schema(),
                    "sample_rate_hz": {
                        "type": "integer",
                        "minimum": MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
                        "maximum": MAX_AUDIO_ASSET_SAMPLE_RATE_HZ
                    },
                    "seed": { "type": "integer", "minimum": 0 },
                    "max_duration_secs": { "type": "number", "exclusiveMinimum": 0.0 },
                    "cpu_saving_threshold": { "type": "number", "minimum": 0.0, "maximum": 1.0 }
                }
            }),
        },
    ]
}

pub fn freeze_track(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: FreezeTrackArgs = parse_args(arguments)?;
    args.policy.validate()?;
    let sample_rate = parse_asset_sample_rate(args.sample_rate_hz)?;
    let tail_seconds = parse_tail_seconds(args.tail_seconds)?;
    let label = parse_label(args.label, format!("Freeze track {}", args.track_id.get()))?;
    host.freeze_track(FreezeTrackRequest {
        track_id: args.track_id,
        expected_revision: args.expected_revision,
        sample_rate,
        tail_seconds,
        seed: RenderSeed::new(args.seed),
        mode: args.mode,
        label,
        policy: args.policy,
        enforce_acoustic_gate: args.enforce_acoustic_gate,
    })
}

pub fn unfreeze_track(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: UnfreezeTrackArgs = parse_args(arguments)?;
    let label = parse_label(
        args.label,
        format!("Unfreeze track {}", args.track_id.get()),
    )?;
    host.unfreeze_track(UnfreezeTrackRequest {
        track_id: args.track_id,
        expected_revision: args.expected_revision,
        mode: args.mode,
        label,
    })
}

pub fn bounce_in_place(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: BounceInPlaceArgs = parse_args(arguments)?;
    args.policy.validate()?;
    let sample_rate = parse_asset_sample_rate(args.sample_rate_hz)?;
    let tail_seconds = parse_tail_seconds(args.tail_seconds)?;
    let normalize_peak_dbfs = parse_normalize_peak(args.normalize_peak_dbfs)?;
    let range_ticks = parse_range_ticks(args.range_ticks)?;
    let label = parse_label(args.label, format!("Bounce track {}", args.track_id.get()))?;
    host.bounce_in_place(BounceInPlaceRequest {
        track_id: args.track_id,
        target_mode: args.target_mode,
        range_ticks,
        tail_seconds,
        normalize_peak_dbfs,
        sample_rate,
        seed: RenderSeed::new(args.seed),
        expected_revision: args.expected_revision,
        mode: args.mode,
        label,
        policy: args.policy,
        enforce_acoustic_gate: args.enforce_acoustic_gate,
    })
}

pub fn analyze_track_stems(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: AnalyzeTrackStemsArgs = parse_args(arguments)?;
    if let Some(ids) = &args.track_ids
        && ids.is_empty()
    {
        return Err(McpError::invalid_field(
            "track_ids",
            "track_ids must contain at least one track_id",
        ));
    }
    let sample_rate = parse_asset_sample_rate(args.sample_rate_hz)?;
    let range_ticks = parse_range_ticks(args.range_ticks)?;
    let max_duration_secs = args
        .max_duration_secs
        .unwrap_or(DEFAULT_MAX_RENDER_DURATION_SECS);
    if !max_duration_secs.is_finite() || max_duration_secs <= 0.0 {
        return Err(McpError::invalid_field(
            "max_duration_secs",
            "max_duration_secs must be finite and greater than zero",
        ));
    }
    if !args.cpu_saving_threshold.is_finite() || !(0.0..=1.0).contains(&args.cpu_saving_threshold) {
        return Err(McpError::invalid_field(
            "cpu_saving_threshold",
            "cpu_saving_threshold must be finite and in 0.0..=1.0",
        ));
    }
    host.analyze_track_stems(AnalyzeTrackStemsRequest {
        track_ids: args.track_ids,
        mode: args.mode,
        range_ticks,
        sample_rate,
        seed: RenderSeed::new(args.seed),
        max_duration_secs,
        cpu_saving_threshold: args.cpu_saving_threshold,
    })
}
