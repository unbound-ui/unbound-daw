#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_PIVOT_FREQ_HZ: f64 = 20.0;
const MAX_PIVOT_NYQUIST_RATIO: f64 = 0.48;
const MIN_TILT_DB_PER_OCT: f64 = -6.0;
const MAX_TILT_DB_PER_OCT: f64 = 6.0;
const MIN_LOW_SHELF_FREQ_HZ: f64 = 15.0;
const MAX_LOW_SHELF_NYQUIST_RATIO: f64 = 0.45;
const MIN_HIGH_SHELF_FREQ_HZ: f64 = 200.0;
const MAX_HIGH_SHELF_NYQUIST_RATIO: f64 = 0.48;
const MIN_SHELF_GAIN_DB: f64 = -18.0;
const MAX_SHELF_GAIN_DB: f64 = 18.0;
const MIN_SHELF_Q: f64 = 0.35;
const MAX_SHELF_Q: f64 = 0.7071067811865476;
const MIN_OUTPUT_TRIM_DB: f64 = -24.0;
const MAX_OUTPUT_TRIM_DB: f64 = 24.0;
const MAX_SMOOTHING_TIME_MS: f64 = 500.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const SETTLE_EPSILON: f64 = 1.0e-9;
const FIRST_ORDER_MAX_SLOPE_DB_PER_OCT: f64 = 6.020599913279624;
const SECOND_ORDER_MAX_SLOPE_DB_PER_OCT: f64 = 12.041199826559248;
const MAX_TILT_SLOPE_RATIO: f64 = 0.95;

mod math {
    const PI: f64 = core::f64::consts::PI;
    const TWO_PI: f64 = core::f64::consts::TAU;
    const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
    const FRAC_PI_4: f64 = core::f64::consts::FRAC_PI_4;
    const LN_2: f64 = core::f64::consts::LN_2;
    const LN_10: f64 = core::f64::consts::LN_10;
    const INV_LN_10: f64 = 1.0 / core::f64::consts::LN_10;
    const SQRT_2: f64 = core::f64::consts::SQRT_2;
    const FRAC_1_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;

    pub fn abs(x: f64) -> f64 {
        if x < 0.0 { -x } else { x }
    }

    pub fn floor(x: f64) -> f64 {
        if !x.is_finite() {
            return x;
        }
        if abs(x) >= 4_503_599_627_370_496.0 {
            return x;
        }
        let trunc = (x as i64) as f64;
        if x < trunc { trunc - 1.0 } else { trunc }
    }

    pub fn sqrt(x: f64) -> f64 {
        if x <= 0.0 {
            return if x == 0.0 { 0.0 } else { f64::NAN };
        }
        if !x.is_finite() {
            return x;
        }
        let bits = x.to_bits();
        let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
        let half_exp = exp >> 1;
        let guess_bits = ((half_exp + 1023) as u64) << 52;
        let mut y = f64::from_bits(guess_bits);
        if (exp & 1) != 0 {
            y *= SQRT_2;
        }
        let mut i = 0;
        while i < 7 {
            y = 0.5 * (y + x / y);
            i += 1;
        }
        y
    }

    pub fn exp(x: f64) -> f64 {
        if !x.is_finite() {
            return if x.is_nan() {
                f64::NAN
            } else if x > 0.0 {
                f64::INFINITY
            } else {
                0.0
            };
        }
        if x > 709.0 {
            return f64::INFINITY;
        }
        if x < -745.0 {
            return 0.0;
        }
        let k_f = floor(x / LN_2 + 0.5);
        let k = k_f as i64;
        let r = x - k_f * LN_2;
        let mut sum = 1.0;
        let mut term = 1.0;
        let mut n = 1.0;
        while n <= 16.0 {
            term *= r / n;
            sum += term;
            n += 1.0;
        }
        scale_pow2(sum, k)
    }

    fn scale_pow2(val: f64, k: i64) -> f64 {
        if k >= -1022 && k <= 1023 {
            let scale = f64::from_bits(((k + 1023) as u64) << 52);
            val * scale
        } else if k > 1023 {
            let half = k / 2;
            let s1 = f64::from_bits(((half + 1023) as u64) << 52);
            let s2 = f64::from_bits((((k - half) + 1023) as u64) << 52);
            val * s1 * s2
        } else {
            let half = k / 2;
            let s1 = f64::from_bits(((half + 1023) as u64) << 52);
            let s2 = f64::from_bits((((k - half) + 1023) as u64) << 52);
            val * s1 * s2
        }
    }

