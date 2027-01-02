#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_DELAY_SAMPLES: usize = 2048;
const MIN_DELAY_SAMPLES: f32 = 1.0;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_REF_DELAY_MS: f32 = 0.2;
const MAX_REF_DELAY_MS: f32 = 20.0;
const MAX_MOD_DEPTH_MS: f32 = 20.0;
const MIN_LFO_RATE_HZ: f32 = 0.01;
const MAX_LFO_RATE_HZ: f32 = 20.0;
const MAX_FEEDBACK_ABS: f32 = 0.95;
const MAX_FEEDBACK_DAMP: f32 = 0.95;
const DENORMAL_GUARD: f32 = 1.0e-20;
const PI: f32 = core::f32::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThroughZeroFlangerError {
    InvalidSampleRate,
    InvalidReferenceDelay,
    InvalidModDepth,
    InvalidLfoRate,
    InvalidFeedback,
    InvalidFeedbackDamp,
    InvalidMix,
    InvalidStereoPhase,
    InvalidChannelLayout,
    NonFiniteInput,
    DelayCapacityExceeded,
}

impl ThroughZeroFlangerError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为正有限数值且在 8000Hz 至 384000Hz 之间",
            Self::InvalidReferenceDelay => "参考延迟时间必须为有限数值且在 0.2ms 至 20.0ms 之间",
            Self::InvalidModDepth => "调制深度必须为有限数值且在 0.0ms 至 20.0ms 之间",
            Self::InvalidLfoRate => "LFO 频率必须为有限数值且在 0.01Hz 至 20.0Hz 之间",
            Self::InvalidFeedback => "反馈系数必须为有限数值且在 -0.95 至 0.95 之间",
            Self::InvalidFeedbackDamp => "反馈阻尼系数必须为有限数值且在 0.0 至 0.95 之间",
            Self::InvalidMix => "干湿混合比必须为有限数值且在 0.0 至 1.0 之间",
            Self::InvalidStereoPhase => "立体声正交相位偏移必须为有限数值且在 0.0 至 360.0 度之间",
            Self::InvalidChannelLayout => "左右声道缓冲长度不一致，无法完成立体声处理",
            Self::NonFiniteInput => "输入音频采样包含 NaN 或无穷大数值",
            Self::DelayCapacityExceeded => "当前采样率下参考延迟与调制深度之和超出固定延迟线容量",
        }
    }
}

