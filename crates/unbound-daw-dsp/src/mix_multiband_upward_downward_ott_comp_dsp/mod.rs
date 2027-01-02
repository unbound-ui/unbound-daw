#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const LN2_F64: f64 = core::f64::consts::LN_2;
const INV_LN2_F64: f64 = 1.442_695_040_888_963_4;
const LN10_F64: f64 = core::f64::consts::LN_10;
const INV_LN10_F64: f64 = 0.434_294_481_903_251_8;
const SQRT2_F64: f64 = core::f64::consts::SQRT_2;
const MIN_DB_FLOOR: f32 = -120.0;
const MIN_LINEAR_FLOOR: f32 = 1.0e-6;
const DENORMAL_THRESHOLD: f32 = 1.0e-24;
const NUM_BANDS: usize = 3;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OttError {
    InvalidSampleRate,
    InvalidCrossoverFrequency,
    InvalidBandIndex,
    InvalidParameterRange,
    InvalidChannelLayout,
    InvalidTimeConstant,
    InvalidRatio,
}

impl OttError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCrossoverFrequency => {
                "分频频率必须为有限正数，且满足低频低于高频且低于采样率的 0.45 倍"
            }
            Self::InvalidBandIndex => "频段索引超出合法范围，仅支持 0、1、2 三个频段",
            Self::InvalidParameterRange => "参数超出合法范围或包含非有限数值",
            Self::InvalidChannelLayout => "左右声道缓冲长度不一致，或交错缓冲长度不是偶数",
            Self::InvalidTimeConstant => "起音与释放时间常数必须为有限正数且处于允许区间内",
            Self::InvalidRatio => "压缩比必须为有限数值且不小于 1.0",
        }
    }
}

