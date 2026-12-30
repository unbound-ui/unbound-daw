pub mod engine;
pub mod fft;
pub mod harmonic_tracker;
pub mod inpaint_ops;

#[cfg(test)]
mod tests;

pub use engine::{
    InpaintFftSize, InpaintMode, InpaintOutputMode, InpaintOverlapFactor, InpaintTelemetrySnapshot,
    SpectralInpaintConfig, SpectralInpaintEngine, SpectralInpaintError,
};
pub use fft::{MAX_INPAINT_BINS, MAX_INPAINT_FFT_SIZE, Radix2Fft, StftWindowPair};
pub use harmonic_tracker::{HarmonicCombTracker, HarmonicFilterMode, MAX_HARMONIC_PARTIALS};
pub use inpaint_ops::{InpaintHistory, InpaintScratch, SpectralFluxDetector};
