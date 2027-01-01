use core::error::Error;
use core::f32::consts::{LN_2, PI};
use core::fmt;

const MAX_STAGES: usize = 8;
const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_BASE_FREQ_HZ: f32 = 20.0;
const MAX_BASE_FREQ_RATIO: f32 = 0.45;
const MIN_SPREAD_RATIO: f32 = 0.5;
const MAX_SPREAD_RATIO: f32 = 4.0;
const MIN_STEREO_OFFSET_OCT: f32 = -2.0;
const MAX_STEREO_OFFSET_OCT: f32 = 2.0;
const MIN_SMOOTHING_MS: f32 = 0.0;
const MAX_SMOOTHING_MS: f32 = 500.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseRotatorError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidBaseFrequency,
    InvalidSpreadRatio,
    InvalidStereoOffset,
    InvalidMix,
    InvalidSmoothingMs,
    MismatchedChannelLength,
    NonFiniteParameter,
}

impl PhaseRotatorError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 384000 Hz 之间",
            Self::InvalidStageCount => "全通级数无效，必须在 1 到 8 之间",
            Self::InvalidBaseFrequency => "基准频率无效，必须在 20 Hz 到 0.45 倍采样率之间",
            Self::InvalidSpreadRatio => "频率扩散比无效，必须在 0.5 到 4.0 之间",
            Self::InvalidStereoOffset => "立体声频率偏移无效，必须在 -2.0 到 2.0 倍频程之间",
            Self::InvalidMix => "干湿比无效，必须在 0.0 到 1.0 之间",
            Self::InvalidSmoothingMs => "平滑时间无效，必须在 0.0 ms 到 500.0 ms 之间",
            Self::MismatchedChannelLength => "左右声道缓冲区长度不一致",
            Self::NonFiniteParameter => "参数包含非有限值（NaN 或无穷大）",
        }
    }
}

impl fmt::Display for PhaseRotatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for PhaseRotatorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationPolarity {
    Normal,
    Inverted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationPreset {
    VocalCrest,
    LowEndPhase,
    BroadcastSymmetry,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotatorConfig {
    pub sample_rate: f32,
    pub stage_count: usize,
    pub base_freq_hz: f32,
    pub spread_ratio: f32,
    pub stereo_offset_oct: f32,
    pub mix: f32,
    pub bypass: bool,
    pub polarity: RotationPolarity,
    pub smoothing_ms: f32,
    pub preset: CalibrationPreset,
}

impl Default for RotatorConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            stage_count: 4,
            base_freq_hz: 160.0,
            spread_ratio: 1.35,
            stereo_offset_oct: 0.0,
            mix: 1.0,
            bypass: false,
            polarity: RotationPolarity::Normal,
            smoothing_ms: 10.0,
            preset: CalibrationPreset::VocalCrest,
        }
    }
}

