#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_CHANNELS: usize = 16;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 1.0;
const MAX_CUTOFF_HZ: f64 = 200.0;
const DEFAULT_CUTOFF_HZ: f64 = 10.0;
const DEFAULT_BYPASS_FADE_MS: f64 = 5.0;
const MAX_BYPASS_FADE_MS: f64 = 250.0;
const DEFAULT_COEFF_SMOOTH_MS: f64 = 15.0;
const MAX_COEFF_SMOOTH_MS: f64 = 500.0;
const DENORMAL_FLUSH_THRESHOLD: f64 = 1.0e-18;
const SETTLE_EPSILON: f64 = 1.0e-9;
const MIN_POLE_R: f64 = 0.5;
const MAX_POLE_R: f64 = 0.999_999;
const Q31_SCALE_F64: f64 = 2_147_483_648.0;
const Q31_MAX_I64: i64 = 2_147_483_647;
const Q31_MIN_I64: i64 = -2_147_483_648;
const Q62_SHIFT: u32 = 31;
const Q62_ONE_I128: i128 = 1_i128 << 62;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GainCompensation {
    Direct,
    UnityNyquist,
}

impl GainCompensation {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Direct => "直通漏积分增益",
            Self::UnityNyquist => "奈奎斯特单位增益补偿",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixedNoiseShaping {
    Truncate,
    FirstOrderErrorFeedback,
}

impl FixedNoiseShaping {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Truncate => "定点直接截断",
            Self::FirstOrderErrorFeedback => "一阶误差反馈噪声整形",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcBlockerError {
    InvalidSampleRate,
    InvalidChannelCount,
    InvalidCutoffHz,
    CutoffExceedsNyquistLimit,
    InvalidBypassFadeMs,
    InvalidCoeffSmoothMs,
    InvalidPoleRadius,
    ChannelIndexOutOfRange,
    InvalidInitialDcOffset,
    EmptyBuffer,
}

impl DcBlockerError {
    pub fn as_str_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 的有限范围内",
            Self::InvalidChannelCount => "声道数量无效，必须在 1 至 16 之间",
            Self::InvalidCutoffHz => "直流阻断截止频率无效，必须在 1 Hz 至 200 Hz 的有限范围内",
            Self::CutoffExceedsNyquistLimit => "截止频率过高，必须低于采样率的四分之一",
            Self::InvalidBypassFadeMs => "旁通交叉淡化时长无效，必须在 0 ms 至 250 ms 之间",
            Self::InvalidCoeffSmoothMs => "极点系数平滑时长无效，必须在 0 ms 至 500 ms 之间",
            Self::InvalidPoleRadius => "极点半径无效，必须在 0.5 至 0.999999 之间",
            Self::ChannelIndexOutOfRange => "声道索引超出已配置范围",
            Self::InvalidInitialDcOffset => "初始直流偏置无效，必须为有限数值",
            Self::EmptyBuffer => "音频处理缓冲区长度不能为空",
        }
    }
}

impl fmt::Display for DcBlockerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlockerConfig {
    pub sample_rate_hz: f64,
    pub channels: usize,
    pub cutoff_hz: f64,
    pub bypass_fade_ms: f64,
    pub coeff_smooth_ms: f64,
    pub compensation: GainCompensation,
    pub fixed_noise_shaping: FixedNoiseShaping,
}

impl Default for DcBlockerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            channels: 2,
            cutoff_hz: DEFAULT_CUTOFF_HZ,
            bypass_fade_ms: DEFAULT_BYPASS_FADE_MS,
            coeff_smooth_ms: DEFAULT_COEFF_SMOOTH_MS,
            compensation: GainCompensation::UnityNyquist,
            fixed_noise_shaping: FixedNoiseShaping::FirstOrderErrorFeedback,
        }
    }
}

