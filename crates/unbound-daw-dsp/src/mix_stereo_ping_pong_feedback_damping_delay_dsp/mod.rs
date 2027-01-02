#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MAX_FEEDBACK_GAIN: f32 = 1.25;
const MIN_DAMPING_CUTOFF_HZ: f32 = 20.0;
const MIN_SATURATION_DRIVE: f32 = 0.1;
const MAX_SATURATION_DRIVE: f32 = 16.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-24;
const SATURATION_ENGAGE_THRESHOLD: f32 = 0.15;
const TWO_PI_F64: f64 = 6.283_185_307_179_586;
const LN_2_F64: f64 = 0.693_147_180_559_945_3;
const SAT_LINEAR_LIMIT: f32 = 3.0;
const SAT_NUM_CONST: f32 = 27.0;
const SAT_DEN_COEFF: f32 = 9.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PingPongDelayError {
    InvalidSampleRate,
    InvalidDelayTime,
    InvalidFeedbackMatrix,
    InvalidDampingCutoff,
    InvalidSaturationDrive,
    InvalidMix,
    InvalidStereoWidth,
    InvalidInputPan,
    InvalidBufferCapacity,
    MismatchedBlockLengths,
}

impl PingPongDelayError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于有效范围内",
            Self::InvalidDelayTime => "延迟时间必须为有限非负数且不超过缓冲容量上限",
            Self::InvalidFeedbackMatrix => "反馈矩阵增益或交叉耦合参数超出安全范围",
            Self::InvalidDampingCutoff => "阻尼截止频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidSaturationDrive => "饱和驱动参数必须为有限正数且处于允许范围内",
            Self::InvalidMix => "干湿混合比必须为有限数值且位于 0 到 1 之间",
            Self::InvalidStereoWidth => "立体声宽度必须为有限数值且位于 0 到 1 之间",
            Self::InvalidInputPan => "输入声像必须为有限数值且位于 -1 到 1 之间",
            Self::InvalidBufferCapacity => "延迟缓冲容量必须大于 1",
            Self::MismatchedBlockLengths => "左右声道输入与输出缓冲长度必须一致",
        }
    }
}

impl fmt::Display for PingPongDelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PingPongDelayConfig {
    pub sample_rate_hz: f32,
    pub delay_left_ms: f32,
    pub delay_right_ms: f32,
    pub feedback_gain: f32,
    pub cross_feed: f32,
    pub feedback_polarity_invert: bool,
    pub damping_cutoff_hz: f32,
    pub saturation_drive: f32,
    pub dry_wet_mix: f32,
    pub input_pan: f32,
    pub stereo_width: f32,
}

impl Default for PingPongDelayConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            delay_left_ms: 375.0,
            delay_right_ms: 375.0,
            feedback_gain: 0.45,
            cross_feed: 1.0,
            feedback_polarity_invert: false,
            damping_cutoff_hz: 4_500.0,
            saturation_drive: 1.0,
            dry_wet_mix: 0.35,
            input_pan: -0.5,
            stereo_width: 1.0,
        }
    }
}

