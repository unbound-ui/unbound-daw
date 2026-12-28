use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::id::{ProjectRevision, TrackId};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::sampler_mastering::{
    DynamicEqBandSpec, MACRO_SLOT_COUNT, MAX_MACRO_VALUE, MIN_MACRO_VALUE, MacroBankSpec,
    MacroSlot, MasteringLimiterSpec, MasteringPresetKind, SamplerMatrixSpec, SamplerZoneId,
    SamplerZoneSpec, SidechainBinding,
};

use crate::error::McpError;
use crate::protocol::ToolDescriptor;
use crate::protocol::schema::gate_policy_schema;
use crate::sampler_mastering::dsp_bridge::{SamplerMasteringAcousticOptions, SamplerTriggerNote};
use crate::sampler_mastering::ops::{
    ConfigureMacrosRequest, ConfigureSamplerMatrixRequest, MasteringPresetApplyRequest,
    RollbackSamplerMasteringRequest, SamplerMasteringReadRequest, execute_apply_mastering_preset,
    execute_configure_macros, execute_configure_sampler_matrix, execute_read_sampler_mastering,
    execute_rollback_sampler_mastering, execute_verify_sampler_mastering_acoustics,
};
use crate::service::McpSessionHost;
use crate::telemetry_gate::AcousticGatePolicy;
use crate::tools::parse_args;
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SamplerMasteringReadArgs {
    #[serde(default)]
    track_id: Option<TrackId>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SamplerMatrixConfigureArgs {
    track_id: TrackId,
    expected_revision: ProjectRevision,
    #[serde(default)]
    matrix: Option<SamplerMatrixSpec>,
    #[serde(default)]
    upsert_zones: Vec<SamplerZoneSpec>,
    #[serde(default)]
    remove_zone_ids: Vec<SamplerZoneId>,
    #[serde(default)]
    remove_matrix: bool,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    verify_acoustics: bool,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default = "default_duration_secs")]
    duration_secs: f64,
    #[serde(default = "default_seed")]
    seed: u64,
    #[serde(default)]
    trigger_notes: Vec<SamplerTriggerNote>,
    #[serde(default)]
    policy: Option<AcousticGatePolicy>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct MasteringApplyPresetArgs {
    expected_revision: ProjectRevision,
    preset: MasteringPresetKind,
    #[serde(default)]
    sidechain: Option<SidechainBinding>,
    #[serde(default)]
    dynamic_eq_bands: Option<Vec<DynamicEqBandSpec>>,
    #[serde(default)]
    limiter: Option<MasteringLimiterSpec>,
    #[serde(default)]
    saturation_drive_db: Option<f64>,
    #[serde(default)]
    stereo_width: Option<f64>,
    #[serde(default)]
    bypass: Option<bool>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    verify_acoustics: bool,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default = "default_duration_secs")]
    duration_secs: f64,
    #[serde(default = "default_seed")]
    seed: u64,
    #[serde(default)]
    policy: Option<AcousticGatePolicy>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct MacroValueUpdateArg {
    slot_index: u8,
    value: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct MasteringConfigureMacrosArgs {
    expected_revision: ProjectRevision,
    #[serde(default)]
    initialize_empty: bool,
    #[serde(default)]
    bank: Option<Box<MacroBankSpec>>,
    #[serde(default)]
    update_slots: Vec<MacroSlot>,
    #[serde(default)]
    values: Vec<MacroValueUpdateArg>,
    #[serde(default)]
    clear_bank: bool,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    verify_acoustics: bool,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default = "default_duration_secs")]
    duration_secs: f64,
    #[serde(default = "default_seed")]
    seed: u64,
    #[serde(default)]
    policy: Option<AcousticGatePolicy>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SamplerMasteringVerifyAcousticsArgs {
    #[serde(default)]
    track_id: Option<TrackId>,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default = "default_duration_secs")]
    duration_secs: f64,
    #[serde(default = "default_seed")]
    seed: u64,
    #[serde(default)]
    trigger_notes: Vec<SamplerTriggerNote>,
    #[serde(default)]
    policy: Option<AcousticGatePolicy>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SamplerMasteringRollbackArgs {
    expected_revision: ProjectRevision,
    #[serde(default)]
    target_revision: Option<ProjectRevision>,
    #[serde(default)]
    label: Option<String>,
}

fn default_sample_rate() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

fn default_duration_secs() -> f64 {
    1.0
}

fn default_seed() -> u64 {
    1
}

