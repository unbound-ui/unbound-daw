pub mod filter_bank;
pub mod masking;
pub mod phase_dynamics;
#[cfg(test)]
mod tests;

use unbound_daw_core::timebase::SampleRate;

pub use filter_bank::{
    ACTIVE_BAND_THRESHOLD_LINEAR_SQ, BiquadFilter, HARSHNESS_BAND_END_INDEX,
    HARSHNESS_BAND_START_INDEX, MIX_DOCTOR_BAND_CENTERS_HZ, MIX_DOCTOR_BAND_COUNT,
    ONE_THIRD_OCTAVE_Q, SpectrumAnalyzer24, SpectrumBandSnapshot,
};
pub use masking::{
    DualStemMaskingMeter, DualStemMaskingSnapshot, MASKING_DYNAMIC_RANGE_DB, MASKING_FLOOR_DBFS,
    MASKING_MIN_REPORT_SEVERITY, MASKING_PAN_ATTENUATION_MAX, MASKING_PAN_SEPARATION_SCALE,
    MASKING_PROXIMITY_DECAY_DB, MaskingCollision, MaskingMatrixReport, MaskingStemProfile,
    StemMaskingAudioRef, analyze_stems_masking, compute_band_masking_severity,
    compute_masking_matrix, pan_separation_weight, recommended_notch_params, role_band_weight,
    role_priority_rank,
};
pub use phase_dynamics::{
    DEFAULT_HARSHNESS_MIN_LEVEL_DBFS, DEFAULT_HARSHNESS_RATIO_THRESHOLD_DB,
    DEFAULT_LOW_FREQ_PHASE_CUTOFF_HZ, DynamicsHeadroomAnalyzer, DynamicsHeadroomSnapshot,
    HARSHNESS_HIGH_CUTOFF_HZ, HARSHNESS_LOW_CUTOFF_HZ, HarshnessAnalyzer, HarshnessSnapshot,
    LowFreqPhaseAnalyzer, LowFreqPhaseSnapshot,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixDoctorDspConfig {
    pub sample_rate: SampleRate,
    pub low_freq_phase_cutoff_hz: f64,
    pub harshness_ratio_threshold_db: f64,
}

impl MixDoctorDspConfig {
    pub const fn new(sample_rate: SampleRate) -> Self {
        Self {
            sample_rate,
            low_freq_phase_cutoff_hz: DEFAULT_LOW_FREQ_PHASE_CUTOFF_HZ,
            harshness_ratio_threshold_db: DEFAULT_HARSHNESS_RATIO_THRESHOLD_DB,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixDoctorDspSnapshot {
    pub sample_rate_hz: u32,
    pub spectrum: SpectrumBandSnapshot,
    pub phase: LowFreqPhaseSnapshot,
    pub dynamics: DynamicsHeadroomSnapshot,
    pub harshness: HarshnessSnapshot,
}

#[derive(Debug, Clone, Copy)]
pub struct MixDoctorDspAnalyzer {
    sample_rate: SampleRate,
    spectrum: SpectrumAnalyzer24,
    phase: LowFreqPhaseAnalyzer,
    dynamics: DynamicsHeadroomAnalyzer,
    harshness: HarshnessAnalyzer,
}

impl MixDoctorDspAnalyzer {
    pub fn new(config: MixDoctorDspConfig) -> Self {
        Self {
            sample_rate: config.sample_rate,
            spectrum: SpectrumAnalyzer24::new(config.sample_rate),
            phase: LowFreqPhaseAnalyzer::new(config.sample_rate, config.low_freq_phase_cutoff_hz),
            dynamics: DynamicsHeadroomAnalyzer::new(config.sample_rate),
            harshness: HarshnessAnalyzer::new(
                config.sample_rate,
                config.harshness_ratio_threshold_db,
            ),
        }
    }

    pub fn reset(&mut self) {
        self.spectrum.reset();
        self.phase.reset();
        self.dynamics.reset();
        self.harshness.reset();
    }

    pub fn process_frame(&mut self, left: f32, right: f32) {
        self.spectrum.process_frame(left, right);
        self.phase.process_frame(left, right);
        self.dynamics.process_frame(left, right);
        self.harshness.process_frame(left, right);
    }

    pub fn process_block(&mut self, left: &[f32], right: &[f32]) {
        let frames = left.len().min(right.len());
        for idx in 0..frames {
            self.process_frame(left[idx], right[idx]);
        }
    }

    pub fn snapshot(&self) -> MixDoctorDspSnapshot {
        let spectrum = self.spectrum.snapshot();
        let (_, peak_harsh_hz, _) = spectrum.peak_harsh_band();
        MixDoctorDspSnapshot {
            sample_rate_hz: self.sample_rate.get(),
            spectrum,
            phase: self.phase.snapshot(),
            dynamics: self.dynamics.snapshot(),
            harshness: self.harshness.snapshot(peak_harsh_hz),
        }
    }
}

pub fn analyze_stereo_mix_doctor(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
) -> MixDoctorDspSnapshot {
    let mut analyzer = MixDoctorDspAnalyzer::new(MixDoctorDspConfig::new(sample_rate));
    analyzer.process_block(left, right);
    analyzer.snapshot()
}
