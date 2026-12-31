pub const DSP_OCTAVE_BANDS: usize = 6;
pub const DSP_OCTAVE_CENTERS_HZ: [f32; DSP_OCTAVE_BANDS] =
    [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];
pub const MAX_EDC_BINS: usize = 64;
pub const MIN_SAMPLE_RATE_HZ: f32 = 16000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 192000.0;
pub const FLOOR_DB: f32 = -120.0;
pub const ENERGY_EPSILON: f64 = 1.0e-18;
pub const SUBNORMAL_FLUSH_THRESHOLD: f32 = 1.0e-30;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RirAnalyzerDspConfig {
    pub sample_rate_hz: f32,
    pub direct_window_ms: f32,
    pub early_c50_ms: f32,
    pub early_c80_ms: f32,
    pub noise_floor_dbfs: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RirBandTelemetry {
    pub band_energy_dbfs: [f32; DSP_OCTAVE_BANDS],
    pub estimated_edt_s: [f32; DSP_OCTAVE_BANDS],
    pub estimated_t20_s: [f32; DSP_OCTAVE_BANDS],
    pub estimated_t30_s: [f32; DSP_OCTAVE_BANDS],
    pub clarity_c80_db: [f32; DSP_OCTAVE_BANDS],
    pub definition_d50_ratio: [f32; DSP_OCTAVE_BANDS],
    pub center_time_ts_ms: [f32; DSP_OCTAVE_BANDS],
    pub peak_to_noise_inr_db: [f32; DSP_OCTAVE_BANDS],
    pub edc_curve_db: [[f32; MAX_EDC_BINS]; DSP_OCTAVE_BANDS],
    pub sanitized_sample_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RirDspError {
    InvalidSampleRate,
    InvalidWindowOrder,
    InvalidNoiseFloor,
    EmptyInputBlock,
}

impl std::fmt::Display for RirDspError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率必须在 16000 赫兹至 192000 赫兹之间"),
            Self::InvalidWindowOrder => write!(f, "直达声与早期能量积分时间窗顺序无效"),
            Self::InvalidNoiseFloor => write!(f, "底噪估计门限必须是负有限分贝值"),
            Self::EmptyInputBlock => write!(f, "输入脉冲响应音频块不能为空"),
        }
    }
}

impl std::error::Error for RirDspError {}

pub(crate) fn validate_config(config: RirAnalyzerDspConfig) -> Result<(), RirDspError> {
    if !config.sample_rate_hz.is_finite()
        || config.sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(RirDspError::InvalidSampleRate);
    }
    if !config.direct_window_ms.is_finite()
        || !config.early_c50_ms.is_finite()
        || !config.early_c80_ms.is_finite()
        || config.direct_window_ms <= 0.0
        || config.early_c50_ms <= config.direct_window_ms
        || config.early_c80_ms <= config.early_c50_ms
    {
        return Err(RirDspError::InvalidWindowOrder);
    }
    if !config.noise_floor_dbfs.is_finite() || config.noise_floor_dbfs >= 0.0 {
        return Err(RirDspError::InvalidNoiseFloor);
    }
    Ok(())
}

pub(crate) fn sanitize_sample(raw: f32, sanitized_count: &mut u32) -> f32 {
    if !raw.is_finite() {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    if raw != 0.0 && raw.abs() < SUBNORMAL_FLUSH_THRESHOLD {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    raw
}
