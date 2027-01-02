#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_1_SQRT_2, LN_2, LN_10, PI, TAU};

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 20.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_BAND_RATIO: f64 = 1.25;
const MAX_SMOOTHING_MS: f64 = 2_000.0;
const MIN_NONZERO_FREQ_HZ: f64 = 1.0e-3;
const SMOOTH_CONVERGE_EPS_HZ: f64 = 1.0e-4;
const MAX_ABS_GAIN: f64 = 64.0;
const MAG_FLOOR: f64 = 1.0e-12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossoverError {
    InvalidSampleRate,
    InvalidLowFrequency,
    InvalidHighFrequency,
    InvalidBandSeparation,
    InvalidSmoothingTime,
    InvalidGain,
}

impl CrossoverError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为 8000 至 384000 Hz 的有限正数",
            Self::InvalidLowFrequency => "低中分频点无效，必须不低于 20 Hz 且为有限正数",
            Self::InvalidHighFrequency => {
                "中高分频点无效，必须不超过奈奎斯特频率的 90% 且为有限正数"
            }
            Self::InvalidBandSeparation => {
                "高低分频点间距过小，中高分频点至少需为低中分频点的 1.25 倍"
            }
            Self::InvalidSmoothingTime => "平滑时间常数无效，必须位于 0 至 2000 毫秒之间",
            Self::InvalidGain => "频段增益无效，必须为有限值且绝对值不超过 64",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossoverConfig {
    pub sample_rate: f64,
    pub low_mid_hz: f64,
    pub mid_high_hz: f64,
    pub smoothing_ms: f64,
}

