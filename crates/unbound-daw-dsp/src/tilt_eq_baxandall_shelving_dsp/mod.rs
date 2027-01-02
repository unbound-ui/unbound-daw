#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = 3.14159265358979323846264338327950288;
const TAU: f64 = 6.28318530717958647692528676655900577;
const HALF_PI: f64 = 1.57079632679489661923132169163975144;
const QUARTER_PI: f64 = 0.78539816339744830961566084581987572;
const LN_2: f64 = 0.69314718055994530941723212145817657;
const LN_10: f64 = 2.30258509299404568401799145468436421;
const INV_LN_2: f64 = 1.44269504088896340735992468100189214;
const SQRT_2: f64 = 1.41421356237309504880168872420969808;
const FRAC_1_SQRT_2: f64 = 0.70710678118654752440084436210484904;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const NYQUIST_SAFETY_RATIO: f64 = 0.46;
const DC_BLOCK_CUTOFF_HZ: f64 = 5.0;
const SETTLE_EPSILON: f64 = 1.0e-7;

#[inline]
pub fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

#[inline]
pub fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

#[inline]
pub fn flush_denormal_f64(value: f64) -> f64 {
    if !value.is_finite() || abs_f64(value) < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn floor_f64(value: f64) -> f64 {
    if !value.is_finite() || abs_f64(value) >= 4_503_599_627_370_496.0 {
        return value;
    }
    let truncated = value as i64 as f64;
    if value < truncated {
        truncated - 1.0
    } else {
        truncated
    }
}

#[inline]
pub fn round_i64(value: f64) -> i64 {
    if value >= 0.0 {
        (value + 0.5) as i64
    } else {
        (value - 0.5) as i64
    }
}

pub fn sqrt_f64(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    let mut guess = f64::from_bits((value.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    for _ in 0..6 {
        guess = 0.5 * (guess + value / guess);
    }
    guess
}

pub fn sin_cos_f64(radians: f64) -> (f64, f64) {
    if !radians.is_finite() {
        return (0.0, 1.0);
    }
    let mut x = radians - floor_f64((radians + PI) / TAU) * TAU;
    let mut cos_sign = 1.0;
    if x > HALF_PI {
        x = PI - x;
        cos_sign = -1.0;
    } else if x < -HALF_PI {
        x = -PI - x;
        cos_sign = -1.0;
    }
    let x2 = x * x;
    let (mut s, mut c, mut st, mut ct) = (x, 1.0, x, 1.0);
    for k in 1..=8 {
        let f = (2 * k) as f64;
        ct *= -x2 / ((f - 1.0) * f);
        c += ct;
        st *= -x2 / (f * (f + 1.0));
        s += st;
    }
    (s, cos_sign * c)
}

#[inline]
pub fn sin_f64(radians: f64) -> f64 {
    sin_cos_f64(radians).0
}

#[inline]
pub fn cos_f64(radians: f64) -> f64 {
    sin_cos_f64(radians).1
}

#[inline]
pub fn tan_f64(radians: f64) -> f64 {
    let (s, c) = sin_cos_f64(radians);
    if abs_f64(c) < 1.0e-15 {
        if s >= 0.0 { 1.0e15 } else { -1.0e15 }
    } else {
        s / c
    }
}

pub fn exp_f64(value: f64) -> f64 {
    if !value.is_finite() || value > 700.0 {
        return if value.is_sign_positive() {
            1.0e300
        } else {
            0.0
        };
    }
    if value < -700.0 {
        return 0.0;
    }
    let k = round_i64(value * INV_LN_2);
    let r = value - (k as f64) * LN_2;
    let (mut term, mut sum) = (1.0, 1.0);
    for n in 1..=14 {
        term *= r / (n as f64);
        sum += term;
    }
    sum * f64::from_bits(((k + 1023) as u64) << 52)
}

pub fn ln_f64(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return -700.0;
    }
    let bits = value.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut power = u;
    let mut series = 0.0;
    for idx in 0..9 {
        series += power / ((2 * idx + 1) as f64);
        power *= u2;
    }
    2.0 * series + (exp as f64) * LN_2
}

#[inline]
pub fn log10_f64(value: f64) -> f64 {
    ln_f64(value) / LN_10
}

#[inline]
pub fn pow_f64(base: f64, exponent: f64) -> f64 {
    if !base.is_finite() || !exponent.is_finite() {
        return 0.0;
    }
    if base <= 0.0 {
        return if abs_f64(exponent) < 1.0e-15 {
            1.0
        } else {
            0.0
        };
    }
    exp_f64(exponent * ln_f64(base))
}

pub fn atan_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return if value.is_sign_positive() {
            HALF_PI
        } else {
            -HALF_PI
        };
    }
    let sign = if value < 0.0 { -1.0 } else { 1.0 };
    let a = abs_f64(value);
    let (x, invert) = if a > 1.0 { (1.0 / a, true) } else { (a, false) };
    let (base, offset) = if x > 0.41421356237309505 {
        ((x - 1.0) / (x + 1.0), QUARTER_PI)
    } else {
        (x, 0.0)
    };
    let x2 = base * base;
    let (mut term, mut sum) = (base, 0.0);
    for idx in 0..11 {
        let d = (2 * idx + 1) as f64;
        sum += if idx % 2 == 0 { term / d } else { -term / d };
        term *= x2;
    }
    let reduced = if invert {
        HALF_PI - (offset + sum)
    } else {
        offset + sum
    };
    sign * reduced
}

