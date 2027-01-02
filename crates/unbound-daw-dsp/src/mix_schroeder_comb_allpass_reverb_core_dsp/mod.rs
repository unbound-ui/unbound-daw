#![cfg_attr(not(test), no_std)]

use core::fmt;

const NUM_COMBS: usize = 4;
const NUM_ALLPASSES: usize = 2;
const MAX_COMB_DELAY: usize = 4608;
const MAX_ALLPASS_DELAY: usize = 1024;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MAX_DAMPING: f32 = 0.99;
const MAX_ALLPASS_GAIN: f32 = 0.90;
const COMB_FEEDBACK_BASE: f32 = 0.28;
const COMB_FEEDBACK_SPAN: f32 = 0.70;
const COMB_OUTPUT_SCALE: f32 = 0.25;
const STEREO_SPREAD_RATIO: f32 = 0.017;
const DENORMAL_THRESHOLD: f32 = 1.0e-18;
const LN_10: f32 = 2.302_585_1;
const LN_2: f32 = 0.693_147_2;

const BASE_COMB_DELAYS_SEC: [f32; NUM_COMBS] = [0.0297, 0.0371, 0.0411, 0.0437];
const BASE_ALLPASS_DELAYS_SEC: [f32; NUM_ALLPASSES] = [0.0050, 0.0017];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchroederReverbError {
    InvalidSampleRate,
    InvalidRoomSize,
    InvalidDamping,
    InvalidWetMix,
    InvalidDryMix,
    InvalidWidth,
    InvalidAllpassGain,
    InvalidCombDelay,
    InvalidAllpassDelay,
    BufferLengthMismatch,
    NonFiniteInput,
}

impl SchroederReverbError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限值且位于 8000 至 192000 赫兹之间",
            Self::InvalidRoomSize => "房间尺寸无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidDamping => "高频阻尼无效：必须为有限值且位于 0.0 至 0.99 之间",
            Self::InvalidWetMix => "湿声比例无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidDryMix => "干声比例无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidWidth => "立体声宽度无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidAllpassGain => "全通反馈增益无效：必须为有限值且位于 0.0 至 0.90 之间",
            Self::InvalidCombDelay => "梳状滤波器延迟无效：必须大于 0 且不超过缓冲上限",
            Self::InvalidAllpassDelay => "全通滤波器延迟无效：必须大于 0 且不超过缓冲上限",
            Self::BufferLengthMismatch => "缓冲长度不匹配：左右声道或输入输出切片长度必须一致",
            Self::NonFiniteInput => "输入采样无效：检测到非有限浮点值",
        }
    }
}

impl fmt::Display for SchroederReverbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl core::error::Error for SchroederReverbError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SchroederReverbConfig {
    pub sample_rate_hz: f32,
    pub room_size: f32,
    pub damping: f32,
    pub allpass_gain: f32,
    pub wet_mix: f32,
    pub dry_mix: f32,
    pub width: f32,
    pub freeze: bool,
}

impl Default for SchroederReverbConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 44_100.0,
            room_size: 0.72,
            damping: 0.35,
            allpass_gain: 0.70,
            wet_mix: 0.32,
            dry_mix: 0.85,
            width: 0.80,
            freeze: false,
        }
    }
}

