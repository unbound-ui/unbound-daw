pub mod bank;
pub mod radix2_fft;
pub mod spectral_morph;
pub mod trajectory_planner;
pub mod zero_phase_resynth;

#[cfg(test)]
mod tests;

pub const WAVETABLE_FRAMES: usize = 256;
pub const FRAME_SAMPLES: usize = 2048;
pub const MAX_HARMONICS: usize = 1024;
pub const FORMANT_BANDS: usize = 32;
pub const TERRAIN_SUMMARY_POINTS: usize = 64;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PlannerError {
    #[error("keyframes must not be empty")]
    EmptyKeyframes,
    #[error("keyframe index {index} out of range (expected 0..{WAVETABLE_FRAMES})")]
    InvalidKeyframeIndex { index: usize },
    #[error("duplicate keyframe index {index}")]
    DuplicateKeyframeIndex { index: usize },
    #[error("invalid keyframe data at index {index}: {reason}")]
    InvalidKeyframeData { index: usize, reason: &'static str },
    #[error("invalid spectral morph spec field: {field}")]
    InvalidSpec { field: &'static str },
    #[error("invalid FFT length {len}: must be a non-zero power of two")]
    InvalidFftLength { len: usize },
    #[error("invalid trajectory parameter: {field}")]
    InvalidTrajectoryParam { field: &'static str },
}

pub use bank::{CompiledWavetableBank, compile_wavetable_bank};
pub use radix2_fft::{
    Complex64, fft_in_place, ifft_in_place, is_power_of_two_len, real_to_magnitude_spectrum,
};
pub use spectral_morph::{
    BuiltinWaveformKind, FormantEnvelopeSpec, SpectralInterpMode, SpectralMorphSpec,
    SpectralWarpMode, WavetableKeyframeSource, WavetableKeyframeSpec, ZeroPhaseMode,
    apply_harmonic_warp, extract_formant_envelope, extract_keyframe_magnitudes,
    interpolate_spectra,
};
pub use trajectory_planner::{
    GrainTrajectoryPlan, MAX_PLANNED_GRAINS, PlannedGrainEvent, SplitMix64,
    plan_grain_cloud_trajectory, try_plan_grain_cloud_trajectory,
};
pub use zero_phase_resynth::{build_terrain_summary, resynthesize_zero_phase_frame};
