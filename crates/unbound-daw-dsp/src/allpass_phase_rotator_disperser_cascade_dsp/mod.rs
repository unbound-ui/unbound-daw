#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, LN_2, LN_10, PI, SQRT_2, TAU};
use core::fmt;

const MAX_STAGES: usize = 16;
const MIN_STAGES: usize = 1;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_FREQ_HZ: f64 = 10.0;
const NYQUIST_SAFETY_RATIO: f64 = 0.485;
const MIN_Q: f64 = 0.1;
const MAX_Q: f64 = 24.0;
const MIN_SPREAD_RATIO: f64 = 0.25;
const MAX_SPREAD_RATIO: f64 = 4.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const DENORMAL_DITHER_AMP: f64 = 1.0e-28;
const RMS_FLOOR: f64 = 1.0e-12;
const PEAK_FLOOR: f64 = 1.0e-12;
const TAN_FRAC_PI_8: f64 = 0.4142135623730950488;
const TAN_FRAC_PI_16: f64 = 0.1989123673796580069;
const FRAC_PI_8: f64 = 0.3926990816987241548;

pub fn max_cascade_stages() -> usize {
    MAX_STAGES
}

pub fn min_cascade_stages() -> usize {
    MIN_STAGES
}

pub fn denormal_flush_threshold() -> f64 {
    DENORMAL_THRESHOLD
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllpassError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidFrequency,
    InvalidQualityFactor,
    InvalidSpreadRatio,
    InvalidMixRatio,
    InvalidStageIndex,
    NonFiniteInput,
    EmptyBuffer,
    ChannelMismatch,
}

impl AllpassError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为 8000 至 384000 Hz 之间的有限数值",
            Self::InvalidStageCount => "全通级联级数无效：必须位于 1 至 16 级之间",
            Self::InvalidFrequency => "中心或转折频率无效：必须位于 10 Hz 至安全奈奎斯特上限之间",
            Self::InvalidQualityFactor => "品质因数无效：必须为 0.1 至 24.0 之间的有限数值",
            Self::InvalidSpreadRatio => "级间频率展宽倍率无效：必须位于 0.25 至 4.0 之间",
            Self::InvalidMixRatio => "干湿混合比例无效：必须位于 0.0 至 1.0 之间",
            Self::InvalidStageIndex => "全通级索引越界：超出当前启用的级联级数范围",
            Self::NonFiniteInput => "输入信号或参数包含非有限浮点数值",
            Self::EmptyBuffer => "用于分析或处理的音频缓冲区为空",
            Self::ChannelMismatch => "双声道左右缓冲区长度不一致",
        }
    }
}

