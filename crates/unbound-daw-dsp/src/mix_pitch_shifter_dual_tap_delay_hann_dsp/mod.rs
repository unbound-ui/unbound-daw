#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_DELAY_SAMPLES: usize = 8192;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE: f64 = 48_000.0;
const MIN_PITCH_CENTS: f64 = -2_400.0;
const MAX_PITCH_CENTS: f64 = 2_400.0;
const MIN_WINDOW_MS: f64 = 5.0;
const MAX_WINDOW_MS: f64 = 80.0;
const DEFAULT_WINDOW_MS: f64 = 35.0;
const MIN_SMOOTH_MS: f64 = 0.0;
const MAX_SMOOTH_MS: f64 = 500.0;
const DEFAULT_SMOOTH_MS: f64 = 12.0;
const MIN_WINDOW_SAMPLES: f64 = 64.0;
const MAX_WINDOW_SAMPLES: f64 = 4_096.0;
const MIN_SAFETY_MARGIN: f64 = 2.0;
const DEFAULT_SAFETY_MARGIN: f64 = 4.0;
const MAX_FEEDBACK: f32 = 0.85;
const DENORMAL_THRESHOLD_F64: f64 = 1.0e-20;
const DENORMAL_THRESHOLD_F32: f32 = 1.0e-18;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const LN_2: f64 = core::f64::consts::LN_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PitchShifterError {
    InvalidSampleRate,
    InvalidPitchCents,
    InvalidWindowMs,
    InvalidMix,
    InvalidFeedback,
    InvalidSmoothingMs,
    InvalidSafetyMargin,
    WindowExceedsCapacity,
    InvalidStereoPhaseOffset,
    BufferLengthMismatch,
}

impl PitchShifterError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidPitchCents => "变调音分必须为有限数值且位于 -2400 至 +2400 之间",
            Self::InvalidWindowMs => "交叉淡化窗口时长必须为有限数值且位于 5 ms 至 80 ms 之间",
            Self::InvalidMix => "干湿比必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidFeedback => "反馈系数必须为有限数值且位于 -0.85 至 +0.85 之间",
            Self::InvalidSmoothingMs => "音分平滑时间常数必须为有限数值且位于 0 ms 至 500 ms 之间",
            Self::InvalidSafetyMargin => "延迟钳位安全边距必须为有限数值且不小于 2.0 采样点",
            Self::WindowExceedsCapacity => "窗口采样数超出延迟缓冲区安全容量上限",
            Self::InvalidStereoPhaseOffset => "立体声相位偏移必须为有限数值且位于 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for PitchShifterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InterpolationMode {
    Linear,
    #[default]
    CubicHermite,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchShifterConfig {
    pub sample_rate: f64,
    pub pitch_cents: f64,
    pub window_ms: f64,
    pub smoothing_ms: f64,
    pub mix: f32,
    pub feedback: f32,
    pub safety_margin_samples: f64,
    pub stereo_phase_offset: f64,
    pub interpolation: InterpolationMode,
    pub bypass: bool,
}

impl Default for PitchShifterConfig {
    fn default() -> Self {
        Self {
            sample_rate: DEFAULT_SAMPLE_RATE,
            pitch_cents: 0.0,
            window_ms: DEFAULT_WINDOW_MS,
            smoothing_ms: DEFAULT_SMOOTH_MS,
            mix: 1.0,
            feedback: 0.0,
            safety_margin_samples: DEFAULT_SAFETY_MARGIN,
            stereo_phase_offset: 0.25,
            interpolation: InterpolationMode::CubicHermite,
            bypass: false,
        }
    }
}

