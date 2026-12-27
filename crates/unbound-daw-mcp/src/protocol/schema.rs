use serde_json::{Value, json};

use crate::optimizer::HARD_MAX_ITERATIONS;
use crate::protocol::session_schema::{session_resource_descriptors, session_tool_descriptors};
use crate::protocol::{ResourceDescriptor, ToolDescriptor};

pub use crate::protocol::session_schema::RESOURCE_AUTOMIX_SESSION;
pub use crate::tools::optimize::RESOURCE_AUDIO_TO_PATCH_SESSION;

pub const RESOURCE_PROJECT_SNAPSHOT: &str = "daw://project/snapshot";
pub const RESOURCE_PROJECT_TRACKS: &str = "daw://project/tracks";
pub const RESOURCE_PROJECT_HISTORY: &str = "daw://project/history";
pub const RESOURCE_DSP_REGISTRY: &str = "daw://dsp/registry";
pub const RESOURCE_PREVIEW_STATUS: &str = "daw://preview/status";
pub const RESOURCE_PREVIEW_DIFF_OVERLAY: &str = "daw://preview/diff_overlay";
pub const RESOURCE_TELEMETRY_LAST_REPORT: &str = "daw://telemetry/last_report";

pub fn all_resource_descriptors() -> Vec<ResourceDescriptor> {
    let mut resources = vec![
        ResourceDescriptor {
            uri: RESOURCE_PROJECT_SNAPSHOT.to_string(),
            name: "Project Snapshot".to_string(),
            description: "Current immutable project snapshot, revision, and metadata.".to_string(),
            mime_type: "application/json".to_string(),
        },
        ResourceDescriptor {
            uri: RESOURCE_PROJECT_TRACKS.to_string(),
            name: "Project Tracks".to_string(),
            description:
                "Track mix summary including gain, pan, mute, solo, clips, and patch overview."
                    .to_string(),
            mime_type: "application/json".to_string(),
        },
        ResourceDescriptor {
            uri: RESOURCE_PROJECT_HISTORY.to_string(),
            name: "Project History".to_string(),
            description: "Undo/redo stack depths and read-only history entry summaries."
                .to_string(),
            mime_type: "application/json".to_string(),
        },
        ResourceDescriptor {
            uri: RESOURCE_DSP_REGISTRY.to_string(),
            name: "DSP Node Registry".to_string(),
            description: "Self-describing DSP node kinds, ports, and parameter specifications."
                .to_string(),
            mime_type: "application/json".to_string(),
        },
        ResourceDescriptor {
            uri: RESOURCE_PREVIEW_STATUS.to_string(),
            name: "Preview Session Status".to_string(),
            description: "Active A/B preview session metadata, selected slot, and diff summary."
                .to_string(),
            mime_type: "application/json".to_string(),
        },
        ResourceDescriptor {
            uri: RESOURCE_PREVIEW_DIFF_OVERLAY.to_string(),
            name: "Preview Diff Overlay Snapshot".to_string(),
            description: "Structured before/after ghost note and parameter diff overlay for the active preview session."
                .to_string(),
            mime_type: "application/json".to_string(),
        },
        ResourceDescriptor {
            uri: RESOURCE_TELEMETRY_LAST_REPORT.to_string(),
            name: "Last Acoustic Telemetry Report".to_string(),
            description: "Most recent headless offline render acoustic report and gate verdict."
                .to_string(),
            mime_type: "application/json".to_string(),
        },
    ];
    resources.extend(session_resource_descriptors());
    resources
}

fn empty_object_schema() -> Value {
    json!({
        "type": "object",
        "properties": {},
        "additionalProperties": false
    })
}

fn gate_policy_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "profile": {
                "type": "string",
                "enum": ["clean_mix", "saturated_sound_design", "custom"]
            },
            "min_rms_dbfs": { "type": "number" },
            "max_dc_offset": { "type": "number", "minimum": 0.0 },
            "max_true_peak_dbtp": { "type": "number" },
            "min_integrated_lufs": { "type": "number" },
            "max_integrated_lufs": { "type": "number" },
            "max_clip_sample_count": { "type": "integer", "minimum": 0 },
            "max_clip_ratio": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
            "max_nan_inf": { "type": "integer", "minimum": 0 },
            "max_step_delta": { "type": "number", "minimum": 0.0 },
            "band_assertions": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "low": {
                        "type": "object",
                        "additionalProperties": false,
                        "properties": {
                            "min_dbfs": { "type": "number" },
                            "max_dbfs": { "type": "number" }
                        }
                    },
                    "mid": {
                        "type": "object",
                        "additionalProperties": false,
                        "properties": {
                            "min_dbfs": { "type": "number" },
                            "max_dbfs": { "type": "number" }
                        }
                    },
                    "high": {
                        "type": "object",
                        "additionalProperties": false,
                        "properties": {
                            "min_dbfs": { "type": "number" },
                            "max_dbfs": { "type": "number" }
                        }
                    }
                }
            }
        }
    })
}

fn target_features_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "spectral_centroid_hz": { "type": "number", "exclusiveMinimum": 0.0 },
            "spectral_rolloff_85_hz": { "type": "number", "exclusiveMinimum": 0.0 },
            "attack_time_ms": { "type": "number", "minimum": 0.0 },
            "decay_time_ms": { "type": "number", "minimum": 0.0 },
            "envelope_crest_factor": { "type": "number" },
            "integrated_lufs": { "type": "number" },
            "fundamental_hz": { "type": "number", "exclusiveMinimum": 0.0 },
            "min_fundamental_confidence": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
            "band_energies": {
                "type": "object",
                "required": ["low_dbfs", "mid_dbfs", "high_dbfs"],
                "properties": {
                    "low_dbfs": { "type": "number" },
                    "mid_dbfs": { "type": "number" },
                    "high_dbfs": { "type": "number" }
                }
            },
            "spectral_bands": {
                "type": "object",
                "required": [
                    "sub_bass_dbfs",
                    "bass_dbfs",
                    "low_mid_dbfs",
                    "high_mid_dbfs",
                    "presence_dbfs",
                    "brilliance_dbfs"
                ],
                "properties": {
                    "sub_bass_dbfs": { "type": "number" },
                    "bass_dbfs": { "type": "number" },
                    "low_mid_dbfs": { "type": "number" },
                    "high_mid_dbfs": { "type": "number" },
                    "presence_dbfs": { "type": "number" },
                    "brilliance_dbfs": { "type": "number" }
                }
            }
        }
    })
}

fn feature_weights_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "spectral_centroid": { "type": "number", "minimum": 0.0 },
            "spectral_rolloff_85": { "type": "number", "minimum": 0.0 },
            "envelope": { "type": "number", "minimum": 0.0 },
            "integrated_lufs": { "type": "number", "minimum": 0.0 },
            "fundamental": { "type": "number", "minimum": 0.0 },
            "band_energies": { "type": "number", "minimum": 0.0 },
            "spectral_bands": { "type": "number", "minimum": 0.0 }
        }
    })
}

pub fn all_tool_descriptors() -> Vec<ToolDescriptor> {
    let mut tools = vec![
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
    ];
    tools.extend(session_tool_descriptors());
    tools
}
