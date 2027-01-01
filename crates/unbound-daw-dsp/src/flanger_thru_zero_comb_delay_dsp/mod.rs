use core::error::Error;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 2048;
const RING_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_READ_DELAY_SAMPLES: f32 = 1.0;
const MAX_READ_DELAY_SAMPLES: f32 = (MAX_DELAY_SAMPLES - 3) as f32;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const FEEDBACK_CLAMP: f32 = 4.0;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_BASE_DELAY_MS: f32 = 0.5;
const MAX_DELAY_MS: f32 = 20.0;
const MAX_LFO_RATE_HZ: f32 = 20.0;
const MAX_FEEDBACK_ABS: f32 = 0.98;
const ZERO_CROSSING_EPSILON_SAMPLES: f32 = 0.25;
const PI_F32: f32 = core::f32::consts::PI;
const HALF_PI_F32: f32 = core::f32::consts::FRAC_PI_2;
const TAU_F32: f32 = core::f32::consts::TAU;

#[inline]
fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

#[inline]
fn floor_f32(x: f32) -> f32 {
    if x >= 2_147_483_520.0 || x <= -2_147_483_648.0 {
        return x;
    }
    let truncated = x as i32;
    let as_f32 = truncated as f32;
    if x < as_f32 {
        (truncated - 1) as f32
    } else {
        as_f32
    }
}

#[inline]
fn wrap_unit_phase(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase - floor_f32(phase);
    if wrapped >= 1.0 {
        0.0
    } else if wrapped < 0.0 {
        wrapped + 1.0
    } else {
        wrapped
    }
}

#[inline]
fn lfo_sine(phase_turns: f32) -> f32 {
    let wrapped = wrap_unit_phase(phase_turns);
    let mut angle = wrapped * TAU_F32;
    if angle > PI_F32 {
        angle -= TAU_F32;
    }
    if angle > HALF_PI_F32 {
        angle = PI_F32 - angle;
    } else if angle < -HALF_PI_F32 {
        angle = -PI_F32 - angle;
    }
    let x2 = angle * angle;
    let poly = 1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5040.0 - x2 / 362880.0)));
    (angle * poly).clamp(-1.0, 1.0)
}

#[inline]
fn lfo_triangle(phase_turns: f32) -> f32 {
    let wrapped = wrap_unit_phase(phase_turns);
    if wrapped < 0.25 {
        wrapped * 4.0
    } else if wrapped < 0.75 {
        2.0 - wrapped * 4.0
    } else {
        wrapped * 4.0 - 4.0
    }
}

#[inline]
fn cubic_hermite(y0: f32, y1: f32, y2: f32, y3: f32, frac: f32) -> f32 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum FlangerThruZeroError {
    InvalidSampleRate,
    InvalidBaseDelay,
    InvalidModDepth,
    InvalidLfoRate,
    InvalidStereoPhase,
    InvalidFeedback,
    InvalidMix,
    InvalidManualOffset,
    BufferLengthMismatch,
}

impl fmt::Display for FlangerThruZeroError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidBaseDelay => "基线延迟必须为有限数且位于 0.5 ms 至 20.0 ms 之间",
            Self::InvalidModDepth => {
                "调制深度必须为有限非负数，不得超过基线延迟，且基线延迟与深度之和不得超过 20.0 ms"
            }
            Self::InvalidLfoRate => "LFO 频率必须为有限数且位于 0.0 Hz 至 20.0 Hz 之间",
            Self::InvalidStereoPhase => "立体声相位差必须为有限数且位于 0.0 度至 360.0 度之间",
            Self::InvalidFeedback => "反馈系数必须为有限数且位于 -0.98 至 0.98 之间",
            Self::InvalidMix => "干湿比必须为有限数且位于 0.0 至 1.0 之间",
            Self::InvalidManualOffset => "手动过零偏移必须为有限数且位于 -1.0 至 1.0 之间",
            Self::BufferLengthMismatch => "左右声道缓冲区长度必须一致",
        };
        f.write_str(message)
    }
}

impl Error for FlangerThruZeroError {}

#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub enum FlangerWaveform {
    #[default]
    Sine,
    Triangle,
}

