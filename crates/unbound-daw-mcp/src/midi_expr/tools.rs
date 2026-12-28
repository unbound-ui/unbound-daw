use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::automation::{MAX_AUTOMATION_TENSION, MIN_AUTOMATION_TENSION};
use unbound_daw_core::id::{ClipId, NoteId, ProjectRevision, TrackId};
use unbound_daw_core::patch::NonEmptyString;

use crate::error::McpError;
use crate::midi_expr::model::{
    DEFAULT_BEND_RANGE_SEMITONES, MAX_BEND_RANGE_SEMITONES, MAX_HUMANIZE_TIMING_TICKS,
    MAX_HUMANIZE_VELOCITY_DELTA, MAX_INTERPOLATION_STEPS, MIDI_CC_MAX, MIDI_CC_MIN,
    MIDI_CC_VALUE_MAX, MIDI_CC_VALUE_MIN, MIDI_PITCH_BEND_MAX, MIDI_PITCH_BEND_MIN, MidiCcPoint,
    MidiExprInterpolation, MidiPitchBendPoint,
};
use crate::midi_expr::ops::{
    AcousticVerifyOptions, HumanizeClipRequest, MidiExprReadRequest, WriteCcCurveRequest,
    WritePitchBendRequest, execute_humanize_clip, execute_read_midi_expression,
    execute_verify_acoustics, execute_write_cc_curve, execute_write_pitch_bend,
};
use crate::protocol::ToolDescriptor;
use crate::protocol::schema::gate_policy_schema;
use crate::service::McpSessionHost;
use crate::telemetry_gate::AcousticGatePolicy;
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;
use crate::tools::{ExecutionMode, parse_args};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct MidiExprReadArgs {
    track_id: TrackId,
    clip_id: ClipId,
    #[serde(default)]
    mode: ExecutionMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCcPointArg {
    tick: u64,
    value: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPitchBendPointArg {
    tick: u64,
    value: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct MidiExprWriteCcArgs {
    track_id: TrackId,
    clip_id: ClipId,
    cc: i64,
    points: Vec<RawCcPointArg>,
    #[serde(default)]
    interpolation: MidiExprInterpolation,
    #[serde(default)]
    tension: f64,
    #[serde(default)]
    sample_steps: Option<usize>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    verify_acoustics: bool,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    render_seed: u64,
    #[serde(default)]
    max_duration_secs: Option<f64>,
    #[serde(default)]
    policy: AcousticGatePolicy,
    #[serde(default)]
    compare_preview: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct MidiExprWritePitchBendArgs {
    track_id: TrackId,
    clip_id: ClipId,
    points: Vec<RawPitchBendPointArg>,
    #[serde(default = "default_bend_range")]
    bend_range_semitones: f64,
    #[serde(default)]
    interpolation: MidiExprInterpolation,
    #[serde(default)]
    tension: f64,
    #[serde(default)]
    sample_steps: Option<usize>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    verify_acoustics: bool,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    render_seed: u64,
    #[serde(default)]
    max_duration_secs: Option<f64>,
    #[serde(default)]
    policy: AcousticGatePolicy,
    #[serde(default)]
    compare_preview: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct MidiExprHumanizeArgs {
    track_id: TrackId,
    clip_id: ClipId,
    seed: u64,
    #[serde(default)]
    timing_range_ticks: u64,
    #[serde(default)]
    velocity_range: u8,
    #[serde(default)]
    note_ids: Option<Vec<NoteId>>,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    verify_acoustics: bool,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    render_seed: u64,
    #[serde(default)]
    max_duration_secs: Option<f64>,
    #[serde(default)]
    policy: AcousticGatePolicy,
    #[serde(default)]
    compare_preview: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct MidiExprVerifyAcousticsArgs {
    track_id: TrackId,
    clip_id: ClipId,
    #[serde(default)]
    mode: ExecutionMode,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    start_tick: Option<u64>,
    #[serde(default)]
    end_tick: Option<u64>,
    #[serde(default)]
    max_duration_secs: Option<f64>,
    #[serde(default)]
    policy: AcousticGatePolicy,
    #[serde(default)]
    compare_preview: bool,
}

fn default_sample_rate() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

fn default_bend_range() -> f64 {
    DEFAULT_BEND_RANGE_SEMITONES
}

fn parse_label(label: Option<String>, fallback: String) -> Result<NonEmptyString, McpError> {
    let raw = label.unwrap_or(fallback);
    NonEmptyString::new(raw).map_err(|err| McpError::invalid_field("label", err.to_string()))
}

fn parse_cc_number_i64(raw: i64) -> Result<u8, McpError> {
    if !(i64::from(MIDI_CC_MIN)..=i64::from(MIDI_CC_MAX)).contains(&raw) {
        return Err(McpError::invalid_field(
            "cc",
            format!("cc must be in {MIDI_CC_MIN}..={MIDI_CC_MAX}, got {raw}"),
        ));
    }
    Ok(raw as u8)
}

fn parse_cc_points_raw(points: Vec<RawCcPointArg>) -> Result<Vec<MidiCcPoint>, McpError> {
    let mut parsed = Vec::with_capacity(points.len());
    for pt in points {
        if !(i64::from(MIDI_CC_VALUE_MIN)..=i64::from(MIDI_CC_VALUE_MAX)).contains(&pt.value) {
            return Err(McpError::invalid_field(
                "points",
                format!(
                    "CC value must be in {MIDI_CC_VALUE_MIN}..={MIDI_CC_VALUE_MAX}, got {}",
                    pt.value
                ),
            ));
        }
        parsed.push(MidiCcPoint {
            tick: pt.tick,
            value: pt.value as u8,
        });
    }
    Ok(parsed)
}

fn parse_pitch_bend_points_raw(
    points: Vec<RawPitchBendPointArg>,
) -> Result<Vec<MidiPitchBendPoint>, McpError> {
    let mut parsed = Vec::with_capacity(points.len());
    for pt in points {
        if !(i64::from(MIDI_PITCH_BEND_MIN)..=i64::from(MIDI_PITCH_BEND_MAX)).contains(&pt.value) {
            return Err(McpError::invalid_field(
                "points",
                format!(
                    "pitch bend value must be in {MIDI_PITCH_BEND_MIN}..={MIDI_PITCH_BEND_MAX}, got {}",
                    pt.value
                ),
            ));
        }
        parsed.push(MidiPitchBendPoint {
            tick: pt.tick,
            value: pt.value as i16,
        });
    }
    Ok(parsed)
}

pub fn midi_expr_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: "daw_midi_expr_read".to_string(),
            description: "Read structured MIDI expression lanes (CC curves, pitch bend envelope) and note micro-timing/velocity metadata for a MIDI clip.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "clip_id"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "clip_id": { "type": "integer", "minimum": 1 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_midi_expr_write_cc".to_string(),
            description: "Write or update a MIDI CC expression curve (CC 0..=127, value 0..=127) with curve interpolation, optimistic concurrency, freeze write protection, A/B preview, and optional headless acoustic verification.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "clip_id", "cc", "points"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "clip_id": { "type": "integer", "minimum": 1 },
                    "cc": { "type": "integer", "minimum": MIDI_CC_MIN, "maximum": MIDI_CC_MAX },
                    "points": {
                        "type": "array",
                        "minItems": 1,
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["tick", "value"],
                            "properties": {
                                "tick": { "type": "integer", "minimum": 0 },
                                "value": { "type": "integer", "minimum": MIDI_CC_VALUE_MIN, "maximum": MIDI_CC_VALUE_MAX }
                            }
                        }
                    },
                    "interpolation": { "type": "string", "enum": ["step", "linear", "exponential"] },
                    "tension": { "type": "number", "minimum": MIN_AUTOMATION_TENSION, "maximum": MAX_AUTOMATION_TENSION },
                    "sample_steps": { "type": "integer", "minimum": 1, "maximum": MAX_INTERPOLATION_STEPS },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] },
                    "label": { "type": "string", "minLength": 1 },
                    "verify_acoustics": { "type": "boolean" },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 },
                    "render_seed": { "type": "integer", "minimum": 0 },
                    "max_duration_secs": { "type": "number", "exclusiveMinimum": 0.0 },
                    "policy": gate_policy_schema(),
                    "compare_preview": { "type": "boolean" }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_midi_expr_write_pitch_bend".to_string(),
            description: "Write or update a 14-bit signed MIDI pitch bend envelope (-8192..=8191) with curve interpolation, optimistic concurrency, freeze write protection, A/B preview, and optional headless acoustic verification.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "clip_id", "points"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "clip_id": { "type": "integer", "minimum": 1 },
                    "points": {
                        "type": "array",
                        "minItems": 1,
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["tick", "value"],
                            "properties": {
                                "tick": { "type": "integer", "minimum": 0 },
                                "value": { "type": "integer", "minimum": MIDI_PITCH_BEND_MIN, "maximum": MIDI_PITCH_BEND_MAX }
                            }
                        }
                    },
                    "bend_range_semitones": { "type": "number", "exclusiveMinimum": 0.0, "maximum": MAX_BEND_RANGE_SEMITONES },
                    "interpolation": { "type": "string", "enum": ["step", "linear", "exponential"] },
                    "tension": { "type": "number", "minimum": MIN_AUTOMATION_TENSION, "maximum": MAX_AUTOMATION_TENSION },
                    "sample_steps": { "type": "integer", "minimum": 1, "maximum": MAX_INTERPOLATION_STEPS },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] },
                    "label": { "type": "string", "minLength": 1 },
                    "verify_acoustics": { "type": "boolean" },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 },
                    "render_seed": { "type": "integer", "minimum": 0 },
                    "max_duration_secs": { "type": "number", "exclusiveMinimum": 0.0 },
                    "policy": gate_policy_schema(),
                    "compare_preview": { "type": "boolean" }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_midi_expr_humanize".to_string(),
            description: "Deterministically apply seeded micro-timing and velocity humanization to MIDI clip notes with optimistic concurrency, freeze write protection, A/B preview, and optional headless acoustic verification.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "clip_id", "seed"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "clip_id": { "type": "integer", "minimum": 1 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "timing_range_ticks": { "type": "integer", "minimum": 0, "maximum": MAX_HUMANIZE_TIMING_TICKS },
                    "velocity_range": { "type": "integer", "minimum": 0, "maximum": MAX_HUMANIZE_VELOCITY_DELTA },
                    "note_ids": {
                        "type": "array",
                        "minItems": 1,
                        "items": { "type": "integer", "minimum": 1 }
                    },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] },
                    "label": { "type": "string", "minLength": 1 },
                    "verify_acoustics": { "type": "boolean" },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 },
                    "render_seed": { "type": "integer", "minimum": 0 },
                    "max_duration_secs": { "type": "number", "exclusiveMinimum": 0.0 },
                    "policy": gate_policy_schema(),
                    "compare_preview": { "type": "boolean" }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_midi_expr_verify_acoustics".to_string(),
            description: "Run headless offline render acoustic telemetry over a MIDI clip range to verify dynamic range, integrated LUFS, and true peak safety boundaries.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "clip_id"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "clip_id": { "type": "integer", "minimum": 1 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "max_duration_secs": { "type": "number", "exclusiveMinimum": 0.0 },
                    "policy": gate_policy_schema(),
                    "compare_preview": { "type": "boolean" }
                }
            }),
        },
    ]
}

