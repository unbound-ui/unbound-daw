#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f32::consts::TAU;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MAX_DIFFUSION_ABS: f32 = 0.85;
const MAX_DECAY_FEEDBACK: f32 = 0.985;
const MAX_DAMPING: f32 = 0.99;
const MAX_GAIN: f32 = 4.0;
const MAX_STEREO_OFFSET: usize = 64;
const MAX_PRE_DELAY: usize = 1023;
const DENORMAL_THRESHOLD: f32 = 1.0e-24;
const STAGE_0_CAP: usize = 256;
const STAGE_1_CAP: usize = 384;
const STAGE_2_CAP: usize = 512;
const STAGE_3_CAP: usize = 768;
const TAIL_STAGE_0_CAP: usize = 384;
const TAIL_STAGE_1_CAP: usize = 512;
const COMB_CAP: usize = 2048;
const PRE_DELAY_CAP: usize = 1024;
const DEFAULT_STAGE_DELAYS: [usize; 4] = [113, 197, 337, 521];
const DEFAULT_COMB_DELAYS: [usize; 4] = [1117, 1301, 1483, 1699];
const DEFAULT_TAIL_STAGE_DELAYS: [usize; 2] = [223, 353];
const CROSS_FEED_RATIO: f32 = 0.12;
const COMB_SUM_SCALE: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchroederReverbError {
    InvalidSampleRate,
    InvalidDiffusion,
    InvalidDecayFeedback,
    InvalidDamping,
    InvalidDampingCutoff,
    InvalidMix,
    InvalidGain,
    InvalidStereoOffset,
    InvalidPreDelay,
    InvalidStageDelay,
    InvalidCombDelay,
    BufferLengthMismatch,
}

impl SchroederReverbError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限正数且位于允许范围内",
            Self::InvalidDiffusion => "全通扩散系数无效：必须为有限数且绝对值不超过上限",
            Self::InvalidDecayFeedback => "混响尾声反馈系数无效：必须为有限数且位于零到上限之间",
            Self::InvalidDamping => "高频阻尼系数无效：必须为有限数且位于零到上限之间",
            Self::InvalidDampingCutoff => "高频阻尼截止频率无效：必须为有限正数且低于奈奎斯特频率",
            Self::InvalidMix => "干湿混合比例无效：必须为有限数且位于零到一之间",
            Self::InvalidGain => "增益参数无效：必须为有限非负数且不超过上限",
            Self::InvalidStereoOffset => "立体声去相关偏移无效：超出固定缓冲区允许上限",
            Self::InvalidPreDelay => "预延迟长度无效：超出固定缓冲区允许上限",
            Self::InvalidStageDelay => "全通级联延迟长度无效：必须为正数且叠加偏移后不越界",
            Self::InvalidCombDelay => "阻尼反馈环路延迟长度无效：必须为正数且叠加偏移后不越界",
            Self::BufferLengthMismatch => "立体声缓冲区长度不一致：左右声道切片长度必须相等",
        }
    }
}

impl fmt::Display for SchroederReverbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Error for SchroederReverbError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SchroederReverbConfig {
    pub sample_rate_hz: f32,
    pub input_diffusion: f32,
    pub tank_diffusion: f32,
    pub decay_feedback: f32,
    pub damping: f32,
    pub stereo_decorrelation_samples: usize,
    pub pre_delay_samples: usize,
    pub wet_mix: f32,
    pub dry_mix: f32,
    pub input_gain: f32,
    pub output_gain: f32,
    pub stage_delays: [usize; 4],
    pub comb_delays: [usize; 4],
}

impl Default for SchroederReverbConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            input_diffusion: 0.625,
            tank_diffusion: 0.55,
            decay_feedback: 0.78,
            damping: 0.35,
            stereo_decorrelation_samples: 23,
            pre_delay_samples: 0,
            wet_mix: 0.35,
            dry_mix: 0.85,
            input_gain: 1.0,
            output_gain: 1.0,
            stage_delays: DEFAULT_STAGE_DELAYS,
            comb_delays: DEFAULT_COMB_DELAYS,
        }
    }
}

