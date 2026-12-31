use core::error::Error;
use core::fmt;

pub const MAX_STAGES: usize = 8;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const MIN_LFO_RATE_HZ: f32 = 0.01;
pub const MAX_LFO_RATE_HZ: f32 = 20.0;
pub const MIN_NOTCH_HZ: f32 = 20.0;
pub const MAX_NOTCH_HZ: f32 = 20_000.0;
pub const MAX_FEEDBACK_ABS: f32 = 0.95;
pub const DEFAULT_STEREO_PHASE_OFFSET: f32 = 0.25;
pub const DENORMAL_THRESHOLD: f32 = 1.0e-20;

const TWO_PI_F64: f64 = core::f64::consts::TAU;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const LOG2_E_F64: f64 = core::f64::consts::LOG2_E;
const SQRT_2_F64: f64 = core::f64::consts::SQRT_2;
const INV_SQRT_2_F64: f64 = core::f64::consts::FRAC_1_SQRT_2;
const FEEDBACK_SOFT_LIMIT: f32 = 4.0;
const ALLPASS_COEFF_LIMIT: f32 = 0.9999;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PhaserError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidLfoRate,
    InvalidFrequencyRange,
    InvalidFeedback,
    InvalidMix,
    InvalidDepth,
    InvalidStereoPhaseOffset,
    BufferLengthMismatch,
}

impl PhaserError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidStageCount => "全通级数仅支持 4、6 或 8 级",
            Self::InvalidLfoRate => "LFO 频率必须为有限值且位于 0.01 Hz 至 20.0 Hz 之间",
            Self::InvalidFrequencyRange => {
                "扫频频率范围必须为有限值、下限不低于 20 Hz、上限小于奈奎斯特频率且下限低于上限"
            }
            Self::InvalidFeedback => "反馈系数必须为有限值且位于 -0.95 至 0.95 之间",
            Self::InvalidMix => "干湿混合比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidDepth => "调制深度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidStereoPhaseOffset => {
                "立体声相位偏移必须为有限值且位于 0.0 至 1.0 周期之间"
            }
            Self::BufferLengthMismatch => "左右声道输入与输出缓冲长度必须一致",
        }
    }
}

impl fmt::Display for PhaserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for PhaserError {}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum PhaserStages {
    #[default]
    Four = 4,
    Six = 6,
    Eight = 8,
}

impl PhaserStages {
    pub const fn from_count(count: u8) -> Result<Self, PhaserError> {
        match count {
            4 => Ok(Self::Four),
            6 => Ok(Self::Six),
            8 => Ok(Self::Eight),
            _ => Err(PhaserError::InvalidStageCount),
        }
    }

    pub const fn as_usize(self) -> usize {
        self as usize
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum PhaserPolarity {
    #[default]
    Positive,
    Negative,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PhaserConfig {
    pub sample_rate_hz: f32,
    pub stages: PhaserStages,
    pub rate_hz: f32,
    pub depth: f32,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub feedback: f32,
    pub mix: f32,
    pub stereo_phase_offset: f32,
    pub polarity: PhaserPolarity,
    pub bypass: bool,
}

impl Default for PhaserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            stages: PhaserStages::Four,
            rate_hz: 0.5,
            depth: 1.0,
            min_freq_hz: 200.0,
            max_freq_hz: 4_000.0,
            feedback: 0.5,
            mix: 0.5,
            stereo_phase_offset: DEFAULT_STEREO_PHASE_OFFSET,
            polarity: PhaserPolarity::Positive,
            bypass: false,
        }
    }
}

impl PhaserConfig {
    pub fn validate(&self) -> Result<(), PhaserError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_lfo_rate(self.rate_hz)?;
        validate_depth(self.depth)?;
        validate_frequency_range(self.min_freq_hz, self.max_freq_hz, self.sample_rate_hz)?;
        validate_feedback(self.feedback)?;
        validate_mix(self.mix)?;
        validate_stereo_phase_offset(self.stereo_phase_offset)?;
        Ok(())
    }
}

#[inline]
pub fn sanitize_sample(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    if value.abs() < DENORMAL_THRESHOLD {
        return 0.0;
    }
    value
}

#[inline]
pub fn clamp_feedback(feedback: f32) -> f32 {
    if !feedback.is_finite() {
        return 0.0;
    }
    feedback.clamp(-MAX_FEEDBACK_ABS, MAX_FEEDBACK_ABS)
}

#[inline]
fn soft_limit_feedback(sample: f32) -> f32 {
    let clean = sanitize_sample(sample);
    let scaled = clean / FEEDBACK_SOFT_LIMIT;
    let clamped = scaled.clamp(-1.0, 1.0);
    let shaped = clamped - (clamped * clamped * clamped) * (1.0 / 3.0);
    sanitize_sample(shaped * (1.5 * FEEDBACK_SOFT_LIMIT))
}

