use serde_json::json;

use crate::protocol::ToolDescriptor;

pub const TOOL_PERF_PROFILE_PROJECT: &str = "daw_perf_profile_project";
pub const TOOL_PERF_STRESS_GATE: &str = "daw_perf_stress_gate";
pub const TOOL_EXPORT_STEMS_DELIVERY: &str = "daw_export_stems_delivery";
pub const TOOL_RECOVERY_AUDIT: &str = "daw_recovery_audit";

pub fn perf_export_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: TOOL_PERF_PROFILE_PROJECT.to_string(),
            description: "Run headless chunked render profiling on the active project, returning RTF, block latency percentiles (p50/p95/p99), track CPU hotspot ranking, and structured freeze/optimization suggestions.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "sample_rate_hz": { "type": "integer", "minimum": 8000, "maximum": 192000 },
                    "buffer_frames": { "type": "integer", "enum": [64, 128, 256, 512, 1024, 2048] },
                    "duration_secs": { "type": "number", "exclusiveMinimum": 0.0, "maximum": 30.0 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: TOOL_PERF_STRESS_GATE.to_string(),
            description: "Run deterministic real-time latency and acoustic safety gate checks on the active project (with optional track multiplier stress scaling), verifying p99 budget compliance, zero NaN/Inf, zero clipping, and suggesting a safe buffer size.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "sample_rate_hz": { "type": "integer", "minimum": 8000, "maximum": 192000 },
                    "buffer_frames": { "type": "integer", "enum": [64, 128, 256, 512, 1024, 2048] },
                    "duration_secs": { "type": "number", "exclusiveMinimum": 0.0, "maximum": 30.0 },
                    "track_multiplier": { "type": "integer", "minimum": 1, "maximum": 16 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: TOOL_EXPORT_STEMS_DELIVERY.to_string(),
            description: "Atomically export headless stereo WAV stems and/or master mix to an output directory with integrated LUFS, true peak dBTP, DC offset, clipping count, and target loudness deviation audits.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["output_dir"],
                "properties": {
                    "output_dir": { "type": "string", "minLength": 1 },
                    "export_mode": { "type": "string", "enum": ["all_tracks", "selected_tracks", "master_only"] },
                    "track_ids": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 1 }
                    },
                    "include_master": { "type": "boolean" },
                    "sample_rate_hz": { "type": "integer", "minimum": 8000, "maximum": 192000 },
                    "duration_secs": { "type": "number", "exclusiveMinimum": 0.0, "maximum": 60.0 },
                    "target_lufs": { "type": "number", "minimum": -60.0, "maximum": 0.0 },
                    "max_true_peak_dbtp": { "type": "number", "minimum": -24.0, "maximum": 6.0 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "mode": { "type": "string", "enum": ["commit", "preview"] }
                }
            }),
        },
        ToolDescriptor {
            name: TOOL_RECOVERY_AUDIT.to_string(),
            description: "Perform a strictly read-only integrity audit of a project persistence file and/or autosave backup directory, verifying checksums, revisions, load warnings, and recovery readiness.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "project_path": { "type": "string", "minLength": 1 },
                    "autosave_dir": { "type": "string", "minLength": 1 }
                }
            }),
        },
    ]
}
