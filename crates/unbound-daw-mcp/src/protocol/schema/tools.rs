use serde_json::json;

use crate::optimizer::HARD_MAX_ITERATIONS;
use crate::protocol::ToolDescriptor;
use crate::protocol::schema::{
    empty_object_schema, feature_weights_schema, gate_policy_schema, target_features_schema,
};

pub(super) fn core_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: "daw_get_project_snapshot".to_string(),
            description: "Return the current immutable project snapshot and revision.".to_string(),
            input_schema: empty_object_schema(),
        },
        ToolDescriptor {
            name: "daw_list_tracks".to_string(),
            description: "List all tracks with mix settings, clip counts, and patch summaries.".to_string(),
            input_schema: empty_object_schema(),
        },
        ToolDescriptor {
            name: "daw_get_track_detail".to_string(),
            description: "Return full detail for a single track including clips, notes, sends, and patch graph.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_list_dsp_nodes".to_string(),
            description: "List all registered DSP node specs directly from DspNodeRegistry.".to_string(),
            input_schema: empty_object_schema(),
        },
        ToolDescriptor {
            name: "daw_get_history".to_string(),
            description: "Return undo/redo stack depths and history entry summaries.".to_string(),
            input_schema: empty_object_schema(),
        },
        ToolDescriptor {
            name: "daw_apply_transaction".to_string(),
            description: "Execute an atomic batch of core commands via TransactionBus with optional optimistic locking and commit/preview mode.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["label", "commands"],
                "properties": {
                    "label": { "type": "string", "minLength": 1 },
                    "commands": { "type": "array", "minItems": 1, "items": { "type": "object" } },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_upsert_track".to_string(),
            description: "Create a new track or update an existing track atomically.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "name": { "type": "string", "minLength": 1 },
                    "gain_db": { "type": "number" },
                    "pan": { "type": "number" },
                    "mute": { "type": "boolean" },
                    "solo": { "type": "boolean" },
                    "color_index": { "type": "integer", "minimum": 0 },
                    "patch": { "type": "object" },
                    "label": { "type": "string", "minLength": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_remove_track".to_string(),
            description: "Remove a track by ID atomically.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "label": { "type": "string", "minLength": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_set_track_mix".to_string(),
            description: "Update track mix parameters (name, mute, solo, gain_db, pan, color_index, output_target).".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "name": { "type": "string", "minLength": 1 },
                    "mute": { "type": "boolean" },
                    "solo": { "type": "boolean" },
                    "gain_db": { "type": "number" },
                    "pan": { "type": "number" },
                    "color_index": { "type": "integer", "minimum": 0 },
                    "output_target": { "type": "object" },
                    "label": { "type": "string", "minLength": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_upsert_midi_clip".to_string(),
            description: "Create a new MIDI clip or move/rename an existing MIDI clip on a track.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "start", "duration"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "clip_id": { "type": "integer", "minimum": 1 },
                    "name": { "type": "string", "minLength": 1 },
                    "start": { "type": "integer", "minimum": 0 },
                    "duration": { "type": "integer", "minimum": 1 },
                    "label": { "type": "string", "minLength": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_remove_midi_clip".to_string(),
            description: "Remove a MIDI clip from a track.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "clip_id"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "clip_id": { "type": "integer", "minimum": 1 },
                    "label": { "type": "string", "minLength": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_edit_midi_notes".to_string(),
            description: "Atomically add, update, and remove MIDI notes inside a clip, auto-allocating missing note IDs.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "clip_id"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "clip_id": { "type": "integer", "minimum": 1 },
                    "add": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["start_offset", "duration", "pitch", "velocity"],
                            "properties": {
                                "id": { "type": "integer", "minimum": 1 },
                                "start_offset": { "type": "integer", "minimum": 0 },
                                "duration": { "type": "integer", "minimum": 1 },
                                "pitch": { "type": "integer", "minimum": 0, "maximum": 127 },
                                "velocity": { "type": "integer", "minimum": 1, "maximum": 127 }
                            }
                        }
                    },
                    "update": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["id", "start_offset", "duration", "pitch", "velocity"],
                            "properties": {
                                "id": { "type": "integer", "minimum": 1 },
                                "start_offset": { "type": "integer", "minimum": 0 },
                                "duration": { "type": "integer", "minimum": 1 },
                                "pitch": { "type": "integer", "minimum": 0, "maximum": 127 },
                                "velocity": { "type": "integer", "minimum": 1, "maximum": 127 }
                            }
                        }
                    },
                    "remove": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 1 }
                    },
                    "label": { "type": "string", "minLength": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_set_patch_param".to_string(),
            description: "Set a validated whitebox DSP node parameter on a track patch.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "node_id", "key", "value"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "node_id": { "type": "integer", "minimum": 1 },
                    "key": { "type": "string", "minLength": 1 },
                    "value": { "type": "object" },
                    "label": { "type": "string", "minLength": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_set_patch_bypass".to_string(),
            description: "Toggle bypass state of a whitebox DSP node on a track patch.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "node_id", "bypass"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "node_id": { "type": "integer", "minimum": 1 },
                    "bypass": { "type": "boolean" },
                    "label": { "type": "string", "minLength": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_replace_track_patch".to_string(),
            description: "Replace the entire validated PatchGraph on a track atomically.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "patch"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "patch": { "type": "object" },
                    "label": { "type": "string", "minLength": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_preview_begin".to_string(),
            description: "Start an isolated single active A/B preview session with an initial atomic transaction.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["label", "commands"],
                "properties": {
                    "label": { "type": "string", "minLength": 1 },
                    "commands": { "type": "array", "minItems": 1, "items": { "type": "object" } },
                    "expected_revision": { "type": "integer", "minimum": 0 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_preview_apply".to_string(),
            description: "Apply an additional atomic transaction step onto the active A/B preview session.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["label", "commands"],
                "properties": {
                    "label": { "type": "string", "minLength": 1 },
                    "commands": { "type": "array", "minItems": 1, "items": { "type": "object" } }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_preview_switch_slot".to_string(),
            description: "Switch the active audition slot between baseline_a and candidate_b without mutating project history.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["slot"],
                "properties": {
                    "slot": { "type": "string", "enum": ["baseline_a", "candidate_b"] }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_preview_diff".to_string(),
            description: "Return deterministic field-level DetailedProjectDiff for the active preview session.".to_string(),
            input_schema: empty_object_schema(),
        },
        ToolDescriptor {
            name: "daw_export_diff_overlay".to_string(),
            description: "Export a deterministic structured DiffOverlaySnapshot from the active preview session or two recorded project revisions.".to_string(),
            input_schema: json!({
                "oneOf": [
                    {
                        "type": "object",
                        "additionalProperties": false,
                        "required": ["source"],
                        "properties": {
                            "source": { "const": "preview" }
                        }
                    },
                    {
                        "type": "object",
                        "additionalProperties": false,
                        "required": ["source", "from_revision", "to_revision"],
                        "properties": {
                            "source": { "const": "revisions" },
                            "from_revision": { "type": "integer", "minimum": 0 },
                            "to_revision": { "type": "integer", "minimum": 0 }
                        }
                    }
                ]
            }),
        },
        ToolDescriptor {
            name: "daw_preview_commit".to_string(),
            description: "Atomically commit the active preview session to the TransactionBus with optimistic lock verification.".to_string(),
            input_schema: empty_object_schema(),
        },
        ToolDescriptor {
            name: "daw_preview_discard".to_string(),
            description: "Discard the active preview session with zero mutation to revision or undo/redo history.".to_string(),
            input_schema: empty_object_schema(),
        },
        ToolDescriptor {
            name: "daw_history_undo".to_string(),
            description: "Undo the most recent committed transaction on the project.".to_string(),
            input_schema: empty_object_schema(),
        },
        ToolDescriptor {
            name: "daw_history_redo".to_string(),
            description: "Redo the most recently undone transaction on the project.".to_string(),
            input_schema: empty_object_schema(),
        },
        ToolDescriptor {
            name: "daw_history_rollback_to_revision".to_string(),
            description: "Atomically roll back project state to a target historical revision.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["target_revision"],
                "properties": {
                    "target_revision": { "type": "integer", "minimum": 0 },
                    "label": { "type": "string", "minLength": 1 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_render_telemetry".to_string(),
            description: "Run deterministic headless offline rendering and evaluate acoustic telemetry against a configurable gate policy.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["start_tick", "end_tick"],
                "properties": {
                    "target": { "type": "string", "enum": ["current", "preview_a", "preview_b"] },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000, "maximum": 384000 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "max_duration_secs": { "type": "number", "exclusiveMinimum": 0.0 },
                    "policy": gate_policy_schema()
                }
            }),
        },
        ToolDescriptor {
            name: "daw_compare_preview_acoustics".to_string(),
            description: "Render baseline_a and candidate_b with identical seed and range, returning both acoustic reports, verdicts, and structured AcousticDelta.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["start_tick", "end_tick"],
                "properties": {
                    "sample_rate_hz": { "type": "integer", "minimum": 8000, "maximum": 384000 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "max_duration_secs": { "type": "number", "exclusiveMinimum": 0.0 },
                    "policy": gate_policy_schema()
                }
            }),
        },
        ToolDescriptor {
            name: "daw_auto_patch_optimize".to_string(),
            description: "Deterministically optimize whitebox DSP patch parameters toward target acoustic features with gate enforcement and safe rollback on non-convergence.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "target_features", "start_tick", "end_tick"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "node_ids": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 1 }
                    },
                    "param_keys": {
                        "type": "array",
                        "items": { "type": "string", "minLength": 1 }
                    },
                    "target_features": target_features_schema(),
                    "weights": feature_weights_schema(),
                    "sample_rate_hz": { "type": "integer", "minimum": 8000, "maximum": 384000 },
                    "render_seed": { "type": "integer", "minimum": 0 },
                    "optimizer_seed": { "type": "integer", "minimum": 0 },
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "max_iterations": { "type": "integer", "minimum": 1, "maximum": HARD_MAX_ITERATIONS },
                    "max_total_render_secs": { "type": "number", "exclusiveMinimum": 0.0 },
                    "target_distance_threshold": { "type": "number", "minimum": 0.0 },
                    "patience": { "type": "integer", "minimum": 1 },
                    "policy": gate_policy_schema(),
                    "apply_mode": { "type": "string", "enum": ["preview", "commit", "dry_run"] },
                    "rollback_on_non_convergence": { "type": "boolean" },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "label": { "type": "string", "minLength": 1 }
                }
            }),
        },
    ]
}