impl PitchShifterConfig {
    pub fn validate(&self) -> Result<(), PitchShifterError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(PitchShifterError::InvalidSampleRate);
        }
        if !self.pitch_cents.is_finite()
            || self.pitch_cents < MIN_PITCH_CENTS
            || self.pitch_cents > MAX_PITCH_CENTS
        {
            return Err(PitchShifterError::InvalidPitchCents);
        }
        if !self.window_ms.is_finite()
            || self.window_ms < MIN_WINDOW_MS
            || self.window_ms > MAX_WINDOW_MS
        {
            return Err(PitchShifterError::InvalidWindowMs);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTH_MS
            || self.smoothing_ms > MAX_SMOOTH_MS
        {
            return Err(PitchShifterError::InvalidSmoothingMs);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(PitchShifterError::InvalidMix);
        }
        if !self.feedback.is_finite()
            || self.feedback < -MAX_FEEDBACK
            || self.feedback > MAX_FEEDBACK
        {
            return Err(PitchShifterError::InvalidFeedback);
        }
        if !self.safety_margin_samples.is_finite() || self.safety_margin_samples < MIN_SAFETY_MARGIN
        {
            return Err(PitchShifterError::InvalidSafetyMargin);
        }
        if !self.stereo_phase_offset.is_finite()
            || self.stereo_phase_offset < 0.0
            || self.stereo_phase_offset > 1.0
        {
            return Err(PitchShifterError::InvalidStereoPhaseOffset);
        }
        let max_safe_delay = (MAX_DELAY_SAMPLES as f64) - self.safety_margin_samples - 2.0;
        let requested_window = compute_window_samples(self.sample_rate, self.window_ms);
        if self.safety_margin_samples + requested_window >= max_safe_delay {
            return Err(PitchShifterError::WindowExceedsCapacity);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchShifterTelemetry {
    pub processed_samples: u64,
    pub non_finite_input_count: u64,
    pub non_finite_output_count: u64,
    pub delay_clamp_low_count: u64,
    pub delay_clamp_high_count: u64,
    pub current_cents: f64,
    pub current_ratio: f64,
    pub window_samples: f64,
    pub phase_tap_a: f64,
    pub phase_tap_b: f64,
}

impl Default for PitchShifterTelemetry {
    fn default() -> Self {
        Self {
            processed_samples: 0,
            non_finite_input_count: 0,
            non_finite_output_count: 0,
            delay_clamp_low_count: 0,
            delay_clamp_high_count: 0,
            current_cents: 0.0,
            current_ratio: 1.0,
            window_samples: compute_window_samples(DEFAULT_SAMPLE_RATE, DEFAULT_WINDOW_MS),
            phase_tap_a: 0.0,
            phase_tap_b: 0.5,
        }
    }
}

#[inline]
fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

#[inline]
fn floor_f64(value: f64) -> f64 {
    let truncated = value as i64;
    let as_f64 = truncated as f64;
    if value < as_f64 { as_f64 - 1.0 } else { as_f64 }
}

#[inline]
fn wrap_unit_phase(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase - floor_f64(phase);
    if wrapped >= 1.0 {
        0.0
    } else if wrapped < 0.0 {
        wrapped + 1.0
    } else {
        wrapped
    }
}

#[inline]
fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    if value > -DENORMAL_THRESHOLD_F64 && value < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        value
    }
}

#[inline]
fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    if value > -DENORMAL_THRESHOLD_F32 && value < DENORMAL_THRESHOLD_F32 {
        0.0
    } else {
        value
    }
}

#[inline]
fn soft_clip_f32(value: f32) -> f32 {
    let x = sanitize_f32(value);
    let clamped = if x > 3.0 {
        3.0
    } else if x < -3.0 {
        -3.0
    } else {
        x
    };
    let x2 = clamped * clamped;
    clamped * (27.0 + x2) / (27.0 + 9.0 * x2)
}

#[inline]
fn cos_approx(x: f64) -> f64 {
    let mut reduced = x - floor_f64((x + PI) / TAU) * TAU;
    if reduced < 0.0 {
        reduced = -reduced;
    }
    let sign = if reduced > HALF_PI {
        reduced = PI - reduced;
        -1.0
    } else {
        1.0
    };
    let x2 = reduced * reduced;
    let mut poly = 1.0 / 3_628_800.0;
    poly = 1.0 / 40_320.0 - poly * x2;
    poly = 1.0 / 720.0 - poly * x2;
    poly = 1.0 / 24.0 - poly * x2;
    poly = 0.5 - poly * x2;
    poly = 1.0 - poly * x2;
    sign * poly
}

