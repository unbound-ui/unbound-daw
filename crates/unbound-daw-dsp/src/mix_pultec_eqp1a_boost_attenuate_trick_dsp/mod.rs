#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TWO_PI: f64 = 2.0 * PI;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const QUARTER_PI: f64 = core::f64::consts::FRAC_PI_4;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_2: f64 = core::f64::consts::LOG2_E;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const DENORMAL_FLOOR: f64 = 1.0e-20;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_DIAL: f64 = 0.0;
const MAX_DIAL: f64 = 10.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const MAX_LOW_BOOST_DB: f64 = 13.5;
const MAX_LOW_ATTEN_DB: f64 = 17.5;
const MAX_HIGH_BOOST_DB: f64 = 18.0;
const MAX_HIGH_ATTEN_DB: f64 = 16.0;
const MAX_NYQUIST_RATIO: f64 = 0.49;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PultecError {
    InvalidSampleRate,
    InvalidLowBoostDial,
    InvalidLowAttenDial,
    InvalidHighBoostDial,
    InvalidHighBandwidthDial,
    InvalidHighAttenDial,
    InvalidOutputTrimDb,
    InvalidFrequency,
    InvalidQualityFactor,
}

impl fmt::Display for PultecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 384000 Hz 的有限值范围内",
            Self::InvalidLowBoostDial => "低频提升旋钮无效，必须在 0.0 到 10.0 的有限值范围内",
            Self::InvalidLowAttenDial => "低频衰减旋钮无效，必须在 0.0 到 10.0 的有限值范围内",
            Self::InvalidHighBoostDial => "高频提升旋钮无效，必须在 0.0 到 10.0 的有限值范围内",
            Self::InvalidHighBandwidthDial => "高频带宽旋钮无效，必须在 0.0 到 10.0 的有限值范围内",
            Self::InvalidHighAttenDial => "高频衰减旋钮无效，必须在 0.0 到 10.0 的有限值范围内",
            Self::InvalidOutputTrimDb => {
                "输出微调增益无效，必须在 -24.0 dB 到 +24.0 dB 的有限值范围内"
            }
            Self::InvalidFrequency => "滤波频率无效，必须为大于 0 且低于奈奎斯特频率的有限值",
            Self::InvalidQualityFactor => "品质因数 Q 无效，必须为大于 0.05 且不超过 20.0 的有限值",
        };
        f.write_str(msg)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LowFreqBand {
    Hz20,
    Hz30,
    Hz60,
    Hz100,
}

impl LowFreqBand {
    pub fn boost_hz(self) -> f64 {
        match self {
            Self::Hz20 => 20.0,
            Self::Hz30 => 30.0,
            Self::Hz60 => 60.0,
            Self::Hz100 => 100.0,
        }
    }

    pub fn atten_hz(self) -> f64 {
        match self {
            Self::Hz20 => 42.0,
            Self::Hz30 => 62.0,
            Self::Hz60 => 122.0,
            Self::Hz100 => 205.0,
        }
    }

    pub fn boost_slope_q(self) -> f64 {
        match self {
            Self::Hz20 => 0.62,
            Self::Hz30 => 0.65,
            Self::Hz60 => 0.68,
            Self::Hz100 => 0.72,
        }
    }

    pub fn atten_slope_q(self) -> f64 {
        match self {
            Self::Hz20 => 0.56,
            Self::Hz30 => 0.58,
            Self::Hz60 => 0.60,
            Self::Hz100 => 0.64,
        }
    }

