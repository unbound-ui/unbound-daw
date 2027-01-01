#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, LN_2, LN_10, PI, SQRT_2};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_TILT_GAIN_DB: f64 = -12.0;
const MAX_TILT_GAIN_DB: f64 = 12.0;
const MIN_PIVOT_HZ: f64 = 100.0;
const MAX_PIVOT_HZ: f64 = 6_000.0;
const DEFAULT_PIVOT_HZ: f64 = 1_000.0;
const MIN_AIR_FREQ_HZ: f64 = 10_000.0;
const MAX_AIR_FREQ_HZ: f64 = 24_000.0;
const DEFAULT_AIR_FREQ_HZ: f64 = 16_000.0;
const MIN_AIR_GAIN_DB: f64 = -12.0;
const MAX_AIR_GAIN_DB: f64 = 12.0;
const MIN_AIR_SLOPE: f64 = 0.4;
const MAX_AIR_SLOPE: f64 = 1.2;
const DEFAULT_AIR_SLOPE: f64 = 0.707_106_781_186_547_6;
const MIN_EXCITER_HP_HZ: f64 = 1_000.0;
const MAX_EXCITER_HP_HZ: f64 = 16_000.0;
const DEFAULT_EXCITER_HP_HZ: f64 = 3_500.0;
const DEFAULT_EXCITER_ASYMMETRY: f64 = 0.25;
const MIN_OUTPUT_TRIM_DB: f64 = -12.0;
const MAX_OUTPUT_TRIM_DB: f64 = 12.0;
const NYQUIST_SAFE_TILT_RATIO: f64 = 0.42;
const NYQUIST_SAFE_AIR_RATIO: f64 = 0.45;
const NYQUIST_SAFE_HP_RATIO: f64 = 0.40;
const DC_BLOCKER_CUTOFF_HZ: f64 = 20.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const SILENCE_FLOOR_DB: f64 = -160.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpectralTiltAirExciterError {
    InvalidSampleRate,
    InvalidTiltGainDb,
    InvalidPivotHz,
    InvalidAirGainDb,
    InvalidAirFreqHz,
    InvalidAirSlope,
    InvalidExciterDrive,
    InvalidExciterMix,
    InvalidExciterHighpassHz,
    InvalidExciterAsymmetry,
    InvalidWetMix,
    InvalidOutputTrimDb,
    ChannelLengthMismatch,
}

