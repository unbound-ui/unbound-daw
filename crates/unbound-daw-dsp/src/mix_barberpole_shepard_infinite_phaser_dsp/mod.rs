#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_LANES: usize = 2;
const MAX_LANES: usize = 8;
const DEFAULT_LANES: usize = 4;
const MIN_STAGES_PER_LANE: usize = 2;
const MAX_STAGES_PER_LANE: usize = 8;
const DEFAULT_STAGES_PER_LANE: usize = 4;
const MIN_BASE_FREQ_HZ: f64 = 20.0;
const MAX_BASE_FREQ_HZ: f64 = 4_000.0;
const DEFAULT_BASE_FREQ_HZ: f64 = 120.0;
const MIN_SPAN_OCTAVES: f64 = 1.0;
const MAX_SPAN_OCTAVES: f64 = 8.0;
const DEFAULT_SPAN_OCTAVES: f64 = 6.0;
const MIN_RATE_HZ: f64 = 0.01;
const MAX_RATE_HZ: f64 = 20.0;
const DEFAULT_RATE_HZ: f64 = 0.25;
const MIN_SIGMA: f64 = 0.12;
const MAX_SIGMA: f64 = 0.60;
const DEFAULT_SIGMA: f64 = 0.28;
const MAX_ABS_FEEDBACK: f64 = 0.92;
const DEFAULT_FEEDBACK: f64 = 0.55;
const MIN_STEREO_OFFSET: f64 = 0.0;
const MAX_STEREO_OFFSET: f64 = 1.0;
const DEFAULT_STEREO_OFFSET: f64 = 0.25;
const MIN_DRY_WET: f64 = 0.0;
const MAX_DRY_WET: f64 = 1.0;
const DEFAULT_DRY_WET: f64 = 0.5;
const MIN_OUTPUT_GAIN: f64 = 0.0;
const MAX_OUTPUT_GAIN: f64 = 4.0;
const DEFAULT_OUTPUT_GAIN: f64 = 1.0;
const NYQUIST_SAFETY_RATIO: f64 = 0.45;
const MAX_ALLPASS_COEFF: f64 = 0.995;
const DENORMAL_GUARD: f64 = 1.0e-18;
const PI_F64: f64 = core::f64::consts::PI;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN2_F64: f64 = core::f64::consts::LN_2;
const INV_LN2_F64: f64 = core::f64::consts::LOG2_E;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepDirection {
    Rising,
    Falling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackPolarity {
    Positive,
    Negative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaserError {
    InvalidSampleRate,
    InvalidLaneCount,
    InvalidStagesPerLane,
    InvalidBaseFrequency,
    InvalidSpanOctaves,
    InvalidRateHz,
    InvalidWindowSigma,
    InvalidFeedbackAmount,
    InvalidStereoOffset,
    InvalidDryWet,
    InvalidOutputGain,
    InvalidBufferLength,
    InvalidFrequencyBound,
}

impl fmt::Display for PhaserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率超出有效范围（8000.0 至 384000.0 Hz）",
            Self::InvalidLaneCount => "多相全通链通道数超出有效范围（2 至 8）",
            Self::InvalidStagesPerLane => "每链全通阶数超出有效范围（2 至 8）",
            Self::InvalidBaseFrequency => "基准频率超出有效范围（20.0 至 4000.0 Hz）",
            Self::InvalidSpanOctaves => "倍频程跨度超出有效范围（1.0 至 8.0）",
            Self::InvalidRateHz => "扫描速率超出有效范围（0.01 至 20.0 Hz）",
            Self::InvalidWindowSigma => "高斯窗标准差超出有效范围（0.12 至 0.60）",
            Self::InvalidFeedbackAmount => "反馈共振强度超出有效范围（-0.92 至 0.92）",
            Self::InvalidStereoOffset => "立体声相位偏移超出有效范围（0.0 至 1.0）",
            Self::InvalidDryWet => "干湿比超出有效范围（0.0 至 1.0）",
            Self::InvalidOutputGain => "输出增益超出有效范围（0.0 至 4.0）",
            Self::InvalidBufferLength => "立体声处理缓冲区长度不一致",
            Self::InvalidFrequencyBound => "基准频率与跨度上限超出奈奎斯特安全边界",
        };
        f.write_str(message)
    }
}

