use thiserror::Error;

pub const AUSCULTATION_SPECTROGRAM_BINS: usize = 32;
pub const AUSCULTATION_DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardiopulmDspConfig {
    pub sample_rate_hz: f32,
    pub cardiac_band_low_hz: f32,
    pub cardiac_band_high_hz: f32,
    pub murmur_band_high_hz: f32,
    pub lung_band_low_hz: f32,
    pub lung_band_high_hz: f32,
    pub envelope_smoothing_alpha: f32,
    pub wheeze_prominence_threshold_db: f32,
    pub crackle_crest_threshold: f32,
}

impl Default for CardiopulmDspConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 4_000.0,
            cardiac_band_low_hz: 20.0,
            cardiac_band_high_hz: 150.0,
            murmur_band_high_hz: 600.0,
            lung_band_low_hz: 100.0,
            lung_band_high_hz: 1_800.0,
            envelope_smoothing_alpha: 0.08,
            wheeze_prominence_threshold_db: 12.0,
            crackle_crest_threshold: 5.5,
        }
    }
}

impl CardiopulmDspConfig {
    pub fn validate(&self) -> Result<(), CardiopulmDspError> {
        if !self.sample_rate_hz.is_finite() || !(2_000.0..=48_000.0).contains(&self.sample_rate_hz)
        {
            return Err(CardiopulmDspError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.cardiac_band_low_hz.is_finite()
            || !self.cardiac_band_high_hz.is_finite()
            || !self.murmur_band_high_hz.is_finite()
            || !self.lung_band_low_hz.is_finite()
            || !self.lung_band_high_hz.is_finite()
            || self.cardiac_band_low_hz <= 0.0
            || self.cardiac_band_high_hz <= self.cardiac_band_low_hz
            || self.murmur_band_high_hz <= self.cardiac_band_high_hz
            || self.lung_band_low_hz <= 0.0
            || self.lung_band_high_hz <= self.lung_band_low_hz
            || self.lung_band_high_hz >= nyquist
            || self.murmur_band_high_hz >= nyquist
        {
            return Err(CardiopulmDspError::InvalidFrequencyBand);
        }
        if !self.envelope_smoothing_alpha.is_finite()
            || !(0.001..=0.999).contains(&self.envelope_smoothing_alpha)
            || !self.wheeze_prominence_threshold_db.is_finite()
            || self.wheeze_prominence_threshold_db <= 0.0
            || !self.crackle_crest_threshold.is_finite()
            || self.crackle_crest_threshold <= 1.0
        {
            return Err(CardiopulmDspError::InvalidDetectorThreshold);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CardiopulmRtTelemetry {
    pub cardiac_envelope_rms: f32,
    pub murmur_energy_ratio: f32,
    pub estimated_heart_rate_bpm: f32,
    pub s1_s2_peak_detected: bool,
    pub wheeze_prominence_db: f32,
    pub wheeze_active: bool,
    pub crackle_impulse_count: u32,
    pub signal_quality_index: f32,
    pub spectrum_bins_dbfs: [f32; AUSCULTATION_SPECTROGRAM_BINS],
    pub sanitized_sample_count: u32,
    pub processed_samples: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum CardiopulmDspError {
    #[error("采样率必须为有限正数且位于 2000 至 48000 赫兹之间")]
    InvalidSampleRate,
    #[error("心音或肺音分频带上下限参数非法")]
    InvalidFrequencyBand,
    #[error("包络平滑系数或检测门限超出合法区间")]
    InvalidDetectorThreshold,
    #[error("实时输入缓冲不能为空")]
    EmptyInputBuffer,
}

#[inline]
pub(crate) fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample != 0.0 && (sample.is_subnormal() || sample.abs() < AUSCULTATION_DENORMAL_FLOOR) {
        return (0.0, true);
    }
    (sample, false)
}

#[inline]
pub(crate) fn flush_state(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < AUSCULTATION_DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}
