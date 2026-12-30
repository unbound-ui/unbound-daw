use serde_json::json;

use crate::protocol::ToolDescriptor;

pub const TOOL_BATCH_PLAN_PREVIEW: &str = "daw_batch_plan_preview";
pub const TOOL_BATCH_PLAN_APPROVE: &str = "daw_batch_plan_approve";

pub fn batch_plan_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: String::from(TOOL_BATCH_PLAN_PREVIEW),
            description: String::from(
                "Validate and stage a multi-step macro plan (<=32 steps, <=256 commands) in an isolated sandbox and render a bounded acoustic preview window (<=15s) without mutating the live project.",
            ),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["plan_id", "steps"],
                "properties": {
                    "plan_id": {
                        "type": "string",
                        "minLength": 1,
                        "maxLength": 128
                    },
                    "expected_revision": {
                        "type": "integer",
                        "minimum": 0
                    },
                    "steps": {
                        "type": "array",
                        "minItems": 1,
                        "maxItems": 32,
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["title", "commands"],
                            "properties": {
                                "title": { "type": "string", "minLength": 1 },
                                "tool_name": { "type": "string", "minLength": 1 },
                                "commands": {
                                    "type": "array",
                                    "minItems": 1,
                                    "maxItems": 256,
                                    "items": {
                                        "type": "object",
                                        "additionalProperties": false,
                                        "properties": {
                                            "type": { "type": "string", "minLength": 1 }
                                        }
                                    }
                                }
                            }
                        }
                    },
                    "preview_window": {
                        "type": "object",
                        "additionalProperties": false,
                        "required": ["mode"],
                        "properties": {
                            "mode": {
                                "type": "string",
                                "enum": ["auto_affected_window", "explicit_range"]
                            },
                            "max_duration_secs": {
                                "type": "number",
                                "exclusiveMinimum": 0,
                                "maximum": 15
                            },
                            "start_tick": { "type": "integer", "minimum": 0 },
                            "end_tick": { "type": "integer", "minimum": 1 }
                        }
                    },
                    "sample_rate_hz": {
                        "type": "integer",
                        "minimum": 8000,
                        "maximum": 192000
                    },
                    "render_seed": {
                        "type": "integer",
                        "minimum": 0
                    },
                    "skip_acoustic_preview": {
                        "type": "boolean"
                    }
                }
            }),
        },
        ToolDescriptor {
            name: String::from(TOOL_BATCH_PLAN_APPROVE),
            description: String::from(
                "Approve and atomically commit a previously previewed macro plan (full or partial hunk selection) to the live project transaction bus.",
            ),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["plan_id", "transaction_id", "label"],
                "properties": {
                    "plan_id": {
                        "type": "string",
                        "minLength": 1,
                        "maxLength": 128
                    },
                    "transaction_id": {
                        "type": "integer",
                        "minimum": 1
                    },
                    "label": {
                        "type": "string",
                        "minLength": 1,
                        "maxLength": 256
                    },
                    "selection": {
                        "type": "object",
                        "additionalProperties": false,
                        "required": ["mode"],
                        "properties": {
                            "mode": {
                                "type": "string",
                                "enum": ["all", "partial"]
                            },
                            "selected_hunk_ids": {
                                "type": "array",
                                "maxItems": 256,
                                "items": { "type": "string", "minLength": 1 }
                            },
                            "selected_track_ids": {
                                "type": "array",
                                "maxItems": 128,
                                "items": { "type": "integer", "minimum": 1 }
                            }
                        }
                    },
                    "allow_gate_warning": {
                        "type": "boolean"
                    }
                }
            }),
        },
    ]
}
