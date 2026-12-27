use serde_json::{Value, json};

use crate::automix::{
    HARD_AUTOMIX_MAX_ITERATIONS, HARD_AUTOMIX_MAX_TOTAL_RENDER_SECS, MAX_AUTOMIX_STEP_BATCH_SIZE,
};
use crate::protocol::{ResourceDescriptor, ToolDescriptor};
use crate::tools::optimize::{
    audio_to_patch_session_resource_descriptor, audio_to_patch_tool_descriptors,
};

pub const RESOURCE_AUTOMIX_SESSION: &str = "daw://automix/session";

fn automix_target_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "target_integrated_lufs": { "type": "number", "minimum": -36.0, "maximum": -3.0 },
            "lufs_tolerance_db": { "type": "number", "exclusiveMinimum": 0.0, "maximum": 6.0 },
            "max_true_peak_dbtp": { "type": "number", "minimum": -12.0, "maximum": -0.1 },
            "min_crest_factor_db": { "type": "number", "minimum": 0.0 },
            "max_crest_factor_db": { "type": "number", "exclusiveMinimum": 0.0 },
            "loudness_weight": { "type": "number", "minimum": 0.0 },
            "masking_penalty_weight": { "type": "number", "minimum": 0.0 },
            "dynamics_weight": { "type": "number", "minimum": 0.0 },
            "regularization_weight": { "type": "number", "minimum": 0.0 },
            "track_roles": {
                "type": "object",
                "additionalProperties": {
                    "type": "string",
                    "enum": ["lead", "vocal", "drums", "bass", "harmony", "pad", "fx", "other"]
                }
            }
        }
    })
}

pub fn automix_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: "daw_automix_start".to_string(),
            description: "Start a bounded deterministic multi-track Auto-Mix and mastering collaboration session.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["start_tick", "end_tick"],
                "properties": {
                    "target": automix_target_schema(),
                    "track_ids": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 1 }
                    },
                    "locked_track_ids": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 1 }
                    },
                    "track_roles": {
                        "type": "object",
                        "additionalProperties": {
                            "type": "string",
                            "enum": ["lead", "vocal", "drums", "bass", "harmony", "pad", "fx", "other"]
                        }
                    },
                    "allow_pan_adjust": { "type": "boolean" },
                    "allow_eq_adjust": { "type": "boolean" },
                    "allow_send_adjust": { "type": "boolean" },
                    "allow_master_fx_adjust": { "type": "boolean" },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000, "maximum": 384000 },
                    "render_seed": { "type": "integer", "minimum": 0 },
                    "optimizer_seed": { "type": "integer", "minimum": 0 },
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "max_iterations": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": HARD_AUTOMIX_MAX_ITERATIONS
                    },
                    "max_total_render_secs": {
                        "type": "number",
                        "exclusiveMinimum": 0.0,
                        "maximum": HARD_AUTOMIX_MAX_TOTAL_RENDER_SECS
                    },
                    "target_loss_threshold": { "type": "number", "minimum": 0.0 },
                    "patience": { "type": "integer", "minimum": 1 },
                    "policy": { "type": "object" },
                    "rollback_on_non_convergence": { "type": "boolean" },
                    "run_immediately": { "type": "boolean" },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "label": { "type": "string", "minLength": 1 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_automix_step".to_string(),
            description: "Advance an active Auto-Mix session by up to max_steps deterministic iterations.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "session_id": { "type": "integer", "minimum": 1 },
                    "max_steps": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": MAX_AUTOMIX_STEP_BATCH_SIZE
                    }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_automix_status".to_string(),
            description: "Query the current or latest Auto-Mix session snapshot without side effects.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "session_id": { "type": "integer", "minimum": 1 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_automix_preview".to_string(),
            description: "Switch Auto-Mix A/B preview slot or candidate index and export its DiffOverlaySnapshot.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["slot"],
                "properties": {
                    "session_id": { "type": "integer", "minimum": 1 },
                    "slot": { "type": "string", "enum": ["baseline_a", "candidate_b"] },
                    "candidate_index": { "type": "integer", "minimum": 0, "maximum": 2 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_automix_apply".to_string(),
            description: "Atomically apply the selected feasible Auto-Mix candidate with optimistic concurrency verification.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "session_id": { "type": "integer", "minimum": 1 },
                    "candidate_index": { "type": "integer", "minimum": 0, "maximum": 2 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "label": { "type": "string", "minLength": 1 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_automix_rollback".to_string(),
            description: "Discard an uncommitted Auto-Mix session with zero pollution or roll back an applied session to its base revision.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "session_id": { "type": "integer", "minimum": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "label": { "type": "string", "minLength": 1 }
                }
            }),
        },
    ]
}

pub fn automix_session_resource_descriptor() -> ResourceDescriptor {
    ResourceDescriptor {
        uri: RESOURCE_AUTOMIX_SESSION.to_string(),
        name: "Auto-Mix Session".to_string(),
        description: "Current or latest multi-track Auto-Mix session snapshot, masking diagnostics, Top-3 candidates, and diff overlay.".to_string(),
        mime_type: "application/json".to_string(),
    }
}

pub fn session_tool_descriptors() -> Vec<ToolDescriptor> {
    let mut tools = audio_to_patch_tool_descriptors();
    tools.extend(automix_tool_descriptors());
    tools
}

pub fn session_resource_descriptors() -> Vec<ResourceDescriptor> {
    vec![
        audio_to_patch_session_resource_descriptor(),
        automix_session_resource_descriptor(),
    ]
}
