#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MAX_STAGES: usize = 8;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_Q: f64 = 0.1;
const MAX_Q: f64 = 20.0;
const MAX_OUTPUT_GAIN: f64 = 4.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const STABILITY_MARGIN: f64 = 1.0e-12;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4: f64 = core::f64::consts::FRAC_PI_4;
const FRAC_PI_6: f64 = core::f64::consts::FRAC_PI_6;
const LN_2: f64 = core::f64::consts::LN_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseRotatorError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidStageIndex,
    InvalidFrequency,
    InvalidQ,
    InvalidCoefficient,
    InvalidMix,
    InvalidGain,
    InvalidBufferLength,
    NonFiniteInput,
}

impl PhaseRotatorError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 8000 至 384000 Hz 范围内",
            Self::InvalidStageCount => "全通级联级数必须在 1 至 8 之间",
            Self::InvalidStageIndex => "全通级索引超出当前级数范围",
            Self::InvalidFrequency => "全通频率必须为有限正数且严格低于奈奎斯特频率",
            Self::InvalidQ => "二阶全通品质因数必须在 0.1 至 20.0 之间",
            Self::InvalidCoefficient => "全通滤波器系数无效或超出稳定单位圆范围",
            Self::InvalidMix => "干湿混合比例必须在 0.0 至 1.0 之间",
            Self::InvalidGain => "输出增益必须为有限数值且处于 0.0 至 4.0 范围内",
            Self::InvalidBufferLength => "立体声处理缓冲区的左右声道长度不一致",
            Self::NonFiniteInput => "输入音频采样包含非有限数值",
        }
    }
}

impl fmt::Display for PhaseRotatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Error for PhaseRotatorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterOrder {
    FirstOrder,
    SecondOrder,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageConfig {
    pub enabled: bool,
    pub order: FilterOrder,
    pub frequency_hz: f64,
    pub q: f64,
}

impl StageConfig {
    pub fn first_order(frequency_hz: f64) -> Self {
        Self {
            enabled: true,
            order: FilterOrder::FirstOrder,
            frequency_hz,
            q: 0.7071067811865476,
        }
    }

    pub fn second_order(frequency_hz: f64, q: f64) -> Self {
        Self {
            enabled: true,
            order: FilterOrder::SecondOrder,
            frequency_hz,
            q,
        }
    }

    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), PhaseRotatorError> {
        validate_sample_rate(sample_rate_hz)?;
        let nyquist = sample_rate_hz * 0.5;
        if !self.frequency_hz.is_finite()
            || self.frequency_hz <= 0.0
            || self.frequency_hz >= nyquist
        {
            return Err(PhaseRotatorError::InvalidFrequency);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(PhaseRotatorError::InvalidQ);
        }
        Ok(())
    }
}

impl Default for StageConfig {
    fn default() -> Self {
        Self::first_order(200.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseRotatorConfig {
    pub sample_rate_hz: f64,
    pub stage_count: usize,
    pub stages: [StageConfig; MAX_STAGES],
    pub wet_mix: f64,
    pub output_gain_linear: f64,
    pub bypass: bool,
    pub invert_phase: bool,
}

impl PhaseRotatorConfig {
    pub fn vocal_default(sample_rate_hz: f64) -> Self {
        let freqs = [110.0, 180.0, 290.0, 460.0, 720.0, 1120.0, 1750.0, 2600.0];
        let mut stages = [StageConfig::default(); MAX_STAGES];
        let mut i = 0;
        while i < MAX_STAGES {
            stages[i] = StageConfig::first_order(freqs[i]);
            i += 1;
        }
        Self {
            sample_rate_hz,
            stage_count: 4,
            stages,
            wet_mix: 1.0,
            output_gain_linear: 1.0,
            bypass: false,
            invert_phase: false,
        }
    }

    pub fn broadcast_tight(sample_rate_hz: f64) -> Self {
        let mut cfg = Self::vocal_default(sample_rate_hz);
        cfg.stage_count = 6;
        cfg.stages[0] = StageConfig::first_order(95.0);
        cfg.stages[1] = StageConfig::second_order(160.0, 0.7071067811865476);
        cfg.stages[2] = StageConfig::first_order(260.0);
        cfg.stages[3] = StageConfig::second_order(420.0, 0.8);
        cfg.stages[4] = StageConfig::first_order(680.0);
        cfg.stages[5] = StageConfig::second_order(1100.0, 0.7071067811865476);
        cfg
    }

    pub fn second_order_cascade(
        sample_rate_hz: f64,
        stage_count: usize,
        base_hz: f64,
        ratio: f64,
        q: f64,
    ) -> Result<Self, PhaseRotatorError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_stage_count(stage_count)?;
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err(PhaseRotatorError::InvalidFrequency);
        }
        let mut cfg = Self::vocal_default(sample_rate_hz);
        cfg.stage_count = stage_count;
        let mut f = base_hz;
        let mut i = 0;
        while i < stage_count {
            let stage = StageConfig::second_order(f, q);
            stage.validate(sample_rate_hz)?;
            cfg.stages[i] = stage;
            f *= ratio;
            i += 1;
        }
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), PhaseRotatorError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_stage_count(self.stage_count)?;
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(PhaseRotatorError::InvalidMix);
        }
        if !self.output_gain_linear.is_finite()
            || self.output_gain_linear < 0.0
            || self.output_gain_linear > MAX_OUTPUT_GAIN
        {
            return Err(PhaseRotatorError::InvalidGain);
        }
        let mut i = 0;
        while i < self.stage_count {
            self.stages[i].validate(self.sample_rate_hz)?;
            i += 1;
        }
        Ok(())
    }
}

