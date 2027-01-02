#![cfg_attr(not(test), no_std)]

use core::f32::consts::PI;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 2048;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_DELAY_GUARD: f32 = 2.0;
const MAX_DELAY_GUARD: f32 = (MAX_DELAY_SAMPLES - 4) as f32;
const TAU: f32 = PI * 2.0;
const ZERO_CROSS_EPS_SAMPLES: f32 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoShape {
    Sine,
    Triangle,
    RampUp,
    RampDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelayPolarity {
    Positive,
    Negative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpMode {
    Linear,
    CubicLagrange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlangerError {
    InvalidSampleRate,
    InvalidCenterDelay,
    InvalidDepth,
    InvalidRateHz,
    InvalidFeedback,
    InvalidMix,
    InvalidStereoPhase,
    InvalidDamping,
    InvalidSmoothingMs,
    InvalidManualOffset,
    BufferLengthMismatch,
    NonFiniteSample,
}

impl FlangerError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCenterDelay => "基准延迟时间必须为有限数且在 0.5 ms 至 20.0 ms 之间",
            Self::InvalidDepth => "调制深度必须为有限数且不能超过基准延迟时间或缓冲区上限",
            Self::InvalidRateHz => "低频振荡速率必须为有限数且在 0.01 Hz 至 20.0 Hz 之间",
            Self::InvalidFeedback => "反馈系数必须为有限数且在 -0.95 至 0.95 之间",
            Self::InvalidMix => "干湿比必须为有限数且在 0.0 至 1.0 之间",
            Self::InvalidStereoPhase => "立体声相位差必须为有限数且在 0.0 至 360.0 度之间",
            Self::InvalidDamping => "反馈阻尼系数必须为有限数且在 0.0 至 1.0 之间",
            Self::InvalidSmoothingMs => "参数平滑时间必须为有限数且在 0.0 ms 至 200.0 ms 之间",
            Self::InvalidManualOffset => "手动偏移量必须为有限数且在 -1.0 至 1.0 之间",
            Self::BufferLengthMismatch => "输入与输出声道缓冲区长度不一致",
            Self::NonFiniteSample => "检测到非有限音频采样值",
        }
    }
}

impl fmt::Display for FlangerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlangerConfig {
    pub sample_rate: f32,
    pub center_delay_ms: f32,
    pub depth_ms: f32,
    pub rate_hz: f32,
    pub feedback: f32,
    pub mix: f32,
    pub stereo_phase_deg: f32,
    pub damping: f32,
    pub smoothing_ms: f32,
    pub lfo_shape: LfoShape,
    pub polarity: DelayPolarity,
    pub interp_mode: InterpMode,
}

impl Default for FlangerConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            center_delay_ms: 5.0,
            depth_ms: 4.0,
            rate_hz: 0.35,
            feedback: 0.45,
            mix: 0.5,
            stereo_phase_deg: 90.0,
            damping: 0.35,
            smoothing_ms: 12.0,
            lfo_shape: LfoShape::Sine,
            polarity: DelayPolarity::Negative,
            interp_mode: InterpMode::CubicLagrange,
        }
    }
}

