mod e7_tools;
mod tools;

use serde_json::{Value, json};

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

pub(super) fn empty_object_schema() -> Value {
    json!({
        "type": "object",
        "properties": {},
        "additionalProperties": false
    })
}

pub(crate) fn gate_policy_schema() -> Value {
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

pub(super) fn target_features_schema() -> Value {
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

pub(super) fn feature_weights_schema() -> Value {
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
    let mut tools = tools::core_tool_descriptors();
    tools.extend(session_tool_descriptors());
    tools.extend(e7_tools::e7_tool_descriptors());
    tools.extend(crate::tools::freeze::e8_freeze_tool_descriptors());
    tools.extend(crate::midi_expr::midi_expr_tool_descriptors());
    tools.extend(crate::music_theory::music_theory_tool_descriptors());
    tools.extend(crate::sampler_mastering::sampler_mastering_tool_descriptors());
    tools.extend(crate::perf_export::perf_export_tool_descriptors());
    tools.extend(crate::patch_synth_v2::patch_synth_v2_tool_descriptors());
    tools.extend(crate::semantic_timbre::semantic_timbre_tool_descriptors());
    tools.extend(crate::ref_master_mix::ref_master_mix_tool_descriptors());
    tools.extend(crate::tiered_query::tiered_query_tool_descriptors());
    tools.extend(crate::batch_plan_preview::batch_plan_tool_descriptors());
    tools.extend(crate::tools::mcp_v2::journal_tool_descriptors());
    tools
}