impl RotatorConfig {
    pub fn for_preset(
        sample_rate: f32,
        preset: CalibrationPreset,
    ) -> Result<Self, PhaseRotatorError> {
        let mut cfg = match preset {
            CalibrationPreset::VocalCrest => Self {
                sample_rate,
                stage_count: 4,
                base_freq_hz: 160.0,
                spread_ratio: 1.35,
                stereo_offset_oct: 0.0,
                mix: 1.0,
                bypass: false,
                polarity: RotationPolarity::Normal,
                smoothing_ms: 10.0,
                preset,
            },
            CalibrationPreset::LowEndPhase => Self {
                sample_rate,
                stage_count: 2,
                base_freq_hz: 90.0,
                spread_ratio: 1.25,
                stereo_offset_oct: 0.0,
                mix: 1.0,
                bypass: false,
                polarity: RotationPolarity::Normal,
                smoothing_ms: 12.0,
                preset,
            },
            CalibrationPreset::BroadcastSymmetry => Self {
                sample_rate,
                stage_count: 6,
                base_freq_hz: 140.0,
                spread_ratio: 1.45,
                stereo_offset_oct: 0.0,
                mix: 1.0,
                bypass: false,
                polarity: RotationPolarity::Normal,
                smoothing_ms: 8.0,
                preset,
            },
            CalibrationPreset::Custom => Self {
                sample_rate,
                preset,
                ..Self::default()
            },
        };
        cfg.validate()?;
        cfg.sample_rate = sample_rate;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), PhaseRotatorError> {
        if !self.sample_rate.is_finite()
            || !self.base_freq_hz.is_finite()
            || !self.spread_ratio.is_finite()
            || !self.stereo_offset_oct.is_finite()
            || !self.mix.is_finite()
            || !self.smoothing_ms.is_finite()
        {
            return Err(PhaseRotatorError::NonFiniteParameter);
        }
        if self.sample_rate < MIN_SAMPLE_RATE || self.sample_rate > MAX_SAMPLE_RATE {
            return Err(PhaseRotatorError::InvalidSampleRate);
        }
        if self.stage_count == 0 || self.stage_count > MAX_STAGES {
            return Err(PhaseRotatorError::InvalidStageCount);
        }
        let max_base_freq = self.sample_rate * MAX_BASE_FREQ_RATIO;
        if self.base_freq_hz < MIN_BASE_FREQ_HZ || self.base_freq_hz > max_base_freq {
            return Err(PhaseRotatorError::InvalidBaseFrequency);
        }
        if self.spread_ratio < MIN_SPREAD_RATIO || self.spread_ratio > MAX_SPREAD_RATIO {
            return Err(PhaseRotatorError::InvalidSpreadRatio);
        }
        if self.stereo_offset_oct < MIN_STEREO_OFFSET_OCT
            || self.stereo_offset_oct > MAX_STEREO_OFFSET_OCT
        {
            return Err(PhaseRotatorError::InvalidStereoOffset);
        }
        if self.mix < 0.0 || self.mix > 1.0 {
            return Err(PhaseRotatorError::InvalidMix);
        }
        if self.smoothing_ms < MIN_SMOOTHING_MS || self.smoothing_ms > MAX_SMOOTHING_MS {
            return Err(PhaseRotatorError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseRotatorTelemetry {
    pub peak_pos_in: f32,
    pub peak_neg_in: f32,
    pub peak_pos_out: f32,
    pub peak_neg_out: f32,
    pub asymmetry_in: f32,
    pub asymmetry_out: f32,
    pub crest_factor_in: f32,
    pub crest_factor_out: f32,
    pub sanitized_samples: u64,
    pub frames_processed: u64,
}

#[derive(Debug, Clone, Copy)]
struct AllPassStage {
    coeff: f32,
    target_coeff: f32,
    state: f32,
}

impl AllPassStage {
    fn new() -> Self {
        Self {
            coeff: 0.0,
            target_coeff: 0.0,
            state: 0.0,
        }
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn set_target(&mut self, coeff: f32) {
        self.target_coeff = clamp_f32(coeff, -0.9999, 0.9999);
    }

    fn snap_to_target(&mut self) {
        self.coeff = self.target_coeff;
    }

    fn process(&mut self, input: f32, smooth_alpha: f32) -> f32 {
        self.coeff += smooth_alpha * (self.target_coeff - self.coeff);
        let y = self.coeff * input + self.state;
        let next_state = input - self.coeff * y;
        self.state = if abs_f32(next_state) < DENORMAL_THRESHOLD {
            0.0
        } else {
            next_state
        };
        y
    }
}

pub struct StereoPhaseRotator {
    config: RotatorConfig,
    left_stages: [AllPassStage; MAX_STAGES],
    right_stages: [AllPassStage; MAX_STAGES],
    mix_current: f32,
    mix_target: f32,
    smooth_alpha: f32,
    sanitized_count: u64,
    frames_processed: u64,
    peak_pos_in: f32,
    peak_neg_in: f32,
    peak_pos_out: f32,
    peak_neg_out: f32,
    energy_in: f64,
    energy_out: f64,
}

impl StereoPhaseRotator {
    pub fn new(config: RotatorConfig) -> Result<Self, PhaseRotatorError> {
        config.validate()?;
        let initial_mix = if config.bypass { 0.0 } else { config.mix };
        let mut rotator = Self {
            config,
            left_stages: [AllPassStage::new(); MAX_STAGES],
            right_stages: [AllPassStage::new(); MAX_STAGES],
            mix_current: initial_mix,
            mix_target: initial_mix,
            smooth_alpha: compute_smooth_alpha(config.smoothing_ms, config.sample_rate),
            sanitized_count: 0,
            frames_processed: 0,
            peak_pos_in: 0.0,
            peak_neg_in: 0.0,
            peak_pos_out: 0.0,
            peak_neg_out: 0.0,
            energy_in: 0.0,
            energy_out: 0.0,
        };
        rotator.update_stage_targets(true);
        Ok(rotator)
    }

    pub fn config(&self) -> &RotatorConfig {
        &self.config
    }

    pub fn stage_count(&self) -> usize {
        self.config.stage_count
    }

    pub fn set_config(&mut self, config: RotatorConfig) -> Result<(), PhaseRotatorError> {
        config.validate()?;
        self.config = config;
        self.mix_target = if config.bypass { 0.0 } else { config.mix };
        self.smooth_alpha = compute_smooth_alpha(config.smoothing_ms, config.sample_rate);
        self.update_stage_targets(false);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
        self.mix_target = if bypass { 0.0 } else { self.config.mix };
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), PhaseRotatorError> {
        if !mix.is_finite() {
            return Err(PhaseRotatorError::NonFiniteParameter);
        }
        if !(0.0..=1.0).contains(&mix) {
            return Err(PhaseRotatorError::InvalidMix);
        }
        self.config.mix = mix;
        if !self.config.bypass {
            self.mix_target = mix;
        }
        Ok(())
    }

    pub fn set_polarity(&mut self, polarity: RotationPolarity) {
        self.config.polarity = polarity;
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_STAGES {
            self.left_stages[i].reset();
            self.right_stages[i].reset();
            i += 1;
        }
        self.mix_current = self.mix_target;
        self.reset_telemetry();
    }

    pub fn reset_telemetry(&mut self) {
        self.sanitized_count = 0;
        self.frames_processed = 0;
        self.peak_pos_in = 0.0;
        self.peak_neg_in = 0.0;
        self.peak_pos_out = 0.0;
        self.peak_neg_out = 0.0;
        self.energy_in = 0.0;
        self.energy_out = 0.0;
    }

    pub fn stage_frequency_hz(&self, stage_index: usize, is_right: bool) -> Option<f32> {
        if stage_index >= self.config.stage_count {
            return None;
        }
        let max_freq = self.config.sample_rate * MAX_BASE_FREQ_RATIO;
        let offset = if is_right {
            pow2_approx(self.config.stereo_offset_oct)
        } else {
            1.0
        };
        let mut freq = self.config.base_freq_hz * offset;
        let mut i = 0;
        while i < stage_index {
            freq *= self.config.spread_ratio;
            i += 1;
        }
        Some(clamp_f32(freq, MIN_BASE_FREQ_HZ, max_freq))
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left, &mut self.sanitized_count);
        let in_r = sanitize_sample(right, &mut self.sanitized_count);

        self.update_in_telemetry(in_l);
        self.update_in_telemetry(in_r);

        let mut wet_l = in_l;
        let mut wet_r = in_r;
        let count = self.config.stage_count;
        let alpha = self.smooth_alpha;

        let mut i = 0;
        while i < count {
            wet_l = self.left_stages[i].process(wet_l, alpha);
            wet_r = self.right_stages[i].process(wet_r, alpha);
            i += 1;
        }

        if self.config.polarity == RotationPolarity::Inverted {
            wet_l = -wet_l;
            wet_r = -wet_r;
        }

        self.mix_current += alpha * (self.mix_target - self.mix_current);
        let dry = 1.0 - self.mix_current;
        let out_l = sanitize_sample(
            dry * in_l + self.mix_current * wet_l,
            &mut self.sanitized_count,
        );
        let out_r = sanitize_sample(
            dry * in_r + self.mix_current * wet_r,
            &mut self.sanitized_count,
        );

        self.update_out_telemetry(out_l);
        self.update_out_telemetry(out_r);
        self.frames_processed = self.frames_processed.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PhaseRotatorError> {
        if left.len() != right.len() {
            return Err(PhaseRotatorError::MismatchedChannelLength);
        }
        let len = left.len();
        let mut i = 0;
        while i < len {
            let (out_l, out_r) = self.process_sample(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> PhaseRotatorTelemetry {
        let sample_count = (self.frames_processed.saturating_mul(2)) as f64;
        let rms_in = if sample_count > 0.0 {
            sqrt_approx((self.energy_in / sample_count) as f32)
        } else {
            0.0
        };
        let rms_out = if sample_count > 0.0 {
            sqrt_approx((self.energy_out / sample_count) as f32)
        } else {
            0.0
        };
        let peak_in = max_f32(self.peak_pos_in, self.peak_neg_in);
        let peak_out = max_f32(self.peak_pos_out, self.peak_neg_out);

        PhaseRotatorTelemetry {
            peak_pos_in: self.peak_pos_in,
            peak_neg_in: self.peak_neg_in,
            peak_pos_out: self.peak_pos_out,
            peak_neg_out: self.peak_neg_out,
            asymmetry_in: compute_asymmetry(self.peak_pos_in, self.peak_neg_in),
            asymmetry_out: compute_asymmetry(self.peak_pos_out, self.peak_neg_out),
            crest_factor_in: if rms_in > DENORMAL_THRESHOLD {
                peak_in / rms_in
            } else {
                0.0
            },
            crest_factor_out: if rms_out > DENORMAL_THRESHOLD {
                peak_out / rms_out
            } else {
                0.0
            },
            sanitized_samples: self.sanitized_count,
            frames_processed: self.frames_processed,
        }
    }

    fn update_stage_targets(&mut self, snap: bool) {
        let sr = self.config.sample_rate;
        let max_freq = sr * MAX_BASE_FREQ_RATIO;
        let offset = pow2_approx(self.config.stereo_offset_oct);
        let mut freq_l = self.config.base_freq_hz;
        let mut freq_r = self.config.base_freq_hz * offset;
        let mut i = 0;
        while i < MAX_STAGES {
            if i < self.config.stage_count {
                let clamped_l = clamp_f32(freq_l, MIN_BASE_FREQ_HZ, max_freq);
                let clamped_r = clamp_f32(freq_r, MIN_BASE_FREQ_HZ, max_freq);
                self.left_stages[i].set_target(allpass_coeff_from_hz(clamped_l, sr));
                self.right_stages[i].set_target(allpass_coeff_from_hz(clamped_r, sr));
                freq_l *= self.config.spread_ratio;
                freq_r *= self.config.spread_ratio;
            } else {
                self.left_stages[i].set_target(0.0);
                self.right_stages[i].set_target(0.0);
            }
            if snap {
                self.left_stages[i].snap_to_target();
                self.right_stages[i].snap_to_target();
            }
            i += 1;
        }
    }

    fn update_in_telemetry(&mut self, sample: f32) {
        if sample > self.peak_pos_in {
            self.peak_pos_in = sample;
        }
        let neg = -sample;
        if neg > self.peak_neg_in {
            self.peak_neg_in = neg;
        }
        let v = sample as f64;
        self.energy_in += v * v;
    }

    fn update_out_telemetry(&mut self, sample: f32) {
        if sample > self.peak_pos_out {
            self.peak_pos_out = sample;
        }
        let neg = -sample;
        if neg > self.peak_neg_out {
            self.peak_neg_out = neg;
        }
        let v = sample as f64;
        self.energy_out += v * v;
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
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

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn sanitize_sample(x: f32, counter: &mut u64) -> f32 {
    if !x.is_finite() {
        *counter = counter.saturating_add(1);
        0.0
    } else if abs_f32(x) < DENORMAL_THRESHOLD {
        if x != 0.0 {
            *counter = counter.saturating_add(1);
        }
        0.0
    } else {
        x
    }
}

fn compute_asymmetry(peak_pos: f32, peak_neg: f32) -> f32 {
    let total = peak_pos + peak_neg;
    if total <= DENORMAL_THRESHOLD {
        0.0
    } else {
        abs_f32(peak_pos - peak_neg) / total
    }
}

fn compute_smooth_alpha(smoothing_ms: f32, sample_rate: f32) -> f32 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = smoothing_ms * 0.001 * sample_rate;
    if tau_samples <= 1.0e-6 {
        return 1.0;
    }
    clamp_f32(1.0 - exp_approx(-1.0 / tau_samples), 0.0, 1.0)
}

fn allpass_coeff_from_hz(freq_hz: f32, sample_rate: f32) -> f32 {
    let ratio = clamp_f32(freq_hz / sample_rate, 0.0001, 0.49);
    let k = tan_approx(PI * ratio);
    clamp_f32((k - 1.0) / (k + 1.0), -0.9999, 0.9999)
}

fn sin_approx(x: f32) -> f32 {
    let x2 = x * x;
    x * (1.0
        + x2 * (-1.0 / 6.0 + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362880.0)))))
}

fn cos_approx(x: f32) -> f32 {
    let x2 = x * x;
    1.0 + x2 * (-0.5 + x2 * (1.0 / 24.0 + x2 * (-1.0 / 720.0 + x2 * (1.0 / 40320.0))))
}

fn tan_approx(x: f32) -> f32 {
    let half_pi = PI * 0.5;
    let clamped = clamp_f32(x, -half_pi + 1.0e-4, half_pi - 1.0e-4);
    let shifted = if clamped > PI * 0.25 {
        let u = half_pi - clamped;
        return cos_approx(u) / sin_approx(u);
    } else if clamped < -PI * 0.25 {
        let u = half_pi + clamped;
        return -(cos_approx(u) / sin_approx(u));
    } else {
        clamped
    };
    sin_approx(shifted) / cos_approx(shifted)
}

fn exp_approx(x: f32) -> f32 {
    let clamped = clamp_f32(x, -80.0, 80.0);
    let k_float = clamped / LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = clamped - (k as f32) * LN_2;
    let r2 = r * r;
    let er = 1.0 + r + r2 * (0.5 + r * (1.0 / 6.0 + r * (1.0 / 24.0 + r * (1.0 / 120.0))));
    let mut scale = 1.0;
    let mut steps = if k >= 0 { k } else { -k };
    let mut base = if k >= 0 { 2.0 } else { 0.5 };
    while steps > 0 {
        if (steps & 1) != 0 {
            scale *= base;
        }
        base *= base;
        steps >>= 1;
    }
    er * scale
}

fn pow2_approx(x: f32) -> f32 {
    exp_approx(x * LN_2)
}

fn sqrt_approx(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 8 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

#[cfg(test)]
mod tests;