impl FlangerConfig {
    pub fn validate(&self) -> Result<(), FlangerError> {
        if !self.sample_rate.is_finite() || !(8_000.0..=384_000.0).contains(&self.sample_rate) {
            return Err(FlangerError::InvalidSampleRate);
        }
        if !self.center_delay_ms.is_finite() || !(0.5..=20.0).contains(&self.center_delay_ms) {
            return Err(FlangerError::InvalidCenterDelay);
        }
        let center_samples = ms_to_samples(self.center_delay_ms, self.sample_rate);
        if !(MIN_DELAY_GUARD..=MAX_DELAY_GUARD).contains(&center_samples) {
            return Err(FlangerError::InvalidCenterDelay);
        }
        if !self.depth_ms.is_finite() || self.depth_ms < 0.0 || self.depth_ms > self.center_delay_ms
        {
            return Err(FlangerError::InvalidDepth);
        }
        let depth_samples = ms_to_samples(self.depth_ms, self.sample_rate);
        if center_samples + depth_samples > MAX_DELAY_GUARD
            || center_samples - depth_samples < MIN_DELAY_GUARD - 1.0
        {
            return Err(FlangerError::InvalidDepth);
        }
        if !self.rate_hz.is_finite() || !(0.01..=20.0).contains(&self.rate_hz) {
            return Err(FlangerError::InvalidRateHz);
        }
        if !self.feedback.is_finite() || !(-0.95..=0.95).contains(&self.feedback) {
            return Err(FlangerError::InvalidFeedback);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(FlangerError::InvalidMix);
        }
        if !self.stereo_phase_deg.is_finite() || !(0.0..=360.0).contains(&self.stereo_phase_deg) {
            return Err(FlangerError::InvalidStereoPhase);
        }
        if !self.damping.is_finite() || !(0.0..=1.0).contains(&self.damping) {
            return Err(FlangerError::InvalidDamping);
        }
        if !self.smoothing_ms.is_finite() || !(0.0..=200.0).contains(&self.smoothing_ms) {
            return Err(FlangerError::InvalidSmoothingMs);
        }
        Ok(())
    }

    pub fn center_delay_samples(&self) -> f32 {
        ms_to_samples(self.center_delay_ms, self.sample_rate)
    }

    pub fn depth_samples(&self) -> f32 {
        ms_to_samples(self.depth_ms, self.sample_rate)
    }

