#![cfg_attr(not(test), no_std)]

use core::f64::consts::{LN_2, PI, TAU};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 1_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_CUTOFF_HZ: f64 = 1.0;
const MAX_CUTOFF_HZ_RATIO: f64 = 0.25;
const MIN_POLE_RADIUS: f64 = 0.5;
const MAX_POLE_RADIUS: f64 = 0.999_999;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_CUTOFF_HZ: f64 = 15.0;
const MAX_EXP_INPUT: f64 = 700.0;
const MIN_EXP_INPUT: f64 = -700.0;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DcBlockerError {
    InvalidSampleRate,
    InvalidCutoffHz,
    CutoffExceedsNyquistLimit,
    InvalidPoleRadius,
    InvalidChannelIndex,
    InvalidChannelRange,
    ChannelCountMismatch,
    BufferAlignmentMismatch,
    InvalidFrequency,
    ZeroChannelsNotAllowed,
    ChannelCountExceedsMaskCapacity,
}

impl DcBlockerError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须在 1000 Hz 至 768000 Hz 的有限正数范围内",
            Self::InvalidCutoffHz => "截止频率无效：必须为不小于 1.0 Hz 的有限正数",
            Self::CutoffExceedsNyquistLimit => "截止频率超出安全上限：不得超过采样率的 25%",
            Self::InvalidPoleRadius => "极点半径无效：必须在 0.5 至 0.999999 的有限范围内",
            Self::InvalidChannelIndex => "声道索引越界：超出滤波器组声道总数",
            Self::InvalidChannelRange => "声道区间越界：起始索引与数量之和超出滤波器组声道总数",
            Self::ChannelCountMismatch => "声道数量不匹配：输入帧或平面缓冲声道数与滤波器组不一致",
            Self::BufferAlignmentMismatch => "交错缓冲区长度无效：必须为声道数的整数倍",
            Self::InvalidFrequency => "分析频率无效：必须为 0 Hz 至奈奎斯特频率之间的有限数值",
            Self::ZeroChannelsNotAllowed => "声道总数无效：滤波器组至少需要 1 个声道",
            Self::ChannelCountExceedsMaskCapacity => {
                "声道总数超出掩码容量：位掩码操作最多支持 64 个声道"
            }
        }
    }
}