pub fn midi_expr_read(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: MidiExprReadArgs = parse_args(arguments)?;
    let view = execute_read_midi_expression(
        host,
        MidiExprReadRequest {
            track_id: args.track_id,
            clip_id: args.clip_id,
            mode: args.mode,
        },
    )?;
    serde_json::to_value(view).map_err(McpError::Serde)
}

pub fn midi_expr_write_cc(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: MidiExprWriteCcArgs = parse_args(arguments)?;
    let cc = parse_cc_number_i64(args.cc)?;
    let points = parse_cc_points_raw(args.points)?;
    let label = parse_label(
        args.label,
        format!("Write MIDI CC{cc} curve on clip {}", args.clip_id.get()),
    )?;
    execute_write_cc_curve(
        host,
        WriteCcCurveRequest {
            track_id: args.track_id,
            clip_id: args.clip_id,
            cc,
            points,
            interpolation: args.interpolation,
            tension: args.tension,
            sample_steps: args.sample_steps,
            expected_revision: args.expected_revision,
            mode: args.mode,
            label,
            verify_acoustics: args.verify_acoustics,
            acoustic_options: AcousticVerifyOptions {
                sample_rate_hz: args.sample_rate_hz,
                seed: args.render_seed,
                start_tick: None,
                end_tick: None,
                max_duration_secs: args.max_duration_secs,
                policy: args.policy,
                compare_preview: args.compare_preview,
            },
        },
    )
}

