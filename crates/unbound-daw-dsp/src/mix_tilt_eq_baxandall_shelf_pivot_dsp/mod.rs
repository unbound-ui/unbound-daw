#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, LN_2, LN_10, LOG10_E, PI, SQRT_2};
use core::fmt;

const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_PIVOT_HZ: f64 = 20.0;
const MAX_NYQUIST_RATIO: f64 = 0.48;
const MIN_TILT_DB: f64 = -18.0;
const MAX_TILT_DB: f64 = 18.0;
const MIN_SHELF_DB: f64 = -18.0;
const MAX_SHELF_DB: f64 = 18.0;
const MIN_SHELF_SPREAD_OCTAVES: f64 = 0.0;
const MAX_SHELF_SPREAD_OCTAVES: f64 = 4.0;
const MIN_SHELF_SLOPE: f64 = 0.1;
const MAX_SHELF_SLOPE: f64 = 2.0;
const MIN_OUTPUT_TRIM_DB: f64 = -24.0;
const MAX_OUTPUT_TRIM_DB: f64 = 24.0;
const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const MAX_CHANNELS: usize = 8;
const DEFAULT_TILT_SLOPE: f64 = 0.5;
const BUTTERWORTH_Q: f64 = 1.0 / SQRT_2;
const FLAT_EPS_DB: f64 = 1.0e-4;
const DENORMAL_GUARD: f64 = 1.0e-30;
const MIN_LIN_FLOOR: f64 = 1.0e-12;
const RMS_ALPHA: f64 = 0.002;
const COEFF_UPDATE_EPS: f64 = 1.0e-5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltBaxandallError {
    InvalidSampleRate,
    InvalidPivotFrequency,
    InvalidTiltDb,
    InvalidShelfGainDb,
    InvalidShelfSpread,
    InvalidShelfSlope,
    InvalidLowCutHz,
    InvalidHighCutHz,
    InvalidOutputTrimDb,
    InvalidSmoothingMs,
    InvalidChannelCount,
    InvalidChannelIndex,
    BufferLengthMismatch,
    NonFiniteInput,
}

impl fmt::Display for TiltBaxandallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且在 8000 至 384000 Hz 范围内",
            Self::InvalidPivotFrequency => "枢轴频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidTiltDb => "倾斜增益必须在 -18.0 至 +18.0 dB 范围内",
            Self::InvalidShelfGainDb => "搁架增益必须在 -18.0 至 +18.0 dB 范围内",
            Self::InvalidShelfSpread => "搁架对称偏移量必须在 0.0 至 4.0 八度范围内",
            Self::InvalidShelfSlope => "搁架斜率必须在 0.1 至 2.0 范围内",
            Self::InvalidLowCutHz => "低切频率必须为有限非负数且低于奈奎斯特频率",
            Self::InvalidHighCutHz => "高切频率必须为有限非负数且低于奈奎斯特频率",
            Self::InvalidOutputTrimDb => "输出补偿增益必须在 -24.0 至 +24.0 dB 范围内",
            Self::InvalidSmoothingMs => "参数平滑时间必须在 0.0 至 500.0 毫秒范围内",
            Self::InvalidChannelCount => "声道数量必须在 1 至 8 之间",
            Self::InvalidChannelIndex => "声道索引超出当前处理器声道范围",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::NonFiniteInput => "检测到非有限输入采样值",
        };
        f.write_str(message)
    }
}

impl core::error::Error for TiltBaxandallError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqMode {
    TiltOnly,
    BaxandallShelf,
    HybridTiltBaxandall,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltBaxandallConfig {
    pub sample_rate: f64,
    pub mode: EqMode,
    pub pivot_hz: f64,
    pub tilt_db: f64,
    pub low_shelf_db: f64,
    pub high_shelf_db: f64,
    pub shelf_spread_octaves: f64,
    pub shelf_slope: f64,
    pub low_cut_hz: f64,
    pub high_cut_hz: f64,
    pub output_trim_db: f64,
    pub smoothing_ms: f64,
    pub auto_bypass_flat: bool,
    pub bypass: bool,
}

impl Default for TiltBaxandallConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            mode: EqMode::HybridTiltBaxandall,
            pivot_hz: 1_000.0,
            tilt_db: 0.0,
            low_shelf_db: 0.0,
            high_shelf_db: 0.0,
            shelf_spread_octaves: 1.0,
            shelf_slope: 0.65,
            low_cut_hz: 0.0,
            high_cut_hz: 0.0,
            output_trim_db: 0.0,
            smoothing_ms: 10.0,
            auto_bypass_flat: true,
            bypass: false,
        }
    }
}

