use serde_json::{Value, json};

use crate::error::McpError;
use crate::music_theory::{counterpoint, harmony, rhythm, section};
use crate::protocol::ToolDescriptor;
use crate::service::McpSessionHost;

pub fn theory_generate_sections(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    section::generate_sections(host, arguments)
}

pub fn theory_generate_harmony(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    harmony::generate_harmony(host, arguments)
}

pub fn theory_generate_counterpoint(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    counterpoint::generate_counterpoint(host, arguments)
}

pub fn theory_generate_drum_groove(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    rhythm::generate_drum_groove(host, arguments)
}

fn execution_mode_schema() -> Value {
    json!({
        "type": "string",
        "enum": ["commit", "preview"]
    })
}

fn genre_schema() -> Value {
    json!({
        "type": "string",
        "enum": ["pop", "edm", "jazz", "cinematic", "lo_fi"]
    })
}

fn scale_mode_schema() -> Value {
    json!({
        "type": "string",
        "enum": [
            "major",
            "minor",
            "ionian",
            "dorian",
            "phrygian",
            "lydian",
            "mixolydian",
            "aeolian",
            "locrian"
        ]
    })
}

pub fn music_theory_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: "daw_theory_generate_sections".to_string(),
            description: "Generate deterministic song sections, energy curve, and section markers from genre templates with optional dry_run preview and atomic TransactionBus commit.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["genre", "total_bars", "seed"],
                "properties": {
                    "genre": genre_schema(),
                    "total_bars": { "type": "integer", "minimum": 4, "maximum": 256 },
                    "bpm": { "type": "number", "minimum": 20.0, "maximum": 400.0 },
                    "time_signature_numerator": { "type": "integer", "minimum": 1, "maximum": 32 },
                    "time_signature_denominator": { "type": "integer", "enum": [1, 2, 4, 8, 16, 32] },
                    "seed": { "type": "integer", "minimum": 0 },
                    "track_id": { "type": "integer", "minimum": 1 },
                    "track_name": { "type": "string", "minLength": 1 },
                    "set_loop_region": { "type": "boolean" },
                    "dry_run": { "type": "boolean" },
                    "label": { "type": "string", "minLength": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "execution_mode": execution_mode_schema()
                }
            }),
        },
        ToolDescriptor {
            name: "daw_theory_generate_harmony".to_string(),
            description: "Generate deterministic diatonic or jazz chord progressions with church modes, secondary dominants, tritone substitution, and voice-leading jump minimization.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["key", "bars", "seed"],
                "properties": {
                    "key": { "type": "string", "minLength": 1 },
                    "mode": scale_mode_schema(),
                    "bars": { "type": "integer", "minimum": 1, "maximum": 128 },
                    "chords_per_bar": { "type": "integer", "minimum": 1, "maximum": 2 },
                    "style": genre_schema(),
                    "allow_secondary_dominants": { "type": "boolean" },
                    "allow_tritone_substitution": { "type": "boolean" },
                    "min_pitch": { "type": "integer", "minimum": 0, "maximum": 115 },
                    "max_pitch": { "type": "integer", "minimum": 12, "maximum": 127 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "track_id": { "type": "integer", "minimum": 1 },
                    "track_name": { "type": "string", "minLength": 1 },
                    "clip_name": { "type": "string", "minLength": 1 },
                    "start_bar": { "type": "integer", "minimum": 0 },
                    "dry_run": { "type": "boolean" },
                    "label": { "type": "string", "minLength": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "execution_mode": execution_mode_schema()
                }
            }),
        },
        ToolDescriptor {
            name: "daw_theory_generate_counterpoint".to_string(),
            description: "Generate deterministic melody, counter-melody, or bassline MIDI clips from a harmony track/clip or inline chord progression with pitch range bounds, tension limits, and zero parallel 5th/8ve violations.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["role", "key", "seed"],
                "properties": {
                    "role": {
                        "type": "string",
                        "enum": ["melody", "counter_melody", "bassline"]
                    },
                    "key": { "type": "string", "minLength": 1 },
                    "scale_mode": scale_mode_schema(),
                    "harmony_track_id": { "type": "integer", "minimum": 1 },
                    "harmony_clip_id": { "type": "integer", "minimum": 1 },
                    "chord_progression": {
                        "type": "array",
                        "minItems": 1,
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["root", "quality"],
                            "properties": {
                                "root": { "type": "string", "minLength": 1 },
                                "quality": {
                                    "type": "string",
                                    "enum": [
                                        "major",
                                        "minor",
                                        "diminished",
                                        "augmented",
                                        "dominant7",
                                        "major7",
                                        "minor7",
                                        "half_diminished7",
                                        "diminished7"
                                    ]
                                },
                                "bars": { "type": "integer", "minimum": 1, "maximum": 32 }
                            }
                        }
                    },
                    "min_pitch": { "type": "integer", "minimum": 0, "maximum": 126 },
                    "max_pitch": { "type": "integer", "minimum": 1, "maximum": 127 },
                    "max_tension_ratio": { "type": "number", "minimum": 0.0, "maximum": 0.5 },
                    "density": { "type": "number", "minimum": 0.1, "maximum": 1.0 },
                    "seed": { "type": "integer", "minimum": 0 },
                    "track_id": { "type": "integer", "minimum": 1 },
                    "track_name": { "type": "string", "minLength": 1 },
                    "clip_name": { "type": "string", "minLength": 1 },
                    "dry_run": { "type": "boolean" },
                    "label": { "type": "string", "minLength": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "execution_mode": execution_mode_schema()
                }
            }),
        },
        ToolDescriptor {
            name: "daw_theory_generate_drum_groove".to_string(),
            description: "Generate deterministic drum.kit MIDI grooves with style templates, swing, syncopation density, snare ghost notes, and end-of-section fills.".to_string(),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["style", "bars", "seed"],
                "properties": {
                    "style": {
                        "type": "string",
                        "enum": ["pop", "edm", "jazz", "cinematic", "lo_fi", "funk", "rock", "trap"]
                    },
                    "bars": { "type": "integer", "minimum": 1, "maximum": 128 },
                    "swing": { "type": "number", "minimum": 0.0, "maximum": 0.5 },
                    "syncopation": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                    "ghost_note_density": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                    "fill_bars": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 1 }
                    },
                    "seed": { "type": "integer", "minimum": 0 },
                    "track_id": { "type": "integer", "minimum": 1 },
                    "track_name": { "type": "string", "minLength": 1 },
                    "clip_name": { "type": "string", "minLength": 1 },
                    "start_bar": { "type": "integer", "minimum": 0 },
                    "dry_run": { "type": "boolean" },
                    "label": { "type": "string", "minLength": 1 },
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "execution_mode": execution_mode_schema()
                }
            }),
        },
    ]
}