    pub fn max_delay_samples(&self) -> usize {
        MAX_DELAY_SAMPLES
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlangerTelemetry {
    pub last_lfo_left: f32,
    pub last_lfo_right: f32,
    pub last_offset_samples_left: f32,
    pub last_offset_samples_right: f32,
    pub zero_crossings_left: u64,
    pub zero_crossings_right: u64,
    pub peak_output_abs: f32,
    pub processed_frames: u64,
}

impl Default for FlangerTelemetry {
    fn default() -> Self {
        Self {
            last_lfo_left: 0.0,
            last_lfo_right: 0.0,
            last_offset_samples_left: 0.0,
            last_offset_samples_right: 0.0,
            zero_crossings_left: 0,
            zero_crossings_right: 0,
            peak_output_abs: 0.0,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone)]
struct DelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
}

impl DelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
        }
    }

    fn clear(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_idx = 0;
    }

    fn write(&mut self, sample: f32) {
        self.buffer[self.write_idx] = sanitize_sample(sample);
        self.write_idx = (self.write_idx + 1) & DELAY_MASK;
    }

    fn read_int(&self, delay_samples: usize) -> f32 {
        let clamped = delay_samples.min(MAX_DELAY_SAMPLES - 1);
        let read_idx = (self.write_idx + MAX_DELAY_SAMPLES - 1 - clamped) & DELAY_MASK;
        self.buffer[read_idx]
    }

    fn read_frac(&self, delay_samples: f32, mode: InterpMode) -> f32 {
        let d = clamp_f32(delay_samples, 0.0, (MAX_DELAY_SAMPLES - 4) as f32);
        let d_int = d as usize;
        let frac = d - (d_int as f32);
        match mode {
            InterpMode::Linear => {
                let s0 = self.read_int(d_int);
                let s1 = self.read_int(d_int + 1);
                s0 + (s1 - s0) * frac
            }
            InterpMode::CubicLagrange => {
                let base = if d_int == 0 { 0 } else { d_int - 1 };
                let x = if d_int == 0 { frac } else { frac + 1.0 };
                let y0 = self.read_int(base);
                let y1 = self.read_int(base + 1);
                let y2 = self.read_int(base + 2);
                let y3 = self.read_int(base + 3);
                let c0 = y0 * (-(x - 1.0) * (x - 2.0) * (x - 3.0) / 6.0);
                let c1 = y1 * (x * (x - 2.0) * (x - 3.0) * 0.5);
                let c2 = y2 * (-x * (x - 1.0) * (x - 3.0) * 0.5);
                let c3 = y3 * (x * (x - 1.0) * (x - 2.0) / 6.0);
                c0 + c1 + c2 + c3
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct ThroughZeroCombFlanger {
    config: FlangerConfig,
    dry_left: DelayLine,
    dry_right: DelayLine,
    wet_left: DelayLine,
    wet_right: DelayLine,
    fb_lp_left: f32,
    fb_lp_right: f32,
    lfo_phase: f32,
    manual_offset: Option<f32>,
    smooth_coeff: f32,
    smooth_feedback: f32,
    smooth_mix: f32,
    smooth_depth_samples: f32,
    prev_sign_left: i8,
    prev_sign_right: i8,
    telemetry: FlangerTelemetry,
}

impl ThroughZeroCombFlanger {
    pub fn new(config: FlangerConfig) -> Result<Self, FlangerError> {
        config.validate()?;
        let smooth_coeff = compute_smooth_coeff(config.smoothing_ms, config.sample_rate);
        let depth_samples = config.depth_samples();
        Ok(Self {
            config,
            dry_left: DelayLine::new(),
            dry_right: DelayLine::new(),
            wet_left: DelayLine::new(),
            wet_right: DelayLine::new(),
            fb_lp_left: 0.0,
            fb_lp_right: 0.0,
            lfo_phase: 0.0,
            manual_offset: None,
            smooth_coeff,
            smooth_feedback: config.feedback,
            smooth_mix: config.mix,
            smooth_depth_samples: depth_samples,
            prev_sign_left: 0,
            prev_sign_right: 0,
            telemetry: FlangerTelemetry::default(),
        })
    }

    pub fn config(&self) -> FlangerConfig {
        self.config
    }

    pub fn set_config(&mut self, config: FlangerConfig) -> Result<(), FlangerError> {
        config.validate()?;
        self.config = config;
        self.smooth_coeff = compute_smooth_coeff(config.smoothing_ms, config.sample_rate);
        Ok(())
    }

    pub fn set_manual_offset(&mut self, offset: Option<f32>) -> Result<(), FlangerError> {
        if let Some(val) = offset
            && (!val.is_finite() || !(-1.0..=1.0).contains(&val))
        {
            return Err(FlangerError::InvalidManualOffset);
        }
        self.manual_offset = offset;
        Ok(())
    }

    pub fn snap_parameters(&mut self) {
        self.smooth_feedback = self.config.feedback;
        self.smooth_mix = self.config.mix;
        self.smooth_depth_samples = self.config.depth_samples();
    }

    pub fn reset(&mut self) {
        self.dry_left.clear();
        self.dry_right.clear();
        self.wet_left.clear();
        self.wet_right.clear();
        self.fb_lp_left = 0.0;
        self.fb_lp_right = 0.0;
        self.lfo_phase = 0.0;
        self.prev_sign_left = 0;
        self.prev_sign_right = 0;
        self.telemetry = FlangerTelemetry::default();
        self.snap_parameters();
    }

    pub fn latency_samples(&self) -> usize {
        self.config.center_delay_samples() as usize
    }

    pub fn telemetry(&self) -> FlangerTelemetry {
        self.telemetry
    }

    pub fn is_at_zero_crossing(&self) -> bool {
        abs_f32(self.telemetry.last_offset_samples_left) <= ZERO_CROSS_EPS_SAMPLES
            || abs_f32(self.telemetry.last_offset_samples_right) <= ZERO_CROSS_EPS_SAMPLES
    }

    pub fn process_frame(&mut self, input_left: f32, input_right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(input_left);
        let in_r = sanitize_sample(input_right);

        self.smooth_feedback += (self.config.feedback - self.smooth_feedback) * self.smooth_coeff;
        self.smooth_mix += (self.config.mix - self.smooth_mix) * self.smooth_coeff;
        let target_depth = self.config.depth_samples();
        self.smooth_depth_samples += (target_depth - self.smooth_depth_samples) * self.smooth_coeff;

        let center = self.config.center_delay_samples();
        let (lfo_l, lfo_r) = match self.manual_offset {
            Some(val) => (val, val),
            None => {
                let phase_r = wrap_unit(self.lfo_phase + self.config.stereo_phase_deg / 360.0);
                let vl = eval_lfo(self.lfo_phase, self.config.lfo_shape);
                let vr = eval_lfo(phase_r, self.config.lfo_shape);
                self.lfo_phase =
                    wrap_unit(self.lfo_phase + self.config.rate_hz / self.config.sample_rate);
                (vl, vr)
            }
        };

        let offset_l = self.smooth_depth_samples * lfo_l;
        let offset_r = self.smooth_depth_samples * lfo_r;

        let delay_l = clamp_f32(center + offset_l, MIN_DELAY_GUARD - 1.0, MAX_DELAY_GUARD);
        let delay_r = clamp_f32(center + offset_r, MIN_DELAY_GUARD - 1.0, MAX_DELAY_GUARD);

        let raw_wet_l = in_l + self.fb_lp_left * self.smooth_feedback;
        let raw_wet_r = in_r + self.fb_lp_right * self.smooth_feedback;
        let has_feedback = abs_f32(self.smooth_feedback) > 1.0e-6;
        let wet_in_l = if has_feedback {
            soft_clip_tanh(raw_wet_l)
        } else {
            raw_wet_l
        };
        let wet_in_r = if has_feedback {
            soft_clip_tanh(raw_wet_r)
        } else {
            raw_wet_r
        };

        self.dry_left.write(in_l);
        self.dry_right.write(in_r);
        self.wet_left.write(wet_in_l);
        self.wet_right.write(wet_in_r);

        let dry_delayed_l = self.dry_left.read_frac(center, self.config.interp_mode);
        let dry_delayed_r = self.dry_right.read_frac(center, self.config.interp_mode);
        let wet_delayed_l = self.wet_left.read_frac(delay_l, self.config.interp_mode);
        let wet_delayed_r = self.wet_right.read_frac(delay_r, self.config.interp_mode);

        let damp = clamp_f32(self.config.damping, 0.0, 1.0);
        let damp_keep = 1.0 - damp;
        self.fb_lp_left = self.fb_lp_left * damp + wet_delayed_l * damp_keep;
        self.fb_lp_right = self.fb_lp_right * damp + wet_delayed_r * damp_keep;

        let pol_sign = match self.config.polarity {
            DelayPolarity::Positive => 1.0,
            DelayPolarity::Negative => -1.0,
        };

        let comb_l = 0.5 * (dry_delayed_l + pol_sign * wet_delayed_l);
        let comb_r = 0.5 * (dry_delayed_r + pol_sign * wet_delayed_r);

        let out_l =
            sanitize_sample(dry_delayed_l * (1.0 - self.smooth_mix) + comb_l * self.smooth_mix);
        let out_r =
            sanitize_sample(dry_delayed_r * (1.0 - self.smooth_mix) + comb_r * self.smooth_mix);

        self.update_telemetry(lfo_l, lfo_r, offset_l, offset_r, out_l, out_r);
        (out_l, out_r)
    }

    pub fn process_frame_checked(
        &mut self,
        input_left: f32,
        input_right: f32,
    ) -> Result<(f32, f32), FlangerError> {
        if !input_left.is_finite() || !input_right.is_finite() {
            return Err(FlangerError::NonFiniteSample);
        }
        Ok(self.process_frame(input_left, input_right))
    }

    pub fn process_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), FlangerError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(FlangerError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (l, r) = self.process_frame(in_left[i], in_right[i]);
            out_left[i] = l;
            out_right[i] = r;
        }
        Ok(())
    }

    pub fn process_block_checked(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), FlangerError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(FlangerError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (l, r) = self.process_frame_checked(in_left[i], in_right[i])?;
            out_left[i] = l;
            out_right[i] = r;
        }
        Ok(())
    }

    fn update_telemetry(
        &mut self,
        lfo_l: f32,
        lfo_r: f32,
        offset_l: f32,
        offset_r: f32,
        out_l: f32,
        out_r: f32,
    ) {
        let sign_l = offset_sign(offset_l);
        let sign_r = offset_sign(offset_r);
        if self.prev_sign_left != 0 && sign_l != 0 && sign_l != self.prev_sign_left {
            self.telemetry.zero_crossings_left =
                self.telemetry.zero_crossings_left.saturating_add(1);
        } else if self.prev_sign_left != 0 && sign_l == 0 {
            self.telemetry.zero_crossings_left =
                self.telemetry.zero_crossings_left.saturating_add(1);
        }
        if self.prev_sign_right != 0 && sign_r != 0 && sign_r != self.prev_sign_right {
            self.telemetry.zero_crossings_right =
                self.telemetry.zero_crossings_right.saturating_add(1);
        } else if self.prev_sign_right != 0 && sign_r == 0 {
            self.telemetry.zero_crossings_right =
                self.telemetry.zero_crossings_right.saturating_add(1);
        }
        if sign_l != 0 {
            self.prev_sign_left = sign_l;
        }
        if sign_r != 0 {
            self.prev_sign_right = sign_r;
        }
        self.telemetry.last_lfo_left = lfo_l;
        self.telemetry.last_lfo_right = lfo_r;
        self.telemetry.last_offset_samples_left = offset_l;
        self.telemetry.last_offset_samples_right = offset_r;
        let peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        if peak > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = peak;
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
    }
}

