pub mod error;
pub mod rules;
pub mod solver;
pub mod types;

#[cfg(test)]
mod tests;

pub use error::VoiceLeadingError;
pub use rules::{
    TransitionEvaluation, count_voice_crossings, evaluate_full_diagnostics,
    evaluate_static_voicing_cost, evaluate_transition, is_hidden_fifth_or_octave,
    is_parallel_fifth, is_parallel_octave, is_same_direction_motion, satisfies_satb_spacing,
    validate_request,
};
pub use solver::solve_voice_leading;
pub use types::{
    ALTO_LOW_RANGE, ALTO_RANGE, BASS_LOW_RANGE, BASS_RANGE, CHORD_MASK_FULL_12, ChordSpan,
    KeyContext, LeadPitchPoint, MAX_UPPER_VOICE_SPACING, PENALTY_HIDDEN_FIFTH_OCTAVE,
    PENALTY_PARALLEL_FIFTH, PENALTY_PARALLEL_OCTAVE, PENALTY_UNRESOLVED_LEADING_TONE,
    SOPRANO_HIGH_RANGE, SOPRANO_RANGE, TENOR_LOW_RANGE, TENOR_RANGE, VoiceLeadingDiagnostics,
    VoiceLeadingRequest, VoiceLeadingSolution, VoiceMode, VoicePart, VoiceRange, VoiceWeights,
    VoicedChord,
};
