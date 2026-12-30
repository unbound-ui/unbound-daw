pub mod filters;
pub mod params;
pub mod pink_noise;
pub mod processor;

pub use params::{
    CINEMA_PEQ_BANDS_PER_CHANNEL, CinemaBChainDspError, CinemaBChainRtConfig,
    CinemaBChainRtTelemetry, CinemaChannelRtConfig, CinemaPeqBandRt, MAX_CINEMA_DELAY_MS,
    MAX_CINEMA_RT_BLOCK_FRAMES, MAX_CINEMA_RT_CHANNELS, PinkNoiseTestMode, validate_config,
};
pub use processor::CinemaBChainRtProcessor;

#[cfg(test)]
mod tests;
