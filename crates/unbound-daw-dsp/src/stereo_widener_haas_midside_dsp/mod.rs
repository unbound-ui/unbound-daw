#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;

const MIN_HAAS_DELAY_MS: f32 = 0.0;
const MAX_HAAS_DELAY_MS: f32 = 40.0;

const MIN_WIDTH: f32 = 0.0;
const MAX_WIDTH: f32 = 2.0;

const MIN_MID_GAIN: f32 = 0.0;
const MAX_MID_GAIN: f32 = 2.0;

const MIN_CROSSOVER_HZ: f32 = 40.0;
const MAX_CROSSOVER_HZ: f32 = 1_000.0;
const DEFAULT_CROSSOVER_HZ: f32 = 160.0;

const MIN_CORRELATION_WINDOW_SAMPLES: usize = 32;
const MAX_CORRELATION_WINDOW_SAMPLES: usize = 2048;
const DEFAULT_CORRELATION_WINDOW_SAMPLES: usize = 512;

const MIN_PROTECT_THRESHOLD: f32 = -0.95;
const MAX_PROTECT_THRESHOLD: f32 = 0.85;
const DEFAULT_PROTECT_THRESHOLD: f32 = 0.0;

const MIN_ATTACK_MS: f32 = 0.5;
const MAX_ATTACK_MS: f32 = 200.0;
const DEFAULT_ATTACK_MS: f32 = 8.0;

const MIN_RELEASE_MS: f32 = 5.0;
const MAX_RELEASE_MS: f32 = 2_000.0;
const DEFAULT_RELEASE_MS: f32 = 120.0;

const MIN_MIX: f32 = 0.0;
const MAX_MIX: f32 = 1.0;

const MIN_OUTPUT_GAIN: f32 = 0.0;
const MAX_OUTPUT_GAIN: f32 = 2.0;

const HAAS_RING_CAPACITY: usize = 8192;
const HAAS_RING_MASK: usize = HAAS_RING_CAPACITY - 1;

const DENORMAL_THRESHOLD: f32 = 1.0e-24;
const CORRELATION_EPS: f32 = 1.0e-12;
const PI_F32: f32 = core::f32::consts::PI;
const LN2_F32: f32 = core::f32::consts::LN_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoWidenerError {
    InvalidSampleRate,
    InvalidHaasDelay,
    InvalidWidth,
    InvalidMidGain,
    InvalidCrossoverFreq,
    InvalidCorrelationWindow,
    InvalidProtectThreshold,
    InvalidEnvelopeTime,
    InvalidMix,
    InvalidOutputGain,
    BufferLengthMismatch,
}

impl fmt::Display for StereoWidenerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                f.write_str("采样率无效，必须为 8000.0 至 192000.0 Hz 之间的有限值")
            }
            Self::InvalidHaasDelay => {
                f.write_str("Haas 延迟参数无效，左右声道延迟必须为 0.0 至 40.0 ms 之间的有限值")
            }
            Self::InvalidWidth => f.write_str("立体声宽度参数无效，必须为 0.0 至 2.0 之间的有限值"),
            Self::InvalidMidGain => {
                f.write_str("中置通道增益参数无效，必须为 0.0 至 2.0 之间的有限值")
            }
            Self::InvalidCrossoverFreq => f.write_str(
                "低频居中分频点无效，必须为 40.0 至 1000.0 Hz 之间的有限值且低于奈奎斯特频率的 40%",
            ),
            Self::InvalidCorrelationWindow => {
                f.write_str("相位相关性滑窗长度无效，必须为 32 至 2048 采样点")
            }
            Self::InvalidProtectThreshold => {
                f.write_str("单声道兼容保护阈值无效，必须为 -0.95 至 0.85 之间的有限值")
            }
            Self::InvalidEnvelopeTime => f.write_str(
                "单声道兼容保护包络时间无效，启动须在 0.5 至 200.0 ms、释放须在 5.0 至 2000.0 ms",
            ),
            Self::InvalidMix => f.write_str("干湿比参数无效，必须为 0.0 至 1.0 之间的有限值"),
            Self::InvalidOutputGain => {
                f.write_str("输出增益参数无效，必须为 0.0 至 2.0 之间的有限值")
            }
            Self::BufferLengthMismatch => {
                f.write_str("左右声道音频缓冲区长度不一致，无法执行块处理")
            }
        }
    }
}

