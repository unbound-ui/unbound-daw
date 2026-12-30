use thiserror::Error;

pub const FOH_WAY_COUNT: usize = 4;
pub const FOH_PEQ_BANDS_PER_WAY: usize = 8;
pub const FOH_MAX_DELAY_MS: f32 = 250.0;
pub const FOH_MAX_SAMPLE_RATE_HZ: u32 = 96_000;
pub const FOH_DELAY_RING_CAPACITY: usize = 24_576;
pub const FOH_MIN_SAMPLE_RATE_HZ: u32 = 44_100;
pub const FOH_SILENCE_DBFS: f32 = -120.0;
pub const FOH_DENORMAL_THRESHOLD: f32 = 1.0e-24;
pub const FOH_AIR_SHELF_FREQ_HZ: f64 = 6_000.0;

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
            q: 0.707_106_77,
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
            rms_thermal_threshold_dbfs: -12.0,
            rms_attack_ms: 40.0,
            rms_release_ms: 250.0,
            peak_excursion_ceiling_dbfs: -0.5,
            peak_release_ms: 50.0,
            enabled: true,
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

impl FohWayConfig {
    pub fn default_for_role(role: FohWayRole) -> Self {
        let (hpf_hz, hpf_enabled, lpf_hz, lpf_enabled) = match role {
            FohWayRole::Sub => (20.0, false, 80.0, true),
            FohWayRole::LowMid => (80.0, true, 500.0, true),
            FohWayRole::HighMid => (500.0, true, 2_500.0, true),
            FohWayRole::HighFreq => (2_500.0, true, 20_000.0, false),
        };
        Self {
            role,
            hpf_hz,
            hpf_enabled,
            lpf_hz,
            lpf_enabled,
            gain_db: 0.0,
            delay_ms: 0.0,
            polarity_inverted: false,
            muted: false,
            peq_bands: [FohPeqBandConfig::default(); FOH_PEQ_BANDS_PER_WAY],
            limiter: FohDualLimiterConfig::default(),
        }
    }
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
        Self {
            ways: [
                FohWayConfig::default_for_role(FohWayRole::Sub),
                FohWayConfig::default_for_role(FohWayRole::LowMid),
                FohWayConfig::default_for_role(FohWayRole::HighMid),
                FohWayConfig::default_for_role(FohWayRole::HighFreq),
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
            input_peak_dbfs: FOH_SILENCE_DBFS,
            output_peak_dbfs: FOH_SILENCE_DBFS,
            output_rms_dbfs: FOH_SILENCE_DBFS,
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
            input_peak_dbfs: FOH_SILENCE_DBFS,
            ways: [FohWayTelemetry::default(); FOH_WAY_COUNT],
            clipped_samples: 0,
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum FohSpeakerDspError {
    #[error("采样率 {0} Hz 超出支持范围 44100..=96000 Hz")]
    UnsupportedSampleRate(u32),
    #[error("第 {way} 路延时 {delay_ms} ms 超出有效范围 0.0..=250.0 ms")]
    InvalidDelayMs { way: usize, delay_ms: f32 },
    #[error("第 {way} 路分频频率 {freq_hz} Hz 超出有效范围")]
    InvalidCrossoverFreq { way: usize, freq_hz: f32 },
    #[error("多路输出缓冲区长度与输入不一致")]
    BufferLengthMismatch,
    #[error("配置参数 {0} 包含非有限数值")]
    NonFiniteConfig(&'static str),
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), FohSpeakerDspError> {
    if !(FOH_MIN_SAMPLE_RATE_HZ..=FOH_MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(FohSpeakerDspError::UnsupportedSampleRate(sample_rate_hz));
    }
    Ok(())
}

pub fn validate_config(
    sample_rate_hz: u32,
    config: &FohProcessorConfig,
) -> Result<(), FohSpeakerDspError> {
    if !config.input_trim_db.is_finite() {
        return Err(FohSpeakerDspError::NonFiniteConfig("input_trim_db"));
    }
    if !config.air_absorption_shelf_db.is_finite() {
        return Err(FohSpeakerDspError::NonFiniteConfig(
            "air_absorption_shelf_db",
        ));
    }

    let max_xover_hz = (sample_rate_hz as f32) * 0.475;
    for (way_idx, way) in config.ways.iter().enumerate() {
        if !way.gain_db.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig("way.gain_db"));
        }
        if !way.delay_ms.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig("way.delay_ms"));
        }
        if way.delay_ms < 0.0 || way.delay_ms > FOH_MAX_DELAY_MS {
            return Err(FohSpeakerDspError::InvalidDelayMs {
                way: way_idx,
                delay_ms: way.delay_ms,
            });
        }
        if !way.hpf_hz.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig("way.hpf_hz"));
        }
        if !way.lpf_hz.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig("way.lpf_hz"));
        }
        if way.hpf_enabled && (way.hpf_hz < 10.0 || way.hpf_hz > max_xover_hz) {
            return Err(FohSpeakerDspError::InvalidCrossoverFreq {
                way: way_idx,
                freq_hz: way.hpf_hz,
            });
        }
        if way.lpf_enabled && (way.lpf_hz < 10.0 || way.lpf_hz > max_xover_hz) {
            return Err(FohSpeakerDspError::InvalidCrossoverFreq {
                way: way_idx,
                freq_hz: way.lpf_hz,
            });
        }
        for band in &way.peq_bands {
            if !band.freq_hz.is_finite() {
                return Err(FohSpeakerDspError::NonFiniteConfig("peq_band.freq_hz"));
            }
            if !band.gain_db.is_finite() {
                return Err(FohSpeakerDspError::NonFiniteConfig("peq_band.gain_db"));
            }
            if !band.q.is_finite() {
                return Err(FohSpeakerDspError::NonFiniteConfig("peq_band.q"));
            }
        }
        if !way.limiter.rms_thermal_threshold_dbfs.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig(
                "limiter.rms_thermal_threshold_dbfs",
            ));
        }
        if !way.limiter.rms_attack_ms.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig("limiter.rms_attack_ms"));
        }
        if !way.limiter.rms_release_ms.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig(
                "limiter.rms_release_ms",
            ));
        }
        if !way.limiter.peak_excursion_ceiling_dbfs.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig(
                "limiter.peak_excursion_ceiling_dbfs",
            ));
        }
        if !way.limiter.peak_release_ms.is_finite() {
            return Err(FohSpeakerDspError::NonFiniteConfig(
                "limiter.peak_release_ms",
            ));
        }
    }
    Ok(())
}

#[inline]
pub fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < FOH_DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

#[inline]
pub fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < 1.0e-30 {
        0.0
    } else {
        x
    }
}

#[inline]
pub fn db_to_linear_f32(db: f32) -> f32 {
    10.0_f32.powf(db * 0.05)
}

#[inline]
pub fn linear_to_dbfs(linear: f32) -> f32 {
    let clamped = linear.abs();
    if clamped <= 1.0e-6 {
        FOH_SILENCE_DBFS
    } else {
        (20.0 * clamped.log10()).max(FOH_SILENCE_DBFS)
    }
}
