#![cfg_attr(not(test), no_std)]

use core::f32::consts::PI;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 4096;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DELAY_MS: f32 = 0.2;
const MAX_DELAY_MS: f32 = 20.0;
const MIN_LFO_RATE_HZ: f32 = 0.01;
const MAX_LFO_RATE_HZ: f32 = 20.0;
const MAX_FEEDBACK_ABS: f32 = 0.98;
const MIN_RESONANCE_HZ: f32 = 80.0;
const MAX_RESONANCE_HZ: f32 = 16_000.0;
const MIN_RESONANCE_Q: f32 = 0.5;
const MAX_RESONANCE_Q: f32 = 16.0;
const MAX_STEREO_PHASE_DEG: f32 = 180.0;
const MAX_OUTPUT_GAIN_DB: f32 = 24.0;
const TWO_PI: f32 = 2.0 * PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResonantCombFlangerError {
    InvalidSampleRate,
    InvalidBaseDelayMs,
    InvalidDepthMs,
    InvalidLfoRateHz,
    InvalidFeedback,
    InvalidResonanceHz,
    InvalidResonanceQ,
    InvalidStereoPhaseDeg,
    InvalidMix,
    InvalidOutputGainDb,
    DelayCapacityExceeded,
    ChannelLengthMismatch,
    InvalidFrameCount,
}

impl ResonantCombFlangerError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 到 384000 Hz 之间且为有限值",
            Self::InvalidBaseDelayMs => "基准延迟必须在 0.2 到 20.0 ms 之间且为有限值",
            Self::InvalidDepthMs => "调制深度必须在 0.0 到 20.0 ms 之间且为有限值",
            Self::InvalidLfoRateHz => "低频振荡器速率必须在 0.01 到 20.0 Hz 之间且为有限值",
            Self::InvalidFeedback => "反馈系数必须在 -0.98 到 0.98 之间且为有限值",
            Self::InvalidResonanceHz => "谐振频率必须在 80 到 16000 Hz 之间且为有限值",
            Self::InvalidResonanceQ => "谐振品质因数必须在 0.5 到 16.0 之间且为有限值",
            Self::InvalidStereoPhaseDeg => "立体声相位差必须在 0.0 到 180.0 度之间且为有限值",
            Self::InvalidMix => "干湿比必须在 0.0 到 1.0 之间且为有限值",
            Self::InvalidOutputGainDb => "输出增益必须在 -24.0 到 24.0 dB 之间且为有限值",
            Self::DelayCapacityExceeded => "当前采样率与延迟参数超出固定缓冲区容量",
            Self::ChannelLengthMismatch => "左右声道缓冲区长度不一致",
            Self::InvalidFrameCount => "处理帧数必须大于零",
        }
    }
}

impl fmt::Display for ResonantCombFlangerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for ResonantCombFlangerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoShape {
    Sine,
    Triangle,
    Cosine,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResonantCombFlangerConfig {
    pub sample_rate_hz: f32,
    pub base_delay_ms: f32,
    pub depth_ms: f32,
    pub lfo_rate_hz: f32,
    pub feedback: f32,
    pub resonance_hz: f32,
    pub resonance_q: f32,
    pub stereo_phase_deg: f32,
    pub invert_wet_polarity: bool,
    pub mix: f32,
    pub output_gain_db: f32,
    pub lfo_shape: LfoShape,
}

impl Default for ResonantCombFlangerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            base_delay_ms: 4.0,
            depth_ms: 4.0,
            lfo_rate_hz: 0.35,
            feedback: 0.55,
            resonance_hz: 1_800.0,
            resonance_q: 2.2,
            stereo_phase_deg: 90.0,
            invert_wet_polarity: false,
            mix: 0.5,
            output_gain_db: 0.0,
            lfo_shape: LfoShape::Sine,
        }
    }
}

