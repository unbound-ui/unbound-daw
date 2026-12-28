use serde_json::json;
use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;
use unbound_daw_core::tempo_map::{
    MAX_AUDIO_STRETCH_RATIO_MILLI, MIN_AUDIO_STRETCH_RATIO_MILLI, TEMPO_WRITE_MAX_BPM_MILLI,
    TEMPO_WRITE_MIN_BPM_MILLI,
};

use crate::protocol::ToolDescriptor;
use crate::protocol::schema::gate_policy_schema;

pub(super) fn e7_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: "daw_tempo_map_get".to_string(),
            description: "Query current TempoMap tempo points, time signature points, and optional tick evaluations.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "mode": { "type": "string", "enum": ["commit", "preview"] },
                    "query_ticks": {
                        "type": "array",
                        "maxItems": 64,
                        "items": { "type": "integer", "minimum": 0 }
                    }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_tempo_map_set_points".to_string(),
            description: "Atomically apply TempoWriteOp operations to the project TempoMap with optimistic concurrency and undo support.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["ops"],
                "properties": {
                    "ops": { "type": "array", "minItems": 1, "items": { "type": "object" } },
                    "mode": { "type": "string", "enum": ["commit", "preview"] },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "label": { "type": "string", "minLength": 1 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_time_signature_set_points".to_string(),
            description: "Atomically apply TimeSignatureWriteOp operations to the project TempoMap with bar-boundary validation.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["ops"],
                "properties": {
                    "ops": { "type": "array", "minItems": 1, "items": { "type": "object" } },
                    "mode": { "type": "string", "enum": ["commit", "preview"] },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "label": { "type": "string", "minLength": 1 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_clip_set_stretch_mode".to_string(),
            description: "Set an audio clip's time-stretch mode (off, wsola, transient_phase_vocoder), ratio, and optional source BPM atomically.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["track_id", "clip_id", "stretch_mode"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "clip_id": { "type": "integer", "minimum": 1 },
                    "stretch_mode": {
                        "type": "string",
                        "enum": ["off", "wsola", "transient_phase_vocoder"]
                    },
                    "stretch_ratio_milli": {
                        "type": "integer",
                        "minimum": MIN_AUDIO_STRETCH_RATIO_MILLI,
                        "maximum": MAX_AUDIO_STRETCH_RATIO_MILLI
                    },
                    "source_bpm_milli": {
                        "type": "integer",
                        "minimum": TEMPO_WRITE_MIN_BPM_MILLI,
                        "maximum": TEMPO_WRITE_MAX_BPM_MILLI
                    },
                    "mode": { "type": "string", "enum": ["commit", "preview"] },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "label": { "type": "string", "minLength": 1 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_reference_analyze_profile".to_string(),
            description: "Deterministically analyze a local WAV, project audio asset, or inline stereo PCM into a cached ReferenceAcousticProfile.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["source"],
                "properties": {
                    "source": {
                        "oneOf": [
                            {
                                "type": "object",
                                "additionalProperties": false,
                                "required": ["kind", "path"],
                                "properties": {
                                    "kind": { "const": "wav_path" },
                                    "path": { "type": "string", "minLength": 1 }
                                }
                            },
                            {
                                "type": "object",
                                "additionalProperties": false,
                                "required": ["kind", "asset_id"],
                                "properties": {
                                    "kind": { "const": "project_asset_id" },
                                    "asset_id": { "type": "integer", "minimum": 1 }
                                }
                            },
                            {
                                "type": "object",
                                "additionalProperties": false,
                                "required": ["kind", "left", "right", "sample_rate_hz"],
                                "properties": {
                                    "kind": { "const": "inline_pcm" },
                                    "left": { "type": "array", "minItems": 1, "items": { "type": "number" } },
                                    "right": { "type": "array", "minItems": 1, "items": { "type": "number" } },
                                    "sample_rate_hz": { "type": "integer", "minimum": 8000, "maximum": 384000 }
                                }
                            }
                        ]
                    },
                    "section_bars": { "type": "integer", "minimum": 1, "maximum": 16 },
                    "bpm_milli": {
                        "type": "integer",
                        "minimum": TEMPO_WRITE_MIN_BPM_MILLI,
                        "maximum": TEMPO_WRITE_MAX_BPM_MILLI
                    }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_arrangement_propose_plan".to_string(),
            description: "Generate a read-only multi-track ArrangementProposalDiff guided by a ReferenceAcousticProfile without mutating project state.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["start_tick", "end_tick"],
                "properties": {
                    "reference_hash": { "type": "string", "minLength": 1 },
                    "reference_profile": { "type": "object" },
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "track_ids": { "type": "array", "items": { "type": "integer", "minimum": 1 } },
                    "locked_track_ids": { "type": "array", "items": { "type": "integer", "minimum": 1 } },
                    "track_roles": {
                        "type": "object",
                        "additionalProperties": {
                            "type": "string",
                            "enum": ["lead", "vocal", "drums", "bass", "harmony", "pad", "fx", "other"]
                        }
                    },
                    "max_gain_delta_db": { "type": "number", "minimum": 0.5, "maximum": 6.0 },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000, "maximum": 384000 },
                    "render_seed": { "type": "integer", "minimum": 0 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_mastering_propose_chain".to_string(),
            description: "Generate a read-only whitebox MasteringProposalDiff with hard true_peak_ceiling_dbtp <= -1.0 safety enforcement.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["start_tick", "end_tick"],
                "properties": {
                    "reference_hash": { "type": "string", "minLength": 1 },
                    "reference_profile": { "type": "object" },
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "target_lufs": { "type": "number" },
                    "true_peak_ceiling_dbtp": {
                        "type": "number",
                        "maximum": MAX_MASTERING_TRUE_PEAK_CEILING_DBTP
                    },
                    "max_eq_boost_db": { "type": "number", "minimum": 0.0, "maximum": 6.0 },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000, "maximum": 384000 },
                    "render_seed": { "type": "integer", "minimum": 0 }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_arrangement_preview_ab".to_string(),
            description: "Render an isolated sandbox A/B acoustic comparison for an arrangement proposal without mutating the main project.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["proposal_id"],
                "properties": {
                    "proposal_id": { "type": "integer", "minimum": 1 },
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000, "maximum": 384000 },
                    "render_seed": { "type": "integer", "minimum": 0 },
                    "policy": gate_policy_schema(),
                    "mount_preview_session": { "type": "boolean" }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_mastering_preview_ab".to_string(),
            description: "Render an isolated sandbox A/B acoustic comparison for a mastering proposal with true-peak ceiling enforcement.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["proposal_id"],
                "properties": {
                    "proposal_id": { "type": "integer", "minimum": 1 },
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "end_tick": { "type": "integer", "minimum": 1 },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000, "maximum": 384000 },
                    "render_seed": { "type": "integer", "minimum": 0 },
                    "policy": gate_policy_schema(),
                    "mount_preview_session": { "type": "boolean" }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_proposal_commit".to_string(),
            description: "Atomically commit a previewed, gate-passing arrangement or mastering proposal with explicit optimistic revision lock.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["proposal_id", "expected_revision"],
                "properties": {
                    "proposal_id": { "type": "integer", "minimum": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "label": { "type": "string", "minLength": 1 },
                    "allow_gate_warning": { "type": "boolean" }
                }
            }),
        },
        ToolDescriptor {
            name: "daw_proposal_rollback".to_string(),
            description: "Discard an uncommitted proposal/preview without touching project revision, or roll back a committed proposal to its base revision.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["proposal_id"],
                "properties": {
                    "proposal_id": { "type": "integer", "minimum": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "label": { "type": "string", "minLength": 1 }
                }
            }),
        },
    ]
}