fn parse_label(label: Option<String>, fallback: String) -> Result<NonEmptyString, McpError> {
    let raw = label.unwrap_or(fallback);
    NonEmptyString::new(raw).map_err(|err| McpError::invalid_field("label", err.to_string()))
}

fn trigger_notes_schema() -> Value {
    json!({
        "type": "array",
        "items": {
            "type": "object",
            "additionalProperties": false,
            "required": ["frame", "key", "velocity", "duration_frames"],
            "properties": {
                "frame": { "type": "integer", "minimum": 0 },
                "key": { "type": "integer", "minimum": 0, "maximum": 127 },
                "velocity": { "type": "integer", "minimum": 1, "maximum": 127 },
                "duration_frames": { "type": "integer", "minimum": 1 }
            }
        }
    })
}

pub fn sampler_mastering_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: "daw_sampler_mastering_read".to_string(),
            description: "Read current white-box sampler matrices, mastering chain preset/sidechain/dynamic EQ, 8-slot macro bank, evaluated macro targets, and rollback revisions.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_sampler_matrix_configure".to_string(),
            description: "Configure a track's white-box multi-sampler/drum matrix (key zones, velocity layers, round-robin, choke groups) with mandatory expected_revision locking, freeze write protection, atomic rollback, deterministic diff, and optional headless acoustic verification.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "expected_revision"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "matrix": { "type": "object" },
                    "upsert_zones": { "type": "array", "items": { "type": "object" } },
                    "remove_zone_ids": { "type": "array", "items": { "type": "integer", "minimum": 1 } },
                    "remove_matrix": { "type": "boolean" },
                    "label": { "type": "string", "minLength": 1 },
                    "verify_acoustics": { "type": "boolean" },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 },
                    "duration_secs": { "type": "number", "exclusiveMinimum": 0.0, "maximum": 15.0 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "trigger_notes": trigger_notes_schema(),
                    "policy": gate_policy_schema()
                }
            }),
        },
        ToolDescriptor {
            name: "daw_mastering_apply_preset".to_string(),
            description: "Apply a white-box mastering chain preset (streaming_balanced, warm_tape, high_dynamic_acoustic) with optional external sidechain binding, dynamic EQ bands, and limiter overrides under mandatory expected_revision locking and atomic rollback.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["expected_revision", "preset"],
                "properties": {
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "preset": {
                        "type": "string",
                        "enum": ["streaming_balanced", "warm_tape", "high_dynamic_acoustic"]
                    },
                    "sidechain": { "type": "object" },
                    "dynamic_eq_bands": { "type": "array", "items": { "type": "object" } },
                    "limiter": { "type": "object" },
                    "saturation_drive_db": { "type": "number" },
                    "stereo_width": { "type": "number" },
                    "bypass": { "type": "boolean" },
                    "label": { "type": "string", "minLength": 1 },
                    "verify_acoustics": { "type": "boolean" },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 },
                    "duration_secs": { "type": "number", "exclusiveMinimum": 0.0, "maximum": 15.0 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "policy": gate_policy_schema()
                }
            }),
        },
        ToolDescriptor {
            name: "daw_mastering_configure_macros".to_string(),
            description: "Configure or batch-adjust the 8-slot mastering parameter macro bank with curve bindings, mandatory expected_revision locking, atomic rollback, deterministic diff, and optional headless acoustic verification.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["expected_revision"],
                "properties": {
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "initialize_empty": { "type": "boolean" },
                    "bank": { "type": "object" },
                    "update_slots": { "type": "array", "items": { "type": "object" } },
                    "values": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["slot_index", "value"],
                            "properties": {
                                "slot_index": { "type": "integer", "minimum": 0, "maximum": MACRO_SLOT_COUNT - 1 },
                                "value": { "type": "number", "minimum": MIN_MACRO_VALUE, "maximum": MAX_MACRO_VALUE }
                            }
                        }
                    },
                    "clear_bank": { "type": "boolean" },
                    "label": { "type": "string", "minLength": 1 },
                    "verify_acoustics": { "type": "boolean" },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 },
                    "duration_secs": { "type": "number", "exclusiveMinimum": 0.0, "maximum": 15.0 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "policy": gate_policy_schema()
                }
            }),
        },
        ToolDescriptor {
            name: "daw_sampler_mastering_verify_acoustics".to_string(),
            description: "Run headless offline rendering and acoustic telemetry gate verification over the configured sampler matrix, mastering chain, parameter macros, and external sidechain ducking dynamics.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000 },
                    "duration_secs": { "type": "number", "exclusiveMinimum": 0.0, "maximum": 15.0 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "trigger_notes": trigger_notes_schema(),
                    "policy": gate_policy_schema()
                }
            }),
        },
        ToolDescriptor {
            name: "daw_sampler_mastering_rollback".to_string(),
            description: "Atomically rollback sampler matrix, mastering chain, and macro bank state to a previous revision with deterministic diff output.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["expected_revision"],
                "properties": {
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "target_revision": { "type": "integer", "minimum": 0 },
                    "label": { "type": "string", "minLength": 1 }
                }
            }),
        },
    ]
}