impl fmt::Display for DcBlockerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl core::error::Error for DcBlockerError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DcBlockerGainMode {
    UnityPassband,
    RawDifference,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetPolicy {
    HardZero,
    HoldLastInput,
    ClearOutputOnly,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DcBlockerConfig {
    sample_rate_hz: f64,
    cutoff_hz: f64,
    gain_mode: DcBlockerGainMode,
    flush_denormals: bool,
    sanitize_non_finite: bool,
}

impl DcBlockerConfig {
    pub fn new(
        sample_rate_hz: f64,
        cutoff_hz: f64,
        gain_mode: DcBlockerGainMode,
    ) -> Result<Self, DcBlockerError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_cutoff(sample_rate_hz, cutoff_hz)?;
        Ok(Self {
            sample_rate_hz,
            cutoff_hz,
            gain_mode,
            flush_denormals: true,
            sanitize_non_finite: true,
        })
    }

    pub fn with_denormal_flush(mut self, enabled: bool) -> Self {
        self.flush_denormals = enabled;
        self
    }

    pub fn with_non_finite_sanitize(mut self, enabled: bool) -> Self {
        self.sanitize_non_finite = enabled;
        self
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn cutoff_hz(&self) -> f64 {
        self.cutoff_hz
    }

    pub fn gain_mode(&self) -> DcBlockerGainMode {
        self.gain_mode
    }

    pub fn flush_denormals(&self) -> bool {
        self.flush_denormals
    }

    pub fn sanitize_non_finite(&self) -> bool {
        self.sanitize_non_finite
    }
}

impl Default for DcBlockerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            cutoff_hz: DEFAULT_CUTOFF_HZ,
            gain_mode: DcBlockerGainMode::UnityPassband,
            flush_denormals: true,
            sanitize_non_finite: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoleRadiusAdaptation {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub pole_radius: f64,
    pub passband_gain: f64,
    pub nyquist_gain: f64,
    pub clamped: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DcBlockerChannelState {
    x1: f64,
    y1: f64,
    bypassed: bool,
    non_finite_count: u64,
}

impl DcBlockerChannelState {
    pub fn prev_input(&self) -> f64 {
        self.x1
    }

    pub fn prev_output(&self) -> f64 {
        self.y1
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn non_finite_count(&self) -> u64 {
        self.non_finite_count
    }

    pub fn reset(&mut self, policy: ResetPolicy) {
        match policy {
            ResetPolicy::HardZero => {
                self.x1 = 0.0;
                self.y1 = 0.0;
            }
            ResetPolicy::HoldLastInput => {
                self.y1 = 0.0;
            }
            ResetPolicy::ClearOutputOnly => {
                self.y1 = 0.0;
            }
        }
    }

    pub fn clear_fault_counter(&mut self) {
        self.non_finite_count = 0;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DcBlockerBank<const CH: usize> {
    config: DcBlockerConfig,
    pole_radius: f64,
    passband_gain: f64,
    global_bypass: bool,
    states: [DcBlockerChannelState; CH],
}

impl<const CH: usize> DcBlockerBank<CH> {
    pub fn new(config: DcBlockerConfig) -> Result<Self, DcBlockerError> {
        if CH == 0 {
            return Err(DcBlockerError::ZeroChannelsNotAllowed);
        }
        let adaptation =
            adapt_pole_radius(config.sample_rate_hz, config.cutoff_hz, config.gain_mode)?;
        Ok(Self {
            config,
            pole_radius: adaptation.pole_radius,
            passband_gain: adaptation.passband_gain,
            global_bypass: false,
            states: [DcBlockerChannelState::default(); CH],
        })
    }

    pub fn from_sample_rate(sample_rate_hz: f64) -> Result<Self, DcBlockerError> {
        let config = DcBlockerConfig::new(
            sample_rate_hz,
            DEFAULT_CUTOFF_HZ,
            DcBlockerGainMode::UnityPassband,
        )?;
        Self::new(config)
    }

    pub fn channel_count(&self) -> usize {
        CH
    }

    pub fn config(&self) -> DcBlockerConfig {
        self.config
    }

    pub fn pole_radius(&self) -> f64 {
        self.pole_radius
    }

    pub fn passband_gain(&self) -> f64 {
        self.passband_gain
    }

    pub fn is_global_bypass(&self) -> bool {
        self.global_bypass
    }

    pub fn set_global_bypass(&mut self, bypass: bool) {
        self.global_bypass = bypass;
    }

    pub fn set_channel_bypass(
        &mut self,
        channel: usize,
        bypass: bool,
    ) -> Result<(), DcBlockerError> {
        let state = self
            .states
            .get_mut(channel)
            .ok_or(DcBlockerError::InvalidChannelIndex)?;
        state.bypassed = bypass;
        Ok(())
    }

    pub fn channel_state(&self, channel: usize) -> Result<DcBlockerChannelState, DcBlockerError> {
        self.states
            .get(channel)
            .copied()
            .ok_or(DcBlockerError::InvalidChannelIndex)
    }

    pub fn total_non_finite_count(&self) -> u64 {
        let mut total = 0u64;
        for state in &self.states {
            total = total.saturating_add(state.non_finite_count);
        }
        total
    }

    pub fn clear_all_fault_counters(&mut self) {
        for state in &mut self.states {
            state.clear_fault_counter();
        }
    }

    pub fn set_config(
        &mut self,
        config: DcBlockerConfig,
    ) -> Result<PoleRadiusAdaptation, DcBlockerError> {
        let adaptation =
            adapt_pole_radius(config.sample_rate_hz, config.cutoff_hz, config.gain_mode)?;
        self.config = config;
        self.pole_radius = adaptation.pole_radius;
        self.passband_gain = adaptation.passband_gain;
        Ok(adaptation)
    }

    pub fn set_sample_rate(
        &mut self,
        sample_rate_hz: f64,
        reset_states: bool,
    ) -> Result<PoleRadiusAdaptation, DcBlockerError> {
        let next = DcBlockerConfig {
            sample_rate_hz,
            ..self.config
        };
        let adaptation = self.set_config(next)?;
        if reset_states {
            self.reset_all(ResetPolicy::HardZero);
        }
        Ok(adaptation)
    }

    pub fn set_cutoff_hz(
        &mut self,
        cutoff_hz: f64,
    ) -> Result<PoleRadiusAdaptation, DcBlockerError> {
        let next = DcBlockerConfig {
            cutoff_hz,
            ..self.config
        };
        self.set_config(next)
    }

    pub fn set_gain_mode(&mut self, gain_mode: DcBlockerGainMode) -> PoleRadiusAdaptation {
        self.config.gain_mode = gain_mode;
        let passband_gain = compute_passband_gain(self.pole_radius, gain_mode);
        self.passband_gain = passband_gain;
        PoleRadiusAdaptation {
            sample_rate_hz: self.config.sample_rate_hz,
            cutoff_hz: self.config.cutoff_hz,
            pole_radius: self.pole_radius,
            passband_gain,
            nyquist_gain: compute_nyquist_gain(self.pole_radius, passband_gain),
            clamped: false,
        }
    }

    pub fn set_pole_radius_direct(&mut self, pole_radius: f64) -> Result<(), DcBlockerError> {
        if !pole_radius.is_finite()
            || pole_radius < MIN_POLE_RADIUS
            || pole_radius > MAX_POLE_RADIUS
        {
            return Err(DcBlockerError::InvalidPoleRadius);
        }
        self.pole_radius = pole_radius;
        self.passband_gain = compute_passband_gain(pole_radius, self.config.gain_mode);
        Ok(())
    }

    pub fn reset_all(&mut self, policy: ResetPolicy) {
        for state in &mut self.states {
            state.reset(policy);
        }
    }

    pub fn reset_channel(
        &mut self,
        channel: usize,
        policy: ResetPolicy,
    ) -> Result<(), DcBlockerError> {
        let state = self
            .states
            .get_mut(channel)
            .ok_or(DcBlockerError::InvalidChannelIndex)?;
        state.reset(policy);
        Ok(())
    }

    pub fn reset_range(
        &mut self,
        start: usize,
        count: usize,
        policy: ResetPolicy,
    ) -> Result<(), DcBlockerError> {
        let end = start
            .checked_add(count)
            .ok_or(DcBlockerError::InvalidChannelRange)?;
        let slice = self
            .states
            .get_mut(start..end)
            .ok_or(DcBlockerError::InvalidChannelRange)?;
        for state in slice {
            state.reset(policy);
        }
        Ok(())
    }

    pub fn reset_mask(&mut self, mask: u64, policy: ResetPolicy) -> Result<usize, DcBlockerError> {
        if CH > 64 {
            return Err(DcBlockerError::ChannelCountExceedsMaskCapacity);
        }
        let mut reset_count = 0usize;
        for (idx, state) in self.states.iter_mut().enumerate() {
            if (mask & (1u64 << idx)) != 0 {
                state.reset(policy);
                reset_count += 1;
            }
        }
        Ok(reset_count)
    }

    pub fn process_sample_f64(
        &mut self,
        channel: usize,
        input: f64,
    ) -> Result<f64, DcBlockerError> {
        let state = self
            .states
            .get_mut(channel)
            .ok_or(DcBlockerError::InvalidChannelIndex)?;
        Ok(process_channel_sample(
            state,
            input,
            self.pole_radius,
            self.passband_gain,
            self.global_bypass,
            self.config.flush_denormals,
            self.config.sanitize_non_finite,
        ))
    }

    pub fn process_sample(&mut self, channel: usize, input: f32) -> Result<f32, DcBlockerError> {
        let out = self.process_sample_f64(channel, f64::from(input))?;
        Ok(out as f32)
    }

    pub fn process_frame_f64_in_place(&mut self, frame: &mut [f64]) -> Result<(), DcBlockerError> {
        if frame.len() != CH {
            return Err(DcBlockerError::ChannelCountMismatch);
        }
        for (sample, state) in frame.iter_mut().zip(self.states.iter_mut()) {
            *sample = process_channel_sample(
                state,
                *sample,
                self.pole_radius,
                self.passband_gain,
                self.global_bypass,
                self.config.flush_denormals,
                self.config.sanitize_non_finite,
            );
        }
        Ok(())
    }

    pub fn process_frame_in_place(&mut self, frame: &mut [f32]) -> Result<(), DcBlockerError> {
        if frame.len() != CH {
            return Err(DcBlockerError::ChannelCountMismatch);
        }
        for (sample, state) in frame.iter_mut().zip(self.states.iter_mut()) {
            *sample = process_channel_sample(
                state,
                f64::from(*sample),
                self.pole_radius,
                self.passband_gain,
                self.global_bypass,
                self.config.flush_denormals,
                self.config.sanitize_non_finite,
            ) as f32;
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<usize, DcBlockerError> {
        if !buffer.len().is_multiple_of(CH) {
            return Err(DcBlockerError::BufferAlignmentMismatch);
        }
        let mut frames = 0usize;
        for frame in buffer.chunks_exact_mut(CH) {
            for (sample, state) in frame.iter_mut().zip(self.states.iter_mut()) {
                *sample = process_channel_sample(
                    state,
                    f64::from(*sample),
                    self.pole_radius,
                    self.passband_gain,
                    self.global_bypass,
                    self.config.flush_denormals,
                    self.config.sanitize_non_finite,
                ) as f32;
            }
            frames += 1;
        }
        Ok(frames)
    }

    pub fn process_interleaved_f64_in_place(
        &mut self,
        buffer: &mut [f64],
    ) -> Result<usize, DcBlockerError> {
        if !buffer.len().is_multiple_of(CH) {
            return Err(DcBlockerError::BufferAlignmentMismatch);
        }
        let mut frames = 0usize;
        for frame in buffer.chunks_exact_mut(CH) {
            for (sample, state) in frame.iter_mut().zip(self.states.iter_mut()) {
                *sample = process_channel_sample(
                    state,
                    *sample,
                    self.pole_radius,
                    self.passband_gain,
                    self.global_bypass,
                    self.config.flush_denormals,
                    self.config.sanitize_non_finite,
                );
            }
            frames += 1;
        }
        Ok(frames)
    }

    pub fn process_planar_in_place(
        &mut self,
        channels: &mut [&mut [f32]],
    ) -> Result<usize, DcBlockerError> {
        if channels.len() != CH {
            return Err(DcBlockerError::ChannelCountMismatch);
        }
        let expected_len = channels[0].len();
        for ch_buf in channels.iter() {
            if ch_buf.len() != expected_len {
                return Err(DcBlockerError::BufferAlignmentMismatch);
            }
        }
        for (ch_buf, state) in channels.iter_mut().zip(self.states.iter_mut()) {
            for sample in ch_buf.iter_mut() {
                *sample = process_channel_sample(
                    state,
                    f64::from(*sample),
                    self.pole_radius,
                    self.passband_gain,
                    self.global_bypass,
                    self.config.flush_denormals,
                    self.config.sanitize_non_finite,
                ) as f32;
            }
        }
        Ok(expected_len)
    }

    pub fn magnitude_response_sq(&self, freq_hz: f64) -> Result<f64, DcBlockerError> {
        let nyquist = self.config.sample_rate_hz * 0.5;
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > nyquist {
            return Err(DcBlockerError::InvalidFrequency);
        }
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let cos_w = cos_f64(omega);
        let num_sq = self.passband_gain * self.passband_gain * 2.0 * (1.0 - cos_w);
        let den_sq = 1.0 + self.pole_radius * self.pole_radius - 2.0 * self.pole_radius * cos_w;
        if den_sq <= 0.0 {
            return Ok(0.0);
        }
        Ok(num_sq / den_sq)
    }

    pub fn estimated_dc_offset(&self, channel: usize) -> Result<f64, DcBlockerError> {
        let state = self
            .states
            .get(channel)
            .ok_or(DcBlockerError::InvalidChannelIndex)?;
        Ok(state.x1 - state.y1)
    }
}

pub fn adapt_pole_radius(
    sample_rate_hz: f64,
    cutoff_hz: f64,
    gain_mode: DcBlockerGainMode,
) -> Result<PoleRadiusAdaptation, DcBlockerError> {
    validate_sample_rate(sample_rate_hz)?;
    validate_cutoff(sample_rate_hz, cutoff_hz)?;
    let raw_radius = exp_f64(-TAU * cutoff_hz / sample_rate_hz);
    let clamped = !(MIN_POLE_RADIUS..=MAX_POLE_RADIUS).contains(&raw_radius);
    let pole_radius = raw_radius.clamp(MIN_POLE_RADIUS, MAX_POLE_RADIUS);
    let passband_gain = compute_passband_gain(pole_radius, gain_mode);
    let nyquist_gain = compute_nyquist_gain(pole_radius, passband_gain);
    Ok(PoleRadiusAdaptation {
        sample_rate_hz,
        cutoff_hz,
        pole_radius,
        passband_gain,
        nyquist_gain,
        clamped,
    })
}

pub fn compute_passband_gain(pole_radius: f64, gain_mode: DcBlockerGainMode) -> f64 {
    match gain_mode {
        DcBlockerGainMode::UnityPassband => 0.5 * (1.0 + pole_radius),
        DcBlockerGainMode::RawDifference => 1.0,
    }
}

pub fn compute_nyquist_gain(pole_radius: f64, passband_gain: f64) -> f64 {
    let denom = 1.0 + pole_radius;
    if denom <= 0.0 {
        return 0.0;
    }
    2.0 * passband_gain / denom
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), DcBlockerError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(DcBlockerError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_cutoff(sample_rate_hz: f64, cutoff_hz: f64) -> Result<(), DcBlockerError> {
    if !cutoff_hz.is_finite() || cutoff_hz < MIN_CUTOFF_HZ {
        return Err(DcBlockerError::InvalidCutoffHz);
    }
    if cutoff_hz > sample_rate_hz * MAX_CUTOFF_HZ_RATIO {
        return Err(DcBlockerError::CutoffExceedsNyquistLimit);
    }
    Ok(())
}

fn flush_denormal(value: f64, enabled: bool) -> f64 {
    if enabled && value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn process_channel_sample(
    state: &mut DcBlockerChannelState,
    input: f64,
    pole_radius: f64,
    passband_gain: f64,
    global_bypass: bool,
    flush_denormals: bool,
    sanitize_non_finite: bool,
) -> f64 {
    if !input.is_finite() {
        state.non_finite_count = state.non_finite_count.saturating_add(1);
        if sanitize_non_finite {
            state.x1 = 0.0;
            state.y1 = 0.0;
            return 0.0;
        }
        return input;
    }
    if global_bypass || state.bypassed {
        state.x1 = input;
        state.y1 = 0.0;
        return input;
    }
    let diff = input - state.x1;
    let raw_out = passband_gain * diff + pole_radius * state.y1;
    if !raw_out.is_finite() {
        state.non_finite_count = state.non_finite_count.saturating_add(1);
        state.x1 = 0.0;
        state.y1 = 0.0;
        return 0.0;
    }
    let cleaned = flush_denormal(raw_out, flush_denormals);
    state.x1 = flush_denormal(input, flush_denormals);
    state.y1 = cleaned;
    cleaned
}

fn floor_i32(x: f64) -> i32 {
    let t = x as i32;
    if (t as f64) > x { t - 1 } else { t }
}

fn exp_f64(x: f64) -> f64 {
    if x >= MAX_EXP_INPUT {
        return f64::INFINITY;
    }
    if x <= MIN_EXP_INPUT {
        return 0.0;
    }
    let k = floor_i32(x * INV_LN_2);
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for i in 1..=14 {
        term *= r / (i as f64);
        sum += term;
    }
    scale_pow2(sum, k)
}

fn scale_pow2(mut value: f64, exp: i32) -> f64 {
    if exp >= 0 {
        let mut remaining = exp;
        while remaining > 30 {
            value *= 1_073_741_824.0;
            remaining -= 30;
        }
        if remaining > 0 {
            value *= (1u64 << remaining) as f64;
        }
    } else {
        let mut remaining = -exp;
        while remaining > 30 {
            value /= 1_073_741_824.0;
            remaining -= 30;
        }
        if remaining > 0 {
            value /= (1u64 << remaining) as f64;
        }
    }
    value
}

fn cos_f64(x: f64) -> f64 {
    let mut r = x % TAU;
    if r > PI {
        r -= TAU;
    } else if r < -PI {
        r += TAU;
    }
    let neg_r2 = -(r * r);
    let mut term = 1.0;
    let mut sum = 1.0;
    for i in 1..=10 {
        let denom = ((2 * i - 1) * (2 * i)) as f64;
        term *= neg_r2 / denom;
        sum += term;
    }
    sum
}

#[cfg(test)]
mod tests;
