pub mod adaa_shaper;
pub mod crossover;
pub mod engine;
pub mod envelope_autogain;
pub mod params;

#[cfg(test)]
mod tests;

pub const DSP_BAND_COUNT: usize = 4;
pub const DSP_SPLIT_COUNT: usize = 3;
pub const DSP_SPECTRUM_BINS: usize = 64;
pub const DSP_HARMONIC_BINS: usize = 16;
pub const LINEAR_PHASE_FIR_TAPS: usize = 127;

pub use engine::MultibandAdaaSaturatorDsp;
pub use params::{
    DspAdaaOrder, DspBandParams, DspCrossoverMode, DspSaturatorParams, DspTopology,
    SaturatorMeterSnapshot,
};