#[inline]
fn exp_small(x: f64) -> f64 {
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 14 {
        term *= x / (n as f64);
        sum += term;
        n += 1;
    }
    sum
}

#[inline]
fn exp2_approx(x: f64) -> f64 {
    let clamped = clamp_f64(x, -8.0, 8.0);
    let int_part = floor_f64(clamped) as i32;
    let frac = clamped - (int_part as f64);
    let mut scale = 1.0;
    if int_part > 0 {
        let mut i = 0;
        while i < int_part {
            scale *= 2.0;
            i += 1;
        }
    } else if int_part < 0 {
        let mut i = 0;
        while i > int_part {
            scale *= 0.5;
            i -= 1;
        }
    }
    scale * exp_small(frac * LN_2)
}

#[inline]
fn exp_neg_approx(x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 30.0 {
        return 0.0;
    }
    let scaled = x / 8.0;
    let mut val = exp_small(-scaled);
    val *= val;
    val *= val;
    val *= val;
    val
}

pub fn cents_to_ratio(cents: f64) -> f64 {
    let clamped = clamp_f64(sanitize_f64(cents), MIN_PITCH_CENTS, MAX_PITCH_CENTS);
    exp2_approx(clamped / 1_200.0)
}

pub fn hann_window(phase: f64) -> f64 {
    let p = wrap_unit_phase(phase);
    0.5 * (1.0 - cos_approx(TAU * p))
}

pub fn staggered_phases(phase: f64) -> (f64, f64) {
    let a = wrap_unit_phase(phase);
    let b = wrap_unit_phase(a + 0.5);
    (a, b)
}

fn compute_window_samples(sample_rate: f64, window_ms: f64) -> f64 {
    let raw = sample_rate * window_ms * 0.001;
    clamp_f64(raw, MIN_WINDOW_SAMPLES, MAX_WINDOW_SAMPLES)
}

fn compute_smooth_coeff(sample_rate: f64, smoothing_ms: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = sample_rate * smoothing_ms * 0.001;
    if tau_samples <= 1.0 {
        return 1.0;
    }
    clamp_f64(1.0 - exp_neg_approx(1.0 / tau_samples), 0.0, 1.0)
}

#[inline]
fn clamp_delay_with_counts(
    raw_delay: f64,
    min_delay: f64,
    max_delay: f64,
    low_count: &mut u64,
    high_count: &mut u64,
) -> f64 {
    if !raw_delay.is_finite() || raw_delay < min_delay {
        *low_count = low_count.saturating_add(1);
        min_delay
    } else if raw_delay > max_delay {
        *high_count = high_count.saturating_add(1);
        max_delay
    } else {
        raw_delay
    }
}

#[inline]
fn read_ring(buffer: &[f32; MAX_DELAY_SAMPLES], write_index: usize, offset: usize) -> f64 {
    let idx = write_index.wrapping_sub(offset) & DELAY_MASK;
    buffer[idx] as f64
}

fn read_fractional(
    buffer: &[f32; MAX_DELAY_SAMPLES],
    write_index: usize,
    delay_samples: f64,
    mode: InterpolationMode,
) -> f64 {
    let base = floor_f64(delay_samples);
    let frac = clamp_f64(delay_samples - base, 0.0, 1.0);
    let i1 = base as usize;
    match mode {
        InterpolationMode::Linear => {
            let y0 = read_ring(buffer, write_index, i1);
            let y1 = read_ring(buffer, write_index, i1 + 1);
            y0 + (y1 - y0) * frac
        }
        InterpolationMode::CubicHermite => {
            let ym1 = read_ring(buffer, write_index, i1.saturating_sub(1));
            let y0 = read_ring(buffer, write_index, i1);
            let y1 = read_ring(buffer, write_index, i1 + 1);
            let y2 = read_ring(buffer, write_index, i1 + 2);
            let c0 = y0;
            let c1 = 0.5 * (y1 - ym1);
            let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
            let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
            ((c3 * frac + c2) * frac + c1) * frac + c0
        }
    }
}