impl ResonantCombFlangerConfig {
    pub fn validate(&self) -> Result<(), ResonantCombFlangerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ResonantCombFlangerError::InvalidSampleRate);
        }
        if !self.base_delay_ms.is_finite()
            || self.base_delay_ms < MIN_DELAY_MS
            || self.base_delay_ms > MAX_DELAY_MS
        {
            return Err(ResonantCombFlangerError::InvalidBaseDelayMs);
        }
        if !self.depth_ms.is_finite() || self.depth_ms < 0.0 || self.depth_ms > MAX_DELAY_MS {
            return Err(ResonantCombFlangerError::InvalidDepthMs);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < MIN_LFO_RATE_HZ
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(ResonantCombFlangerError::InvalidLfoRateHz);
        }
        if !self.feedback.is_finite() || self.feedback.abs() > MAX_FEEDBACK_ABS {
            return Err(ResonantCombFlangerError::InvalidFeedback);
        }
        if !self.resonance_hz.is_finite()
            || self.resonance_hz < MIN_RESONANCE_HZ
            || self.resonance_hz > MAX_RESONANCE_HZ
        {
            return Err(ResonantCombFlangerError::InvalidResonanceHz);
        }
        if !self.resonance_q.is_finite()
            || self.resonance_q < MIN_RESONANCE_Q
            || self.resonance_q > MAX_RESONANCE_Q
        {
            return Err(ResonantCombFlangerError::InvalidResonanceQ);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > MAX_STEREO_PHASE_DEG
        {
            return Err(ResonantCombFlangerError::InvalidStereoPhaseDeg);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(ResonantCombFlangerError::InvalidMix);
        }
        if !self.output_gain_db.is_finite() || self.output_gain_db.abs() > MAX_OUTPUT_GAIN_DB {
            return Err(ResonantCombFlangerError::InvalidOutputGainDb);
        }
        let max_needed_samples = (self.base_delay_ms + self.depth_ms) * 0.001 * self.sample_rate_hz;
        if max_needed_samples + 4.0 >= MAX_DELAY_SAMPLES as f32 {
            return Err(ResonantCombFlangerError::DelayCapacityExceeded);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResonantCombFlangerStats {
    pub zero_crossings_left: u64,
    pub zero_crossings_right: u64,
    pub relative_delay_ms_left: f32,
    pub relative_delay_ms_right: f32,
    pub lfo_left: f32,
    pub lfo_right: f32,
    pub peak_output: f32,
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

    fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_idx = 0;
    }

    fn write(&mut self, sample: f32) {
        self.buffer[self.write_idx] = sanitize_sample(sample);
        self.write_idx += 1;
        if self.write_idx >= MAX_DELAY_SAMPLES {
            self.write_idx = 0;
        }
    }

    fn read_cubic(&self, delay_samples: f32) -> f32 {
        let clamped = delay_samples.clamp(1.0, (MAX_DELAY_SAMPLES - 3) as f32);
        let int_delay = clamped as usize;
        let frac = clamped - int_delay as f32;

        let idx0 = wrap_back(self.write_idx, int_delay + 1);
        let idx1 = wrap_back(self.write_idx, int_delay);
        let idx2 = wrap_back(self.write_idx, int_delay.saturating_sub(1));
        let idx3 = wrap_back(self.write_idx, int_delay.saturating_sub(2));

        let y0 = self.buffer[idx0];
        let y1 = self.buffer[idx1];
        let y2 = self.buffer[idx2];
        let y3 = self.buffer[idx3];

        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }
}

#[derive(Debug, Clone, Copy)]
struct ResonantSvf {
    ic1eq: f32,
    ic2eq: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}

impl ResonantSvf {
    fn new(sample_rate_hz: f32, cutoff_hz: f32, q: f32) -> Self {
        let mut filter = Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
        };
        filter.update(sample_rate_hz, cutoff_hz, q);
        filter
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    fn update(&mut self, sample_rate_hz: f32, cutoff_hz: f32, q: f32) {
        let nyquist = sample_rate_hz * 0.45;
        let fc = cutoff_hz.clamp(MIN_RESONANCE_HZ, nyquist);
        let g = tan_approx(PI * fc / sample_rate_hz);
        let k = 1.0 / q.clamp(MIN_RESONANCE_Q, MAX_RESONANCE_Q);
        self.a1 = 1.0 / (1.0 + g * (g + k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    fn process_bandpass_lowpass_blend(&mut self, input: f32) -> f32 {
        let v3 = input - self.ic2eq;
        let v1 = self.a1 * self.ic1eq + self.a2 * v3;
        let v2 = self.ic2eq + self.a2 * self.ic1eq + self.a3 * v3;
        self.ic1eq = sanitize_sample(2.0 * v1 - self.ic1eq);
        self.ic2eq = sanitize_sample(2.0 * v2 - self.ic2eq);
        0.72 * v1 + 0.28 * v2
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    prev_in: f32,
    prev_out: f32,
    coeff: f32,
}

impl DcBlocker {
    fn new(sample_rate_hz: f32) -> Self {
        let coeff = (1.0 - TWO_PI * 18.0 / sample_rate_hz).clamp(0.95, 0.9995);
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
            coeff,
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let out = sanitize_sample(input - self.prev_in + self.coeff * self.prev_out);
        self.prev_in = sanitize_sample(input);
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone)]
struct ChannelState {
    dry_delay: DelayLine,
    wet_delay: DelayLine,
    filter: ResonantSvf,
    dc_blocker: DcBlocker,
    feedback_sample: f32,
    prev_rel_delay: f32,
    zero_crossings: u64,
    last_rel_delay_ms: f32,
    last_lfo: f32,
}

impl ChannelState {
    fn new(config: &ResonantCombFlangerConfig) -> Self {
        Self {
            dry_delay: DelayLine::new(),
            wet_delay: DelayLine::new(),
            filter: ResonantSvf::new(
                config.sample_rate_hz,
                config.resonance_hz,
                config.resonance_q,
            ),
            dc_blocker: DcBlocker::new(config.sample_rate_hz),
            feedback_sample: 0.0,
            prev_rel_delay: 0.0,
            zero_crossings: 0,
            last_rel_delay_ms: 0.0,
            last_lfo: 0.0,
        }
    }

    fn reset(&mut self) {
        self.dry_delay.reset();
        self.wet_delay.reset();
        self.filter.reset();
        self.dc_blocker.reset();
        self.feedback_sample = 0.0;
        self.prev_rel_delay = 0.0;
        self.zero_crossings = 0;
        self.last_rel_delay_ms = 0.0;
        self.last_lfo = 0.0;
    }

    fn process(
        &mut self,
        input: f32,
        lfo: f32,
        base_delay_samples: f32,
        depth_samples: f32,
        config: &ResonantCombFlangerConfig,
        output_gain_lin: f32,
    ) -> f32 {
        let dry_in = sanitize_sample(input);
        self.dry_delay.write(dry_in);
        let wet_input = sanitize_sample(dry_in + self.feedback_sample * config.feedback);
        self.wet_delay.write(wet_input);

        let max_safe_delay = (MAX_DELAY_SAMPLES - 4) as f32;
        let wet_delay_samples =
            (base_delay_samples + lfo * depth_samples).clamp(1.0, max_safe_delay);
        let rel_delay_samples = wet_delay_samples - base_delay_samples;
        if (self.prev_rel_delay < 0.0 && rel_delay_samples >= 0.0)
            || (self.prev_rel_delay > 0.0 && rel_delay_samples <= 0.0)
        {
            self.zero_crossings = self.zero_crossings.saturating_add(1);
        }
        self.prev_rel_delay = rel_delay_samples;
        self.last_rel_delay_ms = rel_delay_samples * 1000.0 / config.sample_rate_hz;
        self.last_lfo = lfo;

        let dry_delayed = self.dry_delay.read_cubic(base_delay_samples);
        let raw_wet = self.wet_delay.read_cubic(wet_delay_samples);
        let shaped_fb = self
            .dc_blocker
            .process(self.filter.process_bandpass_lowpass_blend(raw_wet));
        self.feedback_sample = tanh_approx(shaped_fb);

        let wet_signed = if config.invert_wet_polarity {
            -raw_wet
        } else {
            raw_wet
        };
        let mixed = dry_delayed * (1.0 - config.mix) + wet_signed * config.mix;
        sanitize_sample(mixed * output_gain_lin)
    }
}

#[derive(Debug, Clone)]
pub struct ResonantCombFlangerProcessor {
    config: ResonantCombFlangerConfig,
    left: ChannelState,
    right: ChannelState,
    lfo_phase: f32,
    lfo_inc: f32,
    base_delay_samples: f32,
    depth_samples: f32,
    output_gain_lin: f32,
    peak_output: f32,
}

impl ResonantCombFlangerProcessor {
    pub fn new(config: ResonantCombFlangerConfig) -> Result<Self, ResonantCombFlangerError> {
        config.validate()?;
        let left = ChannelState::new(&config);
        let right = ChannelState::new(&config);
        let mut processor = Self {
            config,
            left,
            right,
            lfo_phase: 0.0,
            lfo_inc: config.lfo_rate_hz / config.sample_rate_hz,
            base_delay_samples: config.base_delay_ms * 0.001 * config.sample_rate_hz,
            depth_samples: config.depth_ms * 0.001 * config.sample_rate_hz,
            output_gain_lin: db_to_linear(config.output_gain_db),
            peak_output: 0.0,
        };
        processor.refresh_derived();
        Ok(processor)
    }

    pub fn config(&self) -> ResonantCombFlangerConfig {
        self.config
    }

    pub fn set_config(
        &mut self,
        config: ResonantCombFlangerConfig,
    ) -> Result<(), ResonantCombFlangerError> {
        config.validate()?;
        self.config = config;
        self.refresh_derived();
        Ok(())
    }

    pub fn set_lfo_shape(&mut self, shape: LfoShape) {
        self.config.lfo_shape = shape;
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.lfo_phase = 0.0;
        self.peak_output = 0.0;
    }

    pub fn stats(&self) -> ResonantCombFlangerStats {
        ResonantCombFlangerStats {
            zero_crossings_left: self.left.zero_crossings,
            zero_crossings_right: self.right.zero_crossings,
            relative_delay_ms_left: self.left.last_rel_delay_ms,
            relative_delay_ms_right: self.right.last_rel_delay_ms,
            lfo_left: self.left.last_lfo,
            lfo_right: self.right.last_lfo,
            peak_output: self.peak_output,
        }
    }

    pub fn process_mono_frame(&mut self, sample: f32) -> f32 {
        let lfo = evaluate_lfo(self.config.lfo_shape, self.lfo_phase);
        self.advance_phase();
        let out = self.left.process(
            sample,
            lfo,
            self.base_delay_samples,
            self.depth_samples,
            &self.config,
            self.output_gain_lin,
        );
        let mag = out.abs();
        if mag > self.peak_output {
            self.peak_output = mag;
        }
        out
    }

    pub fn process_stereo_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let phase_offset = self.config.stereo_phase_deg / 360.0;
        let lfo_l = evaluate_lfo(self.config.lfo_shape, self.lfo_phase);
        let lfo_r = evaluate_lfo(
            self.config.lfo_shape,
            wrap_unit(self.lfo_phase + phase_offset),
        );
        self.advance_phase();

        let out_l = self.left.process(
            left_in,
            lfo_l,
            self.base_delay_samples,
            self.depth_samples,
            &self.config,
            self.output_gain_lin,
        );
        let out_r = self.right.process(
            right_in,
            lfo_r,
            self.base_delay_samples,
            self.depth_samples,
            &self.config,
            self.output_gain_lin,
        );
        let mag = if out_l.abs() > out_r.abs() {
            out_l.abs()
        } else {
            out_r.abs()
        };
        if mag > self.peak_output {
            self.peak_output = mag;
        }
        (out_l, out_r)
    }

    pub fn process_mono_buffer(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), ResonantCombFlangerError> {
        if buffer.is_empty() {
            return Err(ResonantCombFlangerError::InvalidFrameCount);
        }
        for sample in buffer.iter_mut() {
            *sample = self.process_mono_frame(*sample);
        }
        Ok(())
    }

    pub fn process_stereo_buffer(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ResonantCombFlangerError> {
        if left.len() != right.len() {
            return Err(ResonantCombFlangerError::ChannelLengthMismatch);
        }
        if left.is_empty() {
            return Err(ResonantCombFlangerError::InvalidFrameCount);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    fn advance_phase(&mut self) {
        self.lfo_phase = wrap_unit(self.lfo_phase + self.lfo_inc);
    }

    fn refresh_derived(&mut self) {
        self.lfo_inc = self.config.lfo_rate_hz / self.config.sample_rate_hz;
        self.base_delay_samples = self.config.base_delay_ms * 0.001 * self.config.sample_rate_hz;
        self.depth_samples = self.config.depth_ms * 0.001 * self.config.sample_rate_hz;
        self.output_gain_lin = db_to_linear(self.config.output_gain_db);
        self.left.filter.update(
            self.config.sample_rate_hz,
            self.config.resonance_hz,
            self.config.resonance_q,
        );
        self.right.filter.update(
            self.config.sample_rate_hz,
            self.config.resonance_hz,
            self.config.resonance_q,
        );
        self.left.dc_blocker.coeff =
            (1.0 - TWO_PI * 18.0 / self.config.sample_rate_hz).clamp(0.95, 0.9995);
        self.right.dc_blocker.coeff = self.left.dc_blocker.coeff;
    }
}

fn wrap_back(write_idx: usize, delay: usize) -> usize {
    if write_idx >= delay {
        write_idx - delay
    } else {
        MAX_DELAY_SAMPLES - (delay - write_idx)
    }
}

fn wrap_unit(value: f32) -> f32 {
    let mut wrapped = value;
    while wrapped >= 1.0 {
        wrapped -= 1.0;
    }
    while wrapped < 0.0 {
        wrapped += 1.0;
    }
    wrapped
}

fn sanitize_sample(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-8.0, 8.0)
    } else {
        0.0
    }
}

fn evaluate_lfo(shape: LfoShape, phase: f32) -> f32 {
    let p = wrap_unit(phase);
    match shape {
        LfoShape::Sine => sin_approx(TWO_PI * p),
        LfoShape::Cosine => sin_approx(TWO_PI * wrap_unit(p + 0.25)),
        LfoShape::Triangle => {
            if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            }
        }
    }
}

fn sin_approx(angle: f32) -> f32 {
    let mut x = angle;
    while x > PI {
        x -= TWO_PI;
    }
    while x < -PI {
        x += TWO_PI;
    }
    let y = 1.273_239_5 * x - 0.405_284_73 * x * x.abs();
    0.225 * (y * y.abs() - y) + y
}

fn tan_approx(x: f32) -> f32 {
    let clamped = x.clamp(-1.45, 1.45);
    let x2 = clamped * clamped;
    clamped * (1.0 + x2 * (0.333_333_34 + x2 * 0.133_333_34))
}

fn tanh_approx(x: f32) -> f32 {
    let clamped = x.clamp(-4.0, 4.0);
    let x2 = clamped * clamped;
    clamped * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn db_to_linear(db: f32) -> f32 {
    exp_approx(db * 0.115_129_25)
}

fn exp_approx(x: f32) -> f32 {
    let clamped = x.clamp(-12.0, 12.0);
    let mut n = 0i32;
    let mut scaled = clamped;
    while scaled > 0.5 {
        scaled *= 0.5;
        n += 1;
    }
    while scaled < -0.5 {
        scaled *= 0.5;
        n -= 1;
    }
    let t = scaled;
    let mut poly = 1.0 + t * (1.0 + t * (0.5 + t * (0.166_666_67 + t * 0.041_666_668)));
    if n >= 0 {
        for _ in 0..n {
            poly *= poly;
        }
    } else {
        for _ in 0..(-n) {
            poly = poly.recip();
        }
    }
    if poly.is_finite() { poly } else { 1.0 }
}

#[cfg(test)]
mod tests;
