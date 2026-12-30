pub mod ast;
pub mod jianpu;
pub mod persist;
pub mod quantizer;
pub mod spelling;
pub mod transpose;
pub mod voice_split;

#[cfg(test)]
mod tests;

pub use ast::{
    AccidentalKind, ArticulationKind, BarlineStyle, ChordQuality, ChordSymbolEvent, ClefPolicy,
    DurationKind, DynamicMarking, GlobalMarking, InstrumentProfile, JianpuDegree, JianpuMode,
    KeySignature, LyricSyllable, NOTATION_SCHEMA_VERSION, NOTATION_STUDIO_EXTENSION_KEY,
    NotationDocument, NotationEvent, NotationEventKind, NotationMeasure, NotationModelError,
    PartId, PitchLetter, ScaleMode, ScorePart, SpelledPitch, StaffIndex, TranspositionPreset,
    TupletGroup, VoiceLane,
};
pub use jianpu::{duration_to_jianpu_rhythm, map_to_jianpu};
pub use persist::{NotationStudioState, load_notation_studio_state, store_notation_studio_state};
pub use quantizer::{
    DecomposedDuration, GridKind, GridSnapResult, InputMidiNote, QuantizerConfig,
    decompose_duration, quantize_clip_to_document, quantize_notes_to_part, snap_dual_grid,
    strong_beat_boundaries,
};
pub use spelling::{spell_sequence_viterbi, spell_single_pitch};
pub use transpose::{
    TranspositionSpec, instrument_for_preset, sounding_to_written, transpose_key_signature,
    written_to_sounding,
};
pub use voice_split::{
    AssignedSpan, DEFAULT_GRAND_STAFF_SPLIT_PITCH, DEFAULT_HYSTERESIS_SEMITONES, RawQuantizedSpan,
    VoiceSplitConfig, assign_staff_with_hysteresis, split_voices_and_staves,
};
