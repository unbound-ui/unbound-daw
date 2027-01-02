#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, LN_2, LN_10, PI, TAU};
use core::fmt;

#[cfg(test)]
mod tests;

const BAND_COUNT: usize = 3;
const MAX_RMS_WINDOW_SAMPLES: usize = 2048;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 20.0;
const MIN_CROSSOVER_RATIO: f64 = 1.25;
const NYQUIST_MARGIN: f64 = 0.45;
const MIN_RMS_WINDOW_MS: f64 = 1.0;
const MAX_RMS_WINDOW_MS: f64 = 100.0;
const MIN_THRESHOLD_DB: f64 = -80.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MIN_MAX_BOOST_DB: f64 = 0.0;
const MAX_MAX_BOOST_DB: f64 = 36.0;
const MIN_NOISE_FLOOR_DB: f64 = -120.0;
const MAX_KNEE_DB: f64 = 24.0;
const MIN_TIME_MS: f64 = 0.1;
const MAX_TIME_MS: f64 = 2_000.0;
const MIN_MAKEUP_DB: f64 = -24.0;
const MAX_MAKEUP_DB: f64 = 24.0;
const SILENCE_DB: f64 = -120.0;
const SILENCE_LINEAR: f64 = 1.0e-6;
const RMS_RECALIBRATE_INTERVAL: usize = 4096;
const INV_LN_10: f64 = 1.0 / LN_10;
const DB_TO_LN_SCALE: f64 = LN_10 / 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpwardCompressorError {
    InvalidSampleRate,
    InvalidCrossoverFrequencies,
    InvalidBandThreshold,
    InvalidBandRatio,
    InvalidMaxBoost,
    InvalidNoiseFloor,
    InvalidKneeWidth,
    InvalidRmsWindow,
    InvalidBallistics,
    InvalidMakeupGain,
    InvalidMix,
    BufferLengthMismatch,
}

impl UpwardCompressorError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCrossoverFrequencies => {
                "分频点配置无效：低中与中高分频点须为有限正值、满足最小间隔并低于奈奎斯特上限"
            }
            Self::InvalidBandThreshold => {
                "频段阈值无效：必须为有限值且位于 -80 dBFS 至 0 dBFS 之间"
            }
            Self::InvalidBandRatio => "频段向上压缩比无效：必须为有限值且位于 1.0 至 20.0 之间",
            Self::InvalidMaxBoost => "频段最大提升上限无效：必须为有限值且位于 0 dB 至 36 dB 之间",
            Self::InvalidNoiseFloor => {
                "频段噪底门限无效：必须为有限值、不低于 -120 dBFS 且严格低于频段阈值"
            }
            Self::InvalidKneeWidth => "频段软拐点宽度无效：必须为有限值且位于 0 dB 至 24 dB 之间",
            Self::InvalidRmsWindow => {
                "频段 RMS 检波窗口无效：必须为有限值且位于 1 ms 至 100 ms 之间"
            }
            Self::InvalidBallistics => {
                "频段启动或释放时间无效：必须为有限值且位于 0.1 ms 至 2000 ms 之间"
            }
            Self::InvalidMakeupGain => "频段补偿增益无效：必须为有限值且位于 -24 dB 至 24 dB 之间",
            Self::InvalidMix => "干湿混合比例无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "立体声左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for UpwardCompressorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandIndex {
    Low = 0,
    Mid = 1,
    High = 2,
}

impl BandIndex {
    pub fn as_usize(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandUpwardConfig {
    pub enabled: bool,
    pub threshold_db: f64,
    pub ratio: f64,
    pub max_boost_db: f64,
    pub noise_floor_db: f64,
    pub noise_floor_knee_db: f64,
    pub knee_db: f64,
    pub rms_window_ms: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub makeup_gain_db: f64,
    pub mix: f64,
}

impl Default for BandUpwardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            threshold_db: -24.0,
            ratio: 2.0,
            max_boost_db: 12.0,
            noise_floor_db: -60.0,
            noise_floor_knee_db: 6.0,
            knee_db: 6.0,
            rms_window_ms: 15.0,
            attack_ms: 5.0,
            release_ms: 80.0,
            makeup_gain_db: 0.0,
            mix: 1.0,
        }
    }
}

