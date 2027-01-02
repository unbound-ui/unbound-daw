#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 8192;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_SAMPLE_RATE: f32 = 8000.0;
const MAX_SAMPLE_RATE: f32 = 192000.0;
const MIN_RATE_HZ: f32 = 0.05;
const MAX_RATE_HZ: f32 = 10.0;
const MIN_DEPTH_MS: f32 = 0.0;
const MAX_DEPTH_MS: f32 = 20.0;
const MIN_BASE_DELAY_MS: f32 = 1.0;
const MAX_BASE_DELAY_MS: f32 = 60.0;
const MAX_ABS_FEEDBACK: f32 = 0.95;
const MIN_DAMPING_HZ: f32 = 200.0;
const MAX_DAMPING_HZ: f32 = 20000.0;
const MAX_STEREO_WIDTH: f32 = 1.5;
const MAX_OUTPUT_GAIN: f32 = 2.0;
const MAX_CROSS_FEED: f32 = 0.8;
const DC_BLOCK_R: f32 = 0.995;
const PI: f32 = 3.1415927;
const TAU: f32 = 6.2831855;
const HALF_PI: f32 = 1.5707964;
const QUARTER_TURNS: f32 = 0.25;
const MAX_DELAY_GUARD: f32 = (MAX_DELAY_SAMPLES - 4) as f32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChorusError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidDepthMs,
    InvalidBaseDelayMs,
    InvalidFeedback,
    InvalidDampingHz,
    InvalidWetMix,
    InvalidStereoWidth,
    InvalidOutputGain,
    InvalidPhaseSpread,
    InvalidCrossFeed,
    DelayOverflow,
    BufferLengthMismatch,
}

impl ChorusError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 192000 Hz 之间",
            Self::InvalidRateHz => "调制频率无效，必须在 0.05 Hz 至 10.0 Hz 之间",
            Self::InvalidDepthMs => "调制深度无效，必须在 0.0 ms 至 20.0 ms 之间",
            Self::InvalidBaseDelayMs => "基础延迟无效，必须在 1.0 ms 至 60.0 ms 之间",
            Self::InvalidFeedback => "反馈系数无效，必须在 -0.95 至 0.95 之间",
            Self::InvalidDampingHz => "反馈阻尼截止频率无效，必须在 200 Hz 至 20000 Hz 之间",
            Self::InvalidWetMix => "干湿比无效，必须在 0.0 至 1.0 之间",
            Self::InvalidStereoWidth => "立体声宽度无效，必须在 0.0 至 1.5 之间",
            Self::InvalidOutputGain => "输出增益无效，必须在 0.0 至 2.0 之间",
            Self::InvalidPhaseSpread => "相位分布无效，必须在 0.0 至 1.0 之间",
            Self::InvalidCrossFeed => "交叉反馈无效，必须在 0.0 至 0.8 之间",
            Self::DelayOverflow => "延迟总量超出环形缓冲区容量上限",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
        }
    }
}

impl fmt::Display for ChorusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for ChorusError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadratureChorusConfig {
    pub rate_hz: f32,
    pub depth_ms: f32,
    pub base_delay_ms: f32,
    pub feedback: f32,
    pub damping_hz: f32,
    pub wet_mix: f32,
    pub stereo_width: f32,
    pub output_gain: f32,
    pub phase_spread: f32,
    pub cross_feed: f32,
}

impl Default for QuadratureChorusConfig {
    fn default() -> Self {
        Self {
            rate_hz: 0.65,
            depth_ms: 4.5,
            base_delay_ms: 14.0,
            feedback: 0.32,
            damping_hz: 5200.0,
            wet_mix: 0.45,
            stereo_width: 1.0,
            output_gain: 1.0,
            phase_spread: 1.0,
            cross_feed: 0.18,
        }
    }
}