    pub fn ln(x: f64) -> f64 {
        if x <= 0.0 || !x.is_finite() {
            return if x == 0.0 {
                f64::NEG_INFINITY
            } else if x.is_infinite() && x > 0.0 {
                f64::INFINITY
            } else {
                f64::NAN
            };
        }
        let bits = x.to_bits();
        let raw_exp = ((bits >> 52) & 0x7ff) as i64;
        let mut exp = raw_exp - 1023;
        let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52));
        if raw_exp == 0 {
            let norm = x * f64::from_bits((1023_u64 + 54) << 52);
            let nbits = norm.to_bits();
            exp = ((nbits >> 52) & 0x7ff) as i64 - 1023 - 54;
            m = f64::from_bits((nbits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52));
        }
        if m > SQRT_2 {
            m *= 0.5;
            exp += 1;
        } else if m < FRAC_1_SQRT_2 {
            m *= 2.0;
            exp -= 1;
        }
        let t = (m - 1.0) / (m + 1.0);
        let t2 = t * t;
        let mut term = t;
        let mut sum = t;
        let mut k = 3.0;
        while k <= 25.0 {
            term *= t2;
            sum += term / k;
            k += 2.0;
        }
        (exp as f64) * LN_2 + 2.0 * sum
    }

    pub fn log10(x: f64) -> f64 {
        ln(x) * INV_LN_10
    }

    pub fn pow10(x: f64) -> f64 {
        exp(x * LN_10)
    }

    pub fn sin_cos(x: f64) -> (f64, f64) {
        if !x.is_finite() {
            return (f64::NAN, f64::NAN);
        }
        let n_f = floor(x / FRAC_PI_2 + 0.5);
        let q = (n_f as i64).rem_euclid(4);
        let r = x - n_f * FRAC_PI_2;
        let r2 = r * r;
        let s = r
            * (1.0
                - r2 / 6.0
                    * (1.0
                        - r2 / 20.0
                            * (1.0
                                - r2 / 42.0
                                    * (1.0
                                        - r2 / 72.0 * (1.0 - r2 / 110.0 * (1.0 - r2 / 156.0))))));
        let c = 1.0
            - r2 / 2.0
                * (1.0
                    - r2 / 12.0
                        * (1.0
                            - r2 / 30.0
                                * (1.0 - r2 / 56.0 * (1.0 - r2 / 90.0 * (1.0 - r2 / 132.0)))));
        match q {
            0 => (s, c),
            1 => (c, -s),
            2 => (-s, -c),
            _ => (-c, s),
        }
    }

    pub fn tan(x: f64) -> f64 {
        let (s, c) = sin_cos(x);
        s / c
    }

    fn atan_unit(z: f64) -> f64 {
        let az = abs(z);
        if az > 0.41421356237309503 {
            let u = (az - 1.0) / (az + 1.0);
            let res = FRAC_PI_4 + atan_small(u);
            return if z < 0.0 { -res } else { res };
        }
        atan_small(z)
    }

    fn atan_small(u: f64) -> f64 {
        let u2 = u * u;
        let mut term = u;
        let mut sum = u;
        let mut k = 1;
        while k <= 14 {
            term *= -u2;
            sum += term / ((2 * k + 1) as f64);
            k += 1;
        }
        sum
    }

    pub fn atan2(y: f64, x: f64) -> f64 {
        if !x.is_finite() || !y.is_finite() {
            return f64::NAN;
        }
        if x == 0.0 && y == 0.0 {
            return 0.0;
        }
        if x > 0.0 {
            if abs(y) <= x {
                atan_unit(y / x)
            } else if y > 0.0 {
                FRAC_PI_2 - atan_unit(x / y)
            } else {
                -FRAC_PI_2 - atan_unit(x / y)
            }
        } else if x < 0.0 {
            let ax = -x;
            if abs(y) <= ax {
                let base = atan_unit(y / x);
                if y >= 0.0 { base + PI } else { base - PI }
            } else if y > 0.0 {
                FRAC_PI_2 - atan_unit(x / y)
            } else {
                -FRAC_PI_2 - atan_unit(x / y)
            }
        } else if y > 0.0 {
            FRAC_PI_2
        } else {
            -FRAC_PI_2
        }
    }

    pub fn two_pi() -> f64 {
        TWO_PI
    }

    pub fn pi() -> f64 {
        PI
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqError {
    InvalidSampleRate,
    InvalidPivotFrequency,
    InvalidTiltSlope,
    InvalidLowShelfFrequency,
    InvalidHighShelfFrequency,
    InvalidShelfGain,
    InvalidShelfQ,
    InvalidOutputTrim,
    InvalidSmoothingTime,
    InvalidDryWetMix,
    ChannelLengthMismatch,
    OddInterleavedBufferLength,
}

impl EqError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => {
                "采样率无效：必须为有限正数且处于 8000 Hz 至 768000 Hz 范围内"
            }
            Self::InvalidPivotFrequency => {
                "中心枢轴频率无效：必须为有限正数且处于 20 Hz 至奈奎斯特频率 0.48 倍范围内"
            }
            Self::InvalidTiltSlope => {
                "频谱倾斜斜率无效：必须为有限数值且处于 -6.0 至 +6.0 dB/oct 范围内"
            }
            Self::InvalidLowShelfFrequency => {
                "低频搁架拐点频率无效：必须为有限正数且处于 15 Hz 至奈奎斯特频率 0.45 倍范围内"
            }
            Self::InvalidHighShelfFrequency => {
                "高频搁架拐点频率无效：必须为有限正数且处于 200 Hz 至奈奎斯特频率 0.48 倍范围内"
            }
            Self::InvalidShelfGain => "搁架增益无效：必须为有限数值且处于 -18.0 至 +18.0 dB 范围内",
            Self::InvalidShelfQ => {
                "搁架品质因数 Q 无效：必须为有限正数且处于 0.35 至 0.7071 宽缓坡度范围内"
            }
            Self::InvalidOutputTrim => {
                "输出微调增益无效：必须为有限数值且处于 -24.0 至 +24.0 dB 范围内"
            }
            Self::InvalidSmoothingTime => "参数平滑时间无效：必须为有限非负数且不超过 500.0 毫秒",
            Self::InvalidDryWetMix => "干湿混合比例无效：必须为有限数值且处于 0.0 至 1.0 范围内",
            Self::ChannelLengthMismatch => "立体声左右声道缓冲区长度不一致",
            Self::OddInterleavedBufferLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for EqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltSlopeOrder {
    FirstOrder,
    SecondOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessingTopology {
    TiltThenBaxandall,
    BaxandallThenTilt,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralTiltBaxandallConfig {
    pub sample_rate_hz: f64,
    pub tilt_order: TiltSlopeOrder,
    pub tilt_db_per_oct: f64,
    pub pivot_freq_hz: f64,
    pub low_shelf_freq_hz: f64,
    pub low_shelf_gain_db: f64,
    pub low_shelf_q: f64,
    pub high_shelf_freq_hz: f64,
    pub high_shelf_gain_db: f64,
    pub high_shelf_q: f64,
    pub nyquist_prewarp_compensation: bool,
    pub output_trim_db: f64,
    pub dry_wet_mix: f64,
    pub smoothing_time_ms: f64,
    pub topology: ProcessingTopology,
    pub bypassed: bool,
}

impl Default for SpectralTiltBaxandallConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            tilt_order: TiltSlopeOrder::FirstOrder,
            tilt_db_per_oct: 0.0,
            pivot_freq_hz: 1_000.0,
            low_shelf_freq_hz: 100.0,
            low_shelf_gain_db: 0.0,
            low_shelf_q: 0.5,
            high_shelf_freq_hz: 8_000.0,
            high_shelf_gain_db: 0.0,
            high_shelf_q: 0.5,
            nyquist_prewarp_compensation: true,
            output_trim_db: 0.0,
            dry_wet_mix: 1.0,
            smoothing_time_ms: 15.0,
            topology: ProcessingTopology::TiltThenBaxandall,
            bypassed: false,
        }
    }
}