impl core::error::Error for StereoWidenerError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoWidenerConfig {
    pub sample_rate_hz: f32,
    pub haas_left_ms: f32,
    pub haas_right_ms: f32,
    pub width: f32,
    pub mid_gain: f32,
    pub low_mono_enabled: bool,
    pub low_mono_crossover_hz: f32,
    pub correlation_window_samples: usize,
    pub mono_protect_enabled: bool,
    pub mono_protect_threshold: f32,
    pub mono_protect_attack_ms: f32,
    pub mono_protect_release_ms: f32,
    pub mix: f32,
    pub output_gain: f32,
}

impl Default for StereoWidenerConfig {
    fn default() -> Self {
        Self::new_default(DEFAULT_SAMPLE_RATE_HZ)
    }
}

impl StereoWidenerConfig {
    pub fn new_default(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            haas_left_ms: 0.0,
            haas_right_ms: 0.0,
            width: 1.0,
            mid_gain: 1.0,
            low_mono_enabled: true,
            low_mono_crossover_hz: DEFAULT_CROSSOVER_HZ,
            correlation_window_samples: DEFAULT_CORRELATION_WINDOW_SAMPLES,
            mono_protect_enabled: true,
            mono_protect_threshold: DEFAULT_PROTECT_THRESHOLD,
            mono_protect_attack_ms: DEFAULT_ATTACK_MS,
            mono_protect_release_ms: DEFAULT_RELEASE_MS,
            mix: 1.0,
            output_gain: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), StereoWidenerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(StereoWidenerError::InvalidSampleRate);
        }
        if !self.haas_left_ms.is_finite()
            || !self.haas_right_ms.is_finite()
            || self.haas_left_ms < MIN_HAAS_DELAY_MS
            || self.haas_left_ms > MAX_HAAS_DELAY_MS
            || self.haas_right_ms < MIN_HAAS_DELAY_MS
            || self.haas_right_ms > MAX_HAAS_DELAY_MS
        {
            return Err(StereoWidenerError::InvalidHaasDelay);
        }
        if !self.width.is_finite() || self.width < MIN_WIDTH || self.width > MAX_WIDTH {
            return Err(StereoWidenerError::InvalidWidth);
        }
        if !self.mid_gain.is_finite()
            || self.mid_gain < MIN_MID_GAIN
            || self.mid_gain > MAX_MID_GAIN
        {
            return Err(StereoWidenerError::InvalidMidGain);
        }
        let max_safe_xover = self.sample_rate_hz * 0.2;
        if !self.low_mono_crossover_hz.is_finite()
            || self.low_mono_crossover_hz < MIN_CROSSOVER_HZ
            || self.low_mono_crossover_hz > MAX_CROSSOVER_HZ
            || self.low_mono_crossover_hz > max_safe_xover
        {
            return Err(StereoWidenerError::InvalidCrossoverFreq);
        }
        if self.correlation_window_samples < MIN_CORRELATION_WINDOW_SAMPLES
            || self.correlation_window_samples > MAX_CORRELATION_WINDOW_SAMPLES
        {
            return Err(StereoWidenerError::InvalidCorrelationWindow);
        }
        if !self.mono_protect_threshold.is_finite()
            || self.mono_protect_threshold < MIN_PROTECT_THRESHOLD
            || self.mono_protect_threshold > MAX_PROTECT_THRESHOLD
        {
            return Err(StereoWidenerError::InvalidProtectThreshold);
        }
        if !self.mono_protect_attack_ms.is_finite()
            || !self.mono_protect_release_ms.is_finite()
            || self.mono_protect_attack_ms < MIN_ATTACK_MS
            || self.mono_protect_attack_ms > MAX_ATTACK_MS
            || self.mono_protect_release_ms < MIN_RELEASE_MS
            || self.mono_protect_release_ms > MAX_RELEASE_MS
        {
            return Err(StereoWidenerError::InvalidEnvelopeTime);
        }
        if !self.mix.is_finite() || self.mix < MIN_MIX || self.mix > MAX_MIX {
            return Err(StereoWidenerError::InvalidMix);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < MIN_OUTPUT_GAIN
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(StereoWidenerError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoWidenerTelemetry {
    pub phase_correlation: f32,
    pub detector_correlation: f32,
    pub effective_width: f32,
    pub protection_scale: f32,
    pub protection_active: bool,
    pub mono_sum_peak: f32,
    pub stereo_peak: f32,
    pub sanitized_sample_count: u64,
    pub processed_frames: u64,
}

impl Default for StereoWidenerTelemetry {
    fn default() -> Self {
        Self {
            phase_correlation: 1.0,
            detector_correlation: 1.0,
            effective_width: 1.0,
            protection_scale: 1.0,
            protection_active: false,
            mono_sum_peak: 0.0,
            stereo_peak: 0.0,
            sanitized_sample_count: 0,
            processed_frames: 0,
        }
    }
}

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

#[inline]
fn sanitize_sample(x: f32, sanitized_counter: &mut u64) -> f32 {
    if !x.is_finite() {
        *sanitized_counter = sanitized_counter.saturating_add(1);
        0.0
    } else if x != 0.0 && abs_f32(x) < DENORMAL_THRESHOLD {
        *sanitized_counter = sanitized_counter.saturating_add(1);
        0.0
    } else {
        x
    }
}

fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let half_bits = (x.to_bits() >> 1).wrapping_add(0x1fc0_0000);
    let mut y = f32::from_bits(half_bits);
    let mut i = 0usize;
    while i < 4 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn exp_neg_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 1.0;
    }
    if x >= 24.0 {
        return 0.0;
    }
    let k_f = x / LN2_F32;
    let k = k_f as u32;
    let r = x - (k as f32) * LN2_F32;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r3 * r3;
    let r7 = r6 * r;
    let poly = 1.0 - r + r2 * 0.5 - r3 * (1.0 / 6.0) + r4 * (1.0 / 24.0) - r5 * (1.0 / 120.0)
        + r6 * (1.0 / 720.0)
        - r7 * (1.0 / 5040.0);
    let scale = f32::from_bits((127u32.saturating_sub(k)) << 23);
    (poly * scale).clamp(0.0, 1.0)
}

