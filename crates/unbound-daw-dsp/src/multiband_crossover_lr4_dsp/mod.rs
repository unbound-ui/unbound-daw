#![forbid(unsafe_code)]

use core::error::Error;
use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, LN_2, PI, SQRT_2, TAU};
use core::fmt;

const MAX_BANDS: usize = 4;
const MAX_CROSSOVERS: usize = 3;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 20.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_SPLIT_RATIO: f64 = 1.05;
const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const DEFAULT_SMOOTHING_MS: f64 = 15.0;
const DEFAULT_TWO_BAND_HZ: [f64; MAX_CROSSOVERS] = [1_000.0, 4_000.0, 8_000.0];
const DEFAULT_THREE_BAND_HZ: [f64; MAX_CROSSOVERS] = [250.0, 3_500.0, 8_000.0];
const DEFAULT_FOUR_BAND_HZ: [f64; MAX_CROSSOVERS] = [160.0, 1_000.0, 5_000.0];
const SMOOTH_SETTLE_EPS_HZ: f64 = 1e-4;
const COEFF_UPDATE_THRESHOLD_HZ: f64 = 1e-5;
const DENORMAL_THRESHOLD: f64 = 1e-24;
const MIN_NORM_FREQ: f64 = 1e-5;
const MAX_NORM_FREQ: f64 = 0.49;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossoverBandCount {
    Two = 2,
    Three = 3,
    Four = 4,
}

impl CrossoverBandCount {
    pub const fn as_usize(self) -> usize {
        self as usize
    }

    pub const fn crossover_count(self) -> usize {
        self.as_usize() - 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossoverError {
    InvalidSampleRate,
    NonFiniteFrequency,
    FrequencyOutOfRange,
    FrequenciesNotAscending,
    InvalidSmoothingTime,
    BufferLengthMismatch,
    BandOutputMissing,
    InvalidBandIndex,
}

impl CrossoverError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::NonFiniteFrequency => "分频频率无效：存在非有限数值",
            Self::FrequencyOutOfRange => {
                "分频频率超出允许范围：必须位于 20 Hz 至采样率的 0.45 倍之间"
            }
            Self::FrequenciesNotAscending => {
                "分频频率顺序无效：相邻分频点必须严格递增并保留最小间距"
            }
            Self::InvalidSmoothingTime => "平滑时间无效：必须为有限值且位于 0 ms 至 500 ms 之间",
            Self::BufferLengthMismatch => "缓冲长度不匹配：输入与各活动频段输出缓冲长度必须一致",
            Self::BandOutputMissing => "频段输出缓冲数量不足：无法容纳全部活动频段",
            Self::InvalidBandIndex => "频段索引无效：超出当前配置的活动频段范围",
        }
    }
}

impl fmt::Display for CrossoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for CrossoverError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverConfig {
    pub sample_rate: f64,
    pub band_count: CrossoverBandCount,
    pub crossovers_hz: [f64; MAX_CROSSOVERS],
    pub smoothing_ms: f64,
}