impl SchroederReverbConfig {
    pub fn validate(&self) -> Result<(), SchroederReverbError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SchroederReverbError::InvalidSampleRate);
        }
        if !self.room_size.is_finite() || !(0.0..=1.0).contains(&self.room_size) {
            return Err(SchroederReverbError::InvalidRoomSize);
        }
        if !self.damping.is_finite() || !(0.0..=MAX_DAMPING).contains(&self.damping) {
            return Err(SchroederReverbError::InvalidDamping);
        }
        if !self.allpass_gain.is_finite() || !(0.0..=MAX_ALLPASS_GAIN).contains(&self.allpass_gain)
        {
            return Err(SchroederReverbError::InvalidAllpassGain);
        }
        if !self.wet_mix.is_finite() || !(0.0..=1.0).contains(&self.wet_mix) {
            return Err(SchroederReverbError::InvalidWetMix);
        }
        if !self.dry_mix.is_finite() || !(0.0..=1.0).contains(&self.dry_mix) {
            return Err(SchroederReverbError::InvalidDryMix);
        }
        if !self.width.is_finite() || !(0.0..=1.0).contains(&self.width) {
            return Err(SchroederReverbError::InvalidWidth);
        }
        Ok(())
    }

    pub fn comb_feedback(&self) -> f32 {
        if self.freeze {
            1.0
        } else {
            (COMB_FEEDBACK_BASE + self.room_size * COMB_FEEDBACK_SPAN).clamp(0.0, 0.999)
        }
    }

    pub fn effective_damping(&self) -> f32 {
        if self.freeze { 0.0 } else { self.damping }
    }
}

#[derive(Debug, Clone)]
pub struct LowPassCombFilter {
    buffer: [f32; MAX_COMB_DELAY],
    length: usize,
    index: usize,
    filter_store: f32,
}

impl LowPassCombFilter {
    pub fn new(delay_samples: usize) -> Result<Self, SchroederReverbError> {
        if delay_samples == 0 || delay_samples > MAX_COMB_DELAY {
            return Err(SchroederReverbError::InvalidCombDelay);
        }
        Ok(Self {
            buffer: [0.0; MAX_COMB_DELAY],
            length: delay_samples,
            index: 0,
            filter_store: 0.0,
        })
    }

    pub fn set_delay(&mut self, delay_samples: usize) -> Result<(), SchroederReverbError> {
        if delay_samples == 0 || delay_samples > MAX_COMB_DELAY {
            return Err(SchroederReverbError::InvalidCombDelay);
        }
        self.length = delay_samples;
        if self.index >= self.length {
            self.index = 0;
        }
        Ok(())
    }

    pub fn delay_samples(&self) -> usize {
        self.length
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.index = 0;
        self.filter_store = 0.0;
    }

    pub fn process_sample(&mut self, input: f32, feedback: f32, damping: f32) -> f32 {
        let output = self.buffer[self.index];
        let damp = damping.clamp(0.0, MAX_DAMPING);
        let fb = feedback.clamp(0.0, 1.0);
        let filtered = sanitize_denormal(output * (1.0 - damp) + self.filter_store * damp);
        self.filter_store = filtered;
        self.buffer[self.index] = sanitize_denormal(input + filtered * fb);
        self.index += 1;
        if self.index >= self.length {
            self.index = 0;
        }
        output
    }
}

#[derive(Debug, Clone)]
pub struct AllpassFilter {
    buffer: [f32; MAX_ALLPASS_DELAY],
    length: usize,
    index: usize,
}

impl AllpassFilter {
    pub fn new(delay_samples: usize) -> Result<Self, SchroederReverbError> {
        if delay_samples == 0 || delay_samples > MAX_ALLPASS_DELAY {
            return Err(SchroederReverbError::InvalidAllpassDelay);
        }
        Ok(Self {
            buffer: [0.0; MAX_ALLPASS_DELAY],
            length: delay_samples,
            index: 0,
        })
    }

    pub fn set_delay(&mut self, delay_samples: usize) -> Result<(), SchroederReverbError> {
        if delay_samples == 0 || delay_samples > MAX_ALLPASS_DELAY {
            return Err(SchroederReverbError::InvalidAllpassDelay);
        }
        self.length = delay_samples;
        if self.index >= self.length {
            self.index = 0;
        }
        Ok(())
    }

    pub fn delay_samples(&self) -> usize {
        self.length
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.index = 0;
    }

    pub fn process_sample(&mut self, input: f32, gain: f32) -> f32 {
        let g = gain.clamp(0.0, MAX_ALLPASS_GAIN);
        let delayed = self.buffer[self.index];
        let state = sanitize_denormal(input + delayed * g);
        self.buffer[self.index] = state;
        self.index += 1;
        if self.index >= self.length {
            self.index = 0;
        }
        sanitize_denormal(delayed - state * g)
    }
}

