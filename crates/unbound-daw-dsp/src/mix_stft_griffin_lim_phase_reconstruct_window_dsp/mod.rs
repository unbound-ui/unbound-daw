#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

#[cfg(test)]
mod tests;

const MAX_FFT_SIZE: usize = 256;
const MIN_FFT_SIZE: usize = 8;
const MAX_BINS: usize = MAX_FFT_SIZE / 2 + 1;
const MAX_FRAMES: usize = 32;
const MAX_SIGNAL_LEN: usize = 2048;
const MAX_ITERATIONS: usize = 256;
const MAX_HISTORY: usize = 32;
const MAX_MOMENTUM: f64 = 0.99;
const DEFAULT_COLA_TOLERANCE: f64 = 0.05;
const EPS: f64 = 1.0e-12;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4: f64 = core::f64::consts::FRAC_PI_4;
const LN_2: f64 = core::f64::consts::LN_2;

fn sanitize_f64(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000 >> 1));
    if y <= 0.0 || !y.is_finite() {
        y = if x > 1.0 { x * 0.5 } else { 1.0 };
    }
    let mut i = 0;
    while i < 8 {
        let next = 0.5 * (y + x / y);
        if abs_f64(next - y) <= 1.0e-15 * abs_f64(next) {
            return next;
        }
        y = next;
        i += 1;
    }
    y
}

fn wrap_pi(mut x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let k = (x / TAU) as i64;
    x -= (k as f64) * TAU;
    while x > PI {
        x -= TAU;
    }
    while x < -PI {
        x += TAU;
    }
    x
}

fn sin_poly(x: f64) -> f64 {
    let x2 = x * x;
    let mut acc = 1.0 / 355_687_428_096_000.0;
    acc = acc * (-x2) + 1.0 / 1_307_674_368_000.0;
    acc = acc * (-x2) + 1.0 / 6_227_020_800.0;
    acc = acc * (-x2) + 1.0 / 39_916_800.0;
    acc = acc * (-x2) + 1.0 / 362_880.0;
    acc = acc * (-x2) + 1.0 / 5_040.0;
    acc = acc * (-x2) + 1.0 / 120.0;
    acc = acc * (-x2) + 1.0 / 6.0;
    acc = acc * (-x2) + 1.0;
    x * acc
}

fn cos_poly(x: f64) -> f64 {
    let x2 = x * x;
    let mut acc = 1.0 / 20_922_789_888_000.0;
    acc = acc * (-x2) + 1.0 / 87_178_291_200.0;
    acc = acc * (-x2) + 1.0 / 479_001_600.0;
    acc = acc * (-x2) + 1.0 / 3_628_800.0;
    acc = acc * (-x2) + 1.0 / 40_320.0;
    acc = acc * (-x2) + 1.0 / 720.0;
    acc = acc * (-x2) + 1.0 / 24.0;
    acc = acc * (-x2) + 1.0 / 2.0;
    acc * (-x2) + 1.0
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let x = wrap_pi(angle);
    if x > FRAC_PI_2 {
        let r = PI - x;
        (sin_poly(r), -cos_poly(r))
    } else if x < -FRAC_PI_2 {
        let r = -PI - x;
        (sin_poly(r), -cos_poly(r))
    } else {
        (sin_poly(x), cos_poly(x))
    }
}

fn sin_f64(angle: f64) -> f64 {
    sin_cos_f64(angle).0
}

fn cos_f64(angle: f64) -> f64 {
    sin_cos_f64(angle).1
}

fn atan_small(x: f64) -> f64 {
    let x2 = x * x;
    let mut sum = 0.0;
    let mut term = x;
    let mut k = 0;
    while k < 14 {
        let denom = (2 * k + 1) as f64;
        if k % 2 == 0 {
            sum += term / denom;
        } else {
            sum -= term / denom;
        }
        term *= x2;
        k += 1;
    }
    sum
}

fn atan_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_nan() {
            0.0
        } else if x.is_sign_positive() {
            FRAC_PI_2
        } else {
            -FRAC_PI_2
        };
    }
    let neg = x < 0.0;
    let mut a = if neg { -x } else { x };
    let invert = a > 1.0;
    if invert {
        a = 1.0 / a;
    }
    let tan_pi_8 = sqrt_f64(2.0) - 1.0;
    let shift = a > tan_pi_8;
    let base = if shift {
        let num = a - 1.0;
        let den = a + 1.0;
        FRAC_PI_4 + atan_small(num / den)
    } else {
        atan_small(a)
    };
    let result = if invert { FRAC_PI_2 - base } else { base };
    if neg { -result } else { result }
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if !x.is_finite() || !y.is_finite() {
        return 0.0;
    }
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan_f64(y / x) + PI
        } else {
            atan_f64(y / x) - PI
        }
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

