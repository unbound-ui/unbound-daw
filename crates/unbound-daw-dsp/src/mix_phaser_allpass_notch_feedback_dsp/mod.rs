#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_ALLPASS_STAGES: usize = 12;
const MIN_STAGE_COUNT: usize = 2;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_POLE_HZ: f32 = 20.0;
const MAX_NYQUIST_RATIO: f32 = 0.45;
const MIN_LFO_RATE_HZ: f32 = 0.01;
const MAX_LFO_RATE_HZ: f32 = 20.0;
const MAX_FEEDBACK_ABS: f32 = 0.96;
const MAX_POLE_COEFF_ABS: f32 = 0.9999;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const DC_BLOCKER_POLE: f32 = 0.995;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN2_F64: f64 = core::f64::consts::LN_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaserError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidPoleFrequencyRange,
    InvalidLfoRate,
    InvalidDepth,
    InvalidFeedback,
    InvalidMix,
    InvalidPhaseOffset,
    BufferLengthMismatch,
}

impl PhaserError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => {
                "采样率超出有效范围，必须为有限值且位于 8000 Hz 至 384000 Hz 之间"
            }
            Self::InvalidStageCount => "全通滤波器级数无效，必须为 2 至 12 之间的偶数",
            Self::InvalidPoleFrequencyRange => {
                "极点频率范围无效，下限与上限必须为有限正值且满足下限低于上限及奈奎斯特安全边界"
            }
            Self::InvalidLfoRate => "LFO 调制频率无效，必须为有限值且位于 0.01 Hz 至 20 Hz 之间",
            Self::InvalidDepth => "调制深度无效，必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidFeedback => "反馈系数无效，必须为有限值且绝对值不超过 0.96",
            Self::InvalidMix => "干湿比参数无效，必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidPhaseOffset => {
                "立体声相位偏移无效，必须为有限值且位于 0.0 至 1.0 周期之间"
            }
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for PhaserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for PhaserError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaserConfig {
    pub sample_rate_hz: f32,
    pub stage_count: usize,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub lfo_rate_hz: f32,
    pub depth: f32,
    pub feedback: f32,
    pub mix: f32,
    pub stereo_phase_offset: f32,
    pub feedback_soft_clip: bool,
    pub feedback_dc_block: bool,
}

impl Default for PhaserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            stage_count: 4,
            min_freq_hz: 220.0,
            max_freq_hz: 3_200.0,
            lfo_rate_hz: 0.45,
            depth: 0.85,
            feedback: 0.55,
            mix: 0.5,
            stereo_phase_offset: 0.25,
            feedback_soft_clip: true,
            feedback_dc_block: true,
        }
    }
}