impl CrossoverConfig {
    pub fn new(
        sample_rate: f64,
        band_count: CrossoverBandCount,
        crossovers_hz: [f64; MAX_CROSSOVERS],
        smoothing_ms: f64,
    ) -> Result<Self, CrossoverError> {
        let config = Self {
            sample_rate,
            band_count,
            crossovers_hz,
            smoothing_ms,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn default_for(
        sample_rate: f64,
        band_count: CrossoverBandCount,
    ) -> Result<Self, CrossoverError> {
        let raw = match band_count {
            CrossoverBandCount::Two => DEFAULT_TWO_BAND_HZ,
            CrossoverBandCount::Three => DEFAULT_THREE_BAND_HZ,
            CrossoverBandCount::Four => DEFAULT_FOUR_BAND_HZ,
        };
        Self::new(sample_rate, band_count, raw, DEFAULT_SMOOTHING_MS)
    }

    pub fn validate(&self) -> Result<(), CrossoverError> {
        validate_sample_rate(self.sample_rate)?;
        validate_smoothing_ms(self.smoothing_ms)?;
        validate_crossovers(self.sample_rate, self.band_count, self.crossovers_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverTelemetry {
    pub active_bands: usize,
    pub sample_rate: f64,
    pub current_crossovers_hz: [f64; MAX_CROSSOVERS],
    pub target_crossovers_hz: [f64; MAX_CROSSOVERS],
    pub is_smoothing: bool,
    pub sanitized_samples: u64,
    pub flushed_denormals: u64,
    pub max_summation_error: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SummationCheck {
    pub max_abs_error: f64,
    pub rms_error: f64,
    pub peak_input: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, Copy)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    fn add(self, other: Self) -> Self {
        Self::new(self.re + other.re, self.im + other.im)
    }

    fn mul(self, other: Self) -> Self {
        Self::new(
            self.re * other.re - self.im * other.im,
            self.re * other.im + self.im * other.re,
        )
    }

    fn div(self, other: Self) -> Self {
        let denom = other.re * other.re + other.im * other.im;
        if denom <= 0.0 || !denom.is_finite() {
            return Self::new(0.0, 0.0);
        }
        Self::new(
            (self.re * other.re + self.im * other.im) / denom,
            (self.im * other.re - self.re * other.im) / denom,
        )
    }

    fn mag(self) -> f64 {
        sqrt_f64(self.re * self.re + self.im * self.im)
    }
}

fn sin_cos_reduced(x: f64) -> (f64, f64) {
    let x2 = x * x;
    let s = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5_040.0
                        + x2 * (1.0 / 362_880.0
                            + x2 * (-1.0 / 39_916_800.0 + x2 / 6_227_020_800.0))))));
    let c = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0 + x2 * (-1.0 / 3_628_800.0 + x2 / 479_001_600.0)))));
    (s, c)
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut a = angle;
    let turns = (a / TAU) as i64;
    a -= (turns as f64) * TAU;
    if a < 0.0 {
        a += TAU;
    }
    let mut neg_sin = false;
    let mut neg_cos = false;
    if a >= PI {
        a -= PI;
        neg_sin = true;
        neg_cos = true;
    }
    if a > FRAC_PI_2 {
        a = PI - a;
        neg_cos = !neg_cos;
    }
    let (s, c) = if a > FRAC_PI_4 {
        let (st, ct) = sin_cos_reduced(FRAC_PI_2 - a);
        (ct, st)
    } else {
        sin_cos_reduced(a)
    };
    let s_out = if neg_sin { -s } else { s };
    let c_out = if neg_cos { -c } else { c };
    (s_out, c_out)
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::MAX;
    }
    let kf = (x / LN_2) as i32;
    let mut k = kf;
    let mut r = x - (k as f64) * LN_2;
    if r > 0.5 * LN_2 {
        r -= LN_2;
        k += 1;
    } else if r < -0.5 * LN_2 {
        r += LN_2;
        k -= 1;
    }
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let mut scale = 1.0;
    if k >= 0 {
        let mut i = 0;
        while i < k {
            scale *= 2.0;
            i += 1;
        }
    } else {
        let mut i = 0;
        while i < -k {
            scale *= 0.5;
            i += 1;
        }
    }
    sum * scale
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut m = x;
    let mut scale = 1.0;
    while m >= 4.0 {
        m *= 0.25;
        scale *= 2.0;
    }
    while m < 0.25 {
        m *= 4.0;
        scale *= 0.5;
    }
    let mut guess = 0.5 * (m + 1.0);
    let mut i = 0;
    while i < 12 {
        let next = 0.5 * (guess + m / guess);
        if (next - guess).abs() <= next * 1e-15 {
            return next * scale;
        }
        guess = next;
        i += 1;
    }
    guess * scale
}