pub fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 {
        atan_f64(y / x) + if y >= 0.0 { PI } else { -PI }
    } else if y > 0.0 {
        HALF_PI
    } else if y < 0.0 {
        -HALF_PI
    } else {
        0.0
    }
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    pow_f64(10.0, db * 0.05)
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    20.0 * log10_f64(if linear < 1.0e-12 { 1.0e-12 } else { linear })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoRoutingMode {
    StereoLinked,
    DualMono,
    MidSide,
}

impl StereoRoutingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StereoLinked => "立体声联动",
            Self::DualMono => "双单声道独立",
            Self::MidSide => "中侧独立",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltTopology {
    ComplementaryDualShelf,
    SymmetricBilinearPivot,
    MasteringGentleTilt,
}

impl TiltTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ComplementaryDualShelf => "互补双搁架倾斜",
            Self::SymmetricBilinearPivot => "一阶对称支点倾斜",
            Self::MasteringGentleTilt => "母带宽缓倾斜",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaxandallCurveProfile {
    ClassicGentle,
    MasteringBroad,
    TightPrecision,
}

impl BaxandallCurveProfile {
    pub fn q_scale(self) -> f64 {
        match self {
            Self::ClassicGentle => 0.90,
            Self::MasteringBroad => 0.78,
            Self::TightPrecision => 1.05,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClassicGentle => "经典平缓曲线",
            Self::MasteringBroad => "母带宽广过渡曲线",
            Self::TightPrecision => "紧凑精准曲线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TiltBaxandallError {
    ParameterOutOfRange {
        field_name: &'static str,
        value: f64,
        min: f64,
        max: f64,
        unit: &'static str,
    },
    NonFiniteParameter {
        field_name: &'static str,
    },
    BufferLengthMismatch {
        left_len: usize,
        right_len: usize,
    },
    OddInterleavedBufferLength {
        len: usize,
    },
    InvalidChannelIndex {
        index: usize,
    },
}

impl fmt::Display for TiltBaxandallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ParameterOutOfRange {
                field_name,
                value,
                min,
                max,
                unit,
            } => write!(
                f,
                "{}超出有效范围：{:.2}{}，允许范围为 {:.2}{} 至 {:.2}{}",
                field_name, value, unit, min, unit, max, unit
            ),
            Self::NonFiniteParameter { field_name } => {
                write!(f, "参数{}必须为有限数值，禁止非数或无穷大", field_name)
            }
            Self::BufferLengthMismatch {
                left_len,
                right_len,
            } => write!(
                f,
                "左右声道缓冲区长度不一致：左声道 {} 采样，右声道 {} 采样",
                left_len, right_len
            ),
            Self::OddInterleavedBufferLength { len } => {
                write!(f, "交错立体声缓冲区长度必须为偶数，当前长度为 {}", len)
            }
            Self::InvalidChannelIndex { index } => {
                write!(f, "通道索引越界：{}，有效索引为 0 或 1", index)
            }
        }
    }
}

impl core::error::Error for TiltBaxandallError {}

#[inline]
fn ms_transform(a: f64, b: f64) -> (f64, f64) {
    ((a + b) * FRAC_1_SQRT_2, (a - b) * FRAC_1_SQRT_2)
}

#[inline]
fn check_channel(index: usize) -> Result<usize, TiltBaxandallError> {
    if index <= 1 {
        Ok(index)
    } else {
        Err(TiltBaxandallError::InvalidChannelIndex { index })
    }
}

#[inline]
fn check_block_len(left_len: usize, right_len: usize) -> Result<(), TiltBaxandallError> {
    if left_len == right_len {
        Ok(())
    } else {
        Err(TiltBaxandallError::BufferLengthMismatch {
            left_len,
            right_len,
        })
    }
}