impl CrossoverConfig {
    pub fn new(
        sample_rate: f64,
        low_mid_hz: f64,
        mid_high_hz: f64,
        smoothing_ms: f64,
    ) -> Result<Self, CrossoverError> {
        let cfg = Self {
            sample_rate,
            low_mid_hz,
            mid_high_hz,
            smoothing_ms,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), CrossoverError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE_HZ
            || self.sample_rate > MAX_SAMPLE_RATE_HZ
        {
            return Err(CrossoverError::InvalidSampleRate);
        }
        validate_crossover_pair(self.sample_rate, self.low_mid_hz, self.mid_high_hz)?;
        validate_smoothing_ms(self.smoothing_ms)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandGains {
    pub low: f64,
    pub mid: f64,
    pub high: f64,
}

impl BandGains {
    pub fn unity() -> Self {
        Self {
            low: 1.0,
            mid: 1.0,
            high: 1.0,
        }
    }

    pub fn new(low: f64, mid: f64, high: f64) -> Result<Self, CrossoverError> {
        if !is_valid_gain(low) || !is_valid_gain(mid) || !is_valid_gain(high) {
            return Err(CrossoverError::InvalidGain);
        }
        Ok(Self { low, mid, high })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossoverBands {
    pub low: f64,
    pub mid: f64,
    pub high: f64,
}

impl CrossoverBands {
    pub fn sum(self) -> f64 {
        self.low + self.mid + self.high
    }

    pub fn sum_weighted(self, gains: BandGains) -> f64 {
        self.low * gains.low + self.mid * gains.mid + self.high * gains.high
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn butterworth_lowpass(sample_rate: f64, cutoff_hz: f64) -> Self {
        let omega = TAU * sanitize_freq(cutoff_hz, sample_rate) / sample_rate;
        let (sin_w, cos_w) = sin_cos_approx(omega);
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: one_minus_cos * 0.5 * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: one_minus_cos * 0.5 * inv_a0,
            a1: -2.0 * cos_w * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn butterworth_highpass(sample_rate: f64, cutoff_hz: f64) -> Self {
        let omega = TAU * sanitize_freq(cutoff_hz, sample_rate) / sample_rate;
        let (sin_w, cos_w) = sin_cos_approx(omega);
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: one_plus_cos * 0.5 * inv_a0,
            b1: -one_plus_cos * inv_a0,
            b2: one_plus_cos * 0.5 * inv_a0,
            a1: -2.0 * cos_w * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn allpass_second_order(sample_rate: f64, cutoff_hz: f64) -> Self {
        let omega = TAU * sanitize_freq(cutoff_hz, sample_rate) / sample_rate;
        let (sin_w, cos_w) = sin_cos_approx(omega);
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let inv_a0 = 1.0 / (1.0 + alpha);
        Self {
            b0: (1.0 - alpha) * inv_a0,
            b1: -2.0 * cos_w * inv_a0,
            b2: (1.0 + alpha) * inv_a0,
            a1: -2.0 * cos_w * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn eval_response(&self, omega: f64) -> Complex {
        let (s1, c1) = sin_cos_approx(-omega);
        let (s2, c2) = sin_cos_approx(-2.0 * omega);
        let num = Complex::new(
            self.b0 + self.b1 * c1 + self.b2 * c2,
            self.b1 * s1 + self.b2 * s2,
        );
        let den = Complex::new(
            1.0 + self.a1 * c1 + self.a2 * c2,
            self.a1 * s1 + self.a2 * s2,
        );
        num.div(den)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    pub fn zeroed() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process(&mut self, coeffs: &BiquadCoeffs, input: f64) -> f64 {
        let clean = if input.is_finite() { input } else { 0.0 };
        let output = coeffs.b0 * clean + self.z1;
        self.z1 = coeffs.b1 * clean - coeffs.a1 * output + self.z2;
        self.z2 = coeffs.b2 * clean - coeffs.a2 * output;
        output
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    pub fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }

    pub fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }

    pub fn div(self, rhs: Self) -> Self {
        let denom = rhs.re * rhs.re + rhs.im * rhs.im;
        if denom <= 1.0e-30 {
            return Self::new(0.0, 0.0);
        }
        Self {
            re: (self.re * rhs.re + self.im * rhs.im) / denom,
            im: (self.im * rhs.re - self.re * rhs.im) / denom,
        }
    }

    pub fn mag(self) -> f64 {
        sqrt_approx(self.re * self.re + self.im * self.im)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Lr4Crossover {
    sample_rate: f64,
    current_low_mid_hz: f64,
    current_mid_high_hz: f64,
    target_low_mid_hz: f64,
    target_mid_high_hz: f64,
    smoothing_ms: f64,
    smooth_coeff: f64,
    low_lp_coeffs: BiquadCoeffs,
    low_hp_coeffs: BiquadCoeffs,
    high_lp_coeffs: BiquadCoeffs,
    high_hp_coeffs: BiquadCoeffs,
    low_ap_coeffs: BiquadCoeffs,
    low_lp_s1: BiquadState,
    low_lp_s2: BiquadState,
    low_hp_s1: BiquadState,
    low_hp_s2: BiquadState,
    high_lp_s1: BiquadState,
    high_lp_s2: BiquadState,
    high_hp_s1: BiquadState,
    high_hp_s2: BiquadState,
    low_ap_state: BiquadState,
}

impl Lr4Crossover {
    pub fn new(config: CrossoverConfig) -> Result<Self, CrossoverError> {
        config.validate()?;
        let smooth_coeff = compute_smooth_coeff(config.sample_rate, config.smoothing_ms);
        let low_lp_coeffs =
            BiquadCoeffs::butterworth_lowpass(config.sample_rate, config.low_mid_hz);
        let low_hp_coeffs =
            BiquadCoeffs::butterworth_highpass(config.sample_rate, config.low_mid_hz);
        let high_lp_coeffs =
            BiquadCoeffs::butterworth_lowpass(config.sample_rate, config.mid_high_hz);
        let high_hp_coeffs =
            BiquadCoeffs::butterworth_highpass(config.sample_rate, config.mid_high_hz);
        let low_ap_coeffs =
            BiquadCoeffs::allpass_second_order(config.sample_rate, config.mid_high_hz);
        Ok(Self {
            sample_rate: config.sample_rate,
            current_low_mid_hz: config.low_mid_hz,
            current_mid_high_hz: config.mid_high_hz,
            target_low_mid_hz: config.low_mid_hz,
            target_mid_high_hz: config.mid_high_hz,
            smoothing_ms: config.smoothing_ms,
            smooth_coeff,
            low_lp_coeffs,
            low_hp_coeffs,
            high_lp_coeffs,
            high_hp_coeffs,
            low_ap_coeffs,
            low_lp_s1: BiquadState::zeroed(),
            low_lp_s2: BiquadState::zeroed(),
            low_hp_s1: BiquadState::zeroed(),
            low_hp_s2: BiquadState::zeroed(),
            high_lp_s1: BiquadState::zeroed(),
            high_lp_s2: BiquadState::zeroed(),
            high_hp_s1: BiquadState::zeroed(),
            high_hp_s2: BiquadState::zeroed(),
            low_ap_state: BiquadState::zeroed(),
        })
    }

    pub fn set_crossovers(
        &mut self,
        low_mid_hz: f64,
        mid_high_hz: f64,
    ) -> Result<(), CrossoverError> {
        validate_crossover_pair(self.sample_rate, low_mid_hz, mid_high_hz)?;
        self.target_low_mid_hz = low_mid_hz;
        self.target_mid_high_hz = mid_high_hz;
        if self.smoothing_ms <= 0.0 {
            self.snap_to_targets();
        }
        Ok(())
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), CrossoverError> {
        validate_smoothing_ms(smoothing_ms)?;
        self.smoothing_ms = smoothing_ms;
        self.smooth_coeff = compute_smooth_coeff(self.sample_rate, smoothing_ms);
        if smoothing_ms <= 0.0 {
            self.snap_to_targets();
        }
        Ok(())
    }

    pub fn snap_to_targets(&mut self) {
        self.current_low_mid_hz = self.target_low_mid_hz;
        self.current_mid_high_hz = self.target_mid_high_hz;
        self.recompute_low_coeffs();
        self.recompute_high_coeffs();
    }

    pub fn reset(&mut self) {
        self.low_lp_s1.reset();
        self.low_lp_s2.reset();
        self.low_hp_s1.reset();
        self.low_hp_s2.reset();
        self.high_lp_s1.reset();
        self.high_lp_s2.reset();
        self.high_hp_s1.reset();
        self.high_hp_s2.reset();
        self.low_ap_state.reset();
    }

    pub fn process_sample(&mut self, input: f64) -> CrossoverBands {
        self.advance_smoothing();
        let low_raw_1 = self.low_lp_s1.process(&self.low_lp_coeffs, input);
        let low_raw = self.low_lp_s2.process(&self.low_lp_coeffs, low_raw_1);
        let low = self.low_ap_state.process(&self.low_ap_coeffs, low_raw);

        let rest_1 = self.low_hp_s1.process(&self.low_hp_coeffs, input);
        let rest = self.low_hp_s2.process(&self.low_hp_coeffs, rest_1);

        let mid_1 = self.high_lp_s1.process(&self.high_lp_coeffs, rest);
        let mid = self.high_lp_s2.process(&self.high_lp_coeffs, mid_1);

        let high_1 = self.high_hp_s1.process(&self.high_hp_coeffs, rest);
        let high = self.high_hp_s2.process(&self.high_hp_coeffs, high_1);

        CrossoverBands { low, mid, high }
    }

    pub fn process_sum_sample(&mut self, input: f64, gains: BandGains) -> f64 {
        self.process_sample(input).sum_weighted(gains)
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        out_low: &mut [f64],
        out_mid: &mut [f64],
        out_high: &mut [f64],
    ) -> usize {
        let mut count = input.len();
        if out_low.len() < count {
            count = out_low.len();
        }
        if out_mid.len() < count {
            count = out_mid.len();
        }
        if out_high.len() < count {
            count = out_high.len();
        }
        let mut idx = 0;
        while idx < count {
            let bands = self.process_sample(input[idx]);
            out_low[idx] = bands.low;
            out_mid[idx] = bands.mid;
            out_high[idx] = bands.high;
            idx += 1;
        }
        count
    }

    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    pub fn current_low_mid_hz(&self) -> f64 {
        self.current_low_mid_hz
    }

    pub fn current_mid_high_hz(&self) -> f64 {
        self.current_mid_high_hz
    }

    pub fn target_low_mid_hz(&self) -> f64 {
        self.target_low_mid_hz
    }

    pub fn target_mid_high_hz(&self) -> f64 {
        self.target_mid_high_hz
    }

    pub fn smoothing_ms(&self) -> f64 {
        self.smoothing_ms
    }

    pub fn magnitude_response_db(&self, freq_hz: f64) -> (f64, f64, f64, f64) {
        let omega = TAU * sanitize_freq(freq_hz, self.sample_rate) / self.sample_rate;
        let h_low_lp = self.low_lp_coeffs.eval_response(omega);
        let h_low_lp2 = h_low_lp.mul(h_low_lp);
        let h_low_ap = self.low_ap_coeffs.eval_response(omega);
        let h_low = h_low_lp2.mul(h_low_ap);

        let h_low_hp = self.low_hp_coeffs.eval_response(omega);
        let h_low_hp2 = h_low_hp.mul(h_low_hp);

        let h_high_lp = self.high_lp_coeffs.eval_response(omega);
        let h_high_lp2 = h_high_lp.mul(h_high_lp);
        let h_mid = h_low_hp2.mul(h_high_lp2);

        let h_high_hp = self.high_hp_coeffs.eval_response(omega);
        let h_high_hp2 = h_high_hp.mul(h_high_hp);
        let h_high = h_low_hp2.mul(h_high_hp2);

        let h_sum = h_low.add(h_mid).add(h_high);
        (
            mag_to_db(h_low.mag()),
            mag_to_db(h_mid.mag()),
            mag_to_db(h_high.mag()),
            mag_to_db(h_sum.mag()),
        )
    }

    fn advance_smoothing(&mut self) {
        if self.smooth_coeff <= 0.0 {
            return;
        }
        let low_diff = self.target_low_mid_hz - self.current_low_mid_hz;
        let high_diff = self.target_mid_high_hz - self.current_mid_high_hz;
        if abs_f64(low_diff) > SMOOTH_CONVERGE_EPS_HZ {
            let next = self.current_low_mid_hz + low_diff * self.smooth_coeff;
            self.current_low_mid_hz = ensure_nonzero_freq(next, self.sample_rate);
            self.recompute_low_coeffs();
        } else if low_diff != 0.0 {
            self.current_low_mid_hz = self.target_low_mid_hz;
            self.recompute_low_coeffs();
        }
        if abs_f64(high_diff) > SMOOTH_CONVERGE_EPS_HZ {
            let next = self.current_mid_high_hz + high_diff * self.smooth_coeff;
            self.current_mid_high_hz = ensure_nonzero_freq(next, self.sample_rate);
            self.recompute_high_coeffs();
        } else if high_diff != 0.0 {
            self.current_mid_high_hz = self.target_mid_high_hz;
            self.recompute_high_coeffs();
        }
    }

    fn recompute_low_coeffs(&mut self) {
        self.low_lp_coeffs =
            BiquadCoeffs::butterworth_lowpass(self.sample_rate, self.current_low_mid_hz);
        self.low_hp_coeffs =
            BiquadCoeffs::butterworth_highpass(self.sample_rate, self.current_low_mid_hz);
    }

    fn recompute_high_coeffs(&mut self) {
        self.high_lp_coeffs =
            BiquadCoeffs::butterworth_lowpass(self.sample_rate, self.current_mid_high_hz);
        self.high_hp_coeffs =
            BiquadCoeffs::butterworth_highpass(self.sample_rate, self.current_mid_high_hz);
        self.low_ap_coeffs =
            BiquadCoeffs::allpass_second_order(self.sample_rate, self.current_mid_high_hz);
    }
}

fn validate_crossover_pair(
    sample_rate: f64,
    low_mid_hz: f64,
    mid_high_hz: f64,
) -> Result<(), CrossoverError> {
    if !low_mid_hz.is_finite() || low_mid_hz < MIN_CROSSOVER_HZ {
        return Err(CrossoverError::InvalidLowFrequency);
    }
    let max_hz = sample_rate * MAX_NYQUIST_RATIO;
    if !mid_high_hz.is_finite() || mid_high_hz <= 0.0 || mid_high_hz > max_hz {
        return Err(CrossoverError::InvalidHighFrequency);
    }
    if mid_high_hz < low_mid_hz * MIN_BAND_RATIO {
        return Err(CrossoverError::InvalidBandSeparation);
    }
    Ok(())
}

fn validate_smoothing_ms(smoothing_ms: f64) -> Result<(), CrossoverError> {
    if !smoothing_ms.is_finite() || smoothing_ms < 0.0 || smoothing_ms > MAX_SMOOTHING_MS {
        return Err(CrossoverError::InvalidSmoothingTime);
    }
    Ok(())
}

fn is_valid_gain(value: f64) -> bool {
    value.is_finite() && abs_f64(value) <= MAX_ABS_GAIN
}

fn compute_smooth_coeff(sample_rate: f64, smoothing_ms: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 0.0;
    }
    let tau_samples = sample_rate * (smoothing_ms * 0.001);
    if tau_samples <= 1.0e-6 {
        return 1.0;
    }
    let coeff = 1.0 - exp_approx(-1.0 / tau_samples);
    if coeff < 0.0 {
        0.0
    } else if coeff > 1.0 {
        1.0
    } else {
        coeff
    }
}

fn ensure_nonzero_freq(freq_hz: f64, sample_rate: f64) -> f64 {
    let max_hz = sample_rate * MAX_NYQUIST_RATIO;
    if !freq_hz.is_finite() || freq_hz < MIN_NONZERO_FREQ_HZ {
        MIN_NONZERO_FREQ_HZ
    } else if freq_hz > max_hz {
        max_hz
    } else {
        freq_hz
    }
}

fn sanitize_freq(freq_hz: f64, sample_rate: f64) -> f64 {
    let max_hz = sample_rate * 0.499;
    if !freq_hz.is_finite() || freq_hz < MIN_NONZERO_FREQ_HZ {
        MIN_NONZERO_FREQ_HZ
    } else if freq_hz > max_hz {
        max_hz
    } else {
        freq_hz
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn mag_to_db(mag: f64) -> f64 {
    let clamped = if mag < MAG_FLOOR { MAG_FLOOR } else { mag };
    20.0 * (ln_approx(clamped) / LN_10)
}

fn sqrt_approx(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut iter = 0;
    while iter < 32 {
        let next = 0.5 * (guess + x / guess);
        if abs_f64(next - guess) <= 1.0e-15 * next {
            return next;
        }
        guess = next;
        iter += 1;
    }
    guess
}

fn sin_cos_approx(x: f64) -> (f64, f64) {
    let mut r = x % TAU;
    if r > PI {
        r -= TAU;
    } else if r < -PI {
        r += TAU;
    }
    let half_pi = PI * 0.5;
    let quarter_pi = PI * 0.25;
    let mut sign_s = 1.0;
    let mut sign_c = 1.0;
    if r > half_pi {
        r = PI - r;
        sign_c = -1.0;
    } else if r < -half_pi {
        r = -PI - r;
        sign_c = -1.0;
    }
    let swap = abs_f64(r) > quarter_pi;
    if swap {
        if r > 0.0 {
            r = half_pi - r;
        } else {
            r = -half_pi - r;
            sign_s = -1.0;
            sign_c = -sign_c;
        }
    }
    let r2 = r * r;
    let mut s = r;
    let mut term_s = r;
    let mut k = 1.0;
    while k <= 9.0 {
        term_s *= -r2 / ((2.0 * k) * (2.0 * k + 1.0));
        s += term_s;
        k += 1.0;
    }
    let mut c = 1.0;
    let mut term_c = 1.0;
    let mut j = 1.0;
    while j <= 9.0 {
        term_c *= -r2 / ((2.0 * j - 1.0) * (2.0 * j));
        c += term_c;
        j += 1.0;
    }
    if swap {
        (sign_s * c, sign_c * s)
    } else {
        (sign_s * s, sign_c * c)
    }
}

fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let neg = x < 0.0;
    let ax = abs_f64(x);
    let mut scaled = ax;
    let mut halvings = 0_u32;
    while scaled > 0.5 {
        scaled *= 0.5;
        halvings += 1;
    }
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut n = 1.0;
    while n <= 20.0 {
        term *= scaled / n;
        sum += term;
        n += 1.0;
    }
    let mut i = 0;
    while i < halvings {
        sum *= sum;
        i += 1;
    }
    if neg { 1.0 / sum } else { sum }
}

fn ln_approx(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -1.0e9;
    }
    let mut m = x;
    let mut k = 0_i32;
    while m >= 2.0 {
        m *= 0.5;
        k += 1;
    }
    while m < 1.0 {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut n = 1_i32;
    while n <= 16 {
        term *= t2;
        sum += term / (2 * n + 1) as f64;
        n += 1;
    }
    2.0 * sum + (k as f64) * LN_2
}

#[cfg(test)]
mod tests;