fn validate_sample_rate(sample_rate: f64) -> Result<(), CrossoverError> {
    if !sample_rate.is_finite()
        || sample_rate < MIN_SAMPLE_RATE_HZ
        || sample_rate > MAX_SAMPLE_RATE_HZ
    {
        return Err(CrossoverError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_smoothing_ms(smoothing_ms: f64) -> Result<(), CrossoverError> {
    if !smoothing_ms.is_finite()
        || smoothing_ms < MIN_SMOOTHING_MS
        || smoothing_ms > MAX_SMOOTHING_MS
    {
        return Err(CrossoverError::InvalidSmoothingTime);
    }
    Ok(())
}

fn validate_crossovers(
    sample_rate: f64,
    band_count: CrossoverBandCount,
    crossovers_hz: [f64; MAX_CROSSOVERS],
) -> Result<(), CrossoverError> {
    let active = band_count.crossover_count();
    let max_hz = sample_rate * MAX_NYQUIST_RATIO;
    let mut i = 0;
    while i < active {
        let freq = crossovers_hz[i];
        if !freq.is_finite() {
            return Err(CrossoverError::NonFiniteFrequency);
        }
        if freq < MIN_CROSSOVER_HZ || freq > max_hz {
            return Err(CrossoverError::FrequencyOutOfRange);
        }
        if i > 0 {
            let prev = crossovers_hz[i - 1];
            if freq <= prev || freq < prev * MIN_SPLIT_RATIO {
                return Err(CrossoverError::FrequenciesNotAscending);
            }
        }
        i += 1;
    }
    Ok(())
}

fn compute_smoothing_alpha(smoothing_ms: f64, sample_rate: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = (smoothing_ms * 0.001) * sample_rate;
    if tau_samples <= 1.0 {
        return 1.0;
    }
    (1.0 - exp_f64(-1.0 / tau_samples)).clamp(0.0, 1.0)
}

#[inline]
fn flush_value(value: f64, counter: &mut u64) -> f64 {
    if !value.is_finite() {
        *counter = counter.saturating_add(1);
        return 0.0;
    }
    if value != 0.0 && value.abs() < DENORMAL_THRESHOLD {
        *counter = counter.saturating_add(1);
        return 0.0;
    }
    value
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
    fn lowpass_butterworth(fc: f64, sample_rate: f64) -> Self {
        let w0 = TAU * (fc / sample_rate).clamp(MIN_NORM_FREQ, MAX_NORM_FREQ);
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / SQRT_2;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = (1.0 - cos_w0) * 0.5 * inv_a0;
        let b1 = (1.0 - cos_w0) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self { b0, b1, b2, a1, a2 }
    }

    fn highpass_butterworth(fc: f64, sample_rate: f64) -> Self {
        let w0 = TAU * (fc / sample_rate).clamp(MIN_NORM_FREQ, MAX_NORM_FREQ);
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / SQRT_2;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = (1.0 + cos_w0) * 0.5 * inv_a0;
        let b1 = -(1.0 + cos_w0) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self { b0, b1, b2, a1, a2 }
    }

    fn allpass_lr4(fc: f64, sample_rate: f64) -> Self {
        let w0 = TAU * (fc / sample_rate).clamp(MIN_NORM_FREQ, MAX_NORM_FREQ);
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / SQRT_2;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = (1.0 - alpha) * inv_a0;
        let b1 = (-2.0 * cos_w0) * inv_a0;
        let b2 = (1.0 + alpha) * inv_a0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self { b0, b1, b2, a1, a2 }
    }

    fn eval_freq(self, omega: f64) -> Complex {
        let (sin1, cos1) = sin_cos_f64(omega);
        let (sin2, cos2) = sin_cos_f64(2.0 * omega);
        let z1 = Complex::new(cos1, -sin1);
        let z2 = Complex::new(cos2, -sin2);
        let num = Complex::new(self.b0, 0.0)
            .add(Complex::new(self.b1, 0.0).mul(z1))
            .add(Complex::new(self.b2, 0.0).mul(z2));
        let den = Complex::new(1.0, 0.0)
            .add(Complex::new(self.a1, 0.0).mul(z1))
            .add(Complex::new(self.a2, 0.0).mul(z2));
        num.div(den)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, input: f64, coeffs: BiquadCoeffs, denormals: &mut u64) -> f64 {
        let out = flush_value(coeffs.b0 * input + self.z1, denormals);
        self.z1 = flush_value(coeffs.b1 * input - coeffs.a1 * out + self.z2, denormals);
        self.z2 = flush_value(coeffs.b2 * input - coeffs.a2 * out, denormals);
        out
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4Stage {
    coeffs: BiquadCoeffs,
    s1: BiquadState,
    s2: BiquadState,
}

impl Lr4Stage {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            s1: BiquadState::default(),
            s2: BiquadState::default(),
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    #[inline]
    fn process(&mut self, input: f64, denormals: &mut u64) -> f64 {
        let mid = self.s1.process(input, self.coeffs, denormals);
        self.s2.process(mid, self.coeffs, denormals)
    }

    fn eval_freq(&self, omega: f64) -> Complex {
        let h = self.coeffs.eval_freq(omega);
        h.mul(h)
    }

    fn reset(&mut self) {
        self.s1.reset();
        self.s2.reset();
    }
}

#[derive(Debug, Clone, Copy)]
struct AllpassStage {
    coeffs: BiquadCoeffs,
    state: BiquadState,
}

impl AllpassStage {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            state: BiquadState::default(),
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    #[inline]
    fn process(&mut self, input: f64, denormals: &mut u64) -> f64 {
        self.state.process(input, self.coeffs, denormals)
    }

    fn eval_freq(&self, omega: f64) -> Complex {
        self.coeffs.eval_freq(omega)
    }

    fn reset(&mut self) {
        self.state.reset();
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Lr4MultibandCrossover {
    sample_rate: f64,
    band_count: CrossoverBandCount,
    current_hz: [f64; MAX_CROSSOVERS],
    target_hz: [f64; MAX_CROSSOVERS],
    last_coeff_hz: [f64; MAX_CROSSOVERS],
    smoothing_ms: f64,
    smooth_alpha: f64,
    lp_mid: Lr4Stage,
    hp_mid: Lr4Stage,
    lp_low: Lr4Stage,
    hp_low: Lr4Stage,
    lp_high: Lr4Stage,
    hp_high: Lr4Stage,
    ap_b0_high: AllpassStage,
    ap_b1_high: AllpassStage,
    ap_b2_low: AllpassStage,
    ap_b3_low: AllpassStage,
    ap_three_low: AllpassStage,
    sanitized_samples: u64,
    flushed_denormals: u64,
    max_summation_error: f64,
}

impl Lr4MultibandCrossover {
    pub fn new(config: CrossoverConfig) -> Result<Self, CrossoverError> {
        config.validate()?;
        let sr = config.sample_rate;
        let hz = config.crossovers_hz;
        let smooth_alpha = compute_smoothing_alpha(config.smoothing_ms, sr);
        let mut instance = Self {
            sample_rate: sr,
            band_count: config.band_count,
            current_hz: hz,
            target_hz: hz,
            last_coeff_hz: hz,
            smoothing_ms: config.smoothing_ms,
            smooth_alpha,
            lp_mid: Lr4Stage::new(BiquadCoeffs::lowpass_butterworth(hz[1], sr)),
            hp_mid: Lr4Stage::new(BiquadCoeffs::highpass_butterworth(hz[1], sr)),
            lp_low: Lr4Stage::new(BiquadCoeffs::lowpass_butterworth(hz[0], sr)),
            hp_low: Lr4Stage::new(BiquadCoeffs::highpass_butterworth(hz[0], sr)),
            lp_high: Lr4Stage::new(BiquadCoeffs::lowpass_butterworth(hz[2], sr)),
            hp_high: Lr4Stage::new(BiquadCoeffs::highpass_butterworth(hz[2], sr)),
            ap_b0_high: AllpassStage::new(BiquadCoeffs::allpass_lr4(hz[2], sr)),
            ap_b1_high: AllpassStage::new(BiquadCoeffs::allpass_lr4(hz[2], sr)),
            ap_b2_low: AllpassStage::new(BiquadCoeffs::allpass_lr4(hz[0], sr)),
            ap_b3_low: AllpassStage::new(BiquadCoeffs::allpass_lr4(hz[0], sr)),
            ap_three_low: AllpassStage::new(BiquadCoeffs::allpass_lr4(hz[1], sr)),
            sanitized_samples: 0,
            flushed_denormals: 0,
            max_summation_error: 0.0,
        };
        instance.recompute_coeffs(hz);
        Ok(instance)
    }

    pub fn with_defaults(
        sample_rate: f64,
        band_count: CrossoverBandCount,
    ) -> Result<Self, CrossoverError> {
        let config = CrossoverConfig::default_for(sample_rate, band_count)?;
        Self::new(config)
    }

    pub fn reset(&mut self) {
        self.lp_mid.reset();
        self.hp_mid.reset();
        self.lp_low.reset();
        self.hp_low.reset();
        self.lp_high.reset();
        self.hp_high.reset();
        self.ap_b0_high.reset();
        self.ap_b1_high.reset();
        self.ap_b2_low.reset();
        self.ap_b3_low.reset();
        self.ap_three_low.reset();
    }

    pub fn reset_counters(&mut self) {
        self.sanitized_samples = 0;
        self.flushed_denormals = 0;
        self.max_summation_error = 0.0;
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) -> Result<(), CrossoverError> {
        validate_sample_rate(sample_rate)?;
        validate_crossovers(sample_rate, self.band_count, self.target_hz)?;
        self.sample_rate = sample_rate;
        self.smooth_alpha = compute_smoothing_alpha(self.smoothing_ms, sample_rate);
        self.recompute_coeffs(self.current_hz);
        Ok(())
    }

    pub fn set_band_count(
        &mut self,
        band_count: CrossoverBandCount,
        crossovers_hz: [f64; MAX_CROSSOVERS],
    ) -> Result<(), CrossoverError> {
        validate_crossovers(self.sample_rate, band_count, crossovers_hz)?;
        self.band_count = band_count;
        self.target_hz = crossovers_hz;
        self.current_hz = crossovers_hz;
        self.recompute_coeffs(crossovers_hz);
        self.reset();
        Ok(())
    }

    pub fn set_crossovers_hz(
        &mut self,
        crossovers_hz: [f64; MAX_CROSSOVERS],
    ) -> Result<(), CrossoverError> {
        validate_crossovers(self.sample_rate, self.band_count, crossovers_hz)?;
        self.target_hz = crossovers_hz;
        if self.smooth_alpha >= 1.0 {
            self.current_hz = crossovers_hz;
            self.recompute_coeffs(crossovers_hz);
        }
        Ok(())
    }

    pub fn set_crossovers_immediate(
        &mut self,
        crossovers_hz: [f64; MAX_CROSSOVERS],
    ) -> Result<(), CrossoverError> {
        validate_crossovers(self.sample_rate, self.band_count, crossovers_hz)?;
        self.target_hz = crossovers_hz;
        self.current_hz = crossovers_hz;
        self.recompute_coeffs(crossovers_hz);
        Ok(())
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), CrossoverError> {
        validate_smoothing_ms(smoothing_ms)?;
        self.smoothing_ms = smoothing_ms;
        self.smooth_alpha = compute_smoothing_alpha(smoothing_ms, self.sample_rate);
        Ok(())
    }

    pub const fn band_count(&self) -> CrossoverBandCount {
        self.band_count
    }

    pub const fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    pub const fn current_crossovers_hz(&self) -> [f64; MAX_CROSSOVERS] {
        self.current_hz
    }

    pub const fn target_crossovers_hz(&self) -> [f64; MAX_CROSSOVERS] {
        self.target_hz
    }

    pub fn is_smoothing(&self) -> bool {
        let active = self.band_count.crossover_count();
        let mut i = 0;
        while i < active {
            if (self.target_hz[i] - self.current_hz[i]).abs() > SMOOTH_SETTLE_EPS_HZ {
                return true;
            }
            i += 1;
        }
        false
    }

    pub fn telemetry(&self) -> CrossoverTelemetry {
        CrossoverTelemetry {
            active_bands: self.band_count.as_usize(),
            sample_rate: self.sample_rate,
            current_crossovers_hz: self.current_hz,
            target_crossovers_hz: self.target_hz,
            is_smoothing: self.is_smoothing(),
            sanitized_samples: self.sanitized_samples,
            flushed_denormals: self.flushed_denormals,
            max_summation_error: self.max_summation_error,
        }
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> [f64; MAX_BANDS] {
        self.step_smoothing();
        let clean = self.sanitize_input(input);
        match self.band_count {
            CrossoverBandCount::Two => {
                let b0 = self.lp_low.process(clean, &mut self.flushed_denormals);
                let b1 = self.hp_low.process(clean, &mut self.flushed_denormals);
                [b0, b1, 0.0, 0.0]
            }
            CrossoverBandCount::Three => {
                let low_raw = self.lp_low.process(clean, &mut self.flushed_denormals);
                let b0 = self
                    .ap_three_low
                    .process(low_raw, &mut self.flushed_denormals);
                let rest = self.hp_low.process(clean, &mut self.flushed_denormals);
                let b1 = self.lp_high.process(rest, &mut self.flushed_denormals);
                let b2 = self.hp_high.process(rest, &mut self.flushed_denormals);
                [b0, b1, b2, 0.0]
            }
            CrossoverBandCount::Four => {
                let low_half = self.lp_mid.process(clean, &mut self.flushed_denormals);
                let high_half = self.hp_mid.process(clean, &mut self.flushed_denormals);
                let raw_b0 = self.lp_low.process(low_half, &mut self.flushed_denormals);
                let raw_b1 = self.hp_low.process(low_half, &mut self.flushed_denormals);
                let raw_b2 = self.lp_high.process(high_half, &mut self.flushed_denormals);
                let raw_b3 = self.hp_high.process(high_half, &mut self.flushed_denormals);
                let b0 = self.ap_b0_high.process(raw_b0, &mut self.flushed_denormals);
                let b1 = self.ap_b1_high.process(raw_b1, &mut self.flushed_denormals);
                let b2 = self.ap_b2_low.process(raw_b2, &mut self.flushed_denormals);
                let b3 = self.ap_b3_low.process(raw_b3, &mut self.flushed_denormals);
                [b0, b1, b2, b3]
            }
        }
    }

    #[inline]
    pub fn process_sample_f32(&mut self, input: f32) -> [f32; MAX_BANDS] {
        let out = self.process_sample(f64::from(input));
        [out[0] as f32, out[1] as f32, out[2] as f32, out[3] as f32]
    }

    #[inline]
    pub fn process_sample_sum(&mut self, input: f64) -> f64 {
        let bands = self.process_sample(input);
        match self.band_count {
            CrossoverBandCount::Two => bands[0] + bands[1],
            CrossoverBandCount::Three => bands[0] + bands[1] + bands[2],
            CrossoverBandCount::Four => bands[0] + bands[1] + bands[2] + bands[3],
        }
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        bands: &mut [&mut [f64]],
    ) -> Result<(), CrossoverError> {
        let active = self.band_count.as_usize();
        if bands.len() < active {
            return Err(CrossoverError::BandOutputMissing);
        }
        let len = input.len();
        let mut b = 0;
        while b < active {
            if bands[b].len() != len {
                return Err(CrossoverError::BufferLengthMismatch);
            }
            b += 1;
        }
        let mut i = 0;
        while i < len {
            let out = self.process_sample(input[i]);
            let mut k = 0;
            while k < active {
                bands[k][i] = out[k];
                k += 1;
            }
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        input: &[f32],
        bands: &mut [&mut [f32]],
    ) -> Result<(), CrossoverError> {
        let active = self.band_count.as_usize();
        if bands.len() < active {
            return Err(CrossoverError::BandOutputMissing);
        }
        let len = input.len();
        let mut b = 0;
        while b < active {
            if bands[b].len() != len {
                return Err(CrossoverError::BufferLengthMismatch);
            }
            b += 1;
        }
        let mut i = 0;
        while i < len {
            let out = self.process_sample_f32(input[i]);
            let mut k = 0;
            while k < active {
                bands[k][i] = out[k];
                k += 1;
            }
            i += 1;
        }
        Ok(())
    }

    pub fn band_magnitude_at(
        &self,
        band_index: usize,
        freq_hz: f64,
    ) -> Result<f64, CrossoverError> {
        if band_index >= self.band_count.as_usize() {
            return Err(CrossoverError::InvalidBandIndex);
        }
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > self.sample_rate * 0.5 {
            return Err(CrossoverError::FrequencyOutOfRange);
        }
        let omega = TAU * freq_hz / self.sample_rate;
        let h = self.eval_band_complex(band_index, omega);
        Ok(h.mag())
    }

    pub fn sum_magnitude_at(&self, freq_hz: f64) -> Result<f64, CrossoverError> {
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > self.sample_rate * 0.5 {
            return Err(CrossoverError::FrequencyOutOfRange);
        }
        let omega = TAU * freq_hz / self.sample_rate;
        let active = self.band_count.as_usize();
        let mut total = Complex::new(0.0, 0.0);
        let mut b = 0;
        while b < active {
            total = total.add(self.eval_band_complex(b, omega));
            b += 1;
        }
        Ok(total.mag())
    }

    pub fn verify_impulse_summation(
        &mut self,
        num_samples: usize,
        tolerance: f64,
    ) -> SummationCheck {
        let mut test_xover = *self;
        test_xover.reset();
        let mut ref_ap = self.build_reference_allpass();
        let count = if num_samples == 0 { 1 } else { num_samples };
        let mut max_err = 0.0;
        let mut sq_sum = 0.0;
        let mut peak_in = 0.0;
        let mut i = 0;
        while i < count {
            let x: f64 = if i == 0 { 1.0 } else { 0.0 };
            if x.abs() > peak_in {
                peak_in = x.abs();
            }
            let sum_out = test_xover.process_sample_sum(x);
            let ref_out = ref_ap.process(x);
            let err = (sum_out - ref_out).abs();
            if err > max_err {
                max_err = err;
            }
            sq_sum += err * err;
            i += 1;
        }
        if max_err > self.max_summation_error {
            self.max_summation_error = max_err;
        }
        let rms = sqrt_f64(sq_sum / (count as f64));
        let tol = if tolerance.is_finite() && tolerance >= 0.0 {
            tolerance
        } else {
            0.0
        };
        SummationCheck {
            max_abs_error: max_err,
            rms_error: rms,
            peak_input: peak_in,
            passed: max_err <= tol,
        }
    }

    fn eval_band_complex(&self, band_index: usize, omega: f64) -> Complex {
        match self.band_count {
            CrossoverBandCount::Two => match band_index {
                0 => self.lp_low.eval_freq(omega),
                1 => self.hp_low.eval_freq(omega),
                _ => Complex::new(0.0, 0.0),
            },
            CrossoverBandCount::Three => match band_index {
                0 => self
                    .ap_three_low
                    .eval_freq(omega)
                    .mul(self.lp_low.eval_freq(omega)),
                1 => self
                    .lp_high
                    .eval_freq(omega)
                    .mul(self.hp_low.eval_freq(omega)),
                2 => self
                    .hp_high
                    .eval_freq(omega)
                    .mul(self.hp_low.eval_freq(omega)),
                _ => Complex::new(0.0, 0.0),
            },
            CrossoverBandCount::Four => match band_index {
                0 => self
                    .ap_b0_high
                    .eval_freq(omega)
                    .mul(self.lp_low.eval_freq(omega))
                    .mul(self.lp_mid.eval_freq(omega)),
                1 => self
                    .ap_b1_high
                    .eval_freq(omega)
                    .mul(self.hp_low.eval_freq(omega))
                    .mul(self.lp_mid.eval_freq(omega)),
                2 => self
                    .ap_b2_low
                    .eval_freq(omega)
                    .mul(self.lp_high.eval_freq(omega))
                    .mul(self.hp_mid.eval_freq(omega)),
                3 => self
                    .ap_b3_low
                    .eval_freq(omega)
                    .mul(self.hp_high.eval_freq(omega))
                    .mul(self.hp_mid.eval_freq(omega)),
                _ => Complex::new(0.0, 0.0),
            },
        }
    }

    fn build_reference_allpass(&self) -> ReferenceAllpassChain {
        let sr = self.sample_rate;
        let hz = self.current_hz;
        match self.band_count {
            CrossoverBandCount::Two => ReferenceAllpassChain {
                count: 1,
                stages: [
                    AllpassStage::new(BiquadCoeffs::allpass_lr4(hz[0], sr)),
                    AllpassStage::new(BiquadCoeffs::allpass_lr4(hz[0], sr)),
                    AllpassStage::new(BiquadCoeffs::allpass_lr4(hz[0], sr)),
                ],
                denormals: 0,
            },
            CrossoverBandCount::Three => ReferenceAllpassChain {
                count: 2,
                stages: [
                    AllpassStage::new(BiquadCoeffs::allpass_lr4(hz[0], sr)),
                    AllpassStage::new(BiquadCoeffs::allpass_lr4(hz[1], sr)),
                    AllpassStage::new(BiquadCoeffs::allpass_lr4(hz[1], sr)),
                ],
                denormals: 0,
            },
            CrossoverBandCount::Four => ReferenceAllpassChain {
                count: 3,
                stages: [
                    AllpassStage::new(BiquadCoeffs::allpass_lr4(hz[1], sr)),
                    AllpassStage::new(BiquadCoeffs::allpass_lr4(hz[0], sr)),
                    AllpassStage::new(BiquadCoeffs::allpass_lr4(hz[2], sr)),
                ],
                denormals: 0,
            },
        }
    }

    #[inline]
    fn sanitize_input(&mut self, input: f64) -> f64 {
        if !input.is_finite() {
            self.sanitized_samples = self.sanitized_samples.saturating_add(1);
            return 0.0;
        }
        if input != 0.0 && input.abs() < DENORMAL_THRESHOLD {
            self.flushed_denormals = self.flushed_denormals.saturating_add(1);
            return 0.0;
        }
        input
    }

    #[inline]
    fn step_smoothing(&mut self) {
        let active = self.band_count.crossover_count();
        let mut changed = false;
        let mut i = 0;
        while i < active {
            let diff = self.target_hz[i] - self.current_hz[i];
            if diff.abs() > SMOOTH_SETTLE_EPS_HZ {
                self.current_hz[i] += diff * self.smooth_alpha;
                if (self.current_hz[i] - self.last_coeff_hz[i]).abs() > COEFF_UPDATE_THRESHOLD_HZ {
                    changed = true;
                }
            } else if self.current_hz[i] != self.target_hz[i] {
                self.current_hz[i] = self.target_hz[i];
                changed = true;
            }
            i += 1;
        }
        if changed {
            self.recompute_coeffs(self.current_hz);
        }
    }

    fn recompute_coeffs(&mut self, hz: [f64; MAX_CROSSOVERS]) {
        let sr = self.sample_rate;
        match self.band_count {
            CrossoverBandCount::Two => {
                self.lp_low
                    .set_coeffs(BiquadCoeffs::lowpass_butterworth(hz[0], sr));
                self.hp_low
                    .set_coeffs(BiquadCoeffs::highpass_butterworth(hz[0], sr));
            }
            CrossoverBandCount::Three => {
                self.lp_low
                    .set_coeffs(BiquadCoeffs::lowpass_butterworth(hz[0], sr));
                self.hp_low
                    .set_coeffs(BiquadCoeffs::highpass_butterworth(hz[0], sr));
                self.lp_high
                    .set_coeffs(BiquadCoeffs::lowpass_butterworth(hz[1], sr));
                self.hp_high
                    .set_coeffs(BiquadCoeffs::highpass_butterworth(hz[1], sr));
                self.ap_three_low
                    .set_coeffs(BiquadCoeffs::allpass_lr4(hz[1], sr));
            }
            CrossoverBandCount::Four => {
                let ap_low = BiquadCoeffs::allpass_lr4(hz[0], sr);
                let ap_high = BiquadCoeffs::allpass_lr4(hz[2], sr);
                self.lp_mid
                    .set_coeffs(BiquadCoeffs::lowpass_butterworth(hz[1], sr));
                self.hp_mid
                    .set_coeffs(BiquadCoeffs::highpass_butterworth(hz[1], sr));
                self.lp_low
                    .set_coeffs(BiquadCoeffs::lowpass_butterworth(hz[0], sr));
                self.hp_low
                    .set_coeffs(BiquadCoeffs::highpass_butterworth(hz[0], sr));
                self.lp_high
                    .set_coeffs(BiquadCoeffs::lowpass_butterworth(hz[2], sr));
                self.hp_high
                    .set_coeffs(BiquadCoeffs::highpass_butterworth(hz[2], sr));
                self.ap_b0_high.set_coeffs(ap_high);
                self.ap_b1_high.set_coeffs(ap_high);
                self.ap_b2_low.set_coeffs(ap_low);
                self.ap_b3_low.set_coeffs(ap_low);
            }
        }
        self.last_coeff_hz = hz;
    }
}

#[derive(Debug, Clone, Copy)]
struct ReferenceAllpassChain {
    count: usize,
    stages: [AllpassStage; MAX_CROSSOVERS],
    denormals: u64,
}

impl ReferenceAllpassChain {
    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let mut x = input;
        let mut i = 0;
        while i < self.count {
            x = self.stages[i].process(x, &mut self.denormals);
            i += 1;
        }
        x
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Lr4StereoCrossover {
    left: Lr4MultibandCrossover,
    right: Lr4MultibandCrossover,
}

impl Lr4StereoCrossover {
    pub fn new(config: CrossoverConfig) -> Result<Self, CrossoverError> {
        let left = Lr4MultibandCrossover::new(config)?;
        let right = left;
        Ok(Self { left, right })
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn set_crossovers_hz(
        &mut self,
        crossovers_hz: [f64; MAX_CROSSOVERS],
    ) -> Result<(), CrossoverError> {
        self.left.set_crossovers_hz(crossovers_hz)?;
        self.right.set_crossovers_hz(crossovers_hz)?;
        Ok(())
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), CrossoverError> {
        self.left.set_smoothing_ms(smoothing_ms)?;
        self.right.set_smoothing_ms(smoothing_ms)?;
        Ok(())
    }

    #[inline]
    pub fn process_stereo(
        &mut self,
        left: f64,
        right: f64,
    ) -> ([f64; MAX_BANDS], [f64; MAX_BANDS]) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    #[inline]
    pub fn process_stereo_f32(
        &mut self,
        left: f32,
        right: f32,
    ) -> ([f32; MAX_BANDS], [f32; MAX_BANDS]) {
        (
            self.left.process_sample_f32(left),
            self.right.process_sample_f32(right),
        )
    }

    pub fn telemetry(&self) -> (CrossoverTelemetry, CrossoverTelemetry) {
        (self.left.telemetry(), self.right.telemetry())
    }
}

#[cfg(test)]
mod tests;
