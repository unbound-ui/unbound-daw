#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_THRESHOLD_DB: f64 = -80.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_FLOOR_DB: f64 = -120.0;
const MAX_FLOOR_DB: f64 = -24.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 24.0;
const MIN_BOOST_DB: f64 = 0.0;
const MAX_BOOST_DB: f64 = 36.0;
const MIN_TIME_MS: f64 = 0.1;
const MAX_TIME_MS: f64 = 5_000.0;
const MIN_RMS_MS: f64 = 0.5;
const MAX_RMS_MS: f64 = 500.0;
const MIN_GAIN_DB: f64 = -48.0;
const MAX_GAIN_DB: f64 = 48.0;
const MIN_HPF_HZ: f64 = 0.0;
const MAX_HPF_HZ: f64 = 1_000.0;
const MIN_CEILING_DB: f64 = -12.0;
const MAX_CEILING_DB: f64 = 0.0;
const FLOOR_FADE_SPAN_DB: f64 = 12.0;
const EPS_LINEAR: f64 = 1.0e-12;
const DENORMAL_GUARD: f64 = 1.0e-18;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const TWO_PI: f64 = core::f64::consts::TAU;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;

fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_GUARD {
        0.0
    } else {
        value
    }
}

fn clamp_f64(value: f64, lo: f64, hi: f64) -> f64 {
    if !value.is_finite() {
        lo
    } else if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

fn sqrt_f64(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    let mut guess = if value >= 1.0 { value } else { 1.0 };
    let mut idx = 0_usize;
    while idx < 24 {
        let next = 0.5 * (guess + value / guess);
        if (next - guess).abs() <= 1.0e-15 * next {
            return next;
        }
        guess = next;
        idx += 1;
    }
    guess
}

fn ln_f64(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return -100.0;
    }
    let bits = value.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1_u64 << 52) - 1);
    let mut exp = exp_raw - 1023;
    let mant_bits = frac | (1023_u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut k = 3_i32;
    while k <= 25 {
        term *= t2;
        sum += term / (k as f64);
        k += 2;
    }
    (exp as f64) * LN_2 + 2.0 * sum
}

fn exp_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return if value > 0.0 { 1.0e100 } else { 0.0 };
    }
    if value < -700.0 {
        return 0.0;
    }
    if value > 700.0 {
        return 1.0e300;
    }
    let scaled = value / LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = value - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1_i32;
    while n <= 18 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let biased = k + 1023;
    if biased <= 0 {
        return 0.0;
    }
    if biased >= 2047 {
        return 1.0e300;
    }
    let pow2 = f64::from_bits((biased as u64) << 52);
    sum * pow2
}

fn log10_f64(value: f64) -> f64 {
    ln_f64(value) / LN_10
}

fn pow10_f64(value: f64) -> f64 {
    exp_f64(value * LN_10)
}

fn db_to_lin_f64(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    pow10_f64(clamp_f64(db, -180.0, 96.0) / 20.0)
}

fn lin_to_db_f64(linear: f64) -> f64 {
    let safe = if !linear.is_finite() || linear < EPS_LINEAR {
        EPS_LINEAR
    } else {
        linear
    };
    20.0 * log10_f64(safe)
}

fn tanh_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    if value > 10.0 {
        return 1.0;
    }
    if value < -10.0 {
        return -1.0;
    }
    let e2 = exp_f64(2.0 * value);
    (e2 - 1.0) / (e2 + 1.0)
}

fn cubic_soft_clip(value: f64) -> f64 {
    let clamped = clamp_f64(value, -1.5, 1.5);
    clamped - (clamped * clamped * clamped) / 6.75
}

fn time_coeff_ms(time_ms: f64, sample_rate: f64) -> f64 {
    let secs = clamp_f64(time_ms, MIN_TIME_MS, MAX_TIME_MS) * 0.001;
    let denom = secs * sample_rate;
    if denom <= EPS_LINEAR {
        return 0.0;
    }
    exp_f64(-1.0 / denom)
}

fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    if edge1 <= edge0 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = clamp_f64((x - edge0) / (edge1 - edge0), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpwardDensityError {
    InvalidSampleRate,
    InvalidThresholdDb,
    InvalidFloorDb,
    FloorAboveThreshold,
    InvalidRatio,
    InvalidKneeDb,
    InvalidMaxBoostDb,
    InvalidTimeMs,
    InvalidRmsWindowMs,
    InvalidMix,
    InvalidGainDb,
    InvalidStereoLink,
    InvalidSidechainHpfHz,
    InvalidCeilingDb,
    InvalidBlockLength,
}

impl UpwardDensityError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 [8000, 384000] Hz 范围内",
            Self::InvalidThresholdDb => "向上压缩阈值必须为有限值且位于 [-80, 0] dB 范围内",
            Self::InvalidFloorDb => "底噪门限必须为有限值且位于 [-120, -24] dB 范围内",
            Self::FloorAboveThreshold => "底噪门限必须低于向上压缩阈值",
            Self::InvalidRatio => "压缩比必须为有限值且位于 [1.0, 20.0] 范围内",
            Self::InvalidKneeDb => "软拐点宽度必须为有限值且位于 [0.0, 24.0] dB 范围内",
            Self::InvalidMaxBoostDb => "最大提升增益必须为有限值且位于 [0.0, 36.0] dB 范围内",
            Self::InvalidTimeMs => "启动或释放时间必须为有限值且位于 [0.1, 5000.0] ms 范围内",
            Self::InvalidRmsWindowMs => "RMS 检测窗口时间必须为有限值且位于 [0.5, 500.0] ms 范围内",
            Self::InvalidMix => "干湿混合比例必须为有限值且位于 [0.0, 1.0] 范围内",
            Self::InvalidGainDb => "增益参数必须为有限值且位于 [-48.0, 48.0] dB 范围内",
            Self::InvalidStereoLink => "立体声耦合比例必须为有限值且位于 [0.0, 1.0] 范围内",
            Self::InvalidSidechainHpfHz => {
                "侧链高通截止频率必须为有限值且位于 [0.0, 1000.0] Hz 范围内"
            }
            Self::InvalidCeilingDb => "安全峰值上限必须为有限值且位于 [-12.0, 0.0] dB 范围内",
            Self::InvalidBlockLength => "左右声道缓冲区长度必须一致",
        }
    }
}

impl fmt::Display for UpwardDensityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoTopology {
    StereoLinked,
    DualMono,
    MidSide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DensitySaturationMode {
    Bypass,
    SoftTanh,
    CubicSoft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DensityPreset {
    VocalMicroDetail,
    DrumRoomDensity,
    AcousticSparkle,
    MasterLowLevelGlue,
    GentleBroadcastLift,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UpwardDensityConfig {
    pub sample_rate: f64,
    pub threshold_db: f64,
    pub floor_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub max_boost_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub rms_window_ms: f64,
    pub detector_mode: DetectorMode,
    pub stereo_topology: StereoTopology,
    pub stereo_link: f64,
    pub sidechain_hpf_hz: f64,
    pub parallel_mix: f64,
    pub input_trim_db: f64,
    pub output_trim_db: f64,
    pub density_drive_db: f64,
    pub saturation_mode: DensitySaturationMode,
    pub safety_ceiling_db: f64,
    pub bypass: bool,
}

impl Default for UpwardDensityConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            threshold_db: -24.0,
            floor_db: -66.0,
            ratio: 2.5,
            knee_db: 6.0,
            max_boost_db: 12.0,
            attack_ms: 12.0,
            release_ms: 120.0,
            rms_window_ms: 15.0,
            detector_mode: DetectorMode::Hybrid,
            stereo_topology: StereoTopology::StereoLinked,
            stereo_link: 0.85,
            sidechain_hpf_hz: 120.0,
            parallel_mix: 0.35,
            input_trim_db: 0.0,
            output_trim_db: 0.0,
            density_drive_db: 2.0,
            saturation_mode: DensitySaturationMode::SoftTanh,
            safety_ceiling_db: -0.5,
            bypass: false,
        }
    }
}

