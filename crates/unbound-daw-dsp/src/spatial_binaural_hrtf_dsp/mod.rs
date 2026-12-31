#[cfg(test)]
mod tests;

use core::f64::consts::PI;
use core::fmt;

pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
pub const SPEED_OF_SOUND_MPS: f64 = 343.0;
pub const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;
pub const MIN_HEAD_RADIUS_M: f64 = 0.05;
pub const MAX_HEAD_RADIUS_M: f64 = 0.14;
pub const MIN_AZIMUTH_DEG: f64 = -180.0;
pub const MAX_AZIMUTH_DEG: f64 = 180.0;
pub const MIN_ELEVATION_DEG: f64 = -90.0;
pub const MAX_ELEVATION_DEG: f64 = 90.0;
pub const DEFAULT_SPEAKER_AZIMUTH_DEG: f64 = 30.0;
pub const DEFAULT_ELEVATION_DEG: f64 = 0.0;
pub const DEFAULT_CROSSFEED_AMOUNT: f64 = 0.35;
pub const DEFAULT_SHADOW_CUTOFF_HZ: f64 = 700.0;
pub const MIN_SHADOW_CUTOFF_HZ: f64 = 200.0;
pub const MAX_SHADOW_CUTOFF_HZ: f64 = 4_000.0;
pub const DEFAULT_SMOOTHING_MS: f64 = 5.0;
pub const MIN_SMOOTHING_MS: f64 = 0.1;
pub const MAX_SMOOTHING_MS: f64 = 250.0;
pub const DENORMAL_THRESHOLD_F64: f64 = 1.0e-20;
pub const DENORMAL_THRESHOLD_F32: f32 = 1.0e-20;
pub const SAFETY_CEILING_F64: f64 = 8.0;
pub const SAFETY_CEILING_F32: f32 = 8.0;
pub const ITD_DELAY_CAPACITY: usize = 1024;
const ITD_DELAY_MASK: usize = ITD_DELAY_CAPACITY - 1;
const MIN_DELAY_SAMPLES: f64 = 1.0;
const MAX_DELAY_SAMPLES: f64 = (ITD_DELAY_CAPACITY - 4) as f64;
const HEAD_SHADOW_ALPHA_MIN: f64 = 0.1;
const PARAM_EPSILON: f64 = 1.0e-6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpatialBinauralHrtfError {
    InvalidSampleRate { sample_rate_hz: f64 },
    InvalidHeadRadius { radius_m: f64 },
    InvalidAzimuth { azimuth_deg: f64 },
    InvalidElevation { elevation_deg: f64 },
    InvalidCrossfeedAmount { amount: f64 },
    InvalidShadowCutoff { cutoff_hz: f64 },
    InvalidSmoothingTime { smoothing_ms: f64 },
    StereoBufferLengthMismatch { left_len: usize, right_len: usize },
    OddInterleavedLength { length: usize },
    NonFiniteParameter { field: &'static str },
}

impl SpatialBinauralHrtfError {
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate { .. } => {
                "采样率非法，必须为有限数值且位于 8000 至 384000 Hz 之间"
            }
            Self::InvalidHeadRadius { .. } => {
                "头模半径非法，必须为有限数值且位于 0.05 至 0.14 米之间"
            }
            Self::InvalidAzimuth { .. } => "方位角非法，必须为有限数值且位于 -180 至 180 度之间",
            Self::InvalidElevation { .. } => "仰角非法，必须为有限数值且位于 -90 至 90 度之间",
            Self::InvalidCrossfeedAmount { .. } => {
                "交叉馈送比例非法，必须为有限数值且位于 0.0 至 1.0 之间"
            }
            Self::InvalidShadowCutoff { .. } => {
                "头部阴影截止频率非法，必须为有限数值且位于 200 至 4000 Hz 之间"
            }
            Self::InvalidSmoothingTime { .. } => {
                "参数平滑时间常数非法，必须为有限数值且位于 0.1 至 250 毫秒之间"
            }
            Self::StereoBufferLengthMismatch { .. } => "立体声左右声道缓冲区长度不一致",
            Self::OddInterleavedLength { .. } => "交错立体声缓冲区长度必须为偶数",
            Self::NonFiniteParameter { .. } => "参数包含非法数值（NaN 或无穷大）",
        }
    }
}

