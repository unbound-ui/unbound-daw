pub mod chord_pads;
pub mod commands;
pub mod notation;
pub mod recommender;
pub mod types;
pub mod voice_leading;

#[cfg(test)]
mod tests;

pub use chord_pads::{render_pad_to_midi_notes, render_timeline_to_midi_notes};
pub use commands::{
    HarmonyCommand, HarmonyHistory, HarmonyUndoRecord, apply_harmony_command,
    load_harmony_assistant_state, redo_harmony_record, store_harmony_assistant_state,
    undo_harmony_record, validate_harmony_chord, validate_harmony_state, validate_pad_play_mode,
    validate_pad_slot, validate_voice_leading_config,
};
pub use notation::{
    format_chord_symbol, format_chord_zh, format_key_zh, format_pitch_class, format_roman_numeral,
    quality_symbol,
};
pub use recommender::{ChordSuggestion, default_pad_bank_for_key, suggest_next_chords};
pub use types::{
    AccidentalPreference, CHORD_PAD_COUNT, ChordPadBank, ChordPadSlot, ChordQuality, ChordTension,
    DEFAULT_VOICING_MAX_MIDI, DEFAULT_VOICING_MIN_MIDI, HARMONY_ASSISTANT_EXTENSION_KEY,
    HarmonicFunction, HarmonyAssistantState, HarmonyChord, HarmonyError, HarmonyEventId,
    HarmonyTimelineEvent, KeyMode, KeySignature, MAX_ARP_OCTAVES, MAX_CHORD_INVERSION,
    MAX_CHORD_TENSIONS, MAX_GATE_RATIO, MAX_HARMONY_EVENTS, MAX_MIDI_PITCH, MAX_PAD_OCTAVE_SHIFT,
    MAX_STRUM_SPREAD_TICKS, MAX_VELOCITY_DECAY, MAX_VOICING_VOICES, MIN_ARP_OCTAVES,
    MIN_GATE_RATIO, MIN_PAD_OCTAVE_SHIFT, MIN_VOICING_VOICES, PadPlayMode, PadRhythmPreset,
    VoiceLeadingConfig, VoiceLeadingResult, VoicingRange,
};
pub use voice_leading::{
    count_parallel_intervals, solve_progression, solve_voice_leading, total_progression_distance,
};