#[inline]
fn wrap_unit_phase(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let whole = (phase as f64) as i64 as f64;
    let mut frac = (phase as f64) - whole;
    if frac >= 1.0 {
        frac -= 1.0;
    } else if frac < 0.0 {
        frac += 1.0;
    }
    frac as f32
}

#[inline]
pub fn sin_turns(turns: f32) -> f32 {
    let t = wrap_unit_phase(turns) as f64;
    let (quad_t, sign) = if t < 0.25 {
        (t, 1.0)
    } else if t < 0.5 {
        (0.5 - t, 1.0)
    } else if t < 0.75 {
        (t - 0.5, -1.0)
    } else {
        (1.0 - t, -1.0)
    };
    let x = quad_t * TWO_PI_F64;
    let x2 = x * x;
    let poly = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5_040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))));
    (sign * poly) as f32
}

#[inline]
pub fn cos_turns(turns: f32) -> f32 {
    sin_turns(turns + 0.25)
}

#[inline]
fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 1.0;
    }
    let clamped = x.clamp(-80.0, 80.0);
    let y = clamped * LOG2_E_F64;
    let k = if y >= 0.0 {
        (y + 0.5) as i32
    } else {
        (y - 0.5) as i32
    };
    let r = (y - (k as f64)) * LN_2_F64;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0 + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r / 5_040.0))))));
    let exp_bits = ((k + 1023) as u64) << 52;
    let scale = f64::from_bits(exp_bits);
    poly * scale
}

#[inline]
fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    if m > SQRT_2_F64 {
        m *= 0.5;
        exp += 1;
    } else if m < INV_SQRT_2_F64 {
        m *= 2.0;
        exp -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let series = 2.0
        * t
        * (1.0
            + t2 * (1.0 / 3.0
                + t2 * (1.0 / 5.0
                    + t2 * (1.0 / 7.0 + t2 * (1.0 / 9.0 + t2 * (1.0 / 11.0 + t2 / 13.0))))));
    (exp as f64) * LN_2_F64 + series
}

#[inline]
pub fn exp_sweep_hz(min_hz: f32, max_hz: f32, norm: f32) -> f32 {
    let min_safe = min_hz.max(MIN_NOTCH_HZ) as f64;
    let max_safe = max_hz.max(min_safe as f32) as f64;
    let t = if norm.is_finite() {
        norm.clamp(0.0, 1.0) as f64
    } else {
        0.0
    };
    let ratio_ln = ln_f64(max_safe / min_safe);
    (min_safe * exp_f64(t * ratio_ln)) as f32
}

#[inline]
pub fn allpass_coeff_from_hz(freq_hz: f32, sample_rate_hz: f32) -> f32 {
    if !freq_hz.is_finite() || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    let max_freq = sample_rate_hz * 0.49;
    let f = freq_hz.clamp(1.0, max_freq);
    let half_omega_turns = f / (2.0 * sample_rate_hz);
    let s = sin_turns(half_omega_turns);
    let c = cos_turns(half_omega_turns);
    let denom = s + c;
    if denom.abs() < 1.0e-7 {
        return ALLPASS_COEFF_LIMIT;
    }
    ((s - c) / denom).clamp(-ALLPASS_COEFF_LIMIT, ALLPASS_COEFF_LIMIT)
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), PhaserError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(PhaserError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_lfo_rate(rate_hz: f32) -> Result<(), PhaserError> {
    if !rate_hz.is_finite() || !(MIN_LFO_RATE_HZ..=MAX_LFO_RATE_HZ).contains(&rate_hz) {
        return Err(PhaserError::InvalidLfoRate);
    }
    Ok(())
}

fn validate_depth(depth: f32) -> Result<(), PhaserError> {
    if !depth.is_finite() || !(0.0..=1.0).contains(&depth) {
        return Err(PhaserError::InvalidDepth);
    }
    Ok(())
}

fn validate_frequency_range(
    min_freq_hz: f32,
    max_freq_hz: f32,
    sample_rate_hz: f32,
) -> Result<(), PhaserError> {
    let nyquist = sample_rate_hz * 0.5;
    if !min_freq_hz.is_finite()
        || !max_freq_hz.is_finite()
        || min_freq_hz < MIN_NOTCH_HZ
        || max_freq_hz > MAX_NOTCH_HZ
        || max_freq_hz >= nyquist
        || min_freq_hz >= max_freq_hz
    {
        return Err(PhaserError::InvalidFrequencyRange);
    }
    Ok(())
}

fn validate_feedback(feedback: f32) -> Result<(), PhaserError> {
    if !feedback.is_finite() || !(-MAX_FEEDBACK_ABS..=MAX_FEEDBACK_ABS).contains(&feedback) {
        return Err(PhaserError::InvalidFeedback);
    }
    Ok(())
}

fn validate_mix(mix: f32) -> Result<(), PhaserError> {
    if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
        return Err(PhaserError::InvalidMix);
    }
    Ok(())
}

