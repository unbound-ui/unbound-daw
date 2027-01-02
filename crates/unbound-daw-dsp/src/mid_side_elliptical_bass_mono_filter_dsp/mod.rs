#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, LN_2, LN_10, PI};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CUTOFF_HZ: f32 = 15.0;
const MAX_CUTOFF_NYQUIST_RATIO: f32 = 0.45;
const MAX_SMOOTHING_MS: f32 = 200.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const RMS_SILENCE_EPSILON: f64 = 1.0e-12;
const MAX_ATTENUATION_DB: f32 = 120.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterSlope {
    Order1Db6,
    Order2Db12,
    Order4Db24,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EllipticalBassMonoConfig {
    pub sample_rate_hz: f32,
    pub cutoff_hz: f32,
    pub slope: FilterSlope,
    pub phase_align_mid: bool,
    pub mono_convergence: f32,
    pub smoothing_ms: f32,
}

impl EllipticalBassMonoConfig {
    pub fn mastering_default(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            cutoff_hz: 120.0,
            slope: FilterSlope::Order4Db24,
            phase_align_mid: true,
            mono_convergence: 1.0,
            smoothing_ms: 10.0,
        }
    }

    pub fn validate(&self) -> Result<(), EllipticalBassMonoError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(EllipticalBassMonoError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        let max_cutoff_hz = self.sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff_hz
        {
            return Err(EllipticalBassMonoError::InvalidCutoffFrequency {
                cutoff_hz: self.cutoff_hz,
                max_cutoff_hz,
            });
        }
        if !self.mono_convergence.is_finite()
            || self.mono_convergence < 0.0
            || self.mono_convergence > 1.0
        {
            return Err(EllipticalBassMonoError::InvalidConvergenceRatio {
                ratio: self.mono_convergence,
            });
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(EllipticalBassMonoError::InvalidSmoothingTime {
                smoothing_ms: self.smoothing_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EllipticalBassMonoError {
    InvalidSampleRate { sample_rate_hz: f32 },
    InvalidCutoffFrequency { cutoff_hz: f32, max_cutoff_hz: f32 },
    InvalidConvergenceRatio { ratio: f32 },
    InvalidSmoothingTime { smoothing_ms: f32 },
    BufferLengthMismatch { left_len: usize, right_len: usize },
}

impl fmt::Display for EllipticalBassMonoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率无效（{sample_rate_hz} Hz）：必须为有限值且位于 8000 Hz 至 384000 Hz 之间"
            ),
            Self::InvalidCutoffFrequency {
                cutoff_hz,
                max_cutoff_hz,
            } => write!(
                f,
                "截止频率无效（{cutoff_hz} Hz）：必须为有限值且位于 15 Hz 至 {max_cutoff_hz} Hz 之间"
            ),
            Self::InvalidConvergenceRatio { ratio } => write!(
                f,
                "低频单声道收敛比例无效（{ratio}）：必须为有限值且位于 0.0 至 1.0 之间"
            ),
            Self::InvalidSmoothingTime { smoothing_ms } => write!(
                f,
                "参数平滑时间无效（{smoothing_ms} 毫秒）：必须为有限值且位于 0.0 毫秒至 200.0 毫秒之间"
            ),
            Self::BufferLengthMismatch {
                left_len,
                right_len,
            } => write!(
                f,
                "左右声道缓冲区长度不一致：左声道 {left_len} 采样，右声道 {right_len} 采样"
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockMetrics {
    pub processed_frames: usize,
    pub stereo_correlation: f32,
    pub input_side_rms: f32,
    pub output_side_rms: f32,
    pub output_mid_rms: f32,
    pub side_attenuation_db: f32,
    pub bass_mono_convergence_ratio: f32,
    pub non_finite_sanitized_count: usize,
}

impl Default for BlockMetrics {
    fn default() -> Self {
        Self {
            processed_frames: 0,
            stereo_correlation: 0.0,
            input_side_rms: 0.0,
            output_side_rms: 0.0,
            output_mid_rms: 0.0,
            side_attenuation_db: 0.0,
            bass_mono_convergence_ratio: 0.0,
            non_finite_sanitized_count: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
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

    fn first_order_highpass(k: f64) -> Self {
        let norm = 1.0 / (1.0 + k);
        Self {
            b0: norm,
            b1: -norm,
            b2: 0.0,
            a1: (k - 1.0) * norm,
            a2: 0.0,
        }
    }

    fn second_order_butterworth_highpass(k: f64) -> Self {
        let k2 = k * k;
        let inv_q = 1.0 / FRAC_1_SQRT_2;
        let norm = 1.0 / (1.0 + k * inv_q + k2);
        Self {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - k * inv_q + k2) * norm,
        }
    }

    fn first_order_allpass_high_aligned(k: f64) -> Self {
        let a = (k - 1.0) / (k + 1.0);
        Self {
            b0: -a,
            b1: -1.0,
            b2: 0.0,
            a1: a,
            a2: 0.0,
        }
    }

    fn second_order_butterworth_allpass(k: f64) -> Self {
        let k2 = k * k;
        let inv_q = 1.0 / FRAC_1_SQRT_2;
        let norm = 1.0 / (1.0 + k * inv_q + k2);
        let a1 = 2.0 * (k2 - 1.0) * norm;
        let a2 = (1.0 - k * inv_q + k2) * norm;
        Self {
            b0: a2,
            b1: a1,
            b2: 1.0,
            a1,
            a2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn process(&mut self, input: f64, c: BiquadCoeffs) -> f64 {
        let out = c.b0 * input + self.z1;
        let next_z1 = c.b1 * input - c.a1 * out + self.z2;
        let next_z2 = c.b2 * input - c.a2 * out;
        if !next_z1.is_finite()
            || !next_z2.is_finite()
            || (next_z1.abs() < DENORMAL_THRESHOLD && next_z2.abs() < DENORMAL_THRESHOLD)
        {
            self.z1 = 0.0;
            self.z2 = 0.0;
        } else {
            self.z1 = next_z1;
            self.z2 = next_z2;
        }
        flush_denormal(out)
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct MidSideEllipticalBassMonoFilter {
    config: EllipticalBassMonoConfig,
    side_stage1_coeffs: BiquadCoeffs,
    side_stage2_coeffs: BiquadCoeffs,
    mid_allpass_coeffs: BiquadCoeffs,
    side_stage1_state: BiquadState,
    side_stage2_state: BiquadState,
    mid_allpass_state: BiquadState,
    current_convergence: f64,
    target_convergence: f64,
    smoothing_coeff: f64,
    last_metrics: BlockMetrics,
}

impl MidSideEllipticalBassMonoFilter {
    pub fn new(config: EllipticalBassMonoConfig) -> Result<Self, EllipticalBassMonoError> {
        config.validate()?;
        let (side_stage1_coeffs, side_stage2_coeffs, mid_allpass_coeffs) =
            compute_filter_bank(config.sample_rate_hz, config.cutoff_hz, config.slope);
        let smoothing_coeff = compute_smoothing_coeff(config.sample_rate_hz, config.smoothing_ms);
        let initial_convergence = config.mono_convergence as f64;
        Ok(Self {
            config,
            side_stage1_coeffs,
            side_stage2_coeffs,
            mid_allpass_coeffs,
            side_stage1_state: BiquadState::zero(),
            side_stage2_state: BiquadState::zero(),
            mid_allpass_state: BiquadState::zero(),
            current_convergence: initial_convergence,
            target_convergence: initial_convergence,
            smoothing_coeff,
            last_metrics: BlockMetrics::default(),
        })
    }

    pub fn config(&self) -> EllipticalBassMonoConfig {
        self.config
    }

    pub fn last_metrics(&self) -> BlockMetrics {
        self.last_metrics
    }

    pub fn reset(&mut self) {
        self.side_stage1_state.reset();
        self.side_stage2_state.reset();
        self.mid_allpass_state.reset();
        self.current_convergence = self.target_convergence;
        self.last_metrics = BlockMetrics::default();
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f32) -> Result<(), EllipticalBassMonoError> {
        let mut next = self.config;
        next.cutoff_hz = cutoff_hz;
        next.validate()?;
        let (s1, s2, mid_ap) = compute_filter_bank(next.sample_rate_hz, next.cutoff_hz, next.slope);
        self.config = next;
        self.side_stage1_coeffs = s1;
        self.side_stage2_coeffs = s2;
        self.mid_allpass_coeffs = mid_ap;
        Ok(())
    }

    pub fn set_slope(&mut self, slope: FilterSlope) {
        if self.config.slope == slope {
            return;
        }
        self.config.slope = slope;
        let (s1, s2, mid_ap) =
            compute_filter_bank(self.config.sample_rate_hz, self.config.cutoff_hz, slope);
        self.side_stage1_coeffs = s1;
        self.side_stage2_coeffs = s2;
        self.mid_allpass_coeffs = mid_ap;
        self.side_stage1_state.reset();
        self.side_stage2_state.reset();
        self.mid_allpass_state.reset();
    }

    pub fn set_phase_align_mid(&mut self, enabled: bool) {
        self.config.phase_align_mid = enabled;
    }

    pub fn set_mono_convergence(&mut self, ratio: f32) -> Result<(), EllipticalBassMonoError> {
        if !ratio.is_finite() || ratio < 0.0 || ratio > 1.0 {
            return Err(EllipticalBassMonoError::InvalidConvergenceRatio { ratio });
        }
        self.config.mono_convergence = ratio;
        self.target_convergence = ratio as f64;
        if self.smoothing_coeff >= 1.0 {
            self.current_convergence = self.target_convergence;
        }
        Ok(())
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f32) -> Result<(), EllipticalBassMonoError> {
        if !smoothing_ms.is_finite() || smoothing_ms < 0.0 || smoothing_ms > MAX_SMOOTHING_MS {
            return Err(EllipticalBassMonoError::InvalidSmoothingTime { smoothing_ms });
        }
        self.config.smoothing_ms = smoothing_ms;
        self.smoothing_coeff = compute_smoothing_coeff(self.config.sample_rate_hz, smoothing_ms);
        if self.smoothing_coeff >= 1.0 {
            self.current_convergence = self.target_convergence;
        }
        Ok(())
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (clean_l, _) = sanitize_sample(left);
        let (clean_r, _) = sanitize_sample(right);
        let (out_l, out_r, _, _, _) = self.process_clean_frame(clean_l, clean_r);
        (out_l as f32, out_r as f32)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<BlockMetrics, EllipticalBassMonoError> {
        if left.len() != right.len() {
            return Err(EllipticalBassMonoError::BufferLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        let frames = left.len();
        if frames == 0 {
            let empty = BlockMetrics::default();
            self.last_metrics = empty;
            return Ok(empty);
        }

        let mut sum_lr = 0.0_f64;
        let mut sum_ll = 0.0_f64;
        let mut sum_rr = 0.0_f64;
        let mut sum_in_side_sq = 0.0_f64;
        let mut sum_out_side_sq = 0.0_f64;
        let mut sum_out_mid_sq = 0.0_f64;
        let mut sanitized_count = 0_usize;

        for idx in 0..frames {
            let (clean_l, bad_l) = sanitize_sample(left[idx]);
            let (clean_r, bad_r) = sanitize_sample(right[idx]);
            if bad_l {
                sanitized_count += 1;
            }
            if bad_r {
                sanitized_count += 1;
            }

            let (out_l, out_r, in_side, out_mid, out_side) =
                self.process_clean_frame(clean_l, clean_r);

            left[idx] = out_l as f32;
            right[idx] = out_r as f32;

            sum_lr += out_l * out_r;
            sum_ll += out_l * out_l;
            sum_rr += out_r * out_r;
            sum_in_side_sq += in_side * in_side;
            sum_out_side_sq += out_side * out_side;
            sum_out_mid_sq += out_mid * out_mid;
        }

        let inv_n = 1.0 / (frames as f64);
        let input_side_rms = sqrt_f64(sum_in_side_sq * inv_n);
        let output_side_rms = sqrt_f64(sum_out_side_sq * inv_n);
        let output_mid_rms = sqrt_f64(sum_out_mid_sq * inv_n);

        let corr_denom = sqrt_f64(sum_ll * sum_rr);
        let stereo_correlation = if corr_denom > RMS_SILENCE_EPSILON {
            clamp_f64(sum_lr / corr_denom, -1.0, 1.0) as f32
        } else {
            0.0
        };

        let (side_attenuation_db, bass_mono_convergence_ratio) =
            if input_side_rms > RMS_SILENCE_EPSILON {
                let ratio = output_side_rms / input_side_rms;
                let atten_db = if ratio <= RMS_SILENCE_EPSILON {
                    MAX_ATTENUATION_DB
                } else {
                    let db = -20.0 * log10_f64(ratio);
                    clamp_f64(db, -MAX_ATTENUATION_DB as f64, MAX_ATTENUATION_DB as f64) as f32
                };
                let conv = clamp_f64(1.0 - ratio, 0.0, 1.0) as f32;
                (atten_db, conv)
            } else {
                (0.0, 0.0)
            };

        let metrics = BlockMetrics {
            processed_frames: frames,
            stereo_correlation,
            input_side_rms: input_side_rms as f32,
            output_side_rms: output_side_rms as f32,
            output_mid_rms: output_mid_rms as f32,
            side_attenuation_db,
            bass_mono_convergence_ratio,
            non_finite_sanitized_count: sanitized_count,
        };
        self.last_metrics = metrics;
        Ok(metrics)
    }

    fn process_clean_frame(&mut self, left: f64, right: f64) -> (f64, f64, f64, f64, f64) {
        let (mid_in, side_in) = encode_mid_side(left, right);

        let side_s1 = self
            .side_stage1_state
            .process(side_in, self.side_stage1_coeffs);
        let side_hp = match self.config.slope {
            FilterSlope::Order4Db24 => self
                .side_stage2_state
                .process(side_s1, self.side_stage2_coeffs),
            FilterSlope::Order1Db6 | FilterSlope::Order2Db12 => side_s1,
        };

        let mid_ap = self
            .mid_allpass_state
            .process(mid_in, self.mid_allpass_coeffs);

        let diff = self.target_convergence - self.current_convergence;
        if diff.abs() <= DENORMAL_THRESHOLD {
            self.current_convergence = self.target_convergence;
        } else {
            self.current_convergence = clamp_f64(
                self.current_convergence + self.smoothing_coeff * diff,
                0.0,
                1.0,
            );
        }

        let side_out = flush_denormal(side_in + self.current_convergence * (side_hp - side_in));
        let mid_out = if self.config.phase_align_mid {
            mid_ap
        } else {
            mid_in
        };

        let (out_l, out_r) = decode_mid_side(mid_out, side_out);
        (
            flush_denormal(out_l),
            flush_denormal(out_r),
            side_in,
            mid_out,
            side_out,
        )
    }
}

pub fn encode_mid_side(left: f64, right: f64) -> (f64, f64) {
    (0.5 * (left + right), 0.5 * (left - right))
}

pub fn decode_mid_side(mid: f64, side: f64) -> (f64, f64) {
    (mid + side, mid - side)
}

fn compute_filter_bank(
    sample_rate_hz: f32,
    cutoff_hz: f32,
    slope: FilterSlope,
) -> (BiquadCoeffs, BiquadCoeffs, BiquadCoeffs) {
    let omega = PI * (cutoff_hz as f64) / (sample_rate_hz as f64);
    let k = tan_f64(omega);
    match slope {
        FilterSlope::Order1Db6 => (
            BiquadCoeffs::first_order_highpass(k),
            BiquadCoeffs::identity(),
            BiquadCoeffs::first_order_allpass_high_aligned(k),
        ),
        FilterSlope::Order2Db12 => (
            BiquadCoeffs::second_order_butterworth_highpass(k),
            BiquadCoeffs::identity(),
            BiquadCoeffs::first_order_allpass_high_aligned(k),
        ),
        FilterSlope::Order4Db24 => {
            let hp = BiquadCoeffs::second_order_butterworth_highpass(k);
            let ap = BiquadCoeffs::second_order_butterworth_allpass(k);
            (hp, hp, ap)
        }
    }
}

fn compute_smoothing_coeff(sample_rate_hz: f32, smoothing_ms: f32) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = (smoothing_ms as f64) * 0.001 * (sample_rate_hz as f64);
    if tau_samples <= 1.0e-6 {
        return 1.0;
    }
    clamp_f64(1.0 - exp_neg_f64(-1.0 / tau_samples), 0.0, 1.0)
}

fn sanitize_sample(sample: f32) -> (f64, bool) {
    if sample.is_finite() {
        (flush_denormal(sample as f64), false)
    } else {
        (0.0, true)
    }
}

fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn sin_cos_small_f64(u: f64) -> (f64, f64) {
    let u2 = u * u;
    let s = u
        * (1.0
            + u2 * (-1.0 / 6.0
                + u2 * (1.0 / 120.0
                    + u2 * (-1.0 / 5_040.0
                        + u2 * (1.0 / 362_880.0
                            + u2 * (-1.0 / 39_916_800.0 + u2 * (1.0 / 6_227_020_800.0)))))));
    let c = 1.0
        + u2 * (-0.5
            + u2 * (1.0 / 24.0
                + u2 * (-1.0 / 720.0
                    + u2 * (1.0 / 40_320.0
                        + u2 * (-1.0 / 3_628_800.0 + u2 * (1.0 / 479_001_600.0))))));
    (s, c)
}

fn tan_f64(x: f64) -> f64 {
    if x <= FRAC_PI_4 {
        let (s, c) = sin_cos_small_f64(x);
        s / c
    } else {
        let u = FRAC_PI_2 - x;
        let (s, c) = sin_cos_small_f64(u);
        c / s
    }
}

fn exp_neg_f64(x: f64) -> f64 {
    if x >= 0.0 {
        return 1.0;
    }
    if x <= -700.0 {
        return 0.0;
    }
    let k = ((-x / LN_2) + 0.5) as i64;
    if k >= 1022 {
        return 0.0;
    }
    let r = x + (k as f64) * LN_2;
    let exp_r = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0
                            + r * (1.0 / 720.0
                                + r * (1.0 / 5_040.0
                                    + r * (1.0 / 40_320.0
                                        + r * (1.0 / 362_880.0 + r * (1.0 / 3_628_800.0))))))))));
    let scale = f64::from_bits(((1023_i64 - k) as u64) << 52);
    exp_r * scale
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let init_bits = (x.to_bits() >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1);
    let mut guess = f64::from_bits(init_bits);
    let mut i = 0;
    while i < 6 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 52) & 0x7ff) as i64) - 1023;
    let mantissa = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52));
    let y = (mantissa - 1.0) / (mantissa + 1.0);
    let y2 = y * y;
    let series = 2.0
        * y
        * (1.0
            + y2 * (1.0 / 3.0
                + y2 * (1.0 / 5.0
                    + y2 * (1.0 / 7.0
                        + y2 * (1.0 / 9.0 + y2 * (1.0 / 11.0 + y2 * (1.0 / 13.0)))))));
    series + (exp as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

#[cfg(test)]
mod tests;
