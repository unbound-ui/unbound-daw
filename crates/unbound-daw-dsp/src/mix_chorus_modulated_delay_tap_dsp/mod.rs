#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_DELAY_SAMPLES: usize = 4096;
const MAX_TAPS: usize = 4;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192000.0;
const MIN_DELAY_MS: f32 = 1.0;
const MAX_DELAY_MS: f32 = 60.0;
const MAX_DEPTH_MS: f32 = 20.0;
const MIN_RATE_HZ: f32 = 0.01;
const MAX_RATE_HZ: f32 = 20.0;
const MIN_FEEDBACK: f32 = -0.85;
const MAX_FEEDBACK: f32 = 0.85;
const MIN_TONE_CUTOFF_HZ: f32 = 200.0;
const MAX_TONE_CUTOFF_HZ: f32 = 20000.0;
const MIN_HIGH_PASS_HZ: f32 = 20.0;
const MAX_HIGH_PASS_HZ: f32 = 2000.0;
const TWO_PI_F32: f32 = 6.2831855;
const SAFETY_HEADROOM_SAMPLES: usize = 4;
const SOFT_CLIP_THRESHOLD: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChorusTapError {
    InvalidSampleRate,
    InvalidTapCount,
    InvalidBaseDelayMs,
    InvalidDepthMs,
    InvalidRateHz,
    InvalidFeedback,
    InvalidMix,
    InvalidStereoWidth,
    InvalidToneCutoffHz,
    InvalidHighPassHz,
    InvalidTapPhaseOffset,
    InvalidTapGain,
    InvalidTapPan,
    InvalidTapDelayOffset,
    InvalidTapDepthScale,
    DelayExceedsCapacity,
    NonFiniteInput,
    BufferLengthMismatch,
}

impl ChorusTapError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为 8000.0 至 192000.0 Hz 之间的有限正数",
            Self::InvalidTapCount => "抽头数量无效：必须在 1 至 4 之间",
            Self::InvalidBaseDelayMs => "基础延迟时间无效：必须在 1.0 至 60.0 ms 之间",
            Self::InvalidDepthMs => "调制深度无效：必须在 0.0 至 20.0 ms 之间",
            Self::InvalidRateHz => "低频振荡速率无效：必须在 0.01 至 20.0 Hz 之间",
            Self::InvalidFeedback => "反馈系数无效：必须在 -0.85 至 0.85 之间",
            Self::InvalidMix => "干湿比无效：必须在 0.0 至 1.0 之间",
            Self::InvalidStereoWidth => "立体声宽度无效：必须在 0.0 至 1.0 之间",
            Self::InvalidToneCutoffHz => "音色低通截止频率无效：必须在 200.0 至 20000.0 Hz 之间",
            Self::InvalidHighPassHz => "高通滤波截止频率无效：必须在 20.0 至 2000.0 Hz 之间",
            Self::InvalidTapPhaseOffset => "抽头相位偏移无效：必须为有限数值",
            Self::InvalidTapGain => "抽头增益无效：必须在 0.0 至 1.0 之间",
            Self::InvalidTapPan => "抽头声像无效：必须在 -1.0 至 1.0 之间",
            Self::InvalidTapDelayOffset => "抽头延迟偏移无效：必须在 0.0 至 30.0 ms 之间",
            Self::InvalidTapDepthScale => "抽头深度缩放无效：必须在 0.0 至 2.0 之间",
            Self::DelayExceedsCapacity => "延迟时间与调制深度之和超过缓冲区容量上限",
            Self::NonFiniteInput => "输入音频采样包含非有限数值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for ChorusTapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    WarmSine,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChorusTapSpec {
    pub delay_offset_ms: f32,
    pub depth_scale: f32,
    pub phase_offset_turns: f32,
    pub gain: f32,
    pub pan: f32,
}