impl UpwardDensityConfig {
    pub fn validate(&self) -> Result<(), UpwardDensityError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(UpwardDensityError::InvalidSampleRate);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(UpwardDensityError::InvalidThresholdDb);
        }
        if !self.floor_db.is_finite()
            || self.floor_db < MIN_FLOOR_DB
            || self.floor_db > MAX_FLOOR_DB
        {
            return Err(UpwardDensityError::InvalidFloorDb);
        }
        if self.floor_db >= self.threshold_db {
            return Err(UpwardDensityError::FloorAboveThreshold);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(UpwardDensityError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(UpwardDensityError::InvalidKneeDb);
        }
        if !self.max_boost_db.is_finite()
            || self.max_boost_db < MIN_BOOST_DB
            || self.max_boost_db > MAX_BOOST_DB
        {
            return Err(UpwardDensityError::InvalidMaxBoostDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_TIME_MS
            || self.attack_ms > MAX_TIME_MS
            || !self.release_ms.is_finite()
            || self.release_ms < MIN_TIME_MS
            || self.release_ms > MAX_TIME_MS
        {
            return Err(UpwardDensityError::InvalidTimeMs);
        }
        if !self.rms_window_ms.is_finite()
            || self.rms_window_ms < MIN_RMS_MS
            || self.rms_window_ms > MAX_RMS_MS
        {
            return Err(UpwardDensityError::InvalidRmsWindowMs);
        }
        if !self.parallel_mix.is_finite() || self.parallel_mix < 0.0 || self.parallel_mix > 1.0 {
            return Err(UpwardDensityError::InvalidMix);
        }
        if !self.input_trim_db.is_finite()
            || self.input_trim_db < MIN_GAIN_DB
            || self.input_trim_db > MAX_GAIN_DB
            || !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_GAIN_DB
            || self.output_trim_db > MAX_GAIN_DB
            || !self.density_drive_db.is_finite()
            || self.density_drive_db < MIN_GAIN_DB
            || self.density_drive_db > MAX_GAIN_DB
        {
            return Err(UpwardDensityError::InvalidGainDb);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(UpwardDensityError::InvalidStereoLink);
        }
        if !self.sidechain_hpf_hz.is_finite()
            || self.sidechain_hpf_hz < MIN_HPF_HZ
            || self.sidechain_hpf_hz > MAX_HPF_HZ
        {
            return Err(UpwardDensityError::InvalidSidechainHpfHz);
        }
        if !self.safety_ceiling_db.is_finite()
            || self.safety_ceiling_db < MIN_CEILING_DB
            || self.safety_ceiling_db > MAX_CEILING_DB
        {
            return Err(UpwardDensityError::InvalidCeilingDb);
        }
        Ok(())
    }

    pub fn from_preset(
        preset: DensityPreset,
        sample_rate: f64,
    ) -> Result<Self, UpwardDensityError> {
        let mut cfg = match preset {
            DensityPreset::VocalMicroDetail => Self {
                sample_rate,
                threshold_db: -26.0,
                floor_db: -64.0,
                ratio: 2.2,
                knee_db: 8.0,
                max_boost_db: 10.0,
                attack_ms: 8.0,
                release_ms: 95.0,
                rms_window_ms: 12.0,
                detector_mode: DetectorMode::Hybrid,
                stereo_topology: StereoTopology::StereoLinked,
                stereo_link: 0.9,
                sidechain_hpf_hz: 160.0,
                parallel_mix: 0.32,
                density_drive_db: 1.5,
                saturation_mode: DensitySaturationMode::SoftTanh,
                safety_ceiling_db: -0.5,
                ..Self::default()
            },
            DensityPreset::DrumRoomDensity => Self {
                sample_rate,
                threshold_db: -20.0,
                floor_db: -60.0,
                ratio: 4.0,
                knee_db: 4.0,
                max_boost_db: 18.0,
                attack_ms: 5.0,
                release_ms: 140.0,
                rms_window_ms: 8.0,
                detector_mode: DetectorMode::Peak,
                stereo_topology: StereoTopology::StereoLinked,
                stereo_link: 0.75,
                sidechain_hpf_hz: 140.0,
                parallel_mix: 0.45,
                density_drive_db: 3.5,
                saturation_mode: DensitySaturationMode::CubicSoft,
                safety_ceiling_db: -0.3,
                ..Self::default()
            },
            DensityPreset::AcousticSparkle => Self {
                sample_rate,
                threshold_db: -28.0,
                floor_db: -70.0,
                ratio: 1.8,
                knee_db: 9.0,
                max_boost_db: 8.0,
                attack_ms: 15.0,
                release_ms: 110.0,
                rms_window_ms: 18.0,
                detector_mode: DetectorMode::Rms,
                stereo_topology: StereoTopology::MidSide,
                stereo_link: 0.5,
                sidechain_hpf_hz: 180.0,
                parallel_mix: 0.28,
                density_drive_db: 1.0,
                saturation_mode: DensitySaturationMode::SoftTanh,
                safety_ceiling_db: -0.8,
                ..Self::default()
            },
            DensityPreset::MasterLowLevelGlue => Self {
                sample_rate,
                threshold_db: -24.0,
                floor_db: -72.0,
                ratio: 1.6,
                knee_db: 10.0,
                max_boost_db: 6.0,
                attack_ms: 20.0,
                release_ms: 180.0,
                rms_window_ms: 30.0,
                detector_mode: DetectorMode::Rms,
                stereo_topology: StereoTopology::StereoLinked,
                stereo_link: 1.0,
                sidechain_hpf_hz: 110.0,
                parallel_mix: 0.25,
                density_drive_db: 0.5,
                saturation_mode: DensitySaturationMode::Bypass,
                safety_ceiling_db: -1.0,
                ..Self::default()
            },
            DensityPreset::GentleBroadcastLift => Self {
                sample_rate,
                threshold_db: -30.0,
                floor_db: -68.0,
                ratio: 2.0,
                knee_db: 12.0,
                max_boost_db: 9.0,
                attack_ms: 25.0,
                release_ms: 220.0,
                rms_window_ms: 40.0,
                detector_mode: DetectorMode::Rms,
                stereo_topology: StereoTopology::StereoLinked,
                stereo_link: 1.0,
                sidechain_hpf_hz: 100.0,
                parallel_mix: 0.4,
                density_drive_db: 0.0,
                saturation_mode: DensitySaturationMode::Bypass,
                safety_ceiling_db: -1.0,
                ..Self::default()
            },
        };
        cfg.sample_rate = sample_rate;
        cfg.validate()?;
        Ok(cfg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UpwardCurvePoint {
    pub input_db: f64,
    pub output_db: f64,
    pub boost_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DensityTelemetry {
    pub input_peak_db: f64,
    pub output_peak_db: f64,
    pub input_rms_db: f64,
    pub output_rms_db: f64,
    pub current_boost_db: f64,
    pub peak_boost_db: f64,
    pub crest_factor_in_db: f64,
    pub crest_factor_out_db: f64,
    pub density_delta_db: f64,
    pub saturation_engaged: bool,
    pub safety_clamp_hits: u64,
    pub processed_frames: u64,
}

impl Default for DensityTelemetry {
    fn default() -> Self {
        Self {
            input_peak_db: -120.0,
            output_peak_db: -120.0,
            input_rms_db: -120.0,
            output_rms_db: -120.0,
            current_boost_db: 0.0,
            peak_boost_db: 0.0,
            crest_factor_in_db: 0.0,
            crest_factor_out_db: 0.0,
            density_delta_db: 0.0,
            saturation_engaged: false,
            safety_clamp_hits: 0,
            processed_frames: 0,
        }
    }
}

pub fn compute_upward_boost_db(level_db: f64, config: &UpwardDensityConfig) -> f64 {
    if !level_db.is_finite() || config.ratio <= 1.0 || config.max_boost_db <= 0.0 {
        return 0.0;
    }
    if level_db <= config.floor_db {
        return 0.0;
    }
    let threshold = config.threshold_db;
    let half_knee = config.knee_db * 0.5;
    let slope = 1.0 - 1.0 / config.ratio;
    let raw_boost = if half_knee > 0.0 && level_db > threshold - half_knee {
        if level_db >= threshold + half_knee {
            0.0
        } else {
            let x = (threshold + half_knee) - level_db;
            slope * (x * x) / (2.0 * config.knee_db)
        }
    } else if level_db < threshold {
        slope * (threshold - level_db)
    } else {
        0.0
    };
    let clamped = clamp_f64(raw_boost, 0.0, config.max_boost_db);
    let fade_top = clamp_f64(
        config.floor_db + FLOOR_FADE_SPAN_DB,
        config.floor_db + 1.0,
        threshold,
    );
    let floor_gate = smoothstep(config.floor_db, fade_top, level_db);
    clamped * floor_gate
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHpf {
    coeff: f64,
    prev_in: f64,
    prev_out: f64,
}

impl OnePoleHpf {
    fn new(cutoff_hz: f64, sample_rate: f64) -> Self {
        let coeff = if cutoff_hz <= 0.0 {
            0.0
        } else {
            let w = TWO_PI * cutoff_hz / sample_rate;
            exp_f64(-w)
        };
        Self {
            coeff,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate: f64) {
        self.coeff = if cutoff_hz <= 0.0 {
            0.0
        } else {
            let w = TWO_PI * cutoff_hz / sample_rate;
            exp_f64(-w)
        };
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        if self.coeff <= 0.0 {
            return sanitize_f64(input);
        }
        let out = self.coeff * (self.prev_out + input - self.prev_in);
        self.prev_in = sanitize_f64(input);
        self.prev_out = sanitize_f64(out);
        self.prev_out
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    hpf: OnePoleHpf,
    rms_energy: f64,
    boost_db: f64,
}

impl ChannelState {
    fn new(cutoff_hz: f64, sample_rate: f64) -> Self {
        Self {
            hpf: OnePoleHpf::new(cutoff_hz, sample_rate),
            rms_energy: 0.0,
            boost_db: 0.0,
        }
    }

    fn reset(&mut self) {
        self.hpf.reset();
        self.rms_energy = 0.0;
        self.boost_db = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct UpwardCompressorParallelDensityDsp {
    config: UpwardDensityConfig,
    left: ChannelState,
    right: ChannelState,
    attack_coeff: f64,
    release_coeff: f64,
    rms_coeff: f64,
    input_trim_lin: f64,
    output_trim_lin: f64,
    density_drive_lin: f64,
    safety_ceiling_lin: f64,
    in_peak_lin: f64,
    out_peak_lin: f64,
    in_rms_acc: f64,
    out_rms_acc: f64,
    current_boost_db: f64,
    peak_boost_db: f64,
    safety_clamp_hits: u64,
    processed_frames: u64,
}

impl UpwardCompressorParallelDensityDsp {
    pub fn new(config: UpwardDensityConfig) -> Result<Self, UpwardDensityError> {
        config.validate()?;
        let left = ChannelState::new(config.sidechain_hpf_hz, config.sample_rate);
        let right = ChannelState::new(config.sidechain_hpf_hz, config.sample_rate);
        let mut instance = Self {
            config,
            left,
            right,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            rms_coeff: 0.0,
            input_trim_lin: 1.0,
            output_trim_lin: 1.0,
            density_drive_lin: 1.0,
            safety_ceiling_lin: 1.0,
            in_peak_lin: 0.0,
            out_peak_lin: 0.0,
            in_rms_acc: 0.0,
            out_rms_acc: 0.0,
            current_boost_db: 0.0,
            peak_boost_db: 0.0,
            safety_clamp_hits: 0,
            processed_frames: 0,
        };
        instance.recompute_coeffs();
        Ok(instance)
    }

    pub fn config(&self) -> &UpwardDensityConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: UpwardDensityConfig) -> Result<(), UpwardDensityError> {
        config.validate()?;
        self.config = config;
        self.left
            .hpf
            .set_cutoff(config.sidechain_hpf_hz, config.sample_rate);
        self.right
            .hpf
            .set_cutoff(config.sidechain_hpf_hz, config.sample_rate);
        self.recompute_coeffs();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.reset_telemetry();
    }

    pub fn reset_telemetry(&mut self) {
        self.in_peak_lin = 0.0;
        self.out_peak_lin = 0.0;
        self.in_rms_acc = 0.0;
        self.out_rms_acc = 0.0;
        self.current_boost_db = 0.0;
        self.peak_boost_db = 0.0;
        self.safety_clamp_hits = 0;
        self.processed_frames = 0;
    }

    fn recompute_coeffs(&mut self) {
        let sr = self.config.sample_rate;
        self.attack_coeff = time_coeff_ms(self.config.attack_ms, sr);
        self.release_coeff = time_coeff_ms(self.config.release_ms, sr);
        self.rms_coeff = time_coeff_ms(self.config.rms_window_ms, sr);
        self.input_trim_lin = db_to_lin_f64(self.config.input_trim_db);
        self.output_trim_lin = db_to_lin_f64(self.config.output_trim_db);
        self.density_drive_lin = db_to_lin_f64(self.config.density_drive_db);
        self.safety_ceiling_lin = db_to_lin_f64(self.config.safety_ceiling_db);
    }

    fn detect_channel_db(
        state: &mut ChannelState,
        sidechain_sample: f64,
        rms_coeff: f64,
        mode: DetectorMode,
    ) -> f64 {
        let sc = sanitize_f64(sidechain_sample);
        let peak_lin = sc.abs();
        let sq = sc * sc;
        state.rms_energy = sanitize_f64(rms_coeff * state.rms_energy + (1.0 - rms_coeff) * sq);
        let rms_lin = sqrt_f64(state.rms_energy);
        let det_lin = match mode {
            DetectorMode::Peak => peak_lin,
            DetectorMode::Rms => rms_lin,
            DetectorMode::Hybrid => 0.5 * peak_lin + 0.5 * rms_lin,
        };
        lin_to_db_f64(det_lin)
    }

    fn smooth_boost_db(prev_db: f64, target_db: f64, attack_coeff: f64, release_coeff: f64) -> f64 {
        let coeff = if target_db > prev_db {
            attack_coeff
        } else {
            release_coeff
        };
        let next = coeff * prev_db + (1.0 - coeff) * target_db;
        clamp_f64(next, 0.0, MAX_BOOST_DB)
    }

    fn saturate(&self, sample: f64) -> f64 {
        match self.config.saturation_mode {
            DensitySaturationMode::Bypass => sample,
            DensitySaturationMode::SoftTanh => {
                let driven = sample * self.density_drive_lin;
                let norm = tanh_f64(self.density_drive_lin);
                if norm > EPS_LINEAR {
                    tanh_f64(driven) / norm
                } else {
                    driven
                }
            }
            DensitySaturationMode::CubicSoft => {
                let driven = sample * self.density_drive_lin;
                cubic_soft_clip(driven)
            }
        }
    }

    fn apply_ceiling(&mut self, sample: f64) -> f64 {
        let ceiling = self.safety_ceiling_lin;
        let abs_val = sample.abs();
        if abs_val > ceiling {
            self.safety_clamp_hits += 1;
            let sign = if sample >= 0.0 { 1.0 } else { -1.0 };
            let excess = (abs_val - ceiling) / (ceiling + EPS_LINEAR);
            let soft = ceiling + ceiling * 0.02 * tanh_f64(excess * 4.0);
            let capped = if soft > ceiling { ceiling } else { soft };
            sign * capped
        } else {
            sample
        }
    }

    pub fn process_frame(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        let raw_l = sanitize_f64(left_in);
        let raw_r = sanitize_f64(right_in);
        if self.config.bypass {
            self.record_telemetry(raw_l, raw_r, raw_l, raw_r, 0.0);
            return (raw_l, raw_r);
        }

        let in_l = raw_l * self.input_trim_lin;
        let in_r = raw_r * self.input_trim_lin;

        let (work_l, work_r) = match self.config.stereo_topology {
            StereoTopology::MidSide => ((in_l + in_r) * INV_SQRT_2, (in_l - in_r) * INV_SQRT_2),
            StereoTopology::StereoLinked | StereoTopology::DualMono => (in_l, in_r),
        };

        let sc_l = self.left.hpf.process(work_l);
        let sc_r = self.right.hpf.process(work_r);

        let det_l_db = Self::detect_channel_db(
            &mut self.left,
            sc_l,
            self.rms_coeff,
            self.config.detector_mode,
        );
        let det_r_db = Self::detect_channel_db(
            &mut self.right,
            sc_r,
            self.rms_coeff,
            self.config.detector_mode,
        );

        let (eff_l_db, eff_r_db) = match self.config.stereo_topology {
            StereoTopology::StereoLinked => {
                let linked_db = if det_l_db > det_r_db {
                    det_l_db
                } else {
                    det_r_db
                };
                let link = self.config.stereo_link;
                (
                    det_l_db + (linked_db - det_l_db) * link,
                    det_r_db + (linked_db - det_r_db) * link,
                )
            }
            StereoTopology::DualMono | StereoTopology::MidSide => (det_l_db, det_r_db),
        };

        let target_l_db = compute_upward_boost_db(eff_l_db, &self.config);
        let target_r_db = compute_upward_boost_db(eff_r_db, &self.config);

        self.left.boost_db = Self::smooth_boost_db(
            self.left.boost_db,
            target_l_db,
            self.attack_coeff,
            self.release_coeff,
        );
        self.right.boost_db = Self::smooth_boost_db(
            self.right.boost_db,
            target_r_db,
            self.attack_coeff,
            self.release_coeff,
        );

        let gain_l = db_to_lin_f64(self.left.boost_db);
        let gain_r = db_to_lin_f64(self.right.boost_db);

        let wet_l = self.saturate(work_l * gain_l);
        let wet_r = self.saturate(work_r * gain_r);

        let mix = self.config.parallel_mix;
        let dry_mix = 1.0 - mix;
        let mixed_l = dry_mix * work_l + mix * wet_l;
        let mixed_r = dry_mix * work_r + mix * wet_r;

        let (dec_l, dec_r) = match self.config.stereo_topology {
            StereoTopology::MidSide => (
                (mixed_l + mixed_r) * INV_SQRT_2,
                (mixed_l - mixed_r) * INV_SQRT_2,
            ),
            StereoTopology::StereoLinked | StereoTopology::DualMono => (mixed_l, mixed_r),
        };

        let out_l = self.apply_ceiling(sanitize_f64(dec_l * self.output_trim_lin));
        let out_r = self.apply_ceiling(sanitize_f64(dec_r * self.output_trim_lin));

        let active_boost = if self.left.boost_db > self.right.boost_db {
            self.left.boost_db
        } else {
            self.right.boost_db
        };
        self.record_telemetry(in_l, in_r, out_l, out_r, active_boost);
        (out_l, out_r)
    }

    pub fn process_frame_f32(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_frame(left_in as f64, right_in as f64);
        (out_l as f32, out_r as f32)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), UpwardDensityError> {
        if left.len() != right.len() {
            return Err(UpwardDensityError::InvalidBlockLength);
        }
        let mut idx = 0_usize;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), UpwardDensityError> {
        if left.len() != right.len() {
            return Err(UpwardDensityError::InvalidBlockLength);
        }
        let mut idx = 0_usize;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame_f32(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    fn record_telemetry(&mut self, in_l: f64, in_r: f64, out_l: f64, out_r: f64, boost_db: f64) {
        let in_p = if in_l.abs() > in_r.abs() {
            in_l.abs()
        } else {
            in_r.abs()
        };
        let out_p = if out_l.abs() > out_r.abs() {
            out_l.abs()
        } else {
            out_r.abs()
        };
        if in_p > self.in_peak_lin {
            self.in_peak_lin = in_p;
        }
        if out_p > self.out_peak_lin {
            self.out_peak_lin = out_p;
        }
        let in_sq = 0.5 * (in_l * in_l + in_r * in_r);
        let out_sq = 0.5 * (out_l * out_l + out_r * out_r);
        self.in_rms_acc += sanitize_f64(in_sq);
        self.out_rms_acc += sanitize_f64(out_sq);
        self.current_boost_db = boost_db;
        if boost_db > self.peak_boost_db {
            self.peak_boost_db = boost_db;
        }
        self.processed_frames += 1;
    }

    pub fn telemetry(&self) -> DensityTelemetry {
        if self.processed_frames == 0 {
            return DensityTelemetry::default();
        }
        let frames = self.processed_frames as f64;
        let in_rms = sqrt_f64(self.in_rms_acc / frames);
        let out_rms = sqrt_f64(self.out_rms_acc / frames);
        let input_peak_db = lin_to_db_f64(self.in_peak_lin);
        let output_peak_db = lin_to_db_f64(self.out_peak_lin);
        let input_rms_db = lin_to_db_f64(in_rms);
        let output_rms_db = lin_to_db_f64(out_rms);
        let crest_in = input_peak_db - input_rms_db;
        let crest_out = output_peak_db - output_rms_db;
        let density_delta = crest_in - crest_out;
        DensityTelemetry {
            input_peak_db,
            output_peak_db,
            input_rms_db,
            output_rms_db,
            current_boost_db: self.current_boost_db,
            peak_boost_db: self.peak_boost_db,
            crest_factor_in_db: crest_in,
            crest_factor_out_db: crest_out,
            density_delta_db: density_delta,
            saturation_engaged: self.config.saturation_mode != DensitySaturationMode::Bypass,
            safety_clamp_hits: self.safety_clamp_hits,
            processed_frames: self.processed_frames,
        }
    }

    pub fn sample_transfer_curve(
        &self,
        points: &mut [UpwardCurvePoint],
        min_db: f64,
        max_db: f64,
    ) -> usize {
        let len = points.len();
        if len == 0 || !min_db.is_finite() || !max_db.is_finite() || max_db <= min_db {
            return 0;
        }
        let denom = if len > 1 { (len - 1) as f64 } else { 1.0 };
        let mut idx = 0_usize;
        while idx < len {
            let t = (idx as f64) / denom;
            let input_db = min_db + (max_db - min_db) * t;
            let boost_db = compute_upward_boost_db(input_db, &self.config);
            points[idx] = UpwardCurvePoint {
                input_db,
                output_db: input_db + boost_db,
                boost_db,
            };
            idx += 1;
        }
        len
    }
}

#[cfg(test)]
mod tests;
