use thiserror::Error;

pub const FOH_WAY_COUNT: usize = 4;
pub const FOH_PEQ_BANDS_PER_WAY: usize = 8;
pub const FOH_MAX_DELAY_MS: f32 = 250.0;
pub const FOH_MAX_SAMPLE_RATE_HZ: u32 = 96_000;
pub const FOH_DELAY_RING_CAPACITY: usize = 24_576;

pub(crate) const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
pub(crate) const MIN_CROSSOVER_FREQ_HZ: f32 = 10.0;
pub(crate) const SILENCE_DBFS: f32 = -120.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FohWayRole {
    Sub,
    LowMid,
    HighMid,
    HighFreq,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeqFilterKind {
    Bypass,
    Bell,
    LowShelf,
    HighShelf,
    AllPassSecondOrder,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FohPeqBandConfig {
    pub kind: PeqFilterKind,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

impl Default for FohPeqBandConfig {
    fn default() -> Self {
        Self {
            kind: PeqFilterKind::Bypass,
            freq_hz: 1_000.0,
            gain_db: 0.0,
            q: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FohDualLimiterConfig {
    pub rms_thermal_threshold_dbfs: f32,
    pub rms_attack_ms: f32,
    pub rms_release_ms: f32,
    pub peak_excursion_ceiling_dbfs: f32,
    pub peak_release_ms: f32,
    pub enabled: bool,
}

impl Default for FohDualLimiterConfig {
    fn default() -> Self {
        Self {
            rms_thermal_threshold_dbfs: -6.0,
            rms_attack_ms: 50.0,
            rms_release_ms: 250.0,
            peak_excursion_ceiling_dbfs: -0.5,
            peak_release_ms: 40.0,
            enabled: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FohWayConfig {
    pub role: FohWayRole,
    pub hpf_hz: f32,
    pub hpf_enabled: bool,
    pub lpf_hz: f32,
    pub lpf_enabled: bool,
    pub gain_db: f32,
    pub delay_ms: f32,
    pub polarity_inverted: bool,
    pub muted: bool,
    pub peq_bands: [FohPeqBandConfig; FOH_PEQ_BANDS_PER_WAY],
    pub limiter: FohDualLimiterConfig,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FohProcessorConfig {
    pub ways: [FohWayConfig; FOH_WAY_COUNT],
    pub input_trim_db: f32,
    pub master_mute: bool,
    pub air_absorption_shelf_db: f32,
}

impl Default for FohProcessorConfig {
    fn default() -> Self {
        let bypass_peq = [FohPeqBandConfig::default(); FOH_PEQ_BANDS_PER_WAY];
        let limiter = FohDualLimiterConfig::default();
        Self {
            ways: [
                FohWayConfig {
                    role: FohWayRole::Sub,
                    hpf_hz: 20.0,
                    hpf_enabled: false,
                    lpf_hz: 80.0,
                    lpf_enabled: true,
                    gain_db: 0.0,
                    delay_ms: 0.0,
                    polarity_inverted: false,
                    muted: false,
                    peq_bands: bypass_peq,
                    limiter,
                },
                FohWayConfig {
                    role: FohWayRole::LowMid,
                    hpf_hz: 80.0,
                    hpf_enabled: true,
                    lpf_hz: 500.0,
                    lpf_enabled: true,
                    gain_db: 0.0,
                    delay_ms: 0.0,
                    polarity_inverted: false,
                    muted: false,
                    peq_bands: bypass_peq,
                    limiter,
                },
                FohWayConfig {
                    role: FohWayRole::HighMid,
                    hpf_hz: 500.0,
                    hpf_enabled: true,
                    lpf_hz: 2_500.0,
                    lpf_enabled: true,
                    gain_db: 0.0,
                    delay_ms: 0.0,
                    polarity_inverted: false,
                    muted: false,
                    peq_bands: bypass_peq,
                    limiter,
                },
                FohWayConfig {
                    role: FohWayRole::HighFreq,
                    hpf_hz: 2_500.0,
                    hpf_enabled: true,
                    lpf_hz: 20_000.0,
                    lpf_enabled: false,
                    gain_db: 0.0,
                    delay_ms: 0.0,
                    polarity_inverted: false,
                    muted: false,
                    peq_bands: bypass_peq,
                    limiter,
                },
            ],
            input_trim_db: 0.0,
            master_mute: false,
            air_absorption_shelf_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FohWayTelemetry {
    pub input_peak_dbfs: f32,
    pub output_peak_dbfs: f32,
    pub output_rms_dbfs: f32,
    pub thermal_gr_db: f32,
    pub peak_gr_db: f32,
    pub limiter_engaged: bool,
}

impl Default for FohWayTelemetry {
    fn default() -> Self {
        Self {
            input_peak_dbfs: SILENCE_DBFS,
            output_peak_dbfs: SILENCE_DBFS,
            output_rms_dbfs: SILENCE_DBFS,
            thermal_gr_db: 0.0,
            peak_gr_db: 0.0,
            limiter_engaged: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FohProcessorTelemetry {
    pub input_peak_dbfs: f32,
    pub ways: [FohWayTelemetry; FOH_WAY_COUNT],
    pub clipped_samples: u64,
}

impl Default for FohProcessorTelemetry {
    fn default() -> Self {
        Self {
            input_peak_dbfs: SILENCE_DBFS,
            ways: [FohWayTelemetry::default(); FOH_WAY_COUNT],
            clipped_samples: 0,
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum FohSpeakerDspError {
    #[error("采样率 {0} Hz 超出支持范围 44100..=96000 Hz")]
    UnsupportedSampleRate(u32),
    #[error("第 {way} 路延时 {delay_ms} ms 超出 0.0..=250.0 ms 范围")]
    InvalidDelayMs { way: usize, delay_ms: f32 },
    #[error("第 {way} 路分频频率 {freq_hz} Hz 超出有效范围")]
    InvalidCrossoverFreq { way: usize, freq_hz: f32 },
    #[error("多路输出缓冲区长度不一致")]
    BufferLengthMismatch,
    #[error("配置参数 {0} 包含非有限数值")]
    NonFiniteConfig(&'static str),
}

pub(crate) fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), FohSpeakerDspError> {
    if !(MIN_SAMPLE_RATE_HZ..=FOH_MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(FohSpeakerDspError::UnsupportedSampleRate(sample_rate_hz));
    }
    Ok(())
}

pub(crate) fn validate_config(
    sample_rate_hz: u32,
    config: &FohProcessorConfig,
) -> Result<(), FohSpeakerDspError> {
    validate_sample_rate(sample_rate_hz)?;

    if !config.input_trim_db.is_finite() {
        return Err(FohSpeakerDspError::NonFiniteConfig("input_trim_db"));
    }
    if !config.air_absorption_shelf_db.is_finite() {
        return Err(FohSpeakerDspError::NonFiniteConfig(
            "air_absorption_shelf_db",
        ));
    }

    let max_freq_hz = sample_rate_hz as f32 * 0.45;
    for (way, w) in config.ways.iter().enumerate() {
        if !w.hpf_hz.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig("hpf_hz"));
        }
        if !w.lpf_hz.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig("lpf_hz"));
        }
        if !w.gain_db.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig("gain_db"));
        }
        if !w.delay_ms.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig("delay_ms"));
        }
        if !(0.0..=FOH_MAX_DELAY_MS).contains(&w.delay_ms) {
            return Err(FohSpeakerDspError::InvalidDelayMs {
                way,
                delay_ms: w.delay_ms,
            });
        }
        if w.hpf_enabled && !(MIN_CROSSOVER_FREQ_HZ..=max_freq_hz).contains(&w.hpf_hz) {
            return Err(FohSpeakerDspError::InvalidCrossoverFreq {
                way,
                freq_hz: w.hpf_hz,
            });
        }
        if w.lpf_enabled && !(MIN_CROSSOVER_FREQ_HZ..=max_freq_hz).contains(&w.lpf_hz) {
            return Err(FohSpeakerDspError::InvalidCrossoverFreq {
                way,
                freq_hz: w.lpf_hz,
            });
        }
        for band in &w.peq_bands {
            if !band.freq_hz.is_finite() {
                return Err(FohSpeakerDspError::NonFiniteConfig("peq_freq_hz"));
            }
            if !band.gain_db.is_finite() {
                return Err(FohSpeakerDspError::NonFiniteConfig("peq_gain_db"));
            }
            if !band.q.is_finite() {
                return Err(FohSpeakerDspError::NonFiniteConfig("peq_q"));
            }
        }
        if !w.limiter.rms_thermal_threshold_dbfs.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig(
                "rms_thermal_threshold_dbfs",
            ));
        }
        if !w.limiter.rms_attack_ms.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig("rms_attack_ms"));
        }
        if !w.limiter.rms_release_ms.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig("rms_release_ms"));
        }
        if !w.limiter.peak_excursion_ceiling_dbfs.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig(
                "peak_excursion_ceiling_dbfs",
            ));
        }
        if !w.limiter.peak_release_ms.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig("peak_release_ms"));
        }
    }

    Ok(())
}

#[inline]
pub(crate) fn db_to_lin_f64(db: f64) -> f64 {
    10.0_f64.powf(db * 0.05)
}

#[inline]
pub(crate) fn lin_to_dbfs_f32(lin: f64) -> f32 {
    if !lin.is_finite() || lin <= 1.0e-6 {
        SILENCE_DBFS
    } else {
        (20.0 * lin.log10()).max(SILENCE_DBFS as f64) as f32
    }
}

#[inline]
pub(crate) fn sanitize_sample_f64(sample: f32) -> f64 {
    if sample.is_finite() {
        let v = sample as f64;
        if v.abs() < 1.0e-30 { 0.0 } else { v }
    } else {
        0.0
    }
}

#[inline]
pub(crate) fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < 1.0e-30 {
        0.0
    } else {
        value
    }
}
