#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_DELAY_SAMPLES: usize = 4096;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_BASE_DELAY_MS: f64 = 0.1;
const MAX_BASE_DELAY_MS: f64 = 20.0;
const MAX_DEPTH_MS: f64 = 20.0;
const MIN_LFO_RATE_HZ: f64 = 0.01;
const MAX_LFO_RATE_HZ: f64 = 20.0;
const MAX_ABS_FEEDBACK: f64 = 0.98;
const MIN_DAMPING_HZ: f64 = 200.0;
const MAX_ABS_DRY_GAIN: f64 = 2.0;
const MAX_DRIVE: f64 = 12.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const DC_BLOCK_R: f64 = 0.995;
const GUARD_SAMPLES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpMode {
    Linear,
    Lagrange3,
    Hermite4,
    Allpass1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombPolarity {
    Positive,
    Negative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedbackMode {
    Off,
    FeedforwardOnly,
    FeedbackWithDamping,
    CrossCouple,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    LogSine,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlangerConfig {
    pub sample_rate_hz: f64,
    pub base_delay_ms: f64,
    pub depth_ms: f64,
    pub lfo_rate_hz: f64,
    pub stereo_phase_deg: f64,
    pub feedback: f64,
    pub damping_hz: f64,
    pub wet_mix: f64,
    pub dry_gain: f64,
    pub drive: f64,
    pub interp_mode: InterpMode,
    pub polarity: CombPolarity,
    pub feedback_mode: FeedbackMode,
    pub lfo_waveform: LfoWaveform,
    pub manual_offset_norm: f64,
}

impl Default for FlangerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            base_delay_ms: 4.0,
            depth_ms: 3.0,
            lfo_rate_hz: 0.35,
            stereo_phase_deg: 90.0,
            feedback: 0.55,
            damping_hz: 6000.0,
            wet_mix: 0.5,
            dry_gain: 1.0,
            drive: 1.0,
            interp_mode: InterpMode::Hermite4,
            polarity: CombPolarity::Positive,
            feedback_mode: FeedbackMode::FeedbackWithDamping,
            lfo_waveform: LfoWaveform::Sine,
            manual_offset_norm: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlangerError {
    InvalidSampleRate,
    InvalidBaseDelay,
    InvalidDepth,
    DelayBufferOverflow,
    InvalidLfoRate,
    InvalidStereoPhase,
    InvalidFeedback,
    InvalidDampingFreq,
    InvalidWetMix,
    InvalidDryGain,
    InvalidDrive,
    InvalidManualOffset,
    ChannelLengthMismatch,
}

impl fmt::Display for FlangerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 Hz 之间且为有限值",
            Self::InvalidBaseDelay => "基准延迟无效，必须在 0.1 至 20.0 ms 之间且为有限值",
            Self::InvalidDepth => "调制深度无效，必须在 0.0 至 20.0 ms 之间且为有限值",
            Self::DelayBufferOverflow => "基准延迟与调制深度之和超出环形延迟缓冲容量",
            Self::InvalidLfoRate => "低频振荡器速率无效，必须在 0.01 至 20.0 Hz 之间且为有限值",
            Self::InvalidStereoPhase => "立体声相位偏移无效，必须在 0.0 至 360.0 度之间且为有限值",
            Self::InvalidFeedback => "反馈系数无效，必须在 -0.98 至 0.98 之间且为有限值",
            Self::InvalidDampingFreq => "阻尼截止频率无效，必须介于 200 Hz 与奈奎斯特上限之间",
            Self::InvalidWetMix => "湿声混合比例无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidDryGain => "干声增益无效，必须在 -2.0 至 2.0 之间且为有限值",
            Self::InvalidDrive => "反馈饱和驱动无效，必须在 0.0 至 12.0 之间且为有限值",
            Self::InvalidManualOffset => "手动偏移量无效，必须在 -1.0 至 1.0 之间且为有限值",
            Self::ChannelLengthMismatch => "左右声道输入缓冲长度不一致",
        };
        f.write_str(msg)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlangerDiagnostics {
    pub peak_output: f64,
    pub thru_zero_crossings: u64,
    pub feedback_clamp_count: u64,
    pub rel_delay_left_samples: f64,
    pub rel_delay_right_samples: f64,
    pub max_delay_capacity: usize,
}

#[derive(Clone, Copy, Debug)]
struct DelayLine {
    buf: [f64; MAX_DELAY_SAMPLES],
    write_pos: usize,
    allpass_prev_x: f64,
    allpass_prev_y: f64,
}

impl DelayLine {
    fn new() -> Self {
        Self {
            buf: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
            allpass_prev_x: 0.0,
            allpass_prev_y: 0.0,
        }
    }

    fn reset(&mut self) {
        self.buf = [0.0; MAX_DELAY_SAMPLES];
        self.write_pos = 0;
        self.allpass_prev_x = 0.0;
        self.allpass_prev_y = 0.0;
    }

    fn write(&mut self, sample: f64) {
        self.buf[self.write_pos] = flush_denormal(sanitize_sample(sample));
        self.write_pos = (self.write_pos + 1) & DELAY_MASK;
    }

    fn read_at_offset(&self, offset: usize) -> f64 {
        let idx = (self.write_pos + MAX_DELAY_SAMPLES - 1 - (offset & DELAY_MASK)) & DELAY_MASK;
        self.buf[idx]
    }

    fn read_fractional(&mut self, delay_samples: f64, mode: InterpMode) -> f64 {
        let min_d = GUARD_SAMPLES as f64;
        let max_d = (MAX_DELAY_SAMPLES - GUARD_SAMPLES - 2) as f64;
        let clamped = clamp_f64(delay_samples, min_d, max_d);
        let int_part = floor_f64(clamped);
        let mu = clamped - int_part;
        let base = int_part as usize;

        match mode {
            InterpMode::Linear => {
                let y0 = self.read_at_offset(base);
                let y1 = self.read_at_offset(base + 1);
                y0 + mu * (y1 - y0)
            }
            InterpMode::Lagrange3 => {
                let ym1 = self.read_at_offset(base - 1);
                let y0 = self.read_at_offset(base);
                let y1 = self.read_at_offset(base + 1);
                let y2 = self.read_at_offset(base + 2);
                lagrange_cubic(ym1, y0, y1, y2, mu)
            }
            InterpMode::Hermite4 => {
                let ym1 = self.read_at_offset(base - 1);
                let y0 = self.read_at_offset(base);
                let y1 = self.read_at_offset(base + 1);
                let y2 = self.read_at_offset(base + 2);
                hermite_cubic(ym1, y0, y1, y2, mu)
            }
            InterpMode::Allpass1 => {
                let x = self.read_at_offset(base);
                let a = (1.0 - mu) / (1.0 + mu + 1.0e-12);
                let y = flush_denormal(a * x + self.allpass_prev_x - a * self.allpass_prev_y);
                self.allpass_prev_x = x;
                self.allpass_prev_y = y;
                y
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleLowpass {
    coeff: f64,
    state: f64,
}

impl OnePoleLowpass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let coeff = exp_approx(-TAU * cutoff_hz / sample_rate_hz);
        Self { coeff, state: 0.0 }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.coeff = exp_approx(-TAU * cutoff_hz / sample_rate_hz);
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let y = (1.0 - self.coeff) * input + self.coeff * self.state;
        self.state = flush_denormal(y);
        self.state
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    prev_x: f64,
    prev_y: f64,
}

impl DcBlocker {
    fn new() -> Self {
        Self {
            prev_x: 0.0,
            prev_y: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = flush_denormal(x - self.prev_x + DC_BLOCK_R * self.prev_y);
        self.prev_x = x;
        self.prev_y = y;
        y
    }
}

#[derive(Clone, Debug)]
pub struct ThruZeroCombFlanger {
    config: FlangerConfig,
    base_delay_samples: f64,
    anchor_delay_samples: usize,
    depth_samples: f64,
    phase_inc: f64,
    lfo_phase: f64,
    delay_l: DelayLine,
    delay_r: DelayLine,
    fb_l: f64,
    fb_r: f64,
    damp_l: OnePoleLowpass,
    damp_r: OnePoleLowpass,
    dc_l: DcBlocker,
    dc_r: DcBlocker,
    prev_rel_sign_l: i8,
    prev_rel_sign_r: i8,
    rel_delay_l: f64,
    rel_delay_r: f64,
    peak_output: f64,
    thru_zero_crossings: u64,
    feedback_clamp_count: u64,
}

impl ThruZeroCombFlanger {
    pub fn new(config: FlangerConfig) -> Result<Self, FlangerError> {
        validate_config(&config)?;
        let base_delay_samples = ms_to_samples(config.base_delay_ms, config.sample_rate_hz);
        let anchor_delay_samples = round_nearest_usize(base_delay_samples);
        let depth_samples = ms_to_samples(config.depth_ms, config.sample_rate_hz);
        let phase_inc = config.lfo_rate_hz / config.sample_rate_hz;
        Ok(Self {
            config,
            base_delay_samples,
            anchor_delay_samples,
            depth_samples,
            phase_inc,
            lfo_phase: 0.0,
            delay_l: DelayLine::new(),
            delay_r: DelayLine::new(),
            fb_l: 0.0,
            fb_r: 0.0,
            damp_l: OnePoleLowpass::new(config.damping_hz, config.sample_rate_hz),
            damp_r: OnePoleLowpass::new(config.damping_hz, config.sample_rate_hz),
            dc_l: DcBlocker::new(),
            dc_r: DcBlocker::new(),
            prev_rel_sign_l: 0,
            prev_rel_sign_r: 0,
            rel_delay_l: 0.0,
            rel_delay_r: 0.0,
            peak_output: 0.0,
            thru_zero_crossings: 0,
            feedback_clamp_count: 0,
        })
    }

    pub fn set_config(&mut self, config: FlangerConfig) -> Result<(), FlangerError> {
        validate_config(&config)?;
        self.config = config;
        self.base_delay_samples = ms_to_samples(config.base_delay_ms, config.sample_rate_hz);
        self.anchor_delay_samples = round_nearest_usize(self.base_delay_samples);
        self.depth_samples = ms_to_samples(config.depth_ms, config.sample_rate_hz);
        self.phase_inc = config.lfo_rate_hz / config.sample_rate_hz;
        self.damp_l
            .set_cutoff(config.damping_hz, config.sample_rate_hz);
        self.damp_r
            .set_cutoff(config.damping_hz, config.sample_rate_hz);
        Ok(())
    }

    pub fn config(&self) -> FlangerConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.lfo_phase = 0.0;
        self.delay_l.reset();
        self.delay_r.reset();
        self.fb_l = 0.0;
        self.fb_r = 0.0;
        self.damp_l.reset();
        self.damp_r.reset();
        self.dc_l.reset();
        self.dc_r.reset();
        self.prev_rel_sign_l = 0;
        self.prev_rel_sign_r = 0;
        self.rel_delay_l = 0.0;
        self.rel_delay_r = 0.0;
        self.peak_output = 0.0;
        self.thru_zero_crossings = 0;
        self.feedback_clamp_count = 0;
    }

    pub fn latency_samples(&self) -> usize {
        self.anchor_delay_samples
    }

    pub fn current_delay_samples(&self) -> (f64, f64) {
        (self.rel_delay_l, self.rel_delay_r)
    }

    pub fn current_lfo_phase(&self) -> (f64, f64) {
        let right = wrap_unit_f64(self.lfo_phase + self.config.stereo_phase_deg / 360.0);
        (self.lfo_phase, right)
    }

    pub fn diagnostics(&self) -> FlangerDiagnostics {
        FlangerDiagnostics {
            peak_output: self.peak_output,
            thru_zero_crossings: self.thru_zero_crossings,
            feedback_clamp_count: self.feedback_clamp_count,
            rel_delay_left_samples: self.rel_delay_l,
            rel_delay_right_samples: self.rel_delay_r,
            max_delay_capacity: MAX_DELAY_SAMPLES,
        }
    }

    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);

        let polarity_sign = match self.config.polarity {
            CombPolarity::Positive => 1.0,
            CombPolarity::Negative => -1.0,
        };
        let fb_gain = self.config.feedback * polarity_sign;

        let (fb_in_l, fb_in_r) = match self.config.feedback_mode {
            FeedbackMode::Off | FeedbackMode::FeedforwardOnly => (0.0, 0.0),
            FeedbackMode::FeedbackWithDamping => (
                self.damp_l.process(self.fb_l),
                self.damp_r.process(self.fb_r),
            ),
            FeedbackMode::CrossCouple => (
                self.damp_l.process(self.fb_r),
                self.damp_r.process(self.fb_l),
            ),
        };

        let write_l = in_l + fb_in_l * fb_gain;
        let write_r = in_r + fb_in_r * fb_gain;
        self.delay_l.write(write_l);
        self.delay_r.write(write_r);

        let (phase_l, phase_r) = self.current_lfo_phase();
        let mod_l = eval_lfo(
            self.config.lfo_waveform,
            phase_l,
            self.config.manual_offset_norm,
        );
        let mod_r = eval_lfo(
            self.config.lfo_waveform,
            phase_r,
            self.config.manual_offset_norm,
        );

        let anchor = self.anchor_delay_samples as f64;
        let wet_delay_l = anchor + mod_l * self.depth_samples;
        let wet_delay_r = anchor + mod_r * self.depth_samples;

        self.rel_delay_l = wet_delay_l - anchor;
        self.rel_delay_r = wet_delay_r - anchor;
        self.update_zero_crossings();

        let ref_l = self.delay_l.read_at_offset(self.anchor_delay_samples);
        let ref_r = self.delay_r.read_at_offset(self.anchor_delay_samples);

        let wet_l = self
            .delay_l
            .read_fractional(wet_delay_l, self.config.interp_mode);
        let wet_r = self
            .delay_r
            .read_fractional(wet_delay_r, self.config.interp_mode);

        if matches!(
            self.config.feedback_mode,
            FeedbackMode::FeedbackWithDamping | FeedbackMode::CrossCouple
        ) {
            let (sat_l, clamped_l) = self.saturate_feedback(wet_l);
            let (sat_r, clamped_r) = self.saturate_feedback(wet_r);
            self.fb_l = self.dc_l.process(sat_l);
            self.fb_r = self.dc_r.process(sat_r);
            if clamped_l {
                self.feedback_clamp_count = self.feedback_clamp_count.saturating_add(1);
            }
            if clamped_r {
                self.feedback_clamp_count = self.feedback_clamp_count.saturating_add(1);
            }
        } else {
            self.fb_l = 0.0;
            self.fb_r = 0.0;
        }

        let ff_gain = match self.config.feedback_mode {
            FeedbackMode::FeedforwardOnly => self.config.feedback * polarity_sign,
            FeedbackMode::Off | FeedbackMode::FeedbackWithDamping | FeedbackMode::CrossCouple => {
                0.0
            }
        };

        let dry_term_l = ref_l * self.config.dry_gain;
        let dry_term_r = ref_r * self.config.dry_gain;
        let wet_term_l = (wet_l + ff_gain * in_l) * self.config.wet_mix;
        let wet_term_r = (wet_r + ff_gain * in_r) * self.config.wet_mix;

        let out_l = flush_denormal(dry_term_l + wet_term_l);
        let out_r = flush_denormal(dry_term_r + wet_term_r);

        let abs_l = abs_f64(out_l);
        let abs_r = abs_f64(out_r);
        let peak = if abs_l > abs_r { abs_l } else { abs_r };
        if peak > self.peak_output {
            self.peak_output = peak;
        }

        if !matches!(self.config.lfo_waveform, LfoWaveform::Manual) {
            self.lfo_phase = wrap_unit_f64(self.lfo_phase + self.phase_inc);
        }

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), FlangerError> {
        if left.len() != right.len() {
            return Err(FlangerError::ChannelLengthMismatch);
        }
        for i in 0..left.len() {
            let (ol, or) = self.process_sample(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
        Ok(())
    }

    fn saturate_feedback(&self, x: f64) -> (f64, bool) {
        if self.config.drive <= 0.0 {
            let clamped = abs_f64(x) > 1.0;
            return (clamp_f64(x, -1.0, 1.0), clamped);
        }
        let driven = x * self.config.drive;
        let clamped = abs_f64(driven) > 2.5;
        let out = tanh_approx(driven) / tanh_approx(self.config.drive.max(1.0));
        (flush_denormal(out), clamped)
    }

    fn update_zero_crossings(&mut self) {
        let sign_l = sign_i8(self.rel_delay_l);
        if sign_l != 0 && self.prev_rel_sign_l != 0 && sign_l != self.prev_rel_sign_l {
            self.thru_zero_crossings = self.thru_zero_crossings.saturating_add(1);
        }
        if sign_l != 0 {
            self.prev_rel_sign_l = sign_l;
        }

        let sign_r = sign_i8(self.rel_delay_r);
        if sign_r != 0 && self.prev_rel_sign_r != 0 && sign_r != self.prev_rel_sign_r {
            self.thru_zero_crossings = self.thru_zero_crossings.saturating_add(1);
        }
        if sign_r != 0 {
            self.prev_rel_sign_r = sign_r;
        }
    }
}

fn validate_config(config: &FlangerConfig) -> Result<(), FlangerError> {
    if !config.sample_rate_hz.is_finite()
        || config.sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(FlangerError::InvalidSampleRate);
    }
    if !config.base_delay_ms.is_finite()
        || config.base_delay_ms < MIN_BASE_DELAY_MS
        || config.base_delay_ms > MAX_BASE_DELAY_MS
    {
        return Err(FlangerError::InvalidBaseDelay);
    }
    if !config.depth_ms.is_finite() || config.depth_ms < 0.0 || config.depth_ms > MAX_DEPTH_MS {
        return Err(FlangerError::InvalidDepth);
    }
    let anchor = round_nearest_usize(ms_to_samples(config.base_delay_ms, config.sample_rate_hz));
    let depth_samples = ms_to_samples(config.depth_ms, config.sample_rate_hz);
    let max_usable = MAX_DELAY_SAMPLES - GUARD_SAMPLES - 2;
    if anchor < GUARD_SAMPLES
        || (anchor as f64 + depth_samples) > max_usable as f64
        || (anchor as f64 - depth_samples) < -(max_usable as f64)
    {
        return Err(FlangerError::DelayBufferOverflow);
    }
    if !config.lfo_rate_hz.is_finite()
        || config.lfo_rate_hz < MIN_LFO_RATE_HZ
        || config.lfo_rate_hz > MAX_LFO_RATE_HZ
    {
        return Err(FlangerError::InvalidLfoRate);
    }
    if !config.stereo_phase_deg.is_finite()
        || config.stereo_phase_deg < 0.0
        || config.stereo_phase_deg > 360.0
    {
        return Err(FlangerError::InvalidStereoPhase);
    }
    if !config.feedback.is_finite() || abs_f64(config.feedback) > MAX_ABS_FEEDBACK {
        return Err(FlangerError::InvalidFeedback);
    }
    let max_damp = config.sample_rate_hz * 0.48;
    if !config.damping_hz.is_finite()
        || config.damping_hz < MIN_DAMPING_HZ
        || config.damping_hz > max_damp
    {
        return Err(FlangerError::InvalidDampingFreq);
    }
    if !config.wet_mix.is_finite() || config.wet_mix < 0.0 || config.wet_mix > 1.0 {
        return Err(FlangerError::InvalidWetMix);
    }
    if !config.dry_gain.is_finite() || abs_f64(config.dry_gain) > MAX_ABS_DRY_GAIN {
        return Err(FlangerError::InvalidDryGain);
    }
    if !config.drive.is_finite() || config.drive < 0.0 || config.drive > MAX_DRIVE {
        return Err(FlangerError::InvalidDrive);
    }
    if !config.manual_offset_norm.is_finite() || abs_f64(config.manual_offset_norm) > 1.0 {
        return Err(FlangerError::InvalidManualOffset);
    }
    Ok(())
}

fn eval_lfo(waveform: LfoWaveform, phase: f64, manual_norm: f64) -> f64 {
    let p = wrap_unit_f64(phase);
    match waveform {
        LfoWaveform::Sine => sin_approx(p * TAU),
        LfoWaveform::Triangle => {
            if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            }
        }
        LfoWaveform::LogSine => {
            let s = sin_approx(p * TAU);
            let a = abs_f64(s);
            let shaped = a * (0.65 + 0.35 * a);
            if s < 0.0 { -shaped } else { shaped }
        }
        LfoWaveform::Manual => clamp_f64(manual_norm, -1.0, 1.0),
    }
}

fn lagrange_cubic(ym1: f64, y0: f64, y1: f64, y2: f64, mu: f64) -> f64 {
    let c0 = -mu * (mu - 1.0) * (mu - 2.0) / 6.0;
    let c1 = (mu + 1.0) * (mu - 1.0) * (mu - 2.0) * 0.5;
    let c2 = -(mu + 1.0) * mu * (mu - 2.0) * 0.5;
    let c3 = (mu + 1.0) * mu * (mu - 1.0) / 6.0;
    c0 * ym1 + c1 * y0 + c2 * y1 + c3 * y2
}

fn hermite_cubic(ym1: f64, y0: f64, y1: f64, y2: f64, mu: f64) -> f64 {
    let c0 = y0;
    let c1 = 0.5 * (y1 - ym1);
    let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
    ((c3 * mu + c2) * mu + c1) * mu + c0
}

fn ms_to_samples(ms: f64, sample_rate_hz: f64) -> f64 {
    ms * 0.001 * sample_rate_hz
}

fn round_nearest_usize(x: f64) -> usize {
    if x <= 0.0 {
        0
    } else {
        floor_f64(x + 0.5) as usize
    }
}

fn sign_i8(x: f64) -> i8 {
    if x > 1.0e-9 {
        1
    } else if x < -1.0e-9 {
        -1
    } else {
        0
    }
}

fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    if (i as f64) > x {
        (i - 1) as f64
    } else {
        i as f64
    }
}

fn wrap_unit_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let y = x - floor_f64(x);
    if y >= 1.0 { 0.0 } else { y }
}

fn sin_approx(x: f64) -> f64 {
    let mut t = x - TAU * floor_f64((x + PI) / TAU);
    if t > HALF_PI {
        t = PI - t;
    } else if t < -HALF_PI {
        t = -PI - t;
    }
    let t2 = t * t;
    let poly = 1.0
        - t2 * (1.0 / 6.0
            - t2 * (1.0 / 120.0
                - t2 * (1.0 / 5040.0
                    - t2 * (1.0 / 362880.0 - t2 * (1.0 / 39916800.0 - t2 / 6227020800.0)))));
    clamp_f64(t * poly, -1.0, 1.0)
}

fn tanh_approx(x: f64) -> f64 {
    let c = clamp_f64(x, -3.0, 3.0);
    let x2 = c * c;
    clamp_f64(c * (27.0 + x2) / (27.0 + 9.0 * x2), -1.0, 1.0)
}

fn exp_approx(x: f64) -> f64 {
    let c = clamp_f64(x, -40.0, 40.0);
    let mut sum = 1.0;
    let mut term = 1.0;
    let scaled = c * 0.125;
    let mut k = 1.0;
    while k <= 12.0 {
        term *= scaled / k;
        sum += term;
        k += 1.0;
    }
    let s2 = sum * sum;
    let s4 = s2 * s2;
    s4 * s4
}

#[cfg(test)]
mod tests;
