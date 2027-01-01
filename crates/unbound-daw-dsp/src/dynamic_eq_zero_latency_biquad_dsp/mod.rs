#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, LN_2, LN_10, LOG10_E, PI};
use core::fmt;

#[cfg(test)]
mod tests;

const MAX_BANDS: usize = 8;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_FREQ_HZ: f64 = 10.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_Q: f64 = 0.1;
const MAX_Q: f64 = 24.0;
const MIN_GAIN_DB: f64 = -36.0;
const MAX_GAIN_DB: f64 = 36.0;
const MIN_THRESHOLD_DB: f64 = -120.0;
const MAX_THRESHOLD_DB: f64 = 24.0;
const MAX_RATIO: f64 = 100.0;
const MAX_KNEE_DB: f64 = 48.0;
const MAX_RANGE_DB: f64 = 36.0;
const MIN_TIME_MS: f64 = 0.05;
const MAX_TIME_MS: f64 = 5_000.0;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const LINEAR_FLOOR: f64 = 1.0e-12;
const DB_FLOOR: f64 = -240.0;
const DEFAULT_COEFF_RAMP_SAMPLES: u32 = 32;
const MAX_COEFF_RAMP_SAMPLES: u32 = 4_096;

pub fn max_bands() -> usize {
    MAX_BANDS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicEqError {
    InvalidSampleRate,
    InvalidBandCount,
    InvalidBandIndex,
    InvalidFrequency,
    InvalidQFactor,
    InvalidGainDb,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidRangeDb,
    InvalidTimeMs,
    InvalidRampSamples,
    BufferLengthMismatch,
}

impl fmt::Display for DynamicEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于有效范围内",
            Self::InvalidBandCount => "频段数量超出允许范围",
            Self::InvalidBandIndex => "频段索引越界",
            Self::InvalidFrequency => "频段中心频率必须为有限正数",
            Self::InvalidQFactor => "品质因数必须为有限正数且处于有效范围内",
            Self::InvalidGainDb => "增益分贝值必须为有限数值且处于有效范围内",
            Self::InvalidThresholdDb => "动态阈值分贝值必须为有限数值且处于有效范围内",
            Self::InvalidRatio => "动态比率必须为有限数值且不小于一",
            Self::InvalidKneeDb => "拐点宽度必须为有限非负数值且处于有效范围内",
            Self::InvalidRangeDb => "动态调节范围必须为有限非负数值且处于有效范围内",
            Self::InvalidTimeMs => "时间常数必须为有限正数且处于有效范围内",
            Self::InvalidRampSamples => "系数平滑步数超出允许范围",
            Self::BufferLengthMismatch => "主信号与侧链缓冲区长度不一致",
        };
        f.write_str(msg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterShape {
    Bell,
    LowShelf,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicMode {
    Compress,
    Expand,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandConfig {
    pub enabled: bool,
    pub shape: FilterShape,
    pub frequency_hz: f64,
    pub q: f64,
    pub static_gain_db: f64,
    pub detector_mode: DetectorMode,
    pub dynamic_mode: DynamicMode,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub range_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub sidechain_q: f64,
    pub coeff_ramp_samples: u32,
}

impl BandConfig {
    pub fn default_bell(frequency_hz: f64) -> Self {
        Self {
            enabled: true,
            shape: FilterShape::Bell,
            frequency_hz,
            q: 1.0,
            static_gain_db: 0.0,
            detector_mode: DetectorMode::Rms,
            dynamic_mode: DynamicMode::Compress,
            threshold_db: -18.0,
            ratio: 3.0,
            knee_db: 6.0,
            range_db: 12.0,
            attack_ms: 5.0,
            release_ms: 60.0,
            sidechain_q: 1.414_213_562_373_095_1,
            coeff_ramp_samples: DEFAULT_COEFF_RAMP_SAMPLES,
        }
    }

    pub fn validate(&self) -> Result<(), DynamicEqError> {
        if !self.frequency_hz.is_finite() || self.frequency_hz <= 0.0 {
            return Err(DynamicEqError::InvalidFrequency);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(DynamicEqError::InvalidQFactor);
        }
        if !self.sidechain_q.is_finite() || self.sidechain_q < MIN_Q || self.sidechain_q > MAX_Q {
            return Err(DynamicEqError::InvalidQFactor);
        }
        if !self.static_gain_db.is_finite()
            || self.static_gain_db < MIN_GAIN_DB
            || self.static_gain_db > MAX_GAIN_DB
        {
            return Err(DynamicEqError::InvalidGainDb);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DynamicEqError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < 1.0 || self.ratio > MAX_RATIO {
            return Err(DynamicEqError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < 0.0 || self.knee_db > MAX_KNEE_DB {
            return Err(DynamicEqError::InvalidKneeDb);
        }
        if !self.range_db.is_finite() || self.range_db < 0.0 || self.range_db > MAX_RANGE_DB {
            return Err(DynamicEqError::InvalidRangeDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_TIME_MS
            || self.attack_ms > MAX_TIME_MS
        {
            return Err(DynamicEqError::InvalidTimeMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_TIME_MS
            || self.release_ms > MAX_TIME_MS
        {
            return Err(DynamicEqError::InvalidTimeMs);
        }
        if self.coeff_ramp_samples == 0 || self.coeff_ramp_samples > MAX_COEFF_RAMP_SAMPLES {
            return Err(DynamicEqError::InvalidRampSamples);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqConfig {
    pub sample_rate_hz: f64,
    pub band_count: usize,
    pub bypass: bool,
    pub bypass_ramp_ms: f64,
    pub coeff_update_interval: u32,
}

impl DynamicEqConfig {
    pub fn new(sample_rate_hz: f64, band_count: usize) -> Self {
        Self {
            sample_rate_hz,
            band_count,
            bypass: false,
            bypass_ramp_ms: 5.0,
            coeff_update_interval: 8,
        }
    }

    pub fn validate(&self) -> Result<(), DynamicEqError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DynamicEqError::InvalidSampleRate);
        }
        if self.band_count == 0 || self.band_count > MAX_BANDS {
            return Err(DynamicEqError::InvalidBandCount);
        }
        if !self.bypass_ramp_ms.is_finite()
            || self.bypass_ramp_ms < MIN_TIME_MS
            || self.bypass_ramp_ms > MAX_TIME_MS
        {
            return Err(DynamicEqError::InvalidTimeMs);
        }
        if self.coeff_update_interval == 0 || self.coeff_update_interval > MAX_COEFF_RAMP_SAMPLES {
            return Err(DynamicEqError::InvalidRampSamples);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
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

    pub fn design_eq(
        shape: FilterShape,
        freq_hz: f64,
        sample_rate_hz: f64,
        q: f64,
        gain_db: f64,
    ) -> Self {
        let clamped_freq = clamp_frequency_hz(freq_hz, sample_rate_hz);
        let clamped_q = q.clamp(MIN_Q, MAX_Q);
        let clamped_gain = gain_db.clamp(MIN_GAIN_DB, MAX_GAIN_DB);
        if clamped_gain.abs() < 1.0e-9 {
            return Self::identity();
        }
        let omega = 2.0 * PI * clamped_freq / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let a = pow10_f64(clamped_gain / 40.0);
        let alpha = sin_w / (2.0 * clamped_q);

        let (b0, b1, b2, a0, a1, a2) = match shape {
            FilterShape::Bell => (
                1.0 + alpha * a,
                -2.0 * cos_w,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos_w,
                1.0 - alpha / a,
            ),
            FilterShape::LowShelf => {
                let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
                let a_plus = a + 1.0;
                let a_minus = a - 1.0;
                (
                    a * (a_plus - a_minus * cos_w + two_sqrt_a_alpha),
                    2.0 * a * (a_minus - a_plus * cos_w),
                    a * (a_plus - a_minus * cos_w - two_sqrt_a_alpha),
                    a_plus + a_minus * cos_w + two_sqrt_a_alpha,
                    -2.0 * (a_minus + a_plus * cos_w),
                    a_plus + a_minus * cos_w - two_sqrt_a_alpha,
                )
            }
            FilterShape::HighShelf => {
                let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
                let a_plus = a + 1.0;
                let a_minus = a - 1.0;
                (
                    a * (a_plus + a_minus * cos_w + two_sqrt_a_alpha),
                    -2.0 * a * (a_minus + a_plus * cos_w),
                    a * (a_plus + a_minus * cos_w - two_sqrt_a_alpha),
                    a_plus - a_minus * cos_w + two_sqrt_a_alpha,
                    2.0 * (a_minus - a_plus * cos_w),
                    a_plus - a_minus * cos_w - two_sqrt_a_alpha,
                )
            }
        };

        normalize_biquad(b0, b1, b2, a0, a1, a2)
    }

    pub fn design_bandpass(freq_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let clamped_freq = clamp_frequency_hz(freq_hz, sample_rate_hz);
        let clamped_q = q.clamp(MIN_Q, MAX_Q);
        let omega = 2.0 * PI * clamped_freq / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * clamped_q);
        normalize_biquad(alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos_w, 1.0 - alpha)
    }

    pub fn magnitude_linear(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        if !freq_hz.is_finite() || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return 1.0;
        }
        let f = freq_hz.clamp(0.0, 0.5 * sample_rate_hz);
        let w = 2.0 * PI * f / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(w);
        let (sin_2w, cos_2w) = sin_cos_f64(2.0 * w);

        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -self.b1 * sin_w - self.b2 * sin_2w;
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -self.a1 * sin_w - self.a2 * sin_2w;

        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = (den_re * den_re + den_im * den_im).max(DENORMAL_FLOOR);
        sqrt_f64(num_sq / den_sq)
    }

    pub fn magnitude_db(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        linear_to_db(self.magnitude_linear(freq_hz, sample_rate_hz))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandMeterState {
    pub enabled: bool,
    pub clamped_frequency_hz: f64,
    pub envelope_linear: f64,
    pub envelope_db: f64,
    pub dynamic_gain_db: f64,
    pub total_gain_db: f64,
    pub current_coeffs: BiquadCoeffs,
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64, c: &BiquadCoeffs) -> f64 {
        let y = c.b0 * x + self.z1;
        let next_z1 = c.b1 * x - c.a1 * y + self.z2;
        let next_z2 = c.b2 * x - c.a2 * y;
        self.z1 = flush_denormal(sanitize_sample(next_z1));
        self.z2 = flush_denormal(sanitize_sample(next_z2));
        flush_denormal(sanitize_sample(y))
    }
}

#[derive(Debug, Clone, Copy)]
struct CoeffRamp {
    current: BiquadCoeffs,
    target: BiquadCoeffs,
    step: BiquadCoeffs,
    remaining: u32,
}

impl CoeffRamp {
    fn new(initial: BiquadCoeffs) -> Self {
        Self {
            current: initial,
            target: initial,
            step: BiquadCoeffs {
                b0: 0.0,
                b1: 0.0,
                b2: 0.0,
                a1: 0.0,
                a2: 0.0,
            },
            remaining: 0,
        }
    }

    fn set_target(&mut self, target: BiquadCoeffs, ramp_samples: u32) {
        let steps = ramp_samples.max(1);
        let inv = 1.0 / f64::from(steps);
        self.target = target;
        self.step = BiquadCoeffs {
            b0: (target.b0 - self.current.b0) * inv,
            b1: (target.b1 - self.current.b1) * inv,
            b2: (target.b2 - self.current.b2) * inv,
            a1: (target.a1 - self.current.a1) * inv,
            a2: (target.a2 - self.current.a2) * inv,
        };
        self.remaining = steps;
    }

    fn snap(&mut self, coeffs: BiquadCoeffs) {
        self.current = coeffs;
        self.target = coeffs;
        self.step = BiquadCoeffs {
            b0: 0.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        };
        self.remaining = 0;
    }

    fn advance(&mut self) -> BiquadCoeffs {
        if self.remaining > 0 {
            self.remaining -= 1;
            if self.remaining == 0 {
                self.current = self.target;
            } else {
                self.current.b0 += self.step.b0;
                self.current.b1 += self.step.b1;
                self.current.b2 += self.step.b2;
                self.current.a1 += self.step.a1;
                self.current.a2 += self.step.a2;
            }
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct SidechainDetector {
    filter_coeffs: BiquadCoeffs,
    filter_state: BiquadState,
    attack_coeff: f64,
    release_coeff: f64,
    envelope_state: f64,
    envelope_linear: f64,
    envelope_db: f64,
}

impl SidechainDetector {
    fn new(config: &BandConfig, sample_rate_hz: f64) -> Self {
        let mut detector = Self {
            filter_coeffs: BiquadCoeffs::design_bandpass(
                config.frequency_hz,
                sample_rate_hz,
                config.sidechain_q,
            ),
            filter_state: BiquadState::new(),
            attack_coeff: time_ms_to_pole(config.attack_ms, sample_rate_hz),
            release_coeff: time_ms_to_pole(config.release_ms, sample_rate_hz),
            envelope_state: 0.0,
            envelope_linear: 0.0,
            envelope_db: DB_FLOOR,
        };
        detector.reset();
        detector
    }

    fn reconfigure(&mut self, config: &BandConfig, sample_rate_hz: f64) {
        self.filter_coeffs =
            BiquadCoeffs::design_bandpass(config.frequency_hz, sample_rate_hz, config.sidechain_q);
        self.attack_coeff = time_ms_to_pole(config.attack_ms, sample_rate_hz);
        self.release_coeff = time_ms_to_pole(config.release_ms, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.filter_state.reset();
        self.envelope_state = 0.0;
        self.envelope_linear = 0.0;
        self.envelope_db = DB_FLOOR;
    }

    fn process(&mut self, sidechain_sample: f64, mode: DetectorMode) -> f64 {
        let filtered = self
            .filter_state
            .process(sidechain_sample, &self.filter_coeffs);
        let input_energy = match mode {
            DetectorMode::Peak => filtered.abs(),
            DetectorMode::Rms => filtered * filtered,
        };
        let coeff = if input_energy > self.envelope_state {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let next = coeff * self.envelope_state + (1.0 - coeff) * input_energy;
        self.envelope_state = flush_denormal(sanitize_sample(next.max(0.0)));
        self.envelope_linear = match mode {
            DetectorMode::Peak => self.envelope_state,
            DetectorMode::Rms => flush_denormal(sqrt_f64(self.envelope_state)),
        };
        self.envelope_db = if self.envelope_linear <= LINEAR_FLOOR {
            DB_FLOOR
        } else {
            linear_to_db(self.envelope_linear)
        };
        self.envelope_db
    }
}

#[derive(Debug, Clone, Copy)]
struct DynamicEqBand {
    config: BandConfig,
    clamped_frequency_hz: f64,
    detector: SidechainDetector,
    audio_state: BiquadState,
    coeff_ramp: CoeffRamp,
    dynamic_gain_db: f64,
    total_gain_db: f64,
    update_counter: u32,
}

impl DynamicEqBand {
    fn new(config: BandConfig, sample_rate_hz: f64) -> Self {
        let clamped_freq = clamp_frequency_hz(config.frequency_hz, sample_rate_hz);
        let initial_coeffs = if config.enabled {
            BiquadCoeffs::design_eq(
                config.shape,
                clamped_freq,
                sample_rate_hz,
                config.q,
                config.static_gain_db,
            )
        } else {
            BiquadCoeffs::identity()
        };
        Self {
            config,
            clamped_frequency_hz: clamped_freq,
            detector: SidechainDetector::new(&config, sample_rate_hz),
            audio_state: BiquadState::new(),
            coeff_ramp: CoeffRamp::new(initial_coeffs),
            dynamic_gain_db: 0.0,
            total_gain_db: if config.enabled {
                config.static_gain_db
            } else {
                0.0
            },
            update_counter: 0,
        }
    }

    fn reconfigure(&mut self, config: BandConfig, sample_rate_hz: f64) {
        self.config = config;
        self.clamped_frequency_hz = clamp_frequency_hz(config.frequency_hz, sample_rate_hz);
        self.detector.reconfigure(&config, sample_rate_hz);
        let target_gain = if config.enabled {
            (config.static_gain_db + self.dynamic_gain_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB)
        } else {
            0.0
        };
        self.total_gain_db = target_gain;
        let target_coeffs = if config.enabled {
            BiquadCoeffs::design_eq(
                config.shape,
                self.clamped_frequency_hz,
                sample_rate_hz,
                config.q,
                target_gain,
            )
        } else {
            BiquadCoeffs::identity()
        };
        self.coeff_ramp
            .set_target(target_coeffs, config.coeff_ramp_samples);
        self.update_counter = 0;
    }

    fn reset(&mut self, sample_rate_hz: f64) {
        self.detector.reset();
        self.audio_state.reset();
        self.dynamic_gain_db = 0.0;
        self.total_gain_db = if self.config.enabled {
            self.config.static_gain_db
        } else {
            0.0
        };
        let coeffs = if self.config.enabled {
            BiquadCoeffs::design_eq(
                self.config.shape,
                self.clamped_frequency_hz,
                sample_rate_hz,
                self.config.q,
                self.config.static_gain_db,
            )
        } else {
            BiquadCoeffs::identity()
        };
        self.coeff_ramp.snap(coeffs);
        self.update_counter = 0;
    }

    fn process_sample(
        &mut self,
        input: f64,
        sidechain: f64,
        sample_rate_hz: f64,
        coeff_update_interval: u32,
    ) -> f64 {
        let env_db = self.detector.process(sidechain, self.config.detector_mode);
        let dyn_gain = if self.config.enabled {
            compute_dynamic_gain_db(
                env_db,
                self.config.threshold_db,
                self.config.ratio,
                self.config.knee_db,
                self.config.range_db,
                self.config.dynamic_mode,
            )
        } else {
            0.0
        };
        self.dynamic_gain_db = dyn_gain;
        self.total_gain_db = if self.config.enabled {
            (self.config.static_gain_db + dyn_gain).clamp(MIN_GAIN_DB, MAX_GAIN_DB)
        } else {
            0.0
        };

        if self.update_counter == 0 {
            let target_coeffs = if self.config.enabled {
                BiquadCoeffs::design_eq(
                    self.config.shape,
                    self.clamped_frequency_hz,
                    sample_rate_hz,
                    self.config.q,
                    self.total_gain_db,
                )
            } else {
                BiquadCoeffs::identity()
            };
            self.coeff_ramp
                .set_target(target_coeffs, self.config.coeff_ramp_samples);
        }
        self.update_counter += 1;
        if self.update_counter >= coeff_update_interval {
            self.update_counter = 0;
        }

        let active_coeffs = self.coeff_ramp.advance();
        self.audio_state.process(input, &active_coeffs)
    }

    fn meter_state(&self) -> BandMeterState {
        BandMeterState {
            enabled: self.config.enabled,
            clamped_frequency_hz: self.clamped_frequency_hz,
            envelope_linear: self.detector.envelope_linear,
            envelope_db: self.detector.envelope_db,
            dynamic_gain_db: self.dynamic_gain_db,
            total_gain_db: self.total_gain_db,
            current_coeffs: self.coeff_ramp.current,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DynamicEqProcessor {
    sample_rate_hz: f64,
    band_count: usize,
    bypass_target: bool,
    bypass_mix: f64,
    bypass_step: f64,
    coeff_update_interval: u32,
    bands: [DynamicEqBand; MAX_BANDS],
}

impl DynamicEqProcessor {
    pub fn new(config: DynamicEqConfig) -> Result<Self, DynamicEqError> {
        config.validate()?;
        let default_freqs = [
            80.0, 250.0, 600.0, 1_500.0, 3_500.0, 6_000.0, 10_000.0, 14_000.0,
        ];
        let mut bands =
            [DynamicEqBand::new(BandConfig::default_bell(1_000.0), config.sample_rate_hz);
                MAX_BANDS];
        let mut idx = 0;
        while idx < MAX_BANDS {
            let mut band_cfg = BandConfig::default_bell(default_freqs[idx]);
            band_cfg.enabled = idx < config.band_count;
            bands[idx] = DynamicEqBand::new(band_cfg, config.sample_rate_hz);
            idx += 1;
        }
        let ramp_samples = ((config.bypass_ramp_ms * 0.001) * config.sample_rate_hz).max(1.0);
        let initial_mix = if config.bypass { 1.0 } else { 0.0 };
        Ok(Self {
            sample_rate_hz: config.sample_rate_hz,
            band_count: config.band_count,
            bypass_target: config.bypass,
            bypass_mix: initial_mix,
            bypass_step: 1.0 / ramp_samples,
            coeff_update_interval: config.coeff_update_interval,
            bands,
        })
    }

    pub fn latency_samples(&self) -> usize {
        0
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn band_count(&self) -> usize {
        self.band_count
    }

    pub fn set_band_config(
        &mut self,
        index: usize,
        config: BandConfig,
    ) -> Result<(), DynamicEqError> {
        if index >= self.band_count {
            return Err(DynamicEqError::InvalidBandIndex);
        }
        config.validate()?;
        self.bands[index].reconfigure(config, self.sample_rate_hz);
        Ok(())
    }

    pub fn band_config(&self, index: usize) -> Result<BandConfig, DynamicEqError> {
        if index >= self.band_count {
            return Err(DynamicEqError::InvalidBandIndex);
        }
        Ok(self.bands[index].config)
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass_target = bypass;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypass_target
    }

    pub fn bypass_mix(&self) -> f64 {
        self.bypass_mix
    }

    pub fn reset(&mut self) {
        let mut idx = 0;
        while idx < self.band_count {
            self.bands[idx].reset(self.sample_rate_hz);
            idx += 1;
        }
        self.bypass_mix = if self.bypass_target { 1.0 } else { 0.0 };
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        self.process_sample_with_sidechain(input, input)
    }

    pub fn process_sample_with_sidechain(&mut self, input: f64, sidechain: f64) -> f64 {
        let clean_in = flush_denormal(sanitize_sample(input));
        let clean_sc = flush_denormal(sanitize_sample(sidechain));

        let mut wet = clean_in;
        let mut idx = 0;
        while idx < self.band_count {
            wet = self.bands[idx].process_sample(
                wet,
                clean_sc,
                self.sample_rate_hz,
                self.coeff_update_interval,
            );
            idx += 1;
        }

        let target_mix = if self.bypass_target { 1.0 } else { 0.0 };
        if self.bypass_mix < target_mix {
            self.bypass_mix = (self.bypass_mix + self.bypass_step).min(target_mix);
        } else if self.bypass_mix > target_mix {
            self.bypass_mix = (self.bypass_mix - self.bypass_step).max(target_mix);
        }

        let out = wet * (1.0 - self.bypass_mix) + clean_in * self.bypass_mix;
        flush_denormal(sanitize_sample(out))
    }

    pub fn process_block(&mut self, samples: &mut [f64]) {
        for sample in samples.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block_with_sidechain(
        &mut self,
        samples: &mut [f64],
        sidechain: &[f64],
    ) -> Result<(), DynamicEqError> {
        if samples.len() != sidechain.len() {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < samples.len() {
            samples[idx] = self.process_sample_with_sidechain(samples[idx], sidechain[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn band_state(&self, index: usize) -> Result<BandMeterState, DynamicEqError> {
        if index >= self.band_count {
            return Err(DynamicEqError::InvalidBandIndex);
        }
        Ok(self.bands[index].meter_state())
    }

    pub fn band_magnitude_db(&self, index: usize, freq_hz: f64) -> Result<f64, DynamicEqError> {
        if index >= self.band_count {
            return Err(DynamicEqError::InvalidBandIndex);
        }
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return Err(DynamicEqError::InvalidFrequency);
        }
        Ok(self.bands[index]
            .coeff_ramp
            .current
            .magnitude_db(freq_hz, self.sample_rate_hz))
    }

    pub fn total_magnitude_db(&self, freq_hz: f64) -> Result<f64, DynamicEqError> {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return Err(DynamicEqError::InvalidFrequency);
        }
        let mut total_db = 0.0;
        let mut idx = 0;
        while idx < self.band_count {
            total_db += self.bands[idx]
                .coeff_ramp
                .current
                .magnitude_db(freq_hz, self.sample_rate_hz);
            idx += 1;
        }
        let wet_lin = db_to_linear(total_db);
        let blended = wet_lin * (1.0 - self.bypass_mix) + self.bypass_mix;
        Ok(linear_to_db(blended))
    }
}

pub fn compute_dynamic_gain_db(
    env_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
    range_db: f64,
    mode: DynamicMode,
) -> f64 {
    if !env_db.is_finite()
        || !threshold_db.is_finite()
        || !ratio.is_finite()
        || !knee_db.is_finite()
        || !range_db.is_finite()
        || ratio <= 1.0
        || range_db <= 0.0
    {
        return 0.0;
    }
    let over = env_db - threshold_db;
    let half_knee = knee_db.max(0.0) * 0.5;
    let effective_over = if half_knee > 0.0 && over > -half_knee && over < half_knee {
        let shifted = over + half_knee;
        (shifted * shifted) / (2.0 * knee_db)
    } else if over >= half_knee {
        over
    } else {
        0.0
    };
    let delta_mag = (effective_over * (1.0 - 1.0 / ratio)).clamp(0.0, range_db);
    match mode {
        DynamicMode::Compress => -delta_mag,
        DynamicMode::Expand => delta_mag,
    }
}

pub fn clamp_frequency_hz(freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let max_freq = (sample_rate_hz * MAX_NYQUIST_RATIO).max(MIN_FREQ_HZ);
    if !freq_hz.is_finite() {
        return MIN_FREQ_HZ;
    }
    freq_hz.clamp(MIN_FREQ_HZ, max_freq)
}

fn normalize_biquad(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> BiquadCoeffs {
    if !a0.is_finite() || a0.abs() < 1.0e-18 {
        return BiquadCoeffs::identity();
    }
    let inv_a0 = 1.0 / a0;
    let coeffs = BiquadCoeffs {
        b0: b0 * inv_a0,
        b1: b1 * inv_a0,
        b2: b2 * inv_a0,
        a1: a1 * inv_a0,
        a2: a2 * inv_a0,
    };
    if coeffs.b0.is_finite()
        && coeffs.b1.is_finite()
        && coeffs.b2.is_finite()
        && coeffs.a1.is_finite()
        && coeffs.a2.is_finite()
    {
        coeffs
    } else {
        BiquadCoeffs::identity()
    }
}

fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

fn flush_denormal(x: f64) -> f64 {
    if x.abs() < DENORMAL_FLOOR { 0.0 } else { x }
}

fn time_ms_to_pole(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (time_ms * 0.001 * sample_rate_hz).max(1.0);
    exp_f64(-1.0 / samples).clamp(0.0, 0.999_999_9)
}

fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    let clamped = linear.max(LINEAR_FLOOR);
    (20.0 * log10_f64(clamped)).max(DB_FLOOR)
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1));
    let mut iter = 0;
    while iter < 6 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let scaled = x / FRAC_PI_2;
    let q = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (q as f64) * FRAC_PI_2;
    let r2 = r * r;

    let sin_r = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0 + r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))));
    let cos_r = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0 + r2 * (-1.0 / 720.0 + r2 * (1.0 / 40_320.0 - r2 / 3_628_800.0))));

    match q.rem_euclid(4) {
        0 => (sin_r, cos_r),
        1 => (cos_r, -sin_r),
        2 => (-sin_r, -cos_r),
        _ => (-cos_r, sin_r),
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-700.0, 700.0);
    let k_float = clamped / LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = clamped - f64::from(k) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / f64::from(n);
        sum += term;
        n += 1;
    }
    let pow2 = f64::from_bits(((k + 1023) as u64) << 52);
    sum * pow2
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mantissa_bits);
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        exp += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut power = y;
    let mut sum = 0.0;
    let mut denom = 1.0;
    let mut idx = 0;
    while idx < 9 {
        sum += power / denom;
        power *= y2;
        denom += 2.0;
        idx += 1;
    }
    2.0 * sum + f64::from(exp) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * LOG10_E
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}