impl Default for PhaseRotatorConfig {
    fn default() -> Self {
        Self::vocal_default(48_000.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageCoefficients {
    pub order: FilterOrder,
    pub a1: f64,
    pub a2: f64,
    pub enabled: bool,
}

impl StageCoefficients {
    pub fn bypass(order: FilterOrder) -> Self {
        Self {
            order,
            a1: 0.0,
            a2: 0.0,
            enabled: false,
        }
    }

    pub fn from_stage(stage: StageConfig, sample_rate_hz: f64) -> Result<Self, PhaseRotatorError> {
        stage.validate(sample_rate_hz)?;
        let coeffs = match stage.order {
            FilterOrder::FirstOrder => {
                let k = tan_f64(PI * stage.frequency_hz / sample_rate_hz);
                if !k.is_finite() || k <= 0.0 {
                    return Err(PhaseRotatorError::InvalidCoefficient);
                }
                let a = (k - 1.0) / (k + 1.0);
                Self {
                    order: FilterOrder::FirstOrder,
                    a1: a,
                    a2: 0.0,
                    enabled: stage.enabled,
                }
            }
            FilterOrder::SecondOrder => {
                let w0 = TAU * stage.frequency_hz / sample_rate_hz;
                let cos_w0 = cos_f64(w0);
                let sin_w0 = sin_f64(w0);
                let alpha = sin_w0 / (2.0 * stage.q);
                let a0 = 1.0 + alpha;
                if !a0.is_finite() || a0.abs() < STABILITY_MARGIN {
                    return Err(PhaseRotatorError::InvalidCoefficient);
                }
                let a1 = (-2.0 * cos_w0) / a0;
                let a2 = (1.0 - alpha) / a0;
                Self {
                    order: FilterOrder::SecondOrder,
                    a1,
                    a2,
                    enabled: stage.enabled,
                }
            }
        };
        coeffs.validate_stability()?;
        Ok(coeffs)
    }

    pub fn validate_stability(&self) -> Result<(), PhaseRotatorError> {
        if !self.a1.is_finite() || !self.a2.is_finite() {
            return Err(PhaseRotatorError::InvalidCoefficient);
        }
        match self.order {
            FilterOrder::FirstOrder => {
                if self.a1.abs() >= 1.0 - STABILITY_MARGIN {
                    return Err(PhaseRotatorError::InvalidCoefficient);
                }
            }
            FilterOrder::SecondOrder => {
                if self.a2.abs() >= 1.0 - STABILITY_MARGIN {
                    return Err(PhaseRotatorError::InvalidCoefficient);
                }
                if self.a1.abs() >= (1.0 + self.a2) - STABILITY_MARGIN {
                    return Err(PhaseRotatorError::InvalidCoefficient);
                }
            }
        }
        Ok(())
    }

    pub fn frequency_response(&self, freq_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
        if !self.enabled {
            return (1.0, 0.0);
        }
        let w = TAU * freq_hz / sample_rate_hz;
        let cos_w = cos_f64(w);
        let sin_w = sin_f64(w);
        match self.order {
            FilterOrder::FirstOrder => {
                let a = self.a1;
                let num_re = a + cos_w;
                let num_im = -sin_w;
                let den_re = 1.0 + a * cos_w;
                let den_im = -a * sin_w;
                complex_div(num_re, num_im, den_re, den_im)
            }
            FilterOrder::SecondOrder => {
                let cos_2w = cos_f64(2.0 * w);
                let sin_2w = sin_f64(2.0 * w);
                let num_re = self.a2 + self.a1 * cos_w + cos_2w;
                let num_im = -self.a1 * sin_w - sin_2w;
                let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
                let den_im = -self.a1 * sin_w - self.a2 * sin_2w;
                complex_div(num_re, num_im, den_re, den_im)
            }
        }
    }

    pub fn magnitude_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let (re, im) = self.frequency_response(freq_hz, sample_rate_hz);
        hypot_f64(re, im)
    }

    pub fn phase_rad_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let (re, im) = self.frequency_response(freq_hz, sample_rate_hz);
        atan2_f64(im, re)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AllpassStageState {
    z1: f64,
    z2: f64,
}

impl AllpassStageState {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64, coeffs: StageCoefficients) -> f64 {
        if !coeffs.enabled {
            return input;
        }
        match coeffs.order {
            FilterOrder::FirstOrder => {
                let a = coeffs.a1;
                let output = a * input + self.z1;
                self.z1 = flush_denormal(input - a * output);
                self.z2 = 0.0;
                flush_denormal(output)
            }
            FilterOrder::SecondOrder => {
                let a1 = coeffs.a1;
                let a2 = coeffs.a2;
                let output = a2 * input + self.z1;
                self.z1 = flush_denormal(a1 * input - a1 * output + self.z2);
                self.z2 = flush_denormal(input - a2 * output);
                flush_denormal(output)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ChannelRotatorState {
    stages: [AllpassStageState; MAX_STAGES],
}

impl ChannelRotatorState {
    pub fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_STAGES {
            self.stages[i].reset();
            i += 1;
        }
    }

    #[inline]
    fn process_sample(
        &mut self,
        input: f64,
        coeffs: &[StageCoefficients; MAX_STAGES],
        stage_count: usize,
    ) -> f64 {
        let mut sample = input;
        let mut i = 0;
        while i < stage_count {
            sample = self.stages[i].process_sample(sample, coeffs[i]);
            i += 1;
        }
        sample
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoPhaseRotator {
    config: PhaseRotatorConfig,
    coeffs: [StageCoefficients; MAX_STAGES],
    left: ChannelRotatorState,
    right: ChannelRotatorState,
}

impl StereoPhaseRotator {
    pub fn new(config: PhaseRotatorConfig) -> Result<Self, PhaseRotatorError> {
        let coeffs = compute_all_coeffs(&config)?;
        Ok(Self {
            config,
            coeffs,
            left: ChannelRotatorState::default(),
            right: ChannelRotatorState::default(),
        })
    }

    pub fn config(&self) -> &PhaseRotatorConfig {
        &self.config
    }

    pub fn stage_coefficients(&self, index: usize) -> Result<StageCoefficients, PhaseRotatorError> {
        if index >= self.config.stage_count {
            return Err(PhaseRotatorError::InvalidStageIndex);
        }
        Ok(self.coeffs[index])
    }

    pub fn reconfigure(&mut self, config: PhaseRotatorConfig) -> Result<(), PhaseRotatorError> {
        let coeffs = compute_all_coeffs(&config)?;
        self.config = config;
        self.coeffs = coeffs;
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), PhaseRotatorError> {
        let mut next = self.config;
        next.sample_rate_hz = sample_rate_hz;
        self.reconfigure(next)
    }

    pub fn set_stage_count(&mut self, stage_count: usize) -> Result<(), PhaseRotatorError> {
        let mut next = self.config;
        next.stage_count = stage_count;
        self.reconfigure(next)
    }

    pub fn set_stage(&mut self, index: usize, stage: StageConfig) -> Result<(), PhaseRotatorError> {
        if index >= self.config.stage_count {
            return Err(PhaseRotatorError::InvalidStageIndex);
        }
        let coeff = StageCoefficients::from_stage(stage, self.config.sample_rate_hz)?;
        self.config.stages[index] = stage;
        self.coeffs[index] = coeff;
        Ok(())
    }

    pub fn set_wet_mix(&mut self, wet_mix: f64) -> Result<(), PhaseRotatorError> {
        if !wet_mix.is_finite() || wet_mix < 0.0 || wet_mix > 1.0 {
            return Err(PhaseRotatorError::InvalidMix);
        }
        self.config.wet_mix = wet_mix;
        Ok(())
    }

    pub fn set_output_gain_linear(&mut self, gain: f64) -> Result<(), PhaseRotatorError> {
        if !gain.is_finite() || gain < 0.0 || gain > MAX_OUTPUT_GAIN {
            return Err(PhaseRotatorError::InvalidGain);
        }
        self.config.output_gain_linear = gain;
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn set_invert_phase(&mut self, invert_phase: bool) {
        self.config.invert_phase = invert_phase;
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    #[inline]
    pub fn process_sample_mono(&mut self, input: f64) -> f64 {
        let wet = self
            .left
            .process_sample(input, &self.coeffs, self.config.stage_count);
        if self.config.bypass {
            return input;
        }
        let sign = if self.config.invert_phase { -1.0 } else { 1.0 };
        let blended = input * (1.0 - self.config.wet_mix) + wet * self.config.wet_mix;
        blended * self.config.output_gain_linear * sign
    }

    #[inline]
    pub fn process_frame_stereo(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        let wet_l = self
            .left
            .process_sample(left_in, &self.coeffs, self.config.stage_count);
        let wet_r = self
            .right
            .process_sample(right_in, &self.coeffs, self.config.stage_count);
        if self.config.bypass {
            return (left_in, right_in);
        }
        let sign = if self.config.invert_phase { -1.0 } else { 1.0 };
        let dry_mix = 1.0 - self.config.wet_mix;
        let out_l = (left_in * dry_mix + wet_l * self.config.wet_mix)
            * self.config.output_gain_linear
            * sign;
        let out_r = (right_in * dry_mix + wet_r * self.config.wet_mix)
            * self.config.output_gain_linear
            * sign;
        (out_l, out_r)
    }

    pub fn process_frame_stereo_checked(
        &mut self,
        left_in: f64,
        right_in: f64,
    ) -> Result<(f64, f64), PhaseRotatorError> {
        if !left_in.is_finite() || !right_in.is_finite() {
            return Err(PhaseRotatorError::NonFiniteInput);
        }
        Ok(self.process_frame_stereo(left_in, right_in))
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), PhaseRotatorError> {
        if left.len() != right.len() {
            return Err(PhaseRotatorError::InvalidBufferLength);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_frame_stereo_checked(left[i], right[i])?;
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_stereo_blocks(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(), PhaseRotatorError> {
        if left_in.len() != right_in.len()
            || left_in.len() != left_out.len()
            || right_in.len() != right_out.len()
        {
            return Err(PhaseRotatorError::InvalidBufferLength);
        }
        let mut i = 0;
        while i < left_in.len() {
            let (out_l, out_r) = self.process_frame_stereo_checked(left_in[i], right_in[i])?;
            left_out[i] = out_l;
            right_out[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_stereo_f32_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PhaseRotatorError> {
        if left.len() != right.len() {
            return Err(PhaseRotatorError::InvalidBufferLength);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) =
                self.process_frame_stereo_checked(left[i] as f64, right[i] as f64)?;
            left[i] = out_l as f32;
            right[i] = out_r as f32;
            i += 1;
        }
        Ok(())
    }

    pub fn cascade_frequency_response(&self, freq_hz: f64) -> (f64, f64) {
        let mut re = 1.0;
        let mut im = 0.0;
        let mut i = 0;
        while i < self.config.stage_count {
            let (sr, si) = self.coeffs[i].frequency_response(freq_hz, self.config.sample_rate_hz);
            let next_re = re * sr - im * si;
            let next_im = re * si + im * sr;
            re = next_re;
            im = next_im;
            i += 1;
        }
        if self.config.invert_phase {
            re = -re;
            im = -im;
        }
        (re, im)
    }

    pub fn cascade_magnitude_at(&self, freq_hz: f64) -> f64 {
        let (re, im) = self.cascade_frequency_response(freq_hz);
        hypot_f64(re, im)
    }

    pub fn cascade_phase_rad_at(&self, freq_hz: f64) -> f64 {
        let (re, im) = self.cascade_frequency_response(freq_hz);
        atan2_f64(im, re)
    }

    pub fn cascade_group_delay_samples_at(&self, freq_hz: f64) -> f64 {
        let df = (self.config.sample_rate_hz * 1.0e-5).max(0.01);
        let f_lo = (freq_hz - df).max(1.0);
        let f_hi = (freq_hz + df).min(self.config.sample_rate_hz * 0.5 - 1.0);
        if f_hi <= f_lo {
            return 0.0;
        }
        let (lo_re, lo_im) = self.cascade_frequency_response(f_lo);
        let (hi_re, hi_im) = self.cascade_frequency_response(f_hi);
        let (d_re, d_im) = complex_div(hi_re, hi_im, lo_re, lo_im);
        let d_phase = atan2_f64(d_im, d_re);
        let d_omega = TAU * (f_hi - f_lo) / self.config.sample_rate_hz;
        -d_phase / d_omega
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PeakAsymmetryMetrics {
    pub positive_peak: f64,
    pub negative_peak: f64,
    pub max_abs_peak: f64,
    pub rms: f64,
    pub crest_factor: f64,
    pub asymmetry_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AsymmetryImprovement {
    pub before: PeakAsymmetryMetrics,
    pub after: PeakAsymmetryMetrics,
    pub peak_reduction_ratio: f64,
    pub peak_reduction_db: f64,
    pub asymmetry_reduction: f64,
}

pub fn measure_peak_asymmetry(samples: &[f64]) -> PeakAsymmetryMetrics {
    if samples.is_empty() {
        return PeakAsymmetryMetrics::default();
    }
    let mut pos = 0.0_f64;
    let mut neg = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut i = 0;
    while i < samples.len() {
        let s = samples[i];
        if s > pos {
            pos = s;
        }
        if s < 0.0 && -s > neg {
            neg = -s;
        }
        sum_sq += s * s;
        i += 1;
    }
    let max_abs_peak = if pos >= neg { pos } else { neg };
    let rms = sqrt_f64(sum_sq / (samples.len() as f64));
    let crest_factor = if rms > 1.0e-12 {
        max_abs_peak / rms
    } else {
        0.0
    };
    let peak_sum = pos + neg;
    let asymmetry_ratio = if peak_sum > 1.0e-12 {
        (pos - neg).abs() / peak_sum
    } else {
        0.0
    };
    PeakAsymmetryMetrics {
        positive_peak: pos,
        negative_peak: neg,
        max_abs_peak,
        rms,
        crest_factor,
        asymmetry_ratio,
    }
}

pub fn measure_stereo_peak_asymmetry(
    left: &[f64],
    right: &[f64],
) -> (PeakAsymmetryMetrics, PeakAsymmetryMetrics) {
    (measure_peak_asymmetry(left), measure_peak_asymmetry(right))
}

pub fn evaluate_asymmetry_improvement(before: &[f64], after: &[f64]) -> AsymmetryImprovement {
    let b = measure_peak_asymmetry(before);
    let a = measure_peak_asymmetry(after);
    let peak_reduction_ratio = if b.max_abs_peak > 1.0e-12 {
        a.max_abs_peak / b.max_abs_peak
    } else {
        1.0
    };
    let peak_reduction_db = if b.max_abs_peak > 1.0e-12 && a.max_abs_peak > 1.0e-12 {
        20.0 * ln_f64(b.max_abs_peak / a.max_abs_peak) / ln_f64(10.0)
    } else {
        0.0
    };
    AsymmetryImprovement {
        before: b,
        after: a,
        peak_reduction_ratio,
        peak_reduction_db,
        asymmetry_reduction: b.asymmetry_ratio - a.asymmetry_ratio,
    }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), PhaseRotatorError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(PhaseRotatorError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_stage_count(stage_count: usize) -> Result<(), PhaseRotatorError> {
    if stage_count == 0 || stage_count > MAX_STAGES {
        return Err(PhaseRotatorError::InvalidStageCount);
    }
    Ok(())
}

fn compute_all_coeffs(
    config: &PhaseRotatorConfig,
) -> Result<[StageCoefficients; MAX_STAGES], PhaseRotatorError> {
    config.validate()?;
    let mut coeffs = [StageCoefficients::bypass(FilterOrder::FirstOrder); MAX_STAGES];
    let mut i = 0;
    while i < config.stage_count {
        coeffs[i] = StageCoefficients::from_stage(config.stages[i], config.sample_rate_hz)?;
        i += 1;
    }
    Ok(coeffs)
}

#[inline]
fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[inline]
fn complex_div(ar: f64, ai: f64, br: f64, bi: f64) -> (f64, f64) {
    let denom = br * br + bi * bi;
    if denom < 1.0e-30 {
        return (0.0, 0.0);
    }
    ((ar * br + ai * bi) / denom, (ai * br - ar * bi) / denom)
}

fn wrap_pi(mut x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let turns = (x / TAU) as i64;
    x -= (turns as f64) * TAU;
    while x > PI {
        x -= TAU;
    }
    while x < -PI {
        x += TAU;
    }
    x
}

fn sin_poly(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1;
    while n <= 9 {
        let d = ((2 * n) * (2 * n + 1)) as f64;
        term = -term * x2 / d;
        sum += term;
        n += 1;
    }
    sum
}

fn cos_poly(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 9 {
        let d = ((2 * n - 1) * (2 * n)) as f64;
        term = -term * x2 / d;
        sum += term;
        n += 1;
    }
    sum
}

pub(crate) fn sin_f64(x: f64) -> f64 {
    let r = wrap_pi(x);
    let abs_r = r.abs();
    let sign = if r < 0.0 { -1.0 } else { 1.0 };
    if abs_r <= FRAC_PI_4 {
        sign * sin_poly(abs_r)
    } else if abs_r <= 3.0 * FRAC_PI_4 {
        sign * cos_poly(abs_r - FRAC_PI_2)
    } else {
        sign * sin_poly(PI - abs_r)
    }
}

pub(crate) fn cos_f64(x: f64) -> f64 {
    let r = wrap_pi(x).abs();
    if r <= FRAC_PI_4 {
        cos_poly(r)
    } else if r <= 3.0 * FRAC_PI_4 {
        -sin_poly(r - FRAC_PI_2)
    } else {
        -cos_poly(PI - r)
    }
}

fn tan_f64(x: f64) -> f64 {
    let c = cos_f64(x);
    if c.abs() < 1.0e-15 {
        return f64::INFINITY;
    }
    sin_f64(x) / c
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut val = x;
    let mut scale = 1.0_f64;
    while val >= 4.0 {
        val *= 0.25;
        scale *= 2.0;
    }
    while val < 0.25 {
        val *= 4.0;
        scale *= 0.5;
    }
    let mut guess = 0.5 * (val + 1.0);
    let mut i = 0;
    while i < 12 {
        guess = 0.5 * (guess + val / guess);
        i += 1;
    }
    guess * scale
}

fn hypot_f64(re: f64, im: f64) -> f64 {
    let ar = re.abs();
    let ai = im.abs();
    let (hi, lo) = if ar >= ai { (ar, ai) } else { (ai, ar) };
    if hi == 0.0 {
        return 0.0;
    }
    let r = lo / hi;
    hi * sqrt_f64(1.0 + r * r)
}

fn atan_unit(x: f64) -> f64 {
    let sqrt3 = 1.7320508075688772;
    let tan_pi_12 = 0.2679491924311227;
    if x > tan_pi_12 {
        let reduced = (sqrt3 * x - 1.0) / (sqrt3 + x);
        FRAC_PI_6 + atan_series(reduced)
    } else {
        atan_series(x)
    }
}

fn atan_series(x: f64) -> f64 {
    let x2 = x * x;
    let mut pow = x;
    let mut sum = x;
    let mut n = 1;
    while n <= 16 {
        pow = -pow * x2;
        sum += pow / ((2 * n + 1) as f64);
        n += 1;
    }
    sum
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x == 0.0 {
        if y > 0.0 {
            return FRAC_PI_2;
        } else if y < 0.0 {
            return -FRAC_PI_2;
        }
        return 0.0;
    }
    let abs_y = y.abs();
    let abs_x = x.abs();
    let base = if abs_y <= abs_x {
        atan_unit(abs_y / abs_x)
    } else {
        FRAC_PI_2 - atan_unit(abs_x / abs_y)
    };
    if x > 0.0 {
        if y >= 0.0 { base } else { -base }
    } else if y >= 0.0 {
        PI - base
    } else {
        base - PI
    }
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NAN;
    }
    let mut val = x;
    let mut k = 0_i32;
    while val >= 1.4142135623730951 {
        val *= 0.5;
        k += 1;
    }
    while val < 0.7071067811865476 {
        val *= 2.0;
        k -= 1;
    }
    let u = (val - 1.0) / (val + 1.0);
    let u2 = u * u;
    let mut pow = u;
    let mut sum = u;
    let mut n = 1;
    while n <= 14 {
        pow *= u2;
        sum += pow / ((2 * n + 1) as f64);
        n += 1;
    }
    2.0 * sum + (k as f64) * LN_2
}

#[cfg(test)]
mod tests;