impl fmt::Display for SpatialBinauralHrtfError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    formatter,
                    "{}（当前值：{sample_rate_hz} Hz）",
                    self.message_zh()
                )
            }
            Self::InvalidHeadRadius { radius_m } => {
                write!(formatter, "{}（当前值：{radius_m} m）", self.message_zh())
            }
            Self::InvalidAzimuth { azimuth_deg } => {
                write!(formatter, "{}（当前值：{azimuth_deg}°）", self.message_zh())
            }
            Self::InvalidElevation { elevation_deg } => {
                write!(
                    formatter,
                    "{}（当前值：{elevation_deg}°）",
                    self.message_zh()
                )
            }
            Self::InvalidCrossfeedAmount { amount } => {
                write!(formatter, "{}（当前值：{amount}）", self.message_zh())
            }
            Self::InvalidShadowCutoff { cutoff_hz } => {
                write!(formatter, "{}（当前值：{cutoff_hz} Hz）", self.message_zh())
            }
            Self::InvalidSmoothingTime { smoothing_ms } => {
                write!(
                    formatter,
                    "{}（当前值：{smoothing_ms} ms）",
                    self.message_zh()
                )
            }
            Self::StereoBufferLengthMismatch {
                left_len,
                right_len,
            } => {
                write!(
                    formatter,
                    "{}（左声道：{left_len}，右声道：{right_len}）",
                    self.message_zh()
                )
            }
            Self::OddInterleavedLength { length } => {
                write!(formatter, "{}（当前长度：{length}）", self.message_zh())
            }
            Self::NonFiniteParameter { field } => {
                write!(formatter, "{}（字段：{field}）", self.message_zh())
            }
        }
    }
}

impl std::error::Error for SpatialBinauralHrtfError {}

#[inline]
pub fn normalize_zero_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

#[inline]
pub fn flush_denormal_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        normalize_zero_f64(value)
    }
}

#[inline]
pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        normalize_zero_f64(value.clamp(-SAFETY_CEILING_F64, SAFETY_CEILING_F64))
    }
}

