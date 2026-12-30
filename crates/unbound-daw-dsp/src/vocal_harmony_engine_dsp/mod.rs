pub mod config;
pub mod delay_spatial;
pub mod engine;
pub mod error;
pub mod fft;
pub mod formant;
pub mod sibilance;
pub mod voice;

#[cfg(test)]
mod tests;

pub use config::{
    BreathProtectionConfig, DEFAULT_LPC_ORDER, DEFAULT_PARAM_SMOOTH_TAU_MS, HumanizeConfig,
    MAX_CONFIGURED_BLOCK_FRAMES, MAX_FORMANT_SHIFT_CENTS, MAX_HARMONY_VOICES, MAX_LPC_ORDER,
    MAX_MICRO_DELAY_MS, MAX_PITCH_SHIFT_CENTS, MAX_SAMPLE_RATE_HZ, MAX_THROAT_RATIO,
    MAX_VOICE_GAIN_DB, MIN_BREATH_FLOOR_DBFS, MIN_FORMANT_SHIFT_CENTS, MIN_LPC_ORDER,
    MIN_PITCH_SHIFT_CENTS, MIN_SAMPLE_RATE_HZ, MIN_THROAT_RATIO, MIN_VOICE_GAIN_DB,
    SILENCE_FLOOR_DB, TELEMETRY_ENV_BINS, VocalHarmonyConfig, VocalHarmonyTelemetrySnapshot,
    VoiceParams, db_to_linear, linear_rms_to_db,
};
pub use delay_spatial::{DepthHighShelf, FractionalDelayLine, equal_power_pan, soft_limit};
pub use engine::VocalHarmonyEngine;
pub use error::VocalHarmonyError;
pub use fft::{FFT_SIZE, FftPlan, HOP_SIZE, OLA_NORM_FACTOR, SPECTRUM_BINS, wrap_phase};
pub use formant::FormantShaper;
pub use sibilance::SibilanceDetector;
pub use voice::HarmonyVoiceState;