impl fmt::Display for OttError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for OttError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
    PeakRmsBlend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OttPreset {
    ClassicOtt,
    SubtleGlue,
    VocalPresence,
    DrumBusPunch,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossoverConfig {
    pub low_mid_hz: f32,
    pub mid_high_hz: f32,
}

impl CrossoverConfig {
    pub fn new(low_mid_hz: f32, mid_high_hz: f32) -> Self {
        Self {
            low_mid_hz,
            mid_high_hz,
        }
    }

    pub fn validate(&self, sample_rate_hz: f32) -> Result<(), OttError> {
        validate_sample_rate(sample_rate_hz)?;
        if !self.low_mid_hz.is_finite() || !self.mid_high_hz.is_finite() {
            return Err(OttError::InvalidCrossoverFrequency);
        }
        let max_hz = sample_rate_hz * 0.45;
        if self.low_mid_hz < 20.0
            || self.mid_high_hz <= self.low_mid_hz + 10.0
            || self.mid_high_hz >= max_hz
        {
            return Err(OttError::InvalidCrossoverFrequency);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OttBandConfig {
    pub down_thresh_db: f32,
    pub down_ratio: f32,
    pub up_thresh_db: f32,
    pub up_ratio: f32,
    pub knee_db: f32,
    pub floor_db: f32,
    pub max_upward_boost_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub in_gain_db: f32,
    pub out_gain_db: f32,
    pub band_depth: f32,
    pub solo: bool,
    pub mute: bool,
    pub bypass: bool,
}

impl OttBandConfig {
    pub fn classic_low() -> Self {
        Self {
            down_thresh_db: -18.0,
            down_ratio: 66.7,
            up_thresh_db: -38.0,
            up_ratio: 4.0,
            knee_db: 4.0,
            floor_db: -72.0,
            max_upward_boost_db: 18.0,
            attack_ms: 15.0,
            release_ms: 180.0,
            in_gain_db: 0.0,
            out_gain_db: 0.0,
            band_depth: 1.0,
            solo: false,
            mute: false,
            bypass: false,
        }
    }

    pub fn classic_mid() -> Self {
        Self {
            down_thresh_db: -20.0,
            down_ratio: 66.7,
            up_thresh_db: -36.0,
            up_ratio: 4.0,
            knee_db: 4.0,
            floor_db: -72.0,
            max_upward_boost_db: 18.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            in_gain_db: 0.0,
            out_gain_db: 0.0,
            band_depth: 1.0,
            solo: false,
            mute: false,
            bypass: false,
        }
    }

    pub fn classic_high() -> Self {
        Self {
            down_thresh_db: -22.0,
            down_ratio: 66.7,
            up_thresh_db: -40.0,
            up_ratio: 4.0,
            knee_db: 4.0,
            floor_db: -72.0,
            max_upward_boost_db: 18.0,
            attack_ms: 5.0,
            release_ms: 80.0,
            in_gain_db: 0.0,
            out_gain_db: 0.0,
            band_depth: 1.0,
            solo: false,
            mute: false,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), OttError> {
        if !in_range_f32(self.down_thresh_db, -60.0, 0.0)
            || !in_range_f32(self.up_thresh_db, -80.0, 0.0)
            || !in_range_f32(self.knee_db, 0.0, 24.0)
            || !in_range_f32(self.floor_db, -120.0, -24.0)
            || !in_range_f32(self.max_upward_boost_db, 0.0, 36.0)
            || !in_range_f32(self.in_gain_db, -36.0, 36.0)
            || !in_range_f32(self.out_gain_db, -36.0, 36.0)
            || !in_range_f32(self.band_depth, 0.0, 1.0)
        {
            return Err(OttError::InvalidParameterRange);
        }
        if self.up_thresh_db > self.down_thresh_db || self.floor_db > self.up_thresh_db {
            return Err(OttError::InvalidParameterRange);
        }
        if !in_range_f32(self.down_ratio, 1.0, 1000.0) || !in_range_f32(self.up_ratio, 1.0, 100.0) {
            return Err(OttError::InvalidRatio);
        }
        if !in_range_f32(self.attack_ms, 0.05, 500.0) || !in_range_f32(self.release_ms, 1.0, 5000.0)
        {
            return Err(OttError::InvalidTimeConstant);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OttConfig {
    pub sample_rate_hz: f32,
    pub crossover: CrossoverConfig,
    pub bands: [OttBandConfig; NUM_BANDS],
    pub depth: f32,
    pub time_scale: f32,
    pub upward_amount: f32,
    pub downward_amount: f32,
    pub in_gain_db: f32,
    pub out_gain_db: f32,
    pub stereo_link: f32,
    pub detector_mode: DetectorMode,
    pub soft_clip_enabled: bool,
    pub soft_clip_ceiling_db: f32,
    pub bypass: bool,
}

impl OttConfig {
    pub fn from_preset(preset: OttPreset, sample_rate_hz: f32) -> Result<Self, OttError> {
        let cfg = match preset {
            OttPreset::ClassicOtt => Self {
                sample_rate_hz,
                crossover: CrossoverConfig::new(100.0, 2500.0),
                bands: [
                    OttBandConfig::classic_low(),
                    OttBandConfig::classic_mid(),
                    OttBandConfig::classic_high(),
                ],
                depth: 1.0,
                time_scale: 1.0,
                upward_amount: 1.0,
                downward_amount: 1.0,
                in_gain_db: 0.0,
                out_gain_db: 0.0,
                stereo_link: 1.0,
                detector_mode: DetectorMode::PeakRmsBlend,
                soft_clip_enabled: true,
                soft_clip_ceiling_db: -0.3,
                bypass: false,
            },
            OttPreset::SubtleGlue => Self {
                sample_rate_hz,
                crossover: CrossoverConfig::new(120.0, 3200.0),
                bands: [
                    OttBandConfig {
                        down_thresh_db: -14.0,
                        down_ratio: 4.0,
                        up_thresh_db: -42.0,
                        up_ratio: 2.0,
                        knee_db: 8.0,
                        floor_db: -78.0,
                        max_upward_boost_db: 8.0,
                        attack_ms: 25.0,
                        release_ms: 220.0,
                        in_gain_db: 0.0,
                        out_gain_db: 0.0,
                        band_depth: 1.0,
                        solo: false,
                        mute: false,
                        bypass: false,
                    },
                    OttBandConfig {
                        down_thresh_db: -15.0,
                        down_ratio: 4.0,
                        up_thresh_db: -40.0,
                        up_ratio: 2.0,
                        knee_db: 8.0,
                        floor_db: -78.0,
                        max_upward_boost_db: 8.0,
                        attack_ms: 18.0,
                        release_ms: 180.0,
                        in_gain_db: 0.0,
                        out_gain_db: 0.0,
                        band_depth: 1.0,
                        solo: false,
                        mute: false,
                        bypass: false,
                    },
                    OttBandConfig {
                        down_thresh_db: -16.0,
                        down_ratio: 3.5,
                        up_thresh_db: -44.0,
                        up_ratio: 1.8,
                        knee_db: 8.0,
                        floor_db: -80.0,
                        max_upward_boost_db: 6.0,
                        attack_ms: 10.0,
                        release_ms: 140.0,
                        in_gain_db: 0.0,
                        out_gain_db: 0.0,
                        band_depth: 1.0,
                        solo: false,
                        mute: false,
                        bypass: false,
                    },
                ],
                depth: 0.35,
                time_scale: 1.25,
                upward_amount: 0.7,
                downward_amount: 0.85,
                in_gain_db: 0.0,
                out_gain_db: 0.0,
                stereo_link: 0.9,
                detector_mode: DetectorMode::Rms,
                soft_clip_enabled: false,
                soft_clip_ceiling_db: -0.3,
                bypass: false,
            },
            OttPreset::VocalPresence => Self {
                sample_rate_hz,
                crossover: CrossoverConfig::new(180.0, 3800.0),
                bands: [
                    OttBandConfig {
                        down_thresh_db: -20.0,
                        down_ratio: 6.0,
                        up_thresh_db: -42.0,
                        up_ratio: 2.0,
                        knee_db: 6.0,
                        floor_db: -74.0,
                        max_upward_boost_db: 8.0,
                        attack_ms: 14.0,
                        release_ms: 150.0,
                        in_gain_db: -1.0,
                        out_gain_db: -0.5,
                        band_depth: 0.8,
                        solo: false,
                        mute: false,
                        bypass: false,
                    },
                    OttBandConfig {
                        down_thresh_db: -18.0,
                        down_ratio: 8.0,
                        up_thresh_db: -36.0,
                        up_ratio: 3.0,
                        knee_db: 6.0,
                        floor_db: -72.0,
                        max_upward_boost_db: 12.0,
                        attack_ms: 8.0,
                        release_ms: 110.0,
                        in_gain_db: 0.0,
                        out_gain_db: 1.0,
                        band_depth: 1.0,
                        solo: false,
                        mute: false,
                        bypass: false,
                    },
                    OttBandConfig {
                        down_thresh_db: -21.0,
                        down_ratio: 7.0,
                        up_thresh_db: -40.0,
                        up_ratio: 2.8,
                        knee_db: 5.0,
                        floor_db: -76.0,
                        max_upward_boost_db: 10.0,
                        attack_ms: 4.0,
                        release_ms: 75.0,
                        in_gain_db: 0.0,
                        out_gain_db: 1.5,
                        band_depth: 0.9,
                        solo: false,
                        mute: false,
                        bypass: false,
                    },
                ],
                depth: 0.5,
                time_scale: 0.9,
                upward_amount: 0.85,
                downward_amount: 1.0,
                in_gain_db: 0.0,
                out_gain_db: 0.0,
                stereo_link: 1.0,
                detector_mode: DetectorMode::PeakRmsBlend,
                soft_clip_enabled: true,
                soft_clip_ceiling_db: -0.5,
                bypass: false,
            },
            OttPreset::DrumBusPunch => Self {
                sample_rate_hz,
                crossover: CrossoverConfig::new(90.0, 2800.0),
                bands: [
                    OttBandConfig {
                        down_thresh_db: -16.0,
                        down_ratio: 10.0,
                        up_thresh_db: -38.0,
                        up_ratio: 3.5,
                        knee_db: 3.0,
                        floor_db: -70.0,
                        max_upward_boost_db: 14.0,
                        attack_ms: 28.0,
                        release_ms: 140.0,
                        in_gain_db: 0.0,
                        out_gain_db: 0.5,
                        band_depth: 1.0,
                        solo: false,
                        mute: false,
                        bypass: false,
                    },
                    OttBandConfig {
                        down_thresh_db: -17.0,
                        down_ratio: 12.0,
                        up_thresh_db: -36.0,
                        up_ratio: 3.5,
                        knee_db: 3.0,
                        floor_db: -70.0,
                        max_upward_boost_db: 14.0,
                        attack_ms: 22.0,
                        release_ms: 100.0,
                        in_gain_db: 0.0,
                        out_gain_db: 0.0,
                        band_depth: 1.0,
                        solo: false,
                        mute: false,
                        bypass: false,
                    },
                    OttBandConfig {
                        down_thresh_db: -19.0,
                        down_ratio: 10.0,
                        up_thresh_db: -39.0,
                        up_ratio: 3.0,
                        knee_db: 4.0,
                        floor_db: -74.0,
                        max_upward_boost_db: 12.0,
                        attack_ms: 14.0,
                        release_ms: 70.0,
                        in_gain_db: 0.0,
                        out_gain_db: 0.5,
                        band_depth: 1.0,
                        solo: false,
                        mute: false,
                        bypass: false,
                    },
                ],
                depth: 0.65,
                time_scale: 0.85,
                upward_amount: 1.0,
                downward_amount: 1.0,
                in_gain_db: 0.0,
                out_gain_db: 0.0,
                stereo_link: 0.85,
                detector_mode: DetectorMode::Peak,
                soft_clip_enabled: true,
                soft_clip_ceiling_db: -0.2,
                bypass: false,
            },
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), OttError> {
        validate_sample_rate(self.sample_rate_hz)?;
        self.crossover.validate(self.sample_rate_hz)?;
        for band in &self.bands {
            band.validate()?;
        }
        if !in_range_f32(self.depth, 0.0, 1.0)
            || !in_range_f32(self.time_scale, 0.1, 10.0)
            || !in_range_f32(self.upward_amount, 0.0, 2.0)
            || !in_range_f32(self.downward_amount, 0.0, 2.0)
            || !in_range_f32(self.in_gain_db, -36.0, 36.0)
            || !in_range_f32(self.out_gain_db, -36.0, 36.0)
            || !in_range_f32(self.stereo_link, 0.0, 1.0)
            || !in_range_f32(self.soft_clip_ceiling_db, -12.0, 0.0)
        {
            return Err(OttError::InvalidParameterRange);
        }
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_f32(h, self.sample_rate_hz);
        h = fnv_f32(h, self.crossover.low_mid_hz);
        h = fnv_f32(h, self.crossover.mid_high_hz);
        h = fnv_f32(h, self.depth);
        h = fnv_f32(h, self.time_scale);
        h = fnv_f32(h, self.upward_amount);
        h = fnv_f32(h, self.downward_amount);
        h = fnv_f32(h, self.in_gain_db);
        h = fnv_f32(h, self.out_gain_db);
        h = fnv_f32(h, self.stereo_link);
        let mode_byte = match self.detector_mode {
            DetectorMode::Peak => 1u8,
            DetectorMode::Rms => 2u8,
            DetectorMode::PeakRmsBlend => 3u8,
        };
        h = fnv_byte(h, mode_byte);
        h = fnv_byte(h, u8::from(self.soft_clip_enabled));
        h = fnv_f32(h, self.soft_clip_ceiling_db);
        h = fnv_byte(h, u8::from(self.bypass));
        for band in &self.bands {
            h = fnv_f32(h, band.down_thresh_db);
            h = fnv_f32(h, band.down_ratio);
            h = fnv_f32(h, band.up_thresh_db);
            h = fnv_f32(h, band.up_ratio);
            h = fnv_f32(h, band.knee_db);
            h = fnv_f32(h, band.floor_db);
            h = fnv_f32(h, band.max_upward_boost_db);
            h = fnv_f32(h, band.attack_ms);
            h = fnv_f32(h, band.release_ms);
            h = fnv_f32(h, band.in_gain_db);
            h = fnv_f32(h, band.out_gain_db);
            h = fnv_f32(h, band.band_depth);
            h = fnv_byte(h, u8::from(band.solo));
            h = fnv_byte(h, u8::from(band.mute));
            h = fnv_byte(h, u8::from(band.bypass));
        }
        h
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OttBandMetrics {
    pub env_db: f32,
    pub down_gr_db: f32,
    pub up_boost_db: f32,
    pub net_gain_db: f32,
    pub peak_out_db: f32,
}

impl Default for OttBandMetrics {
    fn default() -> Self {
        Self {
            env_db: MIN_DB_FLOOR,
            down_gr_db: 0.0,
            up_boost_db: 0.0,
            net_gain_db: 0.0,
            peak_out_db: MIN_DB_FLOOR,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OttMeterSnapshot {
    pub bands: [OttBandMetrics; NUM_BANDS],
    pub input_peak_db: f32,
    pub output_peak_db: f32,
    pub sanitized_non_finite_count: u64,
    pub processed_frames: u64,
}

impl Default for OttMeterSnapshot {
    fn default() -> Self {
        Self {
            bands: [OttBandMetrics::default(); NUM_BANDS],
            input_peak_db: MIN_DB_FLOOR,
            output_peak_db: MIN_DB_FLOOR,
            sanitized_non_finite_count: 0,
            processed_frames: 0,
        }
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
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn butterworth_lp2(freq_hz: f32, sample_rate_hz: f32) -> Self {
        let w0 = PI_F64 * (freq_hz as f64) / (sample_rate_hz as f64);
        let k = tan_f64(w0);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT2_F64 * k + k2);
        Self {
            b0: k2 * norm,
            b1: 2.0 * k2 * norm,
            b2: k2 * norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - SQRT2_F64 * k + k2) * norm,
        }
    }

    fn butterworth_hp2(freq_hz: f32, sample_rate_hz: f32) -> Self {
        let w0 = PI_F64 * (freq_hz as f64) / (sample_rate_hz as f64);
        let k = tan_f64(w0);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT2_F64 * k + k2);
        Self {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - SQRT2_F64 * k + k2) * norm,
        }
    }

    fn allpass_lr2(freq_hz: f32, sample_rate_hz: f32) -> Self {
        let w0 = PI_F64 * (freq_hz as f64) / (sample_rate_hz as f64);
        let k = tan_f64(w0);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT2_F64 * k + k2);
        let a1 = 2.0 * (k2 - 1.0) * norm;
        let a2 = (1.0 - SQRT2_F64 * k + k2) * norm;
        Self {
            b0: a2,
            b1: a1,
            b2: 1.0,
            a1,
            a2,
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

    #[inline]
    fn process(&mut self, x: f64, c: &BiquadCoeffs) -> f64 {
        let y = c.b0 * x + self.z1;
        let mut z1 = c.b1 * x - c.a1 * y + self.z2;
        let mut z2 = c.b2 * x - c.a2 * y;
        if z1.abs() < 1.0e-30 {
            z1 = 0.0;
        }
        if z2.abs() < 1.0e-30 {
            z2 = 0.0;
        }
        self.z1 = z1;
        self.z2 = z2;
        y
    }
}

#[derive(Clone, Copy, Debug)]
struct CrossoverBank {
    lp_low: BiquadCoeffs,
    hp_low: BiquadCoeffs,
    lp_high: BiquadCoeffs,
    hp_high: BiquadCoeffs,
    ap_high: BiquadCoeffs,
    lp_low_s1: [BiquadState; 2],
    lp_low_s2: [BiquadState; 2],
    hp_low_s1: [BiquadState; 2],
    hp_low_s2: [BiquadState; 2],
    lp_high_s1: [BiquadState; 2],
    lp_high_s2: [BiquadState; 2],
    hp_high_s1: [BiquadState; 2],
    hp_high_s2: [BiquadState; 2],
    ap_high_s: [BiquadState; 2],
}

impl CrossoverBank {
    fn new(config: CrossoverConfig, sample_rate_hz: f32) -> Self {
        let mut bank = Self {
            lp_low: BiquadCoeffs::identity(),
            hp_low: BiquadCoeffs::identity(),
            lp_high: BiquadCoeffs::identity(),
            hp_high: BiquadCoeffs::identity(),
            ap_high: BiquadCoeffs::identity(),
            lp_low_s1: [BiquadState::default(); 2],
            lp_low_s2: [BiquadState::default(); 2],
            hp_low_s1: [BiquadState::default(); 2],
            hp_low_s2: [BiquadState::default(); 2],
            lp_high_s1: [BiquadState::default(); 2],
            lp_high_s2: [BiquadState::default(); 2],
            hp_high_s1: [BiquadState::default(); 2],
            hp_high_s2: [BiquadState::default(); 2],
            ap_high_s: [BiquadState::default(); 2],
        };
        bank.update_coeffs(config, sample_rate_hz);
        bank
    }

    fn update_coeffs(&mut self, config: CrossoverConfig, sample_rate_hz: f32) {
        self.lp_low = BiquadCoeffs::butterworth_lp2(config.low_mid_hz, sample_rate_hz);
        self.hp_low = BiquadCoeffs::butterworth_hp2(config.low_mid_hz, sample_rate_hz);
        self.lp_high = BiquadCoeffs::butterworth_lp2(config.mid_high_hz, sample_rate_hz);
        self.hp_high = BiquadCoeffs::butterworth_hp2(config.mid_high_hz, sample_rate_hz);
        self.ap_high = BiquadCoeffs::allpass_lr2(config.mid_high_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        for ch in 0..2 {
            self.lp_low_s1[ch].reset();
            self.lp_low_s2[ch].reset();
            self.hp_low_s1[ch].reset();
            self.hp_low_s2[ch].reset();
            self.lp_high_s1[ch].reset();
            self.lp_high_s2[ch].reset();
            self.hp_high_s1[ch].reset();
            self.hp_high_s2[ch].reset();
            self.ap_high_s[ch].reset();
        }
    }

    #[inline]
    fn split_channel(&mut self, ch: usize, sample: f32) -> [f32; NUM_BANDS] {
        let x = sample as f64;
        let low_pre =
            self.lp_low_s2[ch].process(self.lp_low_s1[ch].process(x, &self.lp_low), &self.lp_low);
        let low = self.ap_high_s[ch].process(low_pre, &self.ap_high);

        let mid_high =
            self.hp_low_s2[ch].process(self.hp_low_s1[ch].process(x, &self.hp_low), &self.hp_low);
        let mid = self.lp_high_s2[ch].process(
            self.lp_high_s1[ch].process(mid_high, &self.lp_high),
            &self.lp_high,
        );
        let high = self.hp_high_s2[ch].process(
            self.hp_high_s1[ch].process(mid_high, &self.hp_high),
            &self.hp_high,
        );
        [
            flush_denormal_f32(low as f32),
            flush_denormal_f32(mid as f32),
            flush_denormal_f32(high as f32),
        ]
    }
}

#[derive(Clone, Copy, Debug)]
struct BandRuntime {
    env_peak_l: f32,
    env_peak_r: f32,
    env_rms_sq_l: f32,
    env_rms_sq_r: f32,
    in_gain_lin: f32,
    out_gain_lin: f32,
    attack_coeff: f32,
    release_coeff: f32,
    rms_coeff: f32,
    metrics: OttBandMetrics,
}

impl Default for BandRuntime {
    fn default() -> Self {
        Self {
            env_peak_l: 0.0,
            env_peak_r: 0.0,
            env_rms_sq_l: 0.0,
            env_rms_sq_r: 0.0,
            in_gain_lin: 1.0,
            out_gain_lin: 1.0,
            attack_coeff: 0.99,
            release_coeff: 0.999,
            rms_coeff: 0.995,
            metrics: OttBandMetrics::default(),
        }
    }
}

impl BandRuntime {
    fn reset(&mut self) {
        self.env_peak_l = 0.0;
        self.env_peak_r = 0.0;
        self.env_rms_sq_l = 0.0;
        self.env_rms_sq_r = 0.0;
        self.metrics = OttBandMetrics::default();
    }

    fn update_coeffs(&mut self, cfg: &OttBandConfig, time_scale: f32, sample_rate_hz: f32) {
        let scaled_attack = clamp_f32(cfg.attack_ms * time_scale, 0.05, 5000.0);
        let scaled_release = clamp_f32(cfg.release_ms * time_scale, 1.0, 20000.0);
        self.attack_coeff = one_pole_coeff(scaled_attack, sample_rate_hz);
        self.release_coeff = one_pole_coeff(scaled_release, sample_rate_hz);
        self.rms_coeff = one_pole_coeff(10.0 * clamp_f32(time_scale, 0.5, 4.0), sample_rate_hz);
        self.in_gain_lin = db_to_lin(cfg.in_gain_db);
        self.out_gain_lin = db_to_lin(cfg.out_gain_db);
    }

    #[inline]
    fn detect_envelope_db(&mut self, left: f32, right: f32, mode: DetectorMode) -> (f32, f32) {
        let al = abs_f32(left);
        let ar = abs_f32(right);

        let c_peak_l = if al > self.env_peak_l {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let c_peak_r = if ar > self.env_peak_r {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env_peak_l = flush_denormal_f32(c_peak_l * self.env_peak_l + (1.0 - c_peak_l) * al);
        self.env_peak_r = flush_denormal_f32(c_peak_r * self.env_peak_r + (1.0 - c_peak_r) * ar);

        let sq_l = al * al;
        let sq_r = ar * ar;
        self.env_rms_sq_l =
            flush_denormal_f32(self.rms_coeff * self.env_rms_sq_l + (1.0 - self.rms_coeff) * sq_l);
        self.env_rms_sq_r =
            flush_denormal_f32(self.rms_coeff * self.env_rms_sq_r + (1.0 - self.rms_coeff) * sq_r);

        let det_l = match mode {
            DetectorMode::Peak => self.env_peak_l,
            DetectorMode::Rms => sqrt_f32(self.env_rms_sq_l),
            DetectorMode::PeakRmsBlend => 0.5 * self.env_peak_l + 0.5 * sqrt_f32(self.env_rms_sq_l),
        };
        let det_r = match mode {
            DetectorMode::Peak => self.env_peak_r,
            DetectorMode::Rms => sqrt_f32(self.env_rms_sq_r),
            DetectorMode::PeakRmsBlend => 0.5 * self.env_peak_r + 0.5 * sqrt_f32(self.env_rms_sq_r),
        };
        (lin_to_db(det_l), lin_to_db(det_r))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OttProcessor {
    config: OttConfig,
    crossover: CrossoverBank,
    bands: [BandRuntime; NUM_BANDS],
    in_gain_lin: f32,
    out_gain_lin: f32,
    soft_clip_ceiling_lin: f32,
    input_peak_lin: f32,
    output_peak_lin: f32,
    sanitized_non_finite_count: u64,
    processed_frames: u64,
}

impl OttProcessor {
    pub fn new(config: OttConfig) -> Result<Self, OttError> {
        config.validate()?;
        let crossover = CrossoverBank::new(config.crossover, config.sample_rate_hz);
        let mut proc_inst = Self {
            config,
            crossover,
            bands: [BandRuntime::default(); NUM_BANDS],
            in_gain_lin: db_to_lin(config.in_gain_db),
            out_gain_lin: db_to_lin(config.out_gain_db),
            soft_clip_ceiling_lin: db_to_lin(config.soft_clip_ceiling_db),
            input_peak_lin: 0.0,
            output_peak_lin: 0.0,
            sanitized_non_finite_count: 0,
            processed_frames: 0,
        };
        proc_inst.sync_runtime_coeffs();
        Ok(proc_inst)
    }

    pub fn from_preset(preset: OttPreset, sample_rate_hz: f32) -> Result<Self, OttError> {
        let cfg = OttConfig::from_preset(preset, sample_rate_hz)?;
        Self::new(cfg)
    }

    pub fn config(&self) -> &OttConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: OttConfig) -> Result<(), OttError> {
        config.validate()?;
        self.config = config;
        self.crossover
            .update_coeffs(config.crossover, config.sample_rate_hz);
        self.sync_runtime_coeffs();
        Ok(())
    }

    pub fn set_band_config(
        &mut self,
        band_index: usize,
        band_config: OttBandConfig,
    ) -> Result<(), OttError> {
        if band_index >= NUM_BANDS {
            return Err(OttError::InvalidBandIndex);
        }
        band_config.validate()?;
        self.config.bands[band_index] = band_config;
        self.bands[band_index].update_coeffs(
            &band_config,
            self.config.time_scale,
            self.config.sample_rate_hz,
        );
        Ok(())
    }

    pub fn set_crossover(&mut self, crossover: CrossoverConfig) -> Result<(), OttError> {
        crossover.validate(self.config.sample_rate_hz)?;
        self.config.crossover = crossover;
        self.crossover
            .update_coeffs(crossover, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_depth(&mut self, depth: f32) -> Result<(), OttError> {
        if !in_range_f32(depth, 0.0, 1.0) {
            return Err(OttError::InvalidParameterRange);
        }
        self.config.depth = depth;
        Ok(())
    }

    pub fn set_time_scale(&mut self, time_scale: f32) -> Result<(), OttError> {
        if !in_range_f32(time_scale, 0.1, 10.0) {
            return Err(OttError::InvalidParameterRange);
        }
        self.config.time_scale = time_scale;
        self.sync_runtime_coeffs();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        for band in &mut self.bands {
            band.reset();
        }
        self.input_peak_lin = 0.0;
        self.output_peak_lin = 0.0;
        self.sanitized_non_finite_count = 0;
        self.processed_frames = 0;
    }

    pub fn reset_meters(&mut self) {
        self.input_peak_lin = 0.0;
        self.output_peak_lin = 0.0;
        for band in &mut self.bands {
            band.metrics.peak_out_db = MIN_DB_FLOOR;
        }
    }

    pub fn meter_snapshot(&self) -> OttMeterSnapshot {
        OttMeterSnapshot {
            bands: [
                self.bands[0].metrics,
                self.bands[1].metrics,
                self.bands[2].metrics,
            ],
            input_peak_db: lin_to_db(self.input_peak_lin),
            output_peak_db: lin_to_db(self.output_peak_lin),
            sanitized_non_finite_count: self.sanitized_non_finite_count,
            processed_frames: self.processed_frames,
        }
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut h = self.config.fingerprint();
        h = fnv_u64(h, self.processed_frames);
        h = fnv_u64(h, self.sanitized_non_finite_count);
        for band in &self.bands {
            h = fnv_f32(h, band.env_peak_l);
            h = fnv_f32(h, band.env_peak_r);
            h = fnv_f32(h, band.metrics.down_gr_db);
            h = fnv_f32(h, band.metrics.up_boost_db);
        }
        h
    }

    fn sync_runtime_coeffs(&mut self) {
        self.in_gain_lin = db_to_lin(self.config.in_gain_db);
        self.out_gain_lin = db_to_lin(self.config.out_gain_db);
        self.soft_clip_ceiling_lin = db_to_lin(self.config.soft_clip_ceiling_db);
        for i in 0..NUM_BANDS {
            self.bands[i].update_coeffs(
                &self.config.bands[i],
                self.config.time_scale,
                self.config.sample_rate_hz,
            );
        }
    }

    #[inline]
    pub fn process_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let (dry_l, dry_r) = self.sanitize_pair(left_in, right_in);
        let in_peak = max_f32(abs_f32(dry_l), abs_f32(dry_r));
        if in_peak > self.input_peak_lin {
            self.input_peak_lin = in_peak;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.bypass {
            if in_peak > self.output_peak_lin {
                self.output_peak_lin = in_peak;
            }
            return (dry_l, dry_r);
        }

        let driven_l = dry_l * self.in_gain_lin;
        let driven_r = dry_r * self.in_gain_lin;

        let bands_l = self.crossover.split_channel(0, driven_l);
        let bands_r = self.crossover.split_channel(1, driven_r);

        let any_solo =
            self.config.bands[0].solo || self.config.bands[1].solo || self.config.bands[2].solo;

        let mut wet_l = 0.0f32;
        let mut wet_r = 0.0f32;

        for i in 0..NUM_BANDS {
            let b_cfg = self.config.bands[i];
            let active = if any_solo { b_cfg.solo } else { !b_cfg.mute };

            let bl_in = bands_l[i] * self.bands[i].in_gain_lin;
            let br_in = bands_r[i] * self.bands[i].in_gain_lin;

            let (env_l_db, env_r_db) =
                self.bands[i].detect_envelope_db(bl_in, br_in, self.config.detector_mode);
            let linked_env_db = max_f32(env_l_db, env_r_db);
            let eff_l_db = env_l_db + (linked_env_db - env_l_db) * self.config.stereo_link;
            let eff_r_db = env_r_db + (linked_env_db - env_r_db) * self.config.stereo_link;

            let (out_bl, out_br, metrics) = if b_cfg.bypass {
                let peak_b = max_f32(abs_f32(bands_l[i]), abs_f32(bands_r[i]));
                (
                    bands_l[i],
                    bands_r[i],
                    OttBandMetrics {
                        env_db: linked_env_db,
                        down_gr_db: 0.0,
                        up_boost_db: 0.0,
                        net_gain_db: 0.0,
                        peak_out_db: max_f32(self.bands[i].metrics.peak_out_db, lin_to_db(peak_b)),
                    },
                )
            } else {
                let (dl_db, ul_db, net_l_db) = compute_band_gain_db(
                    &b_cfg,
                    eff_l_db,
                    self.config.upward_amount,
                    self.config.downward_amount,
                );
                let (dr_db, ur_db, net_r_db) = compute_band_gain_db(
                    &b_cfg,
                    eff_r_db,
                    self.config.upward_amount,
                    self.config.downward_amount,
                );
                let gl = db_to_lin(net_l_db);
                let gr = db_to_lin(net_r_db);
                let comp_l = bl_in * gl * self.bands[i].out_gain_lin;
                let comp_r = br_in * gr * self.bands[i].out_gain_lin;
                let mix_l = bands_l[i] + (comp_l - bands_l[i]) * b_cfg.band_depth;
                let mix_r = bands_r[i] + (comp_r - bands_r[i]) * b_cfg.band_depth;
                let peak_b = max_f32(abs_f32(mix_l), abs_f32(mix_r));
                (
                    mix_l,
                    mix_r,
                    OttBandMetrics {
                        env_db: linked_env_db,
                        down_gr_db: min_f32(dl_db, dr_db),
                        up_boost_db: max_f32(ul_db, ur_db),
                        net_gain_db: 0.5 * (net_l_db + net_r_db),
                        peak_out_db: max_f32(self.bands[i].metrics.peak_out_db, lin_to_db(peak_b)),
                    },
                )
            };

            self.bands[i].metrics = metrics;

            if active {
                wet_l += out_bl;
                wet_r += out_br;
            }
        }

        let mut out_l = (dry_l + (wet_l - dry_l) * self.config.depth) * self.out_gain_lin;
        let mut out_r = (dry_r + (wet_r - dry_r) * self.config.depth) * self.out_gain_lin;

        if self.config.soft_clip_enabled {
            out_l = soft_clip(out_l, self.soft_clip_ceiling_lin);
            out_r = soft_clip(out_r, self.soft_clip_ceiling_lin);
        }

        let out_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        if out_peak > self.output_peak_lin {
            self.output_peak_lin = out_peak;
        }
        (flush_denormal_f32(out_l), flush_denormal_f32(out_r))
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<OttMeterSnapshot, OttError> {
        if left.len() != right.len() {
            return Err(OttError::InvalidChannelLayout);
        }
        for i in 0..left.len() {
            let (ol, or) = self.process_frame(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
        Ok(self.meter_snapshot())
    }

    pub fn process_interleaved(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<OttMeterSnapshot, OttError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(OttError::InvalidChannelLayout);
        }
        let frames = buffer.len() / 2;
        for f in 0..frames {
            let idx = f * 2;
            let (ol, or) = self.process_frame(buffer[idx], buffer[idx + 1]);
            buffer[idx] = ol;
            buffer[idx + 1] = or;
        }
        Ok(self.meter_snapshot())
    }

    #[inline]
    fn sanitize_pair(&mut self, left: f32, right: f32) -> (f32, f32) {
        let l = if left.is_finite() {
            left
        } else {
            self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
            0.0
        };
        let r = if right.is_finite() {
            right
        } else {
            self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
            0.0
        };
        (l, r)
    }
}

pub fn compute_band_gain_db(
    cfg: &OttBandConfig,
    env_db: f32,
    upward_amount: f32,
    downward_amount: f32,
) -> (f32, f32, f32) {
    let e = clamp_f32(
        if env_db.is_finite() {
            env_db
        } else {
            MIN_DB_FLOOR
        },
        MIN_DB_FLOOR,
        24.0,
    );
    let half_knee = cfg.knee_db * 0.5;

    let down_slope = 1.0 - (1.0 / max_f32(cfg.down_ratio, 1.0));
    let over_down = e - cfg.down_thresh_db;
    let raw_down_gr = if cfg.knee_db > 0.0 && abs_f32(over_down) < half_knee {
        let t = over_down + half_knee;
        -down_slope * (t * t) / (2.0 * cfg.knee_db)
    } else if over_down > 0.0 {
        -down_slope * over_down
    } else {
        0.0
    };
    let down_gr_db = raw_down_gr * clamp_f32(downward_amount, 0.0, 2.0);

    let up_slope = 1.0 - (1.0 / max_f32(cfg.up_ratio, 1.0));
    let under_up = cfg.up_thresh_db - e;
    let raw_up_boost = if cfg.knee_db > 0.0 && abs_f32(under_up) < half_knee {
        let t = under_up + half_knee;
        up_slope * (t * t) / (2.0 * cfg.knee_db)
    } else if under_up > 0.0 {
        up_slope * under_up
    } else {
        0.0
    };

    let gate_span = 12.0f32;
    let gate_weight = if e <= cfg.floor_db {
        0.0
    } else if e >= cfg.floor_db + gate_span {
        1.0
    } else {
        (e - cfg.floor_db) / gate_span
    };

    let limited_boost = min_f32(raw_up_boost, cfg.max_upward_boost_db) * gate_weight;
    let up_boost_db = limited_boost * clamp_f32(upward_amount, 0.0, 2.0);

    let net_gain_db = clamp_f32(down_gr_db + up_boost_db, -60.0, 36.0);
    (down_gr_db, up_boost_db, net_gain_db)
}

#[inline]
pub fn soft_clip(sample: f32, ceiling_lin: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    let ceil = max_f32(ceiling_lin, MIN_LINEAR_FLOOR);
    let abs_s = abs_f32(sample);
    if abs_s <= ceil * 0.75 {
        return sample;
    }
    let sign = if sample < 0.0 { -1.0 } else { 1.0 };
    let knee_start = ceil * 0.75;
    let headroom = ceil * 0.25;
    let excess = (abs_s - knee_start) / headroom;
    let shaped = knee_start + headroom * tanh_f32(excess);
    sign * min_f32(shaped, ceil)
}

#[inline]
pub fn db_to_lin(db: f32) -> f32 {
    if !db.is_finite() || db <= MIN_DB_FLOOR {
        return 0.0;
    }
    exp_f64((db as f64) * LN10_F64 * 0.05) as f32
}

#[inline]
pub fn lin_to_db(lin: f32) -> f32 {
    if !lin.is_finite() || lin <= MIN_LINEAR_FLOOR {
        return MIN_DB_FLOOR;
    }
    let val = 20.0 * ln_f64(lin as f64) * INV_LN10_F64;
    max_f32(val as f32, MIN_DB_FLOOR)
}

#[inline]
fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), OttError> {
    if !in_range_f32(sample_rate_hz, 8000.0, 384000.0) {
        return Err(OttError::InvalidSampleRate);
    }
    Ok(())
}

#[inline]
fn in_range_f32(val: f32, lo: f32, hi: f32) -> bool {
    val.is_finite() && val >= lo && val <= hi
}

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

#[inline]
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    min_f32(max_f32(x, lo), hi)
}

#[inline]
fn flush_denormal_f32(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

#[inline]
fn one_pole_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let tau_s = max_f32(time_ms, 0.01) as f64 * 0.001;
    let denom = tau_s * (sample_rate_hz as f64);
    if denom <= 0.0 {
        return 0.0;
    }
    clamp_f32(exp_f64(-1.0 / denom) as f32, 0.0, 0.999_999)
}

#[inline]
fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let xd = x as f64;
    let bits = xd.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(approx_bits);
    for _ in 0..5 {
        y = 0.5 * (y + xd / y);
    }
    y as f32
}

#[inline]
fn exp_f64(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::from_bits(0x7fef_ffff_ffff_ffff);
    }
    let k_f = (x * INV_LN2_F64) + if x >= 0.0 { 0.5 } else { -0.5 };
    let k = k_f as i32;
    let r = x - (k as f64) * LN2_F64;
    let mut term = 1.0f64;
    let mut sum = 1.0f64;
    for n in 1..=14 {
        term *= r / (n as f64);
        sum += term;
    }
    ldexp_f64(sum, k)
}

#[inline]
fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return -1.0e300;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let exp = raw_exp - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut k = exp;
    if m > SQRT2_F64 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut p = t;
    let mut sum = t;
    for i in 1..=9 {
        p *= t2;
        sum += p / ((2 * i + 1) as f64);
    }
    2.0 * sum + (k as f64) * LN2_F64
}

#[inline]
fn ldexp_f64(x: f64, exp: i32) -> f64 {
    let mut e = exp;
    let mut v = x;
    while e > 1000 {
        v *= f64::from_bits((1023 + 1000u64) << 52);
        e -= 1000;
    }
    while e < -1000 {
        v *= f64::from_bits((1023 - 1000u64) << 52);
        e += 1000;
    }
    let scale_exp = (1023 + e) as u64;
    v * f64::from_bits(scale_exp << 52)
}

#[inline]
fn tanh_f32(x: f32) -> f32 {
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * (x as f64));
    ((e2x - 1.0) / (e2x + 1.0)) as f32
}

#[inline]
fn tan_f64(x: f64) -> f64 {
    let clamped = if x < 1.0e-5 {
        1.0e-5
    } else if x > PI_F64 * 0.48 {
        PI_F64 * 0.48
    } else {
        x
    };
    let s = sin_reduced_f64(clamped);
    let c = cos_reduced_f64(clamped);
    if c.abs() < 1.0e-12 {
        return 1.0e12;
    }
    s / c
}

#[inline]
fn sin_reduced_f64(x: f64) -> f64 {
    let half_pi = PI_F64 * 0.5;
    if x > half_pi * 0.5 {
        let u = half_pi - x;
        return cos_series_f64(u);
    }
    sin_series_f64(x)
}

#[inline]
fn cos_reduced_f64(x: f64) -> f64 {
    let half_pi = PI_F64 * 0.5;
    if x > half_pi * 0.5 {
        let u = half_pi - x;
        return sin_series_f64(u);
    }
    cos_series_f64(x)
}

#[inline]
fn sin_series_f64(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    for n in 1..=8 {
        let denom = ((2 * n) * (2 * n + 1)) as f64;
        term *= -x2 / denom;
        sum += term;
    }
    sum
}

#[inline]
fn cos_series_f64(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = 1.0f64;
    let mut sum = 1.0f64;
    for n in 1..=8 {
        let denom = ((2 * n - 1) * (2 * n)) as f64;
        term *= -x2 / denom;
        sum += term;
    }
    sum
}

#[inline]
fn fnv_byte(h: u64, b: u8) -> u64 {
    (h ^ (b as u64)).wrapping_mul(FNV_PRIME)
}

#[inline]
fn fnv_u64(mut h: u64, v: u64) -> u64 {
    for b in v.to_le_bytes() {
        h = fnv_byte(h, b);
    }
    h
}

#[inline]
fn fnv_f32(h: u64, v: f32) -> u64 {
    let bits = if v == 0.0 { 0u32 } else { v.to_bits() };
    let mut acc = h;
    for b in bits.to_le_bytes() {
        acc = fnv_byte(acc, b);
    }
    acc
}

#[cfg(test)]
mod tests;