fn tan_pi_ratio_f32(ratio: f32) -> f32 {
    let clamped = ratio.clamp(1.0e-5, 0.45);
    let x = PI_F32 * clamped;
    let x2 = x * x;
    let x3 = x2 * x;
    let x4 = x2 * x2;
    let x5 = x4 * x;
    let x6 = x3 * x3;
    let x7 = x6 * x;
    let x8 = x4 * x4;
    let x9 = x8 * x;
    let sin_x =
        x - x3 * (1.0 / 6.0) + x5 * (1.0 / 120.0) - x7 * (1.0 / 5040.0) + x9 * (1.0 / 362_880.0);
    let cos_x = 1.0 - x2 * 0.5 + x4 * (1.0 / 24.0) - x6 * (1.0 / 720.0) + x8 * (1.0 / 40_320.0);
    sin_x / cos_x.max(1.0e-6)
}

fn time_constant_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let tau_samples = (time_ms * 0.001 * sample_rate_hz).max(1.0);
    (1.0 - exp_neg_f32(1.0 / tau_samples)).clamp(0.0, 1.0)
}

struct HaasDelayLine {
    buf: [f32; HAAS_RING_CAPACITY],
    write_pos: usize,
}

impl HaasDelayLine {
    fn new() -> Self {
        Self {
            buf: [0.0; HAAS_RING_CAPACITY],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.write_pos = 0;
    }

    fn process_sample(&mut self, input: f32, delay_samples: f32) -> f32 {
        self.buf[self.write_pos] = input;
        let max_delay = (HAAS_RING_CAPACITY - 2) as f32;
        let clamped_delay = delay_samples.clamp(0.0, max_delay);
        let out = if clamped_delay <= 0.0 {
            input
        } else {
            let int_delay = clamped_delay as usize;
            let frac = clamped_delay - (int_delay as f32);
            let idx0 = self.write_pos.wrapping_sub(int_delay) & HAAS_RING_MASK;
            let idx1 = self.write_pos.wrapping_sub(int_delay + 1) & HAAS_RING_MASK;
            let s0 = self.buf[idx0];
            let s1 = self.buf[idx1];
            s0 + (s1 - s0) * frac
        };
        self.write_pos = (self.write_pos + 1) & HAAS_RING_MASK;
        flush_denormal(out)
    }
}

struct Lr2Crossover {
    ic1eq: f32,
    ic2eq: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}

impl Lr2Crossover {
    fn new(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let mut xover = Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
        };
        xover.update_coeffs(sample_rate_hz, cutoff_hz);
        xover
    }