pub struct DualTapPitchShifter {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_index: usize,
    phase: f64,
    current_cents: f64,
    target_cents: f64,
    current_ratio: f64,
    smooth_coeff: f64,
    window_samples: f64,
    min_delay: f64,
    max_delay: f64,
    feedback_state: f32,
    config: PitchShifterConfig,
    telemetry: PitchShifterTelemetry,
}

impl DualTapPitchShifter {
    pub fn new(config: PitchShifterConfig) -> Result<Self, PitchShifterError> {
        config.validate()?;
        let window_samples = compute_window_samples(config.sample_rate, config.window_ms);
        let min_delay = config.safety_margin_samples;
        let max_delay = (min_delay + window_samples)
            .min((MAX_DELAY_SAMPLES as f64) - config.safety_margin_samples - 2.0);
        let current_ratio = cents_to_ratio(config.pitch_cents);
        let smooth_coeff = compute_smooth_coeff(config.sample_rate, config.smoothing_ms);
        let (phase_a, phase_b) = staggered_phases(0.0);
        let telemetry = PitchShifterTelemetry {
            processed_samples: 0,
            non_finite_input_count: 0,
            non_finite_output_count: 0,
            delay_clamp_low_count: 0,
            delay_clamp_high_count: 0,
            current_cents: config.pitch_cents,
            current_ratio,
            window_samples,
            phase_tap_a: phase_a,
            phase_tap_b: phase_b,
        };
        Ok(Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_index: 0,
            phase: 0.0,
            current_cents: config.pitch_cents,
            target_cents: config.pitch_cents,
            current_ratio,
            smooth_coeff,
            window_samples,
            min_delay,
            max_delay,
            feedback_state: 0.0,
            config,
            telemetry,
        })
    }

    pub fn default_config() -> PitchShifterConfig {
        PitchShifterConfig::default()
    }

    pub fn reset(&mut self) {
        self.reset_with_phase(0.0);
    }

    pub fn reset_with_phase(&mut self, initial_phase: f64) {
        let mut i = 0;
        while i < MAX_DELAY_SAMPLES {
            self.buffer[i] = 0.0;
            i += 1;
        }
        self.write_index = 0;
        self.phase = wrap_unit_phase(initial_phase);
        self.current_cents = self.target_cents;
        self.current_ratio = cents_to_ratio(self.current_cents);
        self.feedback_state = 0.0;
        let (phase_a, phase_b) = staggered_phases(self.phase);
        self.telemetry = PitchShifterTelemetry {
            processed_samples: 0,
            non_finite_input_count: 0,
            non_finite_output_count: 0,
            delay_clamp_low_count: 0,
            delay_clamp_high_count: 0,
            current_cents: self.current_cents,
            current_ratio: self.current_ratio,
            window_samples: self.window_samples,
            phase_tap_a: phase_a,
            phase_tap_b: phase_b,
        };
    }

    pub fn set_pitch_cents(&mut self, cents: f64) -> Result<(), PitchShifterError> {
        if !cents.is_finite() || cents < MIN_PITCH_CENTS || cents > MAX_PITCH_CENTS {
            return Err(PitchShifterError::InvalidPitchCents);
        }
        self.target_cents = cents;
        self.config.pitch_cents = cents;
        Ok(())
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), PitchShifterError> {
        if !smoothing_ms.is_finite() || smoothing_ms < MIN_SMOOTH_MS || smoothing_ms > MAX_SMOOTH_MS
        {
            return Err(PitchShifterError::InvalidSmoothingMs);
        }
        self.config.smoothing_ms = smoothing_ms;
        self.smooth_coeff = compute_smooth_coeff(self.config.sample_rate, smoothing_ms);
        Ok(())
    }

    pub fn set_window_ms(&mut self, window_ms: f64) -> Result<(), PitchShifterError> {
        if !window_ms.is_finite() || window_ms < MIN_WINDOW_MS || window_ms > MAX_WINDOW_MS {
            return Err(PitchShifterError::InvalidWindowMs);
        }
        let max_safe_delay = (MAX_DELAY_SAMPLES as f64) - self.config.safety_margin_samples - 2.0;
        let new_window = compute_window_samples(self.config.sample_rate, window_ms);
        if self.config.safety_margin_samples + new_window >= max_safe_delay {
            return Err(PitchShifterError::WindowExceedsCapacity);
        }
        self.config.window_ms = window_ms;
        self.window_samples = new_window;
        self.max_delay = (self.min_delay + new_window).min(max_safe_delay);
        self.telemetry.window_samples = new_window;
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), PitchShifterError> {
        if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
            return Err(PitchShifterError::InvalidMix);
        }
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_feedback(&mut self, feedback: f32) -> Result<(), PitchShifterError> {
        if !feedback.is_finite() || feedback < -MAX_FEEDBACK || feedback > MAX_FEEDBACK {
            return Err(PitchShifterError::InvalidFeedback);
        }
        self.config.feedback = feedback;
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) -> Result<(), PitchShifterError> {
        let mut next = self.config;
        next.sample_rate = sample_rate;
        next.validate()?;
        self.config.sample_rate = sample_rate;
        self.window_samples = compute_window_samples(sample_rate, self.config.window_ms);
        self.min_delay = self.config.safety_margin_samples;
        self.max_delay = (self.min_delay + self.window_samples)
            .min((MAX_DELAY_SAMPLES as f64) - self.config.safety_margin_samples - 2.0);
        self.smooth_coeff = compute_smooth_coeff(sample_rate, self.config.smoothing_ms);
        self.telemetry.window_samples = self.window_samples;
        Ok(())
    }

    pub fn set_interpolation(&mut self, interpolation: InterpolationMode) {
        self.config.interpolation = interpolation;
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn config(&self) -> PitchShifterConfig {
        self.config
    }

    pub fn telemetry(&self) -> PitchShifterTelemetry {
        self.telemetry
    }

    pub fn current_cents(&self) -> f64 {
        self.current_cents
    }

    pub fn current_ratio(&self) -> f64 {
        self.current_ratio
    }

    pub fn window_samples(&self) -> f64 {
        self.window_samples
    }

    pub fn latency_samples(&self) -> f64 {
        self.min_delay + 0.5 * self.window_samples
    }

    pub fn tap_weights(&self) -> (f64, f64) {
        let (phase_a, phase_b) = staggered_phases(self.phase);
        (hann_window(phase_a), hann_window(phase_b))
    }

    pub fn tap_delays(&self) -> (f64, f64) {
        let (phase_a, phase_b) = staggered_phases(self.phase);
        let delay_a = clamp_f64(
            self.min_delay + phase_a * self.window_samples,
            self.min_delay,
            self.max_delay,
        );
        let delay_b = clamp_f64(
            self.min_delay + phase_b * self.window_samples,
            self.min_delay,
            self.max_delay,
        );
        (delay_a, delay_b)
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);
        let clean_in = if input.is_finite() {
            sanitize_f32(input)
        } else {
            self.telemetry.non_finite_input_count =
                self.telemetry.non_finite_input_count.saturating_add(1);
            0.0
        };
        if self.config.bypass {
            return clean_in;
        }
        self.current_cents += self.smooth_coeff * (self.target_cents - self.current_cents);
        if (self.target_cents - self.current_cents).abs() < 1.0e-6 {
            self.current_cents = self.target_cents;
        }
        self.current_ratio = cents_to_ratio(self.current_cents);

        let fb_signal = soft_clip_f32(self.feedback_state * self.config.feedback);
        let write_val = sanitize_f32(clean_in + fb_signal);
        self.buffer[self.write_index] = write_val;

        let (phase_a, phase_b) = staggered_phases(self.phase);
        let raw_delay_a = self.min_delay + phase_a * self.window_samples;
        let raw_delay_b = self.min_delay + phase_b * self.window_samples;
        let delay_a = clamp_delay_with_counts(
            raw_delay_a,
            self.min_delay,
            self.max_delay,
            &mut self.telemetry.delay_clamp_low_count,
            &mut self.telemetry.delay_clamp_high_count,
        );
        let delay_b = clamp_delay_with_counts(
            raw_delay_b,
            self.min_delay,
            self.max_delay,
            &mut self.telemetry.delay_clamp_low_count,
            &mut self.telemetry.delay_clamp_high_count,
        );

        let win_a = hann_window(phase_a);
        let win_b = hann_window(phase_b);
        let tap_a = read_fractional(
            &self.buffer,
            self.write_index,
            delay_a,
            self.config.interpolation,
        );
        let tap_b = read_fractional(
            &self.buffer,
            self.write_index,
            delay_b,
            self.config.interpolation,
        );
        let wet_f64 = sanitize_f64(win_a * tap_a + win_b * tap_b);
        let wet = sanitize_f32(wet_f64 as f32);
        self.feedback_state = wet;

        let phase_step = (1.0 - self.current_ratio) / self.window_samples;
        self.phase = wrap_unit_phase(self.phase + phase_step);
        self.write_index = (self.write_index + 1) & DELAY_MASK;

        self.telemetry.current_cents = self.current_cents;
        self.telemetry.current_ratio = self.current_ratio;
        self.telemetry.phase_tap_a = phase_a;
        self.telemetry.phase_tap_b = phase_b;

        let mix = self.config.mix;
        let out = clean_in * (1.0 - mix) + wet * mix;
        if out.is_finite() {
            sanitize_f32(out)
        } else {
            self.telemetry.non_finite_output_count =
                self.telemetry.non_finite_output_count.saturating_add(1);
            0.0
        }
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), PitchShifterError> {
        if input.len() != output.len() {
            return Err(PitchShifterError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            output[i] = self.process_sample(input[i]);
            i += 1;
        }
        Ok(())
    }
}

