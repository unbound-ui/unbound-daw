#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f32::consts::PI;
use core::fmt;

const MAX_STABLE_FEEDBACK: f32 = 0.985;
const DENORMAL_FLOOR: f32 = 1.0e-20;
const SOFT_KNEE_RATIO: f32 = 0.75;
const DEFAULT_DAMPING_HZ: f32 = 6000.0;
const DEFAULT_FEEDBACK: f32 = 0.45;
const DEFAULT_CROSS_FEEDBACK: f32 = 1.0;
const DEFAULT_MIX: f32 = 0.35;
const DEFAULT_CLAMP_LIMIT: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PingPongDelayError {
    InvalidCapacity,
    InvalidSampleRate,
    InvalidDelaySamples,
    InvalidDelayMs,
    InvalidFeedback,
    InvalidCrossFeedback,
    InvalidDampingCutoff,
    InvalidMix,
    InvalidStabilityClamp,
}

impl PingPongDelayError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidCapacity => "延迟缓冲区容量必须大于零",
            Self::InvalidSampleRate => "采样率必须为有限正数",
            Self::InvalidDelaySamples => "延迟采样数必须大于零且不超过缓冲区容量减一",
            Self::InvalidDelayMs => "延迟毫秒数必须为有限正数且换算后不超过缓冲区容量",
            Self::InvalidFeedback => "反馈增益必须为有限数值且绝对值不超过稳定性上限",
            Self::InvalidCrossFeedback => "交叉反馈比例必须为有限数值且位于零到一之间",
            Self::InvalidDampingCutoff => "低通阻尼截止频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidMix => "干湿比必须为有限数值且位于零到一之间",
            Self::InvalidStabilityClamp => "稳定性钳位阈值必须为有限正数",
        }
    }
}

impl fmt::Display for PingPongDelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for PingPongDelayError {}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StereoFrame {
    pub left: f32,
    pub right: f32,
}

impl StereoFrame {
    pub fn new(left: f32, right: f32) -> Self {
        Self { left, right }
    }

    pub fn is_finite(self) -> bool {
        self.left.is_finite() && self.right.is_finite()
    }