impl ChorusTapSpec {
    pub fn validate(&self) -> Result<(), ChorusTapError> {
        if !self.delay_offset_ms.is_finite()
            || self.delay_offset_ms < 0.0
            || self.delay_offset_ms > 30.0
        {
            return Err(ChorusTapError::InvalidTapDelayOffset);
        }
        if !self.depth_scale.is_finite() || self.depth_scale < 0.0 || self.depth_scale > 2.0 {
            return Err(ChorusTapError::InvalidTapDepthScale);
        }
        if !self.phase_offset_turns.is_finite() {
            return Err(ChorusTapError::InvalidTapPhaseOffset);
        }
        if !self.gain.is_finite() || self.gain < 0.0 || self.gain > 1.0 {
            return Err(ChorusTapError::InvalidTapGain);
        }
        if !self.pan.is_finite() || self.pan < -1.0 || self.pan > 1.0 {
            return Err(ChorusTapError::InvalidTapPan);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChorusConfig {
    pub sample_rate_hz: f32,
    pub tap_count: usize,
    pub base_delay_ms: f32,
    pub depth_ms: f32,
    pub rate_hz: f32,
    pub feedback: f32,
    pub mix: f32,
    pub stereo_width: f32,
    pub tone_cutoff_hz: f32,
    pub high_pass_hz: f32,
    pub waveform: LfoWaveform,
    pub taps: [ChorusTapSpec; MAX_TAPS],
}

impl ChorusConfig {
    pub fn default_quad(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            tap_count: 4,
            base_delay_ms: 12.0,
            depth_ms: 3.5,
            rate_hz: 0.65,
            feedback: 0.22,
            mix: 0.45,
            stereo_width: 0.85,
            tone_cutoff_hz: 7500.0,
            high_pass_hz: 140.0,
            waveform: LfoWaveform::Sine,
            taps: [
                ChorusTapSpec {
                    delay_offset_ms: 0.0,
                    depth_scale: 1.0,
                    phase_offset_turns: 0.0,
                    gain: 0.9,
                    pan: -0.75,
                },
                ChorusTapSpec {
                    delay_offset_ms: 3.2,
                    depth_scale: 0.85,
                    phase_offset_turns: 0.25,
                    gain: 0.85,
                    pan: 0.75,
                },
                ChorusTapSpec {
                    delay_offset_ms: 6.4,
                    depth_scale: 1.1,
                    phase_offset_turns: 0.5,
                    gain: 0.75,
                    pan: -0.35,
                },
                ChorusTapSpec {
                    delay_offset_ms: 9.1,
                    depth_scale: 0.95,
                    phase_offset_turns: 0.75,
                    gain: 0.75,
                    pan: 0.35,
                },
            ],
        }
    }

    pub fn default_dual(sample_rate_hz: f32) -> Self {
        let mut cfg = Self::default_quad(sample_rate_hz);
        cfg.tap_count = 2;
        cfg.base_delay_ms = 10.0;
        cfg.depth_ms = 2.8;
        cfg.rate_hz = 0.52;
        cfg.feedback = 0.15;
        cfg.mix = 0.5;
        cfg.stereo_width = 1.0;
        cfg.taps[0] = ChorusTapSpec {
            delay_offset_ms: 0.0,
            depth_scale: 1.0,
            phase_offset_turns: 0.0,
            gain: 1.0,
            pan: -0.85,
        };
        cfg.taps[1] = ChorusTapSpec {
            delay_offset_ms: 2.5,
            depth_scale: 1.0,
            phase_offset_turns: 0.5,
            gain: 1.0,
            pan: 0.85,
        };
        cfg
    }

    pub fn validate(&self) -> Result<(), ChorusTapError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ChorusTapError::InvalidSampleRate);
        }
        if self.tap_count == 0 || self.tap_count > MAX_TAPS {
            return Err(ChorusTapError::InvalidTapCount);
        }
        if !self.base_delay_ms.is_finite()
            || self.base_delay_ms < MIN_DELAY_MS
            || self.base_delay_ms > MAX_DELAY_MS
        {
            return Err(ChorusTapError::InvalidBaseDelayMs);
        }
        if !self.depth_ms.is_finite() || self.depth_ms < 0.0 || self.depth_ms > MAX_DEPTH_MS {
            return Err(ChorusTapError::InvalidDepthMs);
        }
        if !self.rate_hz.is_finite() || self.rate_hz < MIN_RATE_HZ || self.rate_hz > MAX_RATE_HZ {
            return Err(ChorusTapError::InvalidRateHz);
        }
        if !self.feedback.is_finite()
            || self.feedback < MIN_FEEDBACK
            || self.feedback > MAX_FEEDBACK
        {
            return Err(ChorusTapError::InvalidFeedback);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(ChorusTapError::InvalidMix);
        }
        if !self.stereo_width.is_finite() || self.stereo_width < 0.0 || self.stereo_width > 1.0 {
            return Err(ChorusTapError::InvalidStereoWidth);
        }
        if !self.tone_cutoff_hz.is_finite()
            || self.tone_cutoff_hz < MIN_TONE_CUTOFF_HZ
            || self.tone_cutoff_hz > MAX_TONE_CUTOFF_HZ
        {
            return Err(ChorusTapError::InvalidToneCutoffHz);
        }
        if !self.high_pass_hz.is_finite()
            || self.high_pass_hz < MIN_HIGH_PASS_HZ
            || self.high_pass_hz > MAX_HIGH_PASS_HZ
        {
            return Err(ChorusTapError::InvalidHighPassHz);
        }

