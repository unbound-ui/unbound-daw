pub mod bandpass;
pub mod config;
pub mod gcc_phat;
pub mod processor;

#[cfg(test)]
mod tests;

pub use config::{
    GCC_PHAT_CURVE_BINS, GCC_PHAT_FFT_SIZE, GCC_PHAT_MAX_LAG_SAMPLES, PIPE_LEAK_DENORMAL_FLOOR,
    PipeCorrelatorDspError, PipeGccPhatDspConfig, PipeLeakCorrelatorTelemetry,
};
pub use processor::PipeGccPhatLeakRtProcessor;