impl core::error::Error for PhaserError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarberpolePhaserConfig {
    pub sample_rate_hz: f64,
    pub lane_count: usize,
    pub stages_per_lane: usize,
    pub base_freq_hz: f64,
    pub span_octaves: f64,
    pub rate_hz: f64,
    pub direction: SweepDirection,
    pub window_sigma: f64,
    pub feedback_amount: f64,
    pub feedback_polarity: FeedbackPolarity,
    pub stereo_phase_offset: f64,
    pub dry_wet: f64,
    pub output_gain_linear: f64,
}

impl Default for BarberpolePhaserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            lane_count: DEFAULT_LANES,
            stages_per_lane: DEFAULT_STAGES_PER_LANE,
            base_freq_hz: DEFAULT_BASE_FREQ_HZ,
            span_octaves: DEFAULT_SPAN_OCTAVES,
            rate_hz: DEFAULT_RATE_HZ,
            direction: SweepDirection::Rising,
            window_sigma: DEFAULT_SIGMA,
            feedback_amount: DEFAULT_FEEDBACK,
            feedback_polarity: FeedbackPolarity::Positive,
            stereo_phase_offset: DEFAULT_STEREO_OFFSET,
            dry_wet: DEFAULT_DRY_WET,
            output_gain_linear: DEFAULT_OUTPUT_GAIN,
        }
    }
}