impl QuadratureChorusConfig {
    pub fn validate(&self, sample_rate: f32) -> Result<(), ChorusError> {
        if !sample_rate.is_finite()
            || sample_rate < MIN_SAMPLE_RATE
            || sample_rate > MAX_SAMPLE_RATE
        {
            return Err(ChorusError::InvalidSampleRate);
        }
        if !self.rate_hz.is_finite() || self.rate_hz < MIN_RATE_HZ || self.rate_hz > MAX_RATE_HZ {
            return Err(ChorusError::InvalidRateHz);
        }
        if !self.depth_ms.is_finite()
            || self.depth_ms < MIN_DEPTH_MS
            || self.depth_ms > MAX_DEPTH_MS
        {
            return Err(ChorusError::InvalidDepthMs);
        }
        if !self.base_delay_ms.is_finite()
            || self.base_delay_ms < MIN_BASE_DELAY_MS
            || self.base_delay_ms > MAX_BASE_DELAY_MS
        {
            return Err(ChorusError::InvalidBaseDelayMs);
        }
        if !self.feedback.is_finite() || abs_f32(self.feedback) > MAX_ABS_FEEDBACK {
            return Err(ChorusError::InvalidFeedback);
        }
        if !self.damping_hz.is_finite()
            || self.damping_hz < MIN_DAMPING_HZ
            || self.damping_hz > MAX_DAMPING_HZ
        {
            return Err(ChorusError::InvalidDampingHz);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(ChorusError::InvalidWetMix);
        }
        if !self.stereo_width.is_finite()
            || self.stereo_width < 0.0
            || self.stereo_width > MAX_STEREO_WIDTH
        {
            return Err(ChorusError::InvalidStereoWidth);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(ChorusError::InvalidOutputGain);
        }
        if !self.phase_spread.is_finite() || self.phase_spread < 0.0 || self.phase_spread > 1.0 {
            return Err(ChorusError::InvalidPhaseSpread);
        }
        if !self.cross_feed.is_finite() || self.cross_feed < 0.0 || self.cross_feed > MAX_CROSS_FEED
        {
            return Err(ChorusError::InvalidCrossFeed);
        }
        let max_delay_samples = (self.base_delay_ms + self.depth_ms) * sample_rate * 0.001;
        if max_delay_samples > MAX_DELAY_GUARD {
            return Err(ChorusError::DelayOverflow);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChorusSnapshot {
    pub phase_norm: f32,
    pub lfo_quad: [f32; 4],
    pub delay_samples: [f32; 4],
    pub damping_coeff: f32,
    pub processed_frames: u64,
    pub peak_wet: f32,
    pub peak_out: f32,
    pub feedback_energy: f32,
}

#[derive(Clone, Debug)]
pub struct QuadratureChorusDsp {
    buf_l: [f32; MAX_DELAY_SAMPLES],
    buf_r: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
    sample_rate: f32,
    config: QuadratureChorusConfig,
    lfo_phase: f32,
    damp_state_l: f32,
    damp_state_r: f32,
    damping_coeff: f32,
    dc_x_l: f32,
    dc_y_l: f32,
    dc_x_r: f32,
    dc_y_r: f32,
    processed_frames: u64,
    peak_wet: f32,
    peak_out: f32,
    feedback_energy: f32,
}

impl QuadratureChorusDsp {
    pub fn new(sample_rate: f32, config: QuadratureChorusConfig) -> Result<Self, ChorusError> {
        config.validate(sample_rate)?;
        let damping_coeff = compute_one_pole_coeff(config.damping_hz, sample_rate);
        Ok(Self {
            buf_l: [0.0; MAX_DELAY_SAMPLES],
            buf_r: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
            sample_rate,
            config,
            lfo_phase: 0.0,
            damp_state_l: 0.0,
            damp_state_r: 0.0,
            damping_coeff,
            dc_x_l: 0.0,
            dc_y_l: 0.0,
            dc_x_r: 0.0,
            dc_y_r: 0.0,
            processed_frames: 0,
            peak_wet: 0.0,
            peak_out: 0.0,
            feedback_energy: 0.0,
        })
    }

    pub fn with_defaults(sample_rate: f32) -> Result<Self, ChorusError> {
        Self::new(sample_rate, QuadratureChorusConfig::default())
    }

    pub fn set_config(&mut self, config: QuadratureChorusConfig) -> Result<(), ChorusError> {
        config.validate(self.sample_rate)?;
        self.config = config;
        self.damping_coeff = compute_one_pole_coeff(self.config.damping_hz, self.sample_rate);
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) -> Result<(), ChorusError> {
        self.config.validate(sample_rate)?;
        self.sample_rate = sample_rate;
        self.damping_coeff = compute_one_pole_coeff(self.config.damping_hz, self.sample_rate);
        Ok(())
    }

    pub fn config(&self) -> QuadratureChorusConfig {
        self.config
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn reset(&mut self) {
        self.buf_l = [0.0; MAX_DELAY_SAMPLES];
        self.buf_r = [0.0; MAX_DELAY_SAMPLES];
        self.write_pos = 0;
        self.lfo_phase = 0.0;
        self.damp_state_l = 0.0;
        self.damp_state_r = 0.0;
        self.dc_x_l = 0.0;
        self.dc_y_l = 0.0;
        self.dc_x_r = 0.0;
        self.dc_y_r = 0.0;
        self.processed_frames = 0;
        self.peak_wet = 0.0;
        self.peak_out = 0.0;
        self.feedback_energy = 0.0;
    }

    pub fn process_frame(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let safe_l = sanitize_sample(in_l);
        let safe_r = sanitize_sample(in_r);

        let lfo_quad = quadrature_lfo_values(self.lfo_phase, self.config.phase_spread);
        let delay_samples = self.compute_delay_taps(lfo_quad);

        let tap_l0 = read_linear_delay(&self.buf_l, self.write_pos, delay_samples[0]);
        let tap_l180 = read_linear_delay(&self.buf_l, self.write_pos, delay_samples[2]);
        let tap_r90 = read_linear_delay(&self.buf_r, self.write_pos, delay_samples[1]);
        let tap_r270 = read_linear_delay(&self.buf_r, self.write_pos, delay_samples[3]);

        let raw_wet_l = 0.5 * (tap_l0 + tap_l180);
        let raw_wet_r = 0.5 * (tap_r90 + tap_r270);

        let mid = 0.5 * (raw_wet_l + raw_wet_r);
        let side = 0.5 * (raw_wet_l - raw_wet_r) * self.config.stereo_width;
        let wet_l = mid + side;
        let wet_r = mid - side;

        let fb_mix_l =
            (1.0 - self.config.cross_feed) * raw_wet_l + self.config.cross_feed * raw_wet_r;
        let fb_mix_r =
            (1.0 - self.config.cross_feed) * raw_wet_r + self.config.cross_feed * raw_wet_l;

        self.damp_state_l += self.damping_coeff * (fb_mix_l - self.damp_state_l);
        self.damp_state_r += self.damping_coeff * (fb_mix_r - self.damp_state_r);

        let dc_l = self.damp_state_l - self.dc_x_l + DC_BLOCK_R * self.dc_y_l;
        self.dc_x_l = self.damp_state_l;
        self.dc_y_l = dc_l;

        let dc_r = self.damp_state_r - self.dc_x_r + DC_BLOCK_R * self.dc_y_r;
        self.dc_x_r = self.damp_state_r;
        self.dc_y_r = dc_r;

        let fb_l = tanh_soft_clip(dc_l * self.config.feedback);
        let fb_r = tanh_soft_clip(dc_r * self.config.feedback);

        self.buf_l[self.write_pos] = sanitize_sample(safe_l + fb_l);
        self.buf_r[self.write_pos] = sanitize_sample(safe_r + fb_r);
        self.write_pos = (self.write_pos + 1) & DELAY_MASK;

        let phase_inc = self.config.rate_hz / self.sample_rate;
        self.lfo_phase = wrap_phase(self.lfo_phase + phase_inc);

        let dry_gain = 1.0 - self.config.wet_mix;
        let wet_gain = self.config.wet_mix;
        let out_l = (safe_l * dry_gain + wet_l * wet_gain) * self.config.output_gain;
        let out_r = (safe_r * dry_gain + wet_r * wet_gain) * self.config.output_gain;

        let wet_peak = max_f32(abs_f32(wet_l), abs_f32(wet_r));
        let out_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        if wet_peak > self.peak_wet {
            self.peak_wet = wet_peak;
        }
        if out_peak > self.peak_out {
            self.peak_out = out_peak;
        }
        self.feedback_energy = 0.5 * (fb_l * fb_l + fb_r * fb_r);
        self.processed_frames = self.processed_frames.saturating_add(1);

        (sanitize_sample(out_l), sanitize_sample(out_r))
    }

    pub fn process_stereo_slices(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), ChorusError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(ChorusError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < len {
            let (l, r) = self.process_frame(in_l[idx], in_r[idx]);
            out_l[idx] = l;
            out_r[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, buf: &mut [f32]) -> Result<(), ChorusError> {
        if !buf.len().is_multiple_of(2) {
            return Err(ChorusError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < buf.len() {
            let (l, r) = self.process_frame(buf[idx], buf[idx + 1]);
            buf[idx] = l;
            buf[idx + 1] = r;
            idx += 2;
        }
        Ok(())
    }

    pub fn snapshot(&self) -> ChorusSnapshot {
        let lfo_quad = quadrature_lfo_values(self.lfo_phase, self.config.phase_spread);
        let delay_samples = self.compute_delay_taps(lfo_quad);
        ChorusSnapshot {
            phase_norm: self.lfo_phase,
            lfo_quad,
            delay_samples,
            damping_coeff: self.damping_coeff,
            processed_frames: self.processed_frames,
            peak_wet: self.peak_wet,
            peak_out: self.peak_out,
            feedback_energy: self.feedback_energy,
        }
    }

    fn compute_delay_taps(&self, lfo_quad: [f32; 4]) -> [f32; 4] {
        let ms_to_samples = self.sample_rate * 0.001;
        let base_samples = self.config.base_delay_ms * ms_to_samples;
        let depth_samples = self.config.depth_ms * ms_to_samples;
        [
            clamp_f32(
                base_samples + lfo_quad[0] * depth_samples,
                1.0,
                MAX_DELAY_GUARD,
            ),
            clamp_f32(
                base_samples + lfo_quad[1] * depth_samples,
                1.0,
                MAX_DELAY_GUARD,
            ),
            clamp_f32(
                base_samples + lfo_quad[2] * depth_samples,
                1.0,
                MAX_DELAY_GUARD,
            ),
            clamp_f32(
                base_samples + lfo_quad[3] * depth_samples,
                1.0,
                MAX_DELAY_GUARD,
            ),
        ]
    }
}

pub fn quadrature_lfo_values(phase: f32, phase_spread: f32) -> [f32; 4] {
    let spread = clamp_f32(phase_spread, 0.0, 1.0);
    let step = QUARTER_TURNS * spread;
    [
        sin_turns(wrap_phase(phase)),
        sin_turns(wrap_phase(phase + step)),
        sin_turns(wrap_phase(phase + step * 2.0)),
        sin_turns(wrap_phase(phase + step * 3.0)),
    ]
}

pub fn read_linear_delay(
    buf: &[f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
    delay_samples: f32,
) -> f32 {
    let clamped = clamp_f32(delay_samples, 0.0, MAX_DELAY_GUARD);
    let int_part = floor_f32(clamped);
    let frac = clamped - int_part;
    let d0 = int_part as usize;
    let d1 = d0 + 1;
    let idx0 = write_pos.wrapping_sub(d0) & DELAY_MASK;
    let idx1 = write_pos.wrapping_sub(d1) & DELAY_MASK;
    let s0 = buf[idx0];
    let s1 = buf[idx1];
    s0 + frac * (s1 - s0)
}

pub fn compute_one_pole_coeff(cutoff_hz: f32, sample_rate: f32) -> f32 {
    if !cutoff_hz.is_finite() || !sample_rate.is_finite() || sample_rate <= 0.0 {
        return 0.0;
    }
    let ratio = clamp_f32(TAU * cutoff_hz / sample_rate, 0.0, 16.0);
    clamp_f32(1.0 - exp_neg(ratio), 0.0, 1.0)
}

pub fn sin_turns(turns: f32) -> f32 {
    let t = wrap_phase(turns);
    let mut x = t * TAU;
    if x > PI {
        x -= TAU;
    }
    let mut sign = 1.0;
    if x > HALF_PI {
        x = PI - x;
    } else if x < -HALF_PI {
        x = -PI - x;
    }
    if x < 0.0 {
        x = -x;
        sign = -1.0;
    }
    let x2 = x * x;
    let poly = x
        * (1.0
            + x2 * (-0.16666667 + x2 * (0.008333334 + x2 * (-0.0001984127 + x2 * 0.000002755732))));
    sign * clamp_f32(poly, -1.0, 1.0)
}

pub fn exp_neg(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 1.0;
    }
    if x >= 16.0 {
        return 0.0;
    }
    let scaled = x * 0.0625;
    let s2 = scaled * scaled;
    let s3 = s2 * scaled;
    let s4 = s2 * s2;
    let base = 1.0 - scaled + 0.5 * s2 - (1.0 / 6.0) * s3 + (1.0 / 24.0) * s4;
    let p2 = base * base;
    let p4 = p2 * p2;
    let p8 = p4 * p4;
    p8 * p8
}

pub fn tanh_soft_clip(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 3.0 {
        return 1.0;
    }
    if x <= -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn wrap_phase(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let mut wrapped = phase - floor_f32(phase);
    if wrapped >= 1.0 {
        wrapped -= 1.0;
    } else if wrapped < 0.0 {
        wrapped += 1.0;
    }
    wrapped
}

fn floor_f32(x: f32) -> f32 {
    let truncated = x as i64 as f32;
    if truncated > x {
        truncated - 1.0
    } else {
        truncated
    }
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

#[cfg(test)]
mod tests;