pub struct StereoDualTapPitchShifter {
    left: DualTapPitchShifter,
    right: DualTapPitchShifter,
}

impl StereoDualTapPitchShifter {
    pub fn new(config: PitchShifterConfig) -> Result<Self, PitchShifterError> {
        let left = DualTapPitchShifter::new(config)?;
        let mut right = DualTapPitchShifter::new(config)?;
        right.reset_with_phase(config.stereo_phase_offset);
        Ok(Self { left, right })
    }

    pub fn reset(&mut self) {
        let offset = self.left.config().stereo_phase_offset;
        self.left.reset_with_phase(0.0);
        self.right.reset_with_phase(offset);
    }

    pub fn set_pitch_cents(&mut self, cents: f64) -> Result<(), PitchShifterError> {
        self.left.set_pitch_cents(cents)?;
        self.right.set_pitch_cents(cents)
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), PitchShifterError> {
        self.left.set_mix(mix)?;
        self.right.set_mix(mix)
    }

    pub fn set_feedback(&mut self, feedback: f32) -> Result<(), PitchShifterError> {
        self.left.set_feedback(feedback)?;
        self.right.set_feedback(feedback)
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.left.set_bypass(bypass);
        self.right.set_bypass(bypass);
    }

    pub fn left(&self) -> &DualTapPitchShifter {
        &self.left
    }

    pub fn right(&self) -> &DualTapPitchShifter {
        &self.right
    }

    pub fn process_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        (
            self.left.process_sample(left_in),
            self.right.process_sample(right_in),
        )
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), PitchShifterError> {
        if left_in.len() != right_in.len()
            || left_in.len() != left_out.len()
            || left_in.len() != right_out.len()
        {
            return Err(PitchShifterError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left_in.len() {
            let (l, r) = self.process_frame(left_in[i], right_in[i]);
            left_out[i] = l;
            right_out[i] = r;
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