impl fmt::Display for SpectralTiltAirExciterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => f.write_str("采样率无效，必须为有限正数且位于允许范围内"),
            Self::InvalidTiltGainDb => f.write_str("频谱倾斜增益无效，必须为有限分贝值"),
            Self::InvalidPivotHz => f.write_str("频谱倾斜支点频率无效，必须为有限正数"),
            Self::InvalidAirGainDb => f.write_str("空气感高频搁架增益无效，必须为有限分贝值"),
            Self::InvalidAirFreqHz => f.write_str("空气感高频搁架频率无效，必须为有限正数"),
            Self::InvalidAirSlope => f.write_str("空气感高频搁架斜率无效，必须为有限正数"),
            Self::InvalidExciterDrive => f.write_str("谐波激励驱动量无效，必须为有限数值"),
            Self::InvalidExciterMix => f.write_str("谐波激励混合比例无效，必须位于零到一之间"),
            Self::InvalidExciterHighpassHz => {
                f.write_str("谐波激励高通截止频率无效，必须为有限正数")
            }
            Self::InvalidExciterAsymmetry => f.write_str("谐波激励非对称度无效，必须为有限数值"),
            Self::InvalidWetMix => f.write_str("干湿混合比例无效，必须位于零到一之间"),
            Self::InvalidOutputTrimDb => f.write_str("输出微调增益无效，必须为有限分贝值"),
            Self::ChannelLengthMismatch => f.write_str("立体声左右声道缓冲区长度不一致"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltTopology {
    FirstOrder,
    SecondOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExciterHarmonicMode {
    EvenWarmth,
    OddPresence,
    BalancedAsymmetric,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectiveFrequencies {
    pub pivot_hz: f64,
    pub air_freq_hz: f64,
    pub exciter_highpass_hz: f64,
    pub nyquist_hz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralTiltAirExciterConfig {
    pub sample_rate_hz: f64,
    pub tilt_gain_db: f64,
    pub pivot_hz: f64,
    pub tilt_topology: TiltTopology,
    pub air_freq_hz: f64,
    pub air_gain_db: f64,
    pub air_slope: f64,
    pub exciter_drive: f64,
    pub exciter_mix: f64,
    pub exciter_highpass_hz: f64,
    pub exciter_asymmetry: f64,
    pub exciter_mode: ExciterHarmonicMode,
    pub auto_loudness_comp: bool,
    pub wet_mix: f64,
    pub output_trim_db: f64,
}

impl Default for SpectralTiltAirExciterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            tilt_gain_db: 0.0,
            pivot_hz: DEFAULT_PIVOT_HZ,
            tilt_topology: TiltTopology::SecondOrder,
            air_freq_hz: DEFAULT_AIR_FREQ_HZ,
            air_gain_db: 0.0,
            air_slope: DEFAULT_AIR_SLOPE,
            exciter_drive: 0.0,
            exciter_mix: 0.0,
            exciter_highpass_hz: DEFAULT_EXCITER_HP_HZ,
            exciter_asymmetry: DEFAULT_EXCITER_ASYMMETRY,
            exciter_mode: ExciterHarmonicMode::BalancedAsymmetric,
            auto_loudness_comp: true,
            wet_mix: 1.0,
            output_trim_db: 0.0,
        }
    }
}

impl SpectralTiltAirExciterConfig {
    pub fn validate(&self) -> Result<(), SpectralTiltAirExciterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SpectralTiltAirExciterError::InvalidSampleRate);
        }
        if !self.tilt_gain_db.is_finite() {
            return Err(SpectralTiltAirExciterError::InvalidTiltGainDb);
        }
        if !self.pivot_hz.is_finite() || self.pivot_hz <= 0.0 {
            return Err(SpectralTiltAirExciterError::InvalidPivotHz);
        }
        if !self.air_gain_db.is_finite() {
            return Err(SpectralTiltAirExciterError::InvalidAirGainDb);
        }
        if !self.air_freq_hz.is_finite() || self.air_freq_hz <= 0.0 {
            return Err(SpectralTiltAirExciterError::InvalidAirFreqHz);
        }
        if !self.air_slope.is_finite() || self.air_slope <= 0.0 {
            return Err(SpectralTiltAirExciterError::InvalidAirSlope);
        }
        if !self.exciter_drive.is_finite() || self.exciter_drive < 0.0 {
            return Err(SpectralTiltAirExciterError::InvalidExciterDrive);
        }
        if !self.exciter_mix.is_finite() || self.exciter_mix < 0.0 || self.exciter_mix > 1.0 {
            return Err(SpectralTiltAirExciterError::InvalidExciterMix);
        }
        if !self.exciter_highpass_hz.is_finite() || self.exciter_highpass_hz <= 0.0 {
            return Err(SpectralTiltAirExciterError::InvalidExciterHighpassHz);
        }
        if !self.exciter_asymmetry.is_finite() {
            return Err(SpectralTiltAirExciterError::InvalidExciterAsymmetry);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(SpectralTiltAirExciterError::InvalidWetMix);
        }
        if !self.output_trim_db.is_finite() {
            return Err(SpectralTiltAirExciterError::InvalidOutputTrimDb);
        }
        Ok(())
    }

    pub fn effective_frequencies(&self) -> EffectiveFrequencies {
        let sr = clamp_f64(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let pivot_max = min_f64(MAX_PIVOT_HZ, sr * NYQUIST_SAFE_TILT_RATIO);
        let pivot_min = min_f64(MIN_PIVOT_HZ, pivot_max);
        let pivot_hz = clamp_f64(self.pivot_hz, pivot_min, pivot_max);

        let air_max = min_f64(MAX_AIR_FREQ_HZ, sr * NYQUIST_SAFE_AIR_RATIO);
        let air_min = min_f64(MIN_AIR_FREQ_HZ, air_max);
        let air_freq_hz = clamp_f64(self.air_freq_hz, air_min, air_max);

        let hp_max = min_f64(MAX_EXCITER_HP_HZ, sr * NYQUIST_SAFE_HP_RATIO);
        let hp_min = min_f64(MIN_EXCITER_HP_HZ, hp_max);
        let exciter_highpass_hz = clamp_f64(self.exciter_highpass_hz, hp_min, hp_max);

        EffectiveFrequencies {
            pivot_hz,
            air_freq_hz,
            exciter_highpass_hz,
            nyquist_hz: sr * 0.5,
        }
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

    fn magnitude_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let w = 2.0 * PI * freq_hz / sample_rate_hz;
        let (s1, c1) = sin_cos_f64(w);
        let (s2, c2) = sin_cos_f64(2.0 * w);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -self.b1 * s1 - self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -self.a1 * s1 - self.a2 * s2;
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq <= DENORMAL_THRESHOLD {
            return 0.0;
        }
        sqrt_f64(num_sq / den_sq)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64, c: &BiquadCoeffs) -> f64 {
        let y = c.b0 * x + self.z1;
        let next_z1 = c.b1 * x - c.a1 * y + self.z2;
        let next_z2 = c.b2 * x - c.a2 * y;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(y)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct DcBlocker {
    r: f64,
    x1: f64,
    y1: f64,
}

impl DcBlocker {
    fn configure(&mut self, sample_rate_hz: f64) {
        let w = 2.0 * PI * DC_BLOCKER_CUTOFF_HZ / sample_rate_hz;
        self.r = clamp_f64(exp_f64(-w), 0.9, 0.9999);
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = flush_denormal(x);
        self.y1 = flush_denormal(y);
        self.y1
    }
}

#[derive(Debug, Clone)]
pub struct SpectralTiltAirExciterMono {
    config: SpectralTiltAirExciterConfig,
    effective: EffectiveFrequencies,
    tilt_low_coeffs: BiquadCoeffs,
    tilt_high_coeffs: BiquadCoeffs,
    air_coeffs: BiquadCoeffs,
    exciter_hp_coeffs: BiquadCoeffs,
    tilt_low_state: BiquadState,
    tilt_high_state: BiquadState,
    air_state: BiquadState,
    exciter_hp_state: BiquadState,
    dc_blocker: DcBlocker,
    loudness_comp_db: f64,
    loudness_comp_linear: f64,
    output_trim_linear: f64,
    effective_drive: f64,
    effective_exciter_mix: f64,
    effective_asymmetry: f64,
    effective_wet_mix: f64,
}

impl SpectralTiltAirExciterMono {
    pub fn new(config: SpectralTiltAirExciterConfig) -> Result<Self, SpectralTiltAirExciterError> {
        config.validate()?;
        let effective = config.effective_frequencies();
        let mut instance = Self {
            config,
            effective,
            tilt_low_coeffs: BiquadCoeffs::identity(),
            tilt_high_coeffs: BiquadCoeffs::identity(),
            air_coeffs: BiquadCoeffs::identity(),
            exciter_hp_coeffs: BiquadCoeffs::identity(),
            tilt_low_state: BiquadState::default(),
            tilt_high_state: BiquadState::default(),
            air_state: BiquadState::default(),
            exciter_hp_state: BiquadState::default(),
            dc_blocker: DcBlocker::default(),
            loudness_comp_db: 0.0,
            loudness_comp_linear: 1.0,
            output_trim_linear: 1.0,
            effective_drive: 0.0,
            effective_exciter_mix: 0.0,
            effective_asymmetry: 0.0,
            effective_wet_mix: 1.0,
        };
        instance.rebuild_coefficients();
        Ok(instance)
    }

    pub fn update_config(
        &mut self,
        config: SpectralTiltAirExciterConfig,
    ) -> Result<(), SpectralTiltAirExciterError> {
        config.validate()?;
        self.config = config;
        self.rebuild_coefficients();
        Ok(())
    }

    pub fn config(&self) -> SpectralTiltAirExciterConfig {
        self.config
    }

    pub fn effective_frequencies(&self) -> EffectiveFrequencies {
        self.effective
    }

    pub fn estimated_loudness_comp_db(&self) -> f64 {
        self.loudness_comp_db
    }

    pub fn reset(&mut self) {
        self.tilt_low_state.reset();
        self.tilt_high_state.reset();
        self.air_state.reset();
        self.exciter_hp_state.reset();
        self.dc_blocker.reset();
    }

    pub fn tilt_magnitude_db(&self, freq_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= self.effective.nyquist_hz {
            return SILENCE_FLOOR_DB;
        }
        let m1 = self
            .tilt_low_coeffs
            .magnitude_at(freq_hz, self.config.sample_rate_hz);
        let m2 = self
            .tilt_high_coeffs
            .magnitude_at(freq_hz, self.config.sample_rate_hz);
        linear_to_db(m1 * m2)
    }

    pub fn air_shelf_magnitude_db(&self, freq_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= self.effective.nyquist_hz {
            return SILENCE_FLOOR_DB;
        }
        let m = self
            .air_coeffs
            .magnitude_at(freq_hz, self.config.sample_rate_hz);
        linear_to_db(m)
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let dry = sanitize_sample(input);

        let after_tilt_low = self.tilt_low_state.process(dry, &self.tilt_low_coeffs);
        let after_tilt = self
            .tilt_high_state
            .process(after_tilt_low, &self.tilt_high_coeffs);
        let after_air = self.air_state.process(after_tilt, &self.air_coeffs);

        let excited = if self.effective_exciter_mix > 0.0 && self.effective_drive > 0.0 {
            let hp = self
                .exciter_hp_state
                .process(after_air, &self.exciter_hp_coeffs);
            let shaped =
                asymmetric_soft_saturate(hp, self.effective_drive, self.effective_asymmetry);
            let dc_clean = self.dc_blocker.process(shaped);
            after_air + dc_clean * self.effective_exciter_mix
        } else {
            let _ = self.exciter_hp_state.process(0.0, &self.exciter_hp_coeffs);
            let _ = self.dc_blocker.process(0.0);
            after_air
        };

        let compensated = excited * self.loudness_comp_linear;
        let blended = dry * (1.0 - self.effective_wet_mix) + compensated * self.effective_wet_mix;
        sanitize_sample(blended * self.output_trim_linear)
    }

    pub fn process_block(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    fn rebuild_coefficients(&mut self) {
        let sr = self.config.sample_rate_hz;
        self.effective = self.config.effective_frequencies();

        let tilt_db = clamp_f64(self.config.tilt_gain_db, MIN_TILT_GAIN_DB, MAX_TILT_GAIN_DB);
        match self.config.tilt_topology {
            TiltTopology::FirstOrder => {
                self.tilt_low_coeffs =
                    design_first_order_tilt(self.effective.pivot_hz, tilt_db, sr);
                self.tilt_high_coeffs = BiquadCoeffs::identity();
            }
            TiltTopology::SecondOrder => {
                let half = tilt_db * 0.5;
                self.tilt_low_coeffs =
                    design_rbj_low_shelf(self.effective.pivot_hz, -half, DEFAULT_AIR_SLOPE, sr);
                self.tilt_high_coeffs =
                    design_rbj_high_shelf(self.effective.pivot_hz, half, DEFAULT_AIR_SLOPE, sr);
            }
        }

        let air_db = clamp_f64(self.config.air_gain_db, MIN_AIR_GAIN_DB, MAX_AIR_GAIN_DB);
        let air_slope = clamp_f64(self.config.air_slope, MIN_AIR_SLOPE, MAX_AIR_SLOPE);
        self.air_coeffs = design_rbj_high_shelf(self.effective.air_freq_hz, air_db, air_slope, sr);

        self.exciter_hp_coeffs =
            design_butterworth_highpass(self.effective.exciter_highpass_hz, sr);
        self.dc_blocker.configure(sr);

        self.effective_drive = clamp_f64(self.config.exciter_drive, 0.0, 1.0);
        self.effective_exciter_mix = clamp_f64(self.config.exciter_mix, 0.0, 1.0);
        let raw_asym = clamp_f64(self.config.exciter_asymmetry, -1.0, 1.0);
        self.effective_asymmetry = match self.config.exciter_mode {
            ExciterHarmonicMode::EvenWarmth => {
                if abs_f64(raw_asym) < 0.35 {
                    if raw_asym < 0.0 { -0.65 } else { 0.65 }
                } else {
                    raw_asym
                }
            }
            ExciterHarmonicMode::OddPresence => 0.0,
            ExciterHarmonicMode::BalancedAsymmetric => raw_asym,
        };

        self.effective_wet_mix = clamp_f64(self.config.wet_mix, 0.0, 1.0);

        let trim_db = clamp_f64(
            self.config.output_trim_db,
            MIN_OUTPUT_TRIM_DB,
            MAX_OUTPUT_TRIM_DB,
        );
        self.output_trim_linear = db_to_linear(trim_db);

        if self.config.auto_loudness_comp {
            let air_comp = if air_db > 0.0 {
                -0.28 * air_db
            } else {
                -0.12 * air_db
            };
            let tilt_comp = -0.04 * abs_f64(tilt_db);
            let exciter_comp = -2.4 * self.effective_drive * self.effective_exciter_mix;
            self.loudness_comp_db = clamp_f64(air_comp + tilt_comp + exciter_comp, -9.0, 4.0);
        } else {
            self.loudness_comp_db = 0.0;
        }
        self.loudness_comp_linear = db_to_linear(self.loudness_comp_db);
    }
}

#[derive(Debug, Clone)]
pub struct SpectralTiltAirExciterStereo {
    left: SpectralTiltAirExciterMono,
    right: SpectralTiltAirExciterMono,
}

impl SpectralTiltAirExciterStereo {
    pub fn new(config: SpectralTiltAirExciterConfig) -> Result<Self, SpectralTiltAirExciterError> {
        let left = SpectralTiltAirExciterMono::new(config)?;
        let right = SpectralTiltAirExciterMono::new(config)?;
        Ok(Self { left, right })
    }

    pub fn update_config(
        &mut self,
        config: SpectralTiltAirExciterConfig,
    ) -> Result<(), SpectralTiltAirExciterError> {
        config.validate()?;
        self.left.update_config(config)?;
        self.right.update_config(config)?;
        Ok(())
    }

    pub fn config(&self) -> SpectralTiltAirExciterConfig {
        self.left.config()
    }

    pub fn effective_frequencies(&self) -> EffectiveFrequencies {
        self.left.effective_frequencies()
    }

    pub fn estimated_loudness_comp_db(&self) -> f64 {
        self.left.estimated_loudness_comp_db()
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), SpectralTiltAirExciterError> {
        if left.len() != right.len() {
            return Err(SpectralTiltAirExciterError::ChannelLengthMismatch);
        }
        self.left.process_block(left);
        self.right.process_block(right);
        Ok(())
    }
}

fn design_first_order_tilt(pivot_hz: f64, tilt_gain_db: f64, sample_rate_hz: f64) -> BiquadCoeffs {
    if abs_f64(tilt_gain_db) < 1.0e-9 {
        return BiquadCoeffs::identity();
    }
    let a = pow10_f64(tilt_gain_db / 40.0);
    let inv_a = 1.0 / a;
    let half_w = PI * pivot_hz / sample_rate_hz;
    let (s, c) = sin_cos_f64(half_w);
    let k = if abs_f64(c) < 1.0e-12 { 1.0e12 } else { s / c };

    let a0 = k * a + inv_a;
    let a1 = k * a - inv_a;
    let b0 = k * inv_a + a;
    let b1 = k * inv_a - a;

    BiquadCoeffs {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: 0.0,
        a1: a1 / a0,
        a2: 0.0,
    }
}

fn design_rbj_low_shelf(
    freq_hz: f64,
    gain_db: f64,
    slope: f64,
    sample_rate_hz: f64,
) -> BiquadCoeffs {
    if abs_f64(gain_db) < 1.0e-9 {
        return BiquadCoeffs::identity();
    }
    let a = pow10_f64(gain_db / 40.0);
    let w0 = 2.0 * PI * freq_hz / sample_rate_hz;
    let (sin_w, cos_w) = sin_cos_f64(w0);
    let alpha = shelf_alpha(sin_w, a, slope);
    let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;

    let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha);
    let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w);
    let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha);
    let a0 = (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha;
    let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w);
    let a2 = (a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha;

    BiquadCoeffs {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
    }
}

fn design_rbj_high_shelf(
    freq_hz: f64,
    gain_db: f64,
    slope: f64,
    sample_rate_hz: f64,
) -> BiquadCoeffs {
    if abs_f64(gain_db) < 1.0e-9 {
        return BiquadCoeffs::identity();
    }
    let a = pow10_f64(gain_db / 40.0);
    let w0 = 2.0 * PI * freq_hz / sample_rate_hz;
    let (sin_w, cos_w) = sin_cos_f64(w0);
    let alpha = shelf_alpha(sin_w, a, slope);
    let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;

    let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha);
    let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w);
    let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha);
    let a0 = (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha;
    let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w);
    let a2 = (a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha;

    BiquadCoeffs {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
    }
}