pub fn midi_expr_write_pitch_bend(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: MidiExprWritePitchBendArgs = parse_args(arguments)?;
    let points = parse_pitch_bend_points_raw(args.points)?;
    let label = parse_label(
        args.label,
        format!("Write MIDI pitch bend on clip {}", args.clip_id.get()),
    )?;
    execute_write_pitch_bend(
        host,
        WritePitchBendRequest {
            track_id: args.track_id,
            clip_id: args.clip_id,
            points,
            bend_range_semitones: args.bend_range_semitones,
            interpolation: args.interpolation,
            tension: args.tension,
            sample_steps: args.sample_steps,
            expected_revision: args.expected_revision,
            mode: args.mode,
            label,
            verify_acoustics: args.verify_acoustics,
            acoustic_options: AcousticVerifyOptions {
                sample_rate_hz: args.sample_rate_hz,
                seed: args.render_seed,
                start_tick: None,
                end_tick: None,
                max_duration_secs: args.max_duration_secs,
                policy: args.policy,
                compare_preview: args.compare_preview,
            },
        },
    )
}

pub fn midi_expr_humanize(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: MidiExprHumanizeArgs = parse_args(arguments)?;
    let label = parse_label(
        args.label,
        format!("Humanize MIDI clip {}", args.clip_id.get()),
    )?;
    execute_humanize_clip(
        host,
        HumanizeClipRequest {
            track_id: args.track_id,
            clip_id: args.clip_id,
            seed: args.seed,
            timing_range_ticks: args.timing_range_ticks,
            velocity_range: args.velocity_range,
            note_ids: args.note_ids,
            expected_revision: args.expected_revision,
            mode: args.mode,
            label,
            verify_acoustics: args.verify_acoustics,
            acoustic_options: AcousticVerifyOptions {
                sample_rate_hz: args.sample_rate_hz,
                seed: args.render_seed,
                start_tick: None,
                end_tick: None,
                max_duration_secs: args.max_duration_secs,
                policy: args.policy,
                compare_preview: args.compare_preview,
            },
        },
    )
}

pub fn midi_expr_verify_acoustics(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: MidiExprVerifyAcousticsArgs = parse_args(arguments)?;
    execute_verify_acoustics(
        host,
        args.track_id,
        args.clip_id,
        args.mode,
        &AcousticVerifyOptions {
            sample_rate_hz: args.sample_rate_hz,
            seed: args.seed,
            start_tick: args.start_tick,
            end_tick: args.end_tick,
            max_duration_secs: args.max_duration_secs,
            policy: args.policy,
            compare_preview: args.compare_preview,
        },
    )
}