impl fmt::Display for ThroughZeroFlangerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    Cosine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackPolarity {
    Positive,
    Negative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThroughZeroAlignment {
    ExactReference,
    NearestSample,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossingDirection {
    None,
    PositiveToNegative,
    NegativeToPositive,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThroughZeroFlangerParams {
    pub sample_rate_hz: f32,
    pub reference_delay_ms: f32,
    pub mod_depth_ms: f32,
    pub lfo_rate_hz: f32,
    pub lfo_waveform: LfoWaveform,
    pub stereo_phase_deg: f32,
    pub feedback: f32,
    pub feedback_polarity: FeedbackPolarity,
    pub feedback_damp: f32,
    pub wet_mix: f32,
    pub through_zero_invert_wet: bool,
    pub alignment: ThroughZeroAlignment,
}

impl Default for ThroughZeroFlangerParams {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            reference_delay_ms: 2.5,
            mod_depth_ms: 2.5,
            lfo_rate_hz: 0.35,
            lfo_waveform: LfoWaveform::Sine,
            stereo_phase_deg: 90.0,
            feedback: 0.55,
            feedback_polarity: FeedbackPolarity::Positive,
            feedback_damp: 0.25,
            wet_mix: 0.5,
            through_zero_invert_wet: false,
            alignment: ThroughZeroAlignment::ExactReference,
        }
    }
}

impl ThroughZeroFlangerParams {
    pub fn validate(&self) -> Result<(), ThroughZeroFlangerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ThroughZeroFlangerError::InvalidSampleRate);
        }
        if !self.reference_delay_ms.is_finite()
            || self.reference_delay_ms < MIN_REF_DELAY_MS
            || self.reference_delay_ms > MAX_REF_DELAY_MS
        {
            return Err(ThroughZeroFlangerError::InvalidReferenceDelay);
        }
        if !self.mod_depth_ms.is_finite()
            || self.mod_depth_ms < 0.0
            || self.mod_depth_ms > MAX_MOD_DEPTH_MS
        {
            return Err(ThroughZeroFlangerError::InvalidModDepth);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < MIN_LFO_RATE_HZ
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(ThroughZeroFlangerError::InvalidLfoRate);
        }
        if !self.feedback.is_finite() || self.feedback.abs() > MAX_FEEDBACK_ABS {
            return Err(ThroughZeroFlangerError::InvalidFeedback);
        }
        if !self.feedback_damp.is_finite()
            || self.feedback_damp < 0.0
            || self.feedback_damp > MAX_FEEDBACK_DAMP
        {
            return Err(ThroughZeroFlangerError::InvalidFeedbackDamp);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(ThroughZeroFlangerError::InvalidMix);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > 360.0
        {
            return Err(ThroughZeroFlangerError::InvalidStereoPhase);
        }
        let max_needed_samples =
            (self.reference_delay_ms + self.mod_depth_ms) * self.sample_rate_hz * 0.001;
        let max_capacity = (MAX_DELAY_SAMPLES - 4) as f32;
        if !max_needed_samples.is_finite() || max_needed_samples > max_capacity {
            return Err(ThroughZeroFlangerError::DelayCapacityExceeded);
        }
        Ok(())
    }

    fn effective_feedback_gain(&self) -> f32 {
        let sign = match self.feedback_polarity {
            FeedbackPolarity::Positive => 1.0,
            FeedbackPolarity::Negative => -1.0,
        };
        (self.feedback * sign).clamp(-MAX_FEEDBACK_ABS, MAX_FEEDBACK_ABS)
    }

    fn reference_delay_samples(&self) -> f32 {
        let raw = self.reference_delay_ms * self.sample_rate_hz * 0.001;
        let max_delay = (MAX_DELAY_SAMPLES - 4) as f32;
        match self.alignment {
            ThroughZeroAlignment::ExactReference => raw.clamp(MIN_DELAY_SAMPLES, max_delay),
            ThroughZeroAlignment::NearestSample => {
                round_nearest_non_neg(raw).clamp(MIN_DELAY_SAMPLES, max_delay)
            }
        }
    }

    fn mod_depth_samples(&self) -> f32 {
        let raw = self.mod_depth_ms * self.sample_rate_hz * 0.001;
        raw.clamp(0.0, (MAX_DELAY_SAMPLES - 4) as f32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThroughZeroFrameInfo {
    pub ref_delay_samples: f32,
    pub wet_delay_left_samples: f32,
    pub wet_delay_right_samples: f32,
    pub relative_delay_left_samples: f32,
    pub relative_delay_right_samples: f32,
    pub lfo_left: f32,
    pub lfo_right: f32,
    pub crossing_left: CrossingDirection,
    pub crossing_right: CrossingDirection,
    pub zero_crossings_left: u64,
    pub zero_crossings_right: u64,
}

impl Default for ThroughZeroFrameInfo {
    fn default() -> Self {
        Self {
            ref_delay_samples: 0.0,
            wet_delay_left_samples: 0.0,
            wet_delay_right_samples: 0.0,
            relative_delay_left_samples: 0.0,
            relative_delay_right_samples: 0.0,
            lfo_left: 0.0,
            lfo_right: 0.0,
            crossing_left: CrossingDirection::None,
            crossing_right: CrossingDirection::None,
            zero_crossings_left: 0,
            zero_crossings_right: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct FixedDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
}

impl FixedDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_pos = 0;
    }

    fn write(&mut self, sample: f32) {
        self.buffer[self.write_pos] = flush_denormal(sample);
        self.write_pos = (self.write_pos + 1) % MAX_DELAY_SAMPLES;
    }

    fn read_at(&self, offset: usize) -> f32 {
        let idx =
            (self.write_pos + MAX_DELAY_SAMPLES - (offset % MAX_DELAY_SAMPLES)) % MAX_DELAY_SAMPLES;
        self.buffer[idx]
    }

    fn read_hermite(&self, delay_samples: f32) -> f32 {
        let max_delay = (MAX_DELAY_SAMPLES - 4) as f32;
        let clamped = delay_samples.clamp(MIN_DELAY_SAMPLES, max_delay);
        let base = clamped as usize;
        let frac = clamped - base as f32;
        let y0 = self.read_at(base);
        let y1 = self.read_at(base + 1);
        let y2 = self.read_at(base + 2);
        let y3 = self.read_at(base + 3);
        if frac == 0.0 {
            return y1;
        }
        hermite_interpolate(y0, y1, y2, y3, frac)
    }

    fn read_aligned(&self, delay_samples: f32) -> f32 {
        let max_delay = (MAX_DELAY_SAMPLES - 4) as f32;
        let clamped = delay_samples.clamp(MIN_DELAY_SAMPLES, max_delay);
        let base = clamped as usize;
        let frac = clamped - base as f32;
        let y0 = self.read_at(base + 1);
        let y1 = self.read_at(base + 2);
        let ym1 = self.read_at(base);
        let y2 = self.read_at(base + 3);
        if frac == 0.0 {
            return y0;
        }
        hermite_interpolate(ym1, y0, y1, y2, frac)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct QuadratureLfo {
    phase: f32,
    sample_rate_hz: f32,
    rate_hz: f32,
    stereo_phase_offset: f32,
    waveform: LfoWaveform,
}

impl QuadratureLfo {
    pub fn new(
        sample_rate_hz: f32,
        rate_hz: f32,
        stereo_phase_deg: f32,
        waveform: LfoWaveform,
    ) -> Result<Self, ThroughZeroFlangerError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ThroughZeroFlangerError::InvalidSampleRate);
        }
        if !rate_hz.is_finite() || rate_hz < MIN_LFO_RATE_HZ || rate_hz > MAX_LFO_RATE_HZ {
            return Err(ThroughZeroFlangerError::InvalidLfoRate);
        }
        if !stereo_phase_deg.is_finite() || stereo_phase_deg < 0.0 || stereo_phase_deg > 360.0 {
            return Err(ThroughZeroFlangerError::InvalidStereoPhase);
        }
        Ok(Self {
            phase: 0.0,
            sample_rate_hz,
            rate_hz,
            stereo_phase_offset: stereo_phase_deg / 360.0,
            waveform,
        })
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    pub fn set_phase(&mut self, phase_01: f32) {
        self.phase = wrap_phase_01(phase_01);
    }

    pub fn phase(&self) -> f32 {
        self.phase
    }

    pub fn peek(&self) -> (f32, f32) {
        let left = eval_waveform(self.waveform, self.phase);
        let right = eval_waveform(self.waveform, self.phase + self.stereo_phase_offset);
        (left, right)
    }

    pub fn step(&mut self) -> (f32, f32) {
        let out = self.peek();
        let inc = self.rate_hz / self.sample_rate_hz;
        self.phase = wrap_phase_01(self.phase + inc);
        out
    }

    fn update(
        &mut self,
        sample_rate_hz: f32,
        rate_hz: f32,
        stereo_phase_deg: f32,
        wf: LfoWaveform,
    ) {
        self.sample_rate_hz = sample_rate_hz;
        self.rate_hz = rate_hz;
        self.stereo_phase_offset = stereo_phase_deg / 360.0;
        self.waveform = wf;
    }
}

#[derive(Debug, Clone)]
pub struct ThroughZeroFlanger {
    params: ThroughZeroFlangerParams,
    lfo: QuadratureLfo,
    ref_left: FixedDelayLine,
    ref_right: FixedDelayLine,
    wet_left: FixedDelayLine,
    wet_right: FixedDelayLine,
    damp_left: f32,
    damp_right: f32,
    prev_rel_left: f32,
    prev_rel_right: f32,
    has_prev_rel: bool,
    zero_crossings_left: u64,
    zero_crossings_right: u64,
    last_info: ThroughZeroFrameInfo,
}

impl ThroughZeroFlanger {
    pub fn new(params: ThroughZeroFlangerParams) -> Result<Self, ThroughZeroFlangerError> {
        params.validate()?;
        let lfo = QuadratureLfo::new(
            params.sample_rate_hz,
            params.lfo_rate_hz,
            params.stereo_phase_deg,
            params.lfo_waveform,
        )?;
        Ok(Self {
            params,
            lfo,
            ref_left: FixedDelayLine::new(),
            ref_right: FixedDelayLine::new(),
            wet_left: FixedDelayLine::new(),
            wet_right: FixedDelayLine::new(),
            damp_left: 0.0,
            damp_right: 0.0,
            prev_rel_left: 0.0,
            prev_rel_right: 0.0,
            has_prev_rel: false,
            zero_crossings_left: 0,
            zero_crossings_right: 0,
            last_info: ThroughZeroFrameInfo::default(),
        })
    }

    pub fn params(&self) -> ThroughZeroFlangerParams {
        self.params
    }

    pub fn set_params(
        &mut self,
        params: ThroughZeroFlangerParams,
    ) -> Result<(), ThroughZeroFlangerError> {
        params.validate()?;
        self.params = params;
        self.lfo.update(
            params.sample_rate_hz,
            params.lfo_rate_hz,
            params.stereo_phase_deg,
            params.lfo_waveform,
        );
        Ok(())
    }

    pub fn reset(&mut self) {
        self.lfo.reset();
        self.ref_left.reset();
        self.ref_right.reset();
        self.wet_left.reset();
        self.wet_right.reset();
        self.damp_left = 0.0;
        self.damp_right = 0.0;
        self.prev_rel_left = 0.0;
        self.prev_rel_right = 0.0;
        self.has_prev_rel = false;
        self.zero_crossings_left = 0;
        self.zero_crossings_right = 0;
        self.last_info = ThroughZeroFrameInfo::default();
    }

    pub fn reset_crossing_counters(&mut self) {
        self.zero_crossings_left = 0;
        self.zero_crossings_right = 0;
        self.last_info.zero_crossings_left = 0;
        self.last_info.zero_crossings_right = 0;
    }

    pub fn latency_samples(&self) -> usize {
        round_nearest_non_neg(self.params.reference_delay_samples()) as usize
    }

    pub fn last_frame_info(&self) -> ThroughZeroFrameInfo {
        self.last_info
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = if left.is_finite() { left } else { 0.0 };
        let in_r = if right.is_finite() { right } else { 0.0 };
        self.process_sanitized(in_l, in_r)
    }

    pub fn process_sample_checked(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), ThroughZeroFlangerError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(ThroughZeroFlangerError::NonFiniteInput);
        }
        Ok(self.process_sanitized(left, right))
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ThroughZeroFlangerError> {
        if left.len() != right.len() {
            return Err(ThroughZeroFlangerError::InvalidChannelLayout);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_checked(*l, *r)?;
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    fn process_sanitized(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let (lfo_l, lfo_r) = self.lfo.step();
        let ref_delay = self.params.reference_delay_samples();
        let depth = self.params.mod_depth_samples();
        let max_delay = (MAX_DELAY_SAMPLES - 4) as f32;
        let wet_delay_l = (ref_delay + lfo_l * depth).clamp(MIN_DELAY_SAMPLES, max_delay);
        let wet_delay_r = (ref_delay + lfo_r * depth).clamp(MIN_DELAY_SAMPLES, max_delay);
        let rel_l = wet_delay_l - ref_delay;
        let rel_r = wet_delay_r - ref_delay;

        let (cross_l, cross_r) = if self.has_prev_rel {
            (
                detect_crossing(self.prev_rel_left, rel_l),
                detect_crossing(self.prev_rel_right, rel_r),
            )
        } else {
            (CrossingDirection::None, CrossingDirection::None)
        };
        if cross_l != CrossingDirection::None {
            self.zero_crossings_left = self.zero_crossings_left.saturating_add(1);
        }
        if cross_r != CrossingDirection::None {
            self.zero_crossings_right = self.zero_crossings_right.saturating_add(1);
        }
        self.prev_rel_left = rel_l;
        self.prev_rel_right = rel_r;
        self.has_prev_rel = true;

        let fb_gain = self.params.effective_feedback_gain();
        let damp_coeff = 1.0 - self.params.feedback_damp;
        let wet_mix = self.params.wet_mix;
        let dry_mix = 1.0 - wet_mix;
        let wet_sign = if self.params.through_zero_invert_wet {
            -1.0
        } else {
            1.0
        };

        self.ref_left.write(in_l);
        self.ref_right.write(in_r);

        let fb_in_l = if fb_gain == 0.0 {
            in_l
        } else {
            soft_clip_rational(in_l + fb_gain * self.damp_left)
        };
        let fb_in_r = if fb_gain == 0.0 {
            in_r
        } else {
            soft_clip_rational(in_r + fb_gain * self.damp_right)
        };
        self.wet_left.write(fb_in_l);
        self.wet_right.write(fb_in_r);

        let ref_out_l = self.ref_left.read_aligned(ref_delay);
        let ref_out_r = self.ref_right.read_aligned(ref_delay);
        let wet_raw_l = self.wet_left.read_aligned(wet_delay_l);
        let wet_raw_r = self.wet_right.read_aligned(wet_delay_r);

        self.damp_left = flush_denormal(self.damp_left + damp_coeff * (wet_raw_l - self.damp_left));
        self.damp_right =
            flush_denormal(self.damp_right + damp_coeff * (wet_raw_r - self.damp_right));

        let out_l = flush_denormal(ref_out_l * dry_mix + wet_raw_l * wet_sign * wet_mix);
        let out_r = flush_denormal(ref_out_r * dry_mix + wet_raw_r * wet_sign * wet_mix);

        self.last_info = ThroughZeroFrameInfo {
            ref_delay_samples: ref_delay,
            wet_delay_left_samples: wet_delay_l,
            wet_delay_right_samples: wet_delay_r,
            relative_delay_left_samples: rel_l,
            relative_delay_right_samples: rel_r,
            lfo_left: lfo_l,
            lfo_right: lfo_r,
            crossing_left: cross_l,
            crossing_right: cross_r,
            zero_crossings_left: self.zero_crossings_left,
            zero_crossings_right: self.zero_crossings_right,
        };

        (out_l, out_r)
    }

    pub fn read_probe_hermite_left(&self, delay_samples: f32) -> f32 {
        self.wet_left.read_hermite(delay_samples)
    }
}

fn detect_crossing(prev: f32, curr: f32) -> CrossingDirection {
    if prev > 0.0 && curr <= 0.0 {
        CrossingDirection::PositiveToNegative
    } else if prev < 0.0 && curr >= 0.0 {
        CrossingDirection::NegativeToPositive
    } else {
        CrossingDirection::None
    }
}

fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_GUARD {
        0.0
    } else {
        x
    }
}

fn round_nearest_non_neg(x: f32) -> f32 {
    if x <= 0.0 {
        0.0
    } else {
        (x + 0.5) as usize as f32
    }
}

fn wrap_phase_01(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase - (phase as i32 as f32);
    if wrapped < 0.0 {
        wrapped + 1.0
    } else if wrapped >= 1.0 {
        wrapped - 1.0
    } else {
        wrapped
    }
}

fn fast_sin_norm(phase_01: f32) -> f32 {
    let p = wrap_phase_01(phase_01);
    let x = if p <= 0.25 {
        p * 2.0 * PI
    } else if p <= 0.75 {
        (0.5 - p) * 2.0 * PI
    } else {
        (p - 1.0) * 2.0 * PI
    };
    let x2 = x * x;
    let c3 = -1.0 / 6.0;
    let c5 = 1.0 / 120.0;
    let c7 = -1.0 / 5040.0;
    let c9 = 1.0 / 362_880.0;
    x * (1.0 + x2 * (c3 + x2 * (c5 + x2 * (c7 + x2 * c9))))
}

fn fast_cos_norm(phase_01: f32) -> f32 {
    fast_sin_norm(phase_01 + 0.25)
}

fn triangle_norm(phase_01: f32) -> f32 {
    let p = wrap_phase_01(phase_01);
    if p < 0.25 {
        p * 4.0
    } else if p < 0.75 {
        2.0 - p * 4.0
    } else {
        p * 4.0 - 4.0
    }
}

fn eval_waveform(waveform: LfoWaveform, phase_01: f32) -> f32 {
    match waveform {
        LfoWaveform::Sine => fast_sin_norm(phase_01),
        LfoWaveform::Triangle => triangle_norm(phase_01),
        LfoWaveform::Cosine => fast_cos_norm(phase_01),
    }
}

fn soft_clip_rational(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let abs_x = x.abs();
    if abs_x <= 0.5 {
        x
    } else {
        let clamped = x.clamp(-6.0, 6.0);
        let x2 = clamped * clamped;
        (clamped * (27.0 + x2) / (27.0 + 9.0 * x2)).clamp(-1.0, 1.0)
    }
}

fn hermite_interpolate(y0: f32, y1: f32, y2: f32, y3: f32, frac: f32) -> f32 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}

#[cfg(test)]
mod tests;