impl FlangerWaveform {
    #[inline]
    fn sample(self, phase_turns: f32) -> f32 {
        match self {
            Self::Sine => lfo_sine(phase_turns),
            Self::Triangle => lfo_triangle(phase_turns),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FlangerThruZeroConfig {
    pub sample_rate_hz: f32,
    pub base_delay_ms: f32,
    pub depth_ms: f32,
    pub rate_hz: f32,
    pub stereo_phase_deg: f32,
    pub feedback: f32,
    pub invert_wet: bool,
    pub mix: f32,
    pub manual_offset: f32,
    pub waveform: FlangerWaveform,
}

impl Default for FlangerThruZeroConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            base_delay_ms: 5.0,
            depth_ms: 4.0,
            rate_hz: 0.35,
            stereo_phase_deg: 90.0,
            feedback: 0.5,
            invert_wet: true,
            mix: 0.5,
            manual_offset: 0.0,
            waveform: FlangerWaveform::Sine,
        }
    }
}

impl FlangerThruZeroConfig {
    pub fn validate(&self) -> Result<(), FlangerThruZeroError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(FlangerThruZeroError::InvalidSampleRate);
        }
        if !self.base_delay_ms.is_finite()
            || self.base_delay_ms < MIN_BASE_DELAY_MS
            || self.base_delay_ms > MAX_DELAY_MS
        {
            return Err(FlangerThruZeroError::InvalidBaseDelay);
        }
        if !self.depth_ms.is_finite()
            || self.depth_ms < 0.0
            || self.depth_ms > self.base_delay_ms
            || self.base_delay_ms + self.depth_ms > MAX_DELAY_MS
        {
            return Err(FlangerThruZeroError::InvalidModDepth);
        }
        if !self.rate_hz.is_finite() || self.rate_hz < 0.0 || self.rate_hz > MAX_LFO_RATE_HZ {
            return Err(FlangerThruZeroError::InvalidLfoRate);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > 360.0
        {
            return Err(FlangerThruZeroError::InvalidStereoPhase);
        }
        if !self.feedback.is_finite()
            || self.feedback < -MAX_FEEDBACK_ABS
            || self.feedback > MAX_FEEDBACK_ABS
        {
            return Err(FlangerThruZeroError::InvalidFeedback);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(FlangerThruZeroError::InvalidMix);
        }
        if !self.manual_offset.is_finite() || self.manual_offset < -1.0 || self.manual_offset > 1.0
        {
            return Err(FlangerThruZeroError::InvalidManualOffset);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct FlangerTelemetry {
    pub left_relative_delay_ms: f32,
    pub right_relative_delay_ms: f32,
    pub left_lfo_value: f32,
    pub right_lfo_value: f32,
    pub left_zero_crossing: bool,
    pub right_zero_crossing: bool,
    pub sanitized_non_finite_count: u64,
    pub flushed_denormal_count: u64,
}

#[derive(Clone, Debug)]
struct DelayRing {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_index: usize,
}

impl DelayRing {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_index: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_index = 0;
    }

    #[inline]
    fn write(&mut self, sample: f32) {
        self.write_index = (self.write_index + 1) & RING_MASK;
        self.buffer[self.write_index] = sample;
    }

    #[inline]
    fn read_hermite(&self, delay_samples: f32) -> f32 {
        let safe_delay = delay_samples.clamp(MIN_READ_DELAY_SAMPLES, MAX_READ_DELAY_SAMPLES);
        let int_delay = floor_f32(safe_delay);
        let frac = safe_delay - int_delay;
        let base_back = int_delay as usize;
        let idx0 = self.write_index.wrapping_sub(base_back.wrapping_sub(1)) & RING_MASK;
        let idx1 = self.write_index.wrapping_sub(base_back) & RING_MASK;
        let idx2 = self.write_index.wrapping_sub(base_back.wrapping_add(1)) & RING_MASK;
        let idx3 = self.write_index.wrapping_sub(base_back.wrapping_add(2)) & RING_MASK;
        cubic_hermite(
            self.buffer[idx0],
            self.buffer[idx1],
            self.buffer[idx2],
            self.buffer[idx3],
            frac,
        )
    }
}

#[derive(Clone, Debug)]
struct ChannelState {
    dry_line: DelayRing,
    wet_line: DelayRing,
    feedback_state: f32,
    prev_relative_delay: f32,
    has_prev_delay: bool,
}

impl ChannelState {
    fn new() -> Self {
        Self {
            dry_line: DelayRing::new(),
            wet_line: DelayRing::new(),
            feedback_state: 0.0,
            prev_relative_delay: 0.0,
            has_prev_delay: false,
        }
    }

    fn reset(&mut self) {
        self.dry_line.reset();
        self.wet_line.reset();
        self.feedback_state = 0.0;
        self.prev_relative_delay = 0.0;
        self.has_prev_delay = false;
    }
}

#[derive(Clone, Debug)]
pub struct FlangerThruZeroCombDelay {
    config: FlangerThruZeroConfig,
    left: ChannelState,
    right: ChannelState,
    lfo_phase: f32,
    phase_inc: f32,
    base_delay_samples: f32,
    depth_samples: f32,
    stereo_phase_turns: f32,
    inv_sample_rate_ms: f32,
    telemetry: FlangerTelemetry,
}

impl FlangerThruZeroCombDelay {
    pub fn new(config: FlangerThruZeroConfig) -> Result<Self, FlangerThruZeroError> {
        config.validate()?;
        let mut processor = Self {
            config,
            left: ChannelState::new(),
            right: ChannelState::new(),
            lfo_phase: 0.0,
            phase_inc: 0.0,
            base_delay_samples: 0.0,
            depth_samples: 0.0,
            stereo_phase_turns: 0.0,
            inv_sample_rate_ms: 0.0,
            telemetry: FlangerTelemetry::default(),
        };
        processor.recompute_derived();
        Ok(processor)
    }

    pub fn with_default_sample_rate(sample_rate_hz: f32) -> Result<Self, FlangerThruZeroError> {
        Self::new(FlangerThruZeroConfig {
            sample_rate_hz,
            ..FlangerThruZeroConfig::default()
        })
    }

    fn recompute_derived(&mut self) {
        let samples_per_ms = self.config.sample_rate_hz * 0.001;
        self.inv_sample_rate_ms = 1000.0 / self.config.sample_rate_hz;
        self.base_delay_samples = (self.config.base_delay_ms * samples_per_ms)
            .clamp(MIN_READ_DELAY_SAMPLES, MAX_READ_DELAY_SAMPLES);
        self.depth_samples =
            (self.config.depth_ms * samples_per_ms).clamp(0.0, MAX_READ_DELAY_SAMPLES);
        self.phase_inc = self.config.rate_hz / self.config.sample_rate_hz;
        self.stereo_phase_turns = self.config.stereo_phase_deg / 360.0;
    }

    pub fn config(&self) -> &FlangerThruZeroConfig {
        &self.config
    }

    pub fn set_config(
        &mut self,
        config: FlangerThruZeroConfig,
    ) -> Result<(), FlangerThruZeroError> {
        config.validate()?;
        self.config = config;
        self.recompute_derived();
        Ok(())
    }

    pub fn set_feedback(&mut self, feedback: f32) -> Result<(), FlangerThruZeroError> {
        if !feedback.is_finite() || feedback < -MAX_FEEDBACK_ABS || feedback > MAX_FEEDBACK_ABS {
            return Err(FlangerThruZeroError::InvalidFeedback);
        }
        self.config.feedback = feedback;
        Ok(())
    }

    pub fn set_invert_wet(&mut self, invert_wet: bool) {
        self.config.invert_wet = invert_wet;
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), FlangerThruZeroError> {
        if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
            return Err(FlangerThruZeroError::InvalidMix);
        }
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_manual_offset(&mut self, offset: f32) -> Result<(), FlangerThruZeroError> {
        if !offset.is_finite() || offset < -1.0 || offset > 1.0 {
            return Err(FlangerThruZeroError::InvalidManualOffset);
        }
        self.config.manual_offset = offset;
        Ok(())
    }

    pub fn set_stereo_phase_deg(&mut self, deg: f32) -> Result<(), FlangerThruZeroError> {
        if !deg.is_finite() || deg < 0.0 || deg > 360.0 {
            return Err(FlangerThruZeroError::InvalidStereoPhase);
        }
        self.config.stereo_phase_deg = deg;
        self.stereo_phase_turns = deg / 360.0;
        Ok(())
    }

    pub fn set_rate_hz(&mut self, rate_hz: f32) -> Result<(), FlangerThruZeroError> {
        if !rate_hz.is_finite() || rate_hz < 0.0 || rate_hz > MAX_LFO_RATE_HZ {
            return Err(FlangerThruZeroError::InvalidLfoRate);
        }
        self.config.rate_hz = rate_hz;
        self.phase_inc = rate_hz / self.config.sample_rate_hz;
        Ok(())
    }

    pub fn telemetry(&self) -> &FlangerTelemetry {
        &self.telemetry
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.lfo_phase = 0.0;
        self.telemetry = FlangerTelemetry::default();
    }

    #[inline]
    fn sanitize(&mut self, sample: f32) -> f32 {
        if !sample.is_finite() {
            self.telemetry.sanitized_non_finite_count =
                self.telemetry.sanitized_non_finite_count.saturating_add(1);
            return 0.0;
        }
        if sample != 0.0 && abs_f32(sample) < DENORMAL_THRESHOLD {
            self.telemetry.flushed_denormal_count =
                self.telemetry.flushed_denormal_count.saturating_add(1);
            return 0.0;
        }
        sample
    }

    #[inline]
    fn process_channel(
        channel: &mut ChannelState,
        input: f32,
        base_delay_samples: f32,
        wet_delay_samples: f32,
        feedback: f32,
        invert_wet: bool,
        mix: f32,
    ) -> (f32, f32, bool) {
        let fb_in =
            (input + channel.feedback_state * feedback).clamp(-FEEDBACK_CLAMP, FEEDBACK_CLAMP);
        channel.dry_line.write(input);
        channel.wet_line.write(fb_in);

        let dry = channel.dry_line.read_hermite(base_delay_samples);
        let raw_wet = channel.wet_line.read_hermite(wet_delay_samples);
        let wet_for_fb = if raw_wet.is_finite() {
            if raw_wet != 0.0 && abs_f32(raw_wet) < DENORMAL_THRESHOLD {
                0.0
            } else {
                raw_wet.clamp(-FEEDBACK_CLAMP, FEEDBACK_CLAMP)
            }
        } else {
            0.0
        };
        channel.feedback_state = wet_for_fb;

        let wet = if invert_wet { -wet_for_fb } else { wet_for_fb };
        let output = dry * (1.0 - mix) + wet * mix;

        let relative_delay = wet_delay_samples - base_delay_samples;
        let sign_flip = channel.has_prev_delay
            && ((channel.prev_relative_delay < 0.0 && relative_delay >= 0.0)
                || (channel.prev_relative_delay > 0.0 && relative_delay <= 0.0));
        let near_zero = abs_f32(relative_delay) <= ZERO_CROSSING_EPSILON_SAMPLES;
        channel.prev_relative_delay = relative_delay;
        channel.has_prev_delay = true;

        (output, relative_delay, sign_flip || near_zero)
    }

    pub fn process_frame(&mut self, in_left: f32, in_right: f32) -> (f32, f32) {
        let clean_left = self.sanitize(in_left);
        let clean_right = self.sanitize(in_right);

        let left_lfo = self.config.waveform.sample(self.lfo_phase);
        let right_lfo = self
            .config
            .waveform
            .sample(self.lfo_phase + self.stereo_phase_turns);

        let left_mod = (left_lfo + self.config.manual_offset).clamp(-1.0, 1.0);
        let right_mod = (right_lfo + self.config.manual_offset).clamp(-1.0, 1.0);

        let left_wet_delay = (self.base_delay_samples + left_mod * self.depth_samples)
            .clamp(MIN_READ_DELAY_SAMPLES, MAX_READ_DELAY_SAMPLES);
        let right_wet_delay = (self.base_delay_samples + right_mod * self.depth_samples)
            .clamp(MIN_READ_DELAY_SAMPLES, MAX_READ_DELAY_SAMPLES);

        let (raw_out_l, rel_l, zc_l) = Self::process_channel(
            &mut self.left,
            clean_left,
            self.base_delay_samples,
            left_wet_delay,
            self.config.feedback,
            self.config.invert_wet,
            self.config.mix,
        );
        let (raw_out_r, rel_r, zc_r) = Self::process_channel(
            &mut self.right,
            clean_right,
            self.base_delay_samples,
            right_wet_delay,
            self.config.feedback,
            self.config.invert_wet,
            self.config.mix,
        );

        let out_left = self.sanitize(raw_out_l);
        let out_right = self.sanitize(raw_out_r);

        self.telemetry.left_relative_delay_ms = rel_l * self.inv_sample_rate_ms;
        self.telemetry.right_relative_delay_ms = rel_r * self.inv_sample_rate_ms;
        self.telemetry.left_lfo_value = left_lfo;
        self.telemetry.right_lfo_value = right_lfo;
        self.telemetry.left_zero_crossing = zc_l;
        self.telemetry.right_zero_crossing = zc_r;

        self.lfo_phase = wrap_unit_phase(self.lfo_phase + self.phase_inc);

        (out_left, out_right)
    }

    pub fn process_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), FlangerThruZeroError> {
        if left.len() != right.len() {
            return Err(FlangerThruZeroError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
