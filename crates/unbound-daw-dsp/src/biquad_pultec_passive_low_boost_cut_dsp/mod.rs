#![cfg_attr(not(test), no_std)]

use core::f64::consts::{LN_2, LN_10, PI, TAU};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_DIAL: f64 = 0.0;
const MAX_DIAL: f64 = 10.0;
const MIN_OUTPUT_GAIN_DB: f64 = -24.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const MIN_DRIVE: f64 = 0.0;
const MAX_DRIVE: f64 = 1.0;
const LOW_BOOST_DB_PER_UNIT: f64 = 1.40;
const LOW_ATTEN_DB_PER_UNIT: f64 = 0.95;
const HIGH_BOOST_DB_PER_UNIT: f64 = 1.60;
const HIGH_ATTEN_DB_PER_UNIT: f64 = 1.60;
const RMS_ALPHA: f64 = 0.0025;
const DENORMAL_FLOOR: f64 = 1.0e-24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PultecLowFreq {
    Hz20,
    Hz30,
    Hz60,
    Hz100,
}

impl PultecLowFreq {
    pub fn as_hz(self) -> f64 {
        match self {
            Self::Hz20 => 20.0,
            Self::Hz30 => 30.0,
            Self::Hz60 => 60.0,
            Self::Hz100 => 100.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PultecHighBoostFreq {
    Hz3000,
    Hz4000,
    Hz5000,
    Hz8000,
    Hz10000,
    Hz12000,
    Hz16000,
}

impl PultecHighBoostFreq {
    pub fn as_hz(self) -> f64 {
        match self {
            Self::Hz3000 => 3_000.0,
            Self::Hz4000 => 4_000.0,
            Self::Hz5000 => 5_000.0,
            Self::Hz8000 => 8_000.0,
            Self::Hz10000 => 10_000.0,
            Self::Hz12000 => 12_000.0,
            Self::Hz16000 => 16_000.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PultecHighAttenFreq {
    Hz5000,
    Hz10000,
    Hz20000,
}

impl PultecHighAttenFreq {
    pub fn as_hz(self) -> f64 {
        match self {
            Self::Hz5000 => 5_000.0,
            Self::Hz10000 => 10_000.0,
            Self::Hz20000 => 20_000.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PultecError {
    InvalidSampleRate(f64),
    InvalidLowBoost(f64),
    InvalidLowAtten(f64),
    InvalidHighBoost(f64),
    InvalidHighBandwidth(f64),
    InvalidHighAtten(f64),
    InvalidOutputGain(f64),
    InvalidTransformerDrive(f64),
    InvalidQueryFrequency(f64),
    OutputBufferTooShort { expected: usize, actual: usize },
}

impl fmt::Display for PultecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate(v) => {
                write!(f, "采样率无效：{v}，必须为 8000 至 384000 赫兹之间的有限值")
            }
            Self::InvalidLowBoost(v) => {
                write!(f, "低频提升旋钮值无效：{v}，必须在 0.0 至 10.0 之间")
            }
            Self::InvalidLowAtten(v) => {
                write!(f, "低频衰减旋钮值无效：{v}，必须在 0.0 至 10.0 之间")
            }
            Self::InvalidHighBoost(v) => {
                write!(f, "高频提升旋钮值无效：{v}，必须在 0.0 至 10.0 之间")
            }
            Self::InvalidHighBandwidth(v) => {
                write!(f, "高频带宽旋钮值无效：{v}，必须在 0.0 至 10.0 之间")
            }
            Self::InvalidHighAtten(v) => {
                write!(f, "高频衰减旋钮值无效：{v}，必须在 0.0 至 10.0 之间")
            }
            Self::InvalidOutputGain(v) => {
                write!(f, "输出补偿增益无效：{v}，必须在 -24.0 至 24.0 分贝之间")
            }
            Self::InvalidTransformerDrive(v) => {
                write!(f, "变压器染色驱动量无效：{v}，必须在 0.0 至 1.0 之间")
            }
            Self::InvalidQueryFrequency(v) => {
                write!(f, "频响评估频率无效：{v}，必须大于 0 且小于奈奎斯特频率")
            }
            Self::OutputBufferTooShort { expected, actual } => {
                write!(
                    f,
                    "频响输出缓冲区长度不足：需要至少 {expected} 个槽位，当前仅 {actual} 个"
                )
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PultecParams {
    pub low_freq: PultecLowFreq,
    pub low_boost: f64,
    pub low_atten: f64,
    pub high_boost_freq: PultecHighBoostFreq,
    pub high_boost: f64,
    pub high_bandwidth: f64,
    pub high_atten_freq: PultecHighAttenFreq,
    pub high_atten: f64,
    pub output_gain_db: f64,
    pub transformer_drive: f64,
    pub bypass: bool,
}

impl Default for PultecParams {
    fn default() -> Self {
        Self {
            low_freq: PultecLowFreq::Hz60,
            low_boost: 0.0,
            low_atten: 0.0,
            high_boost_freq: PultecHighBoostFreq::Hz8000,
            high_boost: 0.0,
            high_bandwidth: 5.0,
            high_atten_freq: PultecHighAttenFreq::Hz10000,
            high_atten: 0.0,
            output_gain_db: 0.0,
            transformer_drive: 0.0,
            bypass: false,
        }
    }
}

impl PultecParams {
    pub fn validate(&self) -> Result<(), PultecError> {
        if !self.low_boost.is_finite() || self.low_boost < MIN_DIAL || self.low_boost > MAX_DIAL {
            return Err(PultecError::InvalidLowBoost(self.low_boost));
        }
        if !self.low_atten.is_finite() || self.low_atten < MIN_DIAL || self.low_atten > MAX_DIAL {
            return Err(PultecError::InvalidLowAtten(self.low_atten));
        }
        if !self.high_boost.is_finite() || self.high_boost < MIN_DIAL || self.high_boost > MAX_DIAL
        {
            return Err(PultecError::InvalidHighBoost(self.high_boost));
        }
        if !self.high_bandwidth.is_finite()
            || self.high_bandwidth < MIN_DIAL
            || self.high_bandwidth > MAX_DIAL
        {
            return Err(PultecError::InvalidHighBandwidth(self.high_bandwidth));
        }
        if !self.high_atten.is_finite() || self.high_atten < MIN_DIAL || self.high_atten > MAX_DIAL
        {
            return Err(PultecError::InvalidHighAtten(self.high_atten));
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(PultecError::InvalidOutputGain(self.output_gain_db));
        }
        if !self.transformer_drive.is_finite()
            || self.transformer_drive < MIN_DRIVE
            || self.transformer_drive > MAX_DRIVE
        {
            return Err(PultecError::InvalidTransformerDrive(self.transformer_drive));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PultecMetrics {
    pub processed_samples: u64,
    pub peak_input: f64,
    pub peak_output: f64,
    pub rms_output_squared_ema: f64,
    pub non_finite_sanitized_count: u64,
    pub saturation_peak_amount: f64,
}

impl Default for PultecMetrics {
    fn default() -> Self {
        Self {
            processed_samples: 0,
            peak_input: 0.0,
            peak_output: 0.0,
            rms_output_squared_ema: 0.0,
            non_finite_sanitized_count: 0,
            saturation_peak_amount: 0.0,
        }
    }
}

impl PultecMetrics {
    pub fn rms_output(&self) -> f64 {
        sqrt_f64(self.rms_output_squared_ema.max(0.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn low_shelf(sample_rate: f64, freq_hz: f64, gain_db: f64, slope: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-9 {
            return Self::identity();
        }
        let nyquist = sample_rate * 0.5;
        let fc = clamp_f64(freq_hz, 5.0, nyquist * 0.92);
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TAU * fc / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let s = clamp_f64(slope, 0.2, 2.0);
        let inner = ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).max(1.0e-9);
        let alpha = 0.5 * sin_w0 * sqrt_f64(inner);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    fn high_shelf(sample_rate: f64, freq_hz: f64, gain_db: f64, slope: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-9 {
            return Self::identity();
        }
        let nyquist = sample_rate * 0.5;
        let fc = clamp_f64(freq_hz, 20.0, nyquist * 0.92);
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TAU * fc / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let s = clamp_f64(slope, 0.2, 2.0);
        let inner = ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).max(1.0e-9);
        let alpha = 0.5 * sin_w0 * sqrt_f64(inner);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    fn peaking(sample_rate: f64, freq_hz: f64, gain_db: f64, q: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-9 {
            return Self::identity();
        }
        let nyquist = sample_rate * 0.5;
        let fc = clamp_f64(freq_hz, 20.0, nyquist * 0.92);
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TAU * fc / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let q_clamped = clamp_f64(q, 0.25, 12.0);
        let alpha = sin_w0 / (2.0 * q_clamped);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    fn normalize(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        if !a0.is_finite() || abs_f64(a0) < 1.0e-18 {
            return Self::identity();
        }
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    fn magnitude_squared(&self, sample_rate: f64, freq_hz: f64) -> f64 {
        let w = TAU * freq_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(w);
        let cos_2w = cos_w * cos_w - sin_w * sin_w;
        let sin_2w = 2.0 * sin_w * cos_w;

        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -(self.b1 * sin_w + self.b2 * sin_2w);
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -(self.a1 * sin_w + self.a2 * sin_2w);

        let num_mag2 = num_re * num_re + num_im * num_im;
        let den_mag2 = (den_re * den_re + den_im * den_im).max(1.0e-24);
        num_mag2 / den_mag2
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadStage {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadStage {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.coeffs.b0 * x + self.z1;
        let next_z1 = self.coeffs.b1 * x - self.coeffs.a1 * y + self.z2;
        let next_z2 = self.coeffs.b2 * x - self.coeffs.a2 * y;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        if y.is_finite() {
            y
        } else {
            self.reset();
            0.0
        }
    }
}

#[derive(Debug, Clone)]
pub struct PultecPassiveEq {
    sample_rate: f64,
    params: PultecParams,
    low_boost_stage: BiquadStage,
    low_atten_stage: BiquadStage,
    high_boost_stage: BiquadStage,
    high_atten_stage: BiquadStage,
    output_gain_linear: f64,
    metrics: PultecMetrics,
}

impl PultecPassiveEq {
    pub fn new(sample_rate: f64, params: PultecParams) -> Result<Self, PultecError> {
        validate_sample_rate(sample_rate)?;
        params.validate()?;
        let mut instance = Self {
            sample_rate,
            params,
            low_boost_stage: BiquadStage::new(BiquadCoeffs::identity()),
            low_atten_stage: BiquadStage::new(BiquadCoeffs::identity()),
            high_boost_stage: BiquadStage::new(BiquadCoeffs::identity()),
            high_atten_stage: BiquadStage::new(BiquadCoeffs::identity()),
            output_gain_linear: 1.0,
            metrics: PultecMetrics::default(),
        };
        instance.recompute_stages();
        Ok(instance)
    }

    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    pub fn params(&self) -> PultecParams {
        self.params
    }

    pub fn metrics(&self) -> PultecMetrics {
        self.metrics
    }

    pub fn reset_state(&mut self) {
        self.low_boost_stage.reset();
        self.low_atten_stage.reset();
        self.high_boost_stage.reset();
        self.high_atten_stage.reset();
    }

    pub fn reset_metrics(&mut self) {
        self.metrics = PultecMetrics::default();
    }

    pub fn set_params(&mut self, params: PultecParams) -> Result<(), PultecError> {
        params.validate()?;
        self.params = params;
        self.recompute_stages();
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) -> Result<(), PultecError> {
        validate_sample_rate(sample_rate)?;
        self.sample_rate = sample_rate;
        self.recompute_stages();
        self.reset_state();
        Ok(())
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let clean_in = if input.is_finite() {
            input
        } else {
            self.metrics.non_finite_sanitized_count =
                self.metrics.non_finite_sanitized_count.saturating_add(1);
            0.0
        };

        let abs_in = abs_f64(clean_in);
        if abs_in > self.metrics.peak_input {
            self.metrics.peak_input = abs_in;
        }

        let output = if self.params.bypass {
            clean_in
        } else {
            let s1 = self.low_boost_stage.process(clean_in);
            let s2 = self.low_atten_stage.process(s1);
            let s3 = self.high_boost_stage.process(s2);
            let s4 = self.high_atten_stage.process(s3);
            let gained = s4 * self.output_gain_linear;
            let (colored, sat_delta) =
                apply_transformer_stage(gained, self.params.transformer_drive);
            if sat_delta > self.metrics.saturation_peak_amount {
                self.metrics.saturation_peak_amount = sat_delta;
            }
            if colored.is_finite() {
                colored
            } else {
                self.metrics.non_finite_sanitized_count =
                    self.metrics.non_finite_sanitized_count.saturating_add(1);
                0.0
            }
        };

        let abs_out = abs_f64(output);
        if abs_out > self.metrics.peak_output {
            self.metrics.peak_output = abs_out;
        }
        self.metrics.rms_output_squared_ema =
            (1.0 - RMS_ALPHA) * self.metrics.rms_output_squared_ema + RMS_ALPHA * output * output;
        self.metrics.processed_samples = self.metrics.processed_samples.saturating_add(1);

        output
    }

    pub fn process_block(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn evaluate_magnitude_db(&self, freq_hz: f64) -> Result<f64, PultecError> {
        let nyquist = self.sample_rate * 0.5;
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= nyquist {
            return Err(PultecError::InvalidQueryFrequency(freq_hz));
        }
        if self.params.bypass {
            return Ok(0.0);
        }
        let m1 = self
            .low_boost_stage
            .coeffs
            .magnitude_squared(self.sample_rate, freq_hz);
        let m2 = self
            .low_atten_stage
            .coeffs
            .magnitude_squared(self.sample_rate, freq_hz);
        let m3 = self
            .high_boost_stage
            .coeffs
            .magnitude_squared(self.sample_rate, freq_hz);
        let m4 = self
            .high_atten_stage
            .coeffs
            .magnitude_squared(self.sample_rate, freq_hz);
        let gain2 = self.output_gain_linear * self.output_gain_linear;
        let total_mag2 = (m1 * m2 * m3 * m4 * gain2).max(1.0e-24);
        Ok(10.0 * log10_f64(total_mag2))
    }

    pub fn sample_frequency_response(
        &self,
        freqs_hz: &[f64],
        out_db: &mut [f64],
    ) -> Result<usize, PultecError> {
        if out_db.len() < freqs_hz.len() {
            return Err(PultecError::OutputBufferTooShort {
                expected: freqs_hz.len(),
                actual: out_db.len(),
            });
        }
        for (idx, &freq) in freqs_hz.iter().enumerate() {
            out_db[idx] = self.evaluate_magnitude_db(freq)?;
        }
        Ok(freqs_hz.len())
    }

    fn recompute_stages(&mut self) {
        let base_low_hz = self.params.low_freq.as_hz();
        let low_boost_db = self.params.low_boost * LOW_BOOST_DB_PER_UNIT;
        let low_atten_db = -self.params.low_atten * LOW_ATTEN_DB_PER_UNIT;

        let low_boost_fc = base_low_hz * 1.35;
        let low_atten_fc = base_low_hz * 3.20;

        self.low_boost_stage.set_coeffs(BiquadCoeffs::low_shelf(
            self.sample_rate,
            low_boost_fc,
            low_boost_db,
            0.95,
        ));
        self.low_atten_stage.set_coeffs(BiquadCoeffs::low_shelf(
            self.sample_rate,
            low_atten_fc,
            low_atten_db,
            0.75,
        ));

        let high_boost_db = self.params.high_boost * HIGH_BOOST_DB_PER_UNIT;
        let bw_norm = self.params.high_bandwidth / MAX_DIAL;
        let high_q = 2.40 - bw_norm * 1.95;
        self.high_boost_stage.set_coeffs(BiquadCoeffs::peaking(
            self.sample_rate,
            self.params.high_boost_freq.as_hz(),
            high_boost_db,
            high_q,
        ));

        let high_atten_db = -self.params.high_atten * HIGH_ATTEN_DB_PER_UNIT;
        self.high_atten_stage.set_coeffs(BiquadCoeffs::high_shelf(
            self.sample_rate,
            self.params.high_atten_freq.as_hz(),
            high_atten_db,
            0.65,
        ));

        self.output_gain_linear = db_to_linear(self.params.output_gain_db);
    }
}

#[derive(Debug, Clone)]
pub struct PultecStereoEq {
    left: PultecPassiveEq,
    right: PultecPassiveEq,
}

impl PultecStereoEq {
    pub fn new(sample_rate: f64, params: PultecParams) -> Result<Self, PultecError> {
        let left = PultecPassiveEq::new(sample_rate, params)?;
        let right = PultecPassiveEq::new(sample_rate, params)?;
        Ok(Self { left, right })
    }

    pub fn set_params(&mut self, params: PultecParams) -> Result<(), PultecError> {
        params.validate()?;
        self.left.set_params(params)?;
        self.right.set_params(params)?;
        Ok(())
    }

    pub fn process_stereo_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn reset_state(&mut self) {
        self.left.reset_state();
        self.right.reset_state();
    }

    pub fn left_metrics(&self) -> PultecMetrics {
        self.left.metrics()
    }

    pub fn right_metrics(&self) -> PultecMetrics {
        self.right.metrics()
    }
}

fn validate_sample_rate(sample_rate: f64) -> Result<(), PultecError> {
    if !sample_rate.is_finite()
        || sample_rate < MIN_SAMPLE_RATE_HZ
        || sample_rate > MAX_SAMPLE_RATE_HZ
    {
        return Err(PultecError::InvalidSampleRate(sample_rate));
    }
    Ok(())
}

fn apply_transformer_stage(x: f64, drive: f64) -> (f64, f64) {
    if drive <= 1.0e-9 {
        return (x, 0.0);
    }
    let k = 0.25 + drive * 1.75;
    let asym = drive * 0.08;
    let driven = k * (x + asym * x * x);
    let saturated = tanh_f64(driven) / k;
    let delta = abs_f64(saturated - x);
    (saturated, delta)
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR { 0.0 } else { x }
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

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return x;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let half_exp = exp / 2;
    let mut guess = f64::from_bits(((half_exp + 1023) as u64) << 52);
    if guess <= 0.0 || !guess.is_finite() {
        guess = 1.0;
    }
    let mut i = 0usize;
    while i < 8 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let half_pi = PI * 0.5;
    let inv_half_pi = 1.0 / half_pi;
    let k_f = floor_f64(x * inv_half_pi + 0.5);
    let r = x - k_f * half_pi;
    let r2 = r * r;

    let sin_r = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0
                        + r2 * (1.0 / 362_880.0 + r2 * (-1.0 / 39_916_800.0))))));

    let cos_r = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0 + r2 * (1.0 / 40_320.0 + r2 * (-1.0 / 3_628_800.0)))));

    let quad = ((k_f as i64) & 3) as u8;
    match quad {
        0 => (sin_r, cos_r),
        1 => (cos_r, -sin_r),
        2 => (-sin_r, -cos_r),
        _ => (-cos_r, sin_r),
    }
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if x < f { f - 1.0 } else { f }
}

fn exp_f64(x: f64) -> f64 {
    let xc = clamp_f64(x, -700.0, 700.0);
    let k_f = floor_f64(xc / LN_2 + 0.5);
    let k = k_f as i64;
    let r = xc - k_f * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1usize;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }

    let scale_exp = clamp_i64(k + 1023, 1, 2046) as u64;
    let scale = f64::from_bits(scale_exp << 52);
    sum * scale
}

fn clamp_i64(x: i64, lo: i64, hi: i64) -> i64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        exp += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut pow_u = u;
    let mut sum = u;
    let mut denom = 3.0;
    let mut i = 0usize;
    while i < 8 {
        pow_u *= u2;
        sum += pow_u / denom;
        denom += 2.0;
        i += 1;
    }
    (exp as f64) * LN_2 + 2.0 * sum
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

#[cfg(test)]
mod tests;
