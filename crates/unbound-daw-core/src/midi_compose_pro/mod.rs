pub mod multi_clip;
pub mod scale_lock;
pub mod transforms;

#[cfg(test)]
mod tests;

pub use multi_clip::{
    ClipEditRole, ClipKey, GlobalMidiNoteView, JointNoteRef, MidiComposeProError, MultiClipSession,
    MultiClipSlot, clip_notes_fingerprint,
};
pub use scale_lock::{
    DEFAULT_CUSTOM_SCALE_MASK, FULL_CHROMATIC_MASK, ForceScaleDirection, ForceToScaleConfig,
    ForceToScalePlan, MIDI_MAX_PITCH, MIDI_MIN_PITCH, MIDI_PITCH_COUNT, SEMITONES_PER_OCTAVE,
    ScaleFoldProjection, ScaleFoldRow, ScaleKind, ScaleLockConfig, ScaleLockMode,
    plan_force_to_scale,
};
pub use transforms::{
    ChordInversionDirection, CleanupConfig, DEFAULT_CHORD_WINDOW_TICKS, DEFAULT_STRUM_STEP_TICKS,
    HumanizeConfig, LegatoConfig, MAX_GROOVE_QUANTIZE_PCT, MAX_HUMANIZE_DURATION_JITTER_PCT,
    MAX_HUMANIZE_TIMING_JITTER_TICKS, MAX_HUMANIZE_VELOCITY_JITTER, MAX_STRUM_STEP_TICKS,
    MAX_VELOCITY_SLOPE_PCT, MIDI_VELOCITY_MAX, MIDI_VELOCITY_MIN, MIN_STRUM_STEP_TICKS,
    MIN_VELOCITY_SLOPE_PCT, NoteTransformPlan, StrumConfig, StrumCurve, StrumDirection,
    TimeScaleMode, plan_chord_inversion, plan_cleanup, plan_humanize, plan_legato,
    plan_reverse_horizontal, plan_strum, plan_time_scale,
};