    fn update_coeffs(&mut self, sample_rate_hz: f32, cutoff_hz: f32) {
        let g = tan_pi_ratio_f32(cutoff_hz / sample_rate_hz);
        let a1 = 1.0 / (1.0 + g * (g + 2.0));
        let a2 = g * a1;
        let a3 = g * a2;
        self.a1 = a1;
        self.a2 = a2;
        self.a3 = a3;
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    fn split(&mut self, x: f32) -> (f32, f32) {
        let v3 = x - self.ic2eq;
        let v1 = self.a1 * self.ic1eq + self.a2 * v3;
        let v2 = self.ic2eq + self.a2 * self.ic1eq + self.a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        let low = flush_denormal(v2);
        let high = flush_denormal(-(x - 2.0 * v1 - v2));
        (low, high)
    }
}

struct SlidingPhaseCorrelator {
    lr_ring: [f32; MAX_CORRELATION_WINDOW_SAMPLES],
    ll_ring: [f32; MAX_CORRELATION_WINDOW_SAMPLES],
    rr_ring: [f32; MAX_CORRELATION_WINDOW_SAMPLES],
    window_len: usize,
    cursor: usize,
    filled: usize,
    recompute_countdown: usize,
    sum_lr: f32,
    sum_ll: f32,
    sum_rr: f32,
    last_correlation: f32,
}

impl SlidingPhaseCorrelator {
    fn new(window_len: usize) -> Self {
        let clamped = window_len.clamp(
            MIN_CORRELATION_WINDOW_SAMPLES,
            MAX_CORRELATION_WINDOW_SAMPLES,
        );
        Self {
            lr_ring: [0.0; MAX_CORRELATION_WINDOW_SAMPLES],
            ll_ring: [0.0; MAX_CORRELATION_WINDOW_SAMPLES],
            rr_ring: [0.0; MAX_CORRELATION_WINDOW_SAMPLES],
            window_len: clamped,
            cursor: 0,
            filled: 0,
            recompute_countdown: clamped,
            sum_lr: 0.0,
            sum_ll: 0.0,
            sum_rr: 0.0,
            last_correlation: 1.0,
        }
    }

    fn set_window_len(&mut self, window_len: usize) {
        let clamped = window_len.clamp(
            MIN_CORRELATION_WINDOW_SAMPLES,
            MAX_CORRELATION_WINDOW_SAMPLES,
        );
        if clamped != self.window_len {
            self.window_len = clamped;
            self.reset();
        }
    }

    fn reset(&mut self) {
        self.lr_ring.fill(0.0);
        self.ll_ring.fill(0.0);
        self.rr_ring.fill(0.0);
        self.cursor = 0;
        self.filled = 0;
        self.recompute_countdown = self.window_len;
        self.sum_lr = 0.0;
        self.sum_ll = 0.0;
        self.sum_rr = 0.0;
        self.last_correlation = 1.0;
    }

