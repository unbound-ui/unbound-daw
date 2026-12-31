use thiserror::Error;

pub const RT_MAX_BLOCK_FRAMES: usize = 512;
pub const RT_MAX_CHANNELS: usize = 8;
pub const RT_ENVELOPE_BANDS: usize = 4;
pub const RT_ISO_BANDS: usize = 24;
pub const DENORMAL_FLOOR: f32 = 1.0e-20;
pub const MIN_LEVEL_DB: f32 = -120.0;

pub const ISO_THIRD_OCTAVE_CENTERS_HZ: [f32; RT_ISO_BANDS] = [
    10.0, 12.5, 16.0, 20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0,
    315.0, 400.0, 500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0,
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubseaRtConfig {
    pub sample_rate_hz: f32,
    pub cavitation_bp_low_hz: f32,
    pub cavitation_bp_high_hz: f32,
    pub envelope_lp_hz: f32,
    pub viv_track_min_hz: f32,
    pub viv_track_max_hz: f32,
    pub rms_smoothing_alpha: f32,
}

impl Default for SubseaRtConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            cavitation_bp_low_hz: 2_000.0,
            cavitation_bp_high_hz: 12_000.0,
            envelope_lp_hz: 250.0,
            viv_track_min_hz: 1.0,
            viv_track_max_hz: 50.0,
            rms_smoothing_alpha: 0.25,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubseaRtTelemetry {
    pub broadband_rms_db: f32,
    pub cavitation_band_db: f32,
    pub envelope_modulation_index: f32,
    pub estimated_bpf_hz: f32,
    pub dominant_viv_freq_hz: f32,
    pub viv_lock_in_flag: bool,
    pub iso_third_octave_db: [f32; RT_ISO_BANDS],
    pub overrun_count: u64,
}

impl Default for SubseaRtTelemetry {
    fn default() -> Self {
        Self {
            broadband_rms_db: MIN_LEVEL_DB,
            cavitation_band_db: MIN_LEVEL_DB,
            envelope_modulation_index: 0.0,
            estimated_bpf_hz: 0.0,
            dominant_viv_freq_hz: 0.0,
            viv_lock_in_flag: false,
            iso_third_octave_db: [MIN_LEVEL_DB; RT_ISO_BANDS],
            overrun_count: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum SubseaRtError {
    #[error("采样率必须为有限正数且不低于 1000 Hz，当前值：{0}")]
    InvalidSampleRate(f32),
    #[error("空化带通频率区间非法：低频 {low_hz} Hz，高频 {high_hz} Hz，奈奎斯特 {nyquist_hz} Hz")]
    InvalidCavitationBand {
        low_hz: f32,
        high_hz: f32,
        nyquist_hz: f32,
    },
    #[error("包络低通截止频率必须为有限正数且低于奈奎斯特频率，当前值：{0} Hz")]
    InvalidEnvelopeCutoff(f32),
    #[error("VIV 追踪频率区间非法：最小 {min_hz} Hz，最大 {max_hz} Hz，奈奎斯特 {nyquist_hz} Hz")]
    InvalidVivBand {
        min_hz: f32,
        max_hz: f32,
        nyquist_hz: f32,
    },
    #[error("RMS 平滑系数必须在 (0, 1] 区间内，当前值：{0}")]
    InvalidSmoothingAlpha(f32),
}

pub fn validate_config(config: &SubseaRtConfig) -> Result<(), SubseaRtError> {
    if !config.sample_rate_hz.is_finite() || config.sample_rate_hz < 1_000.0 {
        return Err(SubseaRtError::InvalidSampleRate(config.sample_rate_hz));
    }
    let nyquist_hz = config.sample_rate_hz * 0.5;
    if !config.cavitation_bp_low_hz.is_finite()
        || !config.cavitation_bp_high_hz.is_finite()
        || config.cavitation_bp_low_hz <= 0.0
        || config.cavitation_bp_high_hz <= config.cavitation_bp_low_hz
        || config.cavitation_bp_high_hz >= nyquist_hz
    {
        return Err(SubseaRtError::InvalidCavitationBand {
            low_hz: config.cavitation_bp_low_hz,
            high_hz: config.cavitation_bp_high_hz,
            nyquist_hz,
        });
    }
    if !config.envelope_lp_hz.is_finite()
        || config.envelope_lp_hz <= 0.0
        || config.envelope_lp_hz >= nyquist_hz
    {
        return Err(SubseaRtError::InvalidEnvelopeCutoff(config.envelope_lp_hz));
    }
    if !config.viv_track_min_hz.is_finite()
        || !config.viv_track_max_hz.is_finite()
        || config.viv_track_min_hz <= 0.0
        || config.viv_track_max_hz <= config.viv_track_min_hz
        || config.viv_track_max_hz >= nyquist_hz
    {
        return Err(SubseaRtError::InvalidVivBand {
            min_hz: config.viv_track_min_hz,
            max_hz: config.viv_track_max_hz,
            nyquist_hz,
        });
    }
    if !config.rms_smoothing_alpha.is_finite()
        || config.rms_smoothing_alpha <= 0.0
        || config.rms_smoothing_alpha > 1.0
    {
        return Err(SubseaRtError::InvalidSmoothingAlpha(
            config.rms_smoothing_alpha,
        ));
    }
    Ok(())
}

#[inline]
pub fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        sample
    }
}

#[inline]
pub(crate) fn sanitize_config(raw: SubseaRtConfig) -> SubseaRtConfig {
    let sample_rate_hz = if raw.sample_rate_hz.is_finite() && raw.sample_rate_hz >= 1_000.0 {
        raw.sample_rate_hz
    } else {
        48_000.0
    };
    let nyquist = sample_rate_hz * 0.49;
    let bp_low = if raw.cavitation_bp_low_hz.is_finite() && raw.cavitation_bp_low_hz > 1.0 {
        raw.cavitation_bp_low_hz.min(nyquist * 0.8)
    } else {
        (sample_rate_hz * 0.04).max(20.0)
    };
    let bp_high = if raw.cavitation_bp_high_hz.is_finite() && raw.cavitation_bp_high_hz > bp_low {
        raw.cavitation_bp_high_hz.min(nyquist)
    } else {
        (bp_low * 4.0).min(nyquist).max(bp_low + 1.0)
    };
    let env_lp = if raw.envelope_lp_hz.is_finite() && raw.envelope_lp_hz > 1.0 {
        raw.envelope_lp_hz.min(nyquist)
    } else {
        250.0_f32.min(nyquist)
    };
    let viv_min = if raw.viv_track_min_hz.is_finite() && raw.viv_track_min_hz > 0.1 {
        raw.viv_track_min_hz.min(nyquist * 0.5)
    } else {
        1.0
    };
    let viv_max = if raw.viv_track_max_hz.is_finite() && raw.viv_track_max_hz > viv_min {
        raw.viv_track_max_hz.min(nyquist)
    } else {
        50.0_f32.min(nyquist).max(viv_min + 0.5)
    };
    let alpha = if raw.rms_smoothing_alpha.is_finite() {
        raw.rms_smoothing_alpha.clamp(0.01, 1.0)
    } else {
        0.25
    };
    SubseaRtConfig {
        sample_rate_hz,
        cavitation_bp_low_hz: bp_low,
        cavitation_bp_high_hz: bp_high,
        envelope_lp_hz: env_lp,
        viv_track_min_hz: viv_min,
        viv_track_max_hz: viv_max,
        rms_smoothing_alpha: alpha,
    }
}

#[inline]
pub(crate) fn power_to_db(power: f32) -> f32 {
    if !power.is_finite() || power <= DENORMAL_FLOOR {
        MIN_LEVEL_DB
    } else {
        (10.0 * power.log10()).clamp(MIN_LEVEL_DB, 24.0)
    }
}

#[inline]
pub(crate) fn one_pole_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let clamped = cutoff_hz.clamp(0.1, sample_rate_hz * 0.49);
    let omega = core::f32::consts::TAU * clamped / sample_rate_hz;
    1.0 - (-omega).exp()
}
