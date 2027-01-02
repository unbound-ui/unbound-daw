#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt::{self, Display, Formatter};

const MAX_DELAY_SAMPLES: usize = 8192;
const MIN_DELAY_SAMPLES: f32 = 1.0;
const MAX_USABLE_DELAY_SAMPLES: f32 = 8188.0;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MAX_FEEDBACK_ABS: f32 = 0.995;
const MAX_FEEDFORWARD_ABS: f32 = 2.0;
const MAX_DRY_ABS: f32 = 2.0;
const MAX_DAMPING_INTERNAL: f32 = 0.995;
const MAX_LFO_RATE_HZ: f32 = 20.0;
const MAX_LFO_DEPTH_SAMPLES: f32 = 256.0;
const MAX_DENORMAL_FLOOR: f32 = 1.0e-6;
const DEFAULT_DENORMAL_FLOOR: f32 = 1.0e-20;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN_1000_F64: f64 = 6.907_755_278_982_137;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombFilterError {
    InvalidSampleRate,
    InvalidDelaySamples,
    InvalidDelayMs,
    InvalidFeedbackGain,
    InvalidFeedforwardGain,
    InvalidDryGain,
    InvalidDamping,
    InvalidMix,
    InvalidCutoffHz,
    InvalidRt60,
    InvalidLfoRate,
    InvalidLfoDepth,
    InvalidDenormalFloor,
    InvalidSmoothing,
    InvalidSpreadSamples,
    InvalidFrequency,
    BufferLengthMismatch,
}

impl Display for CombFilterError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => f.write_str("采样率无效，必须在 8000 Hz 至 384000 Hz 之间"),
            Self::InvalidDelaySamples => f.write_str("延迟采样数超出允许范围或非有限值"),
            Self::InvalidDelayMs => f.write_str("延迟毫秒数超出允许范围或非有限值"),
            Self::InvalidFeedbackGain => f.write_str("反馈增益超出稳定安全范围 -0.995 至 0.995"),
            Self::InvalidFeedforwardGain => f.write_str("前馈增益超出允许范围 -2.0 至 2.0"),
            Self::InvalidDryGain => f.write_str("干声增益超出允许范围 -2.0 至 2.0"),
            Self::InvalidDamping => f.write_str("高频阻尼系数必须在 0.0 至 1.0 之间"),
            Self::InvalidMix => f.write_str("干湿比系数必须在 0.0 至 1.0 之间"),
            Self::InvalidCutoffHz => f.write_str("阻尼截止频率无效，必须为正且低于奈奎斯特频率"),
            Self::InvalidRt60 => f.write_str("混响衰减时间 RT60 无效，必须为有限正数"),
            Self::InvalidLfoRate => f.write_str("调制频率超出允许范围 0.0 至 20.0 Hz"),
            Self::InvalidLfoDepth => f.write_str("调制深度超出允许范围 0.0 至 256.0 采样"),
            Self::InvalidDenormalFloor => f.write_str("非规格化静音门限必须在 0.0 至 1e-6 之间"),
            Self::InvalidSmoothing => f.write_str("参数平滑系数必须在 0.0001 至 1.0 之间"),
            Self::InvalidSpreadSamples => f.write_str("立体声延迟偏移超出允许范围"),
            Self::InvalidFrequency => f.write_str("归一化频率必须在 0.0 至 0.5 之间"),
            Self::BufferLengthMismatch => f.write_str("输入与输出音频缓冲区长度不匹配"),
        }
    }
}