impl PhaserConfig {
    pub fn validate(&self) -> Result<(), PhaserError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(PhaserError::InvalidSampleRate);
        }
        if self.stage_count < MIN_STAGE_COUNT
            || self.stage_count > MAX_ALLPASS_STAGES
            || !self.stage_count.is_multiple_of(2)
        {
            return Err(PhaserError::InvalidStageCount);
        }
        let nyquist_limit = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        if !self.min_freq_hz.is_finite()
            || !self.max_freq_hz.is_finite()
            || self.min_freq_hz <= 0.0
            || self.max_freq_hz <= 0.0
            || self.min_freq_hz >= self.max_freq_hz
            || self.min_freq_hz >= nyquist_limit
        {
            return Err(PhaserError::InvalidPoleFrequencyRange);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < MIN_LFO_RATE_HZ
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(PhaserError::InvalidLfoRate);
        }
        if !self.depth.is_finite() || self.depth < 0.0 || self.depth > 1.0 {
            return Err(PhaserError::InvalidDepth);
        }
        if !self.feedback.is_finite() || self.feedback.abs() > MAX_FEEDBACK_ABS {
            return Err(PhaserError::InvalidFeedback);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(PhaserError::InvalidMix);
        }
        if !self.stereo_phase_offset.is_finite()
            || self.stereo_phase_offset < 0.0
            || self.stereo_phase_offset > 1.0
        {
            return Err(PhaserError::InvalidPhaseOffset);
        }
        Ok(())
    }

    pub fn clamped_pole_bounds(&self) -> Result<(f32, f32), PhaserError> {
        self.validate()?;
        let nyquist_limit = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        let lo = clamp_f32(self.min_freq_hz, MIN_POLE_HZ, nyquist_limit - 1.0);
        let hi = clamp_f32(self.max_freq_hz, lo + 1.0, nyquist_limit);
        Ok((lo, hi))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PhaserTelemetry {
    pub left_pole_hz: f32,
    pub right_pole_hz: f32,
    pub left_coeff_a: f32,
    pub right_coeff_a: f32,
    pub left_feedback_sample: f32,
    pub right_feedback_sample: f32,
    pub lfo_in_phase: f32,
    pub lfo_quadrature: f32,
    pub left_clamped_events: u64,
    pub right_clamped_events: u64,
    pub feedback_clipped_events: u64,
    pub notch_count: usize,
}

#[derive(Debug, Clone, Copy, Default)]
struct FirstOrderAllpass {
    state: f32,
    coeff_a: f32,
}

impl FirstOrderAllpass {
    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn set_coeff(&mut self, coeff_a: f32) {
        self.coeff_a = clamp_f32(coeff_a, -MAX_POLE_COEFF_ABS, MAX_POLE_COEFF_ABS);
    }

    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        let y = sanitize_sample(-self.coeff_a * x + self.state);
        self.state = sanitize_sample(x + self.coeff_a * y);
        y
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct DcBlocker {
    prev_in: f32,
    prev_out: f32,
}

impl DcBlocker {
    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        let y = sanitize_sample(x - self.prev_in + DC_BLOCKER_POLE * self.prev_out);
        self.prev_in = x;
        self.prev_out = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct QuadratureLfo {
    phase: f64,
    phase_inc: f64,
}

impl QuadratureLfo {
    fn new(rate_hz: f32, sample_rate_hz: f32) -> Self {
        Self {
            phase: 0.0,
            phase_inc: (rate_hz as f64) / (sample_rate_hz as f64),
        }
    }

    fn set_rate(&mut self, rate_hz: f32, sample_rate_hz: f32) {
        self.phase_inc = (rate_hz as f64) / (sample_rate_hz as f64);
    }

    fn reset(&mut self) {
        self.phase = 0.0;
    }

    fn current_pair(&self) -> (f32, f32) {
        let s = sin_turns_f64(self.phase) as f32;
        let c = cos_turns_f64(self.phase) as f32;
        (s, c)
    }

    fn sample_with_offset(&self, offset_turns: f64) -> f32 {
        sin_turns_f64(wrap_phase_01(self.phase + offset_turns)) as f32
    }

    fn advance(&mut self) {
        self.phase = wrap_phase_01(self.phase + self.phase_inc);
    }
}

#[derive(Debug, Clone, Copy)]
struct PhaserChannelState {
    stages: [FirstOrderAllpass; MAX_ALLPASS_STAGES],
    feedback_sample: f32,
    dc_blocker: DcBlocker,
    last_pole_hz: f32,
    last_coeff_a: f32,
    clamped_events: u64,
}

impl PhaserChannelState {
    fn new(initial_pole_hz: f32, sample_rate_hz: f32) -> Self {
        let coeff_a = compute_allpass_coeff(initial_pole_hz, sample_rate_hz);
        let mut stages = [FirstOrderAllpass::default(); MAX_ALLPASS_STAGES];
        for stage in &mut stages {
            stage.set_coeff(coeff_a);
        }
        Self {
            stages,
            feedback_sample: 0.0,
            dc_blocker: DcBlocker::default(),
            last_pole_hz: initial_pole_hz,
            last_coeff_a: coeff_a,
            clamped_events: 0,
        }
    }

    fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
        self.feedback_sample = 0.0;
        self.dc_blocker.reset();
        self.clamped_events = 0;
    }

    fn process_sample(
        &mut self,
        input: f32,
        pole_hz: f32,
        config: &PhaserConfig,
        feedback_clipped_events: &mut u64,
    ) -> f32 {
        let coeff_a = compute_allpass_coeff(pole_hz, config.sample_rate_hz);
        self.last_pole_hz = pole_hz;
        self.last_coeff_a = coeff_a;

        let dry = sanitize_sample(input);
        let summed = sanitize_sample(dry + self.feedback_sample);

        let mut wet = summed;
        for stage in self.stages.iter_mut().take(config.stage_count) {
            stage.set_coeff(coeff_a);
            wet = stage.process(wet);
        }

        let mut fb_next = sanitize_sample(wet * config.feedback);
        if config.feedback_dc_block {
            fb_next = self.dc_blocker.process(fb_next);
        }
        if config.feedback_soft_clip {
            if fb_next.abs() > 0.99 {
                *feedback_clipped_events = feedback_clipped_events.saturating_add(1);
            }
            fb_next = soft_clip_tanh_approx(fb_next);
        } else {
            let limited = clamp_f32(fb_next, -1.0, 1.0);
            if limited != fb_next {
                *feedback_clipped_events = feedback_clipped_events.saturating_add(1);
            }
            fb_next = limited;
        }
        self.feedback_sample = sanitize_sample(fb_next);

        let mix = config.mix;
        sanitize_sample(dry * (1.0 - mix) + wet * mix)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PhaserProcessor {
    config: PhaserConfig,
    lfo: QuadratureLfo,
    left: PhaserChannelState,
    right: PhaserChannelState,
    pole_lo_hz: f32,
    pole_hi_hz: f32,
    log_pole_lo: f64,
    log_pole_span: f64,
    feedback_clipped_events: u64,
}

impl PhaserProcessor {
    pub fn new(config: PhaserConfig) -> Result<Self, PhaserError> {
        let (pole_lo_hz, pole_hi_hz) = config.clamped_pole_bounds()?;
        let log_pole_lo = ln_f64(pole_lo_hz as f64);
        let log_pole_span = ln_f64(pole_hi_hz as f64) - log_pole_lo;
        let center_hz = exp_f64(log_pole_lo + 0.5 * log_pole_span) as f32;
        Ok(Self {
            lfo: QuadratureLfo::new(config.lfo_rate_hz, config.sample_rate_hz),
            left: PhaserChannelState::new(center_hz, config.sample_rate_hz),
            right: PhaserChannelState::new(center_hz, config.sample_rate_hz),
            config,
            pole_lo_hz,
            pole_hi_hz,
            log_pole_lo,
            log_pole_span,
            feedback_clipped_events: 0,
        })
    }

    pub fn config(&self) -> PhaserConfig {
        self.config
    }

    pub fn set_config(&mut self, config: PhaserConfig) -> Result<(), PhaserError> {
        let (pole_lo_hz, pole_hi_hz) = config.clamped_pole_bounds()?;
        self.config = config;
        self.pole_lo_hz = pole_lo_hz;
        self.pole_hi_hz = pole_hi_hz;
        self.log_pole_lo = ln_f64(pole_lo_hz as f64);
        self.log_pole_span = ln_f64(pole_hi_hz as f64) - self.log_pole_lo;
        self.lfo.set_rate(config.lfo_rate_hz, config.sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.lfo.reset();
        self.left.reset();
        self.right.reset();
        self.feedback_clipped_events = 0;
    }

    pub fn notch_count(&self) -> usize {
        self.config.stage_count / 2
    }

    pub fn pole_frequency_hz_from_lfo(&self, lfo_bipolar: f32) -> (f32, bool) {
        let raw_bipolar = if lfo_bipolar.is_finite() {
            lfo_bipolar
        } else {
            0.0
        };
        let modulated = raw_bipolar * self.config.depth;
        let normalized_raw = 0.5 + 0.5 * modulated;
        let normalized = clamp_f32(normalized_raw, 0.0, 1.0);
        let mapped = exp_f64(self.log_pole_lo + (normalized as f64) * self.log_pole_span) as f32;
        let nyquist_limit = self.config.sample_rate_hz * MAX_NYQUIST_RATIO;
        let upper = if self.pole_hi_hz < nyquist_limit {
            self.pole_hi_hz
        } else {
            nyquist_limit
        };
        let lower = if self.pole_lo_hz > MIN_POLE_HZ {
            self.pole_lo_hz
        } else {
            MIN_POLE_HZ
        };
        let clamped = clamp_f32(mapped, lower, upper);
        let was_clamped = normalized != normalized_raw
            || (clamped - mapped).abs() > 1.0e-5
            || !lfo_bipolar.is_finite();
        (clamped, was_clamped)
    }

    pub fn process_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let (lfo_i, _lfo_q) = self.lfo.current_pair();
        let lfo_r = self
            .lfo
            .sample_with_offset(self.config.stereo_phase_offset as f64);

        let (pole_l, clamped_l) = self.pole_frequency_hz_from_lfo(lfo_i);
        let (pole_r, clamped_r) = self.pole_frequency_hz_from_lfo(lfo_r);
        if clamped_l {
            self.left.clamped_events = self.left.clamped_events.saturating_add(1);
        }
        if clamped_r {
            self.right.clamped_events = self.right.clamped_events.saturating_add(1);
        }

        let left_out = self.left.process_sample(
            left_in,
            pole_l,
            &self.config,
            &mut self.feedback_clipped_events,
        );
        let right_out = self.right.process_sample(
            right_in,
            pole_r,
            &self.config,
            &mut self.feedback_clipped_events,
        );

        self.lfo.advance();
        (left_out, right_out)
    }

    pub fn process_mono(&mut self, sample: f32) -> f32 {
        let (out_l, _out_r) = self.process_frame(sample, sample);
        out_l
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PhaserError> {
        if left.len() != right.len() {
            return Err(PhaserError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_mono(*sample);
        }
    }

    pub fn telemetry(&self) -> PhaserTelemetry {
        let (lfo_i, lfo_q) = self.lfo.current_pair();
        PhaserTelemetry {
            left_pole_hz: self.left.last_pole_hz,
            right_pole_hz: self.right.last_pole_hz,
            left_coeff_a: self.left.last_coeff_a,
            right_coeff_a: self.right.last_coeff_a,
            left_feedback_sample: self.left.feedback_sample,
            right_feedback_sample: self.right.feedback_sample,
            lfo_in_phase: lfo_i,
            lfo_quadrature: lfo_q,
            left_clamped_events: self.left.clamped_events,
            right_clamped_events: self.right.clamped_events,
            feedback_clipped_events: self.feedback_clipped_events,
            notch_count: self.notch_count(),
        }
    }

    pub fn estimate_magnitude_response(&self, freq_hz: f32, pole_hz: f32) -> f32 {
        let nyquist_limit = self.config.sample_rate_hz * MAX_NYQUIST_RATIO;
        let clamped_pole = clamp_f32(pole_hz, MIN_POLE_HZ, nyquist_limit);
        let a = compute_allpass_coeff(clamped_pole, self.config.sample_rate_hz) as f64;
        let omega = TAU_F64 * (clamp_f32(freq_hz, 0.0, self.config.sample_rate_hz * 0.5) as f64)
            / (self.config.sample_rate_hz as f64);
        let turns = omega / TAU_F64;
        let cos_w = cos_turns_f64(turns);
        let sin_w = sin_turns_f64(turns);

        let num_re = -a + cos_w;
        let num_im = -sin_w;
        let den_re = 1.0 - a * cos_w;
        let den_im = a * sin_w;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        let ap_re = (num_re * den_re + num_im * den_im) / den_mag_sq;
        let ap_im = (num_im * den_re - num_re * den_im) / den_mag_sq;

        let mut h_re = 1.0;
        let mut h_im = 0.0;
        for _ in 0..self.config.stage_count {
            let next_re = h_re * ap_re - h_im * ap_im;
            let next_im = h_re * ap_im + h_im * ap_re;
            h_re = next_re;
            h_im = next_im;
        }

        let g = self.config.feedback as f64;
        let fb_den_re = 1.0 - g * h_re;
        let fb_den_im = -g * h_im;
        let fb_den_sq = fb_den_re * fb_den_re + fb_den_im * fb_den_im;
        let wet_re = (h_re * fb_den_re + h_im * fb_den_im) / fb_den_sq;
        let wet_im = (h_im * fb_den_re - h_re * fb_den_im) / fb_den_sq;

        let mix = self.config.mix as f64;
        let total_re = (1.0 - mix) + mix * wet_re;
        let total_im = mix * wet_im;
        sqrt_f64(total_re * total_re + total_im * total_im) as f32
    }
}

fn clamp_f32(value: f32, lo: f32, hi: f32) -> f32 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

fn sanitize_sample(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn wrap_phase_01(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let frac = phase - floor_f64(phase);
    if frac >= 1.0 || frac < 0.0 { 0.0 } else { frac }
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    if (i as f64) > x {
        (i - 1) as f64
    } else {
        i as f64
    }
}

fn sin_poly_quarter_pi(x: f64) -> f64 {
    let x2 = x * x;
    x * (1.0
        + x2 * (-1.0 / 6.0
            + x2 * (1.0 / 120.0
                + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))))
}

fn cos_poly_quarter_pi(x: f64) -> f64 {
    let x2 = x * x;
    1.0 + x2
        * (-0.5
            + x2 * (1.0 / 24.0 + x2 * (-1.0 / 720.0 + x2 * (1.0 / 40_320.0 - x2 / 3_628_800.0))))
}

fn sin_turns_f64(turns: f64) -> f64 {
    let u = wrap_phase_01(turns);
    let octant = (u * 8.0) as usize;
    let rem_turns = u - (octant as f64) * 0.125;
    let angle = rem_turns * TAU_F64;
    let quarter = PI_F64 * 0.25;
    match octant {
        0 => sin_poly_quarter_pi(angle),
        1 => cos_poly_quarter_pi(quarter - angle),
        2 => cos_poly_quarter_pi(angle),
        3 => sin_poly_quarter_pi(quarter - angle),
        4 => -sin_poly_quarter_pi(angle),
        5 => -cos_poly_quarter_pi(quarter - angle),
        6 => -cos_poly_quarter_pi(angle),
        _ => -sin_poly_quarter_pi(quarter - angle),
    }
}

fn cos_turns_f64(turns: f64) -> f64 {
    sin_turns_f64(turns + 0.25)
}

fn tan_half_nyquist_f64(angle_rad: f64) -> f64 {
    let safe_angle = if angle_rad < 1.0e-5 {
        1.0e-5
    } else if angle_rad > 0.45 * PI_F64 {
        0.45 * PI_F64
    } else {
        angle_rad
    };
    let turns = safe_angle / TAU_F64;
    let s = sin_turns_f64(turns);
    let c = cos_turns_f64(turns);
    if c.abs() < 1.0e-6 { s / 1.0e-6 } else { s / c }
}

fn compute_allpass_coeff(pole_hz: f32, sample_rate_hz: f32) -> f32 {
    let nyquist_limit = sample_rate_hz * MAX_NYQUIST_RATIO;
    let safe_pole = clamp_f32(pole_hz, MIN_POLE_HZ, nyquist_limit);
    let angle = PI_F64 * (safe_pole as f64) / (sample_rate_hz as f64);
    let t = tan_half_nyquist_f64(angle);
    let a = ((1.0 - t) / (1.0 + t)) as f32;
    clamp_f32(a, -MAX_POLE_COEFF_ABS, MAX_POLE_COEFF_ABS)
}

fn soft_clip_tanh_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 3.0 {
        return 1.0;
    }
    if x < -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 1.0;
    }
    let clamped = if x < -50.0 {
        -50.0
    } else if x > 50.0 {
        50.0
    } else {
        x
    };
    let k = floor_f64(clamped / LN2_F64 + 0.5) as i32;
    let r = clamped - (k as f64) * LN2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1.0;
    for _ in 0..14 {
        term *= r / n;
        sum += term;
        n += 1.0;
    }
    let mut scale = 1.0;
    let steps = if k >= 0 { k } else { -k };
    for _ in 0..steps {
        if k >= 0 {
            scale *= 2.0;
        } else {
            scale *= 0.5;
        }
    }
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut v = x;
    let mut k = 0i32;
    while v >= 2.0 {
        v *= 0.5;
        k += 1;
    }
    while v < 1.0 {
        v *= 2.0;
        k -= 1;
    }
    let t = (v - 1.0) / (v + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = t;
    for i in 1..14 {
        power *= t2;
        sum += power / ((2 * i + 1) as f64);
    }
    2.0 * sum + (k as f64) * LN2_F64
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    for _ in 0..16 {
        guess = 0.5 * (guess + x / guess);
    }
    guess
}

#[cfg(test)]
mod tests;