fn validate_stereo_phase_offset(offset: f32) -> Result<(), PhaserError> {
    if !offset.is_finite() || !(0.0..=1.0).contains(&offset) {
        return Err(PhaserError::InvalidStereoPhaseOffset);
    }
    Ok(())
}

#[derive(Copy, Clone, Debug, Default)]
pub struct AllpassStage {
    z1: f32,
}

impl AllpassStage {
    #[inline]
    pub const fn new() -> Self {
        Self { z1: 0.0 }
    }

    #[inline]
    pub fn reset(&mut self) {
        self.z1 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f32, coeff: f32) -> f32 {
        let x = sanitize_sample(input);
        let a = if coeff.is_finite() {
            coeff.clamp(-ALLPASS_COEFF_LIMIT, ALLPASS_COEFF_LIMIT)
        } else {
            0.0
        };
        let state = sanitize_sample(self.z1);
        let y = sanitize_sample(a * x + state);
        self.z1 = sanitize_sample(x - a * y);
        y
    }

    #[inline]
    pub fn state(&self) -> f32 {
        self.z1
    }
}

#[derive(Copy, Clone, Debug)]
pub struct QuadratureLfo {
    phase: f32,
    phase_inc: f32,
    stereo_offset: f32,
}

impl QuadratureLfo {
    pub fn new(rate_hz: f32, sample_rate_hz: f32, stereo_offset: f32) -> Self {
        Self {
            phase: 0.0,
            phase_inc: rate_hz / sample_rate_hz,
            stereo_offset: wrap_unit_phase(stereo_offset),
        }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    pub fn set_rate(&mut self, rate_hz: f32, sample_rate_hz: f32) {
        self.phase_inc = rate_hz / sample_rate_hz;
    }

    pub fn set_stereo_offset(&mut self, stereo_offset: f32) {
        self.stereo_offset = wrap_unit_phase(stereo_offset);
    }

    #[inline]
    pub fn phase(&self) -> f32 {
        self.phase
    }

    #[inline]
    pub fn peek_unipolar(&self) -> (f32, f32) {
        let left = 0.5 + 0.5 * sin_turns(self.phase);
        let right = 0.5 + 0.5 * sin_turns(self.phase + self.stereo_offset);
        (left.clamp(0.0, 1.0), right.clamp(0.0, 1.0))
    }

    #[inline]
    pub fn next_bipolar(&mut self) -> (f32, f32) {
        let left = sin_turns(self.phase);
        let right = sin_turns(self.phase + self.stereo_offset);
        self.phase = wrap_unit_phase(self.phase + self.phase_inc);
        (left, right)
    }

    #[inline]
    pub fn next_unipolar(&mut self) -> (f32, f32) {
        let (left, right) = self.next_bipolar();
        (
            (0.5 + 0.5 * left).clamp(0.0, 1.0),
            (0.5 + 0.5 * right).clamp(0.0, 1.0),
        )
    }
}

#[derive(Copy, Clone, Debug)]
pub struct StereoPhaser {
    config: PhaserConfig,
    lfo: QuadratureLfo,
    left_stages: [AllpassStage; MAX_STAGES],
    right_stages: [AllpassStage; MAX_STAGES],
    left_feedback_state: f32,
    right_feedback_state: f32,
}

impl StereoPhaser {
    pub fn new(config: PhaserConfig) -> Result<Self, PhaserError> {
        config.validate()?;
        let lfo = QuadratureLfo::new(
            config.rate_hz,
            config.sample_rate_hz,
            config.stereo_phase_offset,
        );
        Ok(Self {
            config,
            lfo,
            left_stages: [AllpassStage::new(); MAX_STAGES],
            right_stages: [AllpassStage::new(); MAX_STAGES],
            left_feedback_state: 0.0,
            right_feedback_state: 0.0,
        })
    }

    pub fn reset(&mut self) {
        self.lfo.reset();
        self.left_stages = [AllpassStage::new(); MAX_STAGES];
        self.right_stages = [AllpassStage::new(); MAX_STAGES];
        self.left_feedback_state = 0.0;
        self.right_feedback_state = 0.0;
    }

    pub const fn config(&self) -> PhaserConfig {
        self.config
    }

    pub fn set_config(&mut self, config: PhaserConfig) -> Result<(), PhaserError> {
        config.validate()?;
        self.config = config;
        self.lfo.set_rate(config.rate_hz, config.sample_rate_hz);
        self.lfo.set_stereo_offset(config.stereo_phase_offset);
        Ok(())
    }