        let max_delay_ms = ChorusModulatedDelayTapDsp::max_supported_delay_ms(self.sample_rate_hz)?;
        let mut idx = 0;
        while idx < self.tap_count {
            let tap = &self.taps[idx];
            tap.validate()?;
            let worst_case_ms =
                self.base_delay_ms + tap.delay_offset_ms + self.depth_ms * tap.depth_scale;
            if worst_case_ms > max_delay_ms {
                return Err(ChorusTapError::DelayExceedsCapacity);
            }
            idx += 1;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChorusTelemetry {
    pub processed_frames: u64,
    pub lfo_phase_turns: f32,
    pub wet_peak_left: f32,
    pub wet_peak_right: f32,
    pub out_peak_left: f32,
    pub out_peak_right: f32,
    pub current_tap_delays_ms: [f32; MAX_TAPS],
    pub active_taps: usize,
    pub clipped_feedback_events: u64,
}

impl ChorusTelemetry {
    fn empty(active_taps: usize) -> Self {
        Self {
            processed_frames: 0,
            lfo_phase_turns: 0.0,
            wet_peak_left: 0.0,
            wet_peak_right: 0.0,
            out_peak_left: 0.0,
            out_peak_right: 0.0,
            current_tap_delays_ms: [0.0; MAX_TAPS],
            active_taps,
            clipped_feedback_events: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChorusModulatedDelayTapDsp {
    buf_left: [f32; MAX_DELAY_SAMPLES],
    buf_right: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
    lfo_phase: f32,
    tone_lp_left: f32,
    tone_lp_right: f32,
    hp_prev_in_left: f32,
    hp_prev_in_right: f32,
    hp_prev_out_left: f32,
    hp_prev_out_right: f32,
    feedback_left: f32,
    feedback_right: f32,
    tone_coeff: f32,
    hp_coeff: f32,
    config: ChorusConfig,
    telemetry: ChorusTelemetry,
}

impl ChorusModulatedDelayTapDsp {
    pub fn max_supported_delay_ms(sample_rate_hz: f32) -> Result<f32, ChorusTapError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ChorusTapError::InvalidSampleRate);
        }
        let usable_samples = (MAX_DELAY_SAMPLES - SAFETY_HEADROOM_SAMPLES) as f32;
        Ok(usable_samples * 1000.0 / sample_rate_hz)
    }

    pub fn new(config: ChorusConfig) -> Result<Self, ChorusTapError> {
        config.validate()?;
        let tone_coeff = one_pole_coeff(config.tone_cutoff_hz, config.sample_rate_hz);
        let hp_coeff = high_pass_coeff(config.high_pass_hz, config.sample_rate_hz);
        let tap_count = config.tap_count;
        Ok(Self {
            buf_left: [0.0; MAX_DELAY_SAMPLES],
            buf_right: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
            lfo_phase: 0.0,
            tone_lp_left: 0.0,
            tone_lp_right: 0.0,
            hp_prev_in_left: 0.0,
            hp_prev_in_right: 0.0,
            hp_prev_out_left: 0.0,
            hp_prev_out_right: 0.0,
            feedback_left: 0.0,
            feedback_right: 0.0,
            tone_coeff,
            hp_coeff,
            config,
            telemetry: ChorusTelemetry::empty(tap_count),
        })
    }

    pub fn set_config(&mut self, config: ChorusConfig) -> Result<(), ChorusTapError> {
        config.validate()?;
        self.tone_coeff = one_pole_coeff(config.tone_cutoff_hz, config.sample_rate_hz);
        self.hp_coeff = high_pass_coeff(config.high_pass_hz, config.sample_rate_hz);
        self.config = config;
        self.telemetry.active_taps = config.tap_count;
        Ok(())
    }

    pub fn config(&self) -> &ChorusConfig {
        &self.config
    }

    pub fn telemetry(&self) -> &ChorusTelemetry {
        &self.telemetry
    }

    pub fn reset(&mut self) {
        self.buf_left = [0.0; MAX_DELAY_SAMPLES];
        self.buf_right = [0.0; MAX_DELAY_SAMPLES];
        self.write_pos = 0;
        self.lfo_phase = 0.0;
        self.tone_lp_left = 0.0;
        self.tone_lp_right = 0.0;
        self.hp_prev_in_left = 0.0;
        self.hp_prev_in_right = 0.0;
        self.hp_prev_out_left = 0.0;
        self.hp_prev_out_right = 0.0;
        self.feedback_left = 0.0;
        self.feedback_right = 0.0;
        self.telemetry = ChorusTelemetry::empty(self.config.tap_count);
    }

    pub fn reset_peaks(&mut self) {
        self.telemetry.wet_peak_left = 0.0;
        self.telemetry.wet_peak_right = 0.0;
        self.telemetry.out_peak_left = 0.0;
        self.telemetry.out_peak_right = 0.0;
    }

    pub fn read_tap_delay_ms(&self, tap_index: usize) -> Option<f32> {
        if tap_index >= self.config.tap_count {
            return None;
        }
        Some(self.telemetry.current_tap_delays_ms[tap_index])
    }

    pub fn process_frame(
        &mut self,
        in_left: f32,
        in_right: f32,
    ) -> Result<(f32, f32), ChorusTapError> {
        if !in_left.is_finite() || !in_right.is_finite() {
            return Err(ChorusTapError::NonFiniteInput);
        }

        let fb_raw_left = in_left + self.feedback_left * self.config.feedback;
        let fb_raw_right = in_right + self.feedback_right * self.config.feedback;
        if abs_f32(fb_raw_left) > SOFT_CLIP_THRESHOLD || abs_f32(fb_raw_right) > SOFT_CLIP_THRESHOLD
        {
            self.telemetry.clipped_feedback_events =
                self.telemetry.clipped_feedback_events.saturating_add(1);
        }

        self.buf_left[self.write_pos] = flush_denormal(soft_clip_f32(fb_raw_left));
        self.buf_right[self.write_pos] = flush_denormal(soft_clip_f32(fb_raw_right));

        let mut wet_left = 0.0;
        let mut wet_right = 0.0;
        let mut gain_sum = 0.0;
        let ms_to_samples = self.config.sample_rate_hz * 0.001;
        let max_delay_samples = (MAX_DELAY_SAMPLES - SAFETY_HEADROOM_SAMPLES) as f32;

        let mut idx = 0;
        while idx < self.config.tap_count {
            let tap = self.config.taps[idx];
            let lfo = lfo_wave_sample(
                self.lfo_phase + tap.phase_offset_turns,
                self.config.waveform,
            );
            let mod_ms = 0.5 * (lfo + 1.0) * self.config.depth_ms * tap.depth_scale;
            let delay_ms = self.config.base_delay_ms + tap.delay_offset_ms + mod_ms;
            let delay_samples = clamp_f32(delay_ms * ms_to_samples, 1.0, max_delay_samples);
            self.telemetry.current_tap_delays_ms[idx] = delay_samples / ms_to_samples;

            let sample_l = read_hermite(&self.buf_left, self.write_pos, delay_samples);
            let sample_r = read_hermite(&self.buf_right, self.write_pos, delay_samples);

            let effective_pan = tap.pan * self.config.stereo_width;
            let (pan_l, pan_r) = equal_power_pan(effective_pan);
            let mid = 0.5 * (sample_l + sample_r);
            let tap_l =
                sample_l * self.config.stereo_width + mid * (1.0 - self.config.stereo_width);
            let tap_r =
                sample_r * self.config.stereo_width + mid * (1.0 - self.config.stereo_width);

            wet_left += tap_l * tap.gain * pan_l;
            wet_right += tap_r * tap.gain * pan_r;
            gain_sum += tap.gain;
            idx += 1;
        }

        if gain_sum > 0.0 {
            let norm = 1.0 / sqrt_approx(gain_sum);
            wet_left *= norm;
            wet_right *= norm;
        }

        self.tone_lp_left =
            flush_denormal(self.tone_lp_left + self.tone_coeff * (wet_left - self.tone_lp_left));
        self.tone_lp_right =
            flush_denormal(self.tone_lp_right + self.tone_coeff * (wet_right - self.tone_lp_right));

        let hp_l = flush_denormal(
            self.hp_coeff * (self.hp_prev_out_left + self.tone_lp_left - self.hp_prev_in_left),
        );
        let hp_r = flush_denormal(
            self.hp_coeff * (self.hp_prev_out_right + self.tone_lp_right - self.hp_prev_in_right),
        );
        self.hp_prev_in_left = self.tone_lp_left;
        self.hp_prev_in_right = self.tone_lp_right;
        self.hp_prev_out_left = hp_l;
        self.hp_prev_out_right = hp_r;

        self.feedback_left = soft_clip_f32(hp_l);
        self.feedback_right = soft_clip_f32(hp_r);

        let wet_mix = self.config.mix;
        let dry_mix = 1.0 - wet_mix;
        let out_left = dry_mix * in_left + wet_mix * hp_l;
        let out_right = dry_mix * in_right + wet_mix * hp_r;

        let wet_abs_l = abs_f32(hp_l);
        let wet_abs_r = abs_f32(hp_r);
        let out_abs_l = abs_f32(out_left);
        let out_abs_r = abs_f32(out_right);
        if wet_abs_l > self.telemetry.wet_peak_left {
            self.telemetry.wet_peak_left = wet_abs_l;
        }
        if wet_abs_r > self.telemetry.wet_peak_right {
            self.telemetry.wet_peak_right = wet_abs_r;
        }
        if out_abs_l > self.telemetry.out_peak_left {
            self.telemetry.out_peak_left = out_abs_l;
        }
        if out_abs_r > self.telemetry.out_peak_right {
            self.telemetry.out_peak_right = out_abs_r;
        }

        self.write_pos += 1;
        if self.write_pos >= MAX_DELAY_SAMPLES {
            self.write_pos = 0;
        }
        self.lfo_phase =
            wrap_phase(self.lfo_phase + self.config.rate_hz / self.config.sample_rate_hz);
        self.telemetry.lfo_phase_turns = self.lfo_phase;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        Ok((out_left, out_right))
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ChorusTapError> {
        if left.len() != right.len() {
            return Err(ChorusTapError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx])?;
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }
}

fn read_hermite(buf: &[f32; MAX_DELAY_SAMPLES], write_pos: usize, delay_samples: f32) -> f32 {
    let base_delay = floor_f32(delay_samples);
    let frac = delay_samples - base_delay;
    let d1 = base_delay as usize;
    let len = MAX_DELAY_SAMPLES;

    let i1 = (write_pos + len - (d1 % len)) % len;
    let i0 = (i1 + 1) % len;
    let i2 = (i1 + len - 1) % len;
    let i3 = (i1 + len - 2) % len;

    hermite_interpolate(buf[i0], buf[i1], buf[i2], buf[i3], frac)
}

fn hermite_interpolate(y0: f32, y1: f32, y2: f32, y3: f32, frac: f32) -> f32 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}

fn lfo_wave_sample(phase_turns: f32, waveform: LfoWaveform) -> f32 {
    let p = wrap_phase(phase_turns);
    match waveform {
        LfoWaveform::Sine => sin_turns_f32(p),
        LfoWaveform::Triangle => {
            if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            }
        }
        LfoWaveform::WarmSine => {
            let s = sin_turns_f32(p);
            let second = sin_turns_f32(wrap_phase(p * 2.0));
            clamp_f32(s * 0.88 + second * 0.12, -1.0, 1.0)
        }
    }
}

fn equal_power_pan(pan: f32) -> (f32, f32) {
    let p = clamp_f32(pan, -1.0, 1.0);
    let angle_turns = (p + 1.0) * 0.125;
    let left = cos_turns_f32(angle_turns);
    let right = sin_turns_f32(angle_turns);
    (left, right)
}

fn one_pole_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let omega = TWO_PI_F32 * cutoff_hz / sample_rate_hz;
    clamp_f32(1.0 - exp_neg_approx(omega), 0.0, 1.0)
}

