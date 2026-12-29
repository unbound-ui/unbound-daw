pub mod counterpoint;
pub mod harmony;
pub mod rhythm;
pub mod section;
pub mod theory;
pub mod tools;

pub use theory::{
    ChordEvent, ChordQuality, Genre, InlineChordInput, ScaleMode, SplitMix64,
    has_parallel_fifth_or_octave, parse_key_pitch_class, pitch_class_name, scale_pitches_in_range,
    voice_lead_chord, voice_leading_distance,
};
pub use tools::{
    music_theory_tool_descriptors, theory_generate_counterpoint, theory_generate_drum_groove,
    theory_generate_harmony, theory_generate_sections,
};
