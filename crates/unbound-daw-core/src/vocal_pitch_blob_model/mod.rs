pub mod alignment;
pub mod error;
pub mod harmony;
pub mod persistence;
pub mod types;

#[cfg(test)]
mod tests;

pub use alignment::{
    MAX_WARP_MS, MAX_WARP_PITCH_OFFSET_CENTS, MIN_WARP_PITCH_OFFSET_CENTS, MultitrackAlignConfig,
    TimeAlignWarpPoint,
};
pub use error::VocalPitchBlobModelError;
pub use harmony::{
    HarmonyVoiceRole, HarmonyVoiceSlotConfig, MAX_INTERVAL_SEMITONES, MAX_MICRO_DELAY_MS_Q4,
    MAX_PAN_Q12, MAX_SCALE_DEGREE_OFFSET, MIN_INTERVAL_SEMITONES, MIN_PAN_Q12,
    MIN_SCALE_DEGREE_OFFSET, default_harmony_voices,
};
pub use persistence::{VocalPitchHarmonyDocument, load_from_project};
pub use types::{
    BreathSibilanceMask, DEFAULT_MAJOR_SCALE_MASK_12, MAX_FORMANT_SHIFT_CENTS, MAX_GAIN_DB_Q8,
    MAX_MIDI_CENTS, MAX_PITCH_DRIFT_CENTS, MAX_Q12, MAX_RETUNE_SPEED_MS, MAX_ROOT_PC,
    MAX_VIBRATO_DEPTH_PCT, MAX_VIBRATO_RATE_MHZ, MIN_FORMANT_SHIFT_CENTS, MIN_GAIN_DB_Q8,
    MIN_MIDI_CENTS, MIN_PITCH_DRIFT_CENTS, SCALE_MASK_12_BITS, ScaleCorrectionMacro,
    VOCAL_HARMONY_VOICE_COUNT, VOCAL_PITCH_HARMONY_SCHEMA_KEY, VOCAL_PITCH_HARMONY_SCHEMA_VERSION,
    VocalPitchBlob,
};