impl SchroederReverbConfig {
    pub fn validate(&self) -> Result<(), SchroederReverbError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_diffusion(self.input_diffusion)?;
        validate_diffusion(self.tank_diffusion)?;
        validate_decay_feedback(self.decay_feedback)?;
        validate_damping(self.damping)?;
        validate_mix(self.wet_mix)?;
        validate_mix(self.dry_mix)?;
        validate_gain(self.input_gain)?;
        validate_gain(self.output_gain)?;
        validate_stereo_offset(self.stereo_decorrelation_samples)?;
        validate_pre_delay(self.pre_delay_samples)?;
        validate_stage_delays(&self.stage_delays, self.stereo_decorrelation_samples)?;
        validate_comb_delays(&self.comb_delays, self.stereo_decorrelation_samples)?;
        Ok(())
    }

    pub fn damping_from_cutoff_hz(
        sample_rate_hz: f32,
        cutoff_hz: f32,
    ) -> Result<f32, SchroederReverbError> {
        validate_sample_rate(sample_rate_hz)?;
        let nyquist = sample_rate_hz * 0.5;
        if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= nyquist {
            return Err(SchroederReverbError::InvalidDampingCutoff);
        }
        let omega = TAU * cutoff_hz / sample_rate_hz;
        let alpha = omega / (1.0 + omega);
        let coeff = (1.0 - alpha).clamp(0.0, MAX_DAMPING);
        Ok(coeff)
    }

    pub fn max_stage_delay_limits() -> [usize; 4] {
        [
            STAGE_0_CAP - 1 - MAX_STEREO_OFFSET,
            STAGE_1_CAP - 1 - MAX_STEREO_OFFSET,
            STAGE_2_CAP - 1 - MAX_STEREO_OFFSET,
            STAGE_3_CAP - 1 - MAX_STEREO_OFFSET,
        ]
    }

    pub fn max_comb_delay_limit() -> usize {
        COMB_CAP - 1 - MAX_STEREO_OFFSET
    }

    pub fn max_stereo_offset() -> usize {
        MAX_STEREO_OFFSET
    }

    pub fn max_pre_delay() -> usize {
        MAX_PRE_DELAY
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReverbDiagnostics {
    pub processed_frames: u64,
    pub non_finite_inputs_sanitized: u64,
    pub peak_output_abs: f32,
    pub tail_energy_estimate: f32,
}

impl Default for ReverbDiagnostics {
    fn default() -> Self {
        Self {
            processed_frames: 0,
            non_finite_inputs_sanitized: 0,
            peak_output_abs: 0.0,
            tail_energy_estimate: 0.0,
        }
    }
}

#[inline]
fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[inline]
fn sanitize_input(value: f32, counter: &mut u64) -> f32 {
    if value.is_finite() {
        flush_denormal(value)
    } else {
        *counter = counter.saturating_add(1);
        0.0
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), SchroederReverbError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(SchroederReverbError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_diffusion(coeff: f32) -> Result<(), SchroederReverbError> {
    if !coeff.is_finite() || coeff.abs() > MAX_DIFFUSION_ABS {
        return Err(SchroederReverbError::InvalidDiffusion);
    }
    Ok(())
}

fn validate_decay_feedback(feedback: f32) -> Result<(), SchroederReverbError> {
    if !feedback.is_finite() || !(0.0..=MAX_DECAY_FEEDBACK).contains(&feedback) {
        return Err(SchroederReverbError::InvalidDecayFeedback);
    }
    Ok(())
}

fn validate_damping(damping: f32) -> Result<(), SchroederReverbError> {
    if !damping.is_finite() || !(0.0..=MAX_DAMPING).contains(&damping) {
        return Err(SchroederReverbError::InvalidDamping);
    }
    Ok(())
}

fn validate_mix(mix: f32) -> Result<(), SchroederReverbError> {
    if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
        return Err(SchroederReverbError::InvalidMix);
    }
    Ok(())
}

fn validate_gain(gain: f32) -> Result<(), SchroederReverbError> {
    if !gain.is_finite() || !(0.0..=MAX_GAIN).contains(&gain) {
        return Err(SchroederReverbError::InvalidGain);
    }
    Ok(())
}

fn validate_stereo_offset(offset: usize) -> Result<(), SchroederReverbError> {
    if offset > MAX_STEREO_OFFSET {
        return Err(SchroederReverbError::InvalidStereoOffset);
    }
    Ok(())
}

fn validate_pre_delay(pre_delay: usize) -> Result<(), SchroederReverbError> {
    if pre_delay > MAX_PRE_DELAY {
        return Err(SchroederReverbError::InvalidPreDelay);
    }
    Ok(())
}

fn validate_stage_delays(
    delays: &[usize; 4],
    stereo_offset: usize,
) -> Result<(), SchroederReverbError> {
    let caps = [STAGE_0_CAP, STAGE_1_CAP, STAGE_2_CAP, STAGE_3_CAP];
    let mut index = 0;
    while index < 4 {
        let delay = delays[index];
        let right_delay = match delay.checked_add(stereo_offset) {
            Some(v) => v,
            None => return Err(SchroederReverbError::InvalidStageDelay),
        };
        if delay == 0 || right_delay >= caps[index] {
            return Err(SchroederReverbError::InvalidStageDelay);
        }
        index += 1;
    }
    Ok(())
}

fn validate_comb_delays(
    delays: &[usize; 4],
    stereo_offset: usize,
) -> Result<(), SchroederReverbError> {
    let mut index = 0;
    while index < 4 {
        let delay = delays[index];
        let right_delay = match delay.checked_add(stereo_offset) {
            Some(v) => v,
            None => return Err(SchroederReverbError::InvalidCombDelay),
        };
        if delay == 0 || right_delay >= COMB_CAP {
            return Err(SchroederReverbError::InvalidCombDelay);
        }
        index += 1;
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct OnePoleDamper {
    damping: f32,
    state: f32,
}

impl OnePoleDamper {
    pub fn new(damping: f32) -> Result<Self, SchroederReverbError> {
        validate_damping(damping)?;
        Ok(Self {
            damping,
            state: 0.0,
        })
    }

    pub fn set_damping(&mut self, damping: f32) -> Result<(), SchroederReverbError> {
        validate_damping(damping)?;
        self.damping = damping;
        Ok(())
    }

    pub fn damping(&self) -> f32 {
        self.damping
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = flush_denormal(input);
        let y = flush_denormal((1.0 - self.damping) * x + self.damping * self.state);
        self.state = y;
        y
    }

    pub fn reset(&mut self) {
        self.state = 0.0;
    }
}

#[derive(Clone, Debug)]
pub struct FixedDelayLine<const CAP: usize> {
    buffer: [f32; CAP],
    write_index: usize,
    delay_samples: usize,
}

impl<const CAP: usize> FixedDelayLine<CAP> {
    pub fn new(delay_samples: usize) -> Result<Self, SchroederReverbError> {
        if CAP < 2 || delay_samples >= CAP {
            return Err(SchroederReverbError::InvalidPreDelay);
        }
        Ok(Self {
            buffer: [0.0; CAP],
            write_index: 0,
            delay_samples,
        })
    }

    pub fn set_delay_samples(&mut self, delay_samples: usize) -> Result<(), SchroederReverbError> {
        if delay_samples >= CAP {
            return Err(SchroederReverbError::InvalidPreDelay);
        }
        self.delay_samples = delay_samples;
        Ok(())
    }

    pub fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = flush_denormal(input);
        if self.delay_samples == 0 {
            self.buffer[self.write_index] = x;
            self.write_index += 1;
            if self.write_index >= CAP {
                self.write_index = 0;
            }
            return x;
        }
        let read_index = if self.write_index >= self.delay_samples {
            self.write_index - self.delay_samples
        } else {
            CAP + self.write_index - self.delay_samples
        };
        let delayed = self.buffer[read_index];
        self.buffer[self.write_index] = x;
        self.write_index += 1;
        if self.write_index >= CAP {
            self.write_index = 0;
        }
        flush_denormal(delayed)
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
    }
}

#[derive(Clone, Debug)]
pub struct AllpassStage<const CAP: usize> {
    buffer: [f32; CAP],
    write_index: usize,
    delay_samples: usize,
    coefficient: f32,
}

impl<const CAP: usize> AllpassStage<CAP> {
    pub fn new(delay_samples: usize, coefficient: f32) -> Result<Self, SchroederReverbError> {
        validate_diffusion(coefficient)?;
        if CAP < 2 || delay_samples == 0 || delay_samples >= CAP {
            return Err(SchroederReverbError::InvalidStageDelay);
        }
        Ok(Self {
            buffer: [0.0; CAP],
            write_index: 0,
            delay_samples,
            coefficient,
        })
    }

    pub fn set_coefficient(&mut self, coefficient: f32) -> Result<(), SchroederReverbError> {
        validate_diffusion(coefficient)?;
        self.coefficient = coefficient;
        Ok(())
    }

    pub fn set_delay_samples(&mut self, delay_samples: usize) -> Result<(), SchroederReverbError> {
        if delay_samples == 0 || delay_samples >= CAP {
            return Err(SchroederReverbError::InvalidStageDelay);
        }
        self.delay_samples = delay_samples;
        Ok(())
    }

    pub fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    pub fn coefficient(&self) -> f32 {
        self.coefficient
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = flush_denormal(input);
        let read_index = if self.write_index >= self.delay_samples {
            self.write_index - self.delay_samples
        } else {
            CAP + self.write_index - self.delay_samples
        };
        let delayed = self.buffer[read_index];
        let v = flush_denormal(x + self.coefficient * delayed);
        let output = flush_denormal(delayed - self.coefficient * v);
        self.buffer[self.write_index] = v;
        self.write_index += 1;
        if self.write_index >= CAP {
            self.write_index = 0;
        }
        output
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
    }
}

#[derive(Clone, Debug)]
pub struct DampedFeedbackComb<const CAP: usize> {
    buffer: [f32; CAP],
    write_index: usize,
    delay_samples: usize,
    feedback: f32,
    damper: OnePoleDamper,
}

impl<const CAP: usize> DampedFeedbackComb<CAP> {
    pub fn new(
        delay_samples: usize,
        feedback: f32,
        damping: f32,
    ) -> Result<Self, SchroederReverbError> {
        validate_decay_feedback(feedback)?;
        let damper = OnePoleDamper::new(damping)?;
        if CAP < 2 || delay_samples == 0 || delay_samples >= CAP {
            return Err(SchroederReverbError::InvalidCombDelay);
        }
        Ok(Self {
            buffer: [0.0; CAP],
            write_index: 0,
            delay_samples,
            feedback,
            damper,
        })
    }

    pub fn set_feedback(&mut self, feedback: f32) -> Result<(), SchroederReverbError> {
        validate_decay_feedback(feedback)?;
        self.feedback = feedback;
        Ok(())
    }

    pub fn set_damping(&mut self, damping: f32) -> Result<(), SchroederReverbError> {
        self.damper.set_damping(damping)
    }

    pub fn set_delay_samples(&mut self, delay_samples: usize) -> Result<(), SchroederReverbError> {
        if delay_samples == 0 || delay_samples >= CAP {
            return Err(SchroederReverbError::InvalidCombDelay);
        }
        self.delay_samples = delay_samples;
        Ok(())
    }

    pub fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = flush_denormal(input);
        let read_index = if self.write_index >= self.delay_samples {
            self.write_index - self.delay_samples
        } else {
            CAP + self.write_index - self.delay_samples
        };
        let delayed = flush_denormal(self.buffer[read_index]);
        let damped = self.damper.process_sample(delayed);
        let written = flush_denormal(x + self.feedback * damped);
        self.buffer[self.write_index] = written;
        self.write_index += 1;
        if self.write_index >= CAP {
            self.write_index = 0;
        }
        delayed
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
        self.damper.reset();
    }
}

#[derive(Clone, Debug)]
pub struct AllpassDiffuserCascade {
    stage0: AllpassStage<STAGE_0_CAP>,
    stage1: AllpassStage<STAGE_1_CAP>,
    stage2: AllpassStage<STAGE_2_CAP>,
    stage3: AllpassStage<STAGE_3_CAP>,
}

impl AllpassDiffuserCascade {
    pub fn new(delays: [usize; 4], coefficient: f32) -> Result<Self, SchroederReverbError> {
        Ok(Self {
            stage0: AllpassStage::new(delays[0], coefficient)?,
            stage1: AllpassStage::new(delays[1], coefficient)?,
            stage2: AllpassStage::new(delays[2], coefficient)?,
            stage3: AllpassStage::new(delays[3], coefficient)?,
        })
    }

    pub fn set_coefficient(&mut self, coefficient: f32) -> Result<(), SchroederReverbError> {
        validate_diffusion(coefficient)?;
        self.stage0.set_coefficient(coefficient)?;
        self.stage1.set_coefficient(coefficient)?;
        self.stage2.set_coefficient(coefficient)?;
        self.stage3.set_coefficient(coefficient)?;
        Ok(())
    }

    pub fn set_delays(&mut self, delays: [usize; 4]) -> Result<(), SchroederReverbError> {
        validate_stage_delays(&delays, 0)?;
        self.stage0.set_delay_samples(delays[0])?;
        self.stage1.set_delay_samples(delays[1])?;
        self.stage2.set_delay_samples(delays[2])?;
        self.stage3.set_delay_samples(delays[3])?;
        Ok(())
    }

    pub fn delays(&self) -> [usize; 4] {
        [
            self.stage0.delay_samples(),
            self.stage1.delay_samples(),
            self.stage2.delay_samples(),
            self.stage3.delay_samples(),
        ]
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let s0 = self.stage0.process_sample(input);
        let s1 = self.stage1.process_sample(s0);
        let s2 = self.stage2.process_sample(s1);
        self.stage3.process_sample(s2)
    }

    pub fn reset(&mut self) {
        self.stage0.reset();
        self.stage1.reset();
        self.stage2.reset();
        self.stage3.reset();
    }
}

#[derive(Clone, Debug)]
struct ReverbChannelCore {
    pre_delay: FixedDelayLine<PRE_DELAY_CAP>,
    input_cascade: AllpassDiffuserCascade,
    comb0: DampedFeedbackComb<COMB_CAP>,
    comb1: DampedFeedbackComb<COMB_CAP>,
    comb2: DampedFeedbackComb<COMB_CAP>,
    comb3: DampedFeedbackComb<COMB_CAP>,
    tail_ap0: AllpassStage<TAIL_STAGE_0_CAP>,
    tail_ap1: AllpassStage<TAIL_STAGE_1_CAP>,
    last_tail: f32,
}

impl ReverbChannelCore {
    fn new(config: &SchroederReverbConfig, offset: usize) -> Result<Self, SchroederReverbError> {
        let stage_delays = [
            config.stage_delays[0] + offset,
            config.stage_delays[1] + offset,
            config.stage_delays[2] + offset,
            config.stage_delays[3] + offset,
        ];
        let comb_delays = [
            config.comb_delays[0] + offset,
            config.comb_delays[1] + offset,
            config.comb_delays[2] + offset,
            config.comb_delays[3] + offset,
        ];
        Ok(Self {
            pre_delay: FixedDelayLine::new(config.pre_delay_samples)?,
            input_cascade: AllpassDiffuserCascade::new(stage_delays, config.input_diffusion)?,
            comb0: DampedFeedbackComb::new(comb_delays[0], config.decay_feedback, config.damping)?,
            comb1: DampedFeedbackComb::new(comb_delays[1], config.decay_feedback, config.damping)?,
            comb2: DampedFeedbackComb::new(comb_delays[2], config.decay_feedback, config.damping)?,
            comb3: DampedFeedbackComb::new(comb_delays[3], config.decay_feedback, config.damping)?,
            tail_ap0: AllpassStage::new(
                DEFAULT_TAIL_STAGE_DELAYS[0] + offset,
                config.tank_diffusion,
            )?,
            tail_ap1: AllpassStage::new(
                DEFAULT_TAIL_STAGE_DELAYS[1] + offset,
                config.tank_diffusion,
            )?,
            last_tail: 0.0,
        })
    }

    fn set_diffusion(
        &mut self,
        input_diffusion: f32,
        tank_diffusion: f32,
    ) -> Result<(), SchroederReverbError> {
        self.input_cascade.set_coefficient(input_diffusion)?;
        self.tail_ap0.set_coefficient(tank_diffusion)?;
        self.tail_ap1.set_coefficient(tank_diffusion)?;
        Ok(())
    }

    fn set_decay_feedback(&mut self, feedback: f32) -> Result<(), SchroederReverbError> {
        self.comb0.set_feedback(feedback)?;
        self.comb1.set_feedback(feedback)?;
        self.comb2.set_feedback(feedback)?;
        self.comb3.set_feedback(feedback)?;
        Ok(())
    }

    fn set_damping(&mut self, damping: f32) -> Result<(), SchroederReverbError> {
        self.comb0.set_damping(damping)?;
        self.comb1.set_damping(damping)?;
        self.comb2.set_damping(damping)?;
        self.comb3.set_damping(damping)?;
        Ok(())
    }

    fn set_pre_delay(&mut self, pre_delay_samples: usize) -> Result<(), SchroederReverbError> {
        self.pre_delay.set_delay_samples(pre_delay_samples)
    }

    fn set_decorrelation_offset(
        &mut self,
        base_stages: &[usize; 4],
        base_combs: &[usize; 4],
        offset: usize,
    ) -> Result<(), SchroederReverbError> {
        let stages = [
            base_stages[0] + offset,
            base_stages[1] + offset,
            base_stages[2] + offset,
            base_stages[3] + offset,
        ];
        self.input_cascade.set_delays(stages)?;
        self.comb0.set_delay_samples(base_combs[0] + offset)?;
        self.comb1.set_delay_samples(base_combs[1] + offset)?;
        self.comb2.set_delay_samples(base_combs[2] + offset)?;
        self.comb3.set_delay_samples(base_combs[3] + offset)?;
        self.tail_ap0
            .set_delay_samples(DEFAULT_TAIL_STAGE_DELAYS[0] + offset)?;
        self.tail_ap1
            .set_delay_samples(DEFAULT_TAIL_STAGE_DELAYS[1] + offset)?;
        Ok(())
    }

    fn process_wet(&mut self, input: f32, cross_input: f32) -> f32 {
        let delayed = self.pre_delay.process_sample(input);
        let diffused = self.input_cascade.process_sample(delayed);
        let tank_in = flush_denormal(diffused + CROSS_FEED_RATIO * cross_input);
        let sum = self.comb0.process_sample(tank_in)
            + self.comb1.process_sample(tank_in)
            + self.comb2.process_sample(tank_in)
            + self.comb3.process_sample(tank_in);
        let comb_out = flush_denormal(sum * COMB_SUM_SCALE);
        let t0 = self.tail_ap0.process_sample(comb_out);
        let t1 = self.tail_ap1.process_sample(t0);
        self.last_tail = t1;
        t1
    }

    fn reset(&mut self) {
        self.pre_delay.reset();
        self.input_cascade.reset();
        self.comb0.reset();
        self.comb1.reset();
        self.comb2.reset();
        self.comb3.reset();
        self.tail_ap0.reset();
        self.tail_ap1.reset();
        self.last_tail = 0.0;
    }
}

#[derive(Clone, Debug)]
pub struct SchroederAllpassReverb {
    config: SchroederReverbConfig,
    left: ReverbChannelCore,
    right: ReverbChannelCore,
    diagnostics: ReverbDiagnostics,
}

impl SchroederAllpassReverb {
    pub fn new(config: SchroederReverbConfig) -> Result<Self, SchroederReverbError> {
        config.validate()?;
        let left = ReverbChannelCore::new(&config, 0)?;
        let right = ReverbChannelCore::new(&config, config.stereo_decorrelation_samples)?;
        Ok(Self {
            config,
            left,
            right,
            diagnostics: ReverbDiagnostics::default(),
        })
    }

    pub fn config(&self) -> &SchroederReverbConfig {
        &self.config
    }

    pub fn diagnostics(&self) -> ReverbDiagnostics {
        self.diagnostics
    }

    pub fn set_diffusion(
        &mut self,
        input_diffusion: f32,
        tank_diffusion: f32,
    ) -> Result<(), SchroederReverbError> {
        validate_diffusion(input_diffusion)?;
        validate_diffusion(tank_diffusion)?;
        self.left.set_diffusion(input_diffusion, tank_diffusion)?;
        self.right.set_diffusion(input_diffusion, tank_diffusion)?;
        self.config.input_diffusion = input_diffusion;
        self.config.tank_diffusion = tank_diffusion;
        Ok(())
    }

    pub fn set_decay_feedback(&mut self, decay_feedback: f32) -> Result<(), SchroederReverbError> {
        validate_decay_feedback(decay_feedback)?;
        self.left.set_decay_feedback(decay_feedback)?;
        self.right.set_decay_feedback(decay_feedback)?;
        self.config.decay_feedback = decay_feedback;
        Ok(())
    }

    pub fn set_damping(&mut self, damping: f32) -> Result<(), SchroederReverbError> {
        validate_damping(damping)?;
        self.left.set_damping(damping)?;
        self.right.set_damping(damping)?;
        self.config.damping = damping;
        Ok(())
    }

    pub fn set_damping_cutoff_hz(&mut self, cutoff_hz: f32) -> Result<(), SchroederReverbError> {
        let damping =
            SchroederReverbConfig::damping_from_cutoff_hz(self.config.sample_rate_hz, cutoff_hz)?;
        self.set_damping(damping)
    }

    pub fn set_mix(&mut self, dry_mix: f32, wet_mix: f32) -> Result<(), SchroederReverbError> {
        validate_mix(dry_mix)?;
        validate_mix(wet_mix)?;
        self.config.dry_mix = dry_mix;
        self.config.wet_mix = wet_mix;
        Ok(())
    }

    pub fn set_stereo_decorrelation(
        &mut self,
        offset_samples: usize,
    ) -> Result<(), SchroederReverbError> {
        validate_stereo_offset(offset_samples)?;
        validate_stage_delays(&self.config.stage_delays, offset_samples)?;
        validate_comb_delays(&self.config.comb_delays, offset_samples)?;
        self.right.set_decorrelation_offset(
            &self.config.stage_delays,
            &self.config.comb_delays,
            offset_samples,
        )?;
        self.config.stereo_decorrelation_samples = offset_samples;
        Ok(())
    }

    pub fn set_pre_delay_samples(
        &mut self,
        pre_delay_samples: usize,
    ) -> Result<(), SchroederReverbError> {
        validate_pre_delay(pre_delay_samples)?;
        self.left.set_pre_delay(pre_delay_samples)?;
        self.right.set_pre_delay(pre_delay_samples)?;
        self.config.pre_delay_samples = pre_delay_samples;
        Ok(())
    }

    pub fn process_sample_stereo(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let dry_l = sanitize_input(left_in, &mut self.diagnostics.non_finite_inputs_sanitized);
        let dry_r = sanitize_input(right_in, &mut self.diagnostics.non_finite_inputs_sanitized);

        let scaled_l = flush_denormal(dry_l * self.config.input_gain);
        let scaled_r = flush_denormal(dry_r * self.config.input_gain);

        let prev_l = self.left.last_tail;
        let prev_r = self.right.last_tail;

        let wet_l = self.left.process_wet(scaled_l, prev_r);
        let wet_r = self.right.process_wet(scaled_r, prev_l);

        let out_l = flush_denormal(
            (self.config.dry_mix * dry_l + self.config.wet_mix * wet_l) * self.config.output_gain,
        );
        let out_r = flush_denormal(
            (self.config.dry_mix * dry_r + self.config.wet_mix * wet_r) * self.config.output_gain,
        );

        let abs_l = out_l.abs();
        let abs_r = out_r.abs();
        let frame_peak = if abs_l > abs_r { abs_l } else { abs_r };
        if frame_peak > self.diagnostics.peak_output_abs {
            self.diagnostics.peak_output_abs = frame_peak;
        }
        let inst_energy = 0.5 * (wet_l * wet_l + wet_r * wet_r);
        self.diagnostics.tail_energy_estimate =
            flush_denormal(0.99 * self.diagnostics.tail_energy_estimate + 0.01 * inst_energy);
        self.diagnostics.processed_frames = self.diagnostics.processed_frames.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let (out_l, out_r) = self.process_sample_stereo(input, input);
        flush_denormal(0.5 * (out_l + out_r))
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), SchroederReverbError> {
        if left.len() != right.len() {
            return Err(SchroederReverbError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (l, r) = self.process_sample_stereo(left[idx], right[idx]);
            left[idx] = l;
            right[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_mono(&mut self, samples: &mut [f32]) {
        let mut idx = 0;
        while idx < samples.len() {
            samples[idx] = self.process_sample_mono(samples[idx]);
            idx += 1;
        }
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.diagnostics = ReverbDiagnostics::default();
    }
}

#[cfg(test)]
mod tests;