impl Error for CombFilterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombTopology {
    Feedforward,
    Feedback,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    CubicHermite,
    Lagrange4,
    AllpassFirstOrder,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombFilterConfig {
    pub sample_rate_hz: f32,
    pub delay_samples: f32,
    pub feedforward_gain: f32,
    pub feedback_gain: f32,
    pub dry_gain: f32,
    pub damping: f32,
    pub wet_mix: f32,
    pub topology: CombTopology,
    pub interpolation: InterpolationMode,
    pub dc_block_enabled: bool,
    pub soft_clip_enabled: bool,
    pub polarity_invert_feedback: bool,
    pub denormal_floor: f32,
    pub lfo_rate_hz: f32,
    pub lfo_depth_samples: f32,
    pub smoothing_coeff: f32,
}

impl Default for CombFilterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            delay_samples: 240.0,
            feedforward_gain: 0.7,
            feedback_gain: 0.5,
            dry_gain: 1.0,
            damping: 0.25,
            wet_mix: 0.5,
            topology: CombTopology::Hybrid,
            interpolation: InterpolationMode::CubicHermite,
            dc_block_enabled: true,
            soft_clip_enabled: true,
            polarity_invert_feedback: false,
            denormal_floor: DEFAULT_DENORMAL_FLOOR,
            lfo_rate_hz: 0.0,
            lfo_depth_samples: 0.0,
            smoothing_coeff: 0.01,
        }
    }
}

