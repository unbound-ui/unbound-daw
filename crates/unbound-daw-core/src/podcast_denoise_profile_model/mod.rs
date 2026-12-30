pub mod codec;
pub mod error;
pub mod types;

#[cfg(test)]
mod tests;

pub use error::DenoiseProfileError;
pub use types::{
    DENOISE_PROFILE_EXTRA_FIELD_KEY, DENOISE_PROFILE_SCHEMA_VERSION, DeliveryTargetSpec,
    MAX_CHAPTER_MARKERS, MAX_NOISE_BANDS, MAX_REDUCTION_DB, MAX_SPEAKER_PROFILES, MIN_REDUCTION_DB,
    NoiseBandPoint, PodcastDeliveryPreset, PodcastDenoiseProfileSet, SpeakerNoiseProfile,
};