impl BandUpwardConfig {
    pub fn validate(&self) -> Result<(), UpwardCompressorError> {
        if !in_range_finite(self.threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB) {
            return Err(UpwardCompressorError::InvalidBandThreshold);
        }
        if !in_range_finite(self.ratio, MIN_RATIO, MAX_RATIO) {
            return Err(UpwardCompressorError::InvalidBandRatio);
        }
        if !in_range_finite(self.max_boost_db, MIN_MAX_BOOST_DB, MAX_MAX_BOOST_DB) {
            return Err(UpwardCompressorError::InvalidMaxBoost);
        }
        if !self.noise_floor_db.is_finite()
            || self.noise_floor_db < MIN_NOISE_FLOOR_DB
            || self.noise_floor_db >= self.threshold_db
        {
            return Err(UpwardCompressorError::InvalidNoiseFloor);
        }
        if !in_range_finite(self.knee_db, 0.0, MAX_KNEE_DB)
            || !in_range_finite(self.noise_floor_knee_db, 0.0, MAX_KNEE_DB)
        {
            return Err(UpwardCompressorError::InvalidKneeWidth);
        }
        if !in_range_finite(self.rms_window_ms, MIN_RMS_WINDOW_MS, MAX_RMS_WINDOW_MS) {
            return Err(UpwardCompressorError::InvalidRmsWindow);
        }
        if !in_range_finite(self.attack_ms, MIN_TIME_MS, MAX_TIME_MS)
            || !in_range_finite(self.release_ms, MIN_TIME_MS, MAX_TIME_MS)
        {
            return Err(UpwardCompressorError::InvalidBallistics);
        }
        if !in_range_finite(self.makeup_gain_db, MIN_MAKEUP_DB, MAX_MAKEUP_DB) {
            return Err(UpwardCompressorError::InvalidMakeupGain);
        }
        if !in_range_finite(self.mix, 0.0, 1.0) {
            return Err(UpwardCompressorError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MultibandUpwardConfig {
    pub sample_rate_hz: f64,
    pub low_mid_hz: f64,
    pub mid_high_hz: f64,
    pub bands: [BandUpwardConfig; BAND_COUNT],
    pub output_trim_db: f64,
    pub master_mix: f64,
}

impl Default for MultibandUpwardConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            low_mid_hz: 200.0,
            mid_high_hz: 2_500.0,
            bands: [
                BandUpwardConfig {
                    rms_window_ms: 25.0,
                    attack_ms: 10.0,
                    release_ms: 120.0,
                    ..BandUpwardConfig::default()
                },
                BandUpwardConfig::default(),
                BandUpwardConfig {
                    rms_window_ms: 10.0,
                    attack_ms: 3.0,
                    release_ms: 60.0,
                    ..BandUpwardConfig::default()
                },
            ],
            output_trim_db: 0.0,
            master_mix: 1.0,
        }
    }
}

impl MultibandUpwardConfig {
    pub fn validate(&self) -> Result<(), UpwardCompressorError> {
        if !in_range_finite(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(UpwardCompressorError::InvalidSampleRate);
        }
        let max_crossover = self.sample_rate_hz * NYQUIST_MARGIN;
        if !self.low_mid_hz.is_finite()
            || !self.mid_high_hz.is_finite()
            || self.low_mid_hz < MIN_CROSSOVER_HZ
            || self.mid_high_hz > max_crossover
            || self.mid_high_hz < self.low_mid_hz * MIN_CROSSOVER_RATIO
        {
            return Err(UpwardCompressorError::InvalidCrossoverFrequencies);
        }
        for band in &self.bands {
            band.validate()?;
        }
        if !in_range_finite(self.output_trim_db, MIN_MAKEUP_DB, MAX_MAKEUP_DB) {
            return Err(UpwardCompressorError::InvalidMakeupGain);
        }
        if !in_range_finite(self.master_mix, 0.0, 1.0) {
            return Err(UpwardCompressorError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandTransferEvaluation {
    pub raw_upward_boost_db: f64,
    pub capped_boost_db: f64,
    pub noise_floor_gate: f64,
    pub target_boost_db: f64,
    pub noise_floor_protected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandMeterSnapshot {
    pub input_rms_db: f64,
    pub target_boost_db: f64,
    pub applied_boost_db: f64,
    pub noise_floor_gate: f64,
    pub noise_floor_protected: bool,
}

impl Default for BandMeterSnapshot {
    fn default() -> Self {
        Self {
            input_rms_db: SILENCE_DB,
            target_boost_db: 0.0,
            applied_boost_db: 0.0,
            noise_floor_gate: 0.0,
            noise_floor_protected: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct MultibandUpwardMeterSnapshot {
    pub bands: [BandMeterSnapshot; BAND_COUNT],
}

pub fn evaluate_band_upward_transfer(
    level_db: f64,
    config: &BandUpwardConfig,
) -> BandTransferEvaluation {
    if !config.enabled || !level_db.is_finite() {
        return BandTransferEvaluation {
            raw_upward_boost_db: 0.0,
            capped_boost_db: 0.0,
            noise_floor_gate: 0.0,
            target_boost_db: 0.0,
            noise_floor_protected: true,
        };
    }

    let slope = 1.0 - (1.0 / config.ratio);
    let below_threshold = config.threshold_db - level_db;
    let raw_upward_boost_db = if config.knee_db <= 0.0 {
        if below_threshold > 0.0 {
            below_threshold * slope
        } else {
            0.0
        }
    } else {
        let half_knee = 0.5 * config.knee_db;
        if below_threshold <= -half_knee {
            0.0
        } else if below_threshold >= half_knee {
            below_threshold * slope
        } else {
            let shifted = below_threshold + half_knee;
            slope * (shifted * shifted) / (2.0 * config.knee_db)
        }
    };

    let capped_boost_db = if raw_upward_boost_db > config.max_boost_db {
        config.max_boost_db
    } else if raw_upward_boost_db < 0.0 {
        0.0
    } else {
        raw_upward_boost_db
    };

    let noise_floor_gate = if config.noise_floor_knee_db <= 0.0 {
        if level_db <= config.noise_floor_db {
            0.0
        } else {
            1.0
        }
    } else {
        let half_floor_knee = 0.5 * config.noise_floor_knee_db;
        let low_edge = config.noise_floor_db - half_floor_knee;
        let high_edge = config.noise_floor_db + half_floor_knee;
        if level_db <= low_edge {
            0.0
        } else if level_db >= high_edge {
            1.0
        } else {
            let t = (level_db - low_edge) / config.noise_floor_knee_db;
            t * t * (3.0 - 2.0 * t)
        }
    };

    let target_boost_db = capped_boost_db * noise_floor_gate;
    let noise_floor_protected = noise_floor_gate < 0.999_999;

    BandTransferEvaluation {
        raw_upward_boost_db,
        capped_boost_db,
        noise_floor_gate,
        target_boost_db,
        noise_floor_protected,
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU * cutoff_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (0.5 * one_minus_cos) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (0.5 * one_minus_cos) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn butterworth_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU * cutoff_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (0.5 * one_plus_cos) * inv_a0,
            b1: -one_plus_cos * inv_a0,
            b2: (0.5 * one_plus_cos) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn butterworth_allpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU * cutoff_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let inv_a0 = 1.0 / (1.0 + alpha);
        Self {
            b0: (1.0 - alpha) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: (1.0 + alpha) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, c: BiquadCoeffs) -> f64 {
        let out = c.b0 * input + self.z1;
        self.z1 = c.b1 * input - c.a1 * out + self.z2;
        self.z2 = c.b2 * input - c.a2 * out;
        out
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct LinkwitzRiley4State {
    s1: BiquadState,
    s2: BiquadState,
}

impl LinkwitzRiley4State {
    fn reset(&mut self) {
        self.s1.reset();
        self.s2.reset();
    }

    fn process(&mut self, input: f64, c: BiquadCoeffs) -> f64 {
        let mid = self.s1.process(input, c);
        self.s2.process(mid, c)
    }
}

#[derive(Clone, Copy, Debug)]
struct ThreeBandCrossoverChannel {
    low_lp: LinkwitzRiley4State,
    low_hp: LinkwitzRiley4State,
    low_align_ap: BiquadState,
    high_lp: LinkwitzRiley4State,
    high_hp: LinkwitzRiley4State,
}

impl Default for ThreeBandCrossoverChannel {
    fn default() -> Self {
        Self {
            low_lp: LinkwitzRiley4State::default(),
            low_hp: LinkwitzRiley4State::default(),
            low_align_ap: BiquadState::default(),
            high_lp: LinkwitzRiley4State::default(),
            high_hp: LinkwitzRiley4State::default(),
        }
    }
}

impl ThreeBandCrossoverChannel {
    fn reset(&mut self) {
        self.low_lp.reset();
        self.low_hp.reset();
        self.low_align_ap.reset();
        self.high_lp.reset();
        self.high_hp.reset();
    }

    fn split(&mut self, input: f64, coeffs: &ThreeBandCrossoverCoeffs) -> [f64; BAND_COUNT] {
        let low_raw = self.low_lp.process(input, coeffs.low_lp);
        let upper = self.low_hp.process(input, coeffs.low_hp);
        let low = self.low_align_ap.process(low_raw, coeffs.low_align_ap);
        let mid = self.high_lp.process(upper, coeffs.high_lp);
        let high = self.high_hp.process(upper, coeffs.high_hp);
        [low, mid, high]
    }
}

#[derive(Clone, Copy, Debug)]
struct ThreeBandCrossoverCoeffs {
    low_lp: BiquadCoeffs,
    low_hp: BiquadCoeffs,
    low_align_ap: BiquadCoeffs,
    high_lp: BiquadCoeffs,
    high_hp: BiquadCoeffs,
}

impl ThreeBandCrossoverCoeffs {
    fn compute(low_mid_hz: f64, mid_high_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            low_lp: BiquadCoeffs::butterworth_lowpass(low_mid_hz, sample_rate_hz),
            low_hp: BiquadCoeffs::butterworth_highpass(low_mid_hz, sample_rate_hz),
            low_align_ap: BiquadCoeffs::butterworth_allpass(mid_high_hz, sample_rate_hz),
            high_lp: BiquadCoeffs::butterworth_lowpass(mid_high_hz, sample_rate_hz),
            high_hp: BiquadCoeffs::butterworth_highpass(mid_high_hz, sample_rate_hz),
        }
    }
}

#[derive(Clone, Debug)]
struct RmsWindowDetector {
    ring: [f64; MAX_RMS_WINDOW_SAMPLES],
    window_samples: usize,
    write_idx: usize,
    filled: usize,
    sum_sq: f64,
    ticks_since_recalibrate: usize,
}

impl RmsWindowDetector {
    fn new(window_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            ring: [0.0; MAX_RMS_WINDOW_SAMPLES],
            window_samples: compute_window_samples(window_ms, sample_rate_hz),
            write_idx: 0,
            filled: 0,
            sum_sq: 0.0,
            ticks_since_recalibrate: 0,
        }
    }

    fn set_window(&mut self, window_ms: f64, sample_rate_hz: f64) {
        let next_window = compute_window_samples(window_ms, sample_rate_hz);
        if next_window != self.window_samples {
            self.window_samples = next_window;
            self.reset();
        }
    }

    fn reset(&mut self) {
        for slot in &mut self.ring {
            *slot = 0.0;
        }
        self.write_idx = 0;
        self.filled = 0;
        self.sum_sq = 0.0;
        self.ticks_since_recalibrate = 0;
    }

    fn push_energy(&mut self, energy: f64) -> f64 {
        let clamped_energy = if energy.is_finite() && energy > 0.0 {
            energy
        } else {
            0.0
        };
        let evicted = if self.filled >= self.window_samples {
            self.ring[self.write_idx]
        } else {
            self.filled += 1;
            0.0
        };
        self.ring[self.write_idx] = clamped_energy;
        self.write_idx += 1;
        if self.write_idx >= self.window_samples {
            self.write_idx = 0;
        }

        self.sum_sq += clamped_energy - evicted;
        if self.sum_sq < 0.0 {
            self.sum_sq = 0.0;
        }

        self.ticks_since_recalibrate += 1;
        if self.ticks_since_recalibrate >= RMS_RECALIBRATE_INTERVAL {
            self.ticks_since_recalibrate = 0;
            let mut exact_sum = 0.0;
            let mut idx = 0;
            while idx < self.filled {
                exact_sum += self.ring[idx];
                idx += 1;
            }
            self.sum_sq = exact_sum;
        }

        let denom = if self.filled > 0 {
            self.filled as f64
        } else {
            1.0
        };
        sqrt_f64(self.sum_sq / denom)
    }
}

#[derive(Clone, Debug)]
struct BandDynamicsState {
    detector: RmsWindowDetector,
    applied_boost_db: f64,
    attack_coeff: f64,
    release_coeff: f64,
    makeup_linear: f64,
    last_meter: BandMeterSnapshot,
}

impl BandDynamicsState {
    fn new(config: &BandUpwardConfig, sample_rate_hz: f64) -> Self {
        Self {
            detector: RmsWindowDetector::new(config.rms_window_ms, sample_rate_hz),
            applied_boost_db: 0.0,
            attack_coeff: time_ms_to_coeff(config.attack_ms, sample_rate_hz),
            release_coeff: time_ms_to_coeff(config.release_ms, sample_rate_hz),
            makeup_linear: db_to_linear(config.makeup_gain_db),
            last_meter: BandMeterSnapshot::default(),
        }
    }

    fn update_params(&mut self, config: &BandUpwardConfig, sample_rate_hz: f64) {
        self.detector
            .set_window(config.rms_window_ms, sample_rate_hz);
        self.attack_coeff = time_ms_to_coeff(config.attack_ms, sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(config.release_ms, sample_rate_hz);
        self.makeup_linear = db_to_linear(config.makeup_gain_db);
    }

    fn reset(&mut self) {
        self.detector.reset();
        self.applied_boost_db = 0.0;
        self.last_meter = BandMeterSnapshot::default();
    }

    fn step_gain(&mut self, energy: f64, config: &BandUpwardConfig) -> f64 {
        let rms = self.detector.push_energy(energy);
        let rms_db = linear_to_db(rms);
        let eval = evaluate_band_upward_transfer(rms_db, config);

        let coeff = if eval.target_boost_db < self.applied_boost_db {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.applied_boost_db =
            coeff * self.applied_boost_db + (1.0 - coeff) * eval.target_boost_db;

        if self.applied_boost_db < 0.0 {
            self.applied_boost_db = 0.0;
        } else if self.applied_boost_db > config.max_boost_db {
            self.applied_boost_db = config.max_boost_db;
        }

        self.last_meter = BandMeterSnapshot {
            input_rms_db: rms_db,
            target_boost_db: eval.target_boost_db,
            applied_boost_db: self.applied_boost_db,
            noise_floor_gate: eval.noise_floor_gate,
            noise_floor_protected: eval.noise_floor_protected,
        };

        if !config.enabled {
            return 1.0;
        }

        let wet_gain = db_to_linear(self.applied_boost_db) * self.makeup_linear;
        (1.0 - config.mix) + config.mix * wet_gain
    }
}

#[derive(Clone, Debug)]
pub struct MultibandUpwardCompressorRmsDsp {
    config: MultibandUpwardConfig,
    crossover_coeffs: ThreeBandCrossoverCoeffs,
    crossover_left: ThreeBandCrossoverChannel,
    crossover_right: ThreeBandCrossoverChannel,
    bands: [BandDynamicsState; BAND_COUNT],
    output_trim_linear: f64,
}

impl MultibandUpwardCompressorRmsDsp {
    pub fn new(config: MultibandUpwardConfig) -> Result<Self, UpwardCompressorError> {
        config.validate()?;
        let crossover_coeffs = ThreeBandCrossoverCoeffs::compute(
            config.low_mid_hz,
            config.mid_high_hz,
            config.sample_rate_hz,
        );
        let bands = [
            BandDynamicsState::new(&config.bands[0], config.sample_rate_hz),
            BandDynamicsState::new(&config.bands[1], config.sample_rate_hz),
            BandDynamicsState::new(&config.bands[2], config.sample_rate_hz),
        ];
        Ok(Self {
            output_trim_linear: db_to_linear(config.output_trim_db),
            config,
            crossover_coeffs,
            crossover_left: ThreeBandCrossoverChannel::default(),
            crossover_right: ThreeBandCrossoverChannel::default(),
            bands,
        })
    }

    pub fn config(&self) -> &MultibandUpwardConfig {
        &self.config
    }

    pub fn update_config(
        &mut self,
        config: MultibandUpwardConfig,
    ) -> Result<(), UpwardCompressorError> {
        config.validate()?;
        self.crossover_coeffs = ThreeBandCrossoverCoeffs::compute(
            config.low_mid_hz,
            config.mid_high_hz,
            config.sample_rate_hz,
        );
        for idx in 0..BAND_COUNT {
            self.bands[idx].update_params(&config.bands[idx], config.sample_rate_hz);
        }
        self.output_trim_linear = db_to_linear(config.output_trim_db);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.crossover_left.reset();
        self.crossover_right.reset();
        for band in &mut self.bands {
            band.reset();
        }
    }

    pub fn process_sample_mono(&mut self, input: f64) -> f64 {
        let dry = sanitize_sample(input);
        let split = self.crossover_left.split(dry, &self.crossover_coeffs);
        let mut wet = 0.0;
        for idx in 0..BAND_COUNT {
            let energy = split[idx] * split[idx];
            let gain = self.bands[idx].step_gain(energy, &self.config.bands[idx]);
            wet += split[idx] * gain;
        }
        let mixed = (1.0 - self.config.master_mix) * dry + self.config.master_mix * wet;
        sanitize_sample(mixed * self.output_trim_linear)
    }

    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        let split_l = self.crossover_left.split(dry_l, &self.crossover_coeffs);
        let split_r = self.crossover_right.split(dry_r, &self.crossover_coeffs);
        let mut wet_l = 0.0;
        let mut wet_r = 0.0;
        for idx in 0..BAND_COUNT {
            let energy = 0.5 * (split_l[idx] * split_l[idx] + split_r[idx] * split_r[idx]);
            let gain = self.bands[idx].step_gain(energy, &self.config.bands[idx]);
            wet_l += split_l[idx] * gain;
            wet_r += split_r[idx] * gain;
        }
        let mixed_l = (1.0 - self.config.master_mix) * dry_l + self.config.master_mix * wet_l;
        let mixed_r = (1.0 - self.config.master_mix) * dry_r + self.config.master_mix * wet_r;
        (
            sanitize_sample(mixed_l * self.output_trim_linear),
            sanitize_sample(mixed_r * self.output_trim_linear),
        )
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), UpwardCompressorError> {
        if left.len() != right.len() {
            return Err(UpwardCompressorError::BufferLengthMismatch);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_sample_stereo(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(())
    }

    pub fn meter_snapshot(&self) -> MultibandUpwardMeterSnapshot {
        MultibandUpwardMeterSnapshot {
            bands: [
                self.bands[0].last_meter,
                self.bands[1].last_meter,
                self.bands[2].last_meter,
            ],
        }
    }

    pub fn band_meter(&self, band: BandIndex) -> BandMeterSnapshot {
        self.bands[band.as_usize()].last_meter
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= SILENCE_DB {
        return 0.0;
    }
    exp_f64(db * DB_TO_LN_SCALE)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= SILENCE_LINEAR {
        return SILENCE_DB;
    }
    let db = 20.0 * ln_f64(linear) * INV_LN_10;
    if db < SILENCE_DB { SILENCE_DB } else { db }
}

fn sanitize_sample(sample: f64) -> f64 {
    if sample.is_finite() { sample } else { 0.0 }
}

fn in_range_finite(value: f64, min_val: f64, max_val: f64) -> bool {
    value.is_finite() && value >= min_val && value <= max_val
}

fn compute_window_samples(window_ms: f64, sample_rate_hz: f64) -> usize {
    let raw = (window_ms * 0.001 * sample_rate_hz) + 0.5;
    let count = if raw < 1.0 {
        1
    } else if raw >= (MAX_RMS_WINDOW_SAMPLES as f64) {
        MAX_RMS_WINDOW_SAMPLES
    } else {
        raw as usize
    };
    count
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let tau_samples = (time_ms * 0.001) * sample_rate_hz;
    if tau_samples <= 0.0 {
        0.0
    } else {
        exp_f64(-1.0 / tau_samples)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let half_exp = exp >> 1;
    let guess_bits = (((half_exp + 1023) as u64) << 52) | (bits & 0x000f_ffff_ffff_ffff);
    let mut y = f64::from_bits(guess_bits);
    let mut iter = 0;
    while iter < 7 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -1_000.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mut mantissa = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52));
    if mantissa > 1.414_213_562_373_095_1 {
        mantissa *= 0.5;
        exp += 1;
    }
    let u = (mantissa - 1.0) / (mantissa + 1.0);
    let u2 = u * u;
    let mut term = u;
    let mut sum = u;
    let mut k = 3.0;
    let mut step = 0;
    while step < 8 {
        term *= u2;
        sum += term / k;
        k += 2.0;
        step += 1;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let scaled = x / LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1.0;
    while n <= 12.0 {
        term *= r / n;
        sum += term;
        n += 1.0;
    }
    let pow2 = f64::from_bits(((k + 1023) as u64) << 52);
    sum * pow2
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let turns = x / TAU;
    let k_turns = if turns >= 0.0 {
        (turns + 0.5) as i64
    } else {
        (turns - 0.5) as i64
    };
    let mut r = x - (k_turns as f64) * TAU;
    if r > PI {
        r -= TAU;
    } else if r < -PI {
        r += TAU;
    }

    let q_raw = (r + FRAC_PI_4) / FRAC_PI_2;
    let q = if q_raw >= 0.0 {
        q_raw as i64
    } else {
        (q_raw as i64) - 1
    };
    let t = r - (q as f64) * FRAC_PI_2;
    let t2 = t * t;

    let sin_t = t
        * (1.0
            - t2 / 6.0
                * (1.0
                    - t2 / 20.0
                        * (1.0
                            - t2 / 42.0
                                * (1.0 - t2 / 72.0 * (1.0 - t2 / 110.0 * (1.0 - t2 / 156.0))))));
    let cos_t = 1.0
        - t2 / 2.0
            * (1.0
                - t2 / 12.0
                    * (1.0
                        - t2 / 30.0 * (1.0 - t2 / 56.0 * (1.0 - t2 / 90.0 * (1.0 - t2 / 132.0)))));

    let quad = ((q % 4) + 4) % 4;
    match quad {
        0 => (sin_t, cos_t),
        1 => (cos_t, -sin_t),
        2 => (-sin_t, -cos_t),
        _ => (-cos_t, sin_t),
    }
}
