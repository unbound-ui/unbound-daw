#![cfg_attr(not(test), no_std)]

use core::f32::consts::TAU;

const MAX_DELAY_SAMPLES: usize = 2048;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_DELAY_SAMPLES: f32 = 2.0;
const MAX_SAFE_FEEDBACK: f32 = 0.95;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MIN_LFO_RATE_HZ: f32 = 0.01;
const MAX_LFO_RATE_HZ: f32 = 20.0;
const MIN_BASE_DELAY_MS: f32 = 0.25;
const MAX_BASE_DELAY_MS: f32 = 12.0;
const ZERO_ZONE_EPS_SAMPLES: f32 = 0.25;
const DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TzfError {
    InvalidSampleRate,
    InvalidLfoRate,
    InvalidBaseDelayMs,
    InvalidDepthRatio,
    InvalidFeedback,
    InvalidDamping,
    InvalidMix,
    InvalidStereoPhaseDeg,
    InvalidManualOffset,
    BufferLengthMismatch,
}

impl TzfError {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidLfoRate => "低频振荡器速率必须在 0.01 Hz 至 20.0 Hz 之间且为有限值",
            Self::InvalidBaseDelayMs => {
                "参考基础延迟必须在 0.25 ms 至 12.0 ms 之间且不超过缓冲区容量"
            }
            Self::InvalidDepthRatio => "调制深度比例必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidFeedback => "梳状反馈量必须在 -0.95 至 0.95 之间且为有限值",
            Self::InvalidDamping => "反馈高频阻尼必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidMix => "干湿混合比必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidStereoPhaseDeg => "立体声相位偏移必须在 0.0 至 180.0 度之间且为有限值",
            Self::InvalidManualOffset => "手动过零偏移采样数必须为有限值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LfoShape {
    #[default]
    Sine,
    Triangle,
    RampUp,
    RampDown,
    LogSwept,
}

impl LfoShape {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sine => "正弦波",
            Self::Triangle => "三角波",
            Self::RampUp => "上升锯齿波",
            Self::RampDown => "下降锯齿波",
            Self::LogSwept => "对数扫频波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlangerPolarity {
    Additive,
    #[default]
    Subtractive,
}

impl FlangerPolarity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Additive => "同相叠加",
            Self::Subtractive => "反相抵消",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FeedbackTopology {
    #[default]
    Standard,
    Inverted,
    CrossFeedback,
}

impl FeedbackTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Standard => "标准反馈",
            Self::Inverted => "反相反馈",
            Self::CrossFeedback => "交叉声道反馈",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThroughZeroConfig {
    pub rate_hz: f32,
    pub base_delay_ms: f32,
    pub depth_ratio: f32,
    pub feedback: f32,
    pub damping: f32,
    pub mix: f32,
    pub stereo_phase_deg: f32,
    pub shape: LfoShape,
    pub polarity: FlangerPolarity,
    pub feedback_topology: FeedbackTopology,
    pub output_gain: f32,
    pub bypassed: bool,
}

impl Default for ThroughZeroConfig {
    fn default() -> Self {
        Self {
            rate_hz: 0.35,
            base_delay_ms: 4.0,
            depth_ratio: 0.85,
            feedback: 0.45,
            damping: 0.25,
            mix: 1.0,
            stereo_phase_deg: 90.0,
            shape: LfoShape::Sine,
            polarity: FlangerPolarity::Subtractive,
            feedback_topology: FeedbackTopology::Standard,
            output_gain: 1.0,
            bypassed: false,
        }
    }
}

