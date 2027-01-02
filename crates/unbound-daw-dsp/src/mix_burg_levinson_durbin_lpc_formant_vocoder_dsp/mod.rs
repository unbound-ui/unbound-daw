#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt::{Display, Formatter, Result as FmtResult};

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 192_000.0;
const MIN_LPC_ORDER: usize = 4;
const MAX_LPC_ORDER: usize = 32;
const MIN_FRAME_SIZE: usize = 64;
const MAX_FRAME_SIZE: usize = 512;
const MAX_FORMANT_PEAKS: usize = 6;
const WARP_SPECTRUM_BINS: usize = 128;
const FORMANT_SCAN_BINS: usize = 128;
const EPSILON_POWER: f64 = 1.0e-18;
const WHITE_NOISE_FLOOR: f64 = 1.0e-8;
const SILENCE_RMS_THRESHOLD: f64 = 1.0e-6;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;

pub fn min_sample_rate_hz() -> f64 {
    MIN_SAMPLE_RATE_HZ
}

pub fn max_sample_rate_hz() -> f64 {
    MAX_SAMPLE_RATE_HZ
}

pub fn min_lpc_order() -> usize {
    MIN_LPC_ORDER
}

pub fn max_lpc_order() -> usize {
    MAX_LPC_ORDER
}

pub fn min_frame_size() -> usize {
    MIN_FRAME_SIZE
}

pub fn max_frame_size() -> usize {
    MAX_FRAME_SIZE
}

pub fn max_formant_peaks() -> usize {
    MAX_FORMANT_PEAKS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LpcVocoderError {
    InvalidSampleRate,
    InvalidLpcOrder,
    InvalidFrameSize,
    InvalidHopSize,
    InvalidPreEmphasis,
    InvalidBandwidthExpansion,
    InvalidFormantShift,
    InvalidSmoothing,
    InvalidDryWet,
    InvalidCarrierGain,
    InvalidStabilityMargin,
    InvalidLimiterCeiling,
    BufferLengthMismatch,
    InsufficientSamples,
}

impl LpcVocoderError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限数值且位于 8000 至 192000 赫兹之间",
            Self::InvalidLpcOrder => "线性预测阶数无效，必须位于 4 至 32 之间且严格小于分析帧长",
            Self::InvalidFrameSize => "分析帧长无效，必须位于 64 至 512 之间",
            Self::InvalidHopSize => "帧移步长无效，必须大于 0 且不超过分析帧长",
            Self::InvalidPreEmphasis => "预加重系数无效，必须位于 0.0 至 0.99 之间",
            Self::InvalidBandwidthExpansion => "极点带宽扩展因子无效，必须位于 0.5 至 0.9999 之间",
            Self::InvalidFormantShift => "共振峰偏移倍率无效，必须位于 0.5 至 2.0 之间",
            Self::InvalidSmoothing => "包络平滑系数无效，必须位于 0.0 至 0.999 之间",
            Self::InvalidDryWet => "干湿比无效，必须位于 0.0 至 1.0 之间",
            Self::InvalidCarrierGain => "载波输入增益无效，必须为有限正数且不超过 16.0",
            Self::InvalidStabilityMargin => "反射系数稳定裕度无效，必须位于 0.5 至 0.999 之间",
            Self::InvalidLimiterCeiling => "输出限幅天花板无效，必须位于 0.1 至 1.0 之间",
            Self::BufferLengthMismatch => "调制器、载波与输出缓冲区长度不一致",
            Self::InsufficientSamples => "输入样本数量不足以完成当前阶数线性预测分析",
        }
    }
}

impl Display for LpcVocoderError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(self.message_zh())
    }
}