fn high_pass_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let rc = 1.0 / (TWO_PI_F32 * cutoff_hz);
    let dt = 1.0 / sample_rate_hz;
    clamp_f32(rc / (rc + dt), 0.0, 0.9999)
}

fn soft_clip_f32(x: f32) -> f32 {
    let abs_x = abs_f32(x);
    if abs_x <= 0.75 {
        return x;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let excess = abs_x - 0.75;
    sign * (0.75 + excess / (1.0 + excess * excess * 0.5 + excess * 0.5))
}

fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < 1.0e-20 { 0.0 } else { x }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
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

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

fn wrap_phase(phase: f32) -> f32 {
    let frac = phase - floor_f32(phase);
    if frac < 0.0 { frac + 1.0 } else { frac }
}

fn sin_turns_f32(phase: f32) -> f32 {
    let p = wrap_phase(phase);
    let (sign, q) = if p < 0.25 {
        (1.0, p)
    } else if p < 0.5 {
        (1.0, 0.5 - p)
    } else if p < 0.75 {
        (-1.0, p - 0.5)
    } else {
        (-1.0, 1.0 - p)
    };
    let x = q * TWO_PI_F32;
    let x2 = x * x;
    let poly = x * (1.0 - x2 * (0.16666667 - x2 * (0.008333334 - x2 * 0.0001984127)));
    sign * clamp_f32(poly, -1.0, 1.0)
}

fn cos_turns_f32(phase: f32) -> f32 {
    sin_turns_f32(phase + 0.25)
}

fn exp_neg_approx(x: f32) -> f32 {
    if x <= 0.0 {
        return 1.0;
    }
    if x > 20.0 {
        return 0.0;
    }
    let mut scaled = x;
    let mut squarings = 0;
    while scaled > 0.5 && squarings < 12 {
        scaled *= 0.5;
        squarings += 1;
    }
    let s2 = scaled * scaled;
    let num = 1.0 - 0.5 * scaled + s2 * 0.083333336;
    let den = 1.0 + 0.5 * scaled + s2 * 0.083333336;
    let mut val = num / den;
    let mut k = 0;
    while k < squarings {
        val *= val;
        k += 1;
    }
    clamp_f32(val, 0.0, 1.0)
}

fn sqrt_approx(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut estimate = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 8 {
        estimate = 0.5 * (estimate + x / estimate);
        i += 1;
    }
    estimate
}

#[cfg(test)]
mod tests;