impl BarberpolePhaserConfig {
    pub fn validate(&self) -> Result<(), PhaserError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(PhaserError::InvalidSampleRate);
        }
        if self.lane_count < MIN_LANES || self.lane_count > MAX_LANES {
            return Err(PhaserError::InvalidLaneCount);
        }
        if self.stages_per_lane < MIN_STAGES_PER_LANE || self.stages_per_lane > MAX_STAGES_PER_LANE
        {
            return Err(PhaserError::InvalidStagesPerLane);
        }
        if !self.base_freq_hz.is_finite()
            || self.base_freq_hz < MIN_BASE_FREQ_HZ
            || self.base_freq_hz > MAX_BASE_FREQ_HZ
        {
            return Err(PhaserError::InvalidBaseFrequency);
        }
        if !self.span_octaves.is_finite()
            || self.span_octaves < MIN_SPAN_OCTAVES
            || self.span_octaves > MAX_SPAN_OCTAVES
        {
            return Err(PhaserError::InvalidSpanOctaves);
        }
        let max_freq = self.base_freq_hz * exp2_approx(self.span_octaves);
        if !max_freq.is_finite() || max_freq > self.sample_rate_hz * NYQUIST_SAFETY_RATIO {
            return Err(PhaserError::InvalidFrequencyBound);
        }
        if !self.rate_hz.is_finite() || self.rate_hz < MIN_RATE_HZ || self.rate_hz > MAX_RATE_HZ {
            return Err(PhaserError::InvalidRateHz);
        }
        if !self.window_sigma.is_finite()
            || self.window_sigma < MIN_SIGMA
            || self.window_sigma > MAX_SIGMA
        {
            return Err(PhaserError::InvalidWindowSigma);
        }
        if !self.feedback_amount.is_finite() || abs_f64(self.feedback_amount) > MAX_ABS_FEEDBACK {
            return Err(PhaserError::InvalidFeedbackAmount);
        }
        if !self.stereo_phase_offset.is_finite()
            || self.stereo_phase_offset < MIN_STEREO_OFFSET
            || self.stereo_phase_offset > MAX_STEREO_OFFSET
        {
            return Err(PhaserError::InvalidStereoOffset);
        }
        if !self.dry_wet.is_finite() || self.dry_wet < MIN_DRY_WET || self.dry_wet > MAX_DRY_WET {
            return Err(PhaserError::InvalidDryWet);
        }
        if !self.output_gain_linear.is_finite()
            || self.output_gain_linear < MIN_OUTPUT_GAIN
            || self.output_gain_linear > MAX_OUTPUT_GAIN
        {
            return Err(PhaserError::InvalidOutputGain);
        }
        Ok(())
    }

    pub fn effective_feedback(&self) -> f64 {
        let sign = match self.feedback_polarity {
            FeedbackPolarity::Positive => 1.0,
            FeedbackPolarity::Negative => -1.0,
        };
        clamp_f64(
            self.feedback_amount * sign,
            -MAX_ABS_FEEDBACK,
            MAX_ABS_FEEDBACK,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneTelemetry {
    pub normalized_phase: f64,
    pub cutoff_hz: f64,
    pub window_weight: f64,
}

impl LaneTelemetry {
    const fn zeroed() -> Self {
        Self {
            normalized_phase: 0.0,
            cutoff_hz: 0.0,
            window_weight: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaserTelemetry {
    pub master_phase: f64,
    pub left_weight_sum: f64,
    pub right_weight_sum: f64,
    pub left_peak: f64,
    pub right_peak: f64,
    pub feedback_left: f64,
    pub feedback_right: f64,
    pub processed_frames: u64,
    pub lanes_left: [LaneTelemetry; MAX_LANES],
    pub lanes_right: [LaneTelemetry; MAX_LANES],
}

impl PhaserTelemetry {
    const fn zeroed() -> Self {
        Self {
            master_phase: 0.0,
            left_weight_sum: 0.0,
            right_weight_sum: 0.0,
            left_peak: 0.0,
            right_peak: 0.0,
            feedback_left: 0.0,
            feedback_right: 0.0,
            processed_frames: 0,
            lanes_left: [LaneTelemetry::zeroed(); MAX_LANES],
            lanes_right: [LaneTelemetry::zeroed(); MAX_LANES],
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct AllPassStage {
    z1: f64,
}

impl AllPassStage {
    const fn new() -> Self {
        Self { z1: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }

    fn process(&mut self, input: f64, coeff: f64) -> f64 {
        let y = coeff * input + self.z1;
        let next_z1 = input - coeff * y;
        self.z1 = flush_denormal(sanitize_sample(next_z1));
        flush_denormal(sanitize_sample(y))
    }
}

#[derive(Debug, Clone, Copy)]
struct AllPassLane {
    stages: [AllPassStage; MAX_STAGES_PER_LANE],
}

impl AllPassLane {
    const fn new() -> Self {
        Self {
            stages: [AllPassStage::new(); MAX_STAGES_PER_LANE],
        }
    }

    fn reset(&mut self) {
        let mut idx = 0;
        while idx < MAX_STAGES_PER_LANE {
            self.stages[idx].reset();
            idx += 1;
        }
    }

    fn process(&mut self, input: f64, stage_count: usize, coeff: f64) -> f64 {
        let mut sig = input;
        let mut idx = 0;
        while idx < stage_count {
            sig = self.stages[idx].process(sig, coeff);
            idx += 1;
        }
        sig
    }
}

#[derive(Debug, Clone)]
pub struct BarberpoleShepardPhaserDsp {
    config: BarberpolePhaserConfig,
    master_phase: f64,
    lanes_left: [AllPassLane; MAX_LANES],
    lanes_right: [AllPassLane; MAX_LANES],
    feedback_left: f64,
    feedback_right: f64,
    telemetry: PhaserTelemetry,
}

impl BarberpoleShepardPhaserDsp {
    pub fn new(config: BarberpolePhaserConfig) -> Result<Self, PhaserError> {
        config.validate()?;
        Ok(Self {
            config,
            master_phase: 0.0,
            lanes_left: [AllPassLane::new(); MAX_LANES],
            lanes_right: [AllPassLane::new(); MAX_LANES],
            feedback_left: 0.0,
            feedback_right: 0.0,
            telemetry: PhaserTelemetry::zeroed(),
        })
    }

    pub fn with_default_config() -> Self {
        Self {
            config: BarberpolePhaserConfig::default(),
            master_phase: 0.0,
            lanes_left: [AllPassLane::new(); MAX_LANES],
            lanes_right: [AllPassLane::new(); MAX_LANES],
            feedback_left: 0.0,
            feedback_right: 0.0,
            telemetry: PhaserTelemetry::zeroed(),
        }
    }

    pub fn config(&self) -> BarberpolePhaserConfig {
        self.config
    }

    pub fn update_config(&mut self, config: BarberpolePhaserConfig) -> Result<(), PhaserError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.master_phase = 0.0;
        self.feedback_left = 0.0;
        self.feedback_right = 0.0;
        let mut idx = 0;
        while idx < MAX_LANES {
            self.lanes_left[idx].reset();
            self.lanes_right[idx].reset();
            idx += 1;
        }
        self.telemetry = PhaserTelemetry::zeroed();
    }

    pub fn effective_feedback(&self) -> f64 {
        self.config.effective_feedback()
    }

    pub fn telemetry(&self) -> &PhaserTelemetry {
        &self.telemetry
    }

    pub fn compute_lane_state(&self, lane_index: usize, phase_offset: f64) -> LaneTelemetry {
        let lane_count_f = self.config.lane_count as f64;
        let lane_spacing = (lane_index as f64) / lane_count_f;
        let phase = wrap_unit(self.master_phase + lane_spacing + phase_offset);
        let cutoff = self.config.base_freq_hz * exp2_approx(phase * self.config.span_octaves);
        let clamped_cutoff = clamp_f64(
            cutoff,
            MIN_BASE_FREQ_HZ,
            self.config.sample_rate_hz * NYQUIST_SAFETY_RATIO,
        );
        let weight = gaussian_shepard_weight(phase, self.config.window_sigma);
        LaneTelemetry {
            normalized_phase: phase,
            cutoff_hz: clamped_cutoff,
            window_weight: weight,
        }
    }

    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        let fb_gain = self.config.effective_feedback();
        let driven_l = sanitize_sample(dry_l + fb_gain * self.feedback_left);
        let driven_r = sanitize_sample(dry_r + fb_gain * self.feedback_right);

        let lane_count = self.config.lane_count;
        let stages = self.config.stages_per_lane;
        let sample_rate = self.config.sample_rate_hz;
        let stereo_offset = self.config.stereo_phase_offset;

        let mut wet_sum_l = 0.0;
        let mut wet_sum_r = 0.0;
        let mut weight_sum_l = 0.0;
        let mut weight_sum_r = 0.0;

        let mut idx = 0;
        while idx < lane_count {
            let state_l = self.compute_lane_state(idx, 0.0);
            let coeff_l = allpass_coeff(state_l.cutoff_hz, sample_rate);
            let lane_out_l = self.lanes_left[idx].process(driven_l, stages, coeff_l);
            wet_sum_l += lane_out_l * state_l.window_weight;
            weight_sum_l += state_l.window_weight;
            self.telemetry.lanes_left[idx] = state_l;

            let state_r = self.compute_lane_state(idx, stereo_offset);
            let coeff_r = allpass_coeff(state_r.cutoff_hz, sample_rate);
            let lane_out_r = self.lanes_right[idx].process(driven_r, stages, coeff_r);
            wet_sum_r += lane_out_r * state_r.window_weight;
            weight_sum_r += state_r.window_weight;
            self.telemetry.lanes_right[idx] = state_r;

            idx += 1;
        }

        let mut clear_idx = lane_count;
        while clear_idx < MAX_LANES {
            self.telemetry.lanes_left[clear_idx] = LaneTelemetry::zeroed();
            self.telemetry.lanes_right[clear_idx] = LaneTelemetry::zeroed();
            clear_idx += 1;
        }

        let norm_wet_l = if weight_sum_l > 1.0e-9 {
            wet_sum_l / weight_sum_l
        } else {
            0.0
        };
        let norm_wet_r = if weight_sum_r > 1.0e-9 {
            wet_sum_r / weight_sum_r
        } else {
            0.0
        };

        self.feedback_left = flush_denormal(tanh_approx(norm_wet_l));
        self.feedback_right = flush_denormal(tanh_approx(norm_wet_r));

        let dry_mix = 1.0 - self.config.dry_wet;
        let wet_mix = self.config.dry_wet;
        let gain = self.config.output_gain_linear;

        let out_l = flush_denormal(sanitize_sample(
            (dry_l * dry_mix + norm_wet_l * wet_mix) * gain,
        ));
        let out_r = flush_denormal(sanitize_sample(
            (dry_r * dry_mix + norm_wet_r * wet_mix) * gain,
        ));

        let abs_l = abs_f64(out_l);
        let abs_r = abs_f64(out_r);
        if abs_l > self.telemetry.left_peak {
            self.telemetry.left_peak = abs_l;
        }
        if abs_r > self.telemetry.right_peak {
            self.telemetry.right_peak = abs_r;
        }
        self.telemetry.master_phase = self.master_phase;
        self.telemetry.left_weight_sum = weight_sum_l;
        self.telemetry.right_weight_sum = weight_sum_r;
        self.telemetry.feedback_left = self.feedback_left;
        self.telemetry.feedback_right = self.feedback_right;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        let phase_step = self.config.rate_hz / sample_rate;
        let signed_step = match self.config.direction {
            SweepDirection::Rising => phase_step,
            SweepDirection::Falling => -phase_step,
        };
        self.master_phase = wrap_unit(self.master_phase + signed_step);

        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), PhaserError> {
        if left.len() != right.len() {
            return Err(PhaserError::InvalidBufferLength);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }
}

pub fn gaussian_shepard_weight(phase: f64, sigma: f64) -> f64 {
    let p = wrap_unit(phase);
    let s = clamp_f64(sigma, MIN_SIGMA, MAX_SIGMA);
    let centered = (p - 0.5) / s;
    let gauss = exp_approx(-0.5 * centered * centered);
    let taper = sin_approx(PI_F64 * p);
    let clamped_taper = clamp_f64(taper, 0.0, 1.0);
    gauss * clamped_taper
}

pub fn allpass_coeff(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let ratio = clamp_f64(cutoff_hz / sample_rate_hz, 1.0e-5, NYQUIST_SAFETY_RATIO);
    let t = tan_approx(PI_F64 * ratio);
    let coeff = (t - 1.0) / (t + 1.0);
    clamp_f64(coeff, -MAX_ALLPASS_COEFF, MAX_ALLPASS_COEFF)
}

fn sanitize_sample(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

fn flush_denormal(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_GUARD {
        0.0
    } else {
        value
    }
}

fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

fn clamp_f64(value: f64, lo: f64, hi: f64) -> f64 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

fn floor_to_i64(value: f64) -> i64 {
    let trunc = value as i64;
    if (trunc as f64) > value {
        trunc - 1
    } else {
        trunc
    }
}

fn wrap_unit(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    let wrapped = value - (floor_to_i64(value) as f64);
    if wrapped >= 1.0 || wrapped < 0.0 {
        0.0
    } else {
        wrapped
    }
}

fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f64(x, -80.0, 80.0);
    let k_real = clamped * INV_LN2_F64;
    let k = floor_to_i64(k_real + 0.5);
    let r = clamped - (k as f64) * LN2_F64;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * (0.5
            + r * (1.0 / 6.0
                + r * (1.0 / 24.0 + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r / 5_040.0)))));
    let scale = pow2_int(k);
    poly * scale
}

fn pow2_int(exp: i64) -> f64 {
    let clamped = if exp < -120 {
        -120
    } else if exp > 120 {
        120
    } else {
        exp
    };
    let mut result = 1.0;
    let mut base = if clamped >= 0 { 2.0 } else { 0.5 };
    let mut rem = if clamped >= 0 { clamped } else { -clamped } as u64;
    while rem > 0 {
        if (rem & 1) == 1 {
            result *= base;
        }
        base *= base;
        rem >>= 1;
    }
    result
}

fn exp2_approx(x: f64) -> f64 {
    exp_approx(x * LN2_F64)
}

fn sin_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let cycles = floor_to_i64((x + PI_F64) / TAU_F64) as f64;
    let mut r = x - cycles * TAU_F64;
    if r > HALF_PI_F64 {
        r = PI_F64 - r;
    } else if r < -HALF_PI_F64 {
        r = -PI_F64 - r;
    }
    let r2 = r * r;
    r * (1.0
        - r2 * (1.0 / 6.0
            - r2 * (1.0 / 120.0
                - r2 * (1.0 / 5_040.0 - r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))))
}

fn cos_approx(x: f64) -> f64 {
    sin_approx(x + HALF_PI_F64)
}

fn tan_approx(x: f64) -> f64 {
    let s = sin_approx(x);
    let c = cos_approx(x);
    if abs_f64(c) < 1.0e-7 {
        if s >= 0.0 { 1.0e7 } else { -1.0e7 }
    } else {
        s / c
    }
}

fn tanh_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 4.0 {
        return 1.0;
    }
    if x <= -4.0 {
        return -1.0;
    }
    let x2 = x * x;
    let num = x * (135_135.0 + x2 * (17_325.0 + x2 * (378.0 + x2)));
    let den = 135_135.0 + x2 * (62_370.0 + x2 * (3_150.0 + x2 * 28.0));
    clamp_f64(num / den, -1.0, 1.0)
}

#[cfg(test)]
mod tests;