fn offset_sign(val: f32) -> i8 {
    if val > ZERO_CROSS_EPS_SAMPLES {
        1
    } else if val < -ZERO_CROSS_EPS_SAMPLES {
        -1
    } else {
        0
    }
}

fn ms_to_samples(ms: f32, sample_rate: f32) -> f32 {
    ms * 0.001 * sample_rate
}

fn wrap_unit(phase: f32) -> f32 {
    let mut p = phase;
    while p >= 1.0 {
        p -= 1.0;
    }
    while p < 0.0 {
        p += 1.0;
    }
    p
}

fn eval_lfo(phase: f32, shape: LfoShape) -> f32 {
    let p = wrap_unit(phase);
    match shape {
        LfoShape::Sine => approx_sin_unit(p),
        LfoShape::Triangle => {
            if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            }
        }
        LfoShape::RampUp => p * 2.0 - 1.0,
        LfoShape::RampDown => 1.0 - p * 2.0,
    }
}

fn approx_sin_unit(phase: f32) -> f32 {
    let x = if phase <= 0.5 {
        phase * TAU
    } else {
        (phase - 1.0) * TAU
    };
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = abs_f32(x);
    let num = 16.0 * ax * (PI - ax);
    let den = 5.0 * PI * PI - 4.0 * ax * (PI - ax);
    clamp_f32(sign * num / den, -1.0, 1.0)
}

fn soft_clip_tanh(x: f32) -> f32 {
    let cx = clamp_f32(x, -3.0, 3.0);
    let x2 = cx * cx;
    clamp_f32(cx * (27.0 + x2) / (27.0 + 9.0 * x2), -1.0, 1.0)
}

fn compute_smooth_coeff(smoothing_ms: f32, sample_rate: f32) -> f32 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let samples = ms_to_samples(smoothing_ms, sample_rate);
    if samples <= 1.0 {
        1.0
    } else {
        clamp_f32(1.0 - exp_neg_approx(1.0 / samples), 0.0001, 1.0)
    }
}

fn exp_neg_approx(x: f32) -> f32 {
    let cx = clamp_f32(x, 0.0, 10.0);
    let t = 1.0 + cx * 0.25;
    let t2 = t * t;
    1.0 / (t2 * t2)
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() {
        clamp_f32(x, -4.0, 4.0)
    } else {
        0.0
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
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

#[cfg(test)]
mod tests;
