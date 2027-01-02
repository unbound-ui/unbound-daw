#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_STAGES: usize = 32;
const MAX_CHANNELS: usize = 2;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_FREQ_HZ: f64 = 5.0;
const MIN_Q_FACTOR: f64 = 0.1;
const MAX_Q_FACTOR: f64 = 20.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const DEFAULT_DENORMAL_GUARD: f64 = 1.0e-24;
const EPSILON_FLOOR: f64 = 1.0e-12;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const FRAC_1_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisperserError {
    InvalidSampleRate,
    InvalidChannelCount,
    InvalidStageCount,
    InvalidFrequency,
    InvalidFrequencyRange,
    InvalidQFactor,
    InvalidPinch,
    InvalidMix,
    InvalidOutputTrimDb,
    InvalidChannelIndex,
    InvalidBufferLength,
    InvalidAnalysisPointCount,
    NonFiniteSample,
}

impl DisperserError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidChannelCount => "声道数必须为 1 或 2",
            Self::InvalidStageCount => "级联阶数必须在 1 至 32 之间",
            Self::InvalidFrequency => "频率参数必须为有限正数且低于奈奎斯特频率",
            Self::InvalidFrequencyRange => "频率上限必须大于或等于频率下限",
            Self::InvalidQFactor => "品质因数 Q 必须为有限正数且在 0.1 至 20.0 之间",
            Self::InvalidPinch => "频段分布收缩系数必须为有限数且在 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿混合比例必须为有限数且在 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => "输出增益微调必须在 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidChannelIndex => "声道索引超出当前配置范围",
            Self::InvalidBufferLength => "音频缓冲长度必须大于 0 且匹配声道配置",
            Self::InvalidAnalysisPointCount => "分析采样点数必须在 4 至 4096 之间",
            Self::NonFiniteSample => "输入音频采样包含非有限数值",
        }
    }
}