    pub fn all() -> [Self; 4] {
        [Self::Hz20, Self::Hz30, Self::Hz60, Self::Hz100]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HighBoostFreq {
    Khz3,
    Khz4,
    Khz5,
    Khz8,
    Khz10,
    Khz12,
    Khz16,
}

impl HighBoostFreq {
    pub fn hz(self) -> f64 {
        match self {
            Self::Khz3 => 3_000.0,
            Self::Khz4 => 4_000.0,
            Self::Khz5 => 5_000.0,
            Self::Khz8 => 8_000.0,
            Self::Khz10 => 10_000.0,
            Self::Khz12 => 12_000.0,
            Self::Khz16 => 16_000.0,
        }
    }

    pub fn all() -> [Self; 7] {
        [
            Self::Khz3,
            Self::Khz4,
            Self::Khz5,
            Self::Khz8,
            Self::Khz10,
            Self::Khz12,
            Self::Khz16,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HighAttenFreq {
    Khz5,
    Khz10,
    Khz20,
}

impl HighAttenFreq {
    pub fn hz(self) -> f64 {
        match self {
            Self::Khz5 => 5_000.0,
            Self::Khz10 => 10_000.0,
            Self::Khz20 => 20_000.0,
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::Khz5, Self::Khz10, Self::Khz20]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PultecParams {
    pub low_freq: LowFreqBand,
    pub low_boost_dial: f64,
    pub low_atten_dial: f64,
    pub high_boost_freq: HighBoostFreq,
    pub high_boost_dial: f64,
    pub high_bandwidth_dial: f64,
    pub high_atten_freq: HighAttenFreq,
    pub high_atten_dial: f64,
    pub output_trim_db: f64,
    pub bypass: bool,
}

impl Default for PultecParams {
    fn default() -> Self {
        Self {
            low_freq: LowFreqBand::Hz60,
            low_boost_dial: 0.0,
            low_atten_dial: 0.0,
            high_boost_freq: HighBoostFreq::Khz10,
            high_boost_dial: 0.0,
            high_bandwidth_dial: 5.0,
            high_atten_freq: HighAttenFreq::Khz10,
            high_atten_dial: 0.0,
            output_trim_db: 0.0,
            bypass: false,
        }
    }
}

impl PultecParams {
    pub fn validate(&self) -> Result<(), PultecError> {
        if !self.low_boost_dial.is_finite()
            || self.low_boost_dial < MIN_DIAL
            || self.low_boost_dial > MAX_DIAL
        {
            return Err(PultecError::InvalidLowBoostDial);
        }
        if !self.low_atten_dial.is_finite()
            || self.low_atten_dial < MIN_DIAL
            || self.low_atten_dial > MAX_DIAL
        {
            return Err(PultecError::InvalidLowAttenDial);
        }
        if !self.high_boost_dial.is_finite()
            || self.high_boost_dial < MIN_DIAL
            || self.high_boost_dial > MAX_DIAL
        {
            return Err(PultecError::InvalidHighBoostDial);
        }
        if !self.high_bandwidth_dial.is_finite()
            || self.high_bandwidth_dial < MIN_DIAL
            || self.high_bandwidth_dial > MAX_DIAL
        {
            return Err(PultecError::InvalidHighBandwidthDial);
        }
        if !self.high_atten_dial.is_finite()
            || self.high_atten_dial < MIN_DIAL
            || self.high_atten_dial > MAX_DIAL
        {
            return Err(PultecError::InvalidHighAttenDial);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(PultecError::InvalidOutputTrimDb);
        }
        Ok(())
    }

    pub fn low_boost_db(&self) -> f64 {
        let norm = clamp_f64(self.low_boost_dial / MAX_DIAL, 0.0, 1.0);
        let curved = norm * (0.72 + 0.28 * norm);
        curved * MAX_LOW_BOOST_DB
    }

    pub fn low_atten_db(&self) -> f64 {
        let norm = clamp_f64(self.low_atten_dial / MAX_DIAL, 0.0, 1.0);
        let curved = norm * (0.78 + 0.22 * norm);
        -curved * MAX_LOW_ATTEN_DB
    }

    pub fn high_boost_db(&self) -> f64 {
        let norm = clamp_f64(self.high_boost_dial / MAX_DIAL, 0.0, 1.0);
        let curved = norm * (0.68 + 0.32 * norm);
        curved * MAX_HIGH_BOOST_DB
    }

    pub fn high_boost_q(&self) -> f64 {
        let norm = clamp_f64(self.high_bandwidth_dial / MAX_DIAL, 0.0, 1.0);
        let max_q = 2.40;
        let min_q = 0.45;
        max_q * pow_f64(min_q / max_q, norm)
    }

    pub fn high_atten_db(&self) -> f64 {
        let norm = clamp_f64(self.high_atten_dial / MAX_DIAL, 0.0, 1.0);
        let curved = norm * (0.76 + 0.24 * norm);
        -curved * MAX_HIGH_ATTEN_DB
    }

    pub fn classic_trick_preset(low_freq: LowFreqBand, boost_dial: f64, atten_dial: f64) -> Self {
        Self {
            low_freq,
            low_boost_dial: clamp_f64(boost_dial, MIN_DIAL, MAX_DIAL),
            low_atten_dial: clamp_f64(atten_dial, MIN_DIAL, MAX_DIAL),
            high_boost_freq: HighBoostFreq::Khz10,
            high_boost_dial: 0.0,
            high_bandwidth_dial: 6.0,
            high_atten_freq: HighAttenFreq::Khz10,
            high_atten_dial: 0.0,
            output_trim_db: 0.0,
            bypass: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn is_finite(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
    }

    pub fn magnitude_sq(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        if !freq_hz.is_finite() || !sample_rate.is_finite() || sample_rate <= 0.0 || freq_hz < 0.0 {
            return 0.0;
        }
        let w = TWO_PI * (freq_hz / sample_rate);
        let (s1, c1) = sin_cos_approx(w);
        let (s2, c2) = sin_cos_approx(2.0 * w);

        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);

        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq <= DENORMAL_FLOOR || !num_sq.is_finite() || !den_sq.is_finite() {
            return 0.0;
        }
        num_sq / den_sq
    }

    pub fn magnitude_db(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        let mag_sq = self.magnitude_sq(freq_hz, sample_rate);
        if mag_sq <= DENORMAL_FLOOR {
            return -200.0;
        }
        10.0 * ln_approx(mag_sq) / LN_10
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    pub fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process_sample(&mut self, x: f64, coeffs: &BiquadCoeffs) -> (f64, bool) {
        let mut sanitized = false;
        let input = if x.is_finite() {
            x
        } else {
            sanitized = true;
            0.0
        };
        if !coeffs.is_finite() {
            self.reset();
            return (0.0, true);
        }
        let y = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * y + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * y;

        if !y.is_finite() || !next_z1.is_finite() || !next_z2.is_finite() {
            self.reset();
            return (0.0, true);
        }

        self.z1 = if abs_f64(next_z1) < DENORMAL_FLOOR {
            0.0
        } else {
            next_z1
        };
        self.z2 = if abs_f64(next_z2) < DENORMAL_FLOOR {
            0.0
        } else {
            next_z2
        };

        let out = if abs_f64(y) < DENORMAL_FLOOR { 0.0 } else { y };
        (out, sanitized)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PultecStages {
    pub low_boost: BiquadCoeffs,
    pub low_atten: BiquadCoeffs,
    pub high_boost: BiquadCoeffs,
    pub high_atten: BiquadCoeffs,
    pub output_gain: f64,
}

impl PultecStages {
    pub fn identity() -> Self {
        Self {
            low_boost: BiquadCoeffs::identity(),
            low_atten: BiquadCoeffs::identity(),
            high_boost: BiquadCoeffs::identity(),
            high_atten: BiquadCoeffs::identity(),
            output_gain: 1.0,
        }
    }

    pub fn magnitude_db(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        let mut total = self.low_boost.magnitude_db(freq_hz, sample_rate)
            + self.low_atten.magnitude_db(freq_hz, sample_rate)
            + self.high_boost.magnitude_db(freq_hz, sample_rate)
            + self.high_atten.magnitude_db(freq_hz, sample_rate);
        if self.output_gain > DENORMAL_FLOOR && self.output_gain.is_finite() {
            total += linear_to_db(self.output_gain);
        }
        total
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockMetrics {
    pub frames_processed: usize,
    pub sanitized_samples: usize,
    pub peak_abs_micro: u64,
}

impl BlockMetrics {
    pub fn zero() -> Self {
        Self {
            frames_processed: 0,
            sanitized_samples: 0,
            peak_abs_micro: 0,
        }
    }

    pub fn peak_abs(&self) -> f64 {
        (self.peak_abs_micro as f64) * 1.0e-6
    }
}

#[derive(Clone, Copy, Debug)]
struct FilterBank {
    low_boost: BiquadState,
    low_atten: BiquadState,
    high_boost: BiquadState,
    high_atten: BiquadState,
}

impl FilterBank {
    fn zero() -> Self {
        Self {
            low_boost: BiquadState::zero(),
            low_atten: BiquadState::zero(),
            high_boost: BiquadState::zero(),
            high_atten: BiquadState::zero(),
        }
    }

    fn reset(&mut self) {
        self.low_boost.reset();
        self.low_atten.reset();
        self.high_boost.reset();
        self.high_atten.reset();
    }

    fn process_sample(&mut self, input: f64, stages: &PultecStages) -> (f64, bool) {
        let (s1, bad1) = self.low_boost.process_sample(input, &stages.low_boost);
        let (s2, bad2) = self.low_atten.process_sample(s1, &stages.low_atten);
        let (s3, bad3) = self.high_boost.process_sample(s2, &stages.high_boost);
        let (s4, bad4) = self.high_atten.process_sample(s3, &stages.high_atten);
        let scaled = s4 * stages.output_gain;
        if !scaled.is_finite() {
            self.reset();
            return (0.0, true);
        }
        (scaled, bad1 || bad2 || bad3 || bad4)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PultecEqp1aProcessor {
    sample_rate: f64,
    params: PultecParams,
    stages: PultecStages,
    left: FilterBank,
    right: FilterBank,
    total_sanitized: u64,
}

impl PultecEqp1aProcessor {
    pub fn new(sample_rate: f64, params: PultecParams) -> Result<Self, PultecError> {
        validate_sample_rate(sample_rate)?;
        params.validate()?;
        let stages = design_pultec_stages(sample_rate, &params)?;
        Ok(Self {
            sample_rate,
            params,
            stages,
            left: FilterBank::zero(),
            right: FilterBank::zero(),
            total_sanitized: 0,
        })
    }

    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    pub fn params(&self) -> PultecParams {
        self.params
    }

    pub fn stages(&self) -> PultecStages {
        self.stages
    }

    pub fn total_sanitized(&self) -> u64 {
        self.total_sanitized
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) -> Result<(), PultecError> {
        validate_sample_rate(sample_rate)?;
        let stages = design_pultec_stages(sample_rate, &self.params)?;
        self.sample_rate = sample_rate;
        self.stages = stages;
        self.reset();
        Ok(())
    }

    pub fn set_params(&mut self, params: PultecParams) -> Result<(), PultecError> {
        params.validate()?;
        let stages = design_pultec_stages(self.sample_rate, &params)?;
        self.params = params;
        self.stages = stages;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn magnitude_db(&self, freq_hz: f64) -> f64 {
        if self.params.bypass {
            return 0.0;
        }
        self.stages.magnitude_db(freq_hz, self.sample_rate)
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        if !input.is_finite() {
            self.total_sanitized = self.total_sanitized.saturating_add(1);
            return 0.0;
        }
        if self.params.bypass {
            return input;
        }
        let (out, bad) = self.left.process_sample(input as f64, &self.stages);
        if bad {
            self.total_sanitized = self.total_sanitized.saturating_add(1);
        }
        if out.is_finite() { out as f32 } else { 0.0 }
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f32]) -> BlockMetrics {
        let mut sanitized = 0usize;
        let mut peak = 0.0_f64;
        for sample in buffer.iter_mut() {
            let raw = *sample;
            if !raw.is_finite() {
                *sample = 0.0;
                sanitized += 1;
                self.total_sanitized = self.total_sanitized.saturating_add(1);
                continue;
            }
            if self.params.bypass {
                let mag = abs_f64(raw as f64);
                if mag > peak {
                    peak = mag;
                }
                continue;
            }
            let (out, bad) = self.left.process_sample(raw as f64, &self.stages);
            if bad {
                sanitized += 1;
                self.total_sanitized = self.total_sanitized.saturating_add(1);
            }
            let clean = if out.is_finite() { out } else { 0.0 };
            let mag = abs_f64(clean);
            if mag > peak {
                peak = mag;
            }
            *sample = clean as f32;
        }
        BlockMetrics {
            frames_processed: buffer.len(),
            sanitized_samples: sanitized,
            peak_abs_micro: peak_to_micro(peak),
        }
    }

    pub fn process_stereo_block(&mut self, left: &mut [f32], right: &mut [f32]) -> BlockMetrics {
        let frames = if left.len() < right.len() {
            left.len()
        } else {
            right.len()
        };
        let mut sanitized = 0usize;
        let mut peak = 0.0_f64;
        let mut i = 0usize;
        while i < frames {
            let l_raw = left[i];
            let r_raw = right[i];

            let l_clean = if !l_raw.is_finite() {
                sanitized += 1;
                self.total_sanitized = self.total_sanitized.saturating_add(1);
                0.0
            } else if self.params.bypass {
                l_raw as f64
            } else {
                let (out, bad) = self.left.process_sample(l_raw as f64, &self.stages);
                if bad {
                    sanitized += 1;
                    self.total_sanitized = self.total_sanitized.saturating_add(1);
                }
                if out.is_finite() { out } else { 0.0 }
            };

            let r_clean = if !r_raw.is_finite() {
                sanitized += 1;
                self.total_sanitized = self.total_sanitized.saturating_add(1);
                0.0
            } else if self.params.bypass {
                r_raw as f64
            } else {
                let (out, bad) = self.right.process_sample(r_raw as f64, &self.stages);
                if bad {
                    sanitized += 1;
                    self.total_sanitized = self.total_sanitized.saturating_add(1);
                }
                if out.is_finite() { out } else { 0.0 }
            };

            let l_mag = abs_f64(l_clean);
            let r_mag = abs_f64(r_clean);
            if l_mag > peak {
                peak = l_mag;
            }
            if r_mag > peak {
                peak = r_mag;
            }

            left[i] = l_clean as f32;
            right[i] = r_clean as f32;
            i += 1;
        }
        BlockMetrics {
            frames_processed: frames,
            sanitized_samples: sanitized,
            peak_abs_micro: peak_to_micro(peak),
        }
    }
}

pub fn design_pultec_stages(
    sample_rate: f64,
    params: &PultecParams,
) -> Result<PultecStages, PultecError> {
    validate_sample_rate(sample_rate)?;
    params.validate()?;

    let nyquist_cap = sample_rate * MAX_NYQUIST_RATIO;

    let low_boost_db = params.low_boost_db();
    let low_boost = if abs_f64(low_boost_db) < 1.0e-6 {
        BiquadCoeffs::identity()
    } else {
        let fc = clamp_f64(params.low_freq.boost_hz(), 10.0, nyquist_cap);
        design_low_shelf(
            sample_rate,
            fc,
            params.low_freq.boost_slope_q(),
            low_boost_db,
        )?
    };

    let low_atten_db = params.low_atten_db();
    let low_atten = if abs_f64(low_atten_db) < 1.0e-6 {
        BiquadCoeffs::identity()
    } else {
        let fc = clamp_f64(params.low_freq.atten_hz(), 15.0, nyquist_cap);
        design_low_shelf(
            sample_rate,
            fc,
            params.low_freq.atten_slope_q(),
            low_atten_db,
        )?
    };

    let high_boost_db = params.high_boost_db();
    let high_boost = if abs_f64(high_boost_db) < 1.0e-6 {
        BiquadCoeffs::identity()
    } else {
        let fc = clamp_f64(params.high_boost_freq.hz(), 100.0, nyquist_cap);
        design_peaking_eq(sample_rate, fc, params.high_boost_q(), high_boost_db)?
    };

    let high_atten_db = params.high_atten_db();
    let high_atten = if abs_f64(high_atten_db) < 1.0e-6 {
        BiquadCoeffs::identity()
    } else {
        let fc = clamp_f64(params.high_atten_freq.hz(), 100.0, nyquist_cap);
        design_high_shelf(sample_rate, fc, 0.7071067811865476, high_atten_db)?
    };

    Ok(PultecStages {
        low_boost,
        low_atten,
        high_boost,
        high_atten,
        output_gain: db_to_linear(params.output_trim_db),
    })
}

pub fn design_low_shelf(
    sample_rate: f64,
    freq_hz: f64,
    q: f64,
    gain_db: f64,
) -> Result<BiquadCoeffs, PultecError> {
    validate_filter_args(sample_rate, freq_hz, q)?;
    if !gain_db.is_finite() {
        return Err(PultecError::InvalidOutputTrimDb);
    }
    let a = pow10_approx(gain_db / 40.0);
    let w0 = TWO_PI * (freq_hz / sample_rate);
    let (sin_w0, cos_w0) = sin_cos_approx(w0);
    let alpha = sin_w0 / (2.0 * q);
    let two_sqrt_a_alpha = 2.0 * sqrt_approx(a) * alpha;

    let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
    let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
    let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
    let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
    let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
    let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

    normalize_biquad(b0, b1, b2, a0, a1, a2)
}

pub fn design_high_shelf(
    sample_rate: f64,
    freq_hz: f64,
    q: f64,
    gain_db: f64,
) -> Result<BiquadCoeffs, PultecError> {
    validate_filter_args(sample_rate, freq_hz, q)?;
    if !gain_db.is_finite() {
        return Err(PultecError::InvalidOutputTrimDb);
    }
    let a = pow10_approx(gain_db / 40.0);
    let w0 = TWO_PI * (freq_hz / sample_rate);
    let (sin_w0, cos_w0) = sin_cos_approx(w0);
    let alpha = sin_w0 / (2.0 * q);
    let two_sqrt_a_alpha = 2.0 * sqrt_approx(a) * alpha;

    let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
    let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
    let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
    let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
    let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
    let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

    normalize_biquad(b0, b1, b2, a0, a1, a2)
}

pub fn design_peaking_eq(
    sample_rate: f64,
    freq_hz: f64,
    q: f64,
    gain_db: f64,
) -> Result<BiquadCoeffs, PultecError> {
    validate_filter_args(sample_rate, freq_hz, q)?;
    if !gain_db.is_finite() {
        return Err(PultecError::InvalidOutputTrimDb);
    }
    let a = pow10_approx(gain_db / 40.0);
    let w0 = TWO_PI * (freq_hz / sample_rate);
    let (sin_w0, cos_w0) = sin_cos_approx(w0);
    let alpha = sin_w0 / (2.0 * q);

    let b0 = 1.0 + alpha * a;
    let b1 = -2.0 * cos_w0;
    let b2 = 1.0 - alpha * a;
    let a0 = 1.0 + alpha / a;
    let a1 = -2.0 * cos_w0;
    let a2 = 1.0 - alpha / a;

    normalize_biquad(b0, b1, b2, a0, a1, a2)
}

fn validate_sample_rate(sample_rate: f64) -> Result<(), PultecError> {
    if !sample_rate.is_finite() || sample_rate < MIN_SAMPLE_RATE || sample_rate > MAX_SAMPLE_RATE {
        return Err(PultecError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_filter_args(sample_rate: f64, freq_hz: f64, q: f64) -> Result<(), PultecError> {
    validate_sample_rate(sample_rate)?;
    let max_freq = sample_rate * MAX_NYQUIST_RATIO;
    if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz > max_freq {
        return Err(PultecError::InvalidFrequency);
    }
    if !q.is_finite() || q < 0.05 || q > 20.0 {
        return Err(PultecError::InvalidQualityFactor);
    }
    Ok(())
}

fn normalize_biquad(
    b0: f64,
    b1: f64,
    b2: f64,
    a0: f64,
    a1: f64,
    a2: f64,
) -> Result<BiquadCoeffs, PultecError> {
    if !a0.is_finite() || abs_f64(a0) <= DENORMAL_FLOOR {
        return Err(PultecError::InvalidFrequency);
    }
    let inv_a0 = 1.0 / a0;
    let coeffs = BiquadCoeffs {
        b0: b0 * inv_a0,
        b1: b1 * inv_a0,
        b2: b2 * inv_a0,
        a1: a1 * inv_a0,
        a2: a2 * inv_a0,
    };
    if !coeffs.is_finite() {
        return Err(PultecError::InvalidFrequency);
    }
    Ok(coeffs)
}

fn peak_to_micro(peak: f64) -> u64 {
    if !peak.is_finite() || peak <= 0.0 {
        return 0;
    }
    let scaled = peak * 1_000_000.0;
    if scaled >= (u64::MAX as f64) {
        u64::MAX
    } else {
        scaled as u64
    }
}

pub fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

pub fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

pub fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    if x >= 4_503_599_627_370_496.0 || x <= -4_503_599_627_370_496.0 {
        return x;
    }
    let i = x as i64;
    let f = i as f64;
    if x < 0.0 && f != x { f - 1.0 } else { f }
}

pub fn sqrt_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut scaled = x;
    let mut exp_shift = 0i32;
    while scaled >= 4.0 {
        scaled *= 0.25;
        exp_shift += 1;
    }
    while scaled < 0.25 {
        scaled *= 4.0;
        exp_shift -= 1;
    }
    let mut y = 0.5 * (1.0 + scaled);
    let mut i = 0u32;
    while i < 8 {
        y = 0.5 * (y + scaled / y);
        i += 1;
    }
    if exp_shift > 0 {
        let mut s = 0i32;
        while s < exp_shift {
            y *= 2.0;
            s += 1;
        }
    } else if exp_shift < 0 {
        let mut s = 0i32;
        while s < -exp_shift {
            y *= 0.5;
            s += 1;
        }
    }
    y
}

pub fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 700.0 {
        return f64::INFINITY;
    }
    if x < -700.0 {
        return 0.0;
    }
    let kf = floor_f64(x * INV_LN_2 + 0.5);
    let k = kf as i32;
    let r = x - kf * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1u32;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }

    let clamped_k = if k > 1023 {
        1023
    } else if k < -1022 {
        -1022
    } else {
        k
    };
    let pow2_bits = ((clamped_k + 1023) as u64) << 52;
    sum * f64::from_bits(pow2_bits)
}

pub fn ln_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i32;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp_raw - 1023;
    if m > SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 1u32;
    while n <= 14 {
        term *= y2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    (e as f64) * LN_2 + 2.0 * sum
}

pub fn pow10_approx(x: f64) -> f64 {
    exp_approx(x * LN_10)
}

pub fn pow_f64(base: f64, exp: f64) -> f64 {
    if base <= 0.0 {
        return 0.0;
    }
    exp_approx(exp * ln_approx(base))
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    pow10_approx(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 1.0e-15 {
        return -300.0;
    }
    20.0 * ln_approx(linear) / LN_10
}

pub fn sin_cos_approx(angle_rad: f64) -> (f64, f64) {
    if !angle_rad.is_finite() {
        return (0.0, 1.0);
    }
    let turns = floor_f64((angle_rad + PI) / TWO_PI);
    let mut x = angle_rad - turns * TWO_PI;

    let mut negate_sin = false;
    let mut negate_cos = false;

    if x > HALF_PI {
        x = PI - x;
        negate_cos = true;
    } else if x < -HALF_PI {
        x = -PI - x;
        negate_cos = true;
    }

    let swap = if x > QUARTER_PI {
        x = HALF_PI - x;
        true
    } else if x < -QUARTER_PI {
        x = -HALF_PI - x;
        negate_sin = true;
        negate_cos = !negate_cos;
        true
    } else {
        false
    };

    let x2 = x * x;
    let s = x
        * (1.0
            - x2 / 6.0
                * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0)))));
    let c = 1.0
        - x2 / 2.0 * (1.0 - x2 / 12.0 * (1.0 - x2 / 30.0 * (1.0 - x2 / 56.0 * (1.0 - x2 / 90.0))));

    let (mut sin_v, mut cos_v) = if swap { (c, s) } else { (s, c) };
    if negate_sin {
        sin_v = -sin_v;
    }
    if negate_cos {
        cos_v = -cos_v;
    }
    (sin_v, cos_v)
}

#[cfg(test)]
mod tests;