#[inline]
pub fn sanitize_f64_counted(value: f64, sanitized_count: &mut u64) -> f64 {
    if !value.is_finite() {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    if value.abs() < DENORMAL_THRESHOLD_F64 {
        if value != 0.0 {
            *sanitized_count = sanitized_count.saturating_add(1);
        }
        return 0.0;
    }
    let clamped = value.clamp(-SAFETY_CEILING_F64, SAFETY_CEILING_F64);
    if clamped != value {
        *sanitized_count = sanitized_count.saturating_add(1);
    }
    normalize_zero_f64(clamped)
}

#[inline]
pub fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD_F32 {
        0.0
    } else {
        let clamped = value.clamp(-SAFETY_CEILING_F32, SAFETY_CEILING_F32);
        if clamped == 0.0 { 0.0 } else { clamped }
    }
}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<f64, SpatialBinauralHrtfError> {
    if !sample_rate_hz.is_finite() {
        return Err(SpatialBinauralHrtfError::NonFiniteParameter {
            field: "sample_rate_hz",
        });
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(SpatialBinauralHrtfError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(sample_rate_hz)
}

pub fn validate_head_radius(radius_m: f64) -> Result<f64, SpatialBinauralHrtfError> {
    if !radius_m.is_finite() {
        return Err(SpatialBinauralHrtfError::NonFiniteParameter {
            field: "head_radius_m",
        });
    }
    if !(MIN_HEAD_RADIUS_M..=MAX_HEAD_RADIUS_M).contains(&radius_m) {
        return Err(SpatialBinauralHrtfError::InvalidHeadRadius { radius_m });
    }
    Ok(radius_m)
}

pub fn validate_azimuth_deg(azimuth_deg: f64) -> Result<f64, SpatialBinauralHrtfError> {
    if !azimuth_deg.is_finite() {
        return Err(SpatialBinauralHrtfError::NonFiniteParameter {
            field: "azimuth_deg",
        });
    }
    if !(MIN_AZIMUTH_DEG..=MAX_AZIMUTH_DEG).contains(&azimuth_deg) {
        return Err(SpatialBinauralHrtfError::InvalidAzimuth { azimuth_deg });
    }
    Ok(normalize_zero_f64(azimuth_deg))
}

pub fn validate_elevation_deg(elevation_deg: f64) -> Result<f64, SpatialBinauralHrtfError> {
    if !elevation_deg.is_finite() {
        return Err(SpatialBinauralHrtfError::NonFiniteParameter {
            field: "elevation_deg",
        });
    }
    if !(MIN_ELEVATION_DEG..=MAX_ELEVATION_DEG).contains(&elevation_deg) {
        return Err(SpatialBinauralHrtfError::InvalidElevation { elevation_deg });
    }
    Ok(normalize_zero_f64(elevation_deg))
}

pub fn validate_crossfeed_amount(amount: f64) -> Result<f64, SpatialBinauralHrtfError> {
    if !amount.is_finite() {
        return Err(SpatialBinauralHrtfError::NonFiniteParameter {
            field: "crossfeed_amount",
        });
    }
    if !(0.0..=1.0).contains(&amount) {
        return Err(SpatialBinauralHrtfError::InvalidCrossfeedAmount { amount });
    }
    Ok(normalize_zero_f64(amount))
}

pub fn validate_shadow_cutoff_hz(cutoff_hz: f64) -> Result<f64, SpatialBinauralHrtfError> {
    if !cutoff_hz.is_finite() {
        return Err(SpatialBinauralHrtfError::NonFiniteParameter {
            field: "shadow_cutoff_hz",
        });
    }
    if !(MIN_SHADOW_CUTOFF_HZ..=MAX_SHADOW_CUTOFF_HZ).contains(&cutoff_hz) {
        return Err(SpatialBinauralHrtfError::InvalidShadowCutoff { cutoff_hz });
    }
    Ok(cutoff_hz)
}

pub fn validate_smoothing_ms(smoothing_ms: f64) -> Result<f64, SpatialBinauralHrtfError> {
    if !smoothing_ms.is_finite() {
        return Err(SpatialBinauralHrtfError::NonFiniteParameter {
            field: "smoothing_ms",
        });
    }
    if !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&smoothing_ms) {
        return Err(SpatialBinauralHrtfError::InvalidSmoothingTime { smoothing_ms });
    }
    Ok(smoothing_ms)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BinauralCrossfeedPreset {
    StandardNearfield,
    WideStudio,
    NarrowReference,
    NaturalHeadphone,
}

impl BinauralCrossfeedPreset {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::StandardNearfield => "标准近场监听（±30°）",
            Self::WideStudio => "宽阔混音棚（±45°）",
            Self::NarrowReference => "紧凑参考监听（±20°）",
            Self::NaturalHeadphone => "自然耳机声像（±35°）",
        }
    }

    pub const fn to_config(self, sample_rate_hz: f64) -> SpatialBinauralConfig {
        match self {
            Self::StandardNearfield => SpatialBinauralConfig {
                sample_rate_hz,
                head_radius_m: DEFAULT_HEAD_RADIUS_M,
                speaker_azimuth_deg: 30.0,
                elevation_deg: 0.0,
                crossfeed_amount: 0.35,
                shadow_cutoff_hz: 700.0,
                smoothing_ms: DEFAULT_SMOOTHING_MS,
                bypass: false,
            },
            Self::WideStudio => SpatialBinauralConfig {
                sample_rate_hz,
                head_radius_m: DEFAULT_HEAD_RADIUS_M,
                speaker_azimuth_deg: 45.0,
                elevation_deg: 0.0,
                crossfeed_amount: 0.25,
                shadow_cutoff_hz: 850.0,
                smoothing_ms: DEFAULT_SMOOTHING_MS,
                bypass: false,
            },
            Self::NarrowReference => SpatialBinauralConfig {
                sample_rate_hz,
                head_radius_m: DEFAULT_HEAD_RADIUS_M,
                speaker_azimuth_deg: 20.0,
                elevation_deg: 0.0,
                crossfeed_amount: 0.45,
                shadow_cutoff_hz: 600.0,
                smoothing_ms: DEFAULT_SMOOTHING_MS,
                bypass: false,
            },
            Self::NaturalHeadphone => SpatialBinauralConfig {
                sample_rate_hz,
                head_radius_m: DEFAULT_HEAD_RADIUS_M,
                speaker_azimuth_deg: 35.0,
                elevation_deg: 5.0,
                crossfeed_amount: 0.30,
                shadow_cutoff_hz: 750.0,
                smoothing_ms: 8.0,
                bypass: false,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialBinauralConfig {
    pub sample_rate_hz: f64,
    pub head_radius_m: f64,
    pub speaker_azimuth_deg: f64,
    pub elevation_deg: f64,
    pub crossfeed_amount: f64,
    pub shadow_cutoff_hz: f64,
    pub smoothing_ms: f64,
    pub bypass: bool,
}

impl SpatialBinauralConfig {
    pub fn validate(&self) -> Result<(), SpatialBinauralHrtfError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_head_radius(self.head_radius_m)?;
        validate_azimuth_deg(self.speaker_azimuth_deg)?;
        validate_elevation_deg(self.elevation_deg)?;
        validate_crossfeed_amount(self.crossfeed_amount)?;
        validate_shadow_cutoff_hz(self.shadow_cutoff_hz)?;
        validate_smoothing_ms(self.smoothing_ms)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialBinauralTelemetry {
    pub smoothed_azimuth_deg: f64,
    pub smoothed_elevation_deg: f64,
    pub smoothed_crossfeed_amount: f64,
    pub left_itd_samples: f64,
    pub right_itd_samples: f64,
    pub sanitized_sample_count: u64,
    pub peak_abs_output: f64,
    pub is_bypassed: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    pub fn new(initial: f64, sample_rate_hz: f64, smoothing_ms: f64) -> Self {
        let safe_initial = flush_denormal_f64(initial);
        Self {
            current: safe_initial,
            target: safe_initial,
            coeff: Self::compute_coeff(sample_rate_hz, smoothing_ms),
        }
    }

    pub fn compute_coeff(sample_rate_hz: f64, smoothing_ms: f64) -> f64 {
        let tau_s = (smoothing_ms * 0.001).max(1.0e-5);
        let safe_sr = sample_rate_hz.max(MIN_SAMPLE_RATE_HZ);
        1.0 - (-1.0 / (tau_s * safe_sr)).exp()
    }

    pub fn reconfigure(&mut self, sample_rate_hz: f64, smoothing_ms: f64) {
        self.coeff = Self::compute_coeff(sample_rate_hz, smoothing_ms);
    }

    pub fn set_target(&mut self, target: f64) {
        self.target = flush_denormal_f64(target);
    }

    pub fn snap_to(&mut self, value: f64) {
        let safe = flush_denormal_f64(value);
        self.current = safe;
        self.target = safe;
    }

    #[inline]
    pub fn next_sample(&mut self) -> f64 {
        let delta = self.target - self.current;
        if delta.abs() <= PARAM_EPSILON {
            self.current = self.target;
        } else {
            self.current = flush_denormal_f64(self.current + self.coeff * delta);
        }
        self.current
    }

    #[inline]
    pub const fn current(&self) -> f64 {
        self.current
    }

    #[inline]
    pub const fn target(&self) -> f64 {
        self.target
    }

    #[inline]
    pub fn is_settled(&self) -> bool {
        (self.target - self.current).abs() <= PARAM_EPSILON
    }
}

#[derive(Debug, Clone)]
pub struct FixedItdDelayLine {
    buffer: [f64; ITD_DELAY_CAPACITY],
    write_index: usize,
}

impl FixedItdDelayLine {
    pub const fn new() -> Self {
        Self {
            buffer: [0.0; ITD_DELAY_CAPACITY],
            write_index: 0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
    }

    #[inline]
    pub fn push_and_read(&mut self, input: f64, delay_samples: f64) -> f64 {
        let clean_input = sanitize_f64(input);
        self.buffer[self.write_index] = clean_input;

        let safe_delay = if delay_samples.is_finite() {
            delay_samples.clamp(MIN_DELAY_SAMPLES, MAX_DELAY_SAMPLES)
        } else {
            MIN_DELAY_SAMPLES
        };

        let int_delay = safe_delay.floor();
        let frac = safe_delay - int_delay;
        let base_offset = int_delay as usize;

        let idx_m1 = self.write_index.wrapping_sub(base_offset.saturating_sub(1)) & ITD_DELAY_MASK;
        let idx_0 = self.write_index.wrapping_sub(base_offset) & ITD_DELAY_MASK;
        let idx_p1 = self.write_index.wrapping_sub(base_offset + 1) & ITD_DELAY_MASK;
        let idx_p2 = self.write_index.wrapping_sub(base_offset + 2) & ITD_DELAY_MASK;

        let ym1 = self.buffer[idx_m1];
        let y0 = self.buffer[idx_0];
        let y1 = self.buffer[idx_p1];
        let y2 = self.buffer[idx_p2];

        let c0 = y0;
        let c1 = (-ym1 / 3.0) - (0.5 * y0) + y1 - (y2 / 6.0);
        let c2 = 0.5 * (ym1 + y1) - y0;
        let c3 = (y2 - ym1) / 6.0 + 0.5 * (y0 - y1);

        let output = ((c3 * frac + c2) * frac + c1) * frac + c0;
        self.write_index = (self.write_index + 1) & ITD_DELAY_MASK;
        sanitize_f64(output)
    }
}

impl Default for FixedItdDelayLine {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FirstOrderHeadShadow {
    b0: f64,
    b1: f64,
    a1: f64,
    x1: f64,
    y1: f64,
}

impl FirstOrderHeadShadow {
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            a1: 0.0,
            x1: 0.0,
            y1: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    pub fn update_brown_duda(
        &mut self,
        sample_rate_hz: f64,
        head_radius_m: f64,
        incidence_rad: f64,
        shadow_cutoff_hz: f64,
    ) {
        let safe_sr = sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let safe_radius = head_radius_m.clamp(MIN_HEAD_RADIUS_M, MAX_HEAD_RADIUS_M);
        let safe_cutoff = shadow_cutoff_hz.clamp(MIN_SHADOW_CUTOFF_HZ, MAX_SHADOW_CUTOFF_HZ);
        let omega_head = (2.0 * PI * safe_cutoff).min(SPEED_OF_SOUND_MPS / safe_radius * 1.6);
        let alpha = (1.0 + 0.5 * HEAD_SHADOW_ALPHA_MIN)
            + (1.0 - 0.5 * HEAD_SHADOW_ALPHA_MIN) * incidence_rad.cos();
        let inv_k = omega_head / (2.0 * safe_sr);
        let denom = (1.0 + inv_k).max(1.0e-9);

        self.b0 = (alpha + inv_k) / denom;
        self.b1 = (inv_k - alpha) / denom;
        self.a1 = (inv_k - 1.0) / denom;
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = self.b0 * x + self.b1 * self.x1 - self.a1 * self.y1;
        let clean_y = sanitize_f64(y);
        self.x1 = x;
        self.y1 = clean_y;
        clean_y
    }
}

impl Default for FirstOrderHeadShadow {
    fn default() -> Self {
        Self::identity()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BiquadFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadFilter {
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn configure_high_shelf(
        &mut self,
        sample_rate_hz: f64,
        freq_hz: f64,
        q: f64,
        gain_db: f64,
    ) {
        let safe_sr = sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let safe_freq = freq_hz.clamp(20.0, 0.45 * safe_sr);
        let safe_q = q.clamp(0.1, 10.0);
        let safe_gain_db = gain_db.clamp(-24.0, 24.0);

        let a = 10.0_f64.powf(safe_gain_db / 40.0);
        let w0 = 2.0 * PI * safe_freq / safe_sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * safe_q);
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let a0 = ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha).max(1.0e-12);
        self.b0 = (a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha)) / a0;
        self.b1 = (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0)) / a0;
        self.b2 = (a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha)) / a0;
        self.a1 = (2.0 * ((a - 1.0) - (a + 1.0) * cos_w0)) / a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha) / a0;
    }

    pub fn configure_peaking(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) {
        let safe_sr = sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let safe_freq = freq_hz.clamp(20.0, 0.45 * safe_sr);
        let safe_q = q.clamp(0.1, 12.0);
        let safe_gain_db = gain_db.clamp(-18.0, 18.0);

        let a = 10.0_f64.powf(safe_gain_db / 40.0);
        let w0 = 2.0 * PI * safe_freq / safe_sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * safe_q);

        let a0 = (1.0 + alpha / a).max(1.0e-12);
        self.b0 = (1.0 + alpha * a) / a0;
        self.b1 = (-2.0 * cos_w0) / a0;
        self.b2 = (1.0 - alpha * a) / a0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha / a) / a0;
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = self.b0 * x + self.z1;
        let clean_y = sanitize_f64(y);
        self.z1 = flush_denormal_f64(self.b1 * x - self.a1 * clean_y + self.z2);
        self.z2 = flush_denormal_f64(self.b2 * x - self.a2 * clean_y);
        clean_y
    }
}

impl Default for BiquadFilter {
    fn default() -> Self {
        Self::identity()
    }
}

pub fn compute_woodworth_itd_seconds(head_radius_m: f64, azimuth_rad: f64) -> f64 {
    let safe_radius = head_radius_m.clamp(MIN_HEAD_RADIUS_M, MAX_HEAD_RADIUS_M);
    let abs_angle = azimuth_rad.sin().abs().asin();
    (safe_radius / SPEED_OF_SOUND_MPS) * (abs_angle + abs_angle.sin())
}

pub fn compute_binaural_itd_samples(
    sample_rate_hz: f64,
    head_radius_m: f64,
    azimuth_deg: f64,
    elevation_deg: f64,
) -> (f64, f64) {
    let safe_sr = sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let az_rad = azimuth_deg
        .clamp(MIN_AZIMUTH_DEG, MAX_AZIMUTH_DEG)
        .to_radians();
    let el_rad = elevation_deg
        .clamp(MIN_ELEVATION_DEG, MAX_ELEVATION_DEG)
        .to_radians();
    let lateral_factor = el_rad.cos().abs();
    let base_itd_samples =
        (compute_woodworth_itd_seconds(head_radius_m, az_rad) * lateral_factor * safe_sr)
            .clamp(0.0, MAX_DELAY_SAMPLES - MIN_DELAY_SAMPLES);

    if az_rad.sin() >= 0.0 {
        (MIN_DELAY_SAMPLES + base_itd_samples, MIN_DELAY_SAMPLES)
    } else {
        (MIN_DELAY_SAMPLES, MIN_DELAY_SAMPLES + base_itd_samples)
    }
}

fn compute_contralateral_incidence_rad(azimuth_deg: f64, elevation_deg: f64) -> f64 {
    let az_rad = azimuth_deg
        .clamp(MIN_AZIMUTH_DEG, MAX_AZIMUTH_DEG)
        .to_radians();
    let el_rad = elevation_deg
        .clamp(MIN_ELEVATION_DEG, MAX_ELEVATION_DEG)
        .to_radians();
    let cos_angle = (-az_rad.sin().abs() * el_rad.cos()).clamp(-1.0, 1.0);
    cos_angle.acos()
}

#[derive(Debug, Clone)]
pub struct SpatialBinauralHrtfProcessor {
    config: SpatialBinauralConfig,
    azimuth_smoother: ParamSmoother,
    elevation_smoother: ParamSmoother,
    crossfeed_smoother: ParamSmoother,
    bypass_mix_smoother: ParamSmoother,
    cross_delay_l_to_r: FixedItdDelayLine,
    cross_delay_r_to_l: FixedItdDelayLine,
    head_shadow_l_to_r: FirstOrderHeadShadow,
    head_shadow_r_to_l: FirstOrderHeadShadow,
    ild_shelf_l_to_r: BiquadFilter,
    ild_shelf_r_to_l: BiquadFilter,
    pinna_l: BiquadFilter,
    pinna_r: BiquadFilter,
    cached_azimuth_deg: f64,
    cached_elevation_deg: f64,
    cached_shadow_cutoff_hz: f64,
    last_left_itd_samples: f64,
    last_right_itd_samples: f64,
    sanitized_sample_count: u64,
    peak_abs_output: f64,
}

impl SpatialBinauralHrtfProcessor {
    pub fn new(config: SpatialBinauralConfig) -> Result<Self, SpatialBinauralHrtfError> {
        config.validate()?;
        let bypass_target = if config.bypass { 1.0 } else { 0.0 };
        let mut processor = Self {
            config,
            azimuth_smoother: ParamSmoother::new(
                config.speaker_azimuth_deg,
                config.sample_rate_hz,
                config.smoothing_ms,
            ),
            elevation_smoother: ParamSmoother::new(
                config.elevation_deg,
                config.sample_rate_hz,
                config.smoothing_ms,
            ),
            crossfeed_smoother: ParamSmoother::new(
                config.crossfeed_amount,
                config.sample_rate_hz,
                config.smoothing_ms,
            ),
            bypass_mix_smoother: ParamSmoother::new(
                bypass_target,
                config.sample_rate_hz,
                config.smoothing_ms,
            ),
            cross_delay_l_to_r: FixedItdDelayLine::new(),
            cross_delay_r_to_l: FixedItdDelayLine::new(),
            head_shadow_l_to_r: FirstOrderHeadShadow::identity(),
            head_shadow_r_to_l: FirstOrderHeadShadow::identity(),
            ild_shelf_l_to_r: BiquadFilter::identity(),
            ild_shelf_r_to_l: BiquadFilter::identity(),
            pinna_l: BiquadFilter::identity(),
            pinna_r: BiquadFilter::identity(),
            cached_azimuth_deg: f64::NAN,
            cached_elevation_deg: f64::NAN,
            cached_shadow_cutoff_hz: f64::NAN,
            last_left_itd_samples: MIN_DELAY_SAMPLES,
            last_right_itd_samples: MIN_DELAY_SAMPLES,
            sanitized_sample_count: 0,
            peak_abs_output: 0.0,
        };
        processor.update_filters(
            config.speaker_azimuth_deg,
            config.elevation_deg,
            config.shadow_cutoff_hz,
        );
        Ok(processor)
    }

    pub fn from_preset(
        sample_rate_hz: f64,
        preset: BinauralCrossfeedPreset,
    ) -> Result<Self, SpatialBinauralHrtfError> {
        Self::new(preset.to_config(sample_rate_hz))
    }

    pub const fn config(&self) -> &SpatialBinauralConfig {
        &self.config
    }

    pub fn set_azimuth_deg(&mut self, azimuth_deg: f64) -> Result<(), SpatialBinauralHrtfError> {
        let valid = validate_azimuth_deg(azimuth_deg)?;
        self.config.speaker_azimuth_deg = valid;
        self.azimuth_smoother.set_target(valid);
        Ok(())
    }

    pub fn set_elevation_deg(
        &mut self,
        elevation_deg: f64,
    ) -> Result<(), SpatialBinauralHrtfError> {
        let valid = validate_elevation_deg(elevation_deg)?;
        self.config.elevation_deg = valid;
        self.elevation_smoother.set_target(valid);
        Ok(())
    }

    pub fn set_crossfeed_amount(&mut self, amount: f64) -> Result<(), SpatialBinauralHrtfError> {
        let valid = validate_crossfeed_amount(amount)?;
        self.config.crossfeed_amount = valid;
        self.crossfeed_smoother.set_target(valid);
        Ok(())
    }

    pub fn set_shadow_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), SpatialBinauralHrtfError> {
        let valid = validate_shadow_cutoff_hz(cutoff_hz)?;
        self.config.shadow_cutoff_hz = valid;
        self.update_filters(
            self.azimuth_smoother.current(),
            self.elevation_smoother.current(),
            valid,
        );
        Ok(())
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), SpatialBinauralHrtfError> {
        let valid = validate_smoothing_ms(smoothing_ms)?;
        self.config.smoothing_ms = valid;
        self.azimuth_smoother
            .reconfigure(self.config.sample_rate_hz, valid);
        self.elevation_smoother
            .reconfigure(self.config.sample_rate_hz, valid);
        self.crossfeed_smoother
            .reconfigure(self.config.sample_rate_hz, valid);
        self.bypass_mix_smoother
            .reconfigure(self.config.sample_rate_hz, valid);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
        self.bypass_mix_smoother
            .set_target(if bypass { 1.0 } else { 0.0 });
    }

    pub fn reset(&mut self) {
        self.cross_delay_l_to_r.reset();
        self.cross_delay_r_to_l.reset();
        self.head_shadow_l_to_r.reset();
        self.head_shadow_r_to_l.reset();
        self.ild_shelf_l_to_r.reset();
        self.ild_shelf_r_to_l.reset();
        self.pinna_l.reset();
        self.pinna_r.reset();
        self.azimuth_smoother
            .snap_to(self.config.speaker_azimuth_deg);
        self.elevation_smoother.snap_to(self.config.elevation_deg);
        self.crossfeed_smoother
            .snap_to(self.config.crossfeed_amount);
        self.bypass_mix_smoother
            .snap_to(if self.config.bypass { 1.0 } else { 0.0 });
        self.peak_abs_output = 0.0;
        self.sanitized_sample_count = 0;
        self.update_filters(
            self.config.speaker_azimuth_deg,
            self.config.elevation_deg,
            self.config.shadow_cutoff_hz,
        );
    }

    pub fn telemetry(&self) -> SpatialBinauralTelemetry {
        SpatialBinauralTelemetry {
            smoothed_azimuth_deg: self.azimuth_smoother.current(),
            smoothed_elevation_deg: self.elevation_smoother.current(),
            smoothed_crossfeed_amount: self.crossfeed_smoother.current(),
            left_itd_samples: self.last_left_itd_samples,
            right_itd_samples: self.last_right_itd_samples,
            sanitized_sample_count: self.sanitized_sample_count,
            peak_abs_output: self.peak_abs_output,
            is_bypassed: self.config.bypass,
        }
    }

    fn update_filters(&mut self, azimuth_deg: f64, elevation_deg: f64, shadow_cutoff_hz: f64) {
        let az_changed = (azimuth_deg - self.cached_azimuth_deg).abs() > 1.0e-3
            || self.cached_azimuth_deg.is_nan();
        let el_changed = (elevation_deg - self.cached_elevation_deg).abs() > 1.0e-3
            || self.cached_elevation_deg.is_nan();
        let cut_changed = (shadow_cutoff_hz - self.cached_shadow_cutoff_hz).abs() > 1.0e-2
            || self.cached_shadow_cutoff_hz.is_nan();

        if !az_changed && !el_changed && !cut_changed {
            return;
        }

        let incidence_rad = compute_contralateral_incidence_rad(azimuth_deg, elevation_deg);
        self.head_shadow_l_to_r.update_brown_duda(
            self.config.sample_rate_hz,
            self.config.head_radius_m,
            incidence_rad,
            shadow_cutoff_hz,
        );
        self.head_shadow_r_to_l.update_brown_duda(
            self.config.sample_rate_hz,
            self.config.head_radius_m,
            incidence_rad,
            shadow_cutoff_hz,
        );

        let sin_az = azimuth_deg.to_radians().sin().abs();
        let shelf_atten_db = -3.0 - 7.5 * sin_az;
        self.ild_shelf_l_to_r.configure_high_shelf(
            self.config.sample_rate_hz,
            (shadow_cutoff_hz * 1.4).clamp(400.0, 6_000.0),
            0.707,
            shelf_atten_db,
        );
        self.ild_shelf_r_to_l.configure_high_shelf(
            self.config.sample_rate_hz,
            (shadow_cutoff_hz * 1.4).clamp(400.0, 6_000.0),
            0.707,
            shelf_atten_db,
        );

        let el_norm = (elevation_deg / MAX_ELEVATION_DEG).clamp(-1.0, 1.0);
        let pinna_freq_hz = (6_500.0 + el_norm * 2_200.0).clamp(3_500.0, 10_500.0);
        let pinna_gain_db = el_norm * 3.0;
        self.pinna_l.configure_peaking(
            self.config.sample_rate_hz,
            pinna_freq_hz,
            1.8,
            pinna_gain_db,
        );
        self.pinna_r.configure_peaking(
            self.config.sample_rate_hz,
            pinna_freq_hz,
            1.8,
            pinna_gain_db,
        );

        self.cached_azimuth_deg = azimuth_deg;
        self.cached_elevation_deg = elevation_deg;
        self.cached_shadow_cutoff_hz = shadow_cutoff_hz;
    }

    #[inline]
    pub fn process_sample_f64(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = sanitize_f64_counted(left, &mut self.sanitized_sample_count);
        let in_r = sanitize_f64_counted(right, &mut self.sanitized_sample_count);

        let az_deg = self.azimuth_smoother.next_sample();
        let el_deg = self.elevation_smoother.next_sample();
        let crossfeed = self.crossfeed_smoother.next_sample().clamp(0.0, 1.0);
        let bypass_mix = self.bypass_mix_smoother.next_sample().clamp(0.0, 1.0);

        self.update_filters(az_deg, el_deg, self.config.shadow_cutoff_hz);

        let (left_delay, right_delay) = compute_binaural_itd_samples(
            self.config.sample_rate_hz,
            self.config.head_radius_m,
            az_deg,
            el_deg,
        );
        self.last_left_itd_samples = left_delay;
        self.last_right_itd_samples = right_delay;

        let cross_delay_for_r = left_delay.max(right_delay);
        let cross_delay_for_l = cross_delay_for_r;

        let delayed_l_to_r = self
            .cross_delay_l_to_r
            .push_and_read(in_l, cross_delay_for_r);
        let delayed_r_to_l = self
            .cross_delay_r_to_l
            .push_and_read(in_r, cross_delay_for_l);

        let shadow_l_to_r = self
            .ild_shelf_l_to_r
            .process(self.head_shadow_l_to_r.process(delayed_l_to_r));
        let shadow_r_to_l = self
            .ild_shelf_r_to_l
            .process(self.head_shadow_r_to_l.process(delayed_r_to_l));

        let direct_gain = (1.0 - 0.5 * crossfeed * crossfeed).sqrt();
        let cross_gain = crossfeed * 0.65;

        let wet_l = self
            .pinna_l
            .process(in_l * direct_gain + shadow_r_to_l * cross_gain);
        let wet_r = self
            .pinna_r
            .process(in_r * direct_gain + shadow_l_to_r * cross_gain);

        let out_l = sanitize_f64_counted(
            wet_l * (1.0 - bypass_mix) + in_l * bypass_mix,
            &mut self.sanitized_sample_count,
        );
        let out_r = sanitize_f64_counted(
            wet_r * (1.0 - bypass_mix) + in_r * bypass_mix,
            &mut self.sanitized_sample_count,
        );

        let sample_peak = out_l.abs().max(out_r.abs());
        if sample_peak > self.peak_abs_output {
            self.peak_abs_output = sample_peak;
        }

        (out_l, out_r)
    }

    #[inline]
    pub fn process_sample_f32(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_sample_f64(f64::from(left), f64::from(right));
        (sanitize_f32(out_l as f32), sanitize_f32(out_r as f32))
    }

    pub fn process_stereo_block_f64(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), SpatialBinauralHrtfError> {
        if left.len() != right.len() {
            return Err(SpatialBinauralHrtfError::StereoBufferLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for (l_sample, r_sample) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_f64(*l_sample, *r_sample);
            *l_sample = out_l;
            *r_sample = out_r;
        }
        Ok(())
    }

    pub fn process_stereo_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), SpatialBinauralHrtfError> {
        if left.len() != right.len() {
            return Err(SpatialBinauralHrtfError::StereoBufferLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for (l_sample, r_sample) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_f32(*l_sample, *r_sample);
            *l_sample = out_l;
            *r_sample = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo_f32(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), SpatialBinauralHrtfError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(SpatialBinauralHrtfError::OddInterleavedLength {
                length: buffer.len(),
            });
        }
        for frame in buffer.chunks_exact_mut(2) {
            let (out_l, out_r) = self.process_sample_f32(frame[0], frame[1]);
            frame[0] = out_l;
            frame[1] = out_r;
        }
        Ok(())
    }
}