    fn push(&mut self, left: f32, right: f32) -> f32 {
        let lr = left * right;
        let ll = left * left;
        let rr = right * right;

        if self.filled < self.window_len {
            self.sum_lr += lr;
            self.sum_ll += ll;
            self.sum_rr += rr;
            self.filled += 1;
        } else {
            self.sum_lr += lr - self.lr_ring[self.cursor];
            self.sum_ll += ll - self.ll_ring[self.cursor];
            self.sum_rr += rr - self.rr_ring[self.cursor];
        }

        self.lr_ring[self.cursor] = lr;
        self.ll_ring[self.cursor] = ll;
        self.rr_ring[self.cursor] = rr;

        self.cursor += 1;
        if self.cursor >= self.window_len {
            self.cursor = 0;
        }

        self.recompute_countdown = self.recompute_countdown.saturating_sub(1);
        if self.recompute_countdown == 0 {
            let mut acc_lr = 0.0_f32;
            let mut acc_ll = 0.0_f32;
            let mut acc_rr = 0.0_f32;
            let mut i = 0usize;
            while i < self.filled {
                acc_lr += self.lr_ring[i];
                acc_ll += self.ll_ring[i];
                acc_rr += self.rr_ring[i];
                i += 1;
            }
            self.sum_lr = acc_lr;
            self.sum_ll = acc_ll;
            self.sum_rr = acc_rr;
            self.recompute_countdown = self.window_len;
        }

        let energy_prod = self.sum_ll.max(0.0) * self.sum_rr.max(0.0);
        let denom = sqrt_f32(energy_prod);
        let corr = if denom <= CORRELATION_EPS {
            1.0
        } else {
            (self.sum_lr / denom).clamp(-1.0, 1.0)
        };
        self.last_correlation = corr;
        corr
    }
}

pub struct StereoWidenerDsp {
    config: StereoWidenerConfig,
    haas_left: HaasDelayLine,
    haas_right: HaasDelayLine,
    xover_left: Lr2Crossover,
    xover_right: Lr2Crossover,
    detector_correlator: SlidingPhaseCorrelator,
    output_correlator: SlidingPhaseCorrelator,
    attack_coeff: f32,
    release_coeff: f32,
    protection_scale: f32,
    telemetry: StereoWidenerTelemetry,
}

impl StereoWidenerDsp {
    pub fn new(config: StereoWidenerConfig) -> Result<Self, StereoWidenerError> {
        config.validate()?;
        let attack_coeff =
            time_constant_coeff(config.mono_protect_attack_ms, config.sample_rate_hz);
        let release_coeff =
            time_constant_coeff(config.mono_protect_release_ms, config.sample_rate_hz);
        let mut telemetry = StereoWidenerTelemetry::default();
        telemetry.effective_width = config.width;
        Ok(Self {
            config,
            haas_left: HaasDelayLine::new(),
            haas_right: HaasDelayLine::new(),
            xover_left: Lr2Crossover::new(config.sample_rate_hz, config.low_mono_crossover_hz),
            xover_right: Lr2Crossover::new(config.sample_rate_hz, config.low_mono_crossover_hz),
            detector_correlator: SlidingPhaseCorrelator::new(config.correlation_window_samples),
            output_correlator: SlidingPhaseCorrelator::new(config.correlation_window_samples),
            attack_coeff,
            release_coeff,
            protection_scale: 1.0,
            telemetry,
        })
    }

    pub fn set_config(&mut self, config: StereoWidenerConfig) -> Result<(), StereoWidenerError> {
        config.validate()?;
        self.config = config;
        self.xover_left
            .update_coeffs(config.sample_rate_hz, config.low_mono_crossover_hz);
        self.xover_right
            .update_coeffs(config.sample_rate_hz, config.low_mono_crossover_hz);
        self.detector_correlator
            .set_window_len(config.correlation_window_samples);
        self.output_correlator
            .set_window_len(config.correlation_window_samples);
        self.attack_coeff =
            time_constant_coeff(config.mono_protect_attack_ms, config.sample_rate_hz);
        self.release_coeff =
            time_constant_coeff(config.mono_protect_release_ms, config.sample_rate_hz);
        if !config.mono_protect_enabled {
            self.protection_scale = 1.0;
            self.telemetry.protection_scale = 1.0;
            self.telemetry.protection_active = false;
        }
        self.telemetry.effective_width = config.width * self.protection_scale;
        Ok(())
    }

    pub fn config(&self) -> StereoWidenerConfig {
        self.config
    }