    pub fn peak(self) -> f32 {
        let l = self.left.abs();
        let r = self.right.abs();
        if l >= r { l } else { r }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PingPongRouting {
    #[default]
    StereoCross,
    MonoSumLeftFirst,
    MonoSumRightFirst,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeedbackMatrix {
    feedback: f32,
    cross_ratio: f32,
    direct_gain: f32,
    cross_gain: f32,
}

impl FeedbackMatrix {
    pub fn new(feedback: f32, cross_ratio: f32) -> Result<Self, PingPongDelayError> {
        if !feedback.is_finite() || feedback.abs() > MAX_STABLE_FEEDBACK {
            return Err(PingPongDelayError::InvalidFeedback);
        }
        if !cross_ratio.is_finite() || !(0.0..=1.0).contains(&cross_ratio) {
            return Err(PingPongDelayError::InvalidCrossFeedback);
        }
        let direct_gain = feedback * (1.0 - cross_ratio);
        let cross_gain = feedback * cross_ratio;
        Ok(Self {
            feedback,
            cross_ratio,
            direct_gain,
            cross_gain,
        })
    }

    pub fn apply(self, delayed: StereoFrame) -> StereoFrame {
        let left = self.direct_gain * delayed.left + self.cross_gain * delayed.right;
        let right = self.cross_gain * delayed.left + self.direct_gain * delayed.right;
        StereoFrame::new(flush_denormal(left), flush_denormal(right))
    }

    pub fn feedback(self) -> f32 {
        self.feedback
    }

    pub fn cross_ratio(self) -> f32 {
        self.cross_ratio
    }

    pub fn direct_gain(self) -> f32 {
        self.direct_gain
    }

    pub fn cross_gain(self) -> f32 {
        self.cross_gain
    }

    pub fn spectral_radius(self) -> f32 {
        self.feedback.abs()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnePoleDamping {
    coeff: f32,
    z_left: f32,
    z_right: f32,
}

impl OnePoleDamping {
    pub fn new(sample_rate: f32, cutoff_hz: f32) -> Result<Self, PingPongDelayError> {
        let coeff = compute_damping_coeff(sample_rate, cutoff_hz)?;
        Ok(Self {
            coeff,
            z_left: 0.0,
            z_right: 0.0,
        })
    }

    pub fn set_cutoff(
        &mut self,
        sample_rate: f32,
        cutoff_hz: f32,
    ) -> Result<(), PingPongDelayError> {
        self.coeff = compute_damping_coeff(sample_rate, cutoff_hz)?;
        Ok(())
    }

    pub fn process_frame(&mut self, input: StereoFrame) -> StereoFrame {
        let g = 1.0 - self.coeff;
        self.z_left = flush_denormal(g * input.left + self.coeff * self.z_left);
        self.z_right = flush_denormal(g * input.right + self.coeff * self.z_right);
        StereoFrame::new(self.z_left, self.z_right)
    }

    pub fn reset(&mut self) {
        self.z_left = 0.0;
        self.z_right = 0.0;
    }

    pub fn coefficient(&self) -> f32 {
        self.coeff
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StabilityClamp {
    limit: f32,
    knee: f32,
    clamp_hits: u64,
}

impl StabilityClamp {
    pub fn new(limit: f32) -> Result<Self, PingPongDelayError> {
        if !limit.is_finite() || limit <= 0.0 {
            return Err(PingPongDelayError::InvalidStabilityClamp);
        }
        Ok(Self {
            limit,
            knee: limit * SOFT_KNEE_RATIO,
            clamp_hits: 0,
        })
    }

    pub fn process_sample(&mut self, sample: f32) -> f32 {
        if !sample.is_finite() {
            self.clamp_hits = self.clamp_hits.saturating_add(1);
            return 0.0;
        }
        let mag = sample.abs();
        if mag <= self.knee {
            return flush_denormal(sample);
        }
        self.clamp_hits = self.clamp_hits.saturating_add(1);
        let headroom = self.limit - self.knee;
        let excess = mag - self.knee;
        let shaped = self.knee + headroom * (excess / (excess + headroom));
        let signed = if sample < 0.0 { -shaped } else { shaped };
        signed.clamp(-self.limit, self.limit)
    }

    pub fn process_frame(&mut self, frame: StereoFrame) -> StereoFrame {
        StereoFrame::new(
            self.process_sample(frame.left),
            self.process_sample(frame.right),
        )
    }

    pub fn limit(&self) -> f32 {
        self.limit
    }

    pub fn clamp_hits(&self) -> u64 {
        self.clamp_hits
    }

    pub fn reset_stats(&mut self) {
        self.clamp_hits = 0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PingPongDelayParams {
    pub sample_rate: f32,
    pub delay_left_samples: usize,
    pub delay_right_samples: usize,
    pub feedback: f32,
    pub cross_feedback: f32,
    pub damping_cutoff_hz: f32,
    pub mix: f32,
    pub clamp_limit: f32,
    pub routing: PingPongRouting,
}

impl PingPongDelayParams {
    pub fn with_delay_ms(
        sample_rate: f32,
        left_ms: f32,
        right_ms: f32,
    ) -> Result<Self, PingPongDelayError> {
        validate_sample_rate(sample_rate)?;
        let delay_left_samples = ms_to_samples(sample_rate, left_ms)?;
        let delay_right_samples = ms_to_samples(sample_rate, right_ms)?;
        Ok(Self {
            sample_rate,
            delay_left_samples,
            delay_right_samples,
            feedback: DEFAULT_FEEDBACK,
            cross_feedback: DEFAULT_CROSS_FEEDBACK,
            damping_cutoff_hz: clamp_default_damping(sample_rate),
            mix: DEFAULT_MIX,
            clamp_limit: DEFAULT_CLAMP_LIMIT,
            routing: PingPongRouting::StereoCross,
        })
    }

    pub fn validate(&self, max_delay_samples: usize) -> Result<(), PingPongDelayError> {
        if max_delay_samples < 2 {
            return Err(PingPongDelayError::InvalidCapacity);
        }
        validate_sample_rate(self.sample_rate)?;
        validate_delay_samples(self.delay_left_samples, max_delay_samples)?;
        validate_delay_samples(self.delay_right_samples, max_delay_samples)?;
        let _ = FeedbackMatrix::new(self.feedback, self.cross_feedback)?;
        let _ = compute_damping_coeff(self.sample_rate, self.damping_cutoff_hz)?;
        validate_mix(self.mix)?;
        let _ = StabilityClamp::new(self.clamp_limit)?;
        Ok(())
    }
}

pub struct PingPongDelay<const MAX_DELAY_SAMPLES: usize> {
    left_buf: [f32; MAX_DELAY_SAMPLES],
    right_buf: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
    delay_left: usize,
    delay_right: usize,
    matrix: FeedbackMatrix,
    damping: OnePoleDamping,
    clamp: StabilityClamp,
    mix: f32,
    sample_rate: f32,
    routing: PingPongRouting,
    last_feedback_peak: f32,
}

impl<const MAX_DELAY_SAMPLES: usize> PingPongDelay<MAX_DELAY_SAMPLES> {
    pub fn new(params: PingPongDelayParams) -> Result<Self, PingPongDelayError> {
        params.validate(MAX_DELAY_SAMPLES)?;
        let matrix = FeedbackMatrix::new(params.feedback, params.cross_feedback)?;
        let damping = OnePoleDamping::new(params.sample_rate, params.damping_cutoff_hz)?;
        let clamp = StabilityClamp::new(params.clamp_limit)?;
        Ok(Self {
            left_buf: [0.0; MAX_DELAY_SAMPLES],
            right_buf: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
            delay_left: params.delay_left_samples,
            delay_right: params.delay_right_samples,
            matrix,
            damping,
            clamp,
            mix: params.mix,
            sample_rate: params.sample_rate,
            routing: params.routing,
            last_feedback_peak: 0.0,
        })
    }

    pub fn set_params(&mut self, params: PingPongDelayParams) -> Result<(), PingPongDelayError> {
        params.validate(MAX_DELAY_SAMPLES)?;
        self.matrix = FeedbackMatrix::new(params.feedback, params.cross_feedback)?;
        self.damping
            .set_cutoff(params.sample_rate, params.damping_cutoff_hz)?;
        self.clamp = StabilityClamp::new(params.clamp_limit)?;
        self.delay_left = params.delay_left_samples;
        self.delay_right = params.delay_right_samples;
        self.mix = params.mix;
        self.sample_rate = params.sample_rate;
        self.routing = params.routing;
        Ok(())
    }

    pub fn set_delay_samples(
        &mut self,
        left: usize,
        right: usize,
    ) -> Result<(), PingPongDelayError> {
        validate_delay_samples(left, MAX_DELAY_SAMPLES)?;
        validate_delay_samples(right, MAX_DELAY_SAMPLES)?;
        self.delay_left = left;
        self.delay_right = right;
        Ok(())
    }

    pub fn set_delay_ms(&mut self, left_ms: f32, right_ms: f32) -> Result<(), PingPongDelayError> {
        let left = ms_to_samples(self.sample_rate, left_ms)?;
        let right = ms_to_samples(self.sample_rate, right_ms)?;
        self.set_delay_samples(left, right)
    }

    pub fn set_feedback_matrix(
        &mut self,
        feedback: f32,
        cross_ratio: f32,
    ) -> Result<(), PingPongDelayError> {
        self.matrix = FeedbackMatrix::new(feedback, cross_ratio)?;
        Ok(())
    }

    pub fn set_damping_cutoff_hz(&mut self, cutoff_hz: f32) -> Result<(), PingPongDelayError> {
        self.damping.set_cutoff(self.sample_rate, cutoff_hz)
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), PingPongDelayError> {
        validate_mix(mix)?;
        self.mix = mix;
        Ok(())
    }

    pub fn set_routing(&mut self, routing: PingPongRouting) {
        self.routing = routing;
    }

    pub fn reset(&mut self) {
        self.left_buf = [0.0; MAX_DELAY_SAMPLES];
        self.right_buf = [0.0; MAX_DELAY_SAMPLES];
        self.write_pos = 0;
        self.damping.reset();
        self.clamp.reset_stats();
        self.last_feedback_peak = 0.0;
    }

    pub fn process_frame(&mut self, input: StereoFrame) -> StereoFrame {
        let dry_left = if input.left.is_finite() {
            input.left
        } else {
            0.0
        };
        let dry_right = if input.right.is_finite() {
            input.right
        } else {
            0.0
        };

        let read_left = (self.write_pos + MAX_DELAY_SAMPLES - self.delay_left) % MAX_DELAY_SAMPLES;
        let read_right =
            (self.write_pos + MAX_DELAY_SAMPLES - self.delay_right) % MAX_DELAY_SAMPLES;
        let delayed = StereoFrame::new(self.left_buf[read_left], self.right_buf[read_right]);

        let matrixed = self.matrix.apply(delayed);
        let damped = self.damping.process_frame(matrixed);
        let clamped_fb = self.clamp.process_frame(damped);
        self.last_feedback_peak = clamped_fb.peak();

        let injected = match self.routing {
            PingPongRouting::StereoCross => StereoFrame::new(dry_left, dry_right),
            PingPongRouting::MonoSumLeftFirst => {
                StereoFrame::new(0.5 * (dry_left + dry_right), 0.0)
            }
            PingPongRouting::MonoSumRightFirst => {
                StereoFrame::new(0.0, 0.5 * (dry_left + dry_right))
            }
        };

        let write_frame = self.clamp.process_frame(StereoFrame::new(
            injected.left + clamped_fb.left,
            injected.right + clamped_fb.right,
        ));
        self.left_buf[self.write_pos] = write_frame.left;
        self.right_buf[self.write_pos] = write_frame.right;
        self.write_pos = (self.write_pos + 1) % MAX_DELAY_SAMPLES;

        let dry_gain = 1.0 - self.mix;
        StereoFrame::new(
            flush_denormal(dry_gain * dry_left + self.mix * delayed.left),
            flush_denormal(dry_gain * dry_right + self.mix * delayed.right),
        )
    }

    pub fn process_block(&mut self, input: &[StereoFrame], output: &mut [StereoFrame]) -> usize {
        let count = if input.len() < output.len() {
            input.len()
        } else {
            output.len()
        };
        let mut idx = 0;
        while idx < count {
            output[idx] = self.process_frame(input[idx]);
            idx += 1;
        }
        count
    }

    pub fn matrix(&self) -> FeedbackMatrix {
        self.matrix
    }

    pub fn damping_coefficient(&self) -> f32 {
        self.damping.coefficient()
    }

    pub fn clamp_hits(&self) -> u64 {
        self.clamp.clamp_hits()
    }

    pub fn last_feedback_peak(&self) -> f32 {
        self.last_feedback_peak
    }

    pub fn delay_samples(&self) -> (usize, usize) {
        (self.delay_left, self.delay_right)
    }

    pub fn mix(&self) -> f32 {
        self.mix
    }

    pub fn routing(&self) -> PingPongRouting {
        self.routing
    }
}

fn validate_sample_rate(sample_rate: f32) -> Result<(), PingPongDelayError> {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return Err(PingPongDelayError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_delay_samples(
    samples: usize,
    max_delay_samples: usize,
) -> Result<(), PingPongDelayError> {
    if samples == 0 || samples >= max_delay_samples {
        return Err(PingPongDelayError::InvalidDelaySamples);
    }
    Ok(())
}

fn validate_mix(mix: f32) -> Result<(), PingPongDelayError> {
    if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
        return Err(PingPongDelayError::InvalidMix);
    }
    Ok(())
}

fn ms_to_samples(sample_rate: f32, ms: f32) -> Result<usize, PingPongDelayError> {
    if !ms.is_finite() || ms <= 0.0 {
        return Err(PingPongDelayError::InvalidDelayMs);
    }
    let scaled = sample_rate * ms * 0.001 + 0.5;
    if !scaled.is_finite() || scaled < 1.0 || scaled > (usize::MAX as f32) {
        return Err(PingPongDelayError::InvalidDelayMs);
    }
    Ok(scaled as usize)
}

fn clamp_default_damping(sample_rate: f32) -> f32 {
    let max_cutoff = sample_rate * 0.45;
    if DEFAULT_DAMPING_HZ < max_cutoff {
        DEFAULT_DAMPING_HZ
    } else {
        max_cutoff
    }
}

fn compute_damping_coeff(sample_rate: f32, cutoff_hz: f32) -> Result<f32, PingPongDelayError> {
    validate_sample_rate(sample_rate)?;
    let nyquist = sample_rate * 0.5;
    if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= nyquist {
        return Err(PingPongDelayError::InvalidDampingCutoff);
    }
    let omega = 2.0 * PI * cutoff_hz / sample_rate;
    Ok(exp_neg_f32(omega).clamp(0.0, 0.9999))
}

fn exp_neg_f32(x: f32) -> f32 {
    let clamped = if x < 0.0 {
        0.0
    } else if x > 20.0 {
        20.0
    } else {
        x
    };
    let t = -clamped / 16.0;
    let t2 = t * t;
    let t3 = t2 * t;
    let t4 = t3 * t;
    let t5 = t4 * t;
    let t6 = t5 * t;
    let base = 1.0
        + t
        + t2 * 0.5
        + t3 * (1.0 / 6.0)
        + t4 * (1.0 / 24.0)
        + t5 * (1.0 / 120.0)
        + t6 * (1.0 / 720.0);
    let p2 = base * base;
    let p4 = p2 * p2;
    let p8 = p4 * p4;
    p8 * p8
}

fn flush_denormal(value: f32) -> f32 {
    if value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

#[cfg(test)]
mod tests;
