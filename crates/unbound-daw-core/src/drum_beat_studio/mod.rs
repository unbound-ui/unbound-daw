pub mod error;
pub mod euclidean;
pub mod groove;
pub mod persistence;
pub mod sample_selector;
pub mod sequencer;
pub mod types;

#[cfg(test)]
mod tests;

pub use error::DrumBeatStudioError;
pub use euclidean::{apply_euclidean_to_lane, generate_euclidean_pattern};
pub use groove::{apply_groove_to_hit, extract_groove_from_hits};
pub use persistence::{load_from_project, save_to_project};
pub use sample_selector::{select_sample_slot, splitmix64};
pub use sequencer::{bake_hits_to_midi_clip, compile_pattern_to_hits};
pub use types::{
    BASE_DRUM_MIDI_PITCH, BeatGrooveTemplate, BeatStepCell, ChokeGroup, DEFAULT_GATE_BP,
    DRUM_BEAT_STUDIO_EXTENSION_KEY, DRUM_BEAT_STUDIO_SCHEMA_VERSION, DrumBeatPattern,
    DrumBeatStudioState, DrumPadSource, DrumPadSpec, EuclideanConfig, GrooveId, MAX_CHOKE_GROUP,
    MAX_GATE_BP, MAX_MUTE_GROUP, MAX_PROBABILITY_BP, MAX_RATCHET_COUNT, MAX_STEP_COUNT,
    MAX_SWING_BP, MIN_GATE_BP, MIN_SWING_BP, MuteGroup, PADS_PER_BANK, PadBankId, PadId,
    PadStepLane, PatternId, RatchetVelocityCurve, RoundRobinMode, SampleSlotRef, ScheduledDrumHit,
    SelectedSampleSlot, StepDivision, TOTAL_PAD_COUNT, VelocitySampleLayer,
    validate_groove_template, validate_pattern_step_count,
};