    pub fn telemetry(&self) -> StereoWidenerTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.haas_left.reset();
        self.haas_right.reset();
        self.xover_left.reset();
        self.xover_right.reset();
        self.detector_correlator.reset();
        self.output_correlator.reset();
        self.protection_scale = 1.0;
        self.telemetry = StereoWidenerTelemetry {
            effective_width: self.config.width,
            ..StereoWidenerTelemetry::default()
        };
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let l_in = sanitize_sample(left, &mut self.telemetry.sanitized_sample_count);
        let r_in = sanitize_sample(right, &mut self.telemetry.sanitized_sample_count);

        let (low_mono, l_high, r_high) = if self.config.low_mono_enabled {
            let (l_low, l_hi) = self.xover_left.split(l_in);
            let (r_low, r_hi) = self.xover_right.split(r_in);
            (0.5 * (l_low + r_low), l_hi, r_hi)
        } else {
            (0.0, l_in, r_in)
        };

        let delay_l = self.config.haas_left_ms * 0.001 * self.config.sample_rate_hz;
        let delay_r = self.config.haas_right_ms * 0.001 * self.config.sample_rate_hz;
        let haas_l = self.haas_left.process_sample(l_high, delay_l);
        let haas_r = self.haas_right.process_sample(r_high, delay_r);

        let mid_raw = 0.5 * (haas_l + haas_r);
        let side_raw = 0.5 * (haas_l - haas_r);
        let mid_scaled = mid_raw * self.config.mid_gain;

        let nominal_side = side_raw * self.config.width;
        let probe_l = low_mono + (mid_scaled + nominal_side);
        let probe_r = low_mono + (mid_scaled - nominal_side);
        let detector_corr = self.detector_correlator.push(probe_l, probe_r);

        let target_scale = if self.config.mono_protect_enabled
            && detector_corr < self.config.mono_protect_threshold
        {
            let span = (self.config.mono_protect_threshold + 1.0).max(0.05);
            let deficit =
                ((self.config.mono_protect_threshold - detector_corr) / span).clamp(0.0, 1.0);
            (1.0 - deficit).clamp(0.0, 1.0)
        } else {
            1.0
        };

        if self.config.mono_protect_enabled {
            let coeff = if target_scale < self.protection_scale {
                self.attack_coeff
            } else {
                self.release_coeff
            };
            self.protection_scale = flush_denormal(
                self.protection_scale + coeff * (target_scale - self.protection_scale),
            )
            .clamp(0.0, 1.0);
        } else {
            self.protection_scale = 1.0;
        }

        let effective_width = self.config.width * self.protection_scale;
        let protected_side = side_raw * effective_width;
        let wet_l = low_mono + (mid_scaled + protected_side);
        let wet_r = low_mono + (mid_scaled - protected_side);

        let dry_mix = 1.0 - self.config.mix;
        let out_l =
            flush_denormal((dry_mix * l_in + self.config.mix * wet_l) * self.config.output_gain);
        let out_r =
            flush_denormal((dry_mix * r_in + self.config.mix * wet_r) * self.config.output_gain);

        let out_corr = self.output_correlator.push(out_l, out_r);
        let mono_abs = abs_f32(0.5 * (out_l + out_r));
        let stereo_abs = abs_f32(out_l).max(abs_f32(out_r));

        self.telemetry.detector_correlation = detector_corr;
        self.telemetry.phase_correlation = out_corr;
        self.telemetry.effective_width = effective_width;
        self.telemetry.protection_scale = self.protection_scale;
        self.telemetry.protection_active =
            self.config.mono_protect_enabled && self.protection_scale < 0.995;
        if mono_abs > self.telemetry.mono_sum_peak {
            self.telemetry.mono_sum_peak = mono_abs;
        }
        if stereo_abs > self.telemetry.stereo_peak {
            self.telemetry.stereo_peak = stereo_abs;
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<StereoWidenerTelemetry, StereoWidenerError> {
        if left.len() != right.len() {
            return Err(StereoWidenerError::BufferLengthMismatch);
        }
        self.telemetry.mono_sum_peak = 0.0;
        self.telemetry.stereo_peak = 0.0;
        let mut i = 0usize;
        while i < left.len() {
            let (out_l, out_r) = self.process_frame(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(self.telemetry)
    }
}
