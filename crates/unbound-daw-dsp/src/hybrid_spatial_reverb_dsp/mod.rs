pub mod damping_filter;
pub mod engine;
pub mod error;
pub mod fft256;
pub mod hadamard_fdn16;
pub mod upols_convolver;

#[cfg(test)]
mod tests;

pub use damping_filter::{
    MAX_LOOP_GAIN, MAX_RT60_SECONDS, MIN_RT60_SECONDS, ThreeBandDampingFilter, loop_gain_for_rt60,
};
pub use engine::{
    DEFAULT_CROSSFADE_FRAMES, EarlyReflectionSpec, FdnTailSpec, HybridReverbTelemetry,
    HybridSpatialReverbEngine,
};
pub use error::HybridReverbError;
pub use fft256::{
    CONVOLVER_BLOCK_FRAMES, CONVOLVER_FFT_SIZE, Complex64, Fft256Plan, HALF_SPECTRUM_BINS,
};
pub use hadamard_fdn16::{FDN_CHANNELS, HadamardFdn16, fwht16_in_place};
pub use upols_convolver::{UniformIrPartitionSet, UpolsConvolver, convolve_direct_reference};