#[inline]
fn validate_range(
    value: f64,
    min: f64,
    max: f64,
    field_name: &'static str,
    unit: &'static str,
) -> Result<(), TiltBaxandallError> {
    if !value.is_finite() {
        return Err(TiltBaxandallError::NonFiniteParameter { field_name });
    }
    if value < min || value > max {
        return Err(TiltBaxandallError::ParameterOutOfRange {
            field_name,
            value,
            min,
            max,
            unit,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltBandParams {
    pub enabled: bool,
    pub pivot_hz: f64,
    pub tilt_db: f64,
    pub slope_q: f64,
    pub topology: TiltTopology,
}

impl Default for TiltBandParams {
    fn default() -> Self {
        Self {
            enabled: true,
            pivot_hz: 1_000.0,
            tilt_db: 0.0,
            slope_q: 0.55,
            topology: TiltTopology::ComplementaryDualShelf,
        }
    }
}

impl TiltBandParams {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), TiltBaxandallError> {
        let max_pivot = (sample_rate_hz * NYQUIST_SAFETY_RATIO).min(12_000.0);
        validate_range(self.pivot_hz, 80.0, max_pivot, "倾斜支点频率", " Hz")?;
        validate_range(self.tilt_db, -12.0, 12.0, "倾斜增益", " dB")?;
        validate_range(self.slope_q, 0.30, 1.25, "倾斜斜率 Q 值", "")
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BaxandallShelfParams {
    pub low_enabled: bool,
    pub low_freq_hz: f64,
    pub low_gain_db: f64,
    pub low_q: f64,
    pub high_enabled: bool,
    pub high_freq_hz: f64,
    pub high_gain_db: f64,
    pub high_q: f64,
    pub curve_profile: BaxandallCurveProfile,
}

impl Default for BaxandallShelfParams {
    fn default() -> Self {
        Self {
            low_enabled: true,
            low_freq_hz: 120.0,
            low_gain_db: 0.0,
            low_q: 0.55,
            high_enabled: true,
            high_freq_hz: 6_500.0,
            high_gain_db: 0.0,
            high_q: 0.55,
            curve_profile: BaxandallCurveProfile::ClassicGentle,
        }
    }
}

impl BaxandallShelfParams {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), TiltBaxandallError> {
        let max_nyq = sample_rate_hz * NYQUIST_SAFETY_RATIO;
        validate_range(
            self.low_freq_hz,
            20.0,
            max_nyq.min(1_500.0),
            "低频搁架截止频率",
            " Hz",
        )?;
        validate_range(self.low_gain_db, -12.0, 12.0, "低频搁架增益", " dB")?;
        validate_range(self.low_q, 0.30, 1.20, "低频搁架 Q 值", "")?;
        validate_range(
            self.high_freq_hz,
            1_200.0,
            max_nyq.min(20_000.0),
            "高频搁架截止频率",
            " Hz",
        )?;
        validate_range(self.high_gain_db, -12.0, 12.0, "高频搁架增益", " dB")?;
        validate_range(self.high_q, 0.30, 1.20, "高频搁架 Q 值", "")
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelEqConfig {
    pub tilt: TiltBandParams,
    pub baxandall: BaxandallShelfParams,
    pub output_trim_db: f64,
    pub bypass: bool,
}

impl Default for ChannelEqConfig {
    fn default() -> Self {
        Self {
            tilt: TiltBandParams::default(),
            baxandall: BaxandallShelfParams::default(),
            output_trim_db: 0.0,
            bypass: false,
        }
    }
}

impl ChannelEqConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), TiltBaxandallError> {
        self.tilt.validate(sample_rate_hz)?;
        self.baxandall.validate(sample_rate_hz)?;
        validate_range(self.output_trim_db, -24.0, 24.0, "输出微调增益", " dB")
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltBaxandallConfig {
    pub sample_rate_hz: f64,
    pub routing_mode: StereoRoutingMode,
    pub primary_channel: ChannelEqConfig,
    pub secondary_channel: ChannelEqConfig,
    pub smoothing_time_ms: f64,
    pub wet_dry_mix: f64,
    pub dc_block_enabled: bool,
    pub auto_gain_compensation: bool,
}

impl TiltBaxandallConfig {
    pub fn default_mastering(sample_rate_hz: f64) -> Self {
        let ch = ChannelEqConfig::default();
        Self {
            sample_rate_hz,
            routing_mode: StereoRoutingMode::StereoLinked,
            primary_channel: ch,
            secondary_channel: ch,
            smoothing_time_ms: 15.0,
            wet_dry_mix: 1.0,
            dc_block_enabled: false,
            auto_gain_compensation: false,
        }
    }

    pub fn mid_side_air_widener(sample_rate_hz: f64) -> Self {
        let mut cfg = Self::default_mastering(sample_rate_hz);
        cfg.routing_mode = StereoRoutingMode::MidSide;
        cfg.primary_channel.tilt.pivot_hz = 900.0;
        cfg.primary_channel.tilt.tilt_db = -1.5;
        cfg.primary_channel.baxandall.low_freq_hz = 90.0;
        cfg.primary_channel.baxandall.low_gain_db = 1.5;
        cfg.secondary_channel.tilt.pivot_hz = 1_200.0;
        cfg.secondary_channel.tilt.tilt_db = 3.0;
        cfg.secondary_channel.baxandall.low_freq_hz = 150.0;
        cfg.secondary_channel.baxandall.low_gain_db = -2.0;
        cfg.secondary_channel.baxandall.high_freq_hz = 7_500.0;
        cfg.secondary_channel.baxandall.high_gain_db = 2.0;
        cfg
    }

    pub fn validate(&self) -> Result<(), TiltBaxandallError> {
        validate_range(self.sample_rate_hz, 8_000.0, 384_000.0, "采样率", " Hz")?;
        validate_range(self.smoothing_time_ms, 0.0, 500.0, "参数平滑时间", " ms")?;
        validate_range(self.wet_dry_mix, 0.0, 1.0, "干湿混合比例", "")?;
        self.primary_channel.validate(self.sample_rate_hz)?;
        self.secondary_channel.validate(self.sample_rate_hz)
    }

    pub fn effective_channel_config(
        &self,
        channel: usize,
    ) -> Result<ChannelEqConfig, TiltBaxandallError> {
        match (check_channel(channel)?, self.routing_mode) {
            (0, _) | (1, StereoRoutingMode::StereoLinked) => Ok(self.primary_channel),
            _ => Ok(self.secondary_channel),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComplexResponse {
    pub real: f64,
    pub imag: f64,
    pub magnitude: f64,
    pub magnitude_db: f64,
    pub phase_rad: f64,
}

impl ComplexResponse {
    pub fn unity() -> Self {
        Self {
            real: 1.0,
            imag: 0.0,
            magnitude: 1.0,
            magnitude_db: 0.0,
            phase_rad: 0.0,
        }
    }

    pub fn from_cartesian(real: f64, imag: f64) -> Self {
        let magnitude = sqrt_f64(real * real + imag * imag);
        Self {
            real,
            imag,
            magnitude,
            magnitude_db: linear_to_db(magnitude),
            phase_rad: atan2_f64(imag, real),
        }
    }

    pub fn cascade(self, other: Self) -> Self {
        Self::from_cartesian(
            self.real * other.real - self.imag * other.imag,
            self.real * other.imag + self.imag * other.real,
        )
    }

    pub fn scale(self, gain: f64) -> Self {
        Self::from_cartesian(self.real * gain, self.imag * gain)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn unity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn is_stable(&self) -> bool {
        [self.b0, self.b1, self.b2, self.a1, self.a2]
            .iter()
            .all(|v| v.is_finite())
            && abs_f64(self.a2) < 1.0
            && (1.0 + self.a1 + self.a2) > 0.0
            && (1.0 - self.a1 + self.a2) > 0.0
    }

    pub fn max_abs_diff(&self, other: &Self) -> f64 {
        [
            abs_f64(self.b0 - other.b0),
            abs_f64(self.b1 - other.b1),
            abs_f64(self.b2 - other.b2),
            abs_f64(self.a1 - other.a1),
            abs_f64(self.a2 - other.a2),
        ]
        .into_iter()
        .fold(0.0, f64::max)
    }

    pub fn lerp(&self, target: &Self, alpha: f64) -> Self {
        let t = clamp_f64(alpha, 0.0, 1.0);
        Self {
            b0: self.b0 + (target.b0 - self.b0) * t,
            b1: self.b1 + (target.b1 - self.b1) * t,
            b2: self.b2 + (target.b2 - self.b2) * t,
            a1: self.a1 + (target.a1 - self.a1) * t,
            a2: self.a2 + (target.a2 - self.a2) * t,
        }
    }

    fn shelf_rbj(sample_rate_hz: f64, freq_hz: f64, gain_db: f64, q: f64, high: bool) -> Self {
        if abs_f64(gain_db) < 1.0e-9 {
            return Self::unity();
        }
        let a = pow_f64(10.0, gain_db * 0.025);
        let (sin_w0, cos_w0) = sin_cos_f64(TAU * freq_hz / sample_rate_hz);
        let beta = sqrt_f64(a) * sin_w0 / clamp_f64(q, 0.20, 2.0);
        let (ap1, am1) = (a + 1.0, a - 1.0);
        let s = if high { -1.0 } else { 1.0 };
        let inv_a0 = 1.0 / (ap1 + s * am1 * cos_w0 + beta);
        Self {
            b0: a * (ap1 - s * am1 * cos_w0 + beta) * inv_a0,
            b1: 2.0 * s * a * (am1 - s * ap1 * cos_w0) * inv_a0,
            b2: a * (ap1 - s * am1 * cos_w0 - beta) * inv_a0,
            a1: -2.0 * s * (am1 + s * ap1 * cos_w0) * inv_a0,
            a2: (ap1 + s * am1 * cos_w0 - beta) * inv_a0,
        }
    }

    pub fn low_shelf_rbj(sample_rate_hz: f64, freq_hz: f64, gain_db: f64, q: f64) -> Self {
        Self::shelf_rbj(sample_rate_hz, freq_hz, gain_db, q, false)
    }

    pub fn high_shelf_rbj(sample_rate_hz: f64, freq_hz: f64, gain_db: f64, q: f64) -> Self {
        Self::shelf_rbj(sample_rate_hz, freq_hz, gain_db, q, true)
    }

    pub fn symmetric_bilinear_tilt(sample_rate_hz: f64, pivot_hz: f64, tilt_db: f64) -> Self {
        if abs_f64(tilt_db) < 1.0e-9 {
            return Self::unity();
        }
        let g = pow_f64(10.0, tilt_db * 0.025);
        let k = tan_f64(PI * pivot_hz / sample_rate_hz);
        let inv_a0 = 1.0 / (1.0 + k * g);
        Self {
            b0: (g + k) * inv_a0,
            b1: (k - g) * inv_a0,
            b2: 0.0,
            a1: (k * g - 1.0) * inv_a0,
            a2: 0.0,
        }
    }

    pub fn baxandall_low_shelf(sr: f64, f: f64, g: f64, q: f64, p: BaxandallCurveProfile) -> Self {
        Self::shelf_rbj(sr, f, g, clamp_f64(q * p.q_scale(), 0.28, 1.15), false)
    }

    pub fn baxandall_high_shelf(sr: f64, f: f64, g: f64, q: f64, p: BaxandallCurveProfile) -> Self {
        Self::shelf_rbj(sr, f, g, clamp_f64(q * p.q_scale(), 0.28, 1.15), true)
    }

    pub fn eval_frequency_response(&self, sample_rate_hz: f64, freq_hz: f64) -> ComplexResponse {
        let w = TAU * freq_hz / sample_rate_hz;
        let (sin1, cos1) = sin_cos_f64(w);
        let (sin2, cos2) = sin_cos_f64(2.0 * w);
        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq < 1.0e-30 {
            return ComplexResponse::unity();
        }
        let inv = 1.0 / den_sq;
        ComplexResponse::from_cartesian(
            (num_re * den_re + num_im * den_im) * inv,
            (num_im * den_re - num_re * den_im) * inv,
        )
    }
}

pub fn design_tilt_stages(sr: f64, params: &TiltBandParams) -> (BiquadCoeffs, BiquadCoeffs) {
    if !params.enabled || abs_f64(params.tilt_db) < 1.0e-9 {
        return (BiquadCoeffs::unity(), BiquadCoeffs::unity());
    }
    match params.topology {
        TiltTopology::SymmetricBilinearPivot => (
            BiquadCoeffs::symmetric_bilinear_tilt(sr, params.pivot_hz, params.tilt_db),
            BiquadCoeffs::unity(),
        ),
        TiltTopology::ComplementaryDualShelf | TiltTopology::MasteringGentleTilt => {
            let half = params.tilt_db * 0.5;
            let q = if params.topology == TiltTopology::MasteringGentleTilt {
                clamp_f64(params.slope_q * FRAC_1_SQRT_2, 0.28, 0.90)
            } else {
                params.slope_q
            };
            (
                BiquadCoeffs::low_shelf_rbj(sr, params.pivot_hz, -half, q),
                BiquadCoeffs::high_shelf_rbj(sr, params.pivot_hz, half, q),
            )
        }
    }
}

pub fn design_baxandall_stages(sr: f64, p: &BaxandallShelfParams) -> (BiquadCoeffs, BiquadCoeffs) {
    let mk = |en: bool, f: f64, g: f64, q: f64, hi: bool| {
        if en && abs_f64(g) >= 1.0e-9 {
            BiquadCoeffs::shelf_rbj(
                sr,
                f,
                g,
                clamp_f64(q * p.curve_profile.q_scale(), 0.28, 1.15),
                hi,
            )
        } else {
            BiquadCoeffs::unity()
        }
    };
    (
        mk(p.low_enabled, p.low_freq_hz, p.low_gain_db, p.low_q, false),
        mk(
            p.high_enabled,
            p.high_freq_hz,
            p.high_gain_db,
            p.high_q,
            true,
        ),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BiquadTdf2State {
    z1: f64,
    z2: f64,
}

impl BiquadTdf2State {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64, coeffs: &BiquadCoeffs) -> f64 {
        let safe_in = flush_denormal_f64(input);
        let out = coeffs.b0 * safe_in + self.z1;
        self.z1 = flush_denormal_f64(coeffs.b1 * safe_in - coeffs.a1 * out + self.z2);
        self.z2 = flush_denormal_f64(coeffs.b2 * safe_in - coeffs.a2 * out);
        flush_denormal_f64(out)
    }
}

#[inline]
fn smoothing_alpha(sample_rate_hz: f64, time_ms: f64) -> f64 {
    if time_ms <= 0.0 {
        return 1.0;
    }
    let tau = (time_ms * 0.001) * sample_rate_hz;
    if tau <= 1.0 {
        1.0
    } else {
        clamp_f64(1.0 - exp_f64(-1.0 / tau), 1.0e-6, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SmoothedScalar {
    current: f64,
    target: f64,
    alpha: f64,
}

impl SmoothedScalar {
    fn new(initial: f64, alpha: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            alpha,
        }
    }

    fn update(&mut self, target: f64, alpha: f64) {
        self.target = target;
        self.alpha = alpha;
    }

    fn snap(&mut self) {
        self.current = self.target;
    }

    fn is_settling(&self) -> bool {
        abs_f64(self.current - self.target) > SETTLE_EPSILON
    }

    #[inline]
    fn next_value(&mut self) -> f64 {
        let diff = self.target - self.current;
        if abs_f64(diff) <= SETTLE_EPSILON || self.alpha >= 1.0 {
            self.current = self.target;
        } else {
            self.current += diff * self.alpha;
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothedBiquadSection {
    current: BiquadCoeffs,
    target: BiquadCoeffs,
    state: BiquadTdf2State,
    alpha: f64,
}

impl SmoothedBiquadSection {
    pub fn new(initial: BiquadCoeffs, alpha: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            state: BiquadTdf2State::new(),
            alpha,
        }
    }

    pub fn update(&mut self, target: BiquadCoeffs, alpha: f64) {
        self.target = target;
        self.alpha = alpha;
    }

    pub fn snap(&mut self) {
        self.current = self.target;
    }

    pub fn reset(&mut self) {
        self.state.reset();
        self.current = self.target;
    }

    pub fn target_coeffs(&self) -> BiquadCoeffs {
        self.target
    }

    pub fn is_settling(&self) -> bool {
        self.current.max_abs_diff(&self.target) > SETTLE_EPSILON
    }

    pub fn is_stable(&self) -> bool {
        self.current.is_stable() && self.target.is_stable()
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        if self.alpha >= 1.0 || self.current.max_abs_diff(&self.target) <= SETTLE_EPSILON {
            self.current = self.target;
        } else {
            self.current = self.current.lerp(&self.target, self.alpha);
        }
        self.state.process_sample(input, &self.current)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct DcBlockerState {
    prev_x: f64,
    prev_y: f64,
    pole: f64,
}

impl DcBlockerState {
    fn pole_for(sample_rate_hz: f64) -> f64 {
        clamp_f64(
            exp_f64(-TAU * DC_BLOCK_CUTOFF_HZ / sample_rate_hz),
            0.90,
            0.99995,
        )
    }

    fn new(sample_rate_hz: f64) -> Self {
        Self {
            prev_x: 0.0,
            prev_y: 0.0,
            pole: Self::pole_for(sample_rate_hz),
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        self.pole = Self::pole_for(sample_rate_hz);
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }

    #[inline]
    fn process_sample(&mut self, input: f64) -> f64 {
        let y = input - self.prev_x + self.pole * self.prev_y;
        self.prev_x = flush_denormal_f64(input);
        self.prev_y = flush_denormal_f64(y);
        self.prev_y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ChannelMasteringChain {
    stages: [SmoothedBiquadSection; 4],
    dc_blocker: DcBlockerState,
    trim_gain: SmoothedScalar,
    active_blend: SmoothedScalar,
}

impl ChannelMasteringChain {
    fn design_stages(sr: f64, config: &ChannelEqConfig) -> [BiquadCoeffs; 4] {
        let (tl, th) = design_tilt_stages(sr, &config.tilt);
        let (bl, bh) = design_baxandall_stages(sr, &config.baxandall);
        [tl, th, bl, bh]
    }

    fn new(sr: f64, config: &ChannelEqConfig, alpha: f64, auto_gain: bool) -> Self {
        let trim = db_to_linear(compute_effective_trim_db(config, auto_gain));
        Self {
            stages: Self::design_stages(sr, config).map(|c| SmoothedBiquadSection::new(c, alpha)),
            dc_blocker: DcBlockerState::new(sr),
            trim_gain: SmoothedScalar::new(trim, alpha),
            active_blend: SmoothedScalar::new(if config.bypass { 0.0 } else { 1.0 }, alpha),
        }
    }

    fn update_targets(&mut self, sr: f64, config: &ChannelEqConfig, alpha: f64, auto_gain: bool) {
        let c = Self::design_stages(sr, config);
        for (stage, coeffs) in self.stages.iter_mut().zip(c) {
            stage.update(coeffs, alpha);
        }
        self.dc_blocker.set_sample_rate(sr);
        let trim = db_to_linear(compute_effective_trim_db(config, auto_gain));
        self.trim_gain.update(trim, alpha);
        self.active_blend
            .update(if config.bypass { 0.0 } else { 1.0 }, alpha);
    }

    fn snap_all(&mut self) {
        for stage in &mut self.stages {
            stage.snap();
        }
        self.trim_gain.snap();
        self.active_blend.snap();
    }

    fn reset_state(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
        self.dc_blocker.reset();
        self.trim_gain.snap();
        self.active_blend.snap();
    }

    fn is_settling(&self) -> bool {
        self.stages.iter().any(SmoothedBiquadSection::is_settling)
            || self.trim_gain.is_settling()
            || self.active_blend.is_settling()
    }

    fn is_stable(&self) -> bool {
        self.stages.iter().all(SmoothedBiquadSection::is_stable)
    }

    #[inline]
    fn process_sample(&mut self, input: f64, dc_block_enabled: bool) -> f64 {
        let dry = flush_denormal_f64(input);
        let mut y = dry;
        for stage in &mut self.stages {
            y = stage.process_sample(y);
        }
        if dc_block_enabled {
            y = self.dc_blocker.process_sample(y);
        }
        let wet = y * self.trim_gain.next_value();
        let active = self.active_blend.next_value();
        flush_denormal_f64(dry + (wet - dry) * active)
    }

    fn eval_target_response(&self, sr: f64, freq_hz: f64) -> ComplexResponse {
        if self.active_blend.target <= 1.0e-9 {
            return ComplexResponse::unity();
        }
        let mut resp = ComplexResponse::unity();
        for stage in &self.stages {
            resp = resp.cascade(stage.target_coeffs().eval_frequency_response(sr, freq_hz));
        }
        resp.scale(self.trim_gain.target)
    }
}

fn compute_effective_trim_db(config: &ChannelEqConfig, auto_gain: bool) -> f64 {
    if !auto_gain {
        return config.output_trim_db;
    }
    let b = &config.baxandall;
    let low_c = if b.low_enabled {
        -0.25 * b.low_gain_db
    } else {
        0.0
    };
    let high_c = if b.high_enabled {
        -0.20 * b.high_gain_db
    } else {
        0.0
    };
    clamp_f64(config.output_trim_db + low_c + high_c, -24.0, 24.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MasteringMeterSnapshot {
    pub left_peak_linear: f64,
    pub right_peak_linear: f64,
    pub mid_rms_linear: f64,
    pub side_rms_linear: f64,
    pub processed_frames: u64,
    pub is_smoothing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct MeterAccumulator {
    left_peak: f64,
    right_peak: f64,
    mid_sq_sum: f64,
    side_sq_sum: f64,
    frames: u64,
}

impl MeterAccumulator {
    #[inline]
    fn record(&mut self, left: f64, right: f64) {
        self.left_peak = self.left_peak.max(abs_f64(left));
        self.right_peak = self.right_peak.max(abs_f64(right));
        let (mid, side) = ms_transform(left, right);
        self.mid_sq_sum += mid * mid;
        self.side_sq_sum += side * side;
        self.frames = self.frames.saturating_add(1);
    }

    fn snapshot(&self, is_smoothing: bool) -> MasteringMeterSnapshot {
        let inv = 1.0 / (self.frames.max(1) as f64);
        MasteringMeterSnapshot {
            left_peak_linear: self.left_peak,
            right_peak_linear: self.right_peak,
            mid_rms_linear: sqrt_f64(self.mid_sq_sum * inv),
            side_rms_linear: sqrt_f64(self.side_sq_sum * inv),
            processed_frames: self.frames,
            is_smoothing,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltBaxandallProcessor {
    config: TiltBaxandallConfig,
    chains: [ChannelMasteringChain; 2],
    wet_dry_smoother: SmoothedScalar,
    meter: MeterAccumulator,
}

impl TiltBaxandallProcessor {
    pub fn new(config: TiltBaxandallConfig) -> Result<Self, TiltBaxandallError> {
        config.validate()?;
        let alpha = smoothing_alpha(config.sample_rate_hz, config.smoothing_time_ms);
        let ch0 = config.effective_channel_config(0)?;
        let ch1 = config.effective_channel_config(1)?;
        let sr = config.sample_rate_hz;
        let ag = config.auto_gain_compensation;
        Ok(Self {
            config,
            chains: [
                ChannelMasteringChain::new(sr, &ch0, alpha, ag),
                ChannelMasteringChain::new(sr, &ch1, alpha, ag),
            ],
            wet_dry_smoother: SmoothedScalar::new(config.wet_dry_mix, alpha),
            meter: MeterAccumulator::default(),
        })
    }

    pub fn config(&self) -> TiltBaxandallConfig {
        self.config
    }

    pub fn update_config(&mut self, cfg: TiltBaxandallConfig) -> Result<(), TiltBaxandallError> {
        cfg.validate()?;
        let sr_changed = abs_f64(cfg.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;
        let alpha = smoothing_alpha(cfg.sample_rate_hz, cfg.smoothing_time_ms);
        for ch in 0..2 {
            let c = cfg.effective_channel_config(ch)?;
            self.chains[ch].update_targets(
                cfg.sample_rate_hz,
                &c,
                alpha,
                cfg.auto_gain_compensation,
            );
        }
        self.wet_dry_smoother.update(cfg.wet_dry_mix, alpha);
        self.config = cfg;
        if sr_changed {
            self.reset_state();
        }
        Ok(())
    }

    pub fn set_tilt_db(&mut self, channel: usize, tilt_db: f64) -> Result<(), TiltBaxandallError> {
        let mut next = self.config;
        match check_channel(channel)? {
            0 => next.primary_channel.tilt.tilt_db = tilt_db,
            _ => next.secondary_channel.tilt.tilt_db = tilt_db,
        }
        self.update_config(next)
    }

    pub fn set_baxandall_gains(
        &mut self,
        channel: usize,
        low_gain_db: f64,
        high_gain_db: f64,
    ) -> Result<(), TiltBaxandallError> {
        let mut next = self.config;
        let target = match check_channel(channel)? {
            0 => &mut next.primary_channel.baxandall,
            _ => &mut next.secondary_channel.baxandall,
        };
        target.low_gain_db = low_gain_db;
        target.high_gain_db = high_gain_db;
        self.update_config(next)
    }

    pub fn snap_parameters(&mut self) {
        for chain in &mut self.chains {
            chain.snap_all();
        }
        self.wet_dry_smoother.snap();
    }

    pub fn reset_state(&mut self) {
        for chain in &mut self.chains {
            chain.reset_state();
        }
        self.wet_dry_smoother.snap();
        self.meter = MeterAccumulator::default();
    }

    pub fn reset_meters(&mut self) {
        self.meter = MeterAccumulator::default();
    }

    pub fn is_smoothing(&self) -> bool {
        self.chains.iter().any(ChannelMasteringChain::is_settling)
            || self.wet_dry_smoother.is_settling()
    }

    pub fn verify_all_sections_stable(&self) -> bool {
        self.chains.iter().all(ChannelMasteringChain::is_stable)
    }

    pub fn meter_snapshot(&self) -> MasteringMeterSnapshot {
        self.meter.snapshot(self.is_smoothing())
    }

    #[inline]
    pub fn process_frame_f64(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dry_l = flush_denormal_f64(left);
        let dry_r = flush_denormal_f64(right);
        let dc_on = self.config.dc_block_enabled;
        let (wet_l, wet_r) = match self.config.routing_mode {
            StereoRoutingMode::StereoLinked | StereoRoutingMode::DualMono => (
                self.chains[0].process_sample(dry_l, dc_on),
                self.chains[1].process_sample(dry_r, dc_on),
            ),
            StereoRoutingMode::MidSide => {
                let (m_in, s_in) = ms_transform(dry_l, dry_r);
                ms_transform(
                    self.chains[0].process_sample(m_in, dc_on),
                    self.chains[1].process_sample(s_in, dc_on),
                )
            }
        };
        let mix = self.wet_dry_smoother.next_value();
        let out_l = flush_denormal_f64(dry_l + (wet_l - dry_l) * mix);
        let out_r = flush_denormal_f64(dry_r + (wet_r - dry_r) * mix);
        self.meter.record(out_l, out_r);
        (out_l, out_r)
    }

    #[inline]
    pub fn process_frame_f32(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (l, r) = self.process_frame_f64(left as f64, right as f64);
        (l as f32, r as f32)
    }

    pub fn process_block_f64(
        &mut self,
        l: &mut [f64],
        r: &mut [f64],
    ) -> Result<(), TiltBaxandallError> {
        check_block_len(l.len(), r.len())?;
        for (l_out, r_out) in l.iter_mut().zip(r.iter_mut()) {
            (*l_out, *r_out) = self.process_frame_f64(*l_out, *r_out);
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        l: &mut [f32],
        r: &mut [f32],
    ) -> Result<(), TiltBaxandallError> {
        check_block_len(l.len(), r.len())?;
        for (l_out, r_out) in l.iter_mut().zip(r.iter_mut()) {
            (*l_out, *r_out) = self.process_frame_f32(*l_out, *r_out);
        }
        Ok(())
    }

    pub fn process_interleaved_f32(&mut self, buf: &mut [f32]) -> Result<(), TiltBaxandallError> {
        if buf.len() % 2 != 0 {
            return Err(TiltBaxandallError::OddInterleavedBufferLength { len: buf.len() });
        }
        for pair in buf.chunks_exact_mut(2) {
            (pair[0], pair[1]) = self.process_frame_f32(pair[0], pair[1]);
        }
        Ok(())
    }

    pub fn eval_channel_response(
        &self,
        ch: usize,
        f: f64,
    ) -> Result<ComplexResponse, TiltBaxandallError> {
        let nyquist = self.config.sample_rate_hz * 0.5;
        validate_range(f, 1.0e-3, nyquist - 1.0e-3, "频响查询频率", " Hz")?;
        let wet =
            self.chains[check_channel(ch)?].eval_target_response(self.config.sample_rate_hz, f);
        let mix = self.config.wet_dry_mix;
        Ok(ComplexResponse::from_cartesian(
            (1.0 - mix) + mix * wet.real,
            mix * wet.imag,
        ))
    }

    pub fn sample_magnitude_curve_db<const N: usize>(
        &self,
        channel: usize,
        freqs_hz: &[f64; N],
    ) -> Result<[f64; N], TiltBaxandallError> {
        let mut out = [0.0; N];
        for idx in 0..N {
            out[idx] = self
                .eval_channel_response(channel, freqs_hz[idx])?
                .magnitude_db;
        }
        Ok(out)
    }

    pub fn compute_spectral_tilt_span_db(
        &self,
        channel: usize,
        low_ref_hz: f64,
        high_ref_hz: f64,
    ) -> Result<f64, TiltBaxandallError> {
        let low_db = self
            .eval_channel_response(channel, low_ref_hz)?
            .magnitude_db;
        let high_db = self
            .eval_channel_response(channel, high_ref_hz)?
            .magnitude_db;
        Ok(high_db - low_db)
    }

    pub fn measure_sine_gain_db(
        &mut self,
        channel: usize,
        freq_hz: f64,
        settle_frames: usize,
        measure_frames: usize,
    ) -> Result<f64, TiltBaxandallError> {
        let nyquist = self.config.sample_rate_hz * 0.5;
        validate_range(freq_hz, 1.0e-3, nyquist - 1.0e-3, "测试正弦频率", " Hz")?;
        let ch = check_channel(channel)?;
        let mut probe = *self;
        probe.reset_state();
        let w = TAU * freq_hz / probe.config.sample_rate_hz;
        let total = settle_frames.saturating_add(measure_frames);
        let is_ms = probe.config.routing_mode == StereoRoutingMode::MidSide;
        let (mut in_sq, mut out_sq) = (0.0, 0.0);
        for n in 0..total {
            let s = sin_f64(w * (n as f64));
            let (a, b) = if ch == 0 { (s, 0.0) } else { (0.0, s) };
            let (in_l, in_r) = if is_ms { ms_transform(a, b) } else { (a, b) };
            let (out_l, out_r) = probe.process_frame_f64(in_l, in_r);
            if n >= settle_frames {
                let (m0, m1) = if is_ms {
                    ms_transform(out_l, out_r)
                } else {
                    (out_l, out_r)
                };
                let measured = if ch == 0 { m0 } else { m1 };
                in_sq += s * s;
                out_sq += measured * measured;
            }
        }
        Ok(if in_sq < 1.0e-20 {
            0.0
        } else {
            linear_to_db(sqrt_f64(out_sq / in_sq))
        })
    }
}

#[cfg(test)]
mod tests;
