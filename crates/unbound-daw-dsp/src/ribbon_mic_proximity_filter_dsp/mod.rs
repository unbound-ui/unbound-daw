#[cfg(test)]
mod tests;

const PI_F64: f64 = core::f64::consts::PI;
const LN10_F64: f64 = core::f64::consts::LN_10;
const LN2_F64: f64 = core::f64::consts::LN_2;
const SPEED_OF_SOUND_MPS: f64 = 343.0;
const DENORMAL_FLOOR_F64: f64 = 1.0e-24;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DISTANCE_M: f32 = 0.02;
const MAX_DISTANCE_M: f32 = 4.0;
const MIN_SHELF_HZ: f32 = 40.0;
const MAX_SHELF_HZ: f32 = 600.0;
const MIN_SHELF_SLOPE: f32 = 0.3;
const MAX_SHELF_SLOPE: f32 = 1.5;
const MIN_HPF_HZ: f32 = 20.0;
const MAX_HPF_HZ: f32 = 300.0;
const MAX_COMPENSATION_DB: f32 = 18.0;
const MAX_TRIM_DB: f32 = 18.0;
const MAX_TRACKING_AMOUNT: f32 = 1.0;
const MAX_RAMP_MS: f32 = 250.0;
const MAX_STRENGTH: f32 = 2.0;

#[inline]
fn abs_f32(value: f32) -> f32 {
    if value < 0.0 { -value } else { value }
}

#[inline]
fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

#[inline]
fn clamp_f32(value: f32, min_val: f32, max_val: f32) -> f32 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

#[inline]
fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

#[inline]
fn sanitize_f32(value: f32) -> (f32, bool) {
    if value.is_finite() {
        (value, false)
    } else {
        (0.0, true)
    }
}

#[inline]
fn flush_denormal_f64(value: f64) -> (f64, bool) {
    if !value.is_finite() {
        return (0.0, true);
    }
    if value != 0.0 && abs_f64(value) < DENORMAL_FLOOR_F64 {
        (0.0, true)
    } else {
        (value, false)
    }
}

#[inline]
fn sqrt_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return 0.0;
    }
    let mut guess = if value < 1.0 { 1.0 } else { value };
    let mut iter = 0;
    while iter < 18 {
        let next = 0.5 * (guess + value / guess);
        if abs_f64(next - guess) <= 1.0e-15 * max_f64(1.0, next) {
            return next;
        }
        guess = next;
        iter += 1;
    }
    guess
}

#[inline]
fn floor_f64(value: f64) -> f64 {
    let truncated = value as i64;
    if (truncated as f64) > value {
        (truncated - 1) as f64
    } else {
        truncated as f64
    }
}

#[inline]
fn exp_f64(input: f64) -> f64 {
    if !input.is_finite() {
        return if input.is_sign_negative() {
            0.0
        } else {
            1.0e30
        };
    }
    let x = clamp_f64(input, -80.0, 80.0);
    let k = floor_f64(x / LN2_F64 + 0.5);
    let r = x - k * LN2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 20 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let ki = k as i32;
    let mut scale = 1.0;
    if ki >= 0 {
        let mut i = 0;
        while i < ki {
            scale *= 2.0;
            i += 1;
        }
    } else {
        let mut i = 0;
        while i < -ki {
            scale *= 0.5;
            i += 1;
        }
    }
    sum * scale
}