fn shelf_alpha(sin_w: f64, a: f64, slope: f64) -> f64 {
    let s = clamp_f64(slope, MIN_AIR_SLOPE, MAX_AIR_SLOPE);
    let inner = (a + 1.0 / a) * (1.0 / s - 1.0) + 2.0;
    let safe_inner = if inner < 1.0e-12 { 1.0e-12 } else { inner };
    0.5 * sin_w * sqrt_f64(safe_inner)
}

fn design_butterworth_highpass(freq_hz: f64, sample_rate_hz: f64) -> BiquadCoeffs {
    let w0 = 2.0 * PI * freq_hz / sample_rate_hz;
    let (sin_w, cos_w) = sin_cos_f64(w0);
    let alpha = sin_w / SQRT_2;

    let b0 = (1.0 + cos_w) * 0.5;
    let b1 = -(1.0 + cos_w);
    let b2 = (1.0 + cos_w) * 0.5;
    let a0 = 1.0 + alpha;
    let a1 = -2.0 * cos_w;
    let a2 = 1.0 - alpha;

    BiquadCoeffs {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
    }
}

fn asymmetric_soft_saturate(x: f64, drive: f64, asymmetry: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        return 0.0;
    }
    let gain = 1.0 + 5.0 * drive;
    let u = x * gain;
    let odd_term = tanh_f64(u);
    let u_sq = u * u;
    let even_term = u_sq / (1.0 + u_sq);
    let asym = clamp_f64(asymmetry, -1.0, 1.0);
    let norm = 1.0 + 0.5 * abs_f64(asym);
    flush_denormal((odd_term + 0.5 * asym * even_term) / norm)
}

