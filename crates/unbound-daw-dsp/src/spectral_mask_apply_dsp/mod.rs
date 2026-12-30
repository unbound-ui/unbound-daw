pub mod config;
pub mod kernel;
pub mod math;

#[cfg(test)]
mod tests;

pub use config::{
    BandMaskRule, DEFAULT_BINARY_THRESHOLD, DENORMAL_FLUSH_THRESHOLD, MAX_BAND_MASK_RULES,
    MAX_MASK_EXPONENT, MAX_MASK_FFT_SIZE, MAX_MEDIAN_WINDOW, MAX_RESIDUAL_FLOOR_LINEAR,
    MAX_SAMPLE_RATE_HZ, MIN_MASK_EXPONENT, MIN_MASK_FFT_SIZE, MIN_MEDIAN_WINDOW,
    MIN_RESIDUAL_FLOOR_LINEAR, MIN_SAMPLE_RATE_HZ, MaskCurveKind, MaskEnergyMetrics,
    SAFETY_CEILING_LINEAR, SeparationMode, SpectralMaskConfig, SpectralMaskError, StemFrameSample,
    validate_config,
};
pub use kernel::SpectralMaskApplyKernel;
pub use math::{
    apply_crossfade, apply_spectral_mask_in_place, clamp_safety_ceiling, compute_mask_pair,
    crossfade_alpha, decompose_mid_side, fft_radix2_in_place, hann_window_sample, median_of_slice,
    reconstruct_stereo, sanitize_sample,
};