impl TiltBaxandallConfig {
    pub fn validate(&self) -> Result<(), TiltBaxandallError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(TiltBaxandallError::InvalidSampleRate);
        }
        let max_freq = self.sample_rate * MAX_NYQUIST_RATIO;
        if !self.pivot_hz.is_finite() || self.pivot_hz < MIN_PIVOT_HZ || self.pivot_hz > max_freq {
            return Err(TiltBaxandallError::InvalidPivotFrequency);
        }
        if !self.tilt_db.is_finite() || self.tilt_db < MIN_TILT_DB || self.tilt_db > MAX_TILT_DB {
            return Err(TiltBaxandallError::InvalidTiltDb);
        }
        if !self.low_shelf_db.is_finite()
            || self.low_shelf_db < MIN_SHELF_DB
            || self.low_shelf_db > MAX_SHELF_DB
        {
            return Err(TiltBaxandallError::InvalidShelfGainDb);
        }
        if !self.high_shelf_db.is_finite()
            || self.high_shelf_db < MIN_SHELF_DB
            || self.high_shelf_db > MAX_SHELF_DB
        {
            return Err(TiltBaxandallError::InvalidShelfGainDb);
        }
        if !self.shelf_spread_octaves.is_finite()
            || self.shelf_spread_octaves < MIN_SHELF_SPREAD_OCTAVES
            || self.shelf_spread_octaves > MAX_SHELF_SPREAD_OCTAVES
        {
            return Err(TiltBaxandallError::InvalidShelfSpread);
        }
        if !self.shelf_slope.is_finite()
            || self.shelf_slope < MIN_SHELF_SLOPE
            || self.shelf_slope > MAX_SHELF_SLOPE
        {
            return Err(TiltBaxandallError::InvalidShelfSlope);
        }
        if !self.low_cut_hz.is_finite() || self.low_cut_hz < 0.0 || self.low_cut_hz > max_freq {
            return Err(TiltBaxandallError::InvalidLowCutHz);
        }
        if !self.high_cut_hz.is_finite() || self.high_cut_hz < 0.0 || self.high_cut_hz > max_freq {
            return Err(TiltBaxandallError::InvalidHighCutHz);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(TiltBaxandallError::InvalidOutputTrimDb);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(TiltBaxandallError::InvalidSmoothingMs);
        }
        Ok(())
    }

    pub fn symmetric_shelf_frequencies(&self) -> (f64, f64) {
        let ratio = pow2_f64(self.shelf_spread_octaves);
        let max_freq = self.sample_rate * MAX_NYQUIST_RATIO;
        let low_hz = clamp_f64(self.pivot_hz / ratio, MIN_PIVOT_HZ, max_freq);
        let high_hz = clamp_f64(self.pivot_hz * ratio, MIN_PIVOT_HZ, max_freq);
        (low_hz, high_hz)
    }

    pub fn is_flat(&self) -> bool {
        let tilt_flat = match self.mode {
            EqMode::TiltOnly | EqMode::HybridTiltBaxandall => abs_f64(self.tilt_db) <= FLAT_EPS_DB,
            EqMode::BaxandallShelf => true,
        };
        let shelf_flat = match self.mode {
            EqMode::BaxandallShelf | EqMode::HybridTiltBaxandall => {
                abs_f64(self.low_shelf_db) <= FLAT_EPS_DB
                    && abs_f64(self.high_shelf_db) <= FLAT_EPS_DB
            }
            EqMode::TiltOnly => true,
        };
        let cuts_flat = self.low_cut_hz <= 0.0 && self.high_cut_hz <= 0.0;
        let trim_flat = abs_f64(self.output_trim_db) <= FLAT_EPS_DB;
        tilt_flat && shelf_flat && cuts_flat && trim_flat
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

    pub fn low_shelf(sample_rate: f64, freq_hz: f64, gain_db: f64, slope: f64) -> Self {
        if abs_f64(gain_db) <= FLAT_EPS_DB {
            return Self::identity();
        }
        let max_freq = sample_rate * MAX_NYQUIST_RATIO;
        let f = clamp_f64(freq_hz, MIN_PIVOT_HZ, max_freq);
        let s = clamp_f64(slope, MIN_SHELF_SLOPE, MAX_SHELF_SLOPE);
        let amp = pow10_f64(gain_db / 40.0);
        let w0 = 2.0 * PI * f / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha_term = (amp + 1.0 / amp) * (1.0 / s - 1.0) + 2.0;
        let alpha = 0.5 * sin_w0 * sqrt_f64(max_f64(alpha_term, 0.0));
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(amp) * alpha;

        let b0 = amp * ((amp + 1.0) - (amp - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * amp * ((amp - 1.0) - (amp + 1.0) * cos_w0);
        let b2 = amp * ((amp + 1.0) - (amp - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (amp + 1.0) + (amp - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((amp - 1.0) + (amp + 1.0) * cos_w0);
        let a2 = (amp + 1.0) + (amp - 1.0) * cos_w0 - two_sqrt_a_alpha;

        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    pub fn high_shelf(sample_rate: f64, freq_hz: f64, gain_db: f64, slope: f64) -> Self {
        if abs_f64(gain_db) <= FLAT_EPS_DB {
            return Self::identity();
        }
        let max_freq = sample_rate * MAX_NYQUIST_RATIO;
        let f = clamp_f64(freq_hz, MIN_PIVOT_HZ, max_freq);
        let s = clamp_f64(slope, MIN_SHELF_SLOPE, MAX_SHELF_SLOPE);
        let amp = pow10_f64(gain_db / 40.0);
        let w0 = 2.0 * PI * f / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha_term = (amp + 1.0 / amp) * (1.0 / s - 1.0) + 2.0;
        let alpha = 0.5 * sin_w0 * sqrt_f64(max_f64(alpha_term, 0.0));
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(amp) * alpha;

        let b0 = amp * ((amp + 1.0) + (amp - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * amp * ((amp - 1.0) + (amp + 1.0) * cos_w0);
        let b2 = amp * ((amp + 1.0) + (amp - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (amp + 1.0) - (amp - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((amp - 1.0) - (amp + 1.0) * cos_w0);
        let a2 = (amp + 1.0) - (amp - 1.0) * cos_w0 - two_sqrt_a_alpha;

        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    pub fn high_pass_butterworth(sample_rate: f64, freq_hz: f64) -> Self {
        if freq_hz <= 0.0 {
            return Self::identity();
        }
        let max_freq = sample_rate * MAX_NYQUIST_RATIO;
        let f = clamp_f64(freq_hz, 5.0, max_freq);
        let w0 = 2.0 * PI * f / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * BUTTERWORTH_Q);

        let b0 = (1.0 + cos_w0) * 0.5;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;

        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    pub fn low_pass_butterworth(sample_rate: f64, freq_hz: f64) -> Self {
        if freq_hz <= 0.0 {
            return Self::identity();
        }
        let max_freq = sample_rate * MAX_NYQUIST_RATIO;
        let f = clamp_f64(freq_hz, 20.0, max_freq);
        let w0 = 2.0 * PI * f / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * BUTTERWORTH_Q);

        let b0 = (1.0 - cos_w0) * 0.5;
        let b1 = 1.0 - cos_w0;
        let b2 = (1.0 - cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;

        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    fn normalize(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        if abs_f64(a0) <= MIN_LIN_FLOOR || !a0.is_finite() {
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

    pub fn eval_complex(&self, sample_rate: f64, freq_hz: f64) -> (f64, f64) {
        let w = 2.0 * PI * freq_hz / sample_rate;
        let (s1, c1) = sin_cos_f64(w);
        let (s2, c2) = sin_cos_f64(2.0 * w);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= 1.0e-24 {
            return (1.0, 0.0);
        }
        let inv_den = 1.0 / den_mag_sq;
        let re = (num_re * den_re + num_im * den_im) * inv_den;
        let im = (num_im * den_re - num_re * den_im) * inv_den;
        (re, im)
    }

    pub fn magnitude_response(&self, sample_rate: f64, freq_hz: f64) -> f64 {
        let (re, im) = self.eval_complex(sample_rate, freq_hz);
        sqrt_f64(re * re + im * im)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process_sample(&mut self, input: f64, c: &BiquadCoeffs) -> f64 {
        let out = c.b0 * input + self.z1;
        let mut next_z1 = c.b1 * input - c.a1 * out + self.z2;
        let mut next_z2 = c.b2 * input - c.a2 * out;
        if abs_f64(next_z1) < DENORMAL_GUARD {
            next_z1 = 0.0;
        }
        if abs_f64(next_z2) < DENORMAL_GUARD {
            next_z2 = 0.0;
        }
        self.z1 = next_z1;
        self.z2 = next_z2;
        out
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct FilterBank {
    tilt_low: BiquadCoeffs,
    tilt_high: BiquadCoeffs,
    bax_low: BiquadCoeffs,
    bax_high: BiquadCoeffs,
    low_cut: BiquadCoeffs,
    high_cut: BiquadCoeffs,
}

impl FilterBank {
    fn from_params(
        config: &TiltBaxandallConfig,
        tilt_db: f64,
        low_shelf_db: f64,
        high_shelf_db: f64,
    ) -> Self {
        let sr = config.sample_rate;
        let (tilt_low, tilt_high) = match config.mode {
            EqMode::TiltOnly | EqMode::HybridTiltBaxandall => {
                let half_tilt = tilt_db * 0.5;
                (
                    BiquadCoeffs::low_shelf(sr, config.pivot_hz, -half_tilt, DEFAULT_TILT_SLOPE),
                    BiquadCoeffs::high_shelf(sr, config.pivot_hz, half_tilt, DEFAULT_TILT_SLOPE),
                )
            }
            EqMode::BaxandallShelf => (BiquadCoeffs::identity(), BiquadCoeffs::identity()),
        };

        let (bax_low, bax_high) = match config.mode {
            EqMode::BaxandallShelf | EqMode::HybridTiltBaxandall => {
                let (low_hz, high_hz) = config.symmetric_shelf_frequencies();
                (
                    BiquadCoeffs::low_shelf(sr, low_hz, low_shelf_db, config.shelf_slope),
                    BiquadCoeffs::high_shelf(sr, high_hz, high_shelf_db, config.shelf_slope),
                )
            }
            EqMode::TiltOnly => (BiquadCoeffs::identity(), BiquadCoeffs::identity()),
        };

        let low_cut = BiquadCoeffs::high_pass_butterworth(sr, config.low_cut_hz);
        let high_cut = BiquadCoeffs::low_pass_butterworth(sr, config.high_cut_hz);

        Self {
            tilt_low,
            tilt_high,
            bax_low,
            bax_high,
            low_cut,
            high_cut,
        }
    }

    fn eval_complex(&self, sample_rate: f64, freq_hz: f64) -> (f64, f64) {
        let stages = [
            self.tilt_low,
            self.tilt_high,
            self.bax_low,
            self.bax_high,
            self.low_cut,
            self.high_cut,
        ];
        let mut re = 1.0;
        let mut im = 0.0;
        for stage in &stages {
            let (sr, si) = stage.eval_complex(sample_rate, freq_hz);
            let next_re = re * sr - im * si;
            let next_im = re * si + im * sr;
            re = next_re;
            im = next_im;
        }
        (re, im)
    }
}

impl Default for BiquadCoeffs {
    fn default() -> Self {
        Self::identity()
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ChannelState {
    tilt_low: BiquadState,
    tilt_high: BiquadState,
    bax_low: BiquadState,
    bax_high: BiquadState,
    low_cut: BiquadState,
    high_cut: BiquadState,
}

impl ChannelState {
    fn reset(&mut self) {
        self.tilt_low.reset();
        self.tilt_high.reset();
        self.bax_low.reset();
        self.bax_high.reset();
        self.low_cut.reset();
        self.high_cut.reset();
    }

    fn process_sample(&mut self, input: f64, bank: &FilterBank) -> f64 {
        let mut x = input;
        x = self.low_cut.process_sample(x, &bank.low_cut);
        x = self.tilt_low.process_sample(x, &bank.tilt_low);
        x = self.tilt_high.process_sample(x, &bank.tilt_high);
        x = self.bax_low.process_sample(x, &bank.bax_low);
        x = self.bax_high.process_sample(x, &bank.bax_high);
        x = self.high_cut.process_sample(x, &bank.high_cut);
        x
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltBaxandallMeters {
    pub input_peak_db: f64,
    pub output_peak_db: f64,
    pub output_rms_db: f64,
    pub smoothed_tilt_db: f64,
    pub smoothed_low_shelf_db: f64,
    pub smoothed_high_shelf_db: f64,
    pub smoothed_output_trim_db: f64,
    pub active: bool,
}

pub struct TiltBaxandallProcessor {
    config: TiltBaxandallConfig,
    channel_count: usize,
    channels: [ChannelState; MAX_CHANNELS],
    bank: FilterBank,
    smooth_coeff: f64,
    smoothed_tilt_db: f64,
    smoothed_low_shelf_db: f64,
    smoothed_high_shelf_db: f64,
    smoothed_output_trim_db: f64,
    output_trim_lin: f64,
    input_peak_lin: f64,
    output_peak_lin: f64,
    output_rms_sq: f64,
}

impl TiltBaxandallProcessor {
    pub fn new(config: TiltBaxandallConfig) -> Result<Self, TiltBaxandallError> {
        Self::with_channels(config, 2)
    }

    pub fn with_channels(
        config: TiltBaxandallConfig,
        channel_count: usize,
    ) -> Result<Self, TiltBaxandallError> {
        config.validate()?;
        if channel_count == 0 || channel_count > MAX_CHANNELS {
            return Err(TiltBaxandallError::InvalidChannelCount);
        }
        let bank = FilterBank::from_params(
            &config,
            config.tilt_db,
            config.low_shelf_db,
            config.high_shelf_db,
        );
        let smooth_coeff = compute_smooth_coeff(config.sample_rate, config.smoothing_ms);
        let output_trim_lin = db_to_lin(config.output_trim_db);
        Ok(Self {
            config,
            channel_count,
            channels: [ChannelState::default(); MAX_CHANNELS],
            bank,
            smooth_coeff,
            smoothed_tilt_db: config.tilt_db,
            smoothed_low_shelf_db: config.low_shelf_db,
            smoothed_high_shelf_db: config.high_shelf_db,
            smoothed_output_trim_db: config.output_trim_db,
            output_trim_lin,
            input_peak_lin: 0.0,
            output_peak_lin: 0.0,
            output_rms_sq: 0.0,
        })
    }

    pub fn config(&self) -> &TiltBaxandallConfig {
        &self.config
    }

    pub fn channel_count(&self) -> usize {
        self.channel_count
    }

    pub fn latency_samples(&self) -> usize {
        0
    }

    pub fn is_flat(&self) -> bool {
        self.config.is_flat()
    }

    pub fn is_active(&self) -> bool {
        if self.config.bypass {
            return false;
        }
        if self.config.auto_bypass_flat && self.config.is_flat() {
            return false;
        }
        true
    }

    pub fn set_config(&mut self, config: TiltBaxandallConfig) -> Result<(), TiltBaxandallError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate - self.config.sample_rate) > 1.0e-6;
        let instant = config.smoothing_ms <= 0.0 || sr_changed;
        self.config = config;
        self.smooth_coeff = compute_smooth_coeff(config.sample_rate, config.smoothing_ms);
        if instant {
            self.smoothed_tilt_db = config.tilt_db;
            self.smoothed_low_shelf_db = config.low_shelf_db;
            self.smoothed_high_shelf_db = config.high_shelf_db;
            self.smoothed_output_trim_db = config.output_trim_db;
            self.output_trim_lin = db_to_lin(config.output_trim_db);
            self.rebuild_bank();
        } else {
            self.rebuild_bank();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        for ch in &mut self.channels {
            ch.reset();
        }
        self.smoothed_tilt_db = self.config.tilt_db;
        self.smoothed_low_shelf_db = self.config.low_shelf_db;
        self.smoothed_high_shelf_db = self.config.high_shelf_db;
        self.smoothed_output_trim_db = self.config.output_trim_db;
        self.output_trim_lin = db_to_lin(self.config.output_trim_db);
        self.input_peak_lin = 0.0;
        self.output_peak_lin = 0.0;
        self.output_rms_sq = 0.0;
        self.rebuild_bank();
    }

    pub fn reset_meters(&mut self) {
        self.input_peak_lin = 0.0;
        self.output_peak_lin = 0.0;
        self.output_rms_sq = 0.0;
    }

    pub fn meter_snapshot(&self) -> TiltBaxandallMeters {
        TiltBaxandallMeters {
            input_peak_db: lin_to_db(self.input_peak_lin),
            output_peak_db: lin_to_db(self.output_peak_lin),
            output_rms_db: lin_to_db(sqrt_f64(max_f64(self.output_rms_sq, 0.0))),
            smoothed_tilt_db: self.smoothed_tilt_db,
            smoothed_low_shelf_db: self.smoothed_low_shelf_db,
            smoothed_high_shelf_db: self.smoothed_high_shelf_db,
            smoothed_output_trim_db: self.smoothed_output_trim_db,
            active: self.is_active(),
        }
    }

    fn rebuild_bank(&mut self) {
        self.bank = FilterBank::from_params(
            &self.config,
            self.smoothed_tilt_db,
            self.smoothed_low_shelf_db,
            self.smoothed_high_shelf_db,
        );
    }

    fn step_smoothing(&mut self) {
        let a = self.smooth_coeff;
        if a >= 1.0 {
            let changed = abs_f64(self.smoothed_tilt_db - self.config.tilt_db) > COEFF_UPDATE_EPS
                || abs_f64(self.smoothed_low_shelf_db - self.config.low_shelf_db)
                    > COEFF_UPDATE_EPS
                || abs_f64(self.smoothed_high_shelf_db - self.config.high_shelf_db)
                    > COEFF_UPDATE_EPS;
            self.smoothed_tilt_db = self.config.tilt_db;
            self.smoothed_low_shelf_db = self.config.low_shelf_db;
            self.smoothed_high_shelf_db = self.config.high_shelf_db;
            self.smoothed_output_trim_db = self.config.output_trim_db;
            self.output_trim_lin = db_to_lin(self.smoothed_output_trim_db);
            if changed {
                self.rebuild_bank();
            }
            return;
        }

        let prev_tilt = self.smoothed_tilt_db;
        let prev_low = self.smoothed_low_shelf_db;
        let prev_high = self.smoothed_high_shelf_db;
        let prev_trim = self.smoothed_output_trim_db;

        self.smoothed_tilt_db += a * (self.config.tilt_db - self.smoothed_tilt_db);
        self.smoothed_low_shelf_db += a * (self.config.low_shelf_db - self.smoothed_low_shelf_db);
        self.smoothed_high_shelf_db +=
            a * (self.config.high_shelf_db - self.smoothed_high_shelf_db);
        self.smoothed_output_trim_db +=
            a * (self.config.output_trim_db - self.smoothed_output_trim_db);

        if abs_f64(self.smoothed_output_trim_db - prev_trim) > COEFF_UPDATE_EPS {
            self.output_trim_lin = db_to_lin(self.smoothed_output_trim_db);
        }

        let eq_changed = abs_f64(self.smoothed_tilt_db - prev_tilt) > COEFF_UPDATE_EPS
            || abs_f64(self.smoothed_low_shelf_db - prev_low) > COEFF_UPDATE_EPS
            || abs_f64(self.smoothed_high_shelf_db - prev_high) > COEFF_UPDATE_EPS;
        if eq_changed {
            self.rebuild_bank();
        }
    }

    fn record_meters(&mut self, in_sample: f64, out_sample: f64) {
        let in_abs = abs_f64(in_sample);
        let out_abs = abs_f64(out_sample);
        if in_abs > self.input_peak_lin {
            self.input_peak_lin = in_abs;
        }
        if out_abs > self.output_peak_lin {
            self.output_peak_lin = out_abs;
        }
        self.output_rms_sq += RMS_ALPHA * (out_sample * out_sample - self.output_rms_sq);
    }

    pub fn process_sample_mono(&mut self, sample: f64) -> f64 {
        if !sample.is_finite() {
            return 0.0;
        }
        if !self.is_active() {
            self.record_meters(sample, sample);
            return sample;
        }
        self.step_smoothing();
        let out = self.channels[0].process_sample(sample, &self.bank) * self.output_trim_lin;
        self.record_meters(sample, out);
        out
    }

    pub fn process_stereo_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        if !left.is_finite() || !right.is_finite() {
            return (0.0, 0.0);
        }
        if !self.is_active() {
            let max_in = max_f64(abs_f64(left), abs_f64(right));
            if max_in > self.input_peak_lin {
                self.input_peak_lin = max_in;
            }
            if max_in > self.output_peak_lin {
                self.output_peak_lin = max_in;
            }
            let power = 0.5 * (left * left + right * right);
            self.output_rms_sq += RMS_ALPHA * (power - self.output_rms_sq);
            return (left, right);
        }
        self.step_smoothing();
        let trim = self.output_trim_lin;
        let out_l = self.channels[0].process_sample(left, &self.bank) * trim;
        let right_idx = if self.channel_count > 1 { 1 } else { 0 };
        let out_r = self.channels[right_idx].process_sample(right, &self.bank) * trim;

        let max_in = max_f64(abs_f64(left), abs_f64(right));
        let max_out = max_f64(abs_f64(out_l), abs_f64(out_r));
        if max_in > self.input_peak_lin {
            self.input_peak_lin = max_in;
        }
        if max_out > self.output_peak_lin {
            self.output_peak_lin = max_out;
        }
        let power = 0.5 * (out_l * out_l + out_r * out_r);
        self.output_rms_sq += RMS_ALPHA * (power - self.output_rms_sq);
        (out_l, out_r)
    }

    pub fn process_block_mono(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), TiltBaxandallError> {
        if input.len() != output.len() {
            return Err(TiltBaxandallError::BufferLengthMismatch);
        }
        for i in 0..input.len() {
            let x = input[i];
            if !x.is_finite() {
                return Err(TiltBaxandallError::NonFiniteInput);
            }
            output[i] = self.process_sample_mono(x);
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(), TiltBaxandallError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(TiltBaxandallError::BufferLengthMismatch);
        }
        for i in 0..len {
            let l = left_in[i];
            let r = right_in[i];
            if !l.is_finite() || !r.is_finite() {
                return Err(TiltBaxandallError::NonFiniteInput);
            }
            let (ol, or) = self.process_stereo_sample(l, r);
            left_out[i] = ol;
            right_out[i] = or;
        }
        Ok(())
    }

    pub fn process_in_place_f32(
        &mut self,
        buffer: &mut [f32],
        channel_index: usize,
    ) -> Result<(), TiltBaxandallError> {
        if channel_index >= self.channel_count {
            return Err(TiltBaxandallError::InvalidChannelIndex);
        }
        for sample in buffer.iter_mut() {
            let x = f64::from(*sample);
            if !x.is_finite() {
                return Err(TiltBaxandallError::NonFiniteInput);
            }
            if !self.is_active() {
                self.record_meters(x, x);
                continue;
            }
            self.step_smoothing();
            let out =
                self.channels[channel_index].process_sample(x, &self.bank) * self.output_trim_lin;
            self.record_meters(x, out);
            *sample = out as f32;
        }
        Ok(())
    }

    pub fn combined_magnitude_db(&self, freq_hz: f64) -> f64 {
        if self.config.bypass || (self.config.auto_bypass_flat && self.config.is_flat()) {
            return 0.0;
        }
        let target_bank = FilterBank::from_params(
            &self.config,
            self.config.tilt_db,
            self.config.low_shelf_db,
            self.config.high_shelf_db,
        );
        let (re, im) = target_bank.eval_complex(self.config.sample_rate, freq_hz);
        let eq_mag = sqrt_f64(re * re + im * im);
        lin_to_db(eq_mag * db_to_lin(self.config.output_trim_db))
    }

    pub fn combined_phase_rad(&self, freq_hz: f64) -> f64 {
        if self.config.bypass || (self.config.auto_bypass_flat && self.config.is_flat()) {
            return 0.0;
        }
        let target_bank = FilterBank::from_params(
            &self.config,
            self.config.tilt_db,
            self.config.low_shelf_db,
            self.config.high_shelf_db,
        );
        let (re, im) = target_bank.eval_complex(self.config.sample_rate, freq_hz);
        atan2_f64(im, re)
    }

    pub fn pivot_symmetry_error_db(&self) -> f64 {
        let eq_only_bank = FilterBank::from_params(
            &self.config,
            self.config.tilt_db,
            self.config.low_shelf_db,
            self.config.high_shelf_db,
        );
        let (re, im) = eq_only_bank.eval_complex(self.config.sample_rate, self.config.pivot_hz);
        abs_f64(lin_to_db(sqrt_f64(re * re + im * im)))
    }
}

pub struct TiltBaxandallMidSide {
    mid: TiltBaxandallProcessor,
    side: TiltBaxandallProcessor,
}

impl TiltBaxandallMidSide {
    pub fn new(
        mid_config: TiltBaxandallConfig,
        side_config: TiltBaxandallConfig,
    ) -> Result<Self, TiltBaxandallError> {
        let mid = TiltBaxandallProcessor::with_channels(mid_config, 1)?;
        let side = TiltBaxandallProcessor::with_channels(side_config, 1)?;
        Ok(Self { mid, side })
    }

    pub fn mid(&self) -> &TiltBaxandallProcessor {
        &self.mid
    }

    pub fn side(&self) -> &TiltBaxandallProcessor {
        &self.side
    }

    pub fn mid_mut(&mut self) -> &mut TiltBaxandallProcessor {
        &mut self.mid
    }

    pub fn side_mut(&mut self) -> &mut TiltBaxandallProcessor {
        &mut self.side
    }

    pub fn reset(&mut self) {
        self.mid.reset();
        self.side.reset();
    }

    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        if !left.is_finite() || !right.is_finite() {
            return (0.0, 0.0);
        }
        let m = 0.5 * (left + right);
        let s = 0.5 * (left - right);
        let m_out = self.mid.process_sample_mono(m);
        let s_out = self.side.process_sample_mono(s);
        (m_out + s_out, m_out - s_out)
    }

    pub fn process_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(), TiltBaxandallError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(TiltBaxandallError::BufferLengthMismatch);
        }
        for i in 0..len {
            let l = left_in[i];
            let r = right_in[i];
            if !l.is_finite() || !r.is_finite() {
                return Err(TiltBaxandallError::NonFiniteInput);
            }
            let (ol, or) = self.process_sample(l, r);
            left_out[i] = ol;
            right_out[i] = or;
        }
        Ok(())
    }
}

fn compute_smooth_coeff(sample_rate: f64, smoothing_ms: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let samples = sample_rate * smoothing_ms * 0.001;
    if samples <= 1.0 {
        return 1.0;
    }
    1.0 - exp_f64(-1.0 / samples)
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, low: f64, high: f64) -> f64 {
    if x < low {
        low
    } else if x > high {
        high
    } else {
        x
    }
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = x;
    if y < 1.0 {
        y = 1.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000u64 >> 1));
    if !guess.is_finite() || guess <= 0.0 {
        guess = y;
    }
    for _ in 0..8 {
        guess = 0.5 * (guess + x / guess);
    }
    guess
}

fn exp_f64(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let kf = floor_f64(x / LN_2 + 0.5);
    let k = kf as i32;
    let r = x - kf * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for n in 1..=18 {
        term *= r / (n as f64);
        sum += term;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    let scale = f64::from_bits(exp_bits);
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let exp_biased = ((bits >> 52) & 0x7ff) as i32;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mantissa_bits);
    let mut k = exp_biased - 1023;
    if m > SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut pow = y;
    let mut sum = 0.0;
    for n in 0..14 {
        sum += pow / ((2 * n + 1) as f64);
        pow *= y2;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn pow2_f64(x: f64) -> f64 {
    exp_f64(x * LN_2)
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * LOG10_E
}

pub fn db_to_lin(db: f64) -> f64 {
    pow10_f64(db / 20.0)
}

pub fn lin_to_db(lin: f64) -> f64 {
    20.0 * log10_f64(max_f64(abs_f64(lin), MIN_LIN_FLOOR))
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let two_pi = 2.0 * PI;
    let mut x = angle - floor_f64(angle / two_pi) * two_pi;
    if x > PI {
        x -= two_pi;
    }
    let mut sin_sign = 1.0;
    let mut cos_sign = 1.0;
    if x < 0.0 {
        x = -x;
        sin_sign = -1.0;
    }
    if x > FRAC_PI_2 {
        x = PI - x;
        cos_sign = -1.0;
    }
    let swap = x > FRAC_PI_4;
    if swap {
        x = FRAC_PI_2 - x;
    }
    let x2 = x * x;
    let s = x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5040.0 - x2 / 362880.0))));
    let c = 1.0
        - x2 * (0.5
            - x2 * (1.0 / 24.0 - x2 * (1.0 / 720.0 - x2 * (1.0 / 40320.0 - x2 / 3628800.0))));
    if swap {
        (c * sin_sign, s * cos_sign)
    } else {
        (s * sin_sign, c * cos_sign)
    }
}

fn atan_unit_f64(x: f64) -> f64 {
    let x2 = x * x;
    let mut pow = x;
    let mut sum = 0.0;
    for n in 0..18 {
        let denom = (2 * n + 1) as f64;
        if n % 2 == 0 {
            sum += pow / denom;
        } else {
            sum -= pow / denom;
        }
        pow *= x2;
    }
    sum
}

fn atan_f64(x: f64) -> f64 {
    if x < 0.0 {
        return -atan_f64(-x);
    }
    if x > 1.0 {
        return FRAC_PI_2 - atan_f64(1.0 / x);
    }
    if x > 0.41421356237309503 {
        return FRAC_PI_4 + atan_unit_f64((x - 1.0) / (x + 1.0));
    }
    atan_unit_f64(x)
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

#[cfg(test)]
mod tests;