pub fn sampler_mastering_read(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: SamplerMasteringReadArgs = parse_args(arguments)?;
    let view = execute_read_sampler_mastering(
        host,
        SamplerMasteringReadRequest {
            track_id: args.track_id,
        },
    )?;
    serde_json::to_value(view).map_err(McpError::Serde)
}

pub fn sampler_matrix_configure(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: SamplerMatrixConfigureArgs = parse_args(arguments)?;
    let label = parse_label(
        args.label,
        format!("Configure sampler matrix on track {}", args.track_id.get()),
    )?;
    execute_configure_sampler_matrix(
        host,
        ConfigureSamplerMatrixRequest {
            track_id: args.track_id,
            expected_revision: args.expected_revision,
            matrix: args.matrix,
            upsert_zones: args.upsert_zones,
            remove_zone_ids: args.remove_zone_ids,
            remove_matrix: args.remove_matrix,
            label,
            verify_acoustics: args.verify_acoustics,
            acoustic_options: SamplerMasteringAcousticOptions {
                track_id: Some(args.track_id),
                sample_rate_hz: args.sample_rate_hz,
                duration_secs: args.duration_secs,
                seed: args.seed,
                trigger_notes: args.trigger_notes,
                policy: args.policy,
            },
        },
    )
}

pub fn mastering_apply_preset(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: MasteringApplyPresetArgs = parse_args(arguments)?;
    let label = parse_label(
        args.label,
        format!("Apply mastering preset {:?}", args.preset),
    )?;
    execute_apply_mastering_preset(
        host,
        MasteringPresetApplyRequest {
            expected_revision: args.expected_revision,
            preset: args.preset,
            sidechain: args.sidechain,
            dynamic_eq_bands: args.dynamic_eq_bands,
            limiter: args.limiter,
            saturation_drive_db: args.saturation_drive_db,
            stereo_width: args.stereo_width,
            bypass: args.bypass,
            label,
            verify_acoustics: args.verify_acoustics,
            acoustic_options: SamplerMasteringAcousticOptions {
                track_id: None,
                sample_rate_hz: args.sample_rate_hz,
                duration_secs: args.duration_secs,
                seed: args.seed,
                trigger_notes: Vec::new(),
                policy: args.policy,
            },
        },
    )
}

pub fn mastering_configure_macros(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: MasteringConfigureMacrosArgs = parse_args(arguments)?;
    let label = parse_label(args.label, "Configure mastering macro bank".to_string())?;
    let set_values = args
        .values
        .into_iter()
        .map(|item| (item.slot_index, item.value))
        .collect();
    execute_configure_macros(
        host,
        ConfigureMacrosRequest {
            expected_revision: args.expected_revision,
            initialize_empty: args.initialize_empty,
            bank: args.bank,
            update_slots: args.update_slots,
            set_values,
            clear_bank: args.clear_bank,
            label,
            verify_acoustics: args.verify_acoustics,
            acoustic_options: SamplerMasteringAcousticOptions {
                track_id: None,
                sample_rate_hz: args.sample_rate_hz,
                duration_secs: args.duration_secs,
                seed: args.seed,
                trigger_notes: Vec::new(),
                policy: args.policy,
            },
        },
    )
}

pub fn sampler_mastering_verify_acoustics(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: SamplerMasteringVerifyAcousticsArgs = parse_args(arguments)?;
    execute_verify_sampler_mastering_acoustics(
        host,
        &SamplerMasteringAcousticOptions {
            track_id: args.track_id,
            sample_rate_hz: args.sample_rate_hz,
            duration_secs: args.duration_secs,
            seed: args.seed,
            trigger_notes: args.trigger_notes,
            policy: args.policy,
        },
    )
}

pub fn sampler_mastering_rollback(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: SamplerMasteringRollbackArgs = parse_args(arguments)?;
    let label = parse_label(args.label, "Rollback sampler/mastering state".to_string())?;
    execute_rollback_sampler_mastering(
        host,
        RollbackSamplerMasteringRequest {
            expected_revision: args.expected_revision,
            target_revision: args.target_revision,
            label,
        },
    )
}
