use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::bus::BusError;
use unbound_daw_core::id::{ProjectRevision, TrackId};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::RenderSeed;

use crate::error::McpError;
use crate::protocol::ToolDescriptor;
use crate::semantic_timbre::descriptors::{
    AuditionOptions, DEFAULT_MAX_AUDITION_SECS, extract_track_semantic_description,
};
use crate::semantic_timbre::lexicon::{
    ConflictPolicy, MAX_MACRO_INTENSITY, MIN_MACRO_INTENSITY, StyleInstructionInput,
    all_conflict_pairs, all_style_macro_specs, parse_and_resolve_instructions,
    supported_semantic_node_kinds,
};
use crate::semantic_timbre::macro_transform::{
    build_commands_from_plan, plan_style_macro_transform,
};
use crate::semantic_timbre::verify::{
    DEFAULT_MAX_TRUE_PEAK_DBTP, verify_and_converge_style_plan,
};
use crate::service::McpSessionHost;
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;
use crate::tools::{ExecutionMode, parse_args};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct TimbreDescribeSemanticArgs {
    track_id: TrackId,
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
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct TimbreListStyleMacrosArgs {
    #[serde(default)]
    filter_dimension: Option<String>,
    #[serde(default = "default_true")]
    include_aliases: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct TimbreApplyStyleMacroArgs {
    track_id: TrackId,
    instructions: Vec<StyleInstructionInput>,
    #[serde(default)]
    dry_run: bool,
    #[serde(default)]
    conflict_policy: ConflictPolicy,
    #[serde(default = "default_true")]
    verify_acoustics: bool,
    #[serde(default = "default_max_true_peak_dbtp")]
    max_true_peak_dbtp: f64,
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
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    mode: ExecutionMode,
    #[serde(default)]
    label: Option<String>,
}

fn default_sample_rate() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

fn default_true() -> bool {
    true
}

fn default_max_true_peak_dbtp() -> f64 {
    DEFAULT_MAX_TRUE_PEAK_DBTP
}

fn parse_audition_options(
    sample_rate_hz: u32,
    seed: u64,
    start_tick: Option<u64>,
    end_tick: Option<u64>,
    max_duration_secs: Option<f64>,
) -> Result<AuditionOptions, McpError> {
    let sample_rate = SampleRate::new(sample_rate_hz)
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid sample_rate_hz: {err}")))?;
    let max_secs = max_duration_secs.unwrap_or(DEFAULT_MAX_AUDITION_SECS);
    if !max_secs.is_finite() || max_secs <= 0.0 {
        return Err(McpError::TelemetryInvalid(
            "max_duration_secs must be finite and greater than zero".to_string(),
        ));
    }
    Ok(AuditionOptions {
        sample_rate,
        seed: RenderSeed::new(seed),
        start_tick,
        end_tick,
        max_duration_secs: max_secs,
    })
}

pub fn semantic_timbre_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: "daw_timbre_describe_semantic".to_string(),
            description: "Analyze a track's white-box DSP parameters and headless offline audition render to extract 6 normalized semantic timbre dimensions (warmth, brightness, punch, width, density, air), natural-language summaries, and bottleneck hints.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "max_duration_secs": { "type": "number", "exclusiveMinimum": 0.0 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_timbre_list_style_macros".to_string(),
            description: "List supported Chinese and English natural-language style macros, mapped white-box DSP parameter families, opposing conflict pairs, and safe amplitude limits.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "filter_dimension": {
                        "type": "string",
                        "enum": ["warmth", "brightness", "punch", "width", "density", "air"]
                    },
                    "include_aliases": { "type": "boolean" }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_timbre_apply_style_macro".to_string(),
            description: "Deterministically map natural-language style macro instructions onto a track's white-box DSP parameters with conflict detection/resolution, dry-run preview, atomic TransactionBus commit (single-step Undo), and offline acoustic self-verification.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "instructions"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "instructions": {
                        "type": "array",
                        "minItems": 1,
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["style"],
                            "properties": {
                                "style": { "type": "string", "minLength": 1 },
                                "intensity": {
                                    "type": "number",
                                    "minimum": MIN_MACRO_INTENSITY,
                                    "maximum": MAX_MACRO_INTENSITY
                                }
                            }
                        }
                    },
                    "dry_run": { "type": "boolean" },
                    "conflict_policy": {
                        "type": "string",
                        "enum": ["last_wins", "cancel", "reject"]
                    },
                    "verify_acoustics": { "type": "boolean" },
                    "max_true_peak_dbtp": { "type": "number" },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "max_duration_secs": { "type": "number", "exclusiveMinimum": 0.0 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] },
                    "label": { "type": "string", "minLength": 1 }
                }
            }),
        },
    ]
}

