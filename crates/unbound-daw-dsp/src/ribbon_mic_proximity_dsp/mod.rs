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
const MAX_DISTANCE_M: f32 = 5.0;
const MIN_CUTOFF_HZ: f32 = 20.0;
const MAX_LOW_SHELF_HZ: f32 = 800.0;
const MIN_HIGH_SHELF_HZ: f32 = 1_500.0;
const MAX_HIGH_SHELF_HZ: f32 = 16_000.0;
const MIN_AIR_HZ: f32 = 4_000.0;
const MAX_AIR_HZ: f32 = 18_000.0;
const MAX_ABS_DB: f32 = 18.0;
const MIN_HPF_HZ: f32 = 20.0;
const MAX_HPF_HZ: f32 = 400.0;
const MAX_DRIVE_DB: f32 = 18.0;
const MAX_SMOOTH_MS: f32 = 250.0;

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
    if abs_f64(value) < DENORMAL_FLOOR_F64 && value != 0.0 {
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
    let mut guess = value;
    if guess < 1.0 {
        guess = 1.0;
    }
    let mut i = 0;
    while i < 16 {
        let next = 0.5 * (guess + value / guess);
        if abs_f64(next - guess) <= 1.0e-15 * max_f64(1.0, next) {
            return next;
        }
        guess = next;
        i += 1;
    }
    guess
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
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
    while n <= 18 {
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
    while n <= 23 {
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
    while n <= 9 {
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

#[inline]
fn tanh_f64(input: f64) -> f64 {
    let x = clamp_f64(input, -18.0, 18.0);
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolarPattern {
    Figure8,
    Hypercardioid,
    Supercardioid,
    Cardioid,
}

impl PolarPattern {
    #[inline]
    pub fn gradient_weight(self) -> f64 {
        match self {
            Self::Figure8 => 1.0,
            Self::Hypercardioid => 0.75,
            Self::Supercardioid => 0.63,
            Self::Cardioid => 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProximityMode {
    Simulate,
    Compensate,
    MatchedBlend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RibbonMicError {
    InvalidSampleRate,
    InvalidDistance,
    InvalidFrequencyRange,
    InvalidGainDb,
    InvalidDriveDb,
    InvalidMix,
    InvalidSmoothingMs,
    StereoLengthMismatch,
}

impl RibbonMicError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须位于 8000 至 384000 赫兹之间",
            Self::InvalidDistance => "话筒距离无效，必须位于 0.02 至 5.0 米之间",
            Self::InvalidFrequencyRange => "滤波器频率参数无效或超出奈奎斯特范围",
            Self::InvalidGainDb => "增益参数无效，必须位于 -18 至 18 分贝之间",
            Self::InvalidDriveDb => "变压器激励参数无效，必须位于 0 至 18 分贝之间",
            Self::InvalidMix => "干湿混合比无效，必须位于 0.0 至 1.0 之间",
            Self::InvalidSmoothingMs => "平滑时间无效，必须位于 0.0 至 250.0 毫秒之间",
            Self::StereoLengthMismatch => "立体声左右声道缓冲区长度不一致",
        }
    }
}

impl core::fmt::Display for RibbonMicError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RibbonMicConfig {
    pub sample_rate_hz: f32,
    pub pattern: PolarPattern,
    pub mode: ProximityMode,
    pub distance_m: f32,
    pub reference_distance_m: f32,
    pub low_shelf_hz: f32,
    pub proximity_scale: f32,
    pub high_shelf_hz: f32,
    pub high_tilt_db: f32,
    pub air_hz: f32,
    pub air_boost_db: f32,
    pub hpf_enabled: bool,
    pub hpf_hz: f32,
    pub transformer_enabled: bool,
    pub transformer_drive_db: f32,
    pub output_trim_db: f32,
    pub mix: f32,
    pub smoothing_ms: f32,
    pub bypassed: bool,
}

impl RibbonMicConfig {
    pub fn vocal_close_compensate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            pattern: PolarPattern::Figure8,
            mode: ProximityMode::Compensate,
            distance_m: 0.12,
            reference_distance_m: 0.60,
            low_shelf_hz: 220.0,
            proximity_scale: 0.85,
            high_shelf_hz: 4_800.0,
            high_tilt_db: 4.5,
            air_hz: 11_000.0,
            air_boost_db: 2.5,
            hpf_enabled: true,
            hpf_hz: 85.0,
            transformer_enabled: false,
            transformer_drive_db: 0.0,
            output_trim_db: 0.0,
            mix: 1.0,
            smoothing_ms: 12.0,
            bypassed: false,
        }
    }

    pub fn vintage_ribbon_simulate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            pattern: PolarPattern::Figure8,
            mode: ProximityMode::Simulate,
            distance_m: 0.15,
            reference_distance_m: 0.80,
            low_shelf_hz: 240.0,
            proximity_scale: 0.90,
            high_shelf_hz: 4_200.0,
            high_tilt_db: -4.0,
            air_hz: 10_000.0,
            air_boost_db: -1.5,
            hpf_enabled: false,
            hpf_hz: 40.0,
            transformer_enabled: true,
            transformer_drive_db: 3.5,
            output_trim_db: 0.0,
            mix: 1.0,
            smoothing_ms: 15.0,
            bypassed: false,
        }
    }

    pub fn validate(&self) -> Result<(), RibbonMicError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(RibbonMicError::InvalidSampleRate);
        }
        if !self.distance_m.is_finite()
            || self.distance_m < MIN_DISTANCE_M
            || self.distance_m > MAX_DISTANCE_M
            || !self.reference_distance_m.is_finite()
            || self.reference_distance_m < MIN_DISTANCE_M
            || self.reference_distance_m > MAX_DISTANCE_M
        {
            return Err(RibbonMicError::InvalidDistance);
        }
        let nyquist = self.sample_rate_hz * 0.45;
        if !self.low_shelf_hz.is_finite()
            || self.low_shelf_hz < MIN_CUTOFF_HZ
            || self.low_shelf_hz > MAX_LOW_SHELF_HZ
            || self.low_shelf_hz >= nyquist
            || !self.high_shelf_hz.is_finite()
            || self.high_shelf_hz < MIN_HIGH_SHELF_HZ
            || self.high_shelf_hz > MAX_HIGH_SHELF_HZ
            || self.high_shelf_hz >= nyquist
            || !self.air_hz.is_finite()
            || self.air_hz < MIN_AIR_HZ
            || self.air_hz > MAX_AIR_HZ
            || self.air_hz >= nyquist
            || !self.hpf_hz.is_finite()
            || self.hpf_hz < MIN_HPF_HZ
            || self.hpf_hz > MAX_HPF_HZ
            || self.hpf_hz >= nyquist
        {
            return Err(RibbonMicError::InvalidFrequencyRange);
        }
        if !self.proximity_scale.is_finite()
            || self.proximity_scale < 0.0
            || self.proximity_scale > 2.0
            || !self.high_tilt_db.is_finite()
            || abs_f32(self.high_tilt_db) > MAX_ABS_DB
            || !self.air_boost_db.is_finite()
            || abs_f32(self.air_boost_db) > MAX_ABS_DB
            || !self.output_trim_db.is_finite()
            || abs_f32(self.output_trim_db) > MAX_ABS_DB
        {
            return Err(RibbonMicError::InvalidGainDb);
        }
        if !self.transformer_drive_db.is_finite()
            || self.transformer_drive_db < 0.0
            || self.transformer_drive_db > MAX_DRIVE_DB
        {
            return Err(RibbonMicError::InvalidDriveDb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(RibbonMicError::InvalidMix);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTH_MS
        {
            return Err(RibbonMicError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RibbonTelemetry {
    pub effective_proximity_db: f32,
    pub effective_high_tilt_db: f32,
    pub effective_air_db: f32,
    pub peak_input_abs: f32,
    pub peak_output_abs: f32,
    pub processed_frames: u64,
    pub sanitized_non_finite: u64,
    pub flushed_denormals: u64,
    pub bypass_frames: u64,
}

impl RibbonTelemetry {
    const fn zero() -> Self {
        Self {
            effective_proximity_db: 0.0,
            effective_high_tilt_db: 0.0,
            effective_air_db: 0.0,
            peak_input_abs: 0.0,
            peak_output_abs: 0.0,
            processed_frames: 0,
            sanitized_non_finite: 0,
            flushed_denormals: 0,
            bypass_frames: 0,
        }
    }
}

pub fn theoretical_proximity_boost_db(
    distance_m: f32,
    reference_distance_m: f32,
    freq_hz: f32,
    pattern: PolarPattern,
) -> f32 {
    let d = clamp_f32(distance_m, MIN_DISTANCE_M, MAX_DISTANCE_M) as f64;
    let d_ref = clamp_f32(reference_distance_m, MIN_DISTANCE_M, MAX_DISTANCE_M) as f64;
    let f = max_f32(freq_hz, 20.0) as f64;
    let k = 2.0 * PI_F64 * f / SPEED_OF_SOUND_MPS;
    let w = pattern.gradient_weight();
    let mag_sq_d = 1.0 + (w * w) / (k * k * d * d);
    let mag_sq_ref = 1.0 + (w * w) / (k * k * d_ref * d_ref);
    let db = 10.0 * (ln_f64(mag_sq_d / mag_sq_ref) / LN10_F64);
    clamp_f32(db as f32, -MAX_ABS_DB, MAX_ABS_DB)
}

pub fn compute_effective_proximity_db(config: &RibbonMicConfig) -> f32 {
    let raw = theoretical_proximity_boost_db(
        config.distance_m,
        config.reference_distance_m,
        config.low_shelf_hz * 0.5,
        config.pattern,
    );
    let scaled = clamp_f32(raw * config.proximity_scale, -MAX_ABS_DB, MAX_ABS_DB);
    match config.mode {
        ProximityMode::Simulate => scaled,
        ProximityMode::Compensate => -scaled,
        ProximityMode::MatchedBlend => scaled * 0.35,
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

    fn highpass_butterworth(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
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
        let alpha = sin_w0 * 0.5 * sqrt_f64((a + 1.0 / a) * (1.0 / slope - 1.0) + 2.0);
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

    fn high_shelf(sample_rate_hz: f64, cutoff_hz: f64, gain_db: f64, slope: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-4 {
            return Self::identity();
        }
        let a = pow10_f64(gain_db / 40.0);
        let w0 = 2.0 * PI_F64 * cutoff_hz / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 * 0.5 * sqrt_f64((a + 1.0 / a) * (1.0 / slope - 1.0) + 2.0);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let inv_a0 = 1.0 / ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        Self {
            b0: (a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha)) * inv_a0,
            b1: (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0)) * inv_a0,
            b2: (a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha)) * inv_a0,
            a1: (2.0 * ((a - 1.0) - (a + 1.0) * cos_w0)) * inv_a0,
            a2: ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0,
        }
    }

    fn peaking_eq(sample_rate_hz: f64, center_hz: f64, gain_db: f64, q: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-4 {
            return Self::identity();
        }
        let a = pow10_f64(gain_db / 40.0);
        let w0 = 2.0 * PI_F64 * center_hz / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha / a);
        Self {
            b0: (1.0 + alpha * a) * inv_a0,
            b1: (-2.0 * cos_w0) * inv_a0,
            b2: (1.0 - alpha * a) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha / a) * inv_a0,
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
struct DcBlocker {
    prev_in: f64,
    prev_out: f64,
    pole: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let pole = clamp_f64(exp_f64(-2.0 * PI_F64 * 18.0 / sample_rate_hz), 0.9, 0.9995);
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
            pole,
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, flushed: &mut u64) -> f64 {
        let raw = input - self.prev_in + self.pole * self.prev_out;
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
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, sample_rate_hz: f64, smoothing_ms: f64) -> Self {
        let coeff = if smoothing_ms <= 0.0 {
            1.0
        } else {
            1.0 - exp_f64(-1.0 / (sample_rate_hz * smoothing_ms * 0.001))
        };
        Self {
            current: initial,
            target: initial,
            coeff: clamp_f64(coeff, 1.0e-5, 1.0),
        }
    }

    fn update_rate(&mut self, sample_rate_hz: f64, smoothing_ms: f64) {
        self.coeff = if smoothing_ms <= 0.0 {
            1.0
        } else {
            clamp_f64(
                1.0 - exp_f64(-1.0 / (sample_rate_hz * smoothing_ms * 0.001)),
                1.0e-5,
                1.0,
            )
        };
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    #[inline]
    fn next_value(&mut self) -> f64 {
        self.current += self.coeff * (self.target - self.current);
        if abs_f64(self.target - self.current) < 1.0e-7 {
            self.current = self.target;
        }
        self.current
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    hpf: BiquadState,
    low_shelf: BiquadState,
    high_shelf: BiquadState,
    air_eq: BiquadState,
    dc_blocker: DcBlocker,
}

impl ChannelState {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            hpf: BiquadState::zero(),
            low_shelf: BiquadState::zero(),
            high_shelf: BiquadState::zero(),
            air_eq: BiquadState::zero(),
            dc_blocker: DcBlocker::new(sample_rate_hz),
        }
    }

    fn reset(&mut self) {
        self.hpf.reset();
        self.low_shelf.reset();
        self.high_shelf.reset();
        self.air_eq.reset();
        self.dc_blocker.reset();
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        self.dc_blocker = DcBlocker::new(sample_rate_hz);
    }
}

#[derive(Debug, Clone)]
pub struct RibbonMicProximityProcessor {
    config: RibbonMicConfig,
    hpf_coeffs: BiquadCoeffs,
    low_shelf_coeffs: BiquadCoeffs,
    high_shelf_coeffs: BiquadCoeffs,
    air_coeffs: BiquadCoeffs,
    mix_smoother: OnePoleSmoother,
    trim_smoother: OnePoleSmoother,
    drive_smoother: OnePoleSmoother,
    left: ChannelState,
    right: ChannelState,
    telemetry: RibbonTelemetry,
}

impl RibbonMicProximityProcessor {
    pub fn new(config: RibbonMicConfig) -> Result<Self, RibbonMicError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let sm = config.smoothing_ms as f64;
        let mut processor = Self {
            config,
            hpf_coeffs: BiquadCoeffs::identity(),
            low_shelf_coeffs: BiquadCoeffs::identity(),
            high_shelf_coeffs: BiquadCoeffs::identity(),
            air_coeffs: BiquadCoeffs::identity(),
            mix_smoother: OnePoleSmoother::new(config.mix as f64, sr, sm),
            trim_smoother: OnePoleSmoother::new(
                db_to_linear_f64(config.output_trim_db as f64),
                sr,
                sm,
            ),
            drive_smoother: OnePoleSmoother::new(
                db_to_linear_f64(config.transformer_drive_db as f64),
                sr,
                sm,
            ),
            left: ChannelState::new(sr),
            right: ChannelState::new(sr),
            telemetry: RibbonTelemetry::zero(),
        };
        processor.recompute_coeffs();
        Ok(processor)
    }

    pub fn config(&self) -> &RibbonMicConfig {
        &self.config
    }

    pub fn telemetry(&self) -> RibbonTelemetry {
        self.telemetry
    }

    pub fn reset_state(&mut self) {
        self.left.reset();
        self.right.reset();
        self.telemetry.peak_input_abs = 0.0;
        self.telemetry.peak_output_abs = 0.0;
        self.telemetry.processed_frames = 0;
        self.telemetry.sanitized_non_finite = 0;
        self.telemetry.flushed_denormals = 0;
        self.telemetry.bypass_frames = 0;
        self.mix_smoother.snap(self.config.mix as f64);
        self.trim_smoother
            .snap(db_to_linear_f64(self.config.output_trim_db as f64));
        self.drive_smoother
            .snap(db_to_linear_f64(self.config.transformer_drive_db as f64));
    }

    pub fn set_config(&mut self, config: RibbonMicConfig) -> Result<(), RibbonMicError> {
        config.validate()?;
        let sr_changed = abs_f32(config.sample_rate_hz - self.config.sample_rate_hz) > 0.5;
        self.config = config;
        let sr = config.sample_rate_hz as f64;
        let sm = config.smoothing_ms as f64;
        if sr_changed {
            self.left.set_sample_rate(sr);
            self.right.set_sample_rate(sr);
        }
        self.mix_smoother.update_rate(sr, sm);
        self.trim_smoother.update_rate(sr, sm);
        self.drive_smoother.update_rate(sr, sm);
        self.mix_smoother.set_target(config.mix as f64);
        self.trim_smoother
            .set_target(db_to_linear_f64(config.output_trim_db as f64));
        self.drive_smoother
            .set_target(db_to_linear_f64(config.transformer_drive_db as f64));
        self.recompute_coeffs();
        Ok(())
    }

    pub fn set_distance_m(&mut self, distance_m: f32) -> Result<(), RibbonMicError> {
        if !distance_m.is_finite() || distance_m < MIN_DISTANCE_M || distance_m > MAX_DISTANCE_M {
            return Err(RibbonMicError::InvalidDistance);
        }
        self.config.distance_m = distance_m;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
    }

    fn recompute_coeffs(&mut self) {
        let sr = self.config.sample_rate_hz as f64;
        let prox_db = compute_effective_proximity_db(&self.config);
        let high_tilt_db = clamp_f32(self.config.high_tilt_db, -MAX_ABS_DB, MAX_ABS_DB);
        let air_db = clamp_f32(self.config.air_boost_db, -MAX_ABS_DB, MAX_ABS_DB);

        self.hpf_coeffs = if self.config.hpf_enabled {
            BiquadCoeffs::highpass_butterworth(sr, self.config.hpf_hz as f64)
        } else {
            BiquadCoeffs::identity()
        };
        self.low_shelf_coeffs =
            BiquadCoeffs::low_shelf(sr, self.config.low_shelf_hz as f64, prox_db as f64, 0.72);
        self.high_shelf_coeffs = BiquadCoeffs::high_shelf(
            sr,
            self.config.high_shelf_hz as f64,
            high_tilt_db as f64,
            0.70,
        );
        self.air_coeffs =
            BiquadCoeffs::peaking_eq(sr, self.config.air_hz as f64, air_db as f64, 0.85);

        self.telemetry.effective_proximity_db = prox_db;
        self.telemetry.effective_high_tilt_db = high_tilt_db;
        self.telemetry.effective_air_db = air_db;
    }

    #[inline]
    fn process_channel_core(
        input: f64,
        state: &mut ChannelState,
        hpf: BiquadCoeffs,
        low_shelf: BiquadCoeffs,
        high_shelf: BiquadCoeffs,
        air_eq: BiquadCoeffs,
        hpf_enabled: bool,
        transformer_enabled: bool,
        drive_lin: f64,
        flushed: &mut u64,
    ) -> f64 {
        let mut x = input;
        if hpf_enabled {
            x = state.hpf.process(x, hpf, flushed);
        }
        x = state.low_shelf.process(x, low_shelf, flushed);
        x = state.high_shelf.process(x, high_shelf, flushed);
        x = state.air_eq.process(x, air_eq, flushed);
        if transformer_enabled && drive_lin > 1.0001 {
            let norm = tanh_f64(drive_lin);
            let sat = if norm > 1.0e-6 {
                tanh_f64(x * drive_lin) / norm
            } else {
                x
            };
            x = state.dc_blocker.process(sat, flushed);
        }
        x
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let (dry, was_bad) = sanitize_f32(input);
        if was_bad {
            self.telemetry.sanitized_non_finite += 1;
        }
        let in_abs = abs_f32(dry);
        if in_abs > self.telemetry.peak_input_abs {
            self.telemetry.peak_input_abs = in_abs;
        }
        self.telemetry.processed_frames += 1;
        if self.config.bypassed {
            self.telemetry.bypass_frames += 1;
            if in_abs > self.telemetry.peak_output_abs {
                self.telemetry.peak_output_abs = in_abs;
            }
            return dry;
        }
        let mix = self.mix_smoother.next_value();
        let trim = self.trim_smoother.next_value();
        let drive = self.drive_smoother.next_value();
        let wet = Self::process_channel_core(
            dry as f64,
            &mut self.left,
            self.hpf_coeffs,
            self.low_shelf_coeffs,
            self.high_shelf_coeffs,
            self.air_coeffs,
            self.config.hpf_enabled,
            self.config.transformer_enabled,
            drive,
            &mut self.telemetry.flushed_denormals,
        );
        let blended = (dry as f64) * (1.0 - mix) + wet * mix;
        let (out, bad_out) = sanitize_f32((blended * trim) as f32);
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
        if self.config.bypassed {
            self.telemetry.bypass_frames += 1;
            if in_abs > self.telemetry.peak_output_abs {
                self.telemetry.peak_output_abs = in_abs;
            }
            return (dl, dr);
        }
        let mix = self.mix_smoother.next_value();
        let trim = self.trim_smoother.next_value();
        let drive = self.drive_smoother.next_value();
        let wl = Self::process_channel_core(
            dl as f64,
            &mut self.left,
            self.hpf_coeffs,
            self.low_shelf_coeffs,
            self.high_shelf_coeffs,
            self.air_coeffs,
            self.config.hpf_enabled,
            self.config.transformer_enabled,
            drive,
            &mut self.telemetry.flushed_denormals,
        );
        let wr = Self::process_channel_core(
            dr as f64,
            &mut self.right,
            self.hpf_coeffs,
            self.low_shelf_coeffs,
            self.high_shelf_coeffs,
            self.air_coeffs,
            self.config.hpf_enabled,
            self.config.transformer_enabled,
            drive,
            &mut self.telemetry.flushed_denormals,
        );
        let (ol, bad_ol) = sanitize_f32((((dl as f64) * (1.0 - mix) + wl * mix) * trim) as f32);
        let (or, bad_or) = sanitize_f32((((dr as f64) * (1.0 - mix) + wr * mix) * trim) as f32);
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
    ) -> Result<(), RibbonMicError> {
        if left.len() != right.len() {
            return Err(RibbonMicError::StereoLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_stereo_frame(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }
}