#[derive(Debug, Clone)]
pub struct SchroederReverbCore {
    config: SchroederReverbConfig,
    combs: [LowPassCombFilter; NUM_COMBS],
    allpasses: [AllpassFilter; NUM_ALLPASSES],
}

impl SchroederReverbCore {
    pub fn new(config: SchroederReverbConfig) -> Result<Self, SchroederReverbError> {
        config.validate()?;
        let comb_delays = compute_comb_delays(config.sample_rate_hz, 0.0)?;
        let allpass_delays = compute_allpass_delays(config.sample_rate_hz, 0.0)?;
        Self::with_custom_delays(config, comb_delays, allpass_delays)
    }

    pub fn with_custom_delays(
        config: SchroederReverbConfig,
        comb_delays: [usize; NUM_COMBS],
        allpass_delays: [usize; NUM_ALLPASSES],
    ) -> Result<Self, SchroederReverbError> {
        config.validate()?;
        let combs = [
            LowPassCombFilter::new(comb_delays[0])?,
            LowPassCombFilter::new(comb_delays[1])?,
            LowPassCombFilter::new(comb_delays[2])?,
            LowPassCombFilter::new(comb_delays[3])?,
        ];
        let allpasses = [
            AllpassFilter::new(allpass_delays[0])?,
            AllpassFilter::new(allpass_delays[1])?,
        ];
        Ok(Self {
            config,
            combs,
            allpasses,
        })
    }

    pub fn config(&self) -> SchroederReverbConfig {
        self.config
    }