pub fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    flush_denormal(x)
}

pub fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    pow10_f64(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 1.0e-8 {
        return SILENCE_FLOOR_DB;
    }
    20.0 * ln_f64(linear) / LN_10
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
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

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if x < f { f - 1.0 } else { f }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let half_exp = (exp >> 1) + 1023;
    let mut y = f64::from_bits(((half_exp as u64) << 52) | (bits & 0x000f_ffff_ffff_ffff));
    let mut i = 0;
    while i < 7 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let q_f = floor_f64(x / FRAC_PI_2 + 0.5);
    let r = x - q_f * FRAC_PI_2;
    let r2 = r * r;

    let sin_r = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0
                        + r2 * (1.0 / 362_880.0
                            + r2 * (-1.0 / 39_916_800.0
                                + r2 * (1.0 / 6_227_020_800.0 - r2 / 1_307_674_368_000.0)))))));

    let cos_r = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0
                        + r2 * (-1.0 / 3_628_800.0
                            + r2 * (1.0 / 479_001_600.0 - r2 / 87_178_291_200.0))))));

    let q = (q_f as i64).rem_euclid(4);
    match q {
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
    if x > 700.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_f = floor_f64(x / LN_2 + 0.5);
    let k = k_f as i32;
    let r = x - k_f * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }

    let scale = f64::from_bits(((k + 1023) as u64) << 52);
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -1_000.0;
    }
    let bits = x.to_bits();
    let mut e = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mut m = f64::from_bits((1023_u64 << 52) | (bits & 0x000f_ffff_ffff_ffff));
    if m > SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut acc = 0.0;
    let mut denom = 1.0;
    let mut k = 0;
    while k < 9 {
        acc += pow_t / denom;
        pow_t *= t2;
        denom += 2.0;
        k += 1;
    }
    2.0 * acc + (e as f64) * LN_2
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn tanh_f64(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax >= 20.0 {
        return if x < 0.0 { -1.0 } else { 1.0 };
    }
    let e2 = exp_f64(-2.0 * ax);
    let y = (1.0 - e2) / (1.0 + e2);
    if x < 0.0 { -y } else { y }
}

#[cfg(test)]
mod tests;