impl DcBlockerConfig {
    pub fn validate(&self) -> Result<(), DcBlockerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DcBlockerError::InvalidSampleRate);
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(DcBlockerError::InvalidChannelCount);
        }
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > MAX_CUTOFF_HZ
        {
            return Err(DcBlockerError::InvalidCutoffHz);
        }
        if self.cutoff_hz >= self.sample_rate_hz * 0.25 {
            return Err(DcBlockerError::CutoffExceedsNyquistLimit);
        }
        if !self.bypass_fade_ms.is_finite()
            || self.bypass_fade_ms < 0.0
            || self.bypass_fade_ms > MAX_BYPASS_FADE_MS
        {
            return Err(DcBlockerError::InvalidBypassFadeMs);
        }
        if !self.coeff_smooth_ms.is_finite()
            || self.coeff_smooth_ms < 0.0
            || self.coeff_smooth_ms > MAX_COEFF_SMOOTH_MS
        {
            return Err(DcBlockerError::InvalidCoeffSmoothMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlockerTelemetry {
    pub sample_rate_hz: f64,
    pub channels: usize,
    pub cutoff_hz: f64,
    pub current_pole_r: f64,
    pub target_pole_r: f64,
    pub gain_factor: f64,
    pub bypass_mix: f64,
    pub is_bypassed: bool,
    pub is_bypass_settled: bool,
    pub last_dc_estimate: f64,
    pub peak_output_abs: f64,
    pub processed_samples: u64,
    pub non_finite_sanitized_count: u64,
    pub fixed_point_saturations: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ChannelState {
    dc_state_f64: f64,
    dc_state_q62: i64,
    err_q31: i64,
    last_dc_estimate: f64,
    peak_output_abs: f64,
}

impl ChannelState {
    const fn zero() -> Self {
        Self {
            dc_state_f64: 0.0,
            dc_state_q62: 0,
            err_q31: 0,
            last_dc_estimate: 0.0,
            peak_output_abs: 0.0,
        }
    }

    fn reset(&mut self) {
        *self = Self::zero();
    }

    fn reset_to_dc(&mut self, dc_offset: f64) {
        let clamped_q31 = f64_to_q31_sat(dc_offset);
        self.dc_state_f64 = dc_offset;
        self.dc_state_q62 = (clamped_q31 as i64) << Q62_SHIFT;
        self.err_q31 = 0;
        self.last_dc_estimate = dc_offset;
        self.peak_output_abs = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct FirstOrderDcBlockerDsp {
    config: DcBlockerConfig,
    current_pole_r: f64,
    target_pole_r: f64,
    smooth_alpha: f64,
    bypassed: bool,
    bypass_mix: f64,
    bypass_step: f64,
    states: [ChannelState; MAX_CHANNELS],
    processed_samples: u64,
    non_finite_sanitized_count: u64,
    fixed_point_saturations: u64,
}

impl FirstOrderDcBlockerDsp {
    pub fn new(config: DcBlockerConfig) -> Result<Self, DcBlockerError> {
        config.validate()?;
        let pole_r = compute_pole_radius(config.cutoff_hz, config.sample_rate_hz)?;
        let smooth_alpha = compute_smoothing_alpha(config.coeff_smooth_ms, config.sample_rate_hz);
        let bypass_step = compute_bypass_step(config.bypass_fade_ms, config.sample_rate_hz);
        Ok(Self {
            config,
            current_pole_r: pole_r,
            target_pole_r: pole_r,
            smooth_alpha,
            bypassed: false,
            bypass_mix: 1.0,
            bypass_step,
            states: [ChannelState::zero(); MAX_CHANNELS],
            processed_samples: 0,
            non_finite_sanitized_count: 0,
            fixed_point_saturations: 0,
        })
    }

    pub fn config(&self) -> DcBlockerConfig {
        self.config
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), DcBlockerError> {
        if !cutoff_hz.is_finite() || cutoff_hz < MIN_CUTOFF_HZ || cutoff_hz > MAX_CUTOFF_HZ {
            return Err(DcBlockerError::InvalidCutoffHz);
        }
        if cutoff_hz >= self.config.sample_rate_hz * 0.25 {
            return Err(DcBlockerError::CutoffExceedsNyquistLimit);
        }
        self.target_pole_r = compute_pole_radius(cutoff_hz, self.config.sample_rate_hz)?;
        self.config.cutoff_hz = cutoff_hz;
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn set_bypass_immediate(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
        self.bypass_mix = if bypassed { 0.0 } else { 1.0 };
    }

    pub fn set_gain_compensation(&mut self, compensation: GainCompensation) {
        self.config.compensation = compensation;
    }

    pub fn set_fixed_noise_shaping(&mut self, shaping: FixedNoiseShaping) {
        self.config.fixed_noise_shaping = shaping;
    }

    pub fn reset(&mut self) {
        let mut idx = 0;
        while idx < self.config.channels {
            self.states[idx].reset();
            idx += 1;
        }
        self.current_pole_r = self.target_pole_r;
        self.bypass_mix = if self.bypassed { 0.0 } else { 1.0 };
        self.processed_samples = 0;
        self.non_finite_sanitized_count = 0;
        self.fixed_point_saturations = 0;
    }

    pub fn reset_channel_to_dc(
        &mut self,
        channel: usize,
        dc_offset: f64,
    ) -> Result<(), DcBlockerError> {
        if channel >= self.config.channels {
            return Err(DcBlockerError::ChannelIndexOutOfRange);
        }
        if !dc_offset.is_finite() {
            return Err(DcBlockerError::InvalidInitialDcOffset);
        }
        self.states[channel].reset_to_dc(dc_offset);
        Ok(())
    }

    pub fn process_sample_f64(
        &mut self,
        channel: usize,
        input: f64,
    ) -> Result<f64, DcBlockerError> {
        if channel >= self.config.channels {
            return Err(DcBlockerError::ChannelIndexOutOfRange);
        }
        let x = if input.is_finite() {
            input
        } else {
            self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
            0.0
        };
        let pole_r = self.advance_pole_r();
        let mix = self.advance_bypass_mix();
        let gain = compute_gain_factor(pole_r, self.config.compensation);
        let one_minus_r = 1.0 - pole_r;

        let state = &mut self.states[channel];
        let next_dc = flush_denormal(one_minus_r * x + pole_r * state.dc_state_f64);
        state.dc_state_f64 = next_dc;
        state.last_dc_estimate = next_dc;

        let filtered = (x - next_dc) * gain;
        let out = flush_denormal(x * (1.0 - mix) + filtered * mix);
        let abs_out = if out < 0.0 { -out } else { out };
        if abs_out > state.peak_output_abs {
            state.peak_output_abs = abs_out;
        }
        self.processed_samples = self.processed_samples.saturating_add(1);
        Ok(out)
    }

    pub fn process_sample_f32(
        &mut self,
        channel: usize,
        input: f32,
    ) -> Result<f32, DcBlockerError> {
        let out = self.process_sample_f64(channel, f64::from(input))?;
        Ok(out as f32)
    }

    pub fn process_sample_q31(
        &mut self,
        channel: usize,
        input: i32,
    ) -> Result<i32, DcBlockerError> {
        if channel >= self.config.channels {
            return Err(DcBlockerError::ChannelIndexOutOfRange);
        }
        let pole_r = self.advance_pole_r();
        let mix = self.advance_bypass_mix();
        let gain_q30 = f64_to_q30_sat(compute_gain_factor(pole_r, self.config.compensation));
        let alpha_q31 = f64_to_q31_unsigned(1.0 - pole_r);

        let state = &mut self.states[channel];
        let x_q31 = input as i64;
        let x_q62 = x_q31 << Q62_SHIFT;
        let prev_dc_q62 = state.dc_state_q62;
        let diff_q62 = (x_q62 as i128) - (prev_dc_q62 as i128);
        let delta_q62 = (diff_q62 * (alpha_q31 as i128)) >> Q62_SHIFT;
        let mut next_dc_q62 = (prev_dc_q62 as i128) + delta_q62;
        if next_dc_q62 > Q62_ONE_I128 - 1 {
            next_dc_q62 = Q62_ONE_I128 - 1;
            self.fixed_point_saturations = self.fixed_point_saturations.saturating_add(1);
        } else if next_dc_q62 < -Q62_ONE_I128 {
            next_dc_q62 = -Q62_ONE_I128;
            self.fixed_point_saturations = self.fixed_point_saturations.saturating_add(1);
        }
        let next_dc_i64 = next_dc_q62 as i64;
        state.dc_state_q62 = next_dc_i64;

        let shaped_dc_q31 = match self.config.fixed_noise_shaping {
            FixedNoiseShaping::Truncate => next_dc_i64 >> Q62_SHIFT,
            FixedNoiseShaping::FirstOrderErrorFeedback => {
                let with_err = (next_dc_i64 as i128) + (state.err_q31 as i128);
                let q31_val = with_err >> Q62_SHIFT;
                let residual = with_err - (q31_val << Q62_SHIFT);
                state.err_q31 = residual as i64;
                q31_val as i64
            }
        };

        state.last_dc_estimate =
            (next_dc_i64 as f64) / ((1_i64 << Q62_SHIFT) as f64 * Q31_SCALE_F64);

        let raw_ac_q31 = x_q31 - shaped_dc_q31;
        let gained_ac_q31 = ((raw_ac_q31 as i128) * (gain_q30 as i128)) >> 30;
        let mix_q30 = f64_to_q30_sat(mix) as i128;
        let dry_q30 = (1_i128 << 30) - mix_q30;
        let blended = ((x_q31 as i128) * dry_q30 + gained_ac_q31 * mix_q30) >> 30;

        let out_i64 = if blended > Q31_MAX_I64 as i128 {
            self.fixed_point_saturations = self.fixed_point_saturations.saturating_add(1);
            Q31_MAX_I64
        } else if blended < Q31_MIN_I64 as i128 {
            self.fixed_point_saturations = self.fixed_point_saturations.saturating_add(1);
            Q31_MIN_I64
        } else {
            blended as i64
        };

        let abs_norm = (out_i64.unsigned_abs() as f64) / Q31_SCALE_F64;
        if abs_norm > state.peak_output_abs {
            state.peak_output_abs = abs_norm;
        }
        self.processed_samples = self.processed_samples.saturating_add(1);
        Ok(out_i64 as i32)
    }

    pub fn process_block_f32_in_place(
        &mut self,
        channel: usize,
        buffer: &mut [f32],
    ) -> Result<(), DcBlockerError> {
        if channel >= self.config.channels {
            return Err(DcBlockerError::ChannelIndexOutOfRange);
        }
        if buffer.is_empty() {
            return Err(DcBlockerError::EmptyBuffer);
        }
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_sample_f32(channel, buffer[i])?;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_q31_in_place(
        &mut self,
        channel: usize,
        buffer: &mut [i32],
    ) -> Result<(), DcBlockerError> {
        if channel >= self.config.channels {
            return Err(DcBlockerError::ChannelIndexOutOfRange);
        }
        if buffer.is_empty() {
            return Err(DcBlockerError::EmptyBuffer);
        }
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_sample_q31(channel, buffer[i])?;
            i += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self, channel: usize) -> Result<DcBlockerTelemetry, DcBlockerError> {
        if channel >= self.config.channels {
            return Err(DcBlockerError::ChannelIndexOutOfRange);
        }
        let target_mix = if self.bypassed { 0.0 } else { 1.0 };
        let settled = (self.bypass_mix - target_mix).abs() <= SETTLE_EPSILON;
        let state = &self.states[channel];
        Ok(DcBlockerTelemetry {
            sample_rate_hz: self.config.sample_rate_hz,
            channels: self.config.channels,
            cutoff_hz: self.config.cutoff_hz,
            current_pole_r: self.current_pole_r,
            target_pole_r: self.target_pole_r,
            gain_factor: compute_gain_factor(self.current_pole_r, self.config.compensation),
            bypass_mix: self.bypass_mix,
            is_bypassed: self.bypassed,
            is_bypass_settled: settled,
            last_dc_estimate: state.last_dc_estimate,
            peak_output_abs: state.peak_output_abs,
            processed_samples: self.processed_samples,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
            fixed_point_saturations: self.fixed_point_saturations,
        })
    }

    pub fn state_checksum_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_update_u64(hash, self.current_pole_r.to_bits());
        hash = fnv1a_update_u64(hash, self.target_pole_r.to_bits());
        hash = fnv1a_update_u64(hash, self.bypass_mix.to_bits());
        hash = fnv1a_update_u64(hash, self.processed_samples);
        hash = fnv1a_update_u64(hash, self.non_finite_sanitized_count);
        hash = fnv1a_update_u64(hash, self.fixed_point_saturations);
        let mut idx = 0;
        while idx < self.config.channels {
            let st = &self.states[idx];
            hash = fnv1a_update_u64(hash, st.dc_state_f64.to_bits());
            hash = fnv1a_update_u64(hash, st.dc_state_q62 as u64);
            hash = fnv1a_update_u64(hash, st.err_q31 as u64);
            idx += 1;
        }
        hash
    }

    fn advance_pole_r(&mut self) -> f64 {
        let diff = self.target_pole_r - self.current_pole_r;
        if diff.abs() <= SETTLE_EPSILON {
            self.current_pole_r = self.target_pole_r;
        } else {
            self.current_pole_r += self.smooth_alpha * diff;
        }
        self.current_pole_r
    }

    fn advance_bypass_mix(&mut self) -> f64 {
        let target = if self.bypassed { 0.0 } else { 1.0 };
        if self.bypass_step <= 0.0 {
            self.bypass_mix = target;
            return self.bypass_mix;
        }
        if self.bypass_mix < target {
            let next = self.bypass_mix + self.bypass_step;
            self.bypass_mix = if next > target { target } else { next };
        } else if self.bypass_mix > target {
            let next = self.bypass_mix - self.bypass_step;
            self.bypass_mix = if next < target { target } else { next };
        }
        self.bypass_mix
    }
}

pub fn compute_pole_radius(cutoff_hz: f64, sample_rate_hz: f64) -> Result<f64, DcBlockerError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(DcBlockerError::InvalidSampleRate);
    }
    if !cutoff_hz.is_finite() || cutoff_hz < MIN_CUTOFF_HZ || cutoff_hz > MAX_CUTOFF_HZ {
        return Err(DcBlockerError::InvalidCutoffHz);
    }
    if cutoff_hz >= sample_rate_hz * 0.25 {
        return Err(DcBlockerError::CutoffExceedsNyquistLimit);
    }
    let omega = core::f64::consts::TAU * cutoff_hz / sample_rate_hz;
    let r = exp_neg_f64(omega);
    if !r.is_finite() || r < MIN_POLE_R || r > MAX_POLE_R {
        return Err(DcBlockerError::InvalidPoleRadius);
    }
    Ok(r)
}

pub fn compute_gain_factor(pole_r: f64, compensation: GainCompensation) -> f64 {
    match compensation {
        GainCompensation::Direct => 1.0,
        GainCompensation::UnityNyquist => {
            if pole_r <= 0.0 {
                1.0
            } else {
                0.5 * (1.0 + pole_r) / pole_r
            }
        }
    }
}

pub fn magnitude_response_squared(
    freq_hz: f64,
    sample_rate_hz: f64,
    pole_r: f64,
    compensation: GainCompensation,
) -> f64 {
    if !freq_hz.is_finite() || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    let omega = core::f64::consts::TAU * freq_hz / sample_rate_hz;
    let cos_w = cos_f64(omega);
    let num = 2.0 * (1.0 - cos_w);
    let den = 1.0 + pole_r * pole_r - 2.0 * pole_r * cos_w;
    if den <= 0.0 {
        return 0.0;
    }
    let base_gain = pole_r * compute_gain_factor(pole_r, compensation);
    (base_gain * base_gain) * (num / den)
}

pub fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn compute_smoothing_alpha(smooth_ms: f64, sample_rate_hz: f64) -> f64 {
    if smooth_ms <= 0.0 {
        return 1.0;
    }
    let samples = (smooth_ms * 0.001) * sample_rate_hz;
    if samples <= 1.0 {
        1.0
    } else {
        1.0 - exp_neg_f64(1.0 / samples)
    }
}

fn compute_bypass_step(fade_ms: f64, sample_rate_hz: f64) -> f64 {
    if fade_ms <= 0.0 {
        return 0.0;
    }
    let samples = (fade_ms * 0.001) * sample_rate_hz;
    if samples <= 1.0 { 1.0 } else { 1.0 / samples }
}

fn exp_neg_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    let scaled = x * 0.0625;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1;
    while k <= 14 {
        term *= -scaled / (k as f64);
        sum += term;
        k += 1;
    }
    let mut s = sum;
    s *= s;
    s *= s;
    s *= s;
    s *= s;
    s
}

fn cos_f64(mut x: f64) -> f64 {
    let tau = core::f64::consts::TAU;
    let pi = core::f64::consts::PI;
    while x > pi {
        x -= tau;
    }
    while x < -pi {
        x += tau;
    }
    let x2 = x * x;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1;
    while k <= 12 {
        let denom = ((2 * k - 1) * (2 * k)) as f64;
        term *= -x2 / denom;
        sum += term;
        k += 1;
    }
    sum
}

fn f64_to_q31_sat(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    let scaled = x * Q31_SCALE_F64;
    if scaled >= Q31_MAX_I64 as f64 {
        Q31_MAX_I64 as i32
    } else if scaled <= Q31_MIN_I64 as f64 {
        Q31_MIN_I64 as i32
    } else {
        scaled as i32
    }
}

fn f64_to_q31_unsigned(x: f64) -> i64 {
    if !x.is_finite() || x <= 0.0 {
        return 0;
    }
    if x >= 1.0 {
        return 1_i64 << 31;
    }
    (x * Q31_SCALE_F64) as i64
}

fn f64_to_q30_sat(x: f64) -> i64 {
    let scale = 1_073_741_824.0;
    if !x.is_finite() || x <= 0.0 {
        return 0;
    }
    let max_val = 2_147_483_647.0;
    let scaled = x * scale;
    if scaled >= max_val {
        max_val as i64
    } else {
        scaled as i64
    }
}

fn fnv1a_update_u64(mut hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
        i += 1;
    }
    hash
}

#[cfg(test)]
mod tests;