fn hypot_f64(x: f64, y: f64) -> f64 {
    let ax = abs_f64(sanitize_f64(x));
    let ay = abs_f64(sanitize_f64(y));
    let max_v = if ax > ay { ax } else { ay };
    let min_v = if ax > ay { ay } else { ax };
    if max_v <= 0.0 {
        return 0.0;
    }
    let r = min_v / max_v;
    max_v * sqrt_f64(1.0 + r * r)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -100.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let m = f64::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = 0.0;
    let mut k = 0;
    while k < 16 {
        sum += term / ((2 * k + 1) as f64);
        term *= t2;
        k += 1;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / core::f64::consts::LN_10
}

fn db_from_ratio(ratio: f64) -> f64 {
    let safe = if ratio > EPS { ratio } else { EPS };
    20.0 * log10_f64(safe)
}

fn is_power_of_two(n: usize) -> bool {
    n >= 2 && (n & (n - 1)) == 0
}

fn log2_usize(mut n: usize) -> usize {
    let mut p = 0;
    while n > 1 {
        n >>= 1;
        p += 1;
    }
    p
}

fn bit_reverse(mut x: usize, bits: usize) -> usize {
    let mut r = 0;
    let mut i = 0;
    while i < bits {
        r = (r << 1) | (x & 1);
        x >>= 1;
        i += 1;
    }
    r
}

struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Result<Self, GriffinLimError> {
        if seed == 0 {
            return Err(GriffinLimError::InvalidSeed);
        }
        Ok(Self { state: seed })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn next_unit(&mut self) -> f64 {
        let v = self.next_u64() >> 11;
        (v as f64) * (1.0 / ((1u64 << 53) as f64))
    }

    fn next_phase(&mut self) -> f64 {
        self.next_unit() * TAU - PI
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GriffinLimError {
    InvalidFftSize,
    InvalidHopSize,
    InvalidFrameCount,
    InvalidSignalLength,
    InvalidIterationCount,
    InvalidMomentum,
    InvalidTukeyAlpha,
    InvalidTolerance,
    InvalidMagnitudeShape,
    NonFiniteMagnitude,
    NegativeMagnitude,
    ColaViolation,
    BufferTooSmall,
    EmptyInput,
    InvalidSeed,
}

impl fmt::Display for GriffinLimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidFftSize => "FFT 尺寸必须为 8 至 256 之间的 2 的整数次幂",
            Self::InvalidHopSize => "帧移长度必须大于 0 且不大于 FFT 尺寸",
            Self::InvalidFrameCount => "帧数必须大于 0 且不超过最大支持帧数 32",
            Self::InvalidSignalLength => "信号长度超出缓冲区容量或不足以构成有效帧",
            Self::InvalidIterationCount => "迭代次数必须大于 0 且不超过 256",
            Self::InvalidMomentum => "动量系数必须为有限数值且位于 [0.0, 0.99] 区间内",
            Self::InvalidTukeyAlpha => "Tukey 窗锥度参数必须位于 [0.0, 1.0] 区间内",
            Self::InvalidTolerance => "收敛阈值必须为有限正数",
            Self::InvalidMagnitudeShape => "幅度谱数组长度与帧数和频点数不匹配",
            Self::NonFiniteMagnitude => "幅度谱包含非有限数值",
            Self::NegativeMagnitude => "幅度谱包含负值幅度",
            Self::ColaViolation => "所选窗函数与帧移配置不满足 COLA 重叠相加能量归一化条件",
            Self::BufferTooSmall => "输出缓冲区容量不足",
            Self::EmptyInput => "输入数据不能为空",
            Self::InvalidSeed => "随机种子必须为非零值",
        };
        f.write_str(msg)
    }
}

impl Error for GriffinLimError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowType {
    Hann,
    Hamming,
    Blackman,
    BlackmanHarris,
    Sine,
    Vorbis,
    Tukey,
    Rectangular,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowConfig {
    pub window_type: WindowType,
    pub tukey_alpha: f64,
    pub periodic: bool,
}

impl WindowConfig {
    pub fn hann(periodic: bool) -> Self {
        Self {
            window_type: WindowType::Hann,
            tukey_alpha: 0.5,
            periodic,
        }
    }

    pub fn sine(periodic: bool) -> Self {
        Self {
            window_type: WindowType::Sine,
            tukey_alpha: 0.5,
            periodic,
        }
    }

    pub fn vorbis(periodic: bool) -> Self {
        Self {
            window_type: WindowType::Vorbis,
            tukey_alpha: 0.5,
            periodic,
        }
    }

    pub fn tukey(alpha: f64, periodic: bool) -> Self {
        Self {
            window_type: WindowType::Tukey,
            tukey_alpha: alpha,
            periodic,
        }
    }

