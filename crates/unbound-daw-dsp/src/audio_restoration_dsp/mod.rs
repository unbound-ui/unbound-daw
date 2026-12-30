pub mod config;
pub mod de_click;
pub mod de_clip;
pub mod de_hum;
pub mod rack;
pub mod spectral_denoise;

#[cfg(test)]
mod tests;

pub use config::{
    DEFAULT_SAMPLE_RATE_HZ, DENOISE_BINS, DENOISE_FFT_SIZE, DENOISE_HOP_SIZE, DeClickConfig,
    DeClipConfig, DeHumConfig, MAX_AR_ORDER, MAX_CHANNELS, MAX_HUM_HARMONICS, MAX_SAMPLE_RATE_HZ,
    MIN_SAMPLE_RATE_HZ, NoiseFingerprint, RestorationDspError, RestorationRackTelemetry,
    SpectralDeNoiseConfig,
};
pub use de_click::DeClickProcessor;
pub use de_clip::DeClipProcessor;
pub use de_hum::DeHumProcessor;
pub use rack::AudioRestorationRack;
pub use spectral_denoise::SpectralDeNoiseProcessor;