    pub fn set_rate_hz(&mut self, rate_hz: f32) -> Result<(), PhaserError> {
        validate_lfo_rate(rate_hz)?;
        self.config.rate_hz = rate_hz;
        self.lfo.set_rate(rate_hz, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_depth(&mut self, depth: f32) -> Result<(), PhaserError> {
        validate_depth(depth)?;
        self.config.depth = depth;
        Ok(())
    }

    pub fn set_frequency_range_hz(
        &mut self,
        min_freq_hz: f32,
        max_freq_hz: f32,
    ) -> Result<(), PhaserError> {
        validate_frequency_range(min_freq_hz, max_freq_hz, self.config.sample_rate_hz)?;
        self.config.min_freq_hz = min_freq_hz;
        self.config.max_freq_hz = max_freq_hz;
        Ok(())
    }

    pub fn set_feedback(&mut self, feedback: f32) -> Result<(), PhaserError> {
        validate_feedback(feedback)?;
        self.config.feedback = clamp_feedback(feedback);
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), PhaserError> {
        validate_mix(mix)?;
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_stages(&mut self, stages: PhaserStages) {
        if self.config.stages != stages {
            self.config.stages = stages;
            let count = stages.as_usize();
            let mut idx = count;
            while idx < MAX_STAGES {
                self.left_stages[idx].reset();
                self.right_stages[idx].reset();
                idx += 1;
            }
        }
    }

    pub fn set_stereo_phase_offset(&mut self, offset: f32) -> Result<(), PhaserError> {
        validate_stereo_phase_offset(offset)?;
        self.config.stereo_phase_offset = offset;
        self.lfo.set_stereo_offset(offset);
        Ok(())
    }

    pub fn set_polarity(&mut self, polarity: PhaserPolarity) {
        self.config.polarity = polarity;
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    #[inline]
    pub fn current_lfo_phase(&self) -> f32 {
        self.lfo.phase()
    }

    #[inline]
    pub fn current_notch_freqs_hz(&self) -> (f32, f32) {
        let (lfo_l, lfo_r) = self.lfo.peek_unipolar();
        let norm_l = 0.5 + (lfo_l - 0.5) * self.config.depth;
        let norm_r = 0.5 + (lfo_r - 0.5) * self.config.depth;
        (
            exp_sweep_hz(self.config.min_freq_hz, self.config.max_freq_hz, norm_l),
            exp_sweep_hz(self.config.min_freq_hz, self.config.max_freq_hz, norm_r),
        )
    }

    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        let (lfo_l, lfo_r) = self.lfo.next_unipolar();

        if self.config.bypass {
            return (dry_l, dry_r);
        }

        let norm_l = 0.5 + (lfo_l - 0.5) * self.config.depth;
        let norm_r = 0.5 + (lfo_r - 0.5) * self.config.depth;
        let freq_l = exp_sweep_hz(self.config.min_freq_hz, self.config.max_freq_hz, norm_l);
        let freq_r = exp_sweep_hz(self.config.min_freq_hz, self.config.max_freq_hz, norm_r);
        let coeff_l = allpass_coeff_from_hz(freq_l, self.config.sample_rate_hz);
        let coeff_r = allpass_coeff_from_hz(freq_r, self.config.sample_rate_hz);

        let fb_gain = clamp_feedback(self.config.feedback);
        let polarity_sign = match self.config.polarity {
            PhaserPolarity::Positive => 1.0,
            PhaserPolarity::Negative => -1.0,
        };

        let mut sig_l = sanitize_sample(dry_l + polarity_sign * fb_gain * self.left_feedback_state);
        let mut sig_r =
            sanitize_sample(dry_r + polarity_sign * fb_gain * self.right_feedback_state);

        let stage_count = self.config.stages.as_usize();
        let mut idx = 0;
        while idx < stage_count {
            sig_l = self.left_stages[idx].process(sig_l, coeff_l);
            sig_r = self.right_stages[idx].process(sig_r, coeff_r);
            idx += 1;
        }

        self.left_feedback_state = soft_limit_feedback(sig_l);
        self.right_feedback_state = soft_limit_feedback(sig_r);

        let wet_mix = self.config.mix.clamp(0.0, 1.0);
        let out_l = sanitize_sample(dry_l * (1.0 - wet_mix) + polarity_sign * sig_l * wet_mix);
        let out_r = sanitize_sample(dry_r * (1.0 - wet_mix) + polarity_sign * sig_r * wet_mix);
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), PhaserError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(PhaserError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < len {
            let (out_l, out_r) = self.process_frame(in_left[idx], in_right[idx]);
            out_left[idx] = out_l;
            out_right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PhaserError> {
        let len = left.len();
        if right.len() != len {
            return Err(PhaserError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < len {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