    pub fn validate(&self) -> Result<(), GriffinLimError> {
        if self.window_type == WindowType::Tukey
            && (!self.tukey_alpha.is_finite() || self.tukey_alpha < 0.0 || self.tukey_alpha > 1.0)
        {
            return Err(GriffinLimError::InvalidTukeyAlpha);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColaReport {
    pub min_sum: f64,
    pub max_sum: f64,
    pub mean_sum: f64,
    pub ripple_ratio: f64,
    pub max_deviation_db: f64,
    pub is_cola: bool,
}

pub fn fill_window(config: WindowConfig, out: &mut [f64]) -> Result<(), GriffinLimError> {
    config.validate()?;
    let n = out.len();
    if n < MIN_FFT_SIZE || n > MAX_FFT_SIZE || !is_power_of_two(n) {
        return Err(GriffinLimError::InvalidFftSize);
    }
    let denom = if config.periodic {
        n as f64
    } else {
        (n - 1) as f64
    };
    let mut i = 0;
    while i < n {
        let phase = (i as f64) / denom;
        let w = match config.window_type {
            WindowType::Rectangular => 1.0,
            WindowType::Hann => 0.5 * (1.0 - cos_f64(TAU * phase)),
            WindowType::Hamming => 0.54 - 0.46 * cos_f64(TAU * phase),
            WindowType::Blackman => {
                0.42 - 0.5 * cos_f64(TAU * phase) + 0.08 * cos_f64(2.0 * TAU * phase)
            }
            WindowType::BlackmanHarris => {
                0.35875 - 0.48829 * cos_f64(TAU * phase) + 0.14128 * cos_f64(2.0 * TAU * phase)
                    - 0.01168 * cos_f64(3.0 * TAU * phase)
            }
            WindowType::Sine => sin_f64(PI * phase),
            WindowType::Vorbis => {
                let s = sin_f64(PI * phase);
                sin_f64(FRAC_PI_2 * s * s)
            }
            WindowType::Tukey => {
                let alpha = config.tukey_alpha;
                if alpha <= EPS {
                    1.0
                } else if phase < alpha * 0.5 {
                    0.5 * (1.0 + cos_f64(PI * (2.0 * phase / alpha - 1.0)))
                } else if phase <= 1.0 - alpha * 0.5 {
                    1.0
                } else {
                    0.5 * (1.0 + cos_f64(PI * (2.0 * phase / alpha - 2.0 / alpha + 1.0)))
                }
            }
        };
        out[i] = clamp_f64(sanitize_f64(w), 0.0, 1.0);
        i += 1;
    }
    Ok(())
}

pub fn evaluate_cola(
    analysis_window: &[f64],
    synthesis_window: &[f64],
    hop_size: usize,
    tolerance: f64,
) -> Result<ColaReport, GriffinLimError> {
    let n = analysis_window.len();
    if n < MIN_FFT_SIZE || n > MAX_FFT_SIZE || !is_power_of_two(n) || synthesis_window.len() != n {
        return Err(GriffinLimError::InvalidFftSize);
    }
    if hop_size == 0 || hop_size > n {
        return Err(GriffinLimError::InvalidHopSize);
    }
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(GriffinLimError::InvalidTolerance);
    }

    let mut min_sum = f64::INFINITY;
    let mut max_sum = 0.0;
    let mut total = 0.0;
    let mut offset = 0;
    while offset < hop_size {
        let mut acc = 0.0;
        let mut idx = offset;
        while idx < n {
            acc += sanitize_f64(analysis_window[idx]) * sanitize_f64(synthesis_window[idx]);
            idx += hop_size;
        }
        if acc < min_sum {
            min_sum = acc;
        }
        if acc > max_sum {
            max_sum = acc;
        }
        total += acc;
        offset += 1;
    }

    let mean_sum = total / (hop_size as f64);
    let ripple_ratio = if mean_sum > EPS {
        (max_sum - min_sum) / mean_sum
    } else {
        1.0
    };
    let max_dev_ratio = if mean_sum > EPS {
        let hi = abs_f64(max_sum - mean_sum) / mean_sum;
        let lo = abs_f64(mean_sum - min_sum) / mean_sum;
        if hi > lo { hi } else { lo }
    } else {
        1.0
    };
    let max_deviation_db = db_from_ratio(1.0 + max_dev_ratio);
    let is_cola = mean_sum > EPS && min_sum > EPS && ripple_ratio <= tolerance;

    Ok(ColaReport {
        min_sum,
        max_sum,
        mean_sum,
        ripple_ratio,
        max_deviation_db,
        is_cola,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    pub fn zero() -> Self {
        Self { re: 0.0, im: 0.0 }
    }

    pub fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub fn from_polar(mag: f64, phase: f64) -> Self {
        let (s, c) = sin_cos_f64(phase);
        Self {
            re: mag * c,
            im: mag * s,
        }
    }

    pub fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }

    pub fn sub(self, rhs: Self) -> Self {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }

    pub fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }

    pub fn scale(self, s: f64) -> Self {
        Self {
            re: self.re * s,
            im: self.im * s,
        }
    }

    pub fn magnitude(self) -> f64 {
        hypot_f64(self.re, self.im)
    }

    pub fn phase(self) -> f64 {
        atan2_f64(self.im, self.re)
    }

    pub fn project_magnitude(self, target_mag: f64) -> Self {
        let m = self.magnitude();
        if m > EPS {
            self.scale(target_mag / m)
        } else {
            Self {
                re: target_mag,
                im: 0.0,
            }
        }
    }

    pub fn sanitize(self) -> Self {
        Self {
            re: sanitize_f64(self.re),
            im: sanitize_f64(self.im),
        }
    }
}

pub fn fft_in_place(buf: &mut [Complex], inverse: bool) -> Result<(), GriffinLimError> {
    let n = buf.len();
    if n < MIN_FFT_SIZE || n > MAX_FFT_SIZE || !is_power_of_two(n) {
        return Err(GriffinLimError::InvalidFftSize);
    }
    let bits = log2_usize(n);
    let mut i = 0;
    while i < n {
        let j = bit_reverse(i, bits);
        if j > i {
            buf.swap(i, j);
        }
        i += 1;
    }

    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2;
    while len <= n {
        let half = len / 2;
        let angle_step = sign * TAU / (len as f64);
        let (ws, wc) = sin_cos_f64(angle_step);
        let wlen = Complex::new(wc, ws);

        let mut start = 0;
        while start < n {
            let mut w = Complex::new(1.0, 0.0);
            let mut k = 0;
            while k < half {
                let u = buf[start + k];
                let v = buf[start + k + half].mul(w);
                buf[start + k] = u.add(v);
                buf[start + k + half] = u.sub(v);
                w = w.mul(wlen);
                k += 1;
            }
            start += len;
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (n as f64);
        let mut idx = 0;
        while idx < n {
            buf[idx] = buf[idx].scale(inv_n).sanitize();
            idx += 1;
        }
    } else {
        let mut idx = 0;
        while idx < n {
            buf[idx] = buf[idx].sanitize();
            idx += 1;
        }
    }
    Ok(())
}

pub fn forward_real_fft(
    frame: &[f64],
    scratch: &mut [Complex],
    out_bins: &mut [Complex],
) -> Result<(), GriffinLimError> {
    let n = frame.len();
    if n < MIN_FFT_SIZE || n > MAX_FFT_SIZE || !is_power_of_two(n) {
        return Err(GriffinLimError::InvalidFftSize);
    }
    let bins = n / 2 + 1;
    if scratch.len() < n || out_bins.len() < bins {
        return Err(GriffinLimError::BufferTooSmall);
    }
    let mut i = 0;
    while i < n {
        scratch[i] = Complex::new(sanitize_f64(frame[i]), 0.0);
        i += 1;
    }
    fft_in_place(&mut scratch[..n], false)?;
    let mut b = 0;
    while b < bins {
        out_bins[b] = scratch[b];
        b += 1;
    }
    Ok(())
}

pub fn inverse_real_fft(
    bins_in: &[Complex],
    scratch: &mut [Complex],
    out_frame: &mut [f64],
) -> Result<(), GriffinLimError> {
    let n = out_frame.len();
    if n < MIN_FFT_SIZE || n > MAX_FFT_SIZE || !is_power_of_two(n) {
        return Err(GriffinLimError::InvalidFftSize);
    }
    let bins = n / 2 + 1;
    if bins_in.len() < bins || scratch.len() < n {
        return Err(GriffinLimError::BufferTooSmall);
    }
    scratch[0] = Complex::new(sanitize_f64(bins_in[0].re), 0.0);
    let half = n / 2;
    scratch[half] = Complex::new(sanitize_f64(bins_in[half].re), 0.0);
    let mut k = 1;
    while k < half {
        let val = bins_in[k].sanitize();
        scratch[k] = val;
        scratch[n - k] = Complex::new(val.re, -val.im);
        k += 1;
    }
    fft_in_place(&mut scratch[..n], true)?;
    let mut i = 0;
    while i < n {
        out_frame[i] = sanitize_f64(scratch[i].re);
        i += 1;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseInitMode {
    Zero,
    RandomUniform,
    WarmStart,
    LinearRamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GriffinLimAlgorithm {
    Standard,
    FastMomentum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GriffinLimPreset {
    SpeechLowLatency,
    MusicHighQuality,
    StandardReference,
    TransientCrisp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StftConfig {
    pub fft_size: usize,
    pub hop_size: usize,
    pub analysis_window: WindowConfig,
    pub synthesis_window: WindowConfig,
    pub enforce_cola: bool,
    pub cola_tolerance: f64,
}

impl StftConfig {
    pub fn validate(&self) -> Result<(), GriffinLimError> {
        if self.fft_size < MIN_FFT_SIZE
            || self.fft_size > MAX_FFT_SIZE
            || !is_power_of_two(self.fft_size)
        {
            return Err(GriffinLimError::InvalidFftSize);
        }
        if self.hop_size == 0 || self.hop_size > self.fft_size {
            return Err(GriffinLimError::InvalidHopSize);
        }
        self.analysis_window.validate()?;
        self.synthesis_window.validate()?;
        if !self.cola_tolerance.is_finite() || self.cola_tolerance <= 0.0 {
            return Err(GriffinLimError::InvalidTolerance);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GriffinLimConfig {
    pub stft: StftConfig,
    pub algorithm: GriffinLimAlgorithm,
    pub phase_init: PhaseInitMode,
    pub iterations: usize,
    pub momentum: f64,
    pub convergence_threshold: f64,
    pub early_stop: bool,
    pub seed: u64,
    pub sanitize_input: bool,
    pub clamp_negative_magnitude: bool,
}

impl GriffinLimConfig {
    pub fn validate(&self) -> Result<(), GriffinLimError> {
        self.stft.validate()?;
        if self.iterations == 0 || self.iterations > MAX_ITERATIONS {
            return Err(GriffinLimError::InvalidIterationCount);
        }
        if !self.momentum.is_finite() || self.momentum < 0.0 || self.momentum > MAX_MOMENTUM {
            return Err(GriffinLimError::InvalidMomentum);
        }
        if !self.convergence_threshold.is_finite() || self.convergence_threshold <= 0.0 {
            return Err(GriffinLimError::InvalidTolerance);
        }
        if self.phase_init == PhaseInitMode::RandomUniform && self.seed == 0 {
            return Err(GriffinLimError::InvalidSeed);
        }
        Ok(())
    }

    pub fn preset(preset: GriffinLimPreset) -> Self {
        match preset {
            GriffinLimPreset::SpeechLowLatency => Self {
                stft: StftConfig {
                    fft_size: 128,
                    hop_size: 32,
                    analysis_window: WindowConfig::sine(true),
                    synthesis_window: WindowConfig::sine(true),
                    enforce_cola: true,
                    cola_tolerance: DEFAULT_COLA_TOLERANCE,
                },
                algorithm: GriffinLimAlgorithm::FastMomentum,
                phase_init: PhaseInitMode::RandomUniform,
                iterations: 48,
                momentum: 0.99,
                convergence_threshold: 1.0e-3,
                early_stop: true,
                seed: 0x51a9_c3f7_21bd_4e81,
                sanitize_input: true,
                clamp_negative_magnitude: true,
            },
            GriffinLimPreset::MusicHighQuality => Self {
                stft: StftConfig {
                    fft_size: 256,
                    hop_size: 64,
                    analysis_window: WindowConfig::hann(true),
                    synthesis_window: WindowConfig::hann(true),
                    enforce_cola: true,
                    cola_tolerance: DEFAULT_COLA_TOLERANCE,
                },
                algorithm: GriffinLimAlgorithm::FastMomentum,
                phase_init: PhaseInitMode::RandomUniform,
                iterations: 80,
                momentum: 0.95,
                convergence_threshold: 5.0e-4,
                early_stop: true,
                seed: 0x9b7e_41d2_a85c_0317,
                sanitize_input: true,
                clamp_negative_magnitude: true,
            },
            GriffinLimPreset::StandardReference => Self {
                stft: StftConfig {
                    fft_size: 128,
                    hop_size: 32,
                    analysis_window: WindowConfig::hann(true),
                    synthesis_window: WindowConfig::hann(true),
                    enforce_cola: true,
                    cola_tolerance: DEFAULT_COLA_TOLERANCE,
                },
                algorithm: GriffinLimAlgorithm::Standard,
                phase_init: PhaseInitMode::Zero,
                iterations: 60,
                momentum: 0.0,
                convergence_threshold: 1.0e-4,
                early_stop: false,
                seed: 1,
                sanitize_input: true,
                clamp_negative_magnitude: true,
            },
            GriffinLimPreset::TransientCrisp => Self {
                stft: StftConfig {
                    fft_size: 64,
                    hop_size: 16,
                    analysis_window: WindowConfig::vorbis(true),
                    synthesis_window: WindowConfig::vorbis(true),
                    enforce_cola: true,
                    cola_tolerance: DEFAULT_COLA_TOLERANCE,
                },
                algorithm: GriffinLimAlgorithm::FastMomentum,
                phase_init: PhaseInitMode::LinearRamp,
                iterations: 50,
                momentum: 0.90,
                convergence_threshold: 1.0e-3,
                early_stop: true,
                seed: 0x1357_9bdf_2468_ace1,
                sanitize_input: true,
                clamp_negative_magnitude: true,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IterationSnapshot {
    pub iteration: usize,
    pub spectral_convergence: f64,
    pub magnitude_rmse: f64,
    pub magnitude_snr_db: f64,
    pub phase_delta_rms: f64,
}

impl IterationSnapshot {
    pub fn zeroed() -> Self {
        Self {
            iteration: 0,
            spectral_convergence: 0.0,
            magnitude_rmse: 0.0,
            magnitude_snr_db: 0.0,
            phase_delta_rms: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReconstructionReport {
    pub frames: usize,
    pub bins: usize,
    pub signal_len: usize,
    pub iterations_run: usize,
    pub converged: bool,
    pub initial_spectral_convergence: f64,
    pub final_spectral_convergence: f64,
    pub final_magnitude_rmse: f64,
    pub final_magnitude_snr_db: f64,
    pub improvement_ratio: f64,
    pub cola_report: ColaReport,
    pub history_len: usize,
    pub history: [IterationSnapshot; MAX_HISTORY],
}

pub struct GriffinLimWorkspace {
    current_spec: [Complex; MAX_FRAMES * MAX_BINS],
    prev_projected: [Complex; MAX_FRAMES * MAX_BINS],
    reanalysis_spec: [Complex; MAX_FRAMES * MAX_BINS],
    mag_buf: [f64; MAX_FRAMES * MAX_BINS],
    signal_buf: [f64; MAX_SIGNAL_LEN],
    norm_buf: [f64; MAX_SIGNAL_LEN],
    fft_buf: [Complex; MAX_FFT_SIZE],
    real_buf: [f64; MAX_FFT_SIZE],
}

impl GriffinLimWorkspace {
    pub fn zeroed() -> Self {
        Self {
            current_spec: [Complex::zero(); MAX_FRAMES * MAX_BINS],
            prev_projected: [Complex::zero(); MAX_FRAMES * MAX_BINS],
            reanalysis_spec: [Complex::zero(); MAX_FRAMES * MAX_BINS],
            mag_buf: [0.0; MAX_FRAMES * MAX_BINS],
            signal_buf: [0.0; MAX_SIGNAL_LEN],
            norm_buf: [0.0; MAX_SIGNAL_LEN],
            fft_buf: [Complex::zero(); MAX_FFT_SIZE],
            real_buf: [0.0; MAX_FFT_SIZE],
        }
    }
}

pub fn expected_bin_count(fft_size: usize) -> Result<usize, GriffinLimError> {
    if fft_size < MIN_FFT_SIZE || fft_size > MAX_FFT_SIZE || !is_power_of_two(fft_size) {
        return Err(GriffinLimError::InvalidFftSize);
    }
    Ok(fft_size / 2 + 1)
}

pub fn compute_frame_count(
    signal_len: usize,
    fft_size: usize,
    hop_size: usize,
) -> Result<usize, GriffinLimError> {
    if fft_size < MIN_FFT_SIZE || fft_size > MAX_FFT_SIZE || !is_power_of_two(fft_size) {
        return Err(GriffinLimError::InvalidFftSize);
    }
    if hop_size == 0 || hop_size > fft_size {
        return Err(GriffinLimError::InvalidHopSize);
    }
    if signal_len == 0 {
        return Err(GriffinLimError::EmptyInput);
    }
    if signal_len > MAX_SIGNAL_LEN || signal_len < fft_size {
        return Err(GriffinLimError::InvalidSignalLength);
    }
    let frames = (signal_len - fft_size) / hop_size + 1;
    if frames == 0 || frames > MAX_FRAMES {
        return Err(GriffinLimError::InvalidFrameCount);
    }
    Ok(frames)
}

pub fn required_signal_len(
    num_frames: usize,
    fft_size: usize,
    hop_size: usize,
) -> Result<usize, GriffinLimError> {
    if fft_size < MIN_FFT_SIZE || fft_size > MAX_FFT_SIZE || !is_power_of_two(fft_size) {
        return Err(GriffinLimError::InvalidFftSize);
    }
    if hop_size == 0 || hop_size > fft_size {
        return Err(GriffinLimError::InvalidHopSize);
    }
    if num_frames == 0 || num_frames > MAX_FRAMES {
        return Err(GriffinLimError::InvalidFrameCount);
    }
    let len = fft_size + (num_frames - 1) * hop_size;
    if len > MAX_SIGNAL_LEN {
        return Err(GriffinLimError::InvalidSignalLength);
    }
    Ok(len)
}

pub struct GriffinLimEngine {
    config: GriffinLimConfig,
    analysis_window: [f64; MAX_FFT_SIZE],
    synthesis_window: [f64; MAX_FFT_SIZE],
    cola_report: ColaReport,
}

impl GriffinLimEngine {
    pub fn new(config: GriffinLimConfig) -> Result<Self, GriffinLimError> {
        let mut engine = Self {
            config,
            analysis_window: [0.0; MAX_FFT_SIZE],
            synthesis_window: [0.0; MAX_FFT_SIZE],
            cola_report: ColaReport {
                min_sum: 0.0,
                max_sum: 0.0,
                mean_sum: 0.0,
                ripple_ratio: 1.0,
                max_deviation_db: 0.0,
                is_cola: false,
            },
        };
        engine.reconfigure(config)?;
        Ok(engine)
    }

    pub fn reconfigure(&mut self, config: GriffinLimConfig) -> Result<(), GriffinLimError> {
        config.validate()?;
        let n = config.stft.fft_size;
        let mut ana = [0.0; MAX_FFT_SIZE];
        let mut syn = [0.0; MAX_FFT_SIZE];
        fill_window(config.stft.analysis_window, &mut ana[..n])?;
        fill_window(config.stft.synthesis_window, &mut syn[..n])?;
        let cola = evaluate_cola(
            &ana[..n],
            &syn[..n],
            config.stft.hop_size,
            config.stft.cola_tolerance,
        )?;
        if config.stft.enforce_cola && !cola.is_cola {
            return Err(GriffinLimError::ColaViolation);
        }
        self.config = config;
        self.analysis_window = ana;
        self.synthesis_window = syn;
        self.cola_report = cola;
        Ok(())
    }

    pub fn config(&self) -> &GriffinLimConfig {
        &self.config
    }

    pub fn cola_report(&self) -> ColaReport {
        self.cola_report
    }

    pub fn analysis_window(&self) -> &[f64] {
        &self.analysis_window[..self.config.stft.fft_size]
    }

    pub fn synthesis_window(&self) -> &[f64] {
        &self.synthesis_window[..self.config.stft.fft_size]
    }

    pub fn analyze_stft(
        &self,
        signal: &[f64],
        workspace: &mut GriffinLimWorkspace,
        out_bins: &mut [Complex],
        out_magnitudes: &mut [f64],
    ) -> Result<usize, GriffinLimError> {
        let n = self.config.stft.fft_size;
        let hop = self.config.stft.hop_size;
        let bins = n / 2 + 1;
        let num_frames = compute_frame_count(signal.len(), n, hop)?;
        let total = num_frames * bins;
        if out_bins.len() < total || out_magnitudes.len() < total {
            return Err(GriffinLimError::BufferTooSmall);
        }

        let mut f = 0;
        while f < num_frames {
            let start = f * hop;
            let mut i = 0;
            while i < n {
                workspace.real_buf[i] = sanitize_f64(signal[start + i]) * self.analysis_window[i];
                i += 1;
            }
            let base = f * bins;
            forward_real_fft(
                &workspace.real_buf[..n],
                &mut workspace.fft_buf[..n],
                &mut out_bins[base..base + bins],
            )?;
            let mut b = 0;
            while b < bins {
                out_magnitudes[base + b] = out_bins[base + b].magnitude();
                b += 1;
            }
            f += 1;
        }
        Ok(num_frames)
    }

    pub fn synthesize_ola(
        &self,
        spectrum: &[Complex],
        num_frames: usize,
        workspace: &mut GriffinLimWorkspace,
        out_signal: &mut [f64],
    ) -> Result<usize, GriffinLimError> {
        let n = self.config.stft.fft_size;
        let hop = self.config.stft.hop_size;
        let bins = n / 2 + 1;
        let sig_len = required_signal_len(num_frames, n, hop)?;
        let total = num_frames * bins;
        if spectrum.len() < total || out_signal.len() < sig_len {
            return Err(GriffinLimError::BufferTooSmall);
        }

        self.synthesize_ola_internal(
            &spectrum[..total],
            num_frames,
            sig_len,
            &mut workspace.real_buf[..n],
            &mut workspace.fft_buf[..n],
            &mut workspace.norm_buf[..sig_len],
            &mut out_signal[..sig_len],
        )?;
        Ok(sig_len)
    }

    fn analyze_internal(
        &self,
        signal: &[f64],
        num_frames: usize,
        real_buf: &mut [f64],
        fft_buf: &mut [Complex],
        out_bins: &mut [Complex],
    ) -> Result<(), GriffinLimError> {
        let n = self.config.stft.fft_size;
        let hop = self.config.stft.hop_size;
        let bins = n / 2 + 1;
        let mut f = 0;
        while f < num_frames {
            let start = f * hop;
            let mut i = 0;
            while i < n {
                real_buf[i] = sanitize_f64(signal[start + i]) * self.analysis_window[i];
                i += 1;
            }
            let base = f * bins;
            forward_real_fft(&real_buf[..n], fft_buf, &mut out_bins[base..base + bins])?;
            f += 1;
        }
        Ok(())
    }

    fn synthesize_ola_internal(
        &self,
        spectrum: &[Complex],
        num_frames: usize,
        sig_len: usize,
        real_buf: &mut [f64],
        fft_buf: &mut [Complex],
        norm_buf: &mut [f64],
        out_signal: &mut [f64],
    ) -> Result<(), GriffinLimError> {
        let n = self.config.stft.fft_size;
        let hop = self.config.stft.hop_size;
        let bins = n / 2 + 1;

        let mut s = 0;
        while s < sig_len {
            out_signal[s] = 0.0;
            norm_buf[s] = 0.0;
            s += 1;
        }

        let mut f = 0;
        while f < num_frames {
            let base = f * bins;
            inverse_real_fft(&spectrum[base..base + bins], fft_buf, &mut real_buf[..n])?;
            let start = f * hop;
            let mut i = 0;
            while i < n {
                let sw = self.synthesis_window[i];
                let aw = self.analysis_window[i];
                out_signal[start + i] += real_buf[i] * sw;
                norm_buf[start + i] += aw * sw;
                i += 1;
            }
            f += 1;
        }

        let mut idx = 0;
        while idx < sig_len {
            let w_sum = norm_buf[idx];
            if w_sum > EPS {
                out_signal[idx] = sanitize_f64(out_signal[idx] / w_sum);
            } else {
                out_signal[idx] = 0.0;
            }
            idx += 1;
        }
        Ok(())
    }

    pub fn reconstruct_from_magnitude(
        &self,
        target_magnitudes: &[f64],
        num_frames: usize,
        warm_phase_bins: Option<&[Complex]>,
        workspace: &mut GriffinLimWorkspace,
        out_signal: &mut [f64],
        mut out_spectrum: Option<&mut [Complex]>,
    ) -> Result<ReconstructionReport, GriffinLimError> {
        let n = self.config.stft.fft_size;
        let hop = self.config.stft.hop_size;
        let bins = n / 2 + 1;
        let sig_len = required_signal_len(num_frames, n, hop)?;
        let total = num_frames * bins;

        if target_magnitudes.is_empty() {
            return Err(GriffinLimError::EmptyInput);
        }
        if target_magnitudes.len() != total {
            return Err(GriffinLimError::InvalidMagnitudeShape);
        }
        if out_signal.len() < sig_len {
            return Err(GriffinLimError::BufferTooSmall);
        }
        if let Some(ref spec_out) = out_spectrum
            && spec_out.len() < total
        {
            return Err(GriffinLimError::BufferTooSmall);
        }

        let mut i = 0;
        let mut target_energy = 0.0;
        while i < total {
            let raw = target_magnitudes[i];
            if !raw.is_finite() {
                if self.config.sanitize_input {
                    workspace.mag_buf[i] = 0.0;
                    i += 1;
                    continue;
                }
                return Err(GriffinLimError::NonFiniteMagnitude);
            }
            if raw < 0.0 {
                if self.config.clamp_negative_magnitude {
                    workspace.mag_buf[i] = 0.0;
                    i += 1;
                    continue;
                }
                return Err(GriffinLimError::NegativeMagnitude);
            }
            workspace.mag_buf[i] = raw;
            target_energy += raw * raw;
            i += 1;
        }
        let target_norm = sqrt_f64(target_energy);

        match self.config.phase_init {
            PhaseInitMode::Zero => {
                let mut k = 0;
                while k < total {
                    let c = Complex::new(workspace.mag_buf[k], 0.0);
                    workspace.current_spec[k] = c;
                    workspace.prev_projected[k] = c;
                    k += 1;
                }
            }
            PhaseInitMode::RandomUniform => {
                let mut rng = XorShift64::new(self.config.seed)?;
                let mut k = 0;
                while k < total {
                    let frame_idx = k / bins;
                    let bin_idx = k % bins;
                    let phase = if bin_idx == 0 || bin_idx == bins - 1 {
                        if rng.next_unit() < 0.5 { 0.0 } else { PI }
                    } else {
                        let _ = frame_idx;
                        rng.next_phase()
                    };
                    let c = Complex::from_polar(workspace.mag_buf[k], phase);
                    workspace.current_spec[k] = c;
                    workspace.prev_projected[k] = c;
                    k += 1;
                }
            }
            PhaseInitMode::LinearRamp => {
                let mut f = 0;
                while f < num_frames {
                    let base = f * bins;
                    let mut b = 0;
                    while b < bins {
                        let phase = if b == 0 || b == bins - 1 {
                            0.0
                        } else {
                            let step = TAU * (b as f64) * (hop as f64) / (n as f64);
                            wrap_pi(step * (f as f64))
                        };
                        let c = Complex::from_polar(workspace.mag_buf[base + b], phase);
                        workspace.current_spec[base + b] = c;
                        workspace.prev_projected[base + b] = c;
                        b += 1;
                    }
                    f += 1;
                }
            }
            PhaseInitMode::WarmStart => {
                if let Some(warm) = warm_phase_bins {
                    if warm.len() < total {
                        return Err(GriffinLimError::BufferTooSmall);
                    }
                    let mut k = 0;
                    while k < total {
                        let c = warm[k].sanitize().project_magnitude(workspace.mag_buf[k]);
                        workspace.current_spec[k] = c;
                        workspace.prev_projected[k] = c;
                        k += 1;
                    }
                } else {
                    let mut k = 0;
                    while k < total {
                        let c = Complex::new(workspace.mag_buf[k], 0.0);
                        workspace.current_spec[k] = c;
                        workspace.prev_projected[k] = c;
                        k += 1;
                    }
                }
            }
        }

        let mut history = [IterationSnapshot::zeroed(); MAX_HISTORY];
        let mut history_len = 0;
        let history_stride = if self.config.iterations <= MAX_HISTORY {
            1
        } else {
            self.config.iterations.div_ceil(MAX_HISTORY)
        };

        let mut initial_sc = 0.0;
        let mut final_sc = 0.0;
        let mut final_rmse = 0.0;
        let mut final_snr = 0.0;
        let mut iterations_run = 0;
        let mut converged = false;

        let alpha = match self.config.algorithm {
            GriffinLimAlgorithm::Standard => 0.0,
            GriffinLimAlgorithm::FastMomentum => self.config.momentum,
        };

        let mut iter = 0;
        while iter < self.config.iterations {
            iterations_run = iter + 1;

            self.synthesize_ola_internal(
                &workspace.current_spec[..total],
                num_frames,
                sig_len,
                &mut workspace.real_buf[..n],
                &mut workspace.fft_buf[..n],
                &mut workspace.norm_buf[..sig_len],
                &mut workspace.signal_buf[..sig_len],
            )?;

            self.analyze_internal(
                &workspace.signal_buf[..sig_len],
                num_frames,
                &mut workspace.real_buf[..n],
                &mut workspace.fft_buf[..n],
                &mut workspace.reanalysis_spec[..total],
            )?;

            let mut err_sq_sum = 0.0;
            let mut phase_delta_sq = 0.0;
            let mut k = 0;
            while k < total {
                let re_bin = workspace.reanalysis_spec[k];
                let est_mag = re_bin.magnitude();
                let tgt_mag = workspace.mag_buf[k];
                let diff = est_mag - tgt_mag;
                err_sq_sum += diff * diff;

                let dphi = wrap_pi(re_bin.phase() - workspace.current_spec[k].phase());
                phase_delta_sq += dphi * dphi;

                let projected = re_bin.project_magnitude(tgt_mag);
                let next_bin = if alpha > 0.0 && iter > 0 {
                    let prev_p = workspace.prev_projected[k];
                    let momentum_step = projected.sub(prev_p).scale(alpha);
                    projected.add(momentum_step).sanitize()
                } else {
                    projected.sanitize()
                };
                workspace.prev_projected[k] = projected;
                workspace.current_spec[k] = next_bin;
                k += 1;
            }

            let err_norm = sqrt_f64(err_sq_sum);
            let sc = if target_norm > EPS {
                err_norm / target_norm
            } else {
                0.0
            };
            let rmse = sqrt_f64(err_sq_sum / (total as f64));
            let snr_db = if err_norm > EPS && target_norm > EPS {
                db_from_ratio(target_norm / err_norm)
            } else if err_norm <= EPS {
                120.0
            } else {
                0.0
            };
            let phase_delta_rms = sqrt_f64(phase_delta_sq / (total as f64));

            if iter == 0 {
                initial_sc = sc;
            }
            final_sc = sc;
            final_rmse = rmse;
            final_snr = snr_db;

            if (iter % history_stride == 0 || iter + 1 == self.config.iterations)
                && history_len < MAX_HISTORY
            {
                history[history_len] = IterationSnapshot {
                    iteration: iterations_run,
                    spectral_convergence: sc,
                    magnitude_rmse: rmse,
                    magnitude_snr_db: snr_db,
                    phase_delta_rms,
                };
                history_len += 1;
            }

            if sc <= self.config.convergence_threshold {
                converged = true;
                if self.config.early_stop {
                    break;
                }
            }
            iter += 1;
        }

        let mut k = 0;
        while k < total {
            workspace.current_spec[k] = workspace.prev_projected[k];
            k += 1;
        }

        self.synthesize_ola_internal(
            &workspace.current_spec[..total],
            num_frames,
            sig_len,
            &mut workspace.real_buf[..n],
            &mut workspace.fft_buf[..n],
            &mut workspace.norm_buf[..sig_len],
            &mut out_signal[..sig_len],
        )?;

        if let Some(spec_out) = out_spectrum.as_deref_mut() {
            let mut idx = 0;
            while idx < total {
                spec_out[idx] = workspace.current_spec[idx];
                idx += 1;
            }
        }

        let improvement_ratio = if initial_sc > EPS {
            (initial_sc - final_sc) / initial_sc
        } else {
            0.0
        };

        Ok(ReconstructionReport {
            frames: num_frames,
            bins,
            signal_len: sig_len,
            iterations_run,
            converged,
            initial_spectral_convergence: initial_sc,
            final_spectral_convergence: final_sc,
            final_magnitude_rmse: final_rmse,
            final_magnitude_snr_db: final_snr,
            improvement_ratio,
            cola_report: self.cola_report,
            history_len,
            history,
        })
    }

    pub fn reconstruct_stereo(
        &self,
        left_magnitudes: &[f64],
        right_magnitudes: &[f64],
        num_frames: usize,
        workspace: &mut GriffinLimWorkspace,
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<(ReconstructionReport, ReconstructionReport), GriffinLimError> {
        let left_report = self.reconstruct_from_magnitude(
            left_magnitudes,
            num_frames,
            None,
            workspace,
            out_left,
            None,
        )?;
        let right_report = self.reconstruct_from_magnitude(
            right_magnitudes,
            num_frames,
            None,
            workspace,
            out_right,
            None,
        )?;
        Ok((left_report, right_report))
    }
}