impl SpectralTiltBaxandallConfig {
    pub fn validate(&self) -> Result<(), EqError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(EqError::InvalidSampleRate);
        }
        let max_pivot = self.sample_rate_hz * MAX_PIVOT_NYQUIST_RATIO;
        if !self.pivot_freq_hz.is_finite()
            || self.pivot_freq_hz < MIN_PIVOT_FREQ_HZ
            || self.pivot_freq_hz > max_pivot
        {
            return Err(EqError::InvalidPivotFrequency);
        }
        if !self.tilt_db_per_oct.is_finite()
            || self.tilt_db_per_oct < MIN_TILT_DB_PER_OCT
            || self.tilt_db_per_oct > MAX_TILT_DB_PER_OCT
        {
            return Err(EqError::InvalidTiltSlope);
        }
        let max_low_shelf = self.sample_rate_hz * MAX_LOW_SHELF_NYQUIST_RATIO;
        if !self.low_shelf_freq_hz.is_finite()
            || self.low_shelf_freq_hz < MIN_LOW_SHELF_FREQ_HZ
            || self.low_shelf_freq_hz > max_low_shelf
        {
            return Err(EqError::InvalidLowShelfFrequency);
        }
        let max_high_shelf = self.sample_rate_hz * MAX_HIGH_SHELF_NYQUIST_RATIO;
        if !self.high_shelf_freq_hz.is_finite()
            || self.high_shelf_freq_hz < MIN_HIGH_SHELF_FREQ_HZ
            || self.high_shelf_freq_hz > max_high_shelf
        {
            return Err(EqError::InvalidHighShelfFrequency);
        }
        if !self.low_shelf_gain_db.is_finite()
            || self.low_shelf_gain_db < MIN_SHELF_GAIN_DB
            || self.low_shelf_gain_db > MAX_SHELF_GAIN_DB
        {
            return Err(EqError::InvalidShelfGain);
        }
        if !self.high_shelf_gain_db.is_finite()
            || self.high_shelf_gain_db < MIN_SHELF_GAIN_DB
            || self.high_shelf_gain_db > MAX_SHELF_GAIN_DB
        {
            return Err(EqError::InvalidShelfGain);
        }
        if !self.low_shelf_q.is_finite()
            || self.low_shelf_q < MIN_SHELF_Q
            || self.low_shelf_q > MAX_SHELF_Q + 1.0e-6
        {
            return Err(EqError::InvalidShelfQ);
        }
        if !self.high_shelf_q.is_finite()
            || self.high_shelf_q < MIN_SHELF_Q
            || self.high_shelf_q > MAX_SHELF_Q + 1.0e-6
        {
            return Err(EqError::InvalidShelfQ);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(EqError::InvalidOutputTrim);
        }
        if !self.smoothing_time_ms.is_finite()
            || self.smoothing_time_ms < 0.0
            || self.smoothing_time_ms > MAX_SMOOTHING_TIME_MS
        {
            return Err(EqError::InvalidSmoothingTime);
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(EqError::InvalidDryWetMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqDiagnostics {
    pub non_finite_input_count: u64,
    pub denormal_flush_count: u64,
    pub samples_processed: u64,
    pub is_smoothing_active: bool,
    pub peak_output_linear: f64,
}

impl EqDiagnostics {
    pub fn summary_zh(&self) -> &'static str {
        if self.non_finite_input_count > 0 {
            "已拦截非有限输入样本并安全归零"
        } else if self.denormal_flush_count > 0 {
            "已触发非正规数归零防护，滤波状态稳定"
        } else if self.is_smoothing_active {
            "参数平滑过渡中，运行正常"
        } else {
            "运行正常，无异常状态"
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyResponsePoint {
    pub freq_hz: f64,
    pub magnitude_linear: f64,
    pub magnitude_db: f64,
    pub phase_radians: f64,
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
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn eval_complex(&self, omega: f64) -> (f64, f64) {
        let (s1, c1) = math::sin_cos(omega);
        let (s2, c2) = math::sin_cos(2.0 * omega);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -self.b1 * s1 - self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -self.a1 * s1 - self.a2 * s2;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= 1.0e-30 {
            return (1.0, 0.0);
        }
        let re = (num_re * den_re + num_im * den_im) / den_mag_sq;
        let im = (num_im * den_re - num_re * den_im) / den_mag_sq;
        (re, im)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64, c: &BiquadCoeffs, denormal_flushes: &mut u64) -> f64 {
        let y = c.b0 * x + self.z1;
        let mut next_z1 = c.b1 * x - c.a1 * y + self.z2;
        let mut next_z2 = c.b2 * x - c.a2 * y;

        if !next_z1.is_finite() || (next_z1 != 0.0 && math::abs(next_z1) < DENORMAL_THRESHOLD) {
            next_z1 = 0.0;
            *denormal_flushes = denormal_flushes.saturating_add(1);
        }
        if !next_z2.is_finite() || (next_z2 != 0.0 && math::abs(next_z2) < DENORMAL_THRESHOLD) {
            next_z2 = 0.0;
            *denormal_flushes = denormal_flushes.saturating_add(1);
        }

        self.z1 = next_z1;
        self.z2 = next_z2;

        if !y.is_finite() {
            self.reset();
            0.0
        } else if y != 0.0 && math::abs(y) < DENORMAL_THRESHOLD {
            *denormal_flushes = denormal_flushes.saturating_add(1);
            0.0
        } else {
            y
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OneZeroCoeffs {
    c0: f64,
    c1: f64,
}

impl OneZeroCoeffs {
    fn identity() -> Self {
        Self { c0: 1.0, c1: 0.0 }
    }

    fn from_nyquist_ratio(rho: f64) -> Self {
        let clamped = if rho.is_finite() && rho > 1.0e-4 {
            rho.clamp(0.05, 20.0)
        } else {
            1.0
        };
        Self {
            c0: 0.5 * (1.0 + clamped),
            c1: 0.5 * (1.0 - clamped),
        }
    }

    fn eval_complex(&self, omega: f64) -> (f64, f64) {
        let (s1, c1) = math::sin_cos(omega);
        (self.c0 + self.c1 * c1, -self.c1 * s1)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct OneZeroState {
    prev_x: f64,
}

impl OneZeroState {
    fn reset(&mut self) {
        self.prev_x = 0.0;
    }

    fn process(&mut self, x: f64, c: &OneZeroCoeffs, denormal_flushes: &mut u64) -> f64 {
        let y = c.c0 * x + c.c1 * self.prev_x;
        self.prev_x = if x != 0.0 && math::abs(x) < DENORMAL_THRESHOLD {
            *denormal_flushes = denormal_flushes.saturating_add(1);
            0.0
        } else {
            x
        };
        if !y.is_finite() {
            self.reset();
            0.0
        } else if y != 0.0 && math::abs(y) < DENORMAL_THRESHOLD {
            *denormal_flushes = denormal_flushes.saturating_add(1);
            0.0
        } else {
            y
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ChannelFilterStates {
    tilt: BiquadState,
    tilt_nyq: OneZeroState,
    low_shelf: BiquadState,
    high_shelf: BiquadState,
    high_shelf_nyq: OneZeroState,
}

impl ChannelFilterStates {
    fn reset(&mut self) {
        self.tilt.reset();
        self.tilt_nyq.reset();
        self.low_shelf.reset();
        self.high_shelf.reset();
        self.high_shelf_nyq.reset();
    }
}

#[derive(Debug, Clone, Copy)]
struct FilterBankCoeffs {
    tilt: BiquadCoeffs,
    tilt_nyq: OneZeroCoeffs,
    low_shelf: BiquadCoeffs,
    high_shelf: BiquadCoeffs,
    high_shelf_nyq: OneZeroCoeffs,
    output_gain_linear: f64,
    dry_wet_mix: f64,
}

#[derive(Debug, Clone, Copy)]
struct SmoothedParam {
    current: f64,
    target: f64,
}

impl SmoothedParam {
    fn new(value: f64) -> Self {
        Self {
            current: value,
            target: value,
        }
    }

    fn set_target(&mut self, value: f64) {
        self.target = value;
    }

    fn snap(&mut self) {
        self.current = self.target;
    }

    fn is_settled(&self) -> bool {
        math::abs(self.target - self.current) <= SETTLE_EPSILON
    }

    fn step(&mut self, coeff: f64) -> bool {
        let diff = self.target - self.current;
        if math::abs(diff) <= SETTLE_EPSILON {
            if self.current != self.target {
                self.current = self.target;
                return true;
            }
            return false;
        }
        self.current += diff * coeff;
        true
    }
}

fn complex_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn compute_tilt_coeffs(
    sample_rate_hz: f64,
    pivot_freq_hz: f64,
    tilt_db_per_oct: f64,
    order: TiltSlopeOrder,
    nyquist_comp: bool,
) -> (BiquadCoeffs, OneZeroCoeffs) {
    if math::abs(tilt_db_per_oct) < 1.0e-9 {
        return (BiquadCoeffs::identity(), OneZeroCoeffs::identity());
    }

    let k = math::tan(math::pi() * pivot_freq_hz / sample_rate_hz);
    let nyq_ratio = (0.5 * sample_rate_hz) / pivot_freq_hz;

    match order {
        TiltSlopeOrder::FirstOrder => {
            let slope_ratio = (tilt_db_per_oct / FIRST_ORDER_MAX_SLOPE_DB_PER_OCT)
                .clamp(-MAX_TILT_SLOPE_RATIO, MAX_TILT_SLOPE_RATIO);
            let a = math::sqrt((1.0 + slope_ratio) / (1.0 - slope_ratio));
            let a0 = 1.0 + a * k;
            let coeffs = BiquadCoeffs {
                b0: (a + k) / a0,
                b1: (k - a) / a0,
                b2: 0.0,
                a1: (a * k - 1.0) / a0,
                a2: 0.0,
            };
            let comp = if nyquist_comp {
                let r2 = nyq_ratio * nyq_ratio;
                let a2 = a * a;
                let analog_nyq = math::sqrt((a2 * r2 + 1.0) / (r2 + a2));
                OneZeroCoeffs::from_nyquist_ratio(analog_nyq / a)
            } else {
                OneZeroCoeffs::identity()
            };
            (coeffs, comp)
        }
        TiltSlopeOrder::SecondOrder => {
            let slope_ratio = (tilt_db_per_oct / SECOND_ORDER_MAX_SLOPE_DB_PER_OCT)
                .clamp(-MAX_TILT_SLOPE_RATIO, MAX_TILT_SLOPE_RATIO);
            let a = math::sqrt((1.0 + slope_ratio) / (1.0 - slope_ratio));
            let sqrt_2a_k = math::sqrt(2.0 * a) * k;
            let k2 = k * k;
            let a0 = 1.0 + sqrt_2a_k + a * k2;
            let coeffs = BiquadCoeffs {
                b0: (a + sqrt_2a_k + k2) / a0,
                b1: 2.0 * (k2 - a) / a0,
                b2: (a - sqrt_2a_k + k2) / a0,
                a1: 2.0 * (a * k2 - 1.0) / a0,
                a2: (1.0 - sqrt_2a_k + a * k2) / a0,
            };
            let comp = if nyquist_comp {
                let r2 = nyq_ratio * nyq_ratio;
                let r4 = r2 * r2;
                let a2 = a * a;
                let analog_nyq = math::sqrt((a2 * r4 + 1.0) / (r4 + a2));
                OneZeroCoeffs::from_nyquist_ratio(analog_nyq / a)
            } else {
                OneZeroCoeffs::identity()
            };
            (coeffs, comp)
        }
    }
}

fn compute_baxandall_low_shelf(
    sample_rate_hz: f64,
    freq_hz: f64,
    gain_db: f64,
    q: f64,
) -> BiquadCoeffs {
    if math::abs(gain_db) < 1.0e-9 {
        return BiquadCoeffs::identity();
    }
    let a = math::pow10(gain_db / 40.0);
    let k = math::tan(math::pi() * freq_hz / sample_rate_hz);
    let k2 = k * k;
    let c = (math::sqrt(a) / q) * k;
    let a0 = a + c + k2;
    BiquadCoeffs {
        b0: a * (1.0 + c + a * k2) / a0,
        b1: a * 2.0 * (a * k2 - 1.0) / a0,
        b2: a * (1.0 - c + a * k2) / a0,
        a1: 2.0 * (k2 - a) / a0,
        a2: (a - c + k2) / a0,
    }
}

fn compute_baxandall_high_shelf(
    sample_rate_hz: f64,
    freq_hz: f64,
    gain_db: f64,
    q: f64,
    nyquist_comp: bool,
) -> (BiquadCoeffs, OneZeroCoeffs) {
    if math::abs(gain_db) < 1.0e-9 {
        return (BiquadCoeffs::identity(), OneZeroCoeffs::identity());
    }
    let a = math::pow10(gain_db / 40.0);
    let k = math::tan(math::pi() * freq_hz / sample_rate_hz);
    let k2 = k * k;
    let c = (math::sqrt(a) / q) * k;
    let a0 = 1.0 + c + a * k2;
    let coeffs = BiquadCoeffs {
        b0: a * (a + c + k2) / a0,
        b1: a * 2.0 * (k2 - a) / a0,
        b2: a * (a - c + k2) / a0,
        a1: 2.0 * (a * k2 - 1.0) / a0,
        a2: (1.0 - c + a * k2) / a0,
    };
    let comp = if nyquist_comp {
        let r = (0.5 * sample_rate_hz) / freq_hz;
        let r2 = r * r;
        let q2 = q * q;
        let num_re = 1.0 - a * r2;
        let den_re = a - r2;
        let imag_sq = (a / q2) * r2;
        let analog_nyq = a * math::sqrt((num_re * num_re + imag_sq) / (den_re * den_re + imag_sq));
        let blt_nyq = a * a;
        OneZeroCoeffs::from_nyquist_ratio(analog_nyq / blt_nyq)
    } else {
        OneZeroCoeffs::identity()
    };
    (coeffs, comp)
}

fn smoothing_coeff(sample_rate_hz: f64, smoothing_time_ms: f64) -> f64 {
    if smoothing_time_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = (smoothing_time_ms * 0.001) * sample_rate_hz;
    if tau_samples <= 1.0e-6 {
        1.0
    } else {
        1.0 - math::exp(-1.0 / tau_samples)
    }
}

#[derive(Debug, Clone)]
pub struct SpectralTiltBaxandallEq {
    config: SpectralTiltBaxandallConfig,
    smooth_coeff: f64,
    tilt_db_per_oct: SmoothedParam,
    pivot_freq_hz: SmoothedParam,
    low_shelf_freq_hz: SmoothedParam,
    low_shelf_gain_db: SmoothedParam,
    low_shelf_q: SmoothedParam,
    high_shelf_freq_hz: SmoothedParam,
    high_shelf_gain_db: SmoothedParam,
    high_shelf_q: SmoothedParam,
    output_trim_db: SmoothedParam,
    dry_wet_mix: SmoothedParam,
    coeffs: FilterBankCoeffs,
    left_state: ChannelFilterStates,
    right_state: ChannelFilterStates,
    non_finite_input_count: u64,
    denormal_flush_count: u64,
    samples_processed: u64,
    peak_output_linear: f64,
}

impl SpectralTiltBaxandallEq {
    pub fn new(config: SpectralTiltBaxandallConfig) -> Result<Self, EqError> {
        config.validate()?;
        let smooth_coeff = smoothing_coeff(config.sample_rate_hz, config.smoothing_time_ms);
        let mut eq = Self {
            config,
            smooth_coeff,
            tilt_db_per_oct: SmoothedParam::new(config.tilt_db_per_oct),
            pivot_freq_hz: SmoothedParam::new(config.pivot_freq_hz),
            low_shelf_freq_hz: SmoothedParam::new(config.low_shelf_freq_hz),
            low_shelf_gain_db: SmoothedParam::new(config.low_shelf_gain_db),
            low_shelf_q: SmoothedParam::new(config.low_shelf_q),
            high_shelf_freq_hz: SmoothedParam::new(config.high_shelf_freq_hz),
            high_shelf_gain_db: SmoothedParam::new(config.high_shelf_gain_db),
            high_shelf_q: SmoothedParam::new(config.high_shelf_q),
            output_trim_db: SmoothedParam::new(config.output_trim_db),
            dry_wet_mix: SmoothedParam::new(config.dry_wet_mix),
            coeffs: FilterBankCoeffs {
                tilt: BiquadCoeffs::identity(),
                tilt_nyq: OneZeroCoeffs::identity(),
                low_shelf: BiquadCoeffs::identity(),
                high_shelf: BiquadCoeffs::identity(),
                high_shelf_nyq: OneZeroCoeffs::identity(),
                output_gain_linear: 1.0,
                dry_wet_mix: config.dry_wet_mix,
            },
            left_state: ChannelFilterStates::default(),
            right_state: ChannelFilterStates::default(),
            non_finite_input_count: 0,
            denormal_flush_count: 0,
            samples_processed: 0,
            peak_output_linear: 0.0,
        };
        eq.recompute_coeffs_from_smoothed();
        Ok(eq)
    }

    pub fn set_config(&mut self, config: SpectralTiltBaxandallConfig) -> Result<(), EqError> {
        config.validate()?;
        let sample_rate_changed =
            math::abs(self.config.sample_rate_hz - config.sample_rate_hz) > 1.0e-9;
        let discrete_changed = self.config.tilt_order != config.tilt_order
            || self.config.nyquist_prewarp_compensation != config.nyquist_prewarp_compensation;
        self.config = config;
        self.smooth_coeff = smoothing_coeff(config.sample_rate_hz, config.smoothing_time_ms);
        self.tilt_db_per_oct.set_target(config.tilt_db_per_oct);
        self.pivot_freq_hz.set_target(config.pivot_freq_hz);
        self.low_shelf_freq_hz.set_target(config.low_shelf_freq_hz);
        self.low_shelf_gain_db.set_target(config.low_shelf_gain_db);
        self.low_shelf_q.set_target(config.low_shelf_q);
        self.high_shelf_freq_hz
            .set_target(config.high_shelf_freq_hz);
        self.high_shelf_gain_db
            .set_target(config.high_shelf_gain_db);
        self.high_shelf_q.set_target(config.high_shelf_q);
        self.output_trim_db.set_target(config.output_trim_db);
        self.dry_wet_mix.set_target(config.dry_wet_mix);
        if sample_rate_changed {
            self.reset();
            self.snap_parameters();
        } else if discrete_changed || self.smooth_coeff >= 1.0 {
            if self.smooth_coeff >= 1.0 {
                self.snap_parameters();
            } else {
                self.recompute_coeffs_from_smoothed();
            }
        }
        Ok(())
    }

    pub fn set_tilt(
        &mut self,
        tilt_db_per_oct: f64,
        pivot_freq_hz: f64,
        order: TiltSlopeOrder,
    ) -> Result<(), EqError> {
        let mut next = self.config;
        next.tilt_db_per_oct = tilt_db_per_oct;
        next.pivot_freq_hz = pivot_freq_hz;
        next.tilt_order = order;
        self.set_config(next)
    }

    pub fn set_low_shelf(&mut self, freq_hz: f64, gain_db: f64, q: f64) -> Result<(), EqError> {
        let mut next = self.config;
        next.low_shelf_freq_hz = freq_hz;
        next.low_shelf_gain_db = gain_db;
        next.low_shelf_q = q;
        self.set_config(next)
    }

    pub fn set_high_shelf(&mut self, freq_hz: f64, gain_db: f64, q: f64) -> Result<(), EqError> {
        let mut next = self.config;
        next.high_shelf_freq_hz = freq_hz;
        next.high_shelf_gain_db = gain_db;
        next.high_shelf_q = q;
        self.set_config(next)
    }

    pub fn set_nyquist_compensation(&mut self, enabled: bool) {
        if self.config.nyquist_prewarp_compensation != enabled {
            self.config.nyquist_prewarp_compensation = enabled;
            self.recompute_coeffs_from_smoothed();
        }
    }

    pub fn set_output_trim_db(&mut self, trim_db: f64) -> Result<(), EqError> {
        let mut next = self.config;
        next.output_trim_db = trim_db;
        self.set_config(next)
    }

    pub fn set_dry_wet_mix(&mut self, mix: f64) -> Result<(), EqError> {
        let mut next = self.config;
        next.dry_wet_mix = mix;
        self.set_config(next)
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
    }

    pub fn snap_parameters(&mut self) {
        self.tilt_db_per_oct.snap();
        self.pivot_freq_hz.snap();
        self.low_shelf_freq_hz.snap();
        self.low_shelf_gain_db.snap();
        self.low_shelf_q.snap();
        self.high_shelf_freq_hz.snap();
        self.high_shelf_gain_db.snap();
        self.high_shelf_q.snap();
        self.output_trim_db.snap();
        self.dry_wet_mix.snap();
        self.recompute_coeffs_from_smoothed();
    }

    pub fn reset(&mut self) {
        self.left_state.reset();
        self.right_state.reset();
        self.peak_output_linear = 0.0;
    }

    pub fn config(&self) -> &SpectralTiltBaxandallConfig {
        &self.config
    }

    pub fn diagnostics(&self) -> EqDiagnostics {
        EqDiagnostics {
            non_finite_input_count: self.non_finite_input_count,
            denormal_flush_count: self.denormal_flush_count,
            samples_processed: self.samples_processed,
            is_smoothing_active: !self.all_params_settled(),
            peak_output_linear: self.peak_output_linear,
        }
    }

    fn all_params_settled(&self) -> bool {
        self.tilt_db_per_oct.is_settled()
            && self.pivot_freq_hz.is_settled()
            && self.low_shelf_freq_hz.is_settled()
            && self.low_shelf_gain_db.is_settled()
            && self.low_shelf_q.is_settled()
            && self.high_shelf_freq_hz.is_settled()
            && self.high_shelf_gain_db.is_settled()
            && self.high_shelf_q.is_settled()
            && self.output_trim_db.is_settled()
            && self.dry_wet_mix.is_settled()
    }

    fn advance_smoothing(&mut self) {
        let c = self.smooth_coeff;
        let mut changed = false;
        changed |= self.tilt_db_per_oct.step(c);
        changed |= self.pivot_freq_hz.step(c);
        changed |= self.low_shelf_freq_hz.step(c);
        changed |= self.low_shelf_gain_db.step(c);
        changed |= self.low_shelf_q.step(c);
        changed |= self.high_shelf_freq_hz.step(c);
        changed |= self.high_shelf_gain_db.step(c);
        changed |= self.high_shelf_q.step(c);
        changed |= self.output_trim_db.step(c);
        changed |= self.dry_wet_mix.step(c);
        if changed {
            self.recompute_coeffs_from_smoothed();
        }
    }

    fn recompute_coeffs_from_smoothed(&mut self) {
        let sr = self.config.sample_rate_hz;
        let nyq_comp = self.config.nyquist_prewarp_compensation;
        let (tilt, tilt_nyq) = compute_tilt_coeffs(
            sr,
            self.pivot_freq_hz.current,
            self.tilt_db_per_oct.current,
            self.config.tilt_order,
            nyq_comp,
        );
        let low_shelf = compute_baxandall_low_shelf(
            sr,
            self.low_shelf_freq_hz.current,
            self.low_shelf_gain_db.current,
            self.low_shelf_q.current,
        );
        let (high_shelf, high_shelf_nyq) = compute_baxandall_high_shelf(
            sr,
            self.high_shelf_freq_hz.current,
            self.high_shelf_gain_db.current,
            self.high_shelf_q.current,
            nyq_comp,
        );
        let output_gain_linear = math::pow10(self.output_trim_db.current / 20.0);
        self.coeffs = FilterBankCoeffs {
            tilt,
            tilt_nyq,
            low_shelf,
            high_shelf,
            high_shelf_nyq,
            output_gain_linear,
            dry_wet_mix: self.dry_wet_mix.current,
        };
    }

    fn sanitize_input(&mut self, input: f64) -> f64 {
        if !input.is_finite() {
            self.non_finite_input_count = self.non_finite_input_count.saturating_add(1);
            return 0.0;
        }
        if input != 0.0 && math::abs(input) < DENORMAL_THRESHOLD {
            self.denormal_flush_count = self.denormal_flush_count.saturating_add(1);
            return 0.0;
        }
        input
    }

    fn process_channel_core(
        x: f64,
        state: &mut ChannelFilterStates,
        coeffs: &FilterBankCoeffs,
        topology: ProcessingTopology,
        bypassed: bool,
        denormal_flushes: &mut u64,
    ) -> f64 {
        if bypassed {
            return x;
        }
        let wet = match topology {
            ProcessingTopology::TiltThenBaxandall => {
                let s1 = state.tilt.process(x, &coeffs.tilt, denormal_flushes);
                let s2 = state
                    .tilt_nyq
                    .process(s1, &coeffs.tilt_nyq, denormal_flushes);
                let s3 = state
                    .low_shelf
                    .process(s2, &coeffs.low_shelf, denormal_flushes);
                let s4 = state
                    .high_shelf
                    .process(s3, &coeffs.high_shelf, denormal_flushes);
                state
                    .high_shelf_nyq
                    .process(s4, &coeffs.high_shelf_nyq, denormal_flushes)
            }
            ProcessingTopology::BaxandallThenTilt => {
                let s1 = state
                    .low_shelf
                    .process(x, &coeffs.low_shelf, denormal_flushes);
                let s2 = state
                    .high_shelf
                    .process(s1, &coeffs.high_shelf, denormal_flushes);
                let s3 = state
                    .high_shelf_nyq
                    .process(s2, &coeffs.high_shelf_nyq, denormal_flushes);
                let s4 = state.tilt.process(s3, &coeffs.tilt, denormal_flushes);
                state
                    .tilt_nyq
                    .process(s4, &coeffs.tilt_nyq, denormal_flushes)
            }
        };
        let trimmed = wet * coeffs.output_gain_linear;
        let mix = coeffs.dry_wet_mix;
        let out = x * (1.0 - mix) + trimmed * mix;
        if !out.is_finite() {
            state.reset();
            0.0
        } else if out != 0.0 && math::abs(out) < DENORMAL_THRESHOLD {
            *denormal_flushes = denormal_flushes.saturating_add(1);
            0.0
        } else {
            out
        }
    }

    pub fn process_sample_f64(&mut self, input: f64) -> f64 {
        self.advance_smoothing();
        let x = self.sanitize_input(input);
        let coeffs = self.coeffs;
        let topology = self.config.topology;
        let bypassed = self.config.bypassed;
        let mut flushes = self.denormal_flush_count;
        let out = Self::process_channel_core(
            x,
            &mut self.left_state,
            &coeffs,
            topology,
            bypassed,
            &mut flushes,
        );
        self.denormal_flush_count = flushes;
        self.samples_processed = self.samples_processed.saturating_add(1);
        let abs_out = math::abs(out);
        if abs_out > self.peak_output_linear {
            self.peak_output_linear = abs_out;
        }
        out
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        self.process_sample_f64(input as f64) as f32
    }

    pub fn process_block(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.advance_smoothing();
        let xl = self.sanitize_input(left as f64);
        let xr = self.sanitize_input(right as f64);
        let coeffs = self.coeffs;
        let topology = self.config.topology;
        let bypassed = self.config.bypassed;
        let mut flushes = self.denormal_flush_count;
        let yl = Self::process_channel_core(
            xl,
            &mut self.left_state,
            &coeffs,
            topology,
            bypassed,
            &mut flushes,
        );
        let yr = Self::process_channel_core(
            xr,
            &mut self.right_state,
            &coeffs,
            topology,
            bypassed,
            &mut flushes,
        );
        self.denormal_flush_count = flushes;
        self.samples_processed = self.samples_processed.saturating_add(1);
        let peak = math::abs(yl).max(math::abs(yr));
        if peak > self.peak_output_linear {
            self.peak_output_linear = peak;
        }
        (yl as f32, yr as f32)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), EqError> {
        if left.len() != right.len() {
            return Err(EqError::ChannelLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(&mut self, buffer: &mut [f32]) -> Result<(), EqError> {
        if (buffer.len() & 1) != 0 {
            return Err(EqError::OddInterleavedBufferLength);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (out_l, out_r) = self.process_stereo_sample(buffer[idx], buffer[idx + 1]);
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }

    pub fn evaluate_response(&self, freq_hz: f64) -> FrequencyResponsePoint {
        let clamped_freq = if freq_hz.is_finite() && freq_hz >= 0.0 {
            freq_hz.min(0.5 * self.config.sample_rate_hz)
        } else {
            0.0
        };
        if self.config.bypassed {
            return FrequencyResponsePoint {
                freq_hz: clamped_freq,
                magnitude_linear: 1.0,
                magnitude_db: 0.0,
                phase_radians: 0.0,
            };
        }
        let omega = math::two_pi() * clamped_freq / self.config.sample_rate_hz;
        let h_tilt = self.coeffs.tilt.eval_complex(omega);
        let h_tilt_nyq = self.coeffs.tilt_nyq.eval_complex(omega);
        let h_low = self.coeffs.low_shelf.eval_complex(omega);
        let h_high = self.coeffs.high_shelf.eval_complex(omega);
        let h_high_nyq = self.coeffs.high_shelf_nyq.eval_complex(omega);

        let wet = complex_mul(
            complex_mul(complex_mul(h_tilt, h_tilt_nyq), h_low),
            complex_mul(h_high, h_high_nyq),
        );
        let gain = self.coeffs.output_gain_linear;
        let mix = self.coeffs.dry_wet_mix;
        let total_re = (1.0 - mix) + mix * gain * wet.0;
        let total_im = mix * gain * wet.1;
        let mag = math::sqrt(total_re * total_re + total_im * total_im);
        let mag_db = if mag > 1.0e-15 {
            20.0 * math::log10(mag)
        } else {
            -300.0
        };
        let phase = math::atan2(total_im, total_re);
        FrequencyResponsePoint {
            freq_hz: clamped_freq,
            magnitude_linear: mag,
            magnitude_db: mag_db,
            phase_radians: phase,
        }
    }

    pub fn evaluate_response_curve(
        &self,
        freqs_hz: &[f64],
        out: &mut [FrequencyResponsePoint],
    ) -> usize {
        let count = freqs_hz.len().min(out.len());
        let mut i = 0;
        while i < count {
            out[i] = self.evaluate_response(freqs_hz[i]);
            i += 1;
        }
        count
    }
}

#[cfg(test)]
mod tests;