impl Error for LpcVocoderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LpcEstimationMethod {
    LevinsonDurbin,
    Burg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowFunction {
    Hann,
    Hamming,
    Blackman,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LpcVocoderConfig {
    pub sample_rate_hz: f64,
    pub lpc_order: usize,
    pub frame_size: usize,
    pub hop_size: usize,
    pub method: LpcEstimationMethod,
    pub window: WindowFunction,
    pub pre_emphasis: f64,
    pub de_emphasis_enabled: bool,
    pub bandwidth_expansion: f64,
    pub formant_shift_ratio: f64,
    pub coeff_smoothing: f64,
    pub stability_margin: f64,
    pub carrier_flatten_enabled: bool,
    pub carrier_gain: f64,
    pub dry_wet: f64,
    pub output_limiter_ceiling: f64,
}

impl LpcVocoderConfig {
    pub fn vocal_preset(sample_rate_hz: f64) -> Result<Self, LpcVocoderError> {
        let cfg = Self {
            sample_rate_hz,
            lpc_order: 16,
            frame_size: 256,
            hop_size: 64,
            method: LpcEstimationMethod::Burg,
            window: WindowFunction::Hann,
            pre_emphasis: 0.94,
            de_emphasis_enabled: true,
            bandwidth_expansion: 0.985,
            formant_shift_ratio: 1.0,
            coeff_smoothing: 0.65,
            stability_margin: 0.992,
            carrier_flatten_enabled: true,
            carrier_gain: 1.0,
            dry_wet: 1.0,
            output_limiter_ceiling: 0.98,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), LpcVocoderError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(LpcVocoderError::InvalidSampleRate);
        }
        if self.frame_size < MIN_FRAME_SIZE || self.frame_size > MAX_FRAME_SIZE {
            return Err(LpcVocoderError::InvalidFrameSize);
        }
        if self.lpc_order < MIN_LPC_ORDER
            || self.lpc_order > MAX_LPC_ORDER
            || self.lpc_order >= self.frame_size
        {
            return Err(LpcVocoderError::InvalidLpcOrder);
        }
        if self.hop_size == 0 || self.hop_size > self.frame_size {
            return Err(LpcVocoderError::InvalidHopSize);
        }
        if !self.pre_emphasis.is_finite() || self.pre_emphasis < 0.0 || self.pre_emphasis > 0.99 {
            return Err(LpcVocoderError::InvalidPreEmphasis);
        }
        if !self.bandwidth_expansion.is_finite()
            || self.bandwidth_expansion < 0.5
            || self.bandwidth_expansion > 0.9999
        {
            return Err(LpcVocoderError::InvalidBandwidthExpansion);
        }
        if !self.formant_shift_ratio.is_finite()
            || self.formant_shift_ratio < 0.5
            || self.formant_shift_ratio > 2.0
        {
            return Err(LpcVocoderError::InvalidFormantShift);
        }
        if !self.coeff_smoothing.is_finite()
            || self.coeff_smoothing < 0.0
            || self.coeff_smoothing > 0.999
        {
            return Err(LpcVocoderError::InvalidSmoothing);
        }
        if !self.stability_margin.is_finite()
            || self.stability_margin < 0.5
            || self.stability_margin > 0.999
        {
            return Err(LpcVocoderError::InvalidStabilityMargin);
        }
        if !self.carrier_gain.is_finite() || self.carrier_gain <= 0.0 || self.carrier_gain > 16.0 {
            return Err(LpcVocoderError::InvalidCarrierGain);
        }
        if !self.dry_wet.is_finite() || self.dry_wet < 0.0 || self.dry_wet > 1.0 {
            return Err(LpcVocoderError::InvalidDryWet);
        }
        if !self.output_limiter_ceiling.is_finite()
            || self.output_limiter_ceiling < 0.1
            || self.output_limiter_ceiling > 1.0
        {
            return Err(LpcVocoderError::InvalidLimiterCeiling);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormantPeak {
    pub frequency_hz: f64,
    pub magnitude_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormantPeakSummary {
    pub count: usize,
    pub peaks: [FormantPeak; MAX_FORMANT_PEAKS],
}

impl FormantPeakSummary {
    pub fn empty() -> Self {
        Self {
            count: 0,
            peaks: [FormantPeak {
                frequency_hz: 0.0,
                magnitude_db: -120.0,
            }; MAX_FORMANT_PEAKS],
        }
    }

    pub fn active_peaks(&self) -> &[FormantPeak] {
        &self.peaks[..self.count]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LpcSolution {
    pub order: usize,
    pub ar_coeffs: [f64; MAX_LPC_ORDER + 1],
    pub reflection_coeffs: [f64; MAX_LPC_ORDER],
    pub prediction_error: f64,
    pub gain: f64,
    pub zero_lag_energy: f64,
}

impl LpcSolution {
    pub fn identity(order: usize) -> Self {
        let clamped_order = if order > MAX_LPC_ORDER {
            MAX_LPC_ORDER
        } else {
            order
        };
        let mut ar_coeffs = [0.0; MAX_LPC_ORDER + 1];
        ar_coeffs[0] = 1.0;
        Self {
            order: clamped_order,
            ar_coeffs,
            reflection_coeffs: [0.0; MAX_LPC_ORDER],
            prediction_error: 0.0,
            gain: 0.0,
            zero_lag_energy: 0.0,
        }
    }

    pub fn is_stable(&self) -> bool {
        if self.order > MAX_LPC_ORDER {
            return false;
        }
        if !self.prediction_error.is_finite()
            || !self.gain.is_finite()
            || !self.zero_lag_energy.is_finite()
        {
            return false;
        }
        let mut i = 0;
        while i <= self.order {
            if !self.ar_coeffs[i].is_finite() {
                return false;
            }
            i += 1;
        }
        let mut m = 0;
        while m < self.order {
            let k = self.reflection_coeffs[m];
            if !k.is_finite() || abs_f64(k) >= 1.0 {
                return false;
            }
            m += 1;
        }
        true
    }

    pub fn spectral_envelope_power(&self, omega_rad: f64) -> f64 {
        let mut re = self.ar_coeffs[0];
        let mut im = 0.0;
        let mut k = 1;
        while k <= self.order {
            let (s, c) = sin_cos_f64(omega_rad * (k as f64));
            let ak = self.ar_coeffs[k];
            re += ak * c;
            im -= ak * s;
            k += 1;
        }
        let denom = re * re + im * im;
        let num = self.gain * self.gain;
        num / (denom + EPSILON_POWER)
    }

    pub fn spectral_envelope_magnitude(&self, omega_rad: f64) -> f64 {
        sqrt_f64(self.spectral_envelope_power(omega_rad))
    }

    pub fn spectral_envelope_db(&self, omega_rad: f64) -> f64 {
        let p = self.spectral_envelope_power(omega_rad);
        if p <= EPSILON_POWER {
            return -180.0;
        }
        10.0 * log10_f64(p)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LpcVocoderTelemetry {
    pub frames_analyzed: u64,
    pub samples_processed: u64,
    pub limiter_hits: u64,
    pub active_order: usize,
    pub modulator_rms: f64,
    pub carrier_rms: f64,
    pub prediction_gain: f64,
    pub max_reflection_abs: f64,
    pub formants: FormantPeakSummary,
}

#[derive(Debug, Clone, Copy)]
pub struct AllZeroLatticeFilter {
    order: usize,
    reflection: [f64; MAX_LPC_ORDER],
    state: [f64; MAX_LPC_ORDER],
}

impl AllZeroLatticeFilter {
    pub fn new(order: usize) -> Result<Self, LpcVocoderError> {
        if order < MIN_LPC_ORDER || order > MAX_LPC_ORDER {
            return Err(LpcVocoderError::InvalidLpcOrder);
        }
        Ok(Self {
            order,
            reflection: [0.0; MAX_LPC_ORDER],
            state: [0.0; MAX_LPC_ORDER],
        })
    }

    pub fn set_reflection_coeffs(
        &mut self,
        coeffs: &[f64],
        margin: f64,
    ) -> Result<(), LpcVocoderError> {
        if coeffs.len() < self.order {
            return Err(LpcVocoderError::InsufficientSamples);
        }
        let lim = clamp_f64(margin, 0.5, 0.999);
        let mut m = 0;
        while m < self.order {
            let v = sanitize_sample(coeffs[m]);
            self.reflection[m] = clamp_f64(v, -lim, lim);
            m += 1;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.state = [0.0; MAX_LPC_ORDER];
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = sanitize_sample(input);
        let mut forward = x;
        let mut backward_in = x;
        let mut m = 0;
        while m < self.order {
            let km = self.reflection[m];
            let b_old = self.state[m];
            let f_next = forward + km * b_old;
            let b_next = b_old + km * forward;
            self.state[m] = backward_in;
            forward = f_next;
            backward_in = b_next;
            m += 1;
        }
        sanitize_sample(forward)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AllPoleLatticeFilter {
    order: usize,
    reflection: [f64; MAX_LPC_ORDER],
    state: [f64; MAX_LPC_ORDER],
}

impl AllPoleLatticeFilter {
    pub fn new(order: usize) -> Result<Self, LpcVocoderError> {
        if order < MIN_LPC_ORDER || order > MAX_LPC_ORDER {
            return Err(LpcVocoderError::InvalidLpcOrder);
        }
        Ok(Self {
            order,
            reflection: [0.0; MAX_LPC_ORDER],
            state: [0.0; MAX_LPC_ORDER],
        })
    }

    pub fn set_reflection_coeffs(
        &mut self,
        coeffs: &[f64],
        margin: f64,
    ) -> Result<(), LpcVocoderError> {
        if coeffs.len() < self.order {
            return Err(LpcVocoderError::InsufficientSamples);
        }
        let lim = clamp_f64(margin, 0.5, 0.999);
        let mut m = 0;
        while m < self.order {
            let v = sanitize_sample(coeffs[m]);
            self.reflection[m] = clamp_f64(v, -lim, lim);
            m += 1;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.state = [0.0; MAX_LPC_ORDER];
    }

    pub fn process_sample(&mut self, excitation: f64) -> f64 {
        let mut forward = sanitize_sample(excitation);
        let mut m = self.order;
        while m > 0 {
            m -= 1;
            let km = self.reflection[m];
            let b_old = self.state[m];
            let f_prev = forward - km * b_old;
            let b_upper = b_old + km * f_prev;
            if m + 1 < self.order {
                self.state[m + 1] = b_upper;
            }
            forward = f_prev;
        }
        let y = sanitize_sample(forward);
        self.state[0] = y;
        y
    }
}

pub fn compute_window_sample(kind: WindowFunction, index: usize, length: usize) -> f64 {
    if length <= 1 {
        return 1.0;
    }
    let denom = (length - 1) as f64;
    let phase = TAU * (index as f64) / denom;
    let (_, c1) = sin_cos_f64(phase);
    match kind {
        WindowFunction::Hann => 0.5 * (1.0 - c1),
        WindowFunction::Hamming => 0.54 - 0.46 * c1,
        WindowFunction::Blackman => {
            let (_, c2) = sin_cos_f64(2.0 * phase);
            0.42 - 0.5 * c1 + 0.08 * c2
        }
    }
}

pub fn solve_levinson_durbin(
    frame: &[f64],
    order: usize,
    stability_margin: f64,
) -> Result<LpcSolution, LpcVocoderError> {
    if order < MIN_LPC_ORDER || order > MAX_LPC_ORDER {
        return Err(LpcVocoderError::InvalidLpcOrder);
    }
    if frame.len() <= order || frame.len() > MAX_FRAME_SIZE {
        return Err(LpcVocoderError::InsufficientSamples);
    }
    if !stability_margin.is_finite() || stability_margin < 0.5 || stability_margin > 0.999 {
        return Err(LpcVocoderError::InvalidStabilityMargin);
    }
    let mut autocorr = [0.0; MAX_LPC_ORDER + 1];
    let n = frame.len();
    let mut lag = 0;
    while lag <= order {
        let mut acc = 0.0;
        let mut i = lag;
        while i < n {
            acc += sanitize_sample(frame[i]) * sanitize_sample(frame[i - lag]);
            i += 1;
        }
        autocorr[lag] = acc;
        lag += 1;
    }
    Ok(solve_levinson_durbin_from_autocorr(
        &autocorr,
        order,
        stability_margin,
    ))
}

pub fn solve_levinson_durbin_from_autocorr(
    autocorr: &[f64; MAX_LPC_ORDER + 1],
    order: usize,
    stability_margin: f64,
) -> LpcSolution {
    let mut sol = LpcSolution::identity(order);
    let r0 = sanitize_sample(autocorr[0]);
    if r0 <= EPSILON_POWER {
        return sol;
    }
    sol.zero_lag_energy = r0;
    let lim = clamp_f64(stability_margin, 0.5, 0.999);
    let mut err = r0 * (1.0 + WHITE_NOISE_FLOOR) + EPSILON_POWER;
    let mut prev_ar = [0.0; MAX_LPC_ORDER + 1];
    prev_ar[0] = 1.0;

    let mut m = 1;
    while m <= order {
        let mut acc = sanitize_sample(autocorr[m]);
        let mut j = 1;
        while j < m {
            acc += prev_ar[j] * sanitize_sample(autocorr[m - j]);
            j += 1;
        }
        let raw_k = -acc / (err + EPSILON_POWER);
        let km = clamp_f64(sanitize_sample(raw_k), -lim, lim);
        sol.reflection_coeffs[m - 1] = km;

        let mut next_ar = [0.0; MAX_LPC_ORDER + 1];
        next_ar[0] = 1.0;
        let mut k = 1;
        while k < m {
            next_ar[k] = prev_ar[k] + km * prev_ar[m - k];
            k += 1;
        }
        next_ar[m] = km;
        prev_ar = next_ar;
        err *= 1.0 - km * km;
        if err < EPSILON_POWER {
            err = EPSILON_POWER;
        }
        m += 1;
    }

    sol.ar_coeffs = prev_ar;
    sol.prediction_error = err;
    sol.gain = sqrt_f64(err);
    sol
}

pub fn solve_burg(
    frame: &[f64],
    order: usize,
    stability_margin: f64,
) -> Result<LpcSolution, LpcVocoderError> {
    if order < MIN_LPC_ORDER || order > MAX_LPC_ORDER {
        return Err(LpcVocoderError::InvalidLpcOrder);
    }
    if frame.len() <= order || frame.len() > MAX_FRAME_SIZE {
        return Err(LpcVocoderError::InsufficientSamples);
    }
    if !stability_margin.is_finite() || stability_margin < 0.5 || stability_margin > 0.999 {
        return Err(LpcVocoderError::InvalidStabilityMargin);
    }

    let n = frame.len();
    let mut sol = LpcSolution::identity(order);
    let mut f_err = [0.0; MAX_FRAME_SIZE];
    let mut b_err = [0.0; MAX_FRAME_SIZE];
    let mut energy = 0.0;
    let mut i = 0;
    while i < n {
        let x = sanitize_sample(frame[i]);
        f_err[i] = x;
        b_err[i] = x;
        energy += x * x;
        i += 1;
    }
    if energy <= EPSILON_POWER {
        return Ok(sol);
    }

    sol.zero_lag_energy = energy;
    let lim = clamp_f64(stability_margin, 0.5, 0.999);
    let mut err_power = energy / (n as f64);
    let mut prev_ar = [0.0; MAX_LPC_ORDER + 1];
    prev_ar[0] = 1.0;

    let mut m = 1;
    while m <= order {
        let mut num = 0.0;
        let mut den = 0.0;
        let mut t = m;
        while t < n {
            let fn_val = f_err[t];
            let bn_prev = b_err[t - 1];
            num += fn_val * bn_prev;
            den += fn_val * fn_val + bn_prev * bn_prev;
            t += 1;
        }
        let raw_k = -2.0 * num / (den + EPSILON_POWER + WHITE_NOISE_FLOOR * energy);
        let km = clamp_f64(sanitize_sample(raw_k), -lim, lim);
        sol.reflection_coeffs[m - 1] = km;

        let mut next_ar = [0.0; MAX_LPC_ORDER + 1];
        next_ar[0] = 1.0;
        let mut k = 1;
        while k < m {
            next_ar[k] = prev_ar[k] + km * prev_ar[m - k];
            k += 1;
        }
        next_ar[m] = km;
        prev_ar = next_ar;

        let mut t_upd = n - 1;
        while t_upd >= m {
            let f_old = f_err[t_upd];
            let b_old = b_err[t_upd - 1];
            f_err[t_upd] = f_old + km * b_old;
            b_err[t_upd] = b_old + km * f_old;
            if t_upd == m {
                break;
            }
            t_upd -= 1;
        }

        err_power *= 1.0 - km * km;
        if err_power < EPSILON_POWER {
            err_power = EPSILON_POWER;
        }
        m += 1;
    }

    sol.ar_coeffs = prev_ar;
    sol.prediction_error = err_power * (n as f64);
    sol.gain = sqrt_f64(sol.prediction_error);
    Ok(sol)
}

pub fn reflection_to_ar(
    reflection: &[f64],
    order: usize,
    stability_margin: f64,
) -> Result<[f64; MAX_LPC_ORDER + 1], LpcVocoderError> {
    if order < MIN_LPC_ORDER || order > MAX_LPC_ORDER {
        return Err(LpcVocoderError::InvalidLpcOrder);
    }
    if reflection.len() < order {
        return Err(LpcVocoderError::InsufficientSamples);
    }
    let lim = clamp_f64(stability_margin, 0.5, 0.999);
    let mut prev_ar = [0.0; MAX_LPC_ORDER + 1];
    prev_ar[0] = 1.0;

    let mut m = 1;
    while m <= order {
        let km = clamp_f64(sanitize_sample(reflection[m - 1]), -lim, lim);
        let mut next_ar = [0.0; MAX_LPC_ORDER + 1];
        next_ar[0] = 1.0;
        let mut k = 1;
        while k < m {
            next_ar[k] = prev_ar[k] + km * prev_ar[m - k];
            k += 1;
        }
        next_ar[m] = km;
        prev_ar = next_ar;
        m += 1;
    }
    Ok(prev_ar)
}

pub fn ar_to_reflection(
    ar_coeffs: &[f64],
    order: usize,
    stability_margin: f64,
) -> Result<[f64; MAX_LPC_ORDER], LpcVocoderError> {
    if order < MIN_LPC_ORDER || order > MAX_LPC_ORDER {
        return Err(LpcVocoderError::InvalidLpcOrder);
    }
    if ar_coeffs.len() <= order {
        return Err(LpcVocoderError::InsufficientSamples);
    }
    let lim = clamp_f64(stability_margin, 0.5, 0.999);
    let mut work = [0.0; MAX_LPC_ORDER + 1];
    work[0] = 1.0;
    let mut i = 1;
    while i <= order {
        work[i] = sanitize_sample(ar_coeffs[i]);
        i += 1;
    }

    let mut refl = [0.0; MAX_LPC_ORDER];
    let mut m = order;
    while m >= 1 {
        let km = clamp_f64(work[m], -lim, lim);
        refl[m - 1] = km;
        let denom = 1.0 - km * km;
        if denom <= 1.0e-12 {
            break;
        }
        let mut next = [0.0; MAX_LPC_ORDER + 1];
        next[0] = 1.0;
        let mut k = 1;
        while k < m {
            next[k] = (work[k] - km * work[m - k]) / denom;
            k += 1;
        }
        work = next;
        m -= 1;
    }
    Ok(refl)
}

pub fn apply_bandwidth_expansion(
    solution: &LpcSolution,
    gamma: f64,
    stability_margin: f64,
) -> Result<LpcSolution, LpcVocoderError> {
    if !gamma.is_finite() || gamma < 0.5 || gamma > 0.9999 {
        return Err(LpcVocoderError::InvalidBandwidthExpansion);
    }
    if !stability_margin.is_finite() || stability_margin < 0.5 || stability_margin > 0.999 {
        return Err(LpcVocoderError::InvalidStabilityMargin);
    }
    let mut expanded = *solution;
    let mut factor = 1.0;
    let mut k = 1;
    while k <= expanded.order {
        factor *= gamma;
        expanded.ar_coeffs[k] *= factor;
        k += 1;
    }
    let refl = ar_to_reflection(&expanded.ar_coeffs, expanded.order, stability_margin)?;
    expanded.reflection_coeffs = refl;
    expanded.ar_coeffs = reflection_to_ar(&refl, expanded.order, stability_margin)?;
    Ok(expanded)
}

pub fn shift_lpc_formants(
    solution: &LpcSolution,
    shift_ratio: f64,
    stability_margin: f64,
) -> Result<LpcSolution, LpcVocoderError> {
    if !shift_ratio.is_finite() || shift_ratio < 0.5 || shift_ratio > 2.0 {
        return Err(LpcVocoderError::InvalidFormantShift);
    }
    if !stability_margin.is_finite() || stability_margin < 0.5 || stability_margin > 0.999 {
        return Err(LpcVocoderError::InvalidStabilityMargin);
    }
    if abs_f64(shift_ratio - 1.0) < 1.0e-4 || solution.zero_lag_energy <= EPSILON_POWER {
        return Ok(*solution);
    }

    let mut shifted_power = [0.0; WARP_SPECTRUM_BINS];
    let mut b = 0;
    while b < WARP_SPECTRUM_BINS {
        let omega = PI * ((b as f64) + 0.5) / (WARP_SPECTRUM_BINS as f64);
        let src_omega = omega / shift_ratio;
        let power = if src_omega <= PI {
            solution.spectral_envelope_power(src_omega)
        } else {
            let excess = src_omega - PI;
            let edge_power = solution.spectral_envelope_power(PI);
            edge_power * exp_f64(-2.0 * excess)
        };
        shifted_power[b] = power;
        b += 1;
    }

    let mut autocorr = [0.0; MAX_LPC_ORDER + 1];
    let inv_bins = 1.0 / (WARP_SPECTRUM_BINS as f64);
    let mut lag = 0;
    while lag <= solution.order {
        let mut sum = 0.0;
        let mut idx = 0;
        while idx < WARP_SPECTRUM_BINS {
            let omega = PI * ((idx as f64) + 0.5) / (WARP_SPECTRUM_BINS as f64);
            let (_, cos_val) = sin_cos_f64(omega * (lag as f64));
            sum += shifted_power[idx] * cos_val;
            idx += 1;
        }
        autocorr[lag] = sum * inv_bins;
        lag += 1;
    }

    let mut warped =
        solve_levinson_durbin_from_autocorr(&autocorr, solution.order, stability_margin);
    if warped.zero_lag_energy > EPSILON_POWER {
        let energy_scale = solution.zero_lag_energy / warped.zero_lag_energy;
        warped.zero_lag_energy = solution.zero_lag_energy;
        warped.prediction_error *= energy_scale;
        warped.gain = sqrt_f64(warped.prediction_error);
    }
    Ok(warped)
}

pub fn smooth_reflection_via_lar(
    previous: &[f64; MAX_LPC_ORDER],
    target: &[f64; MAX_LPC_ORDER],
    order: usize,
    smoothing: f64,
    stability_margin: f64,
) -> [f64; MAX_LPC_ORDER] {
    let mut out = [0.0; MAX_LPC_ORDER];
    let alpha = clamp_f64(sanitize_sample(smoothing), 0.0, 0.999);
    let lim = clamp_f64(sanitize_sample(stability_margin), 0.5, 0.999);
    let mut m = 0;
    while m < order && m < MAX_LPC_ORDER {
        let k_prev = clamp_f64(sanitize_sample(previous[m]), -lim, lim);
        let k_targ = clamp_f64(sanitize_sample(target[m]), -lim, lim);
        let lar_prev = reflection_to_lar(k_prev);
        let lar_targ = reflection_to_lar(k_targ);
        let lar_mix = alpha * lar_prev + (1.0 - alpha) * lar_targ;
        out[m] = clamp_f64(lar_to_reflection(lar_mix), -lim, lim);
        m += 1;
    }
    out
}

pub fn extract_formant_peaks(solution: &LpcSolution, sample_rate_hz: f64) -> FormantPeakSummary {
    let mut summary = FormantPeakSummary::empty();
    if solution.zero_lag_energy <= EPSILON_POWER
        || !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
    {
        return summary;
    }

    let nyquist = sample_rate_hz * 0.5;
    let max_scan_hz = if nyquist * 0.9 < 5_500.0 {
        nyquist * 0.9
    } else {
        5_500.0
    };
    let min_scan_hz = 100.0;
    if max_scan_hz <= min_scan_hz {
        return summary;
    }

    let mut mags_db = [-180.0; FORMANT_SCAN_BINS];
    let step_hz = (max_scan_hz - min_scan_hz) / ((FORMANT_SCAN_BINS - 1) as f64);
    let mut i = 0;
    while i < FORMANT_SCAN_BINS {
        let hz = min_scan_hz + (i as f64) * step_hz;
        let omega = TAU * hz / sample_rate_hz;
        mags_db[i] = solution.spectral_envelope_db(omega);
        i += 1;
    }

    let mut idx = 1;
    while idx + 1 < FORMANT_SCAN_BINS && summary.count < MAX_FORMANT_PEAKS {
        let y_l = mags_db[idx - 1];
        let y_c = mags_db[idx];
        let y_r = mags_db[idx + 1];
        if y_c > y_l && y_c >= y_r && y_c > -120.0 {
            let denom = y_l - 2.0 * y_c + y_r;
            let delta = if abs_f64(denom) > 1.0e-9 {
                clamp_f64(0.5 * (y_l - y_r) / denom, -0.5, 0.5)
            } else {
                0.0
            };
            let peak_hz = min_scan_hz + ((idx as f64) + delta) * step_hz;
            let peak_db = y_c - 0.25 * (y_l - y_r) * delta;
            summary.peaks[summary.count] = FormantPeak {
                frequency_hz: peak_hz,
                magnitude_db: peak_db,
            };
            summary.count += 1;
        }
        idx += 1;
    }
    summary
}

pub struct BurgLevinsonLpcFormantVocoder {
    config: LpcVocoderConfig,
    window_weights: [f64; MAX_FRAME_SIZE],
    mod_ring: [f64; MAX_FRAME_SIZE],
    car_ring: [f64; MAX_FRAME_SIZE],
    ring_write_pos: usize,
    hop_counter: usize,
    mod_pre_state: f64,
    car_pre_state: f64,
    de_emph_state: f64,
    smoothed_mod_refl: [f64; MAX_LPC_ORDER],
    smoothed_car_refl: [f64; MAX_LPC_ORDER],
    target_synth_gain: f64,
    current_synth_gain: f64,
    gain_smooth_coeff: f64,
    carrier_inv_scale: f64,
    carrier_whiten_filter: AllZeroLatticeFilter,
    mod_synth_filter: AllPoleLatticeFilter,
    latest_solution: LpcSolution,
    telemetry: LpcVocoderTelemetry,
}

impl BurgLevinsonLpcFormantVocoder {
    pub fn new(config: LpcVocoderConfig) -> Result<Self, LpcVocoderError> {
        config.validate()?;
        let mut window_weights = [0.0; MAX_FRAME_SIZE];
        let mut i = 0;
        while i < config.frame_size {
            window_weights[i] = compute_window_sample(config.window, i, config.frame_size);
            i += 1;
        }
        let carrier_whiten_filter = AllZeroLatticeFilter::new(config.lpc_order)?;
        let mod_synth_filter = AllPoleLatticeFilter::new(config.lpc_order)?;
        let gain_smooth_coeff = exp_f64(-1.0 / (config.hop_size as f64 * 0.5 + 1.0));
        let latest_solution = LpcSolution::identity(config.lpc_order);
        let telemetry = LpcVocoderTelemetry {
            frames_analyzed: 0,
            samples_processed: 0,
            limiter_hits: 0,
            active_order: config.lpc_order,
            modulator_rms: 0.0,
            carrier_rms: 0.0,
            prediction_gain: 0.0,
            max_reflection_abs: 0.0,
            formants: FormantPeakSummary::empty(),
        };

        Ok(Self {
            config,
            window_weights,
            mod_ring: [0.0; MAX_FRAME_SIZE],
            car_ring: [0.0; MAX_FRAME_SIZE],
            ring_write_pos: 0,
            hop_counter: 0,
            mod_pre_state: 0.0,
            car_pre_state: 0.0,
            de_emph_state: 0.0,
            smoothed_mod_refl: [0.0; MAX_LPC_ORDER],
            smoothed_car_refl: [0.0; MAX_LPC_ORDER],
            target_synth_gain: 0.0,
            current_synth_gain: 0.0,
            gain_smooth_coeff,
            carrier_inv_scale: 1.0,
            carrier_whiten_filter,
            mod_synth_filter,
            latest_solution,
            telemetry,
        })
    }

    pub fn config(&self) -> LpcVocoderConfig {
        self.config
    }

    pub fn latest_solution(&self) -> LpcSolution {
        self.latest_solution
    }

    pub fn telemetry(&self) -> LpcVocoderTelemetry {
        self.telemetry
    }

    pub fn update_config(&mut self, next: LpcVocoderConfig) -> Result<(), LpcVocoderError> {
        next.validate()?;
        let order_changed = next.lpc_order != self.config.lpc_order;
        let frame_changed =
            next.frame_size != self.config.frame_size || next.window != self.config.window;
        self.config = next;
        self.gain_smooth_coeff = exp_f64(-1.0 / (next.hop_size as f64 * 0.5 + 1.0));
        if frame_changed {
            self.window_weights = [0.0; MAX_FRAME_SIZE];
            let mut i = 0;
            while i < next.frame_size {
                self.window_weights[i] = compute_window_sample(next.window, i, next.frame_size);
                i += 1;
            }
            self.ring_write_pos %= next.frame_size;
        }
        if order_changed {
            self.carrier_whiten_filter = AllZeroLatticeFilter::new(next.lpc_order)?;
            self.mod_synth_filter = AllPoleLatticeFilter::new(next.lpc_order)?;
            self.smoothed_mod_refl = [0.0; MAX_LPC_ORDER];
            self.smoothed_car_refl = [0.0; MAX_LPC_ORDER];
            self.latest_solution = LpcSolution::identity(next.lpc_order);
            self.telemetry.active_order = next.lpc_order;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.mod_ring = [0.0; MAX_FRAME_SIZE];
        self.car_ring = [0.0; MAX_FRAME_SIZE];
        self.ring_write_pos = 0;
        self.hop_counter = 0;
        self.mod_pre_state = 0.0;
        self.car_pre_state = 0.0;
        self.de_emph_state = 0.0;
        self.smoothed_mod_refl = [0.0; MAX_LPC_ORDER];
        self.smoothed_car_refl = [0.0; MAX_LPC_ORDER];
        self.target_synth_gain = 0.0;
        self.current_synth_gain = 0.0;
        self.carrier_inv_scale = 1.0;
        self.carrier_whiten_filter.reset();
        self.mod_synth_filter.reset();
        self.latest_solution = LpcSolution::identity(self.config.lpc_order);
        self.telemetry = LpcVocoderTelemetry {
            frames_analyzed: 0,
            samples_processed: 0,
            limiter_hits: 0,
            active_order: self.config.lpc_order,
            modulator_rms: 0.0,
            carrier_rms: 0.0,
            prediction_gain: 0.0,
            max_reflection_abs: 0.0,
            formants: FormantPeakSummary::empty(),
        };
    }

    pub fn process_sample(&mut self, modulator: f64, carrier: f64) -> f64 {
        let mod_clean = sanitize_sample(modulator);
        let car_clean = sanitize_sample(carrier) * self.config.carrier_gain;

        let mod_pre = mod_clean - self.config.pre_emphasis * self.mod_pre_state;
        self.mod_pre_state = mod_clean;

        let car_pre = car_clean - self.config.pre_emphasis * self.car_pre_state;
        self.car_pre_state = car_clean;

        self.mod_ring[self.ring_write_pos] = mod_pre;
        self.car_ring[self.ring_write_pos] = car_pre;
        self.ring_write_pos += 1;
        if self.ring_write_pos >= self.config.frame_size {
            self.ring_write_pos = 0;
        }

        self.hop_counter += 1;
        if self.hop_counter >= self.config.hop_size {
            self.hop_counter = 0;
            self.analyze_current_frame();
        }

        self.current_synth_gain = self.gain_smooth_coeff * self.current_synth_gain
            + (1.0 - self.gain_smooth_coeff) * self.target_synth_gain;

        let excitation_base = if self.config.carrier_flatten_enabled {
            self.carrier_whiten_filter.process_sample(car_pre) * self.carrier_inv_scale
        } else {
            car_pre * self.carrier_inv_scale
        };

        let shaped = self
            .mod_synth_filter
            .process_sample(excitation_base * self.current_synth_gain);

        let post_de_emph = if self.config.de_emphasis_enabled {
            let y = shaped + self.config.pre_emphasis * self.de_emph_state;
            self.de_emph_state = clamp_f64(sanitize_sample(y), -8.0, 8.0);
            self.de_emph_state
        } else {
            shaped
        };

        let limited = self.apply_soft_limiter(post_de_emph);
        let mixed = (1.0 - self.config.dry_wet) * car_clean + self.config.dry_wet * limited;
        self.telemetry.samples_processed += 1;
        sanitize_sample(mixed)
    }

    pub fn process_block(
        &mut self,
        modulator: &[f64],
        carrier: &[f64],
        output: &mut [f64],
    ) -> Result<(), LpcVocoderError> {
        if modulator.len() != carrier.len() || modulator.len() != output.len() {
            return Err(LpcVocoderError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < modulator.len() {
            output[i] = self.process_sample(modulator[i], carrier[i]);
            i += 1;
        }
        Ok(())
    }

    fn analyze_current_frame(&mut self) {
        let frame_len = self.config.frame_size;
        let mut mod_win = [0.0; MAX_FRAME_SIZE];
        let mut car_win = [0.0; MAX_FRAME_SIZE];
        let mut mod_sq = 0.0;
        let mut car_sq = 0.0;
        let mut win_sq = 0.0;

        let mut i = 0;
        while i < frame_len {
            let ring_idx = (self.ring_write_pos + i) % frame_len;
            let w = self.window_weights[i];
            let m_s = self.mod_ring[ring_idx];
            let c_s = self.car_ring[ring_idx];
            mod_win[i] = m_s * w;
            car_win[i] = c_s * w;
            mod_sq += m_s * m_s;
            car_sq += c_s * c_s;
            win_sq += w * w;
            i += 1;
        }

        let inv_n = 1.0 / (frame_len as f64);
        let mod_rms = sqrt_f64(mod_sq * inv_n);
        let car_rms = sqrt_f64(car_sq * inv_n);
        self.telemetry.modulator_rms = mod_rms;
        self.telemetry.carrier_rms = car_rms;
        self.telemetry.frames_analyzed += 1;

        if mod_rms < SILENCE_RMS_THRESHOLD {
            self.target_synth_gain = 0.0;
            self.telemetry.prediction_gain = 0.0;
            self.telemetry.formants = FormantPeakSummary::empty();
            return;
        }

        let raw_mod_sol = match self.config.method {
            LpcEstimationMethod::LevinsonDurbin => solve_levinson_durbin(
                &mod_win[..frame_len],
                self.config.lpc_order,
                self.config.stability_margin,
            ),
            LpcEstimationMethod::Burg => solve_burg(
                &mod_win[..frame_len],
                self.config.lpc_order,
                self.config.stability_margin,
            ),
        };

        let Ok(mod_sol_base) = raw_mod_sol else {
            return;
        };

        let mod_sol_shifted = match shift_lpc_formants(
            &mod_sol_base,
            self.config.formant_shift_ratio,
            self.config.stability_margin,
        ) {
            Ok(sol) => sol,
            Err(_) => mod_sol_base,
        };

        let mod_sol_expanded = match apply_bandwidth_expansion(
            &mod_sol_shifted,
            self.config.bandwidth_expansion,
            self.config.stability_margin,
        ) {
            Ok(sol) => sol,
            Err(_) => mod_sol_shifted,
        };

        self.smoothed_mod_refl = smooth_reflection_via_lar(
            &self.smoothed_mod_refl,
            &mod_sol_expanded.reflection_coeffs,
            self.config.lpc_order,
            self.config.coeff_smoothing,
            self.config.stability_margin,
        );

        let _ = self.mod_synth_filter.set_reflection_coeffs(
            &self.smoothed_mod_refl[..self.config.lpc_order],
            self.config.stability_margin,
        );

        let smoothed_ar = match reflection_to_ar(
            &self.smoothed_mod_refl,
            self.config.lpc_order,
            self.config.stability_margin,
        ) {
            Ok(ar) => ar,
            Err(_) => mod_sol_expanded.ar_coeffs,
        };

        let mut max_refl = 0.0;
        let mut m = 0;
        while m < self.config.lpc_order {
            let a = abs_f64(self.smoothed_mod_refl[m]);
            if a > max_refl {
                max_refl = a;
            }
            m += 1;
        }

        let norm_mod_gain = if win_sq > EPSILON_POWER {
            sqrt_f64(mod_sol_expanded.prediction_error / win_sq)
        } else {
            mod_rms
        };
        self.target_synth_gain = clamp_f64(norm_mod_gain, 0.0, 4.0);
        self.telemetry.prediction_gain = self.target_synth_gain;
        self.telemetry.max_reflection_abs = max_refl;

        self.latest_solution = LpcSolution {
            order: self.config.lpc_order,
            ar_coeffs: smoothed_ar,
            reflection_coeffs: self.smoothed_mod_refl,
            prediction_error: mod_sol_expanded.prediction_error,
            gain: mod_sol_expanded.gain,
            zero_lag_energy: mod_sol_expanded.zero_lag_energy,
        };
        self.telemetry.formants =
            extract_formant_peaks(&self.latest_solution, self.config.sample_rate_hz);

        if self.config.carrier_flatten_enabled && car_rms >= SILENCE_RMS_THRESHOLD {
            let raw_car_sol = match self.config.method {
                LpcEstimationMethod::LevinsonDurbin => solve_levinson_durbin(
                    &car_win[..frame_len],
                    self.config.lpc_order,
                    self.config.stability_margin,
                ),
                LpcEstimationMethod::Burg => solve_burg(
                    &car_win[..frame_len],
                    self.config.lpc_order,
                    self.config.stability_margin,
                ),
            };
            if let Ok(car_sol) = raw_car_sol {
                self.smoothed_car_refl = smooth_reflection_via_lar(
                    &self.smoothed_car_refl,
                    &car_sol.reflection_coeffs,
                    self.config.lpc_order,
                    self.config.coeff_smoothing,
                    self.config.stability_margin,
                );
                let _ = self.carrier_whiten_filter.set_reflection_coeffs(
                    &self.smoothed_car_refl[..self.config.lpc_order],
                    self.config.stability_margin,
                );
                let car_res_rms = if win_sq > EPSILON_POWER {
                    sqrt_f64(car_sol.prediction_error / win_sq)
                } else {
                    car_rms
                };
                self.carrier_inv_scale = if car_res_rms > 1.0e-4 {
                    clamp_f64(1.0 / car_res_rms, 0.05, 40.0)
                } else {
                    1.0
                };
            }
        } else if car_rms > 1.0e-4 {
            self.carrier_inv_scale = clamp_f64(1.0 / car_rms, 0.05, 40.0);
        } else {
            self.carrier_inv_scale = 1.0;
        }
    }

    fn apply_soft_limiter(&mut self, sample: f64) -> f64 {
        let ceiling = self.config.output_limiter_ceiling;
        let x = sanitize_sample(sample);
        if abs_f64(x) <= ceiling * 0.85 {
            return x;
        }
        self.telemetry.limiter_hits += 1;
        ceiling * tanh_f64(x / ceiling)
    }
}

fn reflection_to_lar(k: f64) -> f64 {
    let clamped = clamp_f64(k, -0.9999, 0.9999);
    ln_f64((1.0 + clamped) / (1.0 - clamped))
}

fn lar_to_reflection(lar: f64) -> f64 {
    tanh_f64(0.5 * lar)
}

fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if !x.is_finite() {
        return lo;
    }
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if abs_f64(x) >= 4_503_599_627_370_496.0 {
        return x;
    }
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        floor_f64(x + 0.5)
    } else {
        -floor_f64(-x + 0.5)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut y = f64::from_bits((bits >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1));
    let mut iter = 0;
    while iter < 8 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let xc = clamp_f64(x, -700.0, 700.0);
    let k = round_f64(xc / LN_2) as i32;
    let r = xc - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let scale_bits = ((1023 + k) as u64) << 52;
    sum * f64::from_bits(scale_bits)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -100.0;
    }
    let bits = x.to_bits();
    let mut exp_i = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mut mant = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if mant > 1.414_213_562_373_095_1 {
        mant *= 0.5;
        exp_i += 1;
    }
    let t = (mant - 1.0) / (mant + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = 0.0;
    let mut k = 0;
    while k < 9 {
        let denom = (2 * k + 1) as f64;
        sum += power / denom;
        power *= t2;
        k += 1;
    }
    2.0 * sum + (exp_i as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 20.0 {
        return 1.0;
    }
    if x < -20.0 {
        return -1.0;
    }
    let e2 = exp_f64(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let half_pi = PI * 0.5;
    let k = round_f64(x / half_pi);
    let r = x - k * half_pi;
    let r2 = r * r;
    let s = r
        * (1.0
            - r2 / 6.0
                * (1.0 - r2 / 20.0 * (1.0 - r2 / 42.0 * (1.0 - r2 / 72.0 * (1.0 - r2 / 110.0)))));
    let c = 1.0
        - r2 * 0.5
            * (1.0
                - r2 / 12.0
                    * (1.0
                        - r2 / 30.0 * (1.0 - r2 / 56.0 * (1.0 - r2 / 90.0 * (1.0 - r2 / 132.0)))));
    let q = (k as i64).rem_euclid(4);
    match q {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

#[cfg(test)]
mod tests;