impl PingPongDelayConfig {
    pub fn validate(&self, max_delay_samples: usize) -> Result<(), PingPongDelayError> {
        if max_delay_samples < 2 {
            return Err(PingPongDelayError::InvalidBufferCapacity);
        }
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(PingPongDelayError::InvalidSampleRate);
        }
        let max_samples = (max_delay_samples - 1) as f32;
        let left_samples = ms_to_samples(self.delay_left_ms, self.sample_rate_hz);
        let right_samples = ms_to_samples(self.delay_right_ms, self.sample_rate_hz);
        if !self.delay_left_ms.is_finite()
            || self.delay_left_ms < 0.0
            || !left_samples.is_finite()
            || left_samples > max_samples
            || !self.delay_right_ms.is_finite()
            || self.delay_right_ms < 0.0
            || !right_samples.is_finite()
            || right_samples > max_samples
        {
            return Err(PingPongDelayError::InvalidDelayTime);
        }
        if !self.feedback_gain.is_finite()
            || self.feedback_gain < 0.0
            || self.feedback_gain > MAX_FEEDBACK_GAIN
            || !self.cross_feed.is_finite()
            || self.cross_feed < 0.0
            || self.cross_feed > 1.0
        {
            return Err(PingPongDelayError::InvalidFeedbackMatrix);
        }
        let nyquist = 0.5 * self.sample_rate_hz;
        if !self.damping_cutoff_hz.is_finite()
            || self.damping_cutoff_hz < MIN_DAMPING_CUTOFF_HZ
            || self.damping_cutoff_hz >= nyquist
        {
            return Err(PingPongDelayError::InvalidDampingCutoff);
        }
        if !self.saturation_drive.is_finite()
            || self.saturation_drive < MIN_SATURATION_DRIVE
            || self.saturation_drive > MAX_SATURATION_DRIVE
        {
            return Err(PingPongDelayError::InvalidSaturationDrive);
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(PingPongDelayError::InvalidMix);
        }
        if !self.input_pan.is_finite() || self.input_pan < -1.0 || self.input_pan > 1.0 {
            return Err(PingPongDelayError::InvalidInputPan);
        }
        if !self.stereo_width.is_finite() || self.stereo_width < 0.0 || self.stereo_width > 1.0 {
            return Err(PingPongDelayError::InvalidStereoWidth);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeedbackMatrix2x2 {
    pub m_ll: f32,
    pub m_lr: f32,
    pub m_rl: f32,
    pub m_rr: f32,
}

impl FeedbackMatrix2x2 {
    pub fn from_params(feedback_gain: f32, cross_feed: f32, invert_cross_polarity: bool) -> Self {
        let self_gain = feedback_gain * (1.0 - cross_feed);
        let sign = if invert_cross_polarity { -1.0 } else { 1.0 };
        let cross_gain = feedback_gain * cross_feed * sign;
        Self {
            m_ll: self_gain,
            m_lr: cross_gain,
            m_rl: cross_gain,
            m_rr: self_gain,
        }
    }

    pub fn apply(self, in_left: f32, in_right: f32) -> (f32, f32) {
        let out_left = self.m_ll * in_left + self.m_lr * in_right;
        let out_right = self.m_rl * in_left + self.m_rr * in_right;
        (out_left, out_right)
    }

    pub fn max_row_l1_norm(self) -> f32 {
        let left_norm = abs_f32(self.m_ll) + abs_f32(self.m_lr);
        let right_norm = abs_f32(self.m_rl) + abs_f32(self.m_rr);
        if left_norm >= right_norm {
            left_norm
        } else {
            right_norm
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnePoleDampingState {
    coeff: f32,
    z_left: f32,
    z_right: f32,
}

impl OnePoleDampingState {
    pub fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        Self {
            coeff: compute_damping_coeff(cutoff_hz, sample_rate_hz),
            z_left: 0.0,
            z_right: 0.0,
        }
    }

    pub fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        self.coeff = compute_damping_coeff(cutoff_hz, sample_rate_hz);
    }

    pub fn coeff(&self) -> f32 {
        self.coeff
    }

    pub fn process_left(&mut self, input: f32) -> f32 {
        let next = self.z_left + self.coeff * (input - self.z_left);
        self.z_left = flush_denormal(next);
        self.z_left
    }

    pub fn process_right(&mut self, input: f32) -> f32 {
        let next = self.z_right + self.coeff * (input - self.z_right);
        self.z_right = flush_denormal(next);
        self.z_right
    }

    pub fn reset(&mut self) {
        self.z_left = 0.0;
        self.z_right = 0.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PingPongDelayTelemetry {
    pub processed_frames: u64,
    pub peak_wet_left: f32,
    pub peak_wet_right: f32,
    pub peak_feedback_left: f32,
    pub peak_feedback_right: f32,
    pub saturation_engaged_frames: u64,
    pub sanitized_non_finite_samples: u64,
    pub effective_delay_left_samples: f32,
    pub effective_delay_right_samples: f32,
    pub damping_coeff: f32,
    pub matrix_row_l1_norm: f32,
}

#[derive(Debug, Clone)]
pub struct StereoPingPongDelayDsp<const MAX_DELAY_SAMPLES: usize> {
    buf_left: [f32; MAX_DELAY_SAMPLES],
    buf_right: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
    config: PingPongDelayConfig,
    matrix: FeedbackMatrix2x2,
    damping: OnePoleDampingState,
    delay_left_samples: f32,
    delay_right_samples: f32,
    telemetry: PingPongDelayTelemetry,
}

impl<const MAX_DELAY_SAMPLES: usize> StereoPingPongDelayDsp<MAX_DELAY_SAMPLES> {
    pub fn new(config: PingPongDelayConfig) -> Result<Self, PingPongDelayError> {
        config.validate(MAX_DELAY_SAMPLES)?;
        let matrix = FeedbackMatrix2x2::from_params(
            config.feedback_gain,
            config.cross_feed,
            config.feedback_polarity_invert,
        );
        let damping = OnePoleDampingState::new(config.damping_cutoff_hz, config.sample_rate_hz);
        let delay_left_samples = ms_to_samples(config.delay_left_ms, config.sample_rate_hz);
        let delay_right_samples = ms_to_samples(config.delay_right_ms, config.sample_rate_hz);
        let telemetry = PingPongDelayTelemetry {
            effective_delay_left_samples: delay_left_samples,
            effective_delay_right_samples: delay_right_samples,
            damping_coeff: damping.coeff(),
            matrix_row_l1_norm: matrix.max_row_l1_norm(),
            ..PingPongDelayTelemetry::default()
        };
        Ok(Self {
            buf_left: [0.0; MAX_DELAY_SAMPLES],
            buf_right: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
            config,
            matrix,
            damping,
            delay_left_samples,
            delay_right_samples,
            telemetry,
        })
    }

    pub fn set_config(&mut self, config: PingPongDelayConfig) -> Result<(), PingPongDelayError> {
        config.validate(MAX_DELAY_SAMPLES)?;
        self.matrix = FeedbackMatrix2x2::from_params(
            config.feedback_gain,
            config.cross_feed,
            config.feedback_polarity_invert,
        );
        self.damping
            .set_cutoff(config.damping_cutoff_hz, config.sample_rate_hz);
        self.delay_left_samples = ms_to_samples(config.delay_left_ms, config.sample_rate_hz);
        self.delay_right_samples = ms_to_samples(config.delay_right_ms, config.sample_rate_hz);
        self.config = config;
        self.telemetry.effective_delay_left_samples = self.delay_left_samples;
        self.telemetry.effective_delay_right_samples = self.delay_right_samples;
        self.telemetry.damping_coeff = self.damping.coeff();
        self.telemetry.matrix_row_l1_norm = self.matrix.max_row_l1_norm();
        Ok(())
    }

    pub fn config(&self) -> &PingPongDelayConfig {
        &self.config
    }

    pub fn telemetry(&self) -> &PingPongDelayTelemetry {
        &self.telemetry
    }

    pub fn reset(&mut self) {
        self.buf_left.fill(0.0);
        self.buf_right.fill(0.0);
        self.write_idx = 0;
        self.damping.reset();
        self.reset_telemetry();
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = PingPongDelayTelemetry {
            effective_delay_left_samples: self.delay_left_samples,
            effective_delay_right_samples: self.delay_right_samples,
            damping_coeff: self.damping.coeff(),
            matrix_row_l1_norm: self.matrix.max_row_l1_norm(),
            ..PingPongDelayTelemetry::default()
        };
    }

    pub fn process_frame(&mut self, in_left: f32, in_right: f32) -> (f32, f32) {
        let (dry_l, bad_l) = sanitize_sample(in_left);
        let (dry_r, bad_r) = sanitize_sample(in_right);
        self.telemetry.sanitized_non_finite_samples = self
            .telemetry
            .sanitized_non_finite_samples
            .saturating_add(bad_l + bad_r);

        let pan_l = 0.5 * (1.0 - self.config.input_pan);
        let pan_r = 0.5 * (1.0 + self.config.input_pan);
        let send_l = dry_l * (0.5 + pan_l * 0.5) + dry_r * (pan_l * 0.5);
        let send_r = dry_r * (0.5 + pan_r * 0.5) + dry_l * (pan_r * 0.5);

        let delayed_l =
            read_fractional_delay(&self.buf_left, self.write_idx, self.delay_left_samples);
        let delayed_r =
            read_fractional_delay(&self.buf_right, self.write_idx, self.delay_right_samples);

        let damped_l = self.damping.process_left(delayed_l);
        let damped_r = self.damping.process_right(delayed_r);

        let (fb_raw_l, fb_raw_r) = self.matrix.apply(damped_l, damped_r);
        let drive = self.config.saturation_drive;
        let inv_drive = 1.0 / drive;

        let driven_l = send_l + fb_raw_l;
        let driven_r = send_r + fb_raw_r;
        let sat_l = flush_denormal(soft_saturate_tanh(driven_l * drive) * inv_drive);
        let sat_r = flush_denormal(soft_saturate_tanh(driven_r * drive) * inv_drive);

        if abs_f32(driven_l * drive) >= SATURATION_ENGAGE_THRESHOLD
            || abs_f32(driven_r * drive) >= SATURATION_ENGAGE_THRESHOLD
        {
            self.telemetry.saturation_engaged_frames =
                self.telemetry.saturation_engaged_frames.saturating_add(1);
        }

        self.buf_left[self.write_idx] = sat_l;
        self.buf_right[self.write_idx] = sat_r;
        self.write_idx += 1;
        if self.write_idx >= MAX_DELAY_SAMPLES {
            self.write_idx = 0;
        }

        let (wet_l, wet_r) = apply_stereo_width(delayed_l, delayed_r, self.config.stereo_width);
        let wet_mix = self.config.dry_wet_mix;
        let dry_mix = 1.0 - wet_mix;
        let out_l = flush_denormal(dry_l * dry_mix + wet_l * wet_mix);
        let out_r = flush_denormal(dry_r * dry_mix + wet_r * wet_mix);

        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        self.telemetry.peak_wet_left = max_f32(self.telemetry.peak_wet_left, abs_f32(wet_l));
        self.telemetry.peak_wet_right = max_f32(self.telemetry.peak_wet_right, abs_f32(wet_r));
        self.telemetry.peak_feedback_left =
            max_f32(self.telemetry.peak_feedback_left, abs_f32(sat_l));
        self.telemetry.peak_feedback_right =
            max_f32(self.telemetry.peak_feedback_right, abs_f32(sat_r));

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), PingPongDelayError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(PingPongDelayError::MismatchedBlockLengths);
        }
        let mut idx = 0;
        while idx < len {
            let (ol, or) = self.process_frame(in_left[idx], in_right[idx]);
            out_left[idx] = ol;
            out_right[idx] = or;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PingPongDelayError> {
        let len = left.len();
        if right.len() != len {
            return Err(PingPongDelayError::MismatchedBlockLengths);
        }
        let mut idx = 0;
        while idx < len {
            let (ol, or) = self.process_frame(left[idx], right[idx]);
            left[idx] = ol;
            right[idx] = or;
            idx += 1;
        }
        Ok(())
    }
}

fn ms_to_samples(delay_ms: f32, sample_rate_hz: f32) -> f32 {
    delay_ms * 0.001 * sample_rate_hz
}

fn compute_damping_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let x = TWO_PI_F64 * (cutoff_hz as f64) / (sample_rate_hz as f64);
    let alpha = 1.0 - exp_neg_approx(x);
    let alpha_f32 = alpha as f32;
    if !alpha_f32.is_finite() {
        1.0
    } else if alpha_f32 < 0.0 {
        0.0
    } else if alpha_f32 > 1.0 {
        1.0
    } else {
        alpha_f32
    }
}

fn exp_neg_approx(x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 60.0 {
        return 0.0;
    }
    let k_float = x / LN_2_F64;
    let k = k_float as u32;
    let r = x - (k as f64) * LN_2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= -r / (n as f64);
        sum += term;
        n += 1;
    }
    let mut pow2 = 1.0;
    let mut shift = k;
    while shift > 0 {
        pow2 *= 0.5;
        shift -= 1;
    }
    let res = sum * pow2;
    if res < 0.0 {
        0.0
    } else if res > 1.0 {
        1.0
    } else {
        res
    }
}

pub fn soft_saturate_tanh(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= SAT_LINEAR_LIMIT {
        return 1.0;
    }
    if x <= -SAT_LINEAR_LIMIT {
        return -1.0;
    }
    let x2 = x * x;
    x * (SAT_NUM_CONST + x2) / (SAT_NUM_CONST + SAT_DEN_COEFF * x2)
}

fn read_fractional_delay<const N: usize>(
    buf: &[f32; N],
    write_idx: usize,
    delay_samples: f32,
) -> f32 {
    let clamped = if delay_samples < 0.0 {
        0.0
    } else if delay_samples > (N - 1) as f32 {
        (N - 1) as f32
    } else {
        delay_samples
    };
    let int_part = clamped as usize;
    let frac = clamped - int_part as f32;
    let idx0 = wrap_sub(write_idx, int_part, N);
    let idx1 = wrap_sub(idx0, 1, N);
    let s0 = buf[idx0];
    let s1 = buf[idx1];
    s0 + frac * (s1 - s0)
}

fn wrap_sub(base: usize, offset: usize, len: usize) -> usize {
    if base >= offset {
        base - offset
    } else {
        len - (offset - base)
    }
}

fn apply_stereo_width(left: f32, right: f32, width: f32) -> (f32, f32) {
    let mid = 0.5 * (left + right);
    let side = 0.5 * (left - right) * width;
    (mid + side, mid - side)
}

fn sanitize_sample(sample: f32) -> (f32, u64) {
    if sample.is_finite() {
        (sample, 0)
    } else {
        (0.0, 1)
    }
}

fn flush_denormal(sample: f32) -> f32 {
    if !sample.is_finite() || abs_f32(sample) < DENORMAL_THRESHOLD {
        0.0
    } else {
        sample
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

#[cfg(test)]
mod tests;