    pub fn set_config(
        &mut self,
        config: SchroederReverbConfig,
    ) -> Result<(), SchroederReverbError> {
        config.validate()?;
        let rate_changed = (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1.0e-3;
        if rate_changed {
            let comb_delays = compute_comb_delays(config.sample_rate_hz, 0.0)?;
            let allpass_delays = compute_allpass_delays(config.sample_rate_hz, 0.0)?;
            for (comb, delay) in self.combs.iter_mut().zip(comb_delays) {
                comb.set_delay(delay)?;
            }
            for (allpass, delay) in self.allpasses.iter_mut().zip(allpass_delays) {
                allpass.set_delay(delay)?;
            }
            self.reset();
        }
        self.config = config;
        Ok(())
    }

    pub fn comb_delays(&self) -> [usize; NUM_COMBS] {
        [
            self.combs[0].delay_samples(),
            self.combs[1].delay_samples(),
            self.combs[2].delay_samples(),
            self.combs[3].delay_samples(),
        ]
    }

    pub fn allpass_delays(&self) -> [usize; NUM_ALLPASSES] {
        [
            self.allpasses[0].delay_samples(),
            self.allpasses[1].delay_samples(),
        ]
    }

    pub fn reset(&mut self) {
        for comb in &mut self.combs {
            comb.reset();
        }
        for allpass in &mut self.allpasses {
            allpass.reset();
        }
    }

    pub fn process_sample(&mut self, input: f32) -> Result<f32, SchroederReverbError> {
        if !input.is_finite() {
            return Err(SchroederReverbError::NonFiniteInput);
        }
        Ok(self.process_sample_unchecked(input))
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), SchroederReverbError> {
        if input.len() != output.len() {
            return Err(SchroederReverbError::BufferLengthMismatch);
        }
        for (&sample, slot) in input.iter().zip(output.iter_mut()) {
            *slot = self.process_sample(sample)?;
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) -> Result<(), SchroederReverbError> {
        for slot in buffer.iter_mut() {
            *slot = self.process_sample(*slot)?;
        }
        Ok(())
    }

    pub fn estimate_rt60_seconds(&self) -> f32 {
        let feedback = self.config.comb_feedback();
        if feedback >= 0.9999 {
            return f32::INFINITY;
        }
        if feedback <= 0.0 {
            return 0.0;
        }
        let mut delay_sum = 0.0_f32;
        for comb in &self.combs {
            delay_sum += comb.delay_samples() as f32;
        }
        let avg_delay_sec = (delay_sum * COMB_OUTPUT_SCALE) / self.config.sample_rate_hz;
        let log10_fb = approx_ln(feedback) / LN_10;
        if log10_fb >= -1.0e-7 {
            return f32::INFINITY;
        }
        -3.0 * avg_delay_sec / log10_fb
    }

    fn process_sample_unchecked(&mut self, input: f32) -> f32 {
        let drive = if self.config.freeze { 0.0 } else { input };
        let feedback = self.config.comb_feedback();
        let damping = self.config.effective_damping();

        let mut comb_sum = 0.0_f32;
        for comb in &mut self.combs {
            comb_sum += comb.process_sample(drive, feedback, damping);
        }
        let mut signal = comb_sum * COMB_OUTPUT_SCALE;
        for allpass in &mut self.allpasses {
            signal = allpass.process_sample(signal, self.config.allpass_gain);
        }
        sanitize_denormal(input * self.config.dry_mix + signal * self.config.wet_mix)
    }

    fn process_wet_unchecked(&mut self, input: f32) -> f32 {
        let drive = if self.config.freeze { 0.0 } else { input };
        let feedback = self.config.comb_feedback();
        let damping = self.config.effective_damping();

        let mut comb_sum = 0.0_f32;
        for comb in &mut self.combs {
            comb_sum += comb.process_sample(drive, feedback, damping);
        }
        let mut signal = comb_sum * COMB_OUTPUT_SCALE;
        for allpass in &mut self.allpasses {
            signal = allpass.process_sample(signal, self.config.allpass_gain);
        }
        sanitize_denormal(signal)
    }
}

#[derive(Debug, Clone)]
pub struct StereoSchroederReverb {
    config: SchroederReverbConfig,
    left: SchroederReverbCore,
    right: SchroederReverbCore,
}

impl StereoSchroederReverb {
    pub fn new(config: SchroederReverbConfig) -> Result<Self, SchroederReverbError> {
        config.validate()?;
        let left_comb = compute_comb_delays(config.sample_rate_hz, 0.0)?;
        let right_comb = compute_comb_delays(config.sample_rate_hz, STEREO_SPREAD_RATIO)?;
        let left_ap = compute_allpass_delays(config.sample_rate_hz, 0.0)?;
        let right_ap = compute_allpass_delays(config.sample_rate_hz, STEREO_SPREAD_RATIO)?;

        let left = SchroederReverbCore::with_custom_delays(config, left_comb, left_ap)?;
        let right = SchroederReverbCore::with_custom_delays(config, right_comb, right_ap)?;
        Ok(Self {
            config,
            left,
            right,
        })
    }

    pub fn config(&self) -> SchroederReverbConfig {
        self.config
    }

    pub fn set_config(
        &mut self,
        config: SchroederReverbConfig,
    ) -> Result<(), SchroederReverbError> {
        config.validate()?;
        let rate_changed = (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1.0e-3;
        if rate_changed {
            let left_comb = compute_comb_delays(config.sample_rate_hz, 0.0)?;
            let right_comb = compute_comb_delays(config.sample_rate_hz, STEREO_SPREAD_RATIO)?;
            let left_ap = compute_allpass_delays(config.sample_rate_hz, 0.0)?;
            let right_ap = compute_allpass_delays(config.sample_rate_hz, STEREO_SPREAD_RATIO)?;
            for (comb, delay) in self.left.combs.iter_mut().zip(left_comb) {
                comb.set_delay(delay)?;
            }
            for (comb, delay) in self.right.combs.iter_mut().zip(right_comb) {
                comb.set_delay(delay)?;
            }
            for (ap, delay) in self.left.allpasses.iter_mut().zip(left_ap) {
                ap.set_delay(delay)?;
            }
            for (ap, delay) in self.right.allpasses.iter_mut().zip(right_ap) {
                ap.set_delay(delay)?;
            }
            self.reset();
        }
        self.config = config;
        self.left.config = config;
        self.right.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn left_comb_delays(&self) -> [usize; NUM_COMBS] {
        self.left.comb_delays()
    }

    pub fn right_comb_delays(&self) -> [usize; NUM_COMBS] {
        self.right.comb_delays()
    }

    pub fn process_frame(
        &mut self,
        left_in: f32,
        right_in: f32,
    ) -> Result<(f32, f32), SchroederReverbError> {
        if !left_in.is_finite() || !right_in.is_finite() {
            return Err(SchroederReverbError::NonFiniteInput);
        }
        let mono_in = (left_in + right_in) * 0.5;
        let wet_l = self.left.process_wet_unchecked(mono_in);
        let wet_r = self.right.process_wet_unchecked(mono_in);
        let wet1 = self.config.wet_mix * (0.5 + 0.5 * self.config.width);
        let wet2 = self.config.wet_mix * (0.5 - 0.5 * self.config.width);
        let out_l = sanitize_denormal(left_in * self.config.dry_mix + wet_l * wet1 + wet_r * wet2);
        let out_r = sanitize_denormal(right_in * self.config.dry_mix + wet_r * wet1 + wet_l * wet2);
        Ok((out_l, out_r))
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), SchroederReverbError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(SchroederReverbError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (out_l, out_r) = self.process_frame(left_in[i], right_in[i])?;
            left_out[i] = out_l;
            right_out[i] = out_r;
        }
        Ok(())
    }
}

pub fn measure_signal_energy(samples: &[f32]) -> f32 {
    let mut energy = 0.0_f32;
    for &sample in samples {
        if sample.is_finite() {
            energy += sample * sample;
        }
    }
    energy
}

fn compute_comb_delays(
    sample_rate_hz: f32,
    spread_ratio: f32,
) -> Result<[usize; NUM_COMBS], SchroederReverbError> {
    let mut delays = [0usize; NUM_COMBS];
    for (idx, &base_sec) in BASE_COMB_DELAYS_SEC.iter().enumerate() {
        let scaled = base_sec * (1.0 + spread_ratio) * sample_rate_hz;
        let clamped = round_positive_to_usize(scaled).clamp(1, MAX_COMB_DELAY);
        delays[idx] = clamped;
    }
    for delay in delays {
        if delay == 0 || delay > MAX_COMB_DELAY {
            return Err(SchroederReverbError::InvalidCombDelay);
        }
    }
    Ok(delays)
}

fn compute_allpass_delays(
    sample_rate_hz: f32,
    spread_ratio: f32,
) -> Result<[usize; NUM_ALLPASSES], SchroederReverbError> {
    let mut delays = [0usize; NUM_ALLPASSES];
    for (idx, &base_sec) in BASE_ALLPASS_DELAYS_SEC.iter().enumerate() {
        let scaled = base_sec * (1.0 + spread_ratio) * sample_rate_hz;
        let clamped = round_positive_to_usize(scaled).clamp(1, MAX_ALLPASS_DELAY);
        delays[idx] = clamped;
    }
    for delay in delays {
        if delay == 0 || delay > MAX_ALLPASS_DELAY {
            return Err(SchroederReverbError::InvalidAllpassDelay);
        }
    }
    Ok(delays)
}

fn round_positive_to_usize(value: f32) -> usize {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    (value + 0.5) as usize
}

fn sanitize_denormal(value: f32) -> f32 {
    if value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn approx_ln(x: f32) -> f32 {
    let bits = x.to_bits();
    let exp = ((bits >> 23) & 0xFF) as i32 - 127;
    let mantissa = f32::from_bits((bits & 0x007F_FFFF) | 0x3F80_0000);
    let t = (mantissa - 1.0) / (mantissa + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = 0.0_f32;
    let mut k = 0_usize;
    while k < 12 {
        sum += power / ((2 * k + 1) as f32);
        power *= t2;
        k += 1;
    }
    2.0 * sum + (exp as f32) * LN_2
}

#[cfg(test)]
mod tests;