impl fmt::Display for DisperserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllpassTopology {
    FirstOrder,
    SecondOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrequencySpreadMode {
    Fixed,
    LogSpread,
    HarmonicSpread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisperserPreset {
    BroadcastRotator,
    KickTransientTamer,
    SnarePunchDisperser,
    BassPhaseAlign,
    SubtleMasteringPolish,
    DeepPhaseSmear,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisperserConfig {
    pub sample_rate_hz: f64,
    pub channels: usize,
    pub topology: AllpassTopology,
    pub spread_mode: FrequencySpreadMode,
    pub stage_count: usize,
    pub base_freq_hz: f64,
    pub top_freq_hz: f64,
    pub q_factor: f64,
    pub pinch: f64,
    pub mix: f64,
    pub output_trim_db: f64,
    pub invert_polarity: bool,
    pub bypass: bool,
    pub denormal_guard: f64,
}

impl DisperserConfig {
    pub fn from_preset(
        preset: DisperserPreset,
        sample_rate_hz: f64,
        channels: usize,
    ) -> Result<Self, DisperserError> {
        let nyquist_cap = (sample_rate_hz * 0.45).max(MIN_FREQ_HZ);
        let clamp_hz = |f: f64| -> f64 {
            if f > nyquist_cap {
                nyquist_cap
            } else if f < MIN_FREQ_HZ {
                MIN_FREQ_HZ
            } else {
                f
            }
        };

        let config = match preset {
            DisperserPreset::BroadcastRotator => Self {
                sample_rate_hz,
                channels,
                topology: AllpassTopology::FirstOrder,
                spread_mode: FrequencySpreadMode::Fixed,
                stage_count: 6,
                base_freq_hz: clamp_hz(200.0),
                top_freq_hz: clamp_hz(200.0),
                q_factor: 0.707,
                pinch: 1.0,
                mix: 1.0,
                output_trim_db: 0.0,
                invert_polarity: false,
                bypass: false,
                denormal_guard: DEFAULT_DENORMAL_GUARD,
            },
            DisperserPreset::KickTransientTamer => Self {
                sample_rate_hz,
                channels,
                topology: AllpassTopology::SecondOrder,
                spread_mode: FrequencySpreadMode::LogSpread,
                stage_count: 10,
                base_freq_hz: clamp_hz(55.0),
                top_freq_hz: clamp_hz(240.0),
                q_factor: 1.6,
                pinch: 0.35,
                mix: 1.0,
                output_trim_db: 0.0,
                invert_polarity: false,
                bypass: false,
                denormal_guard: DEFAULT_DENORMAL_GUARD,
            },
            DisperserPreset::SnarePunchDisperser => Self {
                sample_rate_hz,
                channels,
                topology: AllpassTopology::SecondOrder,
                spread_mode: FrequencySpreadMode::LogSpread,
                stage_count: 12,
                base_freq_hz: clamp_hz(180.0),
                top_freq_hz: clamp_hz(3_200.0),
                q_factor: 1.2,
                pinch: 0.25,
                mix: 1.0,
                output_trim_db: 0.0,
                invert_polarity: false,
                bypass: false,
                denormal_guard: DEFAULT_DENORMAL_GUARD,
            },
            DisperserPreset::BassPhaseAlign => Self {
                sample_rate_hz,
                channels,
                topology: AllpassTopology::FirstOrder,
                spread_mode: FrequencySpreadMode::LogSpread,
                stage_count: 4,
                base_freq_hz: clamp_hz(80.0),
                top_freq_hz: clamp_hz(320.0),
                q_factor: 0.707,
                pinch: 0.5,
                mix: 1.0,
                output_trim_db: 0.0,
                invert_polarity: false,
                bypass: false,
                denormal_guard: DEFAULT_DENORMAL_GUARD,
            },
            DisperserPreset::SubtleMasteringPolish => Self {
                sample_rate_hz,
                channels,
                topology: AllpassTopology::FirstOrder,
                spread_mode: FrequencySpreadMode::Fixed,
                stage_count: 4,
                base_freq_hz: clamp_hz(150.0),
                top_freq_hz: clamp_hz(150.0),
                q_factor: 0.707,
                pinch: 1.0,
                mix: 0.65,
                output_trim_db: 0.0,
                invert_polarity: false,
                bypass: false,
                denormal_guard: DEFAULT_DENORMAL_GUARD,
            },
            DisperserPreset::DeepPhaseSmear => Self {
                sample_rate_hz,
                channels,
                topology: AllpassTopology::SecondOrder,
                spread_mode: FrequencySpreadMode::LogSpread,
                stage_count: 24,
                base_freq_hz: clamp_hz(120.0),
                top_freq_hz: clamp_hz(4_800.0),
                q_factor: 2.2,
                pinch: 0.15,
                mix: 1.0,
                output_trim_db: 0.0,
                invert_polarity: false,
                bypass: false,
                denormal_guard: DEFAULT_DENORMAL_GUARD,
            },
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), DisperserError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DisperserError::InvalidSampleRate);
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(DisperserError::InvalidChannelCount);
        }
        if self.stage_count == 0 || self.stage_count > MAX_STAGES {
            return Err(DisperserError::InvalidStageCount);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.base_freq_hz.is_finite()
            || self.base_freq_hz < MIN_FREQ_HZ
            || self.base_freq_hz >= nyquist
            || !self.top_freq_hz.is_finite()
            || self.top_freq_hz < MIN_FREQ_HZ
            || self.top_freq_hz >= nyquist
        {
            return Err(DisperserError::InvalidFrequency);
        }
        if self.top_freq_hz < self.base_freq_hz {
            return Err(DisperserError::InvalidFrequencyRange);
        }
        if !self.q_factor.is_finite()
            || self.q_factor < MIN_Q_FACTOR
            || self.q_factor > MAX_Q_FACTOR
        {
            return Err(DisperserError::InvalidQFactor);
        }
        if !self.pinch.is_finite() || self.pinch < 0.0 || self.pinch > 1.0 {
            return Err(DisperserError::InvalidPinch);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(DisperserError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(DisperserError::InvalidOutputTrimDb);
        }
        if !self.denormal_guard.is_finite() || self.denormal_guard < 0.0 {
            return Err(DisperserError::NonFiniteSample);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseResponsePoint {
    pub freq_hz: f64,
    pub magnitude: f64,
    pub phase_rad: f64,
    pub group_delay_samples: f64,
    pub group_delay_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientMetrics {
    pub input_peak_linear: f64,
    pub output_peak_linear: f64,
    pub input_rms_linear: f64,
    pub output_rms_linear: f64,
    pub input_crest_db: f64,
    pub output_crest_db: f64,
    pub crest_reduction_db: f64,
    pub peak_reduction_db: f64,
    pub positive_peak_in: f64,
    pub negative_peak_in: f64,
    pub positive_peak_out: f64,
    pub negative_peak_out: f64,
    pub asymmetry_ratio_in: f64,
    pub asymmetry_ratio_out: f64,
    pub processed_frames: usize,
}

impl TransientMetrics {
    fn empty() -> Self {
        Self {
            input_peak_linear: 0.0,
            output_peak_linear: 0.0,
            input_rms_linear: 0.0,
            output_rms_linear: 0.0,
            input_crest_db: 0.0,
            output_crest_db: 0.0,
            crest_reduction_db: 0.0,
            peak_reduction_db: 0.0,
            positive_peak_in: 0.0,
            negative_peak_in: 0.0,
            positive_peak_out: 0.0,
            negative_peak_out: 0.0,
            asymmetry_ratio_in: 1.0,
            asymmetry_ratio_out: 1.0,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct MetricsAccumulator {
    in_peak: f64,
    out_peak: f64,
    in_sum_sq: f64,
    out_sum_sq: f64,
    pos_in: f64,
    neg_in: f64,
    pos_out: f64,
    neg_out: f64,
    sample_count: usize,
    frame_count: usize,
}

impl MetricsAccumulator {
    fn new() -> Self {
        Self {
            in_peak: 0.0,
            out_peak: 0.0,
            in_sum_sq: 0.0,
            out_sum_sq: 0.0,
            pos_in: 0.0,
            neg_in: 0.0,
            pos_out: 0.0,
            neg_out: 0.0,
            sample_count: 0,
            frame_count: 0,
        }
    }

    fn record_sample(&mut self, input: f64, output: f64) {
        let abs_in = abs_f64(input);
        let abs_out = abs_f64(output);
        if abs_in > self.in_peak {
            self.in_peak = abs_in;
        }
        if abs_out > self.out_peak {
            self.out_peak = abs_out;
        }
        if input > self.pos_in {
            self.pos_in = input;
        }
        if -input > self.neg_in {
            self.neg_in = -input;
        }
        if output > self.pos_out {
            self.pos_out = output;
        }
        if -output > self.neg_out {
            self.neg_out = -output;
        }
        self.in_sum_sq += input * input;
        self.out_sum_sq += output * output;
        self.sample_count += 1;
    }

    fn record_frame(&mut self) {
        self.frame_count += 1;
    }

    fn finalize(&self) -> TransientMetrics {
        if self.sample_count == 0 {
            return TransientMetrics::empty();
        }
        let inv_n = 1.0 / (self.sample_count as f64);
        let in_rms = sqrt_f64(self.in_sum_sq * inv_n);
        let out_rms = sqrt_f64(self.out_sum_sq * inv_n);
        let in_crest_db = if in_rms > EPSILON_FLOOR {
            linear_to_db(self.in_peak / in_rms)
        } else {
            0.0
        };
        let out_crest_db = if out_rms > EPSILON_FLOOR {
            linear_to_db(self.out_peak / out_rms)
        } else {
            0.0
        };
        let peak_reduction_db = if self.in_peak > EPSILON_FLOOR && self.out_peak > EPSILON_FLOOR {
            linear_to_db(self.in_peak / self.out_peak)
        } else {
            0.0
        };
        let asym_in = compute_asymmetry_ratio(self.pos_in, self.neg_in);
        let asym_out = compute_asymmetry_ratio(self.pos_out, self.neg_out);
        TransientMetrics {
            input_peak_linear: self.in_peak,
            output_peak_linear: self.out_peak,
            input_rms_linear: in_rms,
            output_rms_linear: out_rms,
            input_crest_db: in_crest_db,
            output_crest_db: out_crest_db,
            crest_reduction_db: in_crest_db - out_crest_db,
            peak_reduction_db,
            positive_peak_in: self.pos_in,
            negative_peak_in: self.neg_in,
            positive_peak_out: self.pos_out,
            negative_peak_out: self.neg_out,
            asymmetry_ratio_in: asym_in,
            asymmetry_ratio_out: asym_out,
            processed_frames: self.frame_count,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct AllpassStage {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: [f64; MAX_CHANNELS],
    z2: [f64; MAX_CHANNELS],
    freq_hz: f64,
}

impl AllpassStage {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: [0.0; MAX_CHANNELS],
            z2: [0.0; MAX_CHANNELS],
            freq_hz: 200.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = [0.0; MAX_CHANNELS];
        self.z2 = [0.0; MAX_CHANNELS];
    }

    fn configure(
        &mut self,
        topology: AllpassTopology,
        freq_hz: f64,
        q_factor: f64,
        sample_rate_hz: f64,
    ) {
        self.freq_hz = freq_hz;
        let omega = TAU * freq_hz / sample_rate_hz;
        match topology {
            AllpassTopology::FirstOrder => {
                let half_omega = omega * 0.5;
                let t = tan_f64(half_omega);
                let mut a = (t - 1.0) / (t + 1.0);
                if a > 0.999_9 {
                    a = 0.999_9;
                } else if a < -0.999_9 {
                    a = -0.999_9;
                }
                self.b0 = a;
                self.b1 = 1.0;
                self.b2 = 0.0;
                self.a1 = a;
                self.a2 = 0.0;
            }
            AllpassTopology::SecondOrder => {
                let (sin_w, cos_w) = sin_cos_f64(omega);
                let alpha = sin_w / (2.0 * q_factor);
                let inv_a0 = 1.0 / (1.0 + alpha);
                let b0 = (1.0 - alpha) * inv_a0;
                let b1 = (-2.0 * cos_w) * inv_a0;
                self.b0 = b0;
                self.b1 = b1;
                self.b2 = 1.0;
                self.a1 = b1;
                self.a2 = b0;
            }
        }
    }

    #[inline]
    fn process(&mut self, channel: usize, x: f64, denormal_guard: f64) -> f64 {
        let y = self.b0 * x + self.z1[channel];
        let next_z1 = self.b1 * x - self.a1 * y + self.z2[channel];
        let next_z2 = self.b2 * x - self.a2 * y;
        self.z1[channel] = if abs_f64(next_z1) < denormal_guard {
            0.0
        } else {
            next_z1
        };
        self.z2[channel] = if abs_f64(next_z2) < denormal_guard {
            0.0
        } else {
            next_z2
        };
        y
    }

    fn eval_complex(&self, omega: f64) -> (f64, f64) {
        let (s1, c1) = sin_cos_f64(omega);
        let (s2, c2) = sin_cos_f64(2.0 * omega);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -self.b1 * s1 - self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -self.a1 * s1 - self.a2 * s2;
        let denom = den_re * den_re + den_im * den_im;
        if denom <= EPSILON_FLOOR * EPSILON_FLOOR {
            return (1.0, 0.0);
        }
        let inv_d = 1.0 / denom;
        let re = (num_re * den_re + num_im * den_im) * inv_d;
        let im = (num_im * den_re - num_re * den_im) * inv_d;
        (re, im)
    }
}

#[derive(Debug, Clone)]
pub struct AllpassPhaseRotatorDisperserChain {
    config: DisperserConfig,
    stages: [AllpassStage; MAX_STAGES],
    output_scale: f64,
    metrics: MetricsAccumulator,
}

impl AllpassPhaseRotatorDisperserChain {
    pub fn new(config: DisperserConfig) -> Result<Self, DisperserError> {
        config.validate()?;
        let mut chain = Self {
            config,
            stages: [AllpassStage::identity(); MAX_STAGES],
            output_scale: db_to_linear(config.output_trim_db),
            metrics: MetricsAccumulator::new(),
        };
        chain.rebuild_coefficients();
        Ok(chain)
    }

    pub fn from_preset(
        preset: DisperserPreset,
        sample_rate_hz: f64,
        channels: usize,
    ) -> Result<Self, DisperserError> {
        let config = DisperserConfig::from_preset(preset, sample_rate_hz, channels)?;
        Self::new(config)
    }

    pub fn config(&self) -> &DisperserConfig {
        &self.config
    }

    pub fn stage_count(&self) -> usize {
        self.config.stage_count
    }

    pub fn stage_frequency(&self, index: usize) -> Option<f64> {
        if index < self.config.stage_count {
            Some(self.stages[index].freq_hz)
        } else {
            None
        }
    }

    pub fn reset(&mut self) {
        let mut idx = 0;
        while idx < MAX_STAGES {
            self.stages[idx].reset();
            idx += 1;
        }
        self.metrics = MetricsAccumulator::new();
    }

    pub fn reset_metrics(&mut self) {
        self.metrics = MetricsAccumulator::new();
    }

    pub fn metrics(&self) -> TransientMetrics {
        self.metrics.finalize()
    }

    pub fn update_config(&mut self, config: DisperserConfig) -> Result<(), DisperserError> {
        config.validate()?;
        self.config = config;
        self.output_scale = db_to_linear(config.output_trim_db);
        self.rebuild_coefficients();
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), DisperserError> {
        if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
            return Err(DisperserError::InvalidMix);
        }
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_base_frequency(&mut self, freq_hz: f64) -> Result<(), DisperserError> {
        let nyquist = self.config.sample_rate_hz * 0.5;
        if !freq_hz.is_finite() || freq_hz < MIN_FREQ_HZ || freq_hz >= nyquist {
            return Err(DisperserError::InvalidFrequency);
        }
        self.config.base_freq_hz = freq_hz;
        if self.config.top_freq_hz < freq_hz {
            self.config.top_freq_hz = freq_hz;
        }
        self.rebuild_coefficients();
        Ok(())
    }

    pub fn set_q_factor(&mut self, q_factor: f64) -> Result<(), DisperserError> {
        if !q_factor.is_finite() || q_factor < MIN_Q_FACTOR || q_factor > MAX_Q_FACTOR {
            return Err(DisperserError::InvalidQFactor);
        }
        self.config.q_factor = q_factor;
        self.rebuild_coefficients();
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn process_sample(&mut self, channel: usize, input: f64) -> Result<f64, DisperserError> {
        if channel >= self.config.channels {
            return Err(DisperserError::InvalidChannelIndex);
        }
        if !input.is_finite() {
            return Err(DisperserError::NonFiniteSample);
        }
        if self.config.bypass {
            return Ok(input);
        }
        let output = self.process_sample_unchecked(channel, input);
        Ok(output)
    }

    pub fn process_mono_in_place(
        &mut self,
        samples: &mut [f64],
    ) -> Result<TransientMetrics, DisperserError> {
        if samples.is_empty() {
            return Err(DisperserError::InvalidBufferLength);
        }
        if self.config.channels != 1 {
            return Err(DisperserError::InvalidChannelCount);
        }
        let mut block_metrics = MetricsAccumulator::new();
        for sample in samples.iter_mut() {
            let input = *sample;
            if !input.is_finite() {
                return Err(DisperserError::NonFiniteSample);
            }
            let output = if self.config.bypass {
                input
            } else {
                self.process_sample_unchecked(0, input)
            };
            *sample = output;
            block_metrics.record_sample(input, output);
            block_metrics.record_frame();
            self.metrics.record_sample(input, output);
            self.metrics.record_frame();
        }
        Ok(block_metrics.finalize())
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<TransientMetrics, DisperserError> {
        if left.is_empty() || left.len() != right.len() {
            return Err(DisperserError::InvalidBufferLength);
        }
        if self.config.channels != 2 {
            return Err(DisperserError::InvalidChannelCount);
        }
        let mut block_metrics = MetricsAccumulator::new();
        let len = left.len();
        let mut i = 0;
        while i < len {
            let in_l = left[i];
            let in_r = right[i];
            if !in_l.is_finite() || !in_r.is_finite() {
                return Err(DisperserError::NonFiniteSample);
            }
            let (out_l, out_r) = if self.config.bypass {
                (in_l, in_r)
            } else {
                (
                    self.process_sample_unchecked(0, in_l),
                    self.process_sample_unchecked(1, in_r),
                )
            };
            left[i] = out_l;
            right[i] = out_r;
            block_metrics.record_sample(in_l, out_l);
            block_metrics.record_sample(in_r, out_r);
            block_metrics.record_frame();
            self.metrics.record_sample(in_l, out_l);
            self.metrics.record_sample(in_r, out_r);
            self.metrics.record_frame();
            i += 1;
        }
        Ok(block_metrics.finalize())
    }

    pub fn process_interleaved_in_place(
        &mut self,
        interleaved: &mut [f64],
    ) -> Result<TransientMetrics, DisperserError> {
        let ch = self.config.channels;
        if interleaved.is_empty() || !interleaved.len().is_multiple_of(ch) {
            return Err(DisperserError::InvalidBufferLength);
        }
        let mut block_metrics = MetricsAccumulator::new();
        let mut idx = 0;
        while idx < interleaved.len() {
            let mut c = 0;
            while c < ch {
                let input = interleaved[idx + c];
                if !input.is_finite() {
                    return Err(DisperserError::NonFiniteSample);
                }
                let output = if self.config.bypass {
                    input
                } else {
                    self.process_sample_unchecked(c, input)
                };
                interleaved[idx + c] = output;
                block_metrics.record_sample(input, output);
                self.metrics.record_sample(input, output);
                c += 1;
            }
            block_metrics.record_frame();
            self.metrics.record_frame();
            idx += ch;
        }
        Ok(block_metrics.finalize())
    }

    pub fn evaluate_response_at(&self, freq_hz: f64) -> Result<PhaseResponsePoint, DisperserError> {
        let nyquist = self.config.sample_rate_hz * 0.5;
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= nyquist {
            return Err(DisperserError::InvalidFrequency);
        }
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let (mag, phase) = self.eval_chain_mag_phase(omega);
        let delta_w = (omega * 1.0e-4).max(1.0e-6);
        let w_lo = (omega - delta_w).max(0.0);
        let w_hi = (omega + delta_w).min(PI);
        let dw = w_hi - w_lo;
        let group_delay_samples = if dw > 1.0e-9 {
            let mut total_delay = 0.0;
            let mut idx = 0;
            while idx < self.config.stage_count {
                let (re_lo, im_lo) = self.stages[idx].eval_complex(w_lo);
                let (re_hi, im_hi) = self.stages[idx].eval_complex(w_hi);
                let p_lo = atan2_f64(im_lo, re_lo);
                let p_hi = atan2_f64(im_hi, re_hi);
                let d_phase = wrap_phase_rad(p_hi - p_lo);
                total_delay += -d_phase / dw;
                idx += 1;
            }
            total_delay
        } else {
            0.0
        };
        let group_delay_ms = group_delay_samples * 1000.0 / self.config.sample_rate_hz;
        Ok(PhaseResponsePoint {
            freq_hz,
            magnitude: mag,
            phase_rad: phase,
            group_delay_samples,
            group_delay_ms,
        })
    }

    pub fn evaluate_group_delay_ms(&self, freq_hz: f64) -> Result<f64, DisperserError> {
        let point = self.evaluate_response_at(freq_hz)?;
        Ok(point.group_delay_ms)
    }

    pub fn evaluate_peak_group_delay(
        &self,
        num_points: usize,
    ) -> Result<PhaseResponsePoint, DisperserError> {
        if !(4..=4096).contains(&num_points) {
            return Err(DisperserError::InvalidAnalysisPointCount);
        }
        let min_f = (self.config.base_freq_hz * 0.25).max(MIN_FREQ_HZ);
        let max_f = (self.config.top_freq_hz * 2.0).min(self.config.sample_rate_hz * 0.48);
        let hi_f = if max_f > min_f { max_f } else { min_f * 2.0 };
        let ln_min = ln_f64(min_f);
        let ln_span = ln_f64(hi_f) - ln_min;
        let denom = (num_points - 1) as f64;
        let mut best = self.evaluate_response_at(min_f)?;
        let mut i = 1;
        while i < num_points {
            let t = (i as f64) / denom;
            let f = exp_f64(ln_min + t * ln_span);
            let point = self.evaluate_response_at(f)?;
            if point.group_delay_samples > best.group_delay_samples {
                best = point;
            }
            i += 1;
        }
        Ok(best)
    }

    pub fn estimate_auto_asymmetry_preset(
        &self,
        samples: &[f64],
    ) -> Result<DisperserPreset, DisperserError> {
        if samples.is_empty() {
            return Err(DisperserError::InvalidBufferLength);
        }
        let mut pos_peak = 0.0;
        let mut neg_peak = 0.0;
        let mut sum_sq = 0.0;
        for &s in samples {
            if !s.is_finite() {
                return Err(DisperserError::NonFiniteSample);
            }
            if s > pos_peak {
                pos_peak = s;
            }
            if -s > neg_peak {
                neg_peak = -s;
            }
            sum_sq += s * s;
        }
        let peak = if pos_peak > neg_peak {
            pos_peak
        } else {
            neg_peak
        };
        let rms = sqrt_f64(sum_sq / (samples.len() as f64));
        let crest_db = if rms > EPSILON_FLOOR {
            linear_to_db(peak / rms)
        } else {
            0.0
        };
        let asym = compute_asymmetry_ratio(pos_peak, neg_peak);
        if asym >= 1.35 || crest_db >= 14.0 {
            Ok(DisperserPreset::KickTransientTamer)
        } else if asym >= 1.15 || crest_db >= 10.0 {
            Ok(DisperserPreset::BroadcastRotator)
        } else {
            Ok(DisperserPreset::SubtleMasteringPolish)
        }
    }

    #[inline]
    fn process_sample_unchecked(&mut self, channel: usize, input: f64) -> f64 {
        let mut wet = input;
        let guard = self.config.denormal_guard;
        let count = self.config.stage_count;
        let mut idx = 0;
        while idx < count {
            wet = self.stages[idx].process(channel, wet, guard);
            idx += 1;
        }
        if self.config.invert_polarity {
            wet = -wet;
        }
        let mix = self.config.mix;
        let blended = input * (1.0 - mix) + wet * mix;
        blended * self.output_scale
    }

    fn eval_chain_mag_phase(&self, omega: f64) -> (f64, f64) {
        let mut tot_re = 1.0;
        let mut tot_im = 0.0;
        let mut idx = 0;
        while idx < self.config.stage_count {
            let (sr, si) = self.stages[idx].eval_complex(omega);
            let nr = tot_re * sr - tot_im * si;
            let ni = tot_re * si + tot_im * sr;
            tot_re = nr;
            tot_im = ni;
            idx += 1;
        }
        let mix = self.config.mix;
        let dry = 1.0 - mix;
        let sign = if self.config.invert_polarity {
            -1.0
        } else {
            1.0
        };
        let out_re = (dry + mix * sign * tot_re) * self.output_scale;
        let out_im = (mix * sign * tot_im) * self.output_scale;
        let mag = sqrt_f64(out_re * out_re + out_im * out_im);
        let phase = atan2_f64(out_im, out_re);
        (mag, phase)
    }

    fn rebuild_coefficients(&mut self) {
        let count = self.config.stage_count;
        let base_f = self.config.base_freq_hz;
        let top_f = self.config.top_freq_hz;
        let nyquist_limit = self.config.sample_rate_hz * 0.49;
        let pinch = self.config.pinch;
        let ln_base = ln_f64(base_f);
        let ln_top = ln_f64(top_f);

        let mut idx = 0;
        while idx < count {
            let raw_f = match self.config.spread_mode {
                FrequencySpreadMode::Fixed => base_f,
                FrequencySpreadMode::LogSpread => {
                    if count <= 1 {
                        base_f
                    } else {
                        let t = (idx as f64) / ((count - 1) as f64);
                        exp_f64(ln_base + t * (ln_top - ln_base))
                    }
                }
                FrequencySpreadMode::HarmonicSpread => {
                    if count <= 1 {
                        base_f
                    } else {
                        let span = top_f - base_f;
                        let t = (idx as f64) / ((count - 1) as f64);
                        base_f + t * span
                    }
                }
            };
            let ln_target = ln_f64(raw_f) * (1.0 - pinch) + ln_base * pinch;
            let mut stage_f = exp_f64(ln_target);
            if stage_f < MIN_FREQ_HZ {
                stage_f = MIN_FREQ_HZ;
            } else if stage_f > nyquist_limit {
                stage_f = nyquist_limit;
            }
            self.stages[idx].configure(
                self.config.topology,
                stage_f,
                self.config.q_factor,
                self.config.sample_rate_hz,
            );
            idx += 1;
        }
        while idx < MAX_STAGES {
            self.stages[idx] = AllpassStage::identity();
            idx += 1;
        }
    }
}

fn compute_asymmetry_ratio(pos_peak: f64, neg_peak: f64) -> f64 {
    let hi = if pos_peak > neg_peak {
        pos_peak
    } else {
        neg_peak
    };
    let lo = if pos_peak < neg_peak {
        pos_peak
    } else {
        neg_peak
    };
    if lo <= EPSILON_FLOOR {
        if hi <= EPSILON_FLOOR { 1.0 } else { 10.0 }
    } else {
        hi / lo
    }
}

fn wrap_phase_rad(mut angle: f64) -> f64 {
    while angle > PI {
        angle -= TAU;
    }
    while angle < -PI {
        angle += TAU;
    }
    angle
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn floor_f64(x: f64) -> f64 {
    if x >= 4_503_599_627_370_496.0 || x <= -4_503_599_627_370_496.0 {
        return x;
    }
    let i = x as i64;
    let fi = i as f64;
    if fi > x { fi - 1.0 } else { fi }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let half_exp = exp >> 1;
    let mut y = f64::from_bits(((half_exp + 1023) as u64) << 52);
    let mut iter = 0;
    while iter < 8 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let k_f = floor_f64(x / FRAC_PI_2 + 0.5);
    let r = x - k_f * FRAC_PI_2;
    let quadrant = (k_f as i64).rem_euclid(4);
    let r2 = r * r;
    let mut s_term = r;
    let mut s_sum = r;
    let mut c_term = 1.0;
    let mut c_sum = 1.0;
    let mut k = 1;
    while k <= 10 {
        let f1 = (2 * k - 1) as f64;
        let f2 = (2 * k) as f64;
        let f3 = (2 * k + 1) as f64;
        c_term *= -r2 / (f1 * f2);
        c_sum += c_term;
        s_term *= -r2 / (f2 * f3);
        s_sum += s_term;
        k += 1;
    }
    match quadrant {
        0 => (s_sum, c_sum),
        1 => (c_sum, -s_sum),
        2 => (-s_sum, -c_sum),
        _ => (-c_sum, s_sum),
    }
}

fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    if abs_f64(c) < EPSILON_FLOOR {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

fn atan_f64(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let mut a = abs_f64(x);
    let mut invert = false;
    if a > 1.0 {
        a = 1.0 / a;
        invert = true;
    }
    let tan_pi_12 = 0.267_949_192_431_122_7;
    let tan_pi_6 = 0.577_350_269_189_625_7;
    let mut shift = 0.0;
    if a > tan_pi_12 {
        a = (a - tan_pi_6) / (1.0 + a * tan_pi_6);
        shift = core::f64::consts::FRAC_PI_6;
    }
    let a2 = a * a;
    let mut term = a;
    let mut sum = a;
    let mut k = 1;
    while k <= 14 {
        term *= -a2;
        sum += term / ((2 * k + 1) as f64);
        k += 1;
    }
    let mut res = sum + shift;
    if invert {
        res = FRAC_PI_2 - res;
    }
    sign * res
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan_f64(y / x) + PI
        } else {
            atan_f64(y / x) - PI
        }
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

fn exp_f64(x: f64) -> f64 {
    if x > 709.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    if x < -709.0 {
        return 0.0;
    }
    let k_f = floor_f64(x / LN_2 + 0.5);
    let r = x - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 18 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let k = k_f as i64;
    let scale_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(scale_bits)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return -1.0e12;
    }
    let bits = x.to_bits();
    let mut exp = (((bits >> 52) & 0x7ff) as i64) - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    } else if m < FRAC_1_SQRT_2 {
        m *= 2.0;
        exp -= 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut term = u;
    let mut sum = u;
    let mut k = 1;
    while k <= 14 {
        term *= u2;
        sum += term / ((2 * k + 1) as f64);
        k += 1;
    }
    (exp as f64) * LN_2 + 2.0 * sum
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * 0.05 * LN_10)
}

fn linear_to_db(lin: f64) -> f64 {
    let clamped = if lin < EPSILON_FLOOR {
        EPSILON_FLOOR
    } else {
        lin
    };
    20.0 * log10_f64(clamped)
}

#[cfg(test)]
mod tests;
