pub mod fft;
pub mod match_eq_processor;
pub mod match_eq_solver;
pub mod stereo_dynamics;
pub mod third_octave;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use fft::{MATCH_FFT_HOP, MATCH_FFT_SIZE, MatchRadix2Fft};
pub use match_eq_processor::MatchEqProcessor;
pub use match_eq_solver::{
    BiquadCoeffs, MATCH_EQ_BAND_COUNT, MatchEqBandSpec, MatchEqFilterKind, MatchEqSolver,
    compute_eq_curve_db,
};
pub use stereo_dynamics::{
    DynamicsComparison, StereoFieldComparison, compare_dynamics, compare_stereo_fields,
};
pub use third_octave::{
    SpectrumDeltaCurve, THIRD_OCTAVE_BAND_COUNT, THIRD_OCTAVE_CENTERS_HZ, ThirdOctaveAnalyzer,
    ThirdOctaveProfile, compute_spectrum_delta,
};

#[derive(Debug, Error, Clone, PartialEq)]
pub enum MatchDspError {
    #[error("invalid sample rate {0} Hz")]
    InvalidSampleRate(u32),
    #[error("empty audio buffer")]
    EmptyAudioBuffer,
    #[error("stereo channel length mismatch: left={left}, right={right}")]
    ChannelLengthMismatch { left: usize, right: usize },
    #[error("audio signal is entirely below the analysis gate threshold")]
    SignalBelowGateThreshold,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ReferenceMatchConfig {
    pub max_boost_cut_db: f64,
    pub gate_threshold_dbfs: f64,
    pub smoothing_passes: usize,
    pub solver_iterations: usize,
    pub min_q: f64,
    pub max_q: f64,
    pub mono_bass_threshold_hz: f64,
}

impl Default for ReferenceMatchConfig {
    fn default() -> Self {
        Self {
            max_boost_cut_db: 6.0,
            gate_threshold_dbfs: -55.0,
            smoothing_passes: 1,
            solver_iterations: 16,
            min_q: 0.5,
            max_q: 6.0,
            mono_bass_threshold_hz: 150.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ReferenceMatchAnalysis {
    pub current_spectrum: ThirdOctaveProfile,
    pub reference_spectrum: ThirdOctaveProfile,
    pub smoothed_delta_db: [f64; THIRD_OCTAVE_BAND_COUNT],
    pub stereo: StereoFieldComparison,
    pub dynamics: DynamicsComparison,
    pub solved_eq: [MatchEqBandSpec; MATCH_EQ_BAND_COUNT],
    pub fit_rmse_db: f64,
}

pub fn analyze_reference_match(
    current_l: &[f64],
    current_r: &[f64],
    reference_l: &[f64],
    reference_r: &[f64],
    sample_rate_hz: u32,
    config: &ReferenceMatchConfig,
) -> Result<ReferenceMatchAnalysis, MatchDspError> {
    let analyzer = ThirdOctaveAnalyzer::new(sample_rate_hz, config.gate_threshold_dbfs)?;
    let current_spectrum = analyzer.analyze_stereo(current_l, current_r)?;
    let reference_spectrum = analyzer.analyze_stereo(reference_l, reference_r)?;

    let delta_curve = compute_spectrum_delta(
        &current_spectrum,
        &reference_spectrum,
        config.max_boost_cut_db,
        config.smoothing_passes,
    );

    let stereo = compare_stereo_fields(
        current_l,
        current_r,
        reference_l,
        reference_r,
        sample_rate_hz,
        config.mono_bass_threshold_hz,
    )?;

    let dynamics = compare_dynamics(
        current_l,
        current_r,
        reference_l,
        reference_r,
        sample_rate_hz,
    )?;

    let solver = MatchEqSolver::new(
        config.max_boost_cut_db,
        config.min_q,
        config.max_q,
        config.solver_iterations,
    );
    let (solved_eq, fit_rmse_db) = solver.solve(&delta_curve.smoothed_delta_db, sample_rate_hz);

    Ok(ReferenceMatchAnalysis {
        current_spectrum,
        reference_spectrum,
        smoothed_delta_db: delta_curve.smoothed_delta_db,
        stereo,
        dynamics,
        solved_eq,
        fit_rmse_db,
    })
}
