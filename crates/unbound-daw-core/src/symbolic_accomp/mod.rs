pub mod bass_pocket;
pub mod ensemble;
pub mod euclidean;
pub mod harmony_voicing;
pub mod sandbox_emitter;
pub mod types;

#[cfg(test)]
mod tests;

pub use bass_pocket::{
    GeneratedBassTrack, count_parallel_fifth_or_octave_violations, generate_bass_stream,
};
pub use ensemble::{generate_accompaniment, generate_variants};
pub use euclidean::{
    DrumLayerSpec, GeneratedDrumTrack, bjorklund, generate_drum_stream, preset_for_style,
    steps_per_bar_for_signature,
};
pub use harmony_voicing::{
    GeneratedHarmonyBundle, ScheduledChordSpan, generate_harmony_bundle, solve_smooth_voicing,
    synthesize_default_progression,
};
pub use sandbox_emitter::{
    SandboxEmitConfig, StagedVariantSummary, build_ensemble_stage_requests,
    emit_variants_to_sandbox,
};
pub use types::{
    AccompRole, AccompanimentEnsemble, AccompanimentQualityReport, AccompanimentRequest,
    BassPattern, ChordQuality, ChordSymbol, DEFAULT_AUTO_PROGRESSION_BARS, DrumVoice,
    EmptyProgressionPolicy, HarmonyTexture, MAX_BASS_MIDI_PITCH, MAX_HARMONY_MIDI_PITCH,
    MAX_PROGRESSION_BARS, MIN_BASS_MIDI_PITCH, MIN_HARMONY_MIDI_PITCH, PitchClass, ScaleMode,
    SplitMix64, StyleTemplate, SymbolicAccompError, SymbolicMidiEvent, TrackEventStream,
    VariantProfile, VoiceLeadingMetrics,
};
