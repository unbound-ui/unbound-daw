use std::fmt;

pub const MAX_DEZIPPER_LANES: usize = 256;
pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-24_f32;
pub const SETTLE_EPSILON: f32 = 1.0e-4_f32;
pub const MIN_SAMPLE_RATE_HZ: f32 = 1.0_f32;
pub const MAX_SAMPLE_RATE_HZ: f32 = 1_000_000.0_f32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DezipperCurveMode {
    OnePoleExponential,
    LinearRamp,
    SlewRateLimited,
    CubicHermite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwareTakeoverMode {
    ImmediateJump,
    PickupLatch,
    ValueScaling,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneDezipperConfig {
    pub curve_mode: DezipperCurveMode,
    pub takeover_mode: HardwareTakeoverMode,
    pub smoothing_time_ms: f32,
    pub max_slew_per_second: f32,
    pub pickup_window: f32,
    pub min_value: f32,
    pub max_value: f32,
}

impl Default for LaneDezipperConfig {
    fn default() -> Self {
        Self {
            curve_mode: DezipperCurveMode::OnePoleExponential,
            takeover_mode: HardwareTakeoverMode::PickupLatch,
            smoothing_time_ms: 20.0_f32,
            max_slew_per_second: 50.0_f32,
            pickup_window: 0.02_f32,
            min_value: 0.0_f32,
            max_value: 1.0_f32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DezipperError {
    InvalidSampleRate(f32),
    LaneCountOutOfRange { requested: usize, max: usize },
    LaneIndexOutOfBounds { lane: usize, count: usize },
    NonFiniteConfigParameter,
}

impl fmt::Display for DezipperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate(rate) => write!(f, "invalid sample rate: {rate}"),
            Self::LaneCountOutOfRange { requested, max } => {
                write!(f, "lane count {requested} out of range (max {max})")
            }
            Self::LaneIndexOutOfBounds { lane, count } => {
                write!(f, "lane index {lane} out of bounds (count {count})")
            }
            Self::NonFiniteConfigParameter => write!(f, "non-finite or invalid config parameter"),
        }
    }
}

impl std::error::Error for DezipperError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneTelemetry {
    pub current_value: f32,
    pub target_value: f32,
    pub is_settled: bool,
    pub is_latched: bool,
    pub max_step_delta_seen: f32,
}

#[inline]
pub fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_FLUSH_THRESHOLD {
        0.0_f32
    } else {
        value
    }
}

#[inline]
pub fn sanitize_clamped(value: f32, fallback: f32, min_value: f32, max_value: f32) -> f32 {
    let safe_fallback = if fallback.is_finite() {
        fallback.clamp(min_value, max_value)
    } else {
        min_value
    };
    let candidate = if value.is_finite() {
        value
    } else {
        safe_fallback
    };
    flush_denormal(candidate.clamp(min_value, max_value))
}

pub fn validate_sample_rate(sample_rate_hz: f32) -> Result<f32, DezipperError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(DezipperError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(sample_rate_hz)
}

pub fn validate_config(config: LaneDezipperConfig) -> Result<LaneDezipperConfig, DezipperError> {
    if !config.smoothing_time_ms.is_finite()
        || !config.max_slew_per_second.is_finite()
        || !config.pickup_window.is_finite()
        || !config.min_value.is_finite()
        || !config.max_value.is_finite()
        || config.smoothing_time_ms < 0.0_f32
        || config.max_slew_per_second < 0.0_f32
        || config.pickup_window < 0.0_f32
        || config.min_value > config.max_value
    {
        return Err(DezipperError::NonFiniteConfigParameter);
    }
    Ok(config)
}