#[inline]
fn ln_f64(input: f64) -> f64 {
    if input <= 0.0 || !input.is_finite() {
        return -80.0;
    }
    let mut x = input;
    let mut exp2 = 0i32;
    while x >= 2.0 {
        x *= 0.5;
        exp2 += 1;
    }
    while x < 1.0 {
        x *= 2.0;
        exp2 -= 1;
    }
    let y = (x - 1.0) / (x + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = 0.0;
    let mut n = 1;
    while n <= 25 {
        sum += term / (n as f64);
        term *= y2;
        n += 2;
    }
    2.0 * sum + (exp2 as f64) * LN2_F64
}

#[inline]
fn pow10_f64(exponent: f64) -> f64 {
    exp_f64(exponent * LN10_F64)
}

#[inline]
fn db_to_linear_f64(db: f64) -> f64 {
    pow10_f64(db / 20.0)
}

#[inline]
fn reduce_angle_pi(angle: f64) -> f64 {
    let two_pi = 2.0 * PI_F64;
    let k = floor_f64((angle + PI_F64) / two_pi);
    angle - k * two_pi
}

#[inline]
fn sin_f64(angle: f64) -> f64 {
    let mut x = reduce_angle_pi(angle);
    if x > 0.5 * PI_F64 {
        x = PI_F64 - x;
    } else if x < -0.5 * PI_F64 {
        x = -PI_F64 - x;
    }
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1;
    while n <= 10 {
        term *= -x2 / ((2 * n) as f64 * (2 * n + 1) as f64);
        sum += term;
        n += 1;
    }
    sum
}

#[inline]
fn cos_f64(angle: f64) -> f64 {
    sin_f64(angle + 0.5 * PI_F64)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RibbonPolarPattern {
    Figure8,
    Hypercardioid,
    Supercardioid,
    Cardioid,
}

impl RibbonPolarPattern {
    #[inline]
    pub fn dipole_weight(self) -> f64 {
        match self {
            Self::Figure8 => 1.0,
            Self::Hypercardioid => 0.75,
            Self::Supercardioid => 0.63,
            Self::Cardioid => 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProximityFilterMode {
    Compensate,
    Simulate,
    ManualTrim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RumbleSlope {
    Off,
    Slope6dB,
    Slope12dB,
    Slope24dB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RibbonProximityFilterError {
    InvalidSampleRate,
    InvalidDistanceRange,
    InvalidShelfFrequency,
    InvalidShelfSlope,
    InvalidCompensationGain,
    InvalidRumbleCutoff,
    InvalidMix,
    InvalidTrimDb,
    InvalidSmoothingMs,
    InvalidTrackingAmount,
    StereoLengthMismatch,
}

impl RibbonProximityFilterError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须位于 8000 至 384000 赫兹之间",
            Self::InvalidDistanceRange => "话筒拾音距离或参考距离无效，必须位于 0.02 至 4.0 米之间",
            Self::InvalidShelfFrequency => "低频搁架拐点频率无效或超出奈奎斯特安全范围",
            Self::InvalidShelfSlope => "低频搁架斜率无效，必须位于 0.3 至 1.5 之间",
            Self::InvalidCompensationGain => "近讲补偿系数或增益上限无效，超出允许范围",
            Self::InvalidRumbleCutoff => "高通防轰鸣截止频率无效或超出奈奎斯特安全范围",
            Self::InvalidMix => "干湿混合比无效，必须位于 0.0 至 1.0 之间",
            Self::InvalidTrimDb => "输出微调增益无效，必须位于 -18 至 18 分贝之间",
            Self::InvalidSmoothingMs => "平滑或旁通渐变时间无效，必须位于 0.0 至 250.0 毫秒之间",
            Self::InvalidTrackingAmount => "距离拐点追踪系数无效，必须位于 0.0 至 1.0 之间",
            Self::StereoLengthMismatch => "立体声左右声道缓冲区长度不一致",
        }
    }
}

impl core::fmt::Display for RibbonProximityFilterError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for RibbonProximityFilterError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RibbonProximityFilterConfig {
    pub sample_rate_hz: f32,
    pub pattern: RibbonPolarPattern,
    pub mode: ProximityFilterMode,
    pub distance_m: f32,
    pub reference_distance_m: f32,
    pub shelf_base_hz: f32,
    pub shelf_slope: f32,
    pub shelf_freq_tracking: f32,
    pub compensation_strength: f32,
    pub max_compensation_db: f32,
    pub manual_shelf_db: f32,
    pub rumble_slope: RumbleSlope,
    pub rumble_cutoff_hz: f32,
    pub output_trim_db: f32,
    pub mix: f32,
    pub param_smooth_ms: f32,
    pub bypass_ramp_ms: f32,
    pub bypassed: bool,
}

impl RibbonProximityFilterConfig {
    pub fn close_vocal_compensate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            pattern: RibbonPolarPattern::Figure8,
            mode: ProximityFilterMode::Compensate,
            distance_m: 0.10,
            reference_distance_m: 0.65,
            shelf_base_hz: 210.0,
            shelf_slope: 0.72,
            shelf_freq_tracking: 0.35,
            compensation_strength: 0.90,
            max_compensation_db: 12.0,
            manual_shelf_db: 0.0,
            rumble_slope: RumbleSlope::Slope12dB,
            rumble_cutoff_hz: 80.0,
            output_trim_db: 0.0,
            mix: 1.0,
            param_smooth_ms: 10.0,
            bypass_ramp_ms: 15.0,
            bypassed: false,
        }
    }

    pub fn broadcast_warm_simulate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            pattern: RibbonPolarPattern::Figure8,
            mode: ProximityFilterMode::Simulate,
            distance_m: 0.14,
            reference_distance_m: 0.80,
            shelf_base_hz: 240.0,
            shelf_slope: 0.68,
            shelf_freq_tracking: 0.25,
            compensation_strength: 0.80,
            max_compensation_db: 10.0,
            manual_shelf_db: 0.0,
            rumble_slope: RumbleSlope::Slope6dB,
            rumble_cutoff_hz: 45.0,
            output_trim_db: 0.0,
            mix: 1.0,
            param_smooth_ms: 12.0,
            bypass_ramp_ms: 15.0,
            bypassed: false,
        }
    }

    pub fn validate(&self) -> Result<(), RibbonProximityFilterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(RibbonProximityFilterError::InvalidSampleRate);
        }
        if !self.distance_m.is_finite()
            || self.distance_m < MIN_DISTANCE_M
            || self.distance_m > MAX_DISTANCE_M
            || !self.reference_distance_m.is_finite()
            || self.reference_distance_m < MIN_DISTANCE_M
            || self.reference_distance_m > MAX_DISTANCE_M
        {
            return Err(RibbonProximityFilterError::InvalidDistanceRange);
        }
        let nyquist_guard = self.sample_rate_hz * 0.45;
        if !self.shelf_base_hz.is_finite()
            || self.shelf_base_hz < MIN_SHELF_HZ
            || self.shelf_base_hz > MAX_SHELF_HZ
            || self.shelf_base_hz >= nyquist_guard
        {
            return Err(RibbonProximityFilterError::InvalidShelfFrequency);
        }
        if !self.shelf_slope.is_finite()
            || self.shelf_slope < MIN_SHELF_SLOPE
            || self.shelf_slope > MAX_SHELF_SLOPE
        {
            return Err(RibbonProximityFilterError::InvalidShelfSlope);
        }
        if !self.shelf_freq_tracking.is_finite()
            || self.shelf_freq_tracking < 0.0
            || self.shelf_freq_tracking > MAX_TRACKING_AMOUNT
        {
            return Err(RibbonProximityFilterError::InvalidTrackingAmount);
        }
        if !self.compensation_strength.is_finite()
            || self.compensation_strength < 0.0
            || self.compensation_strength > MAX_STRENGTH
            || !self.max_compensation_db.is_finite()
            || self.max_compensation_db < 0.0
            || self.max_compensation_db > MAX_COMPENSATION_DB
            || !self.manual_shelf_db.is_finite()
            || abs_f32(self.manual_shelf_db) > MAX_COMPENSATION_DB
        {
            return Err(RibbonProximityFilterError::InvalidCompensationGain);
        }
        if !self.rumble_cutoff_hz.is_finite()
            || self.rumble_cutoff_hz < MIN_HPF_HZ
            || self.rumble_cutoff_hz > MAX_HPF_HZ
            || self.rumble_cutoff_hz >= nyquist_guard
        {
            return Err(RibbonProximityFilterError::InvalidRumbleCutoff);
        }
        if !self.output_trim_db.is_finite() || abs_f32(self.output_trim_db) > MAX_TRIM_DB {
            return Err(RibbonProximityFilterError::InvalidTrimDb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(RibbonProximityFilterError::InvalidMix);
        }
        if !self.param_smooth_ms.is_finite()
            || self.param_smooth_ms < 0.0
            || self.param_smooth_ms > MAX_RAMP_MS
            || !self.bypass_ramp_ms.is_finite()
            || self.bypass_ramp_ms < 0.0
            || self.bypass_ramp_ms > MAX_RAMP_MS
        {
            return Err(RibbonProximityFilterError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceMappingSnapshot {
    pub normalized_proximity: f32,
    pub raw_boost_db: f32,
    pub applied_shelf_db: f32,
    pub mapped_shelf_hz: f32,
}

pub fn normalized_distance_factor(distance_m: f32, reference_distance_m: f32) -> f32 {
    let d = clamp_f32(distance_m, MIN_DISTANCE_M, MAX_DISTANCE_M);
    let d_ref = clamp_f32(reference_distance_m, MIN_DISTANCE_M, MAX_DISTANCE_M);
    if d >= d_ref {
        return 0.0;
    }
    let ratio = (d_ref - d) / max_f32(d_ref - MIN_DISTANCE_M, 1.0e-4);
    clamp_f32(ratio, 0.0, 1.0)
}

pub fn acoustic_proximity_boost_db(
    distance_m: f32,
    reference_distance_m: f32,
    probe_freq_hz: f32,
    pattern: RibbonPolarPattern,
) -> f32 {
    let d = clamp_f32(distance_m, MIN_DISTANCE_M, MAX_DISTANCE_M) as f64;
    let d_ref = clamp_f32(reference_distance_m, MIN_DISTANCE_M, MAX_DISTANCE_M) as f64;
    let freq = max_f32(probe_freq_hz, 20.0) as f64;
    let k = 2.0 * PI_F64 * freq / SPEED_OF_SOUND_MPS;
    let w = pattern.dipole_weight();
    let mag_sq_d = 1.0 + (w * w) / (k * k * d * d);
    let mag_sq_ref = 1.0 + (w * w) / (k * k * d_ref * d_ref);
    let db = 10.0 * (ln_f64(mag_sq_d / mag_sq_ref) / LN10_F64);
    clamp_f32(db as f32, -MAX_COMPENSATION_DB, MAX_COMPENSATION_DB)
}

pub fn map_distance_parameters(config: &RibbonProximityFilterConfig) -> DistanceMappingSnapshot {
    let proximity = normalized_distance_factor(config.distance_m, config.reference_distance_m);
    let probe_hz = max_f32(config.shelf_base_hz * 0.5, 25.0);
    let raw_boost = acoustic_proximity_boost_db(
        config.distance_m,
        config.reference_distance_m,
        probe_hz,
        config.pattern,
    );
    let limit = clamp_f32(config.max_compensation_db, 0.0, MAX_COMPENSATION_DB);
    let applied_shelf_db = match config.mode {
        ProximityFilterMode::Compensate => {
            clamp_f32(-raw_boost * config.compensation_strength, -limit, limit)
        }
        ProximityFilterMode::Simulate => {
            clamp_f32(raw_boost * config.compensation_strength, -limit, limit)
        }
        ProximityFilterMode::ManualTrim => clamp_f32(config.manual_shelf_db, -limit, limit),
    };
    let tracking_scale = 1.0 + config.shelf_freq_tracking * proximity * 0.45;
    let max_safe_hz = clamp_f32(config.sample_rate_hz * 0.42, MIN_SHELF_HZ, MAX_SHELF_HZ);
    let mapped_shelf_hz = clamp_f32(
        config.shelf_base_hz * tracking_scale,
        MIN_SHELF_HZ,
        max_safe_hz,
    );
    DistanceMappingSnapshot {
        normalized_proximity: proximity,
        raw_boost_db: raw_boost,
        applied_shelf_db,
        mapped_shelf_hz,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RibbonProximityTelemetry {
    pub mapped_shelf_db: f32,
    pub mapped_shelf_hz: f32,
    pub normalized_proximity: f32,
    pub bypass_factor: f32,
    pub peak_input_abs: f32,
    pub peak_output_abs: f32,
    pub processed_frames: u64,
    pub sanitized_non_finite: u64,
    pub flushed_denormals: u64,
    pub bypassed_frames: u64,
}

impl RibbonProximityTelemetry {
    const fn zero() -> Self {
        Self {
            mapped_shelf_db: 0.0,
            mapped_shelf_hz: 0.0,
            normalized_proximity: 0.0,
            bypass_factor: 0.0,
            peak_input_abs: 0.0,
            peak_output_abs: 0.0,
            processed_frames: 0,
            sanitized_non_finite: 0,
            flushed_denormals: 0,
            bypassed_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHighPassCoeffs {
    b0: f64,
    b1: f64,
    a1: f64,
}

impl OnePoleHighPassCoeffs {
    const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            a1: 0.0,
        }
    }

    fn design(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let pole = clamp_f64(
            exp_f64(-2.0 * PI_F64 * cutoff_hz / sample_rate_hz),
            0.0,
            0.9999,
        );
        let gain = (1.0 + pole) * 0.5;
        Self {
            b0: gain,
            b1: -gain,
            a1: -pole,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHighPassState {
    prev_in: f64,
    prev_out: f64,
}

impl OnePoleHighPassState {
    const fn zero() -> Self {
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, c: OnePoleHighPassCoeffs, flushed: &mut u64) -> f64 {
        let raw = c.b0 * input + c.b1 * self.prev_in - c.a1 * self.prev_out;
        let (out, d) = flush_denormal_f64(raw);
        if d {
            *flushed += 1;
        }
        self.prev_in = input;
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn butterworth_highpass(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let w0 = 2.0 * PI_F64 * cutoff_hz / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 / sqrt_f64(2.0);
        let inv_a0 = 1.0 / (1.0 + alpha);
        Self {
            b0: ((1.0 + cos_w0) * 0.5) * inv_a0,
            b1: (-(1.0 + cos_w0)) * inv_a0,
            b2: ((1.0 + cos_w0) * 0.5) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn low_shelf(sample_rate_hz: f64, cutoff_hz: f64, gain_db: f64, slope: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-4 {
            return Self::identity();
        }
        let a = pow10_f64(gain_db / 40.0);
        let w0 = 2.0 * PI_F64 * cutoff_hz / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let term = max_f64((a + 1.0 / a) * (1.0 / slope - 1.0) + 2.0, 1.0e-6);
        let alpha = sin_w0 * 0.5 * sqrt_f64(term);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let inv_a0 = 1.0 / ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        Self {
            b0: (a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha)) * inv_a0,
            b1: (2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0)) * inv_a0,
            b2: (a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha)) * inv_a0,
            a1: (-2.0 * ((a - 1.0) + (a + 1.0) * cos_w0)) * inv_a0,
            a2: ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    const fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, c: BiquadCoeffs, flushed: &mut u64) -> f64 {
        let out = c.b0 * input + self.z1;
        let next_z1 = c.b1 * input - c.a1 * out + self.z2;
        let next_z2 = c.b2 * input - c.a2 * out;
        let (fz1, d1) = flush_denormal_f64(next_z1);
        let (fz2, d2) = flush_denormal_f64(next_z2);
        let (fout, d3) = flush_denormal_f64(out);
        if d1 {
            *flushed += 1;
        }
        if d2 {
            *flushed += 1;
        }
        if d3 {
            *flushed += 1;
        }
        self.z1 = fz1;
        self.z2 = fz2;
        fout
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, sample_rate_hz: f64, ramp_ms: f64) -> Self {
        let coeff = Self::compute_coeff(sample_rate_hz, ramp_ms);
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    fn compute_coeff(sample_rate_hz: f64, ramp_ms: f64) -> f64 {
        if ramp_ms <= 0.0 {
            1.0
        } else {
            clamp_f64(
                1.0 - exp_f64(-1.0 / (sample_rate_hz * ramp_ms * 0.001)),
                1.0e-5,
                1.0,
            )
        }
    }

    fn update_rate(&mut self, sample_rate_hz: f64, ramp_ms: f64) {
        self.coeff = Self::compute_coeff(sample_rate_hz, ramp_ms);
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next_value(&mut self) -> f64 {
        self.current += self.coeff * (self.target - self.current);
        if abs_f64(self.target - self.current) < 1.0e-7 {
            self.current = self.target;
        }
        self.current
    }

    #[inline]
    fn is_settling(&self) -> bool {
        abs_f64(self.target - self.current) > 1.0e-7
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    rumble_1p: OnePoleHighPassState,
    rumble_biquad_a: BiquadState,
    rumble_biquad_b: BiquadState,
    low_shelf: BiquadState,
}

impl ChannelState {
    const fn zero() -> Self {
        Self {
            rumble_1p: OnePoleHighPassState::zero(),
            rumble_biquad_a: BiquadState::zero(),
            rumble_biquad_b: BiquadState::zero(),
            low_shelf: BiquadState::zero(),
        }
    }

    fn reset(&mut self) {
        self.rumble_1p.reset();
        self.rumble_biquad_a.reset();
        self.rumble_biquad_b.reset();
        self.low_shelf.reset();
    }
}

#[derive(Debug, Clone)]
pub struct RibbonProximityFilter {
    config: RibbonProximityFilterConfig,
    rumble_1p_coeffs: OnePoleHighPassCoeffs,
    rumble_biquad_coeffs: BiquadCoeffs,
    low_shelf_coeffs: BiquadCoeffs,
    mix_smoother: OnePoleSmoother,
    trim_smoother: OnePoleSmoother,
    bypass_smoother: OnePoleSmoother,
    left: ChannelState,
    right: ChannelState,
    telemetry: RibbonProximityTelemetry,
}

impl RibbonProximityFilter {
    pub fn new(config: RibbonProximityFilterConfig) -> Result<Self, RibbonProximityFilterError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let sm = config.param_smooth_ms as f64;
        let bypass_ms = config.bypass_ramp_ms as f64;
        let initial_bypass = if config.bypassed { 1.0 } else { 0.0 };
        let mut filter = Self {
            config,
            rumble_1p_coeffs: OnePoleHighPassCoeffs::identity(),
            rumble_biquad_coeffs: BiquadCoeffs::identity(),
            low_shelf_coeffs: BiquadCoeffs::identity(),
            mix_smoother: OnePoleSmoother::new(config.mix as f64, sr, sm),
            trim_smoother: OnePoleSmoother::new(
                db_to_linear_f64(config.output_trim_db as f64),
                sr,
                sm,
            ),
            bypass_smoother: OnePoleSmoother::new(initial_bypass, sr, bypass_ms),
            left: ChannelState::zero(),
            right: ChannelState::zero(),
            telemetry: RibbonProximityTelemetry::zero(),
        };
        filter.recompute_coeffs();
        filter.telemetry.bypass_factor = initial_bypass as f32;
        Ok(filter)
    }

    pub fn config(&self) -> &RibbonProximityFilterConfig {
        &self.config
    }

    pub fn telemetry(&self) -> RibbonProximityTelemetry {
        self.telemetry
    }

    pub fn is_bypass_transitioning(&self) -> bool {
        self.bypass_smoother.is_settling()
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        let initial_bypass = if self.config.bypassed { 1.0 } else { 0.0 };
        self.mix_smoother.snap(self.config.mix as f64);
        self.trim_smoother
            .snap(db_to_linear_f64(self.config.output_trim_db as f64));
        self.bypass_smoother.snap(initial_bypass);
        self.telemetry = RibbonProximityTelemetry::zero();
        self.telemetry.bypass_factor = initial_bypass as f32;
        self.recompute_coeffs();
    }

    pub fn set_config(
        &mut self,
        config: RibbonProximityFilterConfig,
    ) -> Result<(), RibbonProximityFilterError> {
        config.validate()?;
        self.config = config;
        let sr = config.sample_rate_hz as f64;
        self.mix_smoother
            .update_rate(sr, config.param_smooth_ms as f64);
        self.trim_smoother
            .update_rate(sr, config.param_smooth_ms as f64);
        self.bypass_smoother
            .update_rate(sr, config.bypass_ramp_ms as f64);
        self.mix_smoother.set_target(config.mix as f64);
        self.trim_smoother
            .set_target(db_to_linear_f64(config.output_trim_db as f64));
        self.bypass_smoother
            .set_target(if config.bypassed { 1.0 } else { 0.0 });
        self.recompute_coeffs();
        Ok(())
    }

    pub fn set_distance_m(&mut self, distance_m: f32) -> Result<(), RibbonProximityFilterError> {
        if !distance_m.is_finite() || distance_m < MIN_DISTANCE_M || distance_m > MAX_DISTANCE_M {
            return Err(RibbonProximityFilterError::InvalidDistanceRange);
        }
        self.config.distance_m = distance_m;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn set_rumble_cutoff_hz(
        &mut self,
        cutoff_hz: f32,
    ) -> Result<(), RibbonProximityFilterError> {
        let nyquist_guard = self.config.sample_rate_hz * 0.45;
        if !cutoff_hz.is_finite()
            || cutoff_hz < MIN_HPF_HZ
            || cutoff_hz > MAX_HPF_HZ
            || cutoff_hz >= nyquist_guard
        {
            return Err(RibbonProximityFilterError::InvalidRumbleCutoff);
        }
        self.config.rumble_cutoff_hz = cutoff_hz;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
        self.bypass_smoother
            .set_target(if bypassed { 1.0 } else { 0.0 });
    }

    fn recompute_coeffs(&mut self) {
        let sr = self.config.sample_rate_hz as f64;
        let mapping = map_distance_parameters(&self.config);
        match self.config.rumble_slope {
            RumbleSlope::Off => {
                self.rumble_1p_coeffs = OnePoleHighPassCoeffs::identity();
                self.rumble_biquad_coeffs = BiquadCoeffs::identity();
            }
            RumbleSlope::Slope6dB => {
                self.rumble_1p_coeffs =
                    OnePoleHighPassCoeffs::design(sr, self.config.rumble_cutoff_hz as f64);
                self.rumble_biquad_coeffs = BiquadCoeffs::identity();
            }
            RumbleSlope::Slope12dB | RumbleSlope::Slope24dB => {
                self.rumble_1p_coeffs = OnePoleHighPassCoeffs::identity();
                self.rumble_biquad_coeffs =
                    BiquadCoeffs::butterworth_highpass(sr, self.config.rumble_cutoff_hz as f64);
            }
        }
        self.low_shelf_coeffs = BiquadCoeffs::low_shelf(
            sr,
            mapping.mapped_shelf_hz as f64,
            mapping.applied_shelf_db as f64,
            self.config.shelf_slope as f64,
        );
        self.telemetry.mapped_shelf_db = mapping.applied_shelf_db;
        self.telemetry.mapped_shelf_hz = mapping.mapped_shelf_hz;
        self.telemetry.normalized_proximity = mapping.normalized_proximity;
    }

    #[inline]
    fn process_channel_core(
        input: f64,
        state: &mut ChannelState,
        rumble_slope: RumbleSlope,
        rumble_1p: OnePoleHighPassCoeffs,
        rumble_biquad: BiquadCoeffs,
        low_shelf: BiquadCoeffs,
        flushed: &mut u64,
    ) -> f64 {
        let mut x = input;
        match rumble_slope {
            RumbleSlope::Off => {}
            RumbleSlope::Slope6dB => {
                x = state.rumble_1p.process(x, rumble_1p, flushed);
            }
            RumbleSlope::Slope12dB => {
                x = state.rumble_biquad_a.process(x, rumble_biquad, flushed);
            }
            RumbleSlope::Slope24dB => {
                x = state.rumble_biquad_a.process(x, rumble_biquad, flushed);
                x = state.rumble_biquad_b.process(x, rumble_biquad, flushed);
            }
        }
        state.low_shelf.process(x, low_shelf, flushed)
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let (dry, bad_in) = sanitize_f32(input);
        if bad_in {
            self.telemetry.sanitized_non_finite += 1;
        }
        let in_abs = abs_f32(dry);
        if in_abs > self.telemetry.peak_input_abs {
            self.telemetry.peak_input_abs = in_abs;
        }
        self.telemetry.processed_frames += 1;

        let mix = self.mix_smoother.next_value();
        let trim = self.trim_smoother.next_value();
        let bypass = self.bypass_smoother.next_value();
        self.telemetry.bypass_factor = bypass as f32;

        if bypass >= 1.0 - 1.0e-7 && self.config.bypassed {
            self.telemetry.bypassed_frames += 1;
            if in_abs > self.telemetry.peak_output_abs {
                self.telemetry.peak_output_abs = in_abs;
            }
            return dry;
        }

        let wet = Self::process_channel_core(
            dry as f64,
            &mut self.left,
            self.config.rumble_slope,
            self.rumble_1p_coeffs,
            self.rumble_biquad_coeffs,
            self.low_shelf_coeffs,
            &mut self.telemetry.flushed_denormals,
        );
        let active = ((dry as f64) * (1.0 - mix) + wet * mix) * trim;
        let blended = active * (1.0 - bypass) + (dry as f64) * bypass;
        let (out, bad_out) = sanitize_f32(blended as f32);
        if bad_out {
            self.telemetry.sanitized_non_finite += 1;
        }
        let out_abs = abs_f32(out);
        if out_abs > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = out_abs;
        }
        out
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_stereo_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let (dl, bad_l) = sanitize_f32(left_in);
        let (dr, bad_r) = sanitize_f32(right_in);
        if bad_l {
            self.telemetry.sanitized_non_finite += 1;
        }
        if bad_r {
            self.telemetry.sanitized_non_finite += 1;
        }
        let in_abs = max_f32(abs_f32(dl), abs_f32(dr));
        if in_abs > self.telemetry.peak_input_abs {
            self.telemetry.peak_input_abs = in_abs;
        }
        self.telemetry.processed_frames += 1;

        let mix = self.mix_smoother.next_value();
        let trim = self.trim_smoother.next_value();
        let bypass = self.bypass_smoother.next_value();
        self.telemetry.bypass_factor = bypass as f32;

        if bypass >= 1.0 - 1.0e-7 && self.config.bypassed {
            self.telemetry.bypassed_frames += 1;
            if in_abs > self.telemetry.peak_output_abs {
                self.telemetry.peak_output_abs = in_abs;
            }
            return (dl, dr);
        }

        let wl = Self::process_channel_core(
            dl as f64,
            &mut self.left,
            self.config.rumble_slope,
            self.rumble_1p_coeffs,
            self.rumble_biquad_coeffs,
            self.low_shelf_coeffs,
            &mut self.telemetry.flushed_denormals,
        );
        let wr = Self::process_channel_core(
            dr as f64,
            &mut self.right,
            self.config.rumble_slope,
            self.rumble_1p_coeffs,
            self.rumble_biquad_coeffs,
            self.low_shelf_coeffs,
            &mut self.telemetry.flushed_denormals,
        );
        let al = ((dl as f64) * (1.0 - mix) + wl * mix) * trim;
        let ar = ((dr as f64) * (1.0 - mix) + wr * mix) * trim;
        let bl = al * (1.0 - bypass) + (dl as f64) * bypass;
        let br = ar * (1.0 - bypass) + (dr as f64) * bypass;
        let (ol, bad_ol) = sanitize_f32(bl as f32);
        let (or, bad_or) = sanitize_f32(br as f32);
        if bad_ol {
            self.telemetry.sanitized_non_finite += 1;
        }
        if bad_or {
            self.telemetry.sanitized_non_finite += 1;
        }
        let out_abs = max_f32(abs_f32(ol), abs_f32(or));
        if out_abs > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = out_abs;
        }
        (ol, or)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), RibbonProximityFilterError> {
        if left.len() != right.len() {
            return Err(RibbonProximityFilterError::StereoLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_stereo_frame(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }
}
