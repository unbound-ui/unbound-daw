use serde_json::json;

use crate::protocol::ToolDescriptor;

use super::budget::{MAX_RESPONSE_BUDGET_BYTES, MIN_RESPONSE_BUDGET_BYTES};
use super::clip_window::{MAX_CLIP_WINDOW_TRACKS, MAX_NOTES_PER_CLIP};
use super::track_slice::MAX_TRACK_SLICE_LIMIT;

pub fn tiered_query_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: "daw_query_project_outline".to_string(),
            description: "Query compact L0 project outline under 4 KiB regardless of track count."
                .to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "include_sandbox_slots": { "type": "boolean" }
                },
                "additionalProperties": false
            }),
        },
        ToolDescriptor {
            name: "daw_query_track_slice".to_string(),
            description: "Query paginated L1 track summaries with filter, projection mask, and byte budget."
                .to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "filter": {
                        "type": "object",
                        "properties": {
                            "bus_id": { "type": "integer", "minimum": 1, "maximum": 9007199254740991_u64 },
                            "only_unfrozen": { "type": "boolean" },
                            "mute_filter": { "type": "boolean" },
                            "solo_filter": { "type": "boolean" },
                            "name_contains": { "type": "string", "maxLength": 128 },
                            "active_in_tick_range": {
                                "type": "object",
                                "properties": {
                                    "start": { "type": "integer", "minimum": 0, "maximum": 9007199254740991_u64 },
                                    "end": { "type": "integer", "minimum": 1, "maximum": 9007199254740991_u64 }
                                },
                                "required": ["start", "end"],
                                "additionalProperties": false
                            },
                            "track_ids": {
                                "type": "array",
                                "maxItems": 256,
                                "items": { "type": "integer", "minimum": 1, "maximum": 9007199254740991_u64 }
                            }
                        },
                        "additionalProperties": false
                    },
                    "projection": {
                        "type": "string",
                        "enum": ["mix_only", "with_patch_kinds", "with_clip_headers"]
                    },
                    "limit": { "type": "integer", "minimum": 1, "maximum": MAX_TRACK_SLICE_LIMIT },
                    "cursor": { "type": "string", "maxLength": 64 },
                    "max_bytes": {
                        "type": "integer",
                        "minimum": MIN_RESPONSE_BUDGET_BYTES,
                        "maximum": MAX_RESPONSE_BUDGET_BYTES
                    }
                },
                "additionalProperties": false
            }),
        },
        ToolDescriptor {
            name: "daw_query_clip_window".to_string(),
            description: "Query L2 time-windowed clip, note, automation, and patch detail for up to 8 tracks."
                .to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "track_ids": {
                        "type": "array",
                        "minItems": 1,
                        "maxItems": MAX_CLIP_WINDOW_TRACKS,
                        "items": { "type": "integer", "minimum": 1, "maximum": 9007199254740991_u64 }
                    },
                    "tick_range": {
                        "type": "object",
                        "properties": {
                            "start": { "type": "integer", "minimum": 0, "maximum": 9007199254740991_u64 },
                            "end": { "type": "integer", "minimum": 1, "maximum": 9007199254740991_u64 }
                        },
                        "required": ["start", "end"],
                        "additionalProperties": false
                    },
                    "include_midi_notes": { "type": "boolean" },
                    "max_notes_per_clip": { "type": "integer", "minimum": 0, "maximum": MAX_NOTES_PER_CLIP },
                    "include_audio_clips": { "type": "boolean" },
                    "include_automation_points": { "type": "boolean" },
                    "include_patch_params": { "type": "boolean" },
                    "cursor": { "type": "string", "maxLength": 64 },
                    "max_bytes": {
                        "type": "integer",
                        "minimum": MIN_RESPONSE_BUDGET_BYTES,
                        "maximum": MAX_RESPONSE_BUDGET_BYTES
                    }
                },
                "required": ["track_ids", "tick_range"],
                "additionalProperties": false
            }),
        },
        ToolDescriptor {
            name: "daw_query_revision_delta".to_string(),
            description: "Query L3 incremental entity changes since a prior project revision."
                .to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "since_revision": { "type": "integer", "minimum": 0, "maximum": 9007199254740991_u64 },
                    "cursor": { "type": "string", "maxLength": 64 },
                    "max_events": { "type": "integer", "minimum": 1, "maximum": 256 },
                    "max_bytes": {
                        "type": "integer",
                        "minimum": MIN_RESPONSE_BUDGET_BYTES,
                        "maximum": MAX_RESPONSE_BUDGET_BYTES
                    }
                },
                "required": ["since_revision"],
                "additionalProperties": false
            }),
        },
    ]
}