impl CombFilterConfig {
    pub fn validate(&self) -> Result<(), CombFilterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CombFilterError::InvalidSampleRate);
        }
        if !self.delay_samples.is_finite()
            || self.delay_samples < MIN_DELAY_SAMPLES
            || self.delay_samples > MAX_USABLE_DELAY_SAMPLES
        {
            return Err(CombFilterError::InvalidDelaySamples);
        }
        if !self.feedforward_gain.is_finite()
            || abs_f32(self.feedforward_gain) > MAX_FEEDFORWARD_ABS
        {
            return Err(CombFilterError::InvalidFeedforwardGain);
        }
        if !self.feedback_gain.is_finite() || abs_f32(self.feedback_gain) > MAX_FEEDBACK_ABS {
            return Err(CombFilterError::InvalidFeedbackGain);
        }
        if !self.dry_gain.is_finite() || abs_f32(self.dry_gain) > MAX_DRY_ABS {
            return Err(CombFilterError::InvalidDryGain);
        }
        if !self.damping.is_finite() || self.damping < 0.0 || self.damping > 1.0 {
            return Err(CombFilterError::InvalidDamping);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(CombFilterError::InvalidMix);
        }
        if !self.denormal_floor.is_finite()
            || self.denormal_floor < 0.0
            || self.denormal_floor > MAX_DENORMAL_FLOOR
        {
            return Err(CombFilterError::InvalidDenormalFloor);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < 0.0
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(CombFilterError::InvalidLfoRate);
        }
        if !self.lfo_depth_samples.is_finite()
            || self.lfo_depth_samples < 0.0
            || self.lfo_depth_samples > MAX_LFO_DEPTH_SAMPLES
        {
            return Err(CombFilterError::InvalidLfoDepth);
        }
        if !self.smoothing_coeff.is_finite()
            || self.smoothing_coeff < 0.0001
            || self.smoothing_coeff > 1.0
        {
            return Err(CombFilterError::InvalidSmoothing);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CombTelemetry {
    pub peak_output: f32,
    pub peak_feedback: f32,
    pub clipped_samples: u64,
    pub non_finite_resets: u64,
    pub processed_samples: u64,
}

#[derive(Debug, Clone)]
pub struct CombFilter {
    config: CombFilterConfig,
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
    current_delay: f32,
    damping_state: f32,
    allpass_x1: f32,
    allpass_y1: f32,
    dc_x1: f32,
    dc_y1: f32,
    lfo_phase: f64,
    telemetry: CombTelemetry,
}

impl CombFilter {
    pub fn new(config: CombFilterConfig) -> Result<Self, CombFilterError> {
        config.validate()?;
        Ok(Self {
            current_delay: config.delay_samples,
            config,
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
            damping_state: 0.0,
            allpass_x1: 0.0,
            allpass_y1: 0.0,
            dc_x1: 0.0,
            dc_y1: 0.0,
            lfo_phase: 0.0,
            telemetry: CombTelemetry::default(),
        })
    }

    pub fn config(&self) -> CombFilterConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_idx = 0;
        self.current_delay = self.config.delay_samples;
        self.damping_state = 0.0;
        self.allpass_x1 = 0.0;
        self.allpass_y1 = 0.0;
        self.dc_x1 = 0.0;
        self.dc_y1 = 0.0;
        self.lfo_phase = 0.0;
        self.telemetry = CombTelemetry::default();
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = CombTelemetry::default();
    }

    pub fn telemetry(&self) -> CombTelemetry {
        self.telemetry
    }

    pub fn update_config(&mut self, config: CombFilterConfig) -> Result<(), CombFilterError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn set_delay_samples(&mut self, delay_samples: f32) -> Result<(), CombFilterError> {
        if !delay_samples.is_finite()
            || delay_samples < MIN_DELAY_SAMPLES
            || delay_samples > MAX_USABLE_DELAY_SAMPLES
        {
            return Err(CombFilterError::InvalidDelaySamples);
        }
        self.config.delay_samples = delay_samples;
        Ok(())
    }

    pub fn set_delay_ms(&mut self, delay_ms: f32) -> Result<(), CombFilterError> {
        if !delay_ms.is_finite() || delay_ms <= 0.0 {
            return Err(CombFilterError::InvalidDelayMs);
        }
        let samples = delay_ms * self.config.sample_rate_hz * 0.001;
        if !samples.is_finite() || samples < MIN_DELAY_SAMPLES || samples > MAX_USABLE_DELAY_SAMPLES
        {
            return Err(CombFilterError::InvalidDelayMs);
        }
        self.config.delay_samples = samples;
        Ok(())
    }

    pub fn set_feedback_gain(&mut self, gain: f32) -> Result<(), CombFilterError> {
        if !gain.is_finite() || abs_f32(gain) > MAX_FEEDBACK_ABS {
            return Err(CombFilterError::InvalidFeedbackGain);
        }
        self.config.feedback_gain = gain;
        Ok(())
    }

    pub fn set_feedforward_gain(&mut self, gain: f32) -> Result<(), CombFilterError> {
        if !gain.is_finite() || abs_f32(gain) > MAX_FEEDFORWARD_ABS {
            return Err(CombFilterError::InvalidFeedforwardGain);
        }
        self.config.feedforward_gain = gain;
        Ok(())
    }

    pub fn set_dry_gain(&mut self, gain: f32) -> Result<(), CombFilterError> {
        if !gain.is_finite() || abs_f32(gain) > MAX_DRY_ABS {
            return Err(CombFilterError::InvalidDryGain);
        }
        self.config.dry_gain = gain;
        Ok(())
    }

    pub fn set_damping(&mut self, damping: f32) -> Result<(), CombFilterError> {
        if !damping.is_finite() || damping < 0.0 || damping > 1.0 {
            return Err(CombFilterError::InvalidDamping);
        }
        self.config.damping = damping;
        Ok(())
    }

    pub fn set_damping_cutoff_hz(&mut self, cutoff_hz: f32) -> Result<(), CombFilterError> {
        let nyquist = self.config.sample_rate_hz * 0.5;
        if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= nyquist {
            return Err(CombFilterError::InvalidCutoffHz);
        }
        let omega = TAU_F64 * (cutoff_hz as f64) / (self.config.sample_rate_hz as f64);
        let coeff = exp_neg_f64(omega) as f32;
        self.config.damping = coeff.clamp(0.0, 1.0);
        Ok(())
    }

    pub fn set_wet_mix(&mut self, wet_mix: f32) -> Result<(), CombFilterError> {
        if !wet_mix.is_finite() || wet_mix < 0.0 || wet_mix > 1.0 {
            return Err(CombFilterError::InvalidMix);
        }
        self.config.wet_mix = wet_mix;
        Ok(())
    }

    pub fn set_topology(&mut self, topology: CombTopology) {
        self.config.topology = topology;
    }

    pub fn set_interpolation(&mut self, mode: InterpolationMode) {
        self.config.interpolation = mode;
        self.allpass_x1 = 0.0;
        self.allpass_y1 = 0.0;
    }

    pub fn set_lfo_phase_normalized(&mut self, phase: f64) {
        if phase.is_finite() {
            let frac = phase - floor_f64(phase);
            self.lfo_phase = frac;
        }
    }

    pub fn estimate_fundamental_hz(&self) -> f32 {
        self.config.sample_rate_hz / self.config.delay_samples.max(MIN_DELAY_SAMPLES)
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);
        let x = if input.is_finite() {
            flush_denormal(input, self.config.denormal_floor)
        } else {
            self.telemetry.non_finite_resets = self.telemetry.non_finite_resets.saturating_add(1);
            self.reset_states_only();
            0.0
        };

        self.current_delay +=
            (self.config.delay_samples - self.current_delay) * self.config.smoothing_coeff;

        let lfo_offset = if self.config.lfo_rate_hz > 0.0 && self.config.lfo_depth_samples > 0.0 {
            let (s, _) = sin_cos_f64(TAU_F64 * self.lfo_phase);
            let step = (self.config.lfo_rate_hz as f64) / (self.config.sample_rate_hz as f64);
            self.lfo_phase += step;
            if self.lfo_phase >= 1.0 {
                self.lfo_phase -= 1.0;
            }
            (s as f32) * self.config.lfo_depth_samples
        } else {
            0.0
        };

        let effective_delay =
            (self.current_delay + lfo_offset).clamp(MIN_DELAY_SAMPLES, MAX_USABLE_DELAY_SAMPLES);

        let delayed_raw = self.read_delayed(effective_delay);
        let damp_coeff =
            (self.config.damping * MAX_DAMPING_INTERNAL).clamp(0.0, MAX_DAMPING_INTERNAL);
        let damped = (1.0 - damp_coeff) * delayed_raw + damp_coeff * self.damping_state;
        let damped = flush_denormal(damped, self.config.denormal_floor);
        self.damping_state = damped;

        let fb_sign = if self.config.polarity_invert_feedback {
            -1.0
        } else {
            1.0
        };
        let mut fb_signal = damped * self.config.feedback_gain * fb_sign;

        if self.config.dc_block_enabled {
            let dc_out = fb_signal - self.dc_x1 + 0.995 * self.dc_y1;
            self.dc_x1 = fb_signal;
            self.dc_y1 = flush_denormal(dc_out, self.config.denormal_floor);
            fb_signal = self.dc_y1;
        }

        let fb_abs = abs_f32(fb_signal);
        if fb_abs > self.telemetry.peak_feedback {
            self.telemetry.peak_feedback = fb_abs;
        }

        let (write_sample, wet_sample) = match self.config.topology {
            CombTopology::Feedforward => {
                let wet = self.config.dry_gain * x + self.config.feedforward_gain * delayed_raw;
                (x, wet)
            }
            CombTopology::Feedback => {
                let mut loop_in = x + fb_signal;
                if self.config.soft_clip_enabled {
                    loop_in = soft_clip_bounded(loop_in, &mut self.telemetry.clipped_samples);
                }
                (loop_in, loop_in)
            }
            CombTopology::Hybrid => {
                let mut loop_in = x + fb_signal;
                if self.config.soft_clip_enabled {
                    loop_in = soft_clip_bounded(loop_in, &mut self.telemetry.clipped_samples);
                }
                let wet = self.config.dry_gain * x + self.config.feedforward_gain * damped;
                (loop_in, wet)
            }
        };

        let clean_write = if write_sample.is_finite() {
            flush_denormal(write_sample, self.config.denormal_floor)
        } else {
            self.telemetry.non_finite_resets = self.telemetry.non_finite_resets.saturating_add(1);
            self.reset_states_only();
            0.0
        };

        self.buffer[self.write_idx] = clean_write;
        self.write_idx = (self.write_idx + 1) & (MAX_DELAY_SAMPLES - 1);

        let mixed = x * (1.0 - self.config.wet_mix) + wet_sample * self.config.wet_mix;
        let out = if mixed.is_finite() {
            flush_denormal(mixed, self.config.denormal_floor)
        } else {
            self.telemetry.non_finite_resets = self.telemetry.non_finite_resets.saturating_add(1);
            self.reset_states_only();
            0.0
        };

        let out_abs = abs_f32(out);
        if out_abs > self.telemetry.peak_output {
            self.telemetry.peak_output = out_abs;
        }
        out
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), CombFilterError> {
        if input.len() != output.len() {
            return Err(CombFilterError::BufferLengthMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    fn reset_states_only(&mut self) {
        self.buffer.fill(0.0);
        self.damping_state = 0.0;
        self.allpass_x1 = 0.0;
        self.allpass_y1 = 0.0;
        self.dc_x1 = 0.0;
        self.dc_y1 = 0.0;
    }

    fn read_at_offset(&self, offset: usize) -> f32 {
        let idx = self.write_idx.wrapping_sub(offset) & (MAX_DELAY_SAMPLES - 1);
        self.buffer[idx]
    }

    fn read_delayed(&mut self, delay_samples: f32) -> f32 {
        let int_delay_f = floor_f32(delay_samples);
        let frac = (delay_samples - int_delay_f).clamp(0.0, 1.0);
        let base = int_delay_f as usize;

        match self.config.interpolation {
            InterpolationMode::Linear => {
                let y0 = self.read_at_offset(base);
                let y1 = self.read_at_offset(base + 1);
                y0 + frac * (y1 - y0)
            }
            InterpolationMode::CubicHermite => {
                let y_m1 = self.read_at_offset(base.saturating_sub(1).max(1));
                let y0 = self.read_at_offset(base);
                let y1 = self.read_at_offset(base + 1);
                let y2 = self.read_at_offset(base + 2);
                cubic_hermite_interp(y_m1, y0, y1, y2, frac)
            }
            InterpolationMode::Lagrange4 => {
                let y_m1 = self.read_at_offset(base.saturating_sub(1).max(1));
                let y0 = self.read_at_offset(base);
                let y1 = self.read_at_offset(base + 1);
                let y2 = self.read_at_offset(base + 2);
                lagrange4_interp(y_m1, y0, y1, y2, frac)
            }
            InterpolationMode::AllpassFirstOrder => {
                let ap_input = self.read_at_offset(base);
                let safe_frac = frac.clamp(0.01, 0.99);
                let eta = (1.0 - safe_frac) / (1.0 + safe_frac);
                let y = eta * (ap_input - self.allpass_y1) + self.allpass_x1;
                self.allpass_x1 = ap_input;
                self.allpass_y1 = flush_denormal(y, self.config.denormal_floor);
                self.allpass_y1
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct StereoCombFilter {
    left: CombFilter,
    right: CombFilter,
    spread_samples: f32,
}

impl StereoCombFilter {
    pub fn new(config: CombFilterConfig, spread_samples: f32) -> Result<Self, CombFilterError> {
        config.validate()?;
        if !spread_samples.is_finite() || abs_f32(spread_samples) > MAX_USABLE_DELAY_SAMPLES * 0.5 {
            return Err(CombFilterError::InvalidSpreadSamples);
        }
        let left_cfg = config;
        let mut right_cfg = config;
        right_cfg.delay_samples = (config.delay_samples + spread_samples)
            .clamp(MIN_DELAY_SAMPLES, MAX_USABLE_DELAY_SAMPLES);
        let left = CombFilter::new(left_cfg)?;
        let mut right = CombFilter::new(right_cfg)?;
        right.set_lfo_phase_normalized(0.25);
        Ok(Self {
            left,
            right,
            spread_samples,
        })
    }

    pub fn spread_samples(&self) -> f32 {
        self.spread_samples
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.right.set_lfo_phase_normalized(0.25);
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), CombFilterError> {
        if left_in.len() != right_in.len()
            || left_in.len() != left_out.len()
            || left_in.len() != right_out.len()
        {
            return Err(CombFilterError::BufferLengthMismatch);
        }
        for i in 0..left_in.len() {
            let (l, r) = self.process_frame(left_in[i], right_in[i]);
            left_out[i] = l;
            right_out[i] = r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> (CombTelemetry, CombTelemetry) {
        (self.left.telemetry(), self.right.telemetry())
    }
}

pub fn compute_feedback_for_rt60(
    delay_samples: f32,
    sample_rate_hz: f32,
    rt60_secs: f32,
) -> Result<f32, CombFilterError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(CombFilterError::InvalidSampleRate);
    }
    if !delay_samples.is_finite()
        || delay_samples < MIN_DELAY_SAMPLES
        || delay_samples > MAX_USABLE_DELAY_SAMPLES
    {
        return Err(CombFilterError::InvalidDelaySamples);
    }
    if !rt60_secs.is_finite() || rt60_secs <= 0.0 {
        return Err(CombFilterError::InvalidRt60);
    }
    let exponent =
        LN_1000_F64 * (delay_samples as f64) / ((sample_rate_hz as f64) * (rt60_secs as f64));
    let gain = exp_neg_f64(exponent) as f32;
    Ok(gain.clamp(0.0, MAX_FEEDBACK_ABS))
}

pub fn evaluate_damping_magnitude(
    damping: f32,
    normalized_freq: f32,
) -> Result<f32, CombFilterError> {
    if !damping.is_finite() || damping < 0.0 || damping > 1.0 {
        return Err(CombFilterError::InvalidDamping);
    }
    if !normalized_freq.is_finite() || normalized_freq < 0.0 || normalized_freq > 0.5 {
        return Err(CombFilterError::InvalidFrequency);
    }
    let a = (damping * MAX_DAMPING_INTERNAL) as f64;
    let omega = TAU_F64 * (normalized_freq as f64);
    let (_, c) = sin_cos_f64(omega);
    let num = (1.0 - a) * (1.0 - a);
    let den = (1.0 + a * a - 2.0 * a * c).max(1.0e-18);
    Ok(sqrt_f64(num / den) as f32)
}

pub fn evaluate_comb_magnitude_response(
    config: &CombFilterConfig,
    normalized_freq: f32,
) -> Result<f32, CombFilterError> {
    config.validate()?;
    if !normalized_freq.is_finite() || normalized_freq < 0.0 || normalized_freq > 0.5 {
        return Err(CombFilterError::InvalidFrequency);
    }
    let omega = TAU_F64 * (normalized_freq as f64);
    let (sin_d, cos_d) = sin_cos_f64(omega * (config.delay_samples as f64));
    let damp_a = (config.damping * MAX_DAMPING_INTERNAL) as f64;
    let (sin_1, cos_1) = sin_cos_f64(omega);
    let (lp_re, lp_im) = complex_div(1.0 - damp_a, 0.0, 1.0 - damp_a * cos_1, damp_a * sin_1);
    let (del_re, del_im) = complex_mul(cos_d, -sin_d, lp_re, lp_im);
    let fb_sign = if config.polarity_invert_feedback {
        -1.0
    } else {
        1.0
    };
    let g_fb = (config.feedback_gain as f64) * fb_sign;
    let g_ff = config.feedforward_gain as f64;
    let g_0 = config.dry_gain as f64;
    let mix = config.wet_mix as f64;

    let (wet_re, wet_im) = match config.topology {
        CombTopology::Feedforward => (g_0 + g_ff * cos_d, -g_ff * sin_d),
        CombTopology::Feedback => complex_div(1.0, 0.0, 1.0 - g_fb * del_re, -g_fb * del_im),
        CombTopology::Hybrid => {
            let (den_re, den_im) = (1.0 - g_fb * del_re, -g_fb * del_im);
            let (num_re, num_im) = (g_0 * den_re + g_ff * del_re, g_0 * den_im + g_ff * del_im);
            complex_div(num_re, num_im, den_re, den_im)
        }
    };

    let tot_re = (1.0 - mix) + mix * wet_re;
    let tot_im = mix * wet_im;
    Ok(sqrt_f64(tot_re * tot_re + tot_im * tot_im) as f32)
}

fn cubic_hermite_interp(y_m1: f32, y0: f32, y1: f32, y2: f32, t: f32) -> f32 {
    let c0 = y0;
    let c1 = 0.5 * (y1 - y_m1);
    let c2 = y_m1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - y_m1) + 1.5 * (y0 - y1);
    ((c3 * t + c2) * t + c1) * t + c0
}

fn lagrange4_interp(y_m1: f32, y0: f32, y1: f32, y2: f32, t: f32) -> f32 {
    let tm1 = t + 1.0;
    let t0 = t;
    let t1 = t - 1.0;
    let t2 = t - 2.0;
    let l_m1 = -(t0 * t1 * t2) * (1.0 / 6.0);
    let l0 = (tm1 * t1 * t2) * 0.5;
    let l1 = -(tm1 * t0 * t2) * 0.5;
    let l2 = (tm1 * t0 * t1) * (1.0 / 6.0);
    l_m1 * y_m1 + l0 * y0 + l1 * y1 + l2 * y2
}

fn soft_clip_bounded(x: f32, clipped_counter: &mut u64) -> f32 {
    if abs_f32(x) <= 1.0 {
        return x;
    }
    *clipped_counter = clipped_counter.saturating_add(1);
    let a = abs_f32(x);
    let excess = a - 1.0;
    let shaped = 1.0 + excess / (1.0 + excess);
    if x < 0.0 { -shaped } else { shaped }
}

fn flush_denormal(x: f32, floor: f32) -> f32 {
    if abs_f32(x) < floor { 0.0 } else { x }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut est = if x > 1.0 { x * 0.5 } else { 1.0 };
    for _ in 0..24 {
        let next = 0.5 * (est + x / est);
        if abs_f64(next - est) <= 1.0e-15 * next {
            return next;
        }
        est = next;
    }
    est
}

fn exp_neg_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x > 40.0 {
        return 0.0;
    }
    let mut u = x;
    let mut squarings = 0u32;
    while u > 0.25 && squarings < 16 {
        u *= 0.5;
        squarings += 1;
    }
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..=10 {
        term *= -u / (k as f64);
        sum += term;
    }
    for _ in 0..squarings {
        sum *= sum;
    }
    if sum < 0.0 { 0.0 } else { sum }
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let turns = floor_f64((angle + PI_F64) / TAU_F64);
    let mut x = angle - turns * TAU_F64;
    let mut cos_sign = 1.0;
    if x > PI_F64 * 0.5 {
        x = PI_F64 - x;
        cos_sign = -1.0;
    } else if x < -PI_F64 * 0.5 {
        x = -PI_F64 - x;
        cos_sign = -1.0;
    }
    let x2 = x * x;
    let sin_val = x
        * (1.0
            - x2 / 6.0
                * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0)))));
    let cos_val = cos_sign
        * (1.0
            - x2 / 2.0
                * (1.0 - x2 / 12.0 * (1.0 - x2 / 30.0 * (1.0 - x2 / 56.0 * (1.0 - x2 / 90.0)))));
    (sin_val, cos_val)
}

fn complex_mul(a_re: f64, a_im: f64, b_re: f64, b_im: f64) -> (f64, f64) {
    (a_re * b_re - a_im * b_im, a_re * b_im + a_im * b_re)
}

fn complex_div(a_re: f64, a_im: f64, b_re: f64, b_im: f64) -> (f64, f64) {
    let denom = (b_re * b_re + b_im * b_im).max(1.0e-24);
    (
        (a_re * b_re + a_im * b_im) / denom,
        (a_im * b_re - a_re * b_im) / denom,
    )
}

#[cfg(test)]
mod tests;