impl fmt::Display for AllpassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for AllpassError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllpassOrder {
    FirstOrder,
    SecondOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CascadeDistribution {
    Uniform,
    GeometricSpread,
    HarmonicSpread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolarityMode {
    Normal,
    Inverted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DenormalGuardMode {
    FlushToZero,
    AlternatingDcBias,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AllpassStageConfig {
    pub order: AllpassOrder,
    pub frequency_hz: f64,
    pub quality_factor: f64,
    pub enabled: bool,
}

impl AllpassStageConfig {
    pub fn first_order(frequency_hz: f64) -> Self {
        Self {
            order: AllpassOrder::FirstOrder,
            frequency_hz,
            quality_factor: 0.7071067811865476,
            enabled: true,
        }
    }

    pub fn second_order(frequency_hz: f64, quality_factor: f64) -> Self {
        Self {
            order: AllpassOrder::SecondOrder,
            frequency_hz,
            quality_factor,
            enabled: true,
        }
    }

    pub fn bypassed() -> Self {
        Self {
            order: AllpassOrder::FirstOrder,
            frequency_hz: 200.0,
            quality_factor: 0.7071067811865476,
            enabled: false,
        }
    }

    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), AllpassError> {
        validate_sample_rate(sample_rate_hz)?;
        if !self.enabled {
            return Ok(());
        }
        validate_frequency(self.frequency_hz, sample_rate_hz)?;
        if self.order == AllpassOrder::SecondOrder {
            validate_quality_factor(self.quality_factor)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CascadeConfig {
    pub sample_rate_hz: f64,
    pub stage_count: usize,
    pub stages: [AllpassStageConfig; MAX_STAGES],
    pub polarity: PolarityMode,
    pub wet_mix: f64,
    pub denormal_guard: DenormalGuardMode,
}

impl CascadeConfig {
    pub fn uniform(
        sample_rate_hz: f64,
        stage_count: usize,
        order: AllpassOrder,
        frequency_hz: f64,
        quality_factor: f64,
    ) -> Result<Self, AllpassError> {
        Self::distributed(
            sample_rate_hz,
            stage_count,
            order,
            frequency_hz,
            quality_factor,
            1.0,
            CascadeDistribution::Uniform,
        )
    }

    pub fn distributed(
        sample_rate_hz: f64,
        stage_count: usize,
        order: AllpassOrder,
        base_frequency_hz: f64,
        quality_factor: f64,
        spread_ratio: f64,
        distribution: CascadeDistribution,
    ) -> Result<Self, AllpassError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_stage_count(stage_count)?;
        validate_frequency(base_frequency_hz, sample_rate_hz)?;
        if order == AllpassOrder::SecondOrder {
            validate_quality_factor(quality_factor)?;
        }
        if !spread_ratio.is_finite()
            || spread_ratio < MIN_SPREAD_RATIO
            || spread_ratio > MAX_SPREAD_RATIO
        {
            return Err(AllpassError::InvalidSpreadRatio);
        }

        let nyquist_limit = sample_rate_hz * NYQUIST_SAFETY_RATIO;
        let mut stages = [AllpassStageConfig::bypassed(); MAX_STAGES];
        let mut idx = 0usize;
        while idx < stage_count {
            let raw_freq = match distribution {
                CascadeDistribution::Uniform => base_frequency_hz,
                CascadeDistribution::GeometricSpread => {
                    base_frequency_hz * pow_usize(spread_ratio, idx)
                }
                CascadeDistribution::HarmonicSpread => {
                    base_frequency_hz * (1.0 + (idx as f64) * (spread_ratio - 1.0))
                }
            };
            let clamped_freq = clamp_f64(raw_freq, MIN_FREQ_HZ, nyquist_limit);
            stages[idx] = AllpassStageConfig {
                order,
                frequency_hz: clamped_freq,
                quality_factor,
                enabled: true,
            };
            idx += 1;
        }

        let config = Self {
            sample_rate_hz,
            stage_count,
            stages,
            polarity: PolarityMode::Normal,
            wet_mix: 1.0,
            denormal_guard: DenormalGuardMode::Hybrid,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn vocal_phase_rotator(sample_rate_hz: f64) -> Result<Self, AllpassError> {
        Self::distributed(
            sample_rate_hz,
            4,
            AllpassOrder::FirstOrder,
            140.0,
            0.7071067811865476,
            1.45,
            CascadeDistribution::GeometricSpread,
        )
    }

    pub fn brass_symmetrizer(sample_rate_hz: f64) -> Result<Self, AllpassError> {
        Self::distributed(
            sample_rate_hz,
            6,
            AllpassOrder::SecondOrder,
            180.0,
            0.95,
            1.32,
            CascadeDistribution::GeometricSpread,
        )
    }

    pub fn transient_disperser(
        sample_rate_hz: f64,
        stage_count: usize,
        center_freq_hz: f64,
        quality_factor: f64,
    ) -> Result<Self, AllpassError> {
        Self::uniform(
            sample_rate_hz,
            stage_count,
            AllpassOrder::SecondOrder,
            center_freq_hz,
            quality_factor,
        )
    }

    pub fn mastering_gentle_rotator(sample_rate_hz: f64) -> Result<Self, AllpassError> {
        Self::distributed(
            sample_rate_hz,
            4,
            AllpassOrder::FirstOrder,
            85.0,
            0.7071067811865476,
            1.38,
            CascadeDistribution::GeometricSpread,
        )
    }

    pub fn validate(&self) -> Result<(), AllpassError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_stage_count(self.stage_count)?;
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(AllpassError::InvalidMixRatio);
        }
        let mut idx = 0usize;
        while idx < self.stage_count {
            self.stages[idx].validate(self.sample_rate_hz)?;
            idx += 1;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AllpassStageCoeffs {
    pub order: AllpassOrder,
    pub c1: f64,
    pub d1: f64,
    pub d2: f64,
    pub enabled: bool,
}

impl AllpassStageCoeffs {
    pub fn from_config(
        config: AllpassStageConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, AllpassError> {
        config.validate(sample_rate_hz)?;
        if !config.enabled {
            return Ok(Self {
                order: config.order,
                c1: 0.0,
                d1: 0.0,
                d2: 0.0,
                enabled: false,
            });
        }
        match config.order {
            AllpassOrder::FirstOrder => {
                let k = tan_f64(PI * config.frequency_hz / sample_rate_hz);
                let c1 = (k - 1.0) / (k + 1.0);
                Ok(Self {
                    order: AllpassOrder::FirstOrder,
                    c1,
                    d1: 0.0,
                    d2: 0.0,
                    enabled: true,
                })
            }
            AllpassOrder::SecondOrder => {
                let omega = TAU * config.frequency_hz / sample_rate_hz;
                let sin_w = sin_f64(omega);
                let cos_w = cos_f64(omega);
                let alpha = sin_w / (2.0 * config.quality_factor);
                let inv_a0 = 1.0 / (1.0 + alpha);
                let d1 = (-2.0 * cos_w) * inv_a0;
                let d2 = (1.0 - alpha) * inv_a0;
                Ok(Self {
                    order: AllpassOrder::SecondOrder,
                    c1: 0.0,
                    d1,
                    d2,
                    enabled: true,
                })
            }
        }
    }

    pub fn is_stable(&self) -> bool {
        if !self.enabled {
            return true;
        }
        match self.order {
            AllpassOrder::FirstOrder => self.c1.is_finite() && abs_f64(self.c1) < 1.0,
            AllpassOrder::SecondOrder => {
                self.d1.is_finite()
                    && self.d2.is_finite()
                    && abs_f64(self.d2) < 1.0
                    && abs_f64(self.d1) < (1.0 + self.d2)
            }
        }
    }

    pub fn frequency_response(&self, omega: f64) -> ComplexResponse {
        if !self.enabled {
            return ComplexResponse {
                real: 1.0,
                imag: 0.0,
            };
        }
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        match self.order {
            AllpassOrder::FirstOrder => {
                let num = ComplexResponse {
                    real: self.c1 + cos_w,
                    imag: -sin_w,
                };
                let den = ComplexResponse {
                    real: 1.0 + self.c1 * cos_w,
                    imag: -self.c1 * sin_w,
                };
                num.div(den)
            }
            AllpassOrder::SecondOrder => {
                let cos_2w = cos_f64(2.0 * omega);
                let sin_2w = sin_f64(2.0 * omega);
                let num = ComplexResponse {
                    real: self.d2 + self.d1 * cos_w + cos_2w,
                    imag: -self.d1 * sin_w - sin_2w,
                };
                let den = ComplexResponse {
                    real: 1.0 + self.d1 * cos_w + self.d2 * cos_2w,
                    imag: -self.d1 * sin_w - self.d2 * sin_2w,
                };
                num.div(den)
            }
        }
    }

    pub fn unwrapped_phase_radians(&self, omega: f64) -> f64 {
        if !self.enabled {
            return 0.0;
        }
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        match self.order {
            AllpassOrder::FirstOrder => {
                let arg_den = atan2_f64(-self.c1 * sin_w, 1.0 + self.c1 * cos_w);
                -omega - 2.0 * arg_den
            }
            AllpassOrder::SecondOrder => {
                let cos_2w = cos_f64(2.0 * omega);
                let sin_2w = sin_f64(2.0 * omega);
                let den_r = 1.0 + self.d1 * cos_w + self.d2 * cos_2w;
                let den_i = -self.d1 * sin_w - self.d2 * sin_2w;
                let arg_den = atan2_f64(den_i, den_r);
                -2.0 * omega - 2.0 * arg_den
            }
        }
    }

    pub fn group_delay_samples(&self, omega: f64) -> f64 {
        if !self.enabled {
            return 0.0;
        }
        let cos_w = cos_f64(omega);
        match self.order {
            AllpassOrder::FirstOrder => {
                let num = 1.0 - self.c1 * self.c1;
                let den = 1.0 + 2.0 * self.c1 * cos_w + self.c1 * self.c1;
                if den <= 1.0e-18 { 0.0 } else { num / den }
            }
            AllpassOrder::SecondOrder => {
                let sin_w = sin_f64(omega);
                let cos_2w = cos_f64(2.0 * omega);
                let sin_2w = sin_f64(2.0 * omega);
                let r = 1.0 + self.d1 * cos_w + self.d2 * cos_2w;
                let i = -self.d1 * sin_w - self.d2 * sin_2w;
                let dr = -self.d1 * sin_w - 2.0 * self.d2 * sin_2w;
                let di = -self.d1 * cos_w - 2.0 * self.d2 * cos_2w;
                let denom = r * r + i * i;
                if denom <= 1.0e-18 {
                    0.0
                } else {
                    2.0 + 2.0 * (r * di - i * dr) / denom
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComplexResponse {
    pub real: f64,
    pub imag: f64,
}

impl ComplexResponse {
    pub fn magnitude(&self) -> f64 {
        sqrt_f64(self.real * self.real + self.imag * self.imag)
    }

    pub fn magnitude_db(&self) -> f64 {
        let mag = self.magnitude();
        if mag <= PEAK_FLOOR {
            -240.0
        } else {
            20.0 * log10_f64(mag)
        }
    }

    pub fn phase_radians(&self) -> f64 {
        atan2_f64(self.imag, self.real)
    }

    pub fn mul(self, rhs: Self) -> Self {
        Self {
            real: self.real * rhs.real - self.imag * rhs.imag,
            imag: self.real * rhs.imag + self.imag * rhs.real,
        }
    }

    pub fn div(self, rhs: Self) -> Self {
        let denom = rhs.real * rhs.real + rhs.imag * rhs.imag;
        if denom <= 1.0e-30 {
            return Self {
                real: 0.0,
                imag: 0.0,
            };
        }
        Self {
            real: (self.real * rhs.real + self.imag * rhs.imag) / denom,
            imag: (self.imag * rhs.real - self.real * rhs.imag) / denom,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct AllpassStageState {
    coeffs: AllpassStageCoeffs,
    s1: f64,
    s2: f64,
}

impl AllpassStageState {
    fn bypassed() -> Self {
        Self {
            coeffs: AllpassStageCoeffs {
                order: AllpassOrder::FirstOrder,
                c1: 0.0,
                d1: 0.0,
                d2: 0.0,
                enabled: false,
            },
            s1: 0.0,
            s2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    fn process_sample(
        &mut self,
        input: f64,
        guard_mode: DenormalGuardMode,
        dither: f64,
        flush_counter: &mut u64,
    ) -> f64 {
        if !self.coeffs.enabled {
            return input;
        }
        let x = match guard_mode {
            DenormalGuardMode::FlushToZero => input,
            DenormalGuardMode::AlternatingDcBias | DenormalGuardMode::Hybrid => input + dither,
        };
        let y = match self.coeffs.order {
            AllpassOrder::FirstOrder => {
                let out = self.coeffs.c1 * x + self.s1;
                let next_s1 = x - self.coeffs.c1 * out;
                self.s1 = sanitize_state(next_s1, guard_mode, flush_counter);
                out
            }
            AllpassOrder::SecondOrder => {
                let out = self.coeffs.d2 * x + self.s1;
                let next_s1 = self.coeffs.d1 * (x - out) + self.s2;
                let next_s2 = x - self.coeffs.d2 * out;
                self.s1 = sanitize_state(next_s1, guard_mode, flush_counter);
                self.s2 = sanitize_state(next_s2, guard_mode, flush_counter);
                out
            }
        };
        match guard_mode {
            DenormalGuardMode::FlushToZero => sanitize_output(y, flush_counter),
            DenormalGuardMode::AlternatingDcBias => y - dither,
            DenormalGuardMode::Hybrid => sanitize_output(y - dither, flush_counter),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DispersionProfile {
    pub min_group_delay_ms: f64,
    pub max_group_delay_ms: f64,
    pub peak_group_delay_freq_hz: f64,
    pub dispersion_span_ms: f64,
    pub max_magnitude_deviation_db: f64,
    pub total_phase_shift_radians: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AllpassPhaseRotatorCascade {
    config: CascadeConfig,
    stages: [AllpassStageState; MAX_STAGES],
    dither_sign: f64,
    denormal_flush_count: u64,
    processed_samples: u64,
}

impl AllpassPhaseRotatorCascade {
    pub fn new(config: CascadeConfig) -> Result<Self, AllpassError> {
        config.validate()?;
        let mut stages = [AllpassStageState::bypassed(); MAX_STAGES];
        let mut idx = 0usize;
        while idx < config.stage_count {
            stages[idx].coeffs =
                AllpassStageCoeffs::from_config(config.stages[idx], config.sample_rate_hz)?;
            idx += 1;
        }
        Ok(Self {
            config,
            stages,
            dither_sign: 1.0,
            denormal_flush_count: 0,
            processed_samples: 0,
        })
    }

    pub fn config(&self) -> CascadeConfig {
        self.config
    }

    pub fn stage_count(&self) -> usize {
        self.config.stage_count
    }

    pub fn stage_coeffs(&self, index: usize) -> Result<AllpassStageCoeffs, AllpassError> {
        if index >= self.config.stage_count {
            return Err(AllpassError::InvalidStageIndex);
        }
        Ok(self.stages[index].coeffs)
    }

    pub fn denormal_flush_count(&self) -> u64 {
        self.denormal_flush_count
    }

    pub fn processed_samples(&self) -> u64 {
        self.processed_samples
    }

    pub fn reset(&mut self) {
        let mut idx = 0usize;
        while idx < MAX_STAGES {
            self.stages[idx].reset();
            idx += 1;
        }
        self.dither_sign = 1.0;
    }

    pub fn reset_metrics(&mut self) {
        self.denormal_flush_count = 0;
        self.processed_samples = 0;
    }

    pub fn update_config(&mut self, config: CascadeConfig) -> Result<(), AllpassError> {
        config.validate()?;
        let mut idx = 0usize;
        while idx < MAX_STAGES {
            if idx < config.stage_count {
                let new_coeffs =
                    AllpassStageCoeffs::from_config(config.stages[idx], config.sample_rate_hz)?;
                self.stages[idx].coeffs = new_coeffs;
            } else {
                self.stages[idx] = AllpassStageState::bypassed();
            }
            idx += 1;
        }
        self.config = config;
        Ok(())
    }

    pub fn set_stage_config(
        &mut self,
        index: usize,
        stage: AllpassStageConfig,
    ) -> Result<(), AllpassError> {
        if index >= self.config.stage_count {
            return Err(AllpassError::InvalidStageIndex);
        }
        let coeffs = AllpassStageCoeffs::from_config(stage, self.config.sample_rate_hz)?;
        self.config.stages[index] = stage;
        self.stages[index].coeffs = coeffs;
        Ok(())
    }

    pub fn set_wet_mix(&mut self, wet_mix: f64) -> Result<(), AllpassError> {
        if !wet_mix.is_finite() || wet_mix < 0.0 || wet_mix > 1.0 {
            return Err(AllpassError::InvalidMixRatio);
        }
        self.config.wet_mix = wet_mix;
        Ok(())
    }

    pub fn set_polarity(&mut self, polarity: PolarityMode) {
        self.config.polarity = polarity;
    }

    pub fn process_sample_f64(&mut self, input: f64) -> f64 {
        let dry = if input.is_finite() { input } else { 0.0 };
        let dither = self.dither_sign * DENORMAL_DITHER_AMP;
        self.dither_sign = -self.dither_sign;

        let mut sig = dry;
        let mut idx = 0usize;
        while idx < self.config.stage_count {
            sig = self.stages[idx].process_sample(
                sig,
                self.config.denormal_guard,
                dither,
                &mut self.denormal_flush_count,
            );
            idx += 1;
        }

        if self.config.polarity == PolarityMode::Inverted {
            sig = -sig;
        }

        let wet = self.config.wet_mix;
        let out = if wet >= 1.0 {
            sig
        } else if wet <= 0.0 {
            dry
        } else {
            dry * (1.0 - wet) + sig * wet
        };

        self.processed_samples = self.processed_samples.saturating_add(1);
        if abs_f64(out) < DENORMAL_THRESHOLD {
            if out != 0.0 {
                self.denormal_flush_count = self.denormal_flush_count.saturating_add(1);
            }
            0.0
        } else {
            out
        }
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        self.process_sample_f64(input as f64) as f32
    }

    pub fn process_block_in_place(&mut self, samples: &mut [f32]) -> Result<(), AllpassError> {
        if samples.is_empty() {
            return Err(AllpassError::EmptyBuffer);
        }
        let mut idx = 0usize;
        while idx < samples.len() {
            let s = samples[idx];
            if !s.is_finite() {
                return Err(AllpassError::NonFiniteInput);
            }
            samples[idx] = self.process_sample(s);
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_to(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), AllpassError> {
        if input.is_empty() || output.is_empty() {
            return Err(AllpassError::EmptyBuffer);
        }
        if input.len() != output.len() {
            return Err(AllpassError::ChannelMismatch);
        }
        let mut idx = 0usize;
        while idx < input.len() {
            let s = input[idx];
            if !s.is_finite() {
                return Err(AllpassError::NonFiniteInput);
            }
            output[idx] = self.process_sample(s);
            idx += 1;
        }
        Ok(())
    }

    pub fn frequency_response(&self, freq_hz: f64) -> Result<ComplexResponse, AllpassError> {
        validate_frequency(freq_hz, self.config.sample_rate_hz)?;
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let mut acc = ComplexResponse {
            real: 1.0,
            imag: 0.0,
        };
        let mut idx = 0usize;
        while idx < self.config.stage_count {
            acc = acc.mul(self.stages[idx].coeffs.frequency_response(omega));
            idx += 1;
        }
        if self.config.polarity == PolarityMode::Inverted {
            acc = ComplexResponse {
                real: -acc.real,
                imag: -acc.imag,
            };
        }
        let wet = self.config.wet_mix;
        Ok(ComplexResponse {
            real: (1.0 - wet) + wet * acc.real,
            imag: wet * acc.imag,
        })
    }

    pub fn unwrapped_phase_radians(&self, freq_hz: f64) -> Result<f64, AllpassError> {
        validate_frequency(freq_hz, self.config.sample_rate_hz)?;
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let mut total = 0.0;
        let mut idx = 0usize;
        while idx < self.config.stage_count {
            total += self.stages[idx].coeffs.unwrapped_phase_radians(omega);
            idx += 1;
        }
        if self.config.polarity == PolarityMode::Inverted {
            total -= PI;
        }
        Ok(total)
    }

    pub fn group_delay_samples(&self, freq_hz: f64) -> Result<f64, AllpassError> {
        validate_frequency(freq_hz, self.config.sample_rate_hz)?;
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let mut total = 0.0;
        let mut idx = 0usize;
        while idx < self.config.stage_count {
            total += self.stages[idx].coeffs.group_delay_samples(omega);
            idx += 1;
        }
        Ok(total)
    }

    pub fn group_delay_ms(&self, freq_hz: f64) -> Result<f64, AllpassError> {
        let samples = self.group_delay_samples(freq_hz)?;
        Ok(samples * 1000.0 / self.config.sample_rate_hz)
    }

    pub fn measure_dispersion_profile(
        &self,
        low_freq_hz: f64,
        high_freq_hz: f64,
        probe_points: usize,
    ) -> Result<DispersionProfile, AllpassError> {
        validate_frequency(low_freq_hz, self.config.sample_rate_hz)?;
        validate_frequency(high_freq_hz, self.config.sample_rate_hz)?;
        if low_freq_hz >= high_freq_hz || probe_points < 2 {
            return Err(AllpassError::InvalidFrequency);
        }

        let ratio = high_freq_hz / low_freq_hz;
        let ln_ratio = ln_f64(ratio);
        let mut min_gd_ms = f64::INFINITY;
        let mut max_gd_ms = 0.0;
        let mut peak_freq = low_freq_hz;
        let mut max_mag_dev_db = 0.0;

        let mut i = 0usize;
        while i < probe_points {
            let t = (i as f64) / ((probe_points - 1) as f64);
            let freq = low_freq_hz * exp_f64(t * ln_ratio);
            let gd_ms = self.group_delay_ms(freq)?;
            if gd_ms < min_gd_ms {
                min_gd_ms = gd_ms;
            }
            if gd_ms > max_gd_ms {
                max_gd_ms = gd_ms;
                peak_freq = freq;
            }
            let resp = self.frequency_response(freq)?;
            let dev_db = abs_f64(resp.magnitude_db());
            if dev_db > max_mag_dev_db {
                max_mag_dev_db = dev_db;
            }
            i += 1;
        }

        let phase_low = self.unwrapped_phase_radians(low_freq_hz)?;
        let phase_high = self.unwrapped_phase_radians(high_freq_hz)?;

        Ok(DispersionProfile {
            min_group_delay_ms: min_gd_ms,
            max_group_delay_ms: max_gd_ms,
            peak_group_delay_freq_hz: peak_freq,
            dispersion_span_ms: max_gd_ms - min_gd_ms,
            max_magnitude_deviation_db: max_mag_dev_db,
            total_phase_shift_radians: phase_high - phase_low,
        })
    }

    pub fn is_all_stages_stable(&self) -> bool {
        let mut idx = 0usize;
        while idx < self.config.stage_count {
            if !self.stages[idx].coeffs.is_stable() {
                return false;
            }
            idx += 1;
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoAllpassCascade {
    left: AllpassPhaseRotatorCascade,
    right: AllpassPhaseRotatorCascade,
}

impl StereoAllpassCascade {
    pub fn new(config: CascadeConfig) -> Result<Self, AllpassError> {
        let left = AllpassPhaseRotatorCascade::new(config)?;
        let right = AllpassPhaseRotatorCascade::new(config)?;
        Ok(Self { left, right })
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn update_config(&mut self, config: CascadeConfig) -> Result<(), AllpassError> {
        self.left.update_config(config)?;
        self.right.update_config(config)?;
        Ok(())
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_stereo_block_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), AllpassError> {
        if left.is_empty() || right.is_empty() {
            return Err(AllpassError::EmptyBuffer);
        }
        if left.len() != right.len() {
            return Err(AllpassError::ChannelMismatch);
        }
        self.left.process_block_in_place(left)?;
        self.right.process_block_in_place(right)?;
        Ok(())
    }

    pub fn total_denormal_flush_count(&self) -> u64 {
        self.left
            .denormal_flush_count()
            .saturating_add(self.right.denormal_flush_count())
    }

    pub fn left(&self) -> &AllpassPhaseRotatorCascade {
        &self.left
    }

    pub fn right(&self) -> &AllpassPhaseRotatorCascade {
        &self.right
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveformAsymmetryMetrics {
    pub peak_positive: f64,
    pub peak_negative: f64,
    pub peak_abs: f64,
    pub rms: f64,
    pub dc_offset: f64,
    pub crest_factor_linear: f64,
    pub crest_factor_db: f64,
    pub polarity_asymmetry_ratio: f64,
    pub polarity_balance_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SymmetrizationReport {
    pub before: WaveformAsymmetryMetrics,
    pub after: WaveformAsymmetryMetrics,
    pub crest_reduction_db: f64,
    pub headroom_gain_db: f64,
    pub asymmetry_reduction: f64,
    pub rms_drift_db: f64,
    pub status_summary: &'static str,
}

pub fn analyze_waveform_asymmetry(
    samples: &[f32],
) -> Result<WaveformAsymmetryMetrics, AllpassError> {
    if samples.is_empty() {
        return Err(AllpassError::EmptyBuffer);
    }
    let mut peak_pos = 0.0f64;
    let mut peak_neg = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut sum = 0.0f64;

    let mut idx = 0usize;
    while idx < samples.len() {
        let s = samples[idx];
        if !s.is_finite() {
            return Err(AllpassError::NonFiniteInput);
        }
        let v = s as f64;
        if v > peak_pos {
            peak_pos = v;
        }
        if v < 0.0 && -v > peak_neg {
            peak_neg = -v;
        }
        sum_sq += v * v;
        sum += v;
        idx += 1;
    }

    let len_f = samples.len() as f64;
    let peak_abs = if peak_pos >= peak_neg {
        peak_pos
    } else {
        peak_neg
    };
    let rms = sqrt_f64(sum_sq / len_f);
    let dc_offset = sum / len_f;

    let crest_factor_linear = if rms <= RMS_FLOOR {
        0.0
    } else {
        peak_abs / rms
    };
    let crest_factor_db = if crest_factor_linear <= PEAK_FLOOR {
        0.0
    } else {
        20.0 * log10_f64(crest_factor_linear)
    };

    let max_pol = if peak_pos >= peak_neg {
        peak_pos
    } else {
        peak_neg
    };
    let min_pol = if peak_pos <= peak_neg {
        peak_pos
    } else {
        peak_neg
    };
    let polarity_asymmetry_ratio = if max_pol <= PEAK_FLOOR {
        0.0
    } else {
        (max_pol - min_pol) / max_pol
    };
    let polarity_balance_db = if max_pol <= PEAK_FLOOR {
        0.0
    } else if min_pol <= PEAK_FLOOR {
        60.0
    } else {
        20.0 * log10_f64(max_pol / min_pol)
    };

    Ok(WaveformAsymmetryMetrics {
        peak_positive: peak_pos,
        peak_negative: peak_neg,
        peak_abs,
        rms,
        dc_offset,
        crest_factor_linear,
        crest_factor_db,
        polarity_asymmetry_ratio,
        polarity_balance_db,
    })
}

pub fn evaluate_symmetrization(
    before_samples: &[f32],
    after_samples: &[f32],
) -> Result<SymmetrizationReport, AllpassError> {
    if before_samples.is_empty() || after_samples.is_empty() {
        return Err(AllpassError::EmptyBuffer);
    }
    if before_samples.len() != after_samples.len() {
        return Err(AllpassError::ChannelMismatch);
    }
    let before = analyze_waveform_asymmetry(before_samples)?;
    let after = analyze_waveform_asymmetry(after_samples)?;

    let crest_reduction_db = before.crest_factor_db - after.crest_factor_db;
    let headroom_gain_db = if before.peak_abs > PEAK_FLOOR && after.peak_abs > PEAK_FLOOR {
        20.0 * log10_f64(before.peak_abs / after.peak_abs)
    } else {
        0.0
    };
    let asymmetry_reduction = before.polarity_asymmetry_ratio - after.polarity_asymmetry_ratio;
    let rms_drift_db = if before.rms > RMS_FLOOR && after.rms > RMS_FLOOR {
        20.0 * log10_f64(after.rms / before.rms)
    } else {
        0.0
    };

    let status_summary = if crest_reduction_db >= 1.5 {
        "峰值因数显著降低，人声或铜管非对称波形对称度明显改善"
    } else if crest_reduction_db >= 0.4 {
        "峰值因数中度降低，波形动态余量获得有效释放"
    } else if crest_reduction_db > 0.0 {
        "峰值因数轻微改善，可按需增加全通级数或调整转折频率"
    } else {
        "当前参数未降低峰值因数，建议调整转折频率或切换级联分布"
    };

    Ok(SymmetrizationReport {
        before,
        after,
        crest_reduction_db,
        headroom_gain_db,
        asymmetry_reduction,
        rms_drift_db,
        status_summary,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OptimizationResult {
    pub best_config: CascadeConfig,
    pub best_crest_reduction_db: f64,
    pub before_crest_db: f64,
    pub after_crest_db: f64,
    pub evaluated_candidates: usize,
    pub summary_zh: &'static str,
}

pub fn optimize_phase_rotation_for_crest(
    samples: &[f32],
    sample_rate_hz: f64,
    warmup_samples: usize,
) -> Result<OptimizationResult, AllpassError> {
    validate_sample_rate(sample_rate_hz)?;
    if samples.is_empty() {
        return Err(AllpassError::EmptyBuffer);
    }
    let eval_start = if warmup_samples < samples.len() {
        warmup_samples
    } else {
        0
    };
    let before_metrics = analyze_waveform_asymmetry(&samples[eval_start..])?;

    let candidate_freqs = [80.0, 120.0, 180.0, 260.0, 400.0];
    let candidate_stages = [2usize, 4, 6, 8];
    let candidate_orders = [AllpassOrder::FirstOrder, AllpassOrder::SecondOrder];

    let mut best_config = CascadeConfig::vocal_phase_rotator(sample_rate_hz)?;
    let mut best_after_crest = before_metrics.crest_factor_db;
    let mut best_reduction = 0.0;
    let mut evaluated = 0usize;

    let mut oi = 0usize;
    while oi < candidate_orders.len() {
        let order = candidate_orders[oi];
        let mut si = 0usize;
        while si < candidate_stages.len() {
            let stages = candidate_stages[si];
            let mut fi = 0usize;
            while fi < candidate_freqs.len() {
                let freq = candidate_freqs[fi];
                if let Ok(cfg) = CascadeConfig::distributed(
                    sample_rate_hz,
                    stages,
                    order,
                    freq,
                    0.85,
                    1.32,
                    CascadeDistribution::GeometricSpread,
                ) && let Ok(mut proc_unit) = AllpassPhaseRotatorCascade::new(cfg)
                {
                    let mut peak_abs = 0.0f64;
                    let mut sum_sq = 0.0f64;
                    let mut count = 0usize;
                    let mut k = 0usize;
                    while k < samples.len() {
                        let s = samples[k];
                        if !s.is_finite() {
                            return Err(AllpassError::NonFiniteInput);
                        }
                        let y = proc_unit.process_sample_f64(s as f64);
                        if k >= eval_start {
                            let ay = abs_f64(y);
                            if ay > peak_abs {
                                peak_abs = ay;
                            }
                            sum_sq += y * y;
                            count += 1;
                        }
                        k += 1;
                    }
                    if count > 0 {
                        let rms = sqrt_f64(sum_sq / (count as f64));
                        let after_crest = if rms <= RMS_FLOOR || peak_abs <= PEAK_FLOOR {
                            0.0
                        } else {
                            20.0 * log10_f64(peak_abs / rms)
                        };
                        let reduction = before_metrics.crest_factor_db - after_crest;
                        evaluated += 1;
                        if reduction > best_reduction {
                            best_reduction = reduction;
                            best_after_crest = after_crest;
                            best_config = cfg;
                        }
                    }
                }
                fi += 1;
            }
            si += 1;
        }
        oi += 1;
    }

    let summary_zh = if best_reduction >= 1.5 {
        "自动搜索已定位高收益全通相位旋转配置，峰值因数降幅显著"
    } else if best_reduction >= 0.4 {
        "自动搜索已定位可用全通相位旋转配置，有效释放峰值余量"
    } else {
        "原波形对称度已较高，相位旋转带来的峰值因数降幅有限"
    };

    Ok(OptimizationResult {
        best_config,
        best_crest_reduction_db: best_reduction,
        before_crest_db: before_metrics.crest_factor_db,
        after_crest_db: best_after_crest,
        evaluated_candidates: evaluated,
        summary_zh,
    })
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), AllpassError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        Err(AllpassError::InvalidSampleRate)
    } else {
        Ok(())
    }
}

fn validate_stage_count(stage_count: usize) -> Result<(), AllpassError> {
    if !(MIN_STAGES..=MAX_STAGES).contains(&stage_count) {
        Err(AllpassError::InvalidStageCount)
    } else {
        Ok(())
    }
}

fn validate_frequency(freq_hz: f64, sample_rate_hz: f64) -> Result<(), AllpassError> {
    let max_freq = sample_rate_hz * NYQUIST_SAFETY_RATIO;
    if !freq_hz.is_finite() || freq_hz < MIN_FREQ_HZ || freq_hz > max_freq {
        Err(AllpassError::InvalidFrequency)
    } else {
        Ok(())
    }
}

fn validate_quality_factor(q: f64) -> Result<(), AllpassError> {
    if !q.is_finite() || q < MIN_Q || q > MAX_Q {
        Err(AllpassError::InvalidQualityFactor)
    } else {
        Ok(())
    }
}

fn sanitize_state(val: f64, mode: DenormalGuardMode, flush_counter: &mut u64) -> f64 {
    if !val.is_finite() {
        *flush_counter = flush_counter.saturating_add(1);
        return 0.0;
    }
    match mode {
        DenormalGuardMode::AlternatingDcBias => val,
        DenormalGuardMode::FlushToZero | DenormalGuardMode::Hybrid => {
            if abs_f64(val) < DENORMAL_THRESHOLD {
                if val != 0.0 {
                    *flush_counter = flush_counter.saturating_add(1);
                }
                0.0
            } else {
                val
            }
        }
    }
}

fn sanitize_output(val: f64, flush_counter: &mut u64) -> f64 {
    if !val.is_finite() {
        *flush_counter = flush_counter.saturating_add(1);
        return 0.0;
    }
    if abs_f64(val) < DENORMAL_THRESHOLD {
        if val != 0.0 {
            *flush_counter = flush_counter.saturating_add(1);
        }
        0.0
    } else {
        val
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

fn pow_usize(base: f64, mut exp: usize) -> f64 {
    let mut acc = 1.0;
    let mut b = base;
    while exp > 0 {
        if (exp & 1) == 1 {
            acc *= b;
        }
        b *= b;
        exp >>= 1;
    }
    acc
}

fn round_to_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return x;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + (0x3ff0_0000_0000_0000u64 >> 1);
    let mut g = f64::from_bits(approx_bits);
    let mut iter = 0usize;
    while iter < 7 {
        g = 0.5 * (g + x / g);
        iter += 1;
    }
    g
}

fn sin_poly(r: f64) -> f64 {
    let r2 = r * r;
    let mut acc = -1.0 / 6_227_020_800.0;
    acc = acc * r2 + 1.0 / 39_916_800.0;
    acc = acc * r2 - 1.0 / 362_880.0;
    acc = acc * r2 + 1.0 / 5_040.0;
    acc = acc * r2 - 1.0 / 120.0;
    acc = acc * r2 + 1.0 / 6.0;
    acc = acc * r2 - 1.0;
    -r * acc
}

fn cos_poly(r: f64) -> f64 {
    let r2 = r * r;
    let mut acc = 1.0 / 479_001_600.0;
    acc = acc * r2 - 1.0 / 3_628_800.0;
    acc = acc * r2 + 1.0 / 40_320.0;
    acc = acc * r2 - 1.0 / 720.0;
    acc = acc * r2 + 1.0 / 24.0;
    acc = acc * r2 - 0.5;
    acc = acc * r2 + 1.0;
    acc
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let q = round_to_i64(x / FRAC_PI_2);
    let r = x - (q as f64) * FRAC_PI_2;
    let s = sin_poly(r);
    let c = cos_poly(r);
    match q.rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn sin_f64(x: f64) -> f64 {
    sin_cos_f64(x).0
}

fn cos_f64(x: f64) -> f64 {
    sin_cos_f64(x).1
}

fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    if abs_f64(c) <= 1.0e-18 {
        if s >= 0.0 { 1.0e18 } else { -1.0e18 }
    } else {
        s / c
    }
}

fn atan_small(t: f64) -> f64 {
    let t2 = t * t;
    let mut acc = -1.0 / 23.0;
    acc = acc * t2 + 1.0 / 21.0;
    acc = acc * t2 - 1.0 / 19.0;
    acc = acc * t2 + 1.0 / 17.0;
    acc = acc * t2 - 1.0 / 15.0;
    acc = acc * t2 + 1.0 / 13.0;
    acc = acc * t2 - 1.0 / 11.0;
    acc = acc * t2 + 1.0 / 9.0;
    acc = acc * t2 - 1.0 / 7.0;
    acc = acc * t2 + 1.0 / 5.0;
    acc = acc * t2 - 1.0 / 3.0;
    acc = acc * t2 + 1.0;
    t * acc
}

fn atan_f64(x: f64) -> f64 {
    if x < 0.0 {
        return -atan_f64(-x);
    }
    if x > 1.0 {
        return FRAC_PI_2 - atan_f64(1.0 / x);
    }
    if x > TAN_FRAC_PI_8 {
        let reduced = (x - 1.0) / (x + 1.0);
        return FRAC_PI_4 + atan_f64(reduced);
    }
    if x > TAN_FRAC_PI_16 {
        let reduced = (x - TAN_FRAC_PI_8) / (1.0 + x * TAN_FRAC_PI_8);
        return FRAC_PI_8 + atan_small(reduced);
    }
    atan_small(x)
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_f64(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        atan_f64(y / x) - PI
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return f64::NEG_INFINITY;
    }
    let mut val = x;
    let mut exp_adjust = 0i32;
    let bits = val.to_bits();
    if (bits & 0x7ff0_0000_0000_0000u64) == 0 {
        val *= 4_503_599_627_370_496.0;
        exp_adjust -= 52;
    }
    let norm_bits = val.to_bits();
    let raw_exp = ((norm_bits >> 52) & 0x7ff) as i32;
    let mut exponent = raw_exp - 1023 + exp_adjust;
    let mant_bits = (norm_bits & 0x000f_ffff_ffff_ffffu64) | 0x3ff0_0000_0000_0000u64;
    let mut m = f64::from_bits(mant_bits);
    if m > SQRT_2 {
        m *= 0.5;
        exponent += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut acc = 1.0 / 17.0;
    acc = acc * u2 + 1.0 / 15.0;
    acc = acc * u2 + 1.0 / 13.0;
    acc = acc * u2 + 1.0 / 11.0;
    acc = acc * u2 + 1.0 / 9.0;
    acc = acc * u2 + 1.0 / 7.0;
    acc = acc * u2 + 1.0 / 5.0;
    acc = acc * u2 + 1.0 / 3.0;
    acc = acc * u2 + 1.0;
    (exponent as f64) * LN_2 + 2.0 * u * acc
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn exp_f64(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::INFINITY;
    }
    let k = round_to_i64(x / LN_2);
    let r = x - (k as f64) * LN_2;
    let mut acc = 1.0 / 479_001_600.0;
    acc = acc * r + 1.0 / 39_916_800.0;
    acc = acc * r + 1.0 / 3_628_800.0;
    acc = acc * r + 1.0 / 362_880.0;
    acc = acc * r + 1.0 / 40_320.0;
    acc = acc * r + 1.0 / 5_040.0;
    acc = acc * r + 1.0 / 720.0;
    acc = acc * r + 1.0 / 120.0;
    acc = acc * r + 1.0 / 24.0;
    acc = acc * r + 1.0 / 6.0;
    acc = acc * r + 0.5;
    acc = acc * r + 1.0;
    acc = acc * r + 1.0;
    let biased = (k + 1023) as u64;
    let scale = f64::from_bits(biased << 52);
    acc * scale
}

#[cfg(test)]
mod tests;