pub fn timbre_describe_semantic(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: TimbreDescribeSemanticArgs = parse_args(arguments)?;
    let audition_options = parse_audition_options(
        args.sample_rate_hz,
        args.seed,
        args.start_tick,
        args.end_tick,
        args.max_duration_secs,
    )?;
    let snapshot = host.working_snapshot(args.mode);
    let description = extract_track_semantic_description(
        &snapshot,
        args.track_id,
        host.registry(),
        audition_options,
        args.mode,
    )?;
    serde_json::to_value(description).map_err(McpError::Serde)
}

pub fn timbre_list_style_macros(
    _host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: TimbreListStyleMacrosArgs = parse_args(arguments)?;
    let macros = all_style_macro_specs(args.filter_dimension.as_deref(), args.include_aliases);
    Ok(json!({
        "macros": macros,
        "conflict_pairs": all_conflict_pairs(),
        "supported_node_kinds": supported_semantic_node_kinds(),
    }))
}

pub fn timbre_apply_style_macro(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: TimbreApplyStyleMacroArgs = parse_args(arguments)?;
    if !args.max_true_peak_dbtp.is_finite() {
        return Err(McpError::invalid_field(
            "max_true_peak_dbtp",
            "max_true_peak_dbtp must be finite",
        ));
    }

    let snapshot = host.working_snapshot(args.mode);
    let track = snapshot
        .tracks
        .get(&args.track_id)
        .ok_or_else(|| McpError::EntityNotFound(format!("track {} not found", args.track_id.get())))?;

    if !args.dry_run && track.freeze_state.is_frozen() {
        return Err(McpError::Bus(BusError::TrackFrozenWriteProtected {
            track_id: args.track_id,
        }));
    }

    let resolved = parse_and_resolve_instructions(&args.instructions, args.conflict_policy)?;
    let audition_options = parse_audition_options(
        args.sample_rate_hz,
        args.seed,
        args.start_tick,
        args.end_tick,
        args.max_duration_secs,
    )?;

    let (plan, verification) = if args.verify_acoustics {
        let verified = verify_and_converge_style_plan(
            &snapshot,
            args.track_id,
            &resolved.effective,
            host.registry(),
            audition_options,
            args.max_true_peak_dbtp,
            args.mode,
        )?;
        (verified.plan, Some(verified.verification))
    } else {
        let plan = plan_style_macro_transform(track, &resolved.effective, host.registry(), 1.0);
        (plan, None)
    };

    if args.dry_run {
        return Ok(json!({
            "track_id": args.track_id.get(),
            "dry_run": true,
            "committed": false,
            "effective_instructions": resolved.effective,
            "conflicts": resolved.conflicts,
            "changes": plan.changes,
            "node_diagnostics": plan.node_diagnostics,
            "verification": verification,
        }));
    }

    let commands = build_commands_from_plan(args.track_id, &plan)?;
    let transaction = if commands.is_empty() {
        None
    } else {
        let default_label = format!(
            "Apply semantic style macro on track {}",
            args.track_id.get()
        );
        let label = NonEmptyString::new(args.label.unwrap_or(default_label))
            .map_err(|err| McpError::invalid_field("label", err.to_string()))?;
        Some(host.execute_commands(label, commands, args.expected_revision, args.mode)?)
    };

    Ok(json!({
        "track_id": args.track_id.get(),
        "dry_run": false,
        "committed": transaction.is_some(),
        "effective_instructions": resolved.effective,
        "conflicts": resolved.conflicts,
        "changes": plan.changes,
        "node_diagnostics": plan.node_diagnostics,
        "verification": verification,
        "transaction": transaction,
    }))
}