impl ThroughZeroConfig {
    pub fn validate(self, sample_rate_hz: f32) -> Result<(), TzfError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(TzfError::InvalidSampleRate);
        }
        if !self.rate_hz.is_finite() || !(MIN_LFO_RATE_HZ..=MAX_LFO_RATE_HZ).contains(&self.rate_hz)
        {
            return Err(TzfError::InvalidLfoRate);
        }
        if !self.base_delay_ms.is_finite()
            || !(MIN_BASE_DELAY_MS..=MAX_BASE_DELAY_MS).contains(&self.base_delay_ms)
        {
            return Err(TzfError::InvalidBaseDelayMs);
        }
        let base_samples = self.base_delay_ms * 0.001 * sample_rate_hz;
        let max_usable = (MAX_DELAY_SAMPLES - 4) as f32;
        if base_samples < MIN_DELAY_SAMPLES + 1.0 || base_samples * 2.0 > max_usable {
            return Err(TzfError::InvalidBaseDelayMs);
        }
        if !self.depth_ratio.is_finite() || !(0.0..=1.0).contains(&self.depth_ratio) {
            return Err(TzfError::InvalidDepthRatio);
        }
        if !self.feedback.is_finite()
            || !(-MAX_SAFE_FEEDBACK..=MAX_SAFE_FEEDBACK).contains(&self.feedback)
        {
            return Err(TzfError::InvalidFeedback);
        }
        if !self.damping.is_finite() || !(0.0..=1.0).contains(&self.damping) {
            return Err(TzfError::InvalidDamping);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(TzfError::InvalidMix);
        }
        if !self.stereo_phase_deg.is_finite() || !(0.0..=180.0).contains(&self.stereo_phase_deg) {
            return Err(TzfError::InvalidStereoPhaseDeg);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ThroughZeroTelemetry {
    pub lfo_left: f32,
    pub lfo_right: f32,
    pub delta_left_samples: f32,
    pub delta_right_samples: f32,
    pub delay_left_samples: f32,
    pub delay_right_samples: f32,
    pub zero_crossings_left: u64,
    pub zero_crossings_right: u64,
    pub at_zero_zone_left: bool,
    pub at_zero_zone_right: bool,
    pub peak_output: f32,
}

#[derive(Debug, Clone)]
struct DelayLine {
    buf: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
}

impl DelayLine {
    fn new() -> Self {
        Self {
            buf: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buf = [0.0; MAX_DELAY_SAMPLES];
        self.write_pos = 0;
    }

    #[inline]
    fn push(&mut self, sample: f32) {
        self.buf[self.write_pos] = sanitize(sample);
        self.write_pos = (self.write_pos + 1) & DELAY_MASK;
    }

    #[inline]
    fn read_hermite(&self, delay_samples: f32) -> f32 {
        let clamped = clamp_f32(delay_samples, 1.0, (MAX_DELAY_SAMPLES - 3) as f32);
        let int_part = floor_usize(clamped);
        let frac = clamped - int_part as f32;

        let base_idx = self.write_pos.wrapping_sub(1).wrapping_sub(int_part);
        let y0 = self.buf[base_idx.wrapping_add(1) & DELAY_MASK];
        let y1 = self.buf[base_idx & DELAY_MASK];
        let y2 = self.buf[base_idx.wrapping_sub(1) & DELAY_MASK];
        let y3 = self.buf[base_idx.wrapping_sub(2) & DELAY_MASK];

        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);

        sanitize(((c3 * frac + c2) * frac + c1) * frac + c0)
    }
}

#[derive(Debug, Clone)]
pub struct ThroughZeroFlangerDsp {
    sample_rate_hz: f32,
    config: ThroughZeroConfig,
    smooth_depth: f32,
    smooth_mix: f32,
    smooth_coeff: f32,
    lfo_phase: f32,
    manual_offset_samples: Option<f32>,
    dry_left: DelayLine,
    dry_right: DelayLine,
    wet_left: DelayLine,
    wet_right: DelayLine,
    fb_state_left: f32,
    fb_state_right: f32,
    prev_delta_left: f32,
    prev_delta_right: f32,
    telemetry: ThroughZeroTelemetry,
}

impl ThroughZeroFlangerDsp {
    pub fn new(sample_rate_hz: f32) -> Result<Self, TzfError> {
        Self::with_config(sample_rate_hz, ThroughZeroConfig::default())
    }

    pub fn with_config(sample_rate_hz: f32, config: ThroughZeroConfig) -> Result<Self, TzfError> {
        config.validate(sample_rate_hz)?;
        let smooth_coeff = 1.0 / (0.008 * sample_rate_hz + 1.0);
        Ok(Self {
            sample_rate_hz,
            config,
            smooth_depth: config.depth_ratio,
            smooth_mix: config.mix,
            smooth_coeff,
            lfo_phase: 0.0,
            manual_offset_samples: None,
            dry_left: DelayLine::new(),
            dry_right: DelayLine::new(),
            wet_left: DelayLine::new(),
            wet_right: DelayLine::new(),
            fb_state_left: 0.0,
            fb_state_right: 0.0,
            prev_delta_left: 0.0,
            prev_delta_right: 0.0,
            telemetry: ThroughZeroTelemetry::default(),
        })
    }

    pub fn set_config(&mut self, config: ThroughZeroConfig) -> Result<(), TzfError> {
        config.validate(self.sample_rate_hz)?;
        self.config = config;
        Ok(())
    }

    pub fn set_config_immediate(&mut self, config: ThroughZeroConfig) -> Result<(), TzfError> {
        config.validate(self.sample_rate_hz)?;
        self.config = config;
        self.smooth_depth = config.depth_ratio;
        self.smooth_mix = config.mix;
        Ok(())
    }

    pub fn set_manual_offset_samples(
        &mut self,
        offset_samples: Option<f32>,
    ) -> Result<(), TzfError> {
        if let Some(offset) = offset_samples {
            if !offset.is_finite() {
                return Err(TzfError::InvalidManualOffset);
            }
            let base = self.base_delay_samples();
            let max_span = base - MIN_DELAY_SAMPLES;
            self.manual_offset_samples = Some(clamp_f32(offset, -max_span, max_span));
        } else {
            self.manual_offset_samples = None;
        }
        Ok(())
    }

    pub fn config(&self) -> ThroughZeroConfig {
        self.config
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn base_delay_samples(&self) -> f32 {
        self.config.base_delay_ms * 0.001 * self.sample_rate_hz
    }

    pub fn telemetry(&self) -> ThroughZeroTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.dry_left.reset();
        self.dry_right.reset();
        self.wet_left.reset();
        self.wet_right.reset();
        self.fb_state_left = 0.0;
        self.fb_state_right = 0.0;
        self.prev_delta_left = 0.0;
        self.prev_delta_right = 0.0;
        self.lfo_phase = 0.0;
        self.smooth_depth = self.config.depth_ratio;
        self.smooth_mix = self.config.mix;
        self.telemetry = ThroughZeroTelemetry::default();
    }

    pub fn process_mono(&mut self, input: f32) -> f32 {
        let (left, _right) = self.process_sample(input, input);
        left
    }

    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) -> Result<(), TzfError> {
        if left.len() != right.len() {
            return Err(TzfError::BufferLengthMismatch);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(())
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize(left);
        let in_r = sanitize(right);

        self.smooth_depth += (self.config.depth_ratio - self.smooth_depth) * self.smooth_coeff;
        self.smooth_mix += (self.config.mix - self.smooth_mix) * self.smooth_coeff;

        let base_delay = self.base_delay_samples();
        let max_mod = (base_delay - MIN_DELAY_SAMPLES).max(0.0);

        let phase_l = self.lfo_phase;
        let phase_offset = self.config.stereo_phase_deg / 360.0;
        let phase_r = wrap_turns(phase_l + phase_offset);

        let lfo_l = evaluate_lfo(phase_l, self.config.shape);
        let lfo_r = evaluate_lfo(phase_r, self.config.shape);

        let (delta_l, delta_r) = match self.manual_offset_samples {
            Some(manual) => (manual, manual),
            None => (
                lfo_l * max_mod * self.smooth_depth,
                lfo_r * max_mod * self.smooth_depth,
            ),
        };

        let delay_l = clamp_f32(
            base_delay + delta_l,
            MIN_DELAY_SAMPLES,
            (MAX_DELAY_SAMPLES - 4) as f32,
        );
        let delay_r = clamp_f32(
            base_delay + delta_r,
            MIN_DELAY_SAMPLES,
            (MAX_DELAY_SAMPLES - 4) as f32,
        );

        let fb_gain = match self.config.feedback_topology {
            FeedbackTopology::Standard | FeedbackTopology::CrossFeedback => self.config.feedback,
            FeedbackTopology::Inverted => -self.config.feedback,
        };

        let (fb_in_l, fb_in_r) = match self.config.feedback_topology {
            FeedbackTopology::CrossFeedback => (self.fb_state_right, self.fb_state_left),
            FeedbackTopology::Standard | FeedbackTopology::Inverted => {
                (self.fb_state_left, self.fb_state_right)
            }
        };

        let wet_write_l = if fb_gain == 0.0 {
            in_l
        } else {
            soft_clip(in_l + fb_in_l * fb_gain)
        };
        let wet_write_r = if fb_gain == 0.0 {
            in_r
        } else {
            soft_clip(in_r + fb_in_r * fb_gain)
        };

        self.dry_left.push(in_l);
        self.dry_right.push(in_r);
        self.wet_left.push(wet_write_l);
        self.wet_right.push(wet_write_r);

        let dry_delayed_l = self.dry_left.read_hermite(base_delay);
        let dry_delayed_r = self.dry_right.read_hermite(base_delay);
        let wet_delayed_l = self.wet_left.read_hermite(delay_l);
        let wet_delayed_r = self.wet_right.read_hermite(delay_r);

        let damp_keep = self.config.damping;
        let damp_new = 1.0 - damp_keep;
        self.fb_state_left =
            kill_denormal(wet_delayed_l * damp_new + self.fb_state_left * damp_keep);
        self.fb_state_right =
            kill_denormal(wet_delayed_r * damp_new + self.fb_state_right * damp_keep);

        let crossed_l = (self.prev_delta_left < 0.0 && delta_l >= 0.0)
            || (self.prev_delta_left > 0.0 && delta_l <= 0.0);
        let crossed_r = (self.prev_delta_right < 0.0 && delta_r >= 0.0)
            || (self.prev_delta_right > 0.0 && delta_r <= 0.0);

        if crossed_l {
            self.telemetry.zero_crossings_left =
                self.telemetry.zero_crossings_left.saturating_add(1);
        }
        if crossed_r {
            self.telemetry.zero_crossings_right =
                self.telemetry.zero_crossings_right.saturating_add(1);
        }

        self.prev_delta_left = delta_l;
        self.prev_delta_right = delta_r;

        self.telemetry.lfo_left = lfo_l;
        self.telemetry.lfo_right = lfo_r;
        self.telemetry.delta_left_samples = delta_l;
        self.telemetry.delta_right_samples = delta_r;
        self.telemetry.delay_left_samples = delay_l;
        self.telemetry.delay_right_samples = delay_r;
        self.telemetry.at_zero_zone_left = delta_l.abs() <= ZERO_ZONE_EPS_SAMPLES;
        self.telemetry.at_zero_zone_right = delta_r.abs() <= ZERO_ZONE_EPS_SAMPLES;

        let phase_inc = self.config.rate_hz / self.sample_rate_hz;
        self.lfo_phase = wrap_turns(self.lfo_phase + phase_inc);

        if self.config.bypassed {
            self.telemetry.peak_output = in_l.abs().max(in_r.abs());
            return (in_l, in_r);
        }

        let polarity_sign = match self.config.polarity {
            FlangerPolarity::Additive => 1.0,
            FlangerPolarity::Subtractive => -1.0,
        };

        let flange_l = 0.5 * (dry_delayed_l + polarity_sign * wet_delayed_l);
        let flange_r = 0.5 * (dry_delayed_r + polarity_sign * wet_delayed_r);

        let dry_mix = 1.0 - self.smooth_mix;
        let out_gain = sanitize(self.config.output_gain);
        let out_l = sanitize((dry_delayed_l * dry_mix + flange_l * self.smooth_mix) * out_gain);
        let out_r = sanitize((dry_delayed_r * dry_mix + flange_r * self.smooth_mix) * out_gain);

        let peak = out_l.abs().max(out_r.abs());
        if peak > self.telemetry.peak_output {
            self.telemetry.peak_output = peak;
        }

        (out_l, out_r)
    }
}

#[inline]
fn wrap_turns(turns: f32) -> f32 {
    let frac = turns - floor_f32(turns);
    if frac >= 1.0 { 0.0 } else { frac }
}

#[inline]
fn evaluate_lfo(turns: f32, shape: LfoShape) -> f32 {
    let t = wrap_turns(turns);
    match shape {
        LfoShape::Sine => sin_turns(t),
        LfoShape::Triangle => {
            if t < 0.25 {
                4.0 * t
            } else if t < 0.75 {
                2.0 - 4.0 * t
            } else {
                4.0 * t - 4.0
            }
        }
        LfoShape::RampUp => 2.0 * t - 1.0,
        LfoShape::RampDown => 1.0 - 2.0 * t,
        LfoShape::LogSwept => {
            let s = sin_turns(t);
            s * s * s
        }
    }
}

#[inline]
fn sin_turns(turns: f32) -> f32 {
    let mut x = wrap_turns(turns) * TAU;
    if x > core::f32::consts::PI {
        x -= TAU;
    }
    if x > core::f32::consts::FRAC_PI_2 {
        x = core::f32::consts::PI - x;
    } else if x < -core::f32::consts::FRAC_PI_2 {
        x = -core::f32::consts::PI - x;
    }
    let x2 = x * x;
    let poly = 1.0
        + x2 * (-1.666_665_7e-1 + x2 * (8.333_025e-3 + x2 * (-1.980_741_8e-4 + x2 * 2.601_903e-6)));
    x * poly
}

#[inline]
fn soft_clip(x: f32) -> f32 {
    let v = sanitize(x);
    if v >= 3.0 {
        return 1.0;
    }
    if v <= -3.0 {
        return -1.0;
    }
    let v2 = v * v;
    v * (27.0 + v2) / (27.0 + 9.0 * v2)
}

#[inline]
fn sanitize(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

#[inline]
fn kill_denormal(x: f32) -> f32 {
    if x.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        sanitize(x)
    }
}

#[inline]
fn clamp_f32(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

#[inline]
fn floor_f32(x: f32) -> f32 {
    let truncated = x as i64;
    if (truncated as f32) > x {
        (truncated - 1) as f32
    } else {
        truncated as f32
    }
}

#[inline]
fn floor_usize(x: f32) -> usize {
    if x <= 0.0 { 0 } else { x as usize }
}

#[cfg(test)]
mod tests;
