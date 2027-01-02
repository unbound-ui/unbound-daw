use core::fmt;
use std::collections::BTreeMap;

const ISO9613_T0_KELVIN: f64 = 293.15;
const ISO9613_T01_KELVIN: f64 = 273.16;
const ISO9613_PR_KPA: f64 = 101.325;
const KELVIN_OFFSET_C: f64 = 273.15;
const NEPER_TO_DB_FACTOR: f64 = 8.685_889_638_065_035;
const FNV1A_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME_64: u64 = 0x0100_0000_01b3;
const DRY_GAS_CONSTANT_AIR: f64 = 287.058;
const SPECIFIC_HEAT_RATIO_AIR: f64 = 1.400;
const SABINE_CRITICAL_DISTANCE_FACTOR: f64 = 0.057;
const MIN_TEMPERATURE_C: f64 = -40.0;
const MAX_TEMPERATURE_C: f64 = 60.0;
const MIN_HUMIDITY_PCT: f64 = 0.0;
const MAX_HUMIDITY_PCT: f64 = 100.0;
const MIN_PRESSURE_KPA: f64 = 30.0;
const MAX_PRESSURE_KPA: f64 = 150.0;
const MIN_POSITIVE_DISTANCE_M: f64 = 0.001;
const MAX_ALLOWED_DISTANCE_M: f64 = 10_000.0;
const MIN_ROLLOFF_FACTOR: f64 = 0.0;
const MAX_ROLLOFF_FACTOR: f64 = 16.0;
const MIN_GAIN_DB_FLOOR: f64 = -144.0;
const MAX_GAIN_DB_CEIL: f64 = 24.0;
const MIN_ROOM_VOLUME_M3: f64 = 1.0;
const MAX_ROOM_VOLUME_M3: f64 = 1_000_000.0;
const MIN_RT60_SEC: f64 = 0.05;
const MAX_RT60_SEC: f64 = 30.0;
const MIN_DIRECTIVITY_Q: f64 = 0.5;
const MAX_DIRECTIVITY_Q: f64 = 50.0;
const MIN_HPF_ANCHOR_HZ: f64 = 10.0;
const MAX_HPF_ANCHOR_HZ: f64 = 1_000.0;
const LINEAR_EPSILON: f64 = 1.0e-12;
const FREQUENCY_MIN_HZ: f64 = 16.0;
const FREQUENCY_MAX_HZ: f64 = 24_000.0;
const DEFAULT_SPEC_VERSION: u32 = 1;

const OCTAVE_10_FREQS_HZ: [f64; 10] = [
    31.5, 63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];
const AIR_CORE_8_FREQS_HZ: [f64; 8] = [
    125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];
const THIRD_OCTAVE_27_FREQS_HZ: [f64; 27] = [
    40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0, 630.0, 800.0,
    1_000.0, 1_250.0, 1_600.0, 2_000.0, 2_500.0, 3_150.0, 4_000.0, 5_000.0, 6_300.0, 8_000.0,
    10_000.0, 12_500.0, 16_000.0,
];

#[derive(Debug, Clone, PartialEq)]
pub enum SpatialAttenuationError {
    NonFiniteValue {
        field: &'static str,
        value: f64,
    },
    EmptyProfileId,
    EmptyProfileLabel,
    InvalidReferenceDistance {
        value_m: f64,
    },
    InvalidMaxDistance {
        max_m: f64,
        ref_m: f64,
    },
    DistanceOutOfRange {
        value_m: f64,
        min_m: f64,
        max_m: f64,
    },
    InvalidRolloffFactor {
        value: f64,
    },
    InvalidGainBounds {
        min_db: f64,
        max_db: f64,
    },
    InvalidSoftKneeRatio {
        value: f64,
    },
    InvalidFadeMarginRatio {
        value: f64,
    },
    TemperatureOutOfRange {
        temperature_c: f64,
    },
    HumidityOutOfRange {
        humidity_pct: f64,
    },
    PressureOutOfRange {
        pressure_kpa: f64,
    },
    FrequencyOutOfRange {
        freq_hz: f64,
    },
    InvalidRoomVolume {
        volume_m3: f64,
    },
    InvalidRt60 {
        rt60_sec: f64,
    },
    InvalidDirectivityQ {
        value: f64,
    },
    InvalidCriticalDistanceOverride {
        value_m: f64,
    },
    InvalidCompensationStrength {
        value: f64,
    },
    InvalidProximityDistanceWindow {
        ref_m: f64,
        max_m: f64,
    },
    InvalidProximityGainLimits {
        max_cut_db: f64,
        max_boost_db: f64,
    },
    InvalidHpfAnchor {
        freq_hz: f64,
    },
    InvalidEarlyReflectionRatio {
        value: f64,
    },
    InvalidTargetLossDb {
        loss_db: f64,
    },
    InvalidPreDelayBase {
        pre_delay_ms: f64,
    },
    InvalidDepthExponent {
        exponent: f64,
    },
    InvalidReverbGainBounds {
        min_dry_db: f64,
        max_wet_db: f64,
    },
    PresetNotFound {
        preset_id: String,
    },
}

impl SpatialAttenuationError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NonFiniteValue { .. } => "SPATIAL_ATT_NON_FINITE",
            Self::EmptyProfileId => "SPATIAL_ATT_EMPTY_PROFILE_ID",
            Self::EmptyProfileLabel => "SPATIAL_ATT_EMPTY_LABEL",
            Self::InvalidReferenceDistance { .. } => "SPATIAL_ATT_INVALID_REF_DIST",
            Self::InvalidMaxDistance { .. } => "SPATIAL_ATT_INVALID_MAX_DIST",
            Self::DistanceOutOfRange { .. } => "SPATIAL_ATT_DISTANCE_RANGE",
            Self::InvalidRolloffFactor { .. } => "SPATIAL_ATT_INVALID_ROLLOFF",
            Self::InvalidGainBounds { .. } => "SPATIAL_ATT_INVALID_GAIN_BOUNDS",
            Self::InvalidSoftKneeRatio { .. } => "SPATIAL_ATT_INVALID_SOFT_KNEE",
            Self::InvalidFadeMarginRatio { .. } => "SPATIAL_ATT_INVALID_FADE_MARGIN",
            Self::TemperatureOutOfRange { .. } => "SPATIAL_ATT_TEMPERATURE_RANGE",
            Self::HumidityOutOfRange { .. } => "SPATIAL_ATT_HUMIDITY_RANGE",
            Self::PressureOutOfRange { .. } => "SPATIAL_ATT_PRESSURE_RANGE",
            Self::FrequencyOutOfRange { .. } => "SPATIAL_ATT_FREQUENCY_RANGE",
            Self::InvalidRoomVolume { .. } => "SPATIAL_ATT_INVALID_ROOM_VOLUME",
            Self::InvalidRt60 { .. } => "SPATIAL_ATT_INVALID_RT60",
            Self::InvalidDirectivityQ { .. } => "SPATIAL_ATT_INVALID_Q",
            Self::InvalidCriticalDistanceOverride { .. } => "SPATIAL_ATT_INVALID_CRIT_DIST",
            Self::InvalidCompensationStrength { .. } => "SPATIAL_ATT_INVALID_PROX_STRENGTH",
            Self::InvalidProximityDistanceWindow { .. } => "SPATIAL_ATT_INVALID_PROX_WINDOW",
            Self::InvalidProximityGainLimits { .. } => "SPATIAL_ATT_INVALID_PROX_LIMITS",
            Self::InvalidHpfAnchor { .. } => "SPATIAL_ATT_INVALID_HPF_ANCHOR",
            Self::InvalidEarlyReflectionRatio { .. } => "SPATIAL_ATT_INVALID_EARLY_RATIO",
            Self::InvalidTargetLossDb { .. } => "SPATIAL_ATT_INVALID_TARGET_LOSS",
            Self::InvalidPreDelayBase { .. } => "SPATIAL_ATT_INVALID_PREDELAY",
            Self::InvalidDepthExponent { .. } => "SPATIAL_ATT_INVALID_DEPTH_EXP",
            Self::InvalidReverbGainBounds { .. } => "SPATIAL_ATT_INVALID_REVERB_BOUNDS",
            Self::PresetNotFound { .. } => "SPATIAL_ATT_PRESET_NOT_FOUND",
        }
    }

    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteValue { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::EmptyProfileId => "空间衰减配置标识不能为空",
            Self::EmptyProfileLabel => "空间衰减配置中文名称不能为空",
            Self::InvalidReferenceDistance { .. } => "参考距离必须大于最小正距且不超过允许上限",
            Self::InvalidMaxDistance { .. } => "最大衰减距离必须严格大于参考距离且不超过上限",
            Self::DistanceOutOfRange { .. } => "评估距离超出合法物理范围",
            Self::InvalidRolloffFactor { .. } => "滚降因子必须处于 0.0 到 16.0 之间",
            Self::InvalidGainBounds { .. } => "衰减增益上下限非法或下限高于上限",
            Self::InvalidSoftKneeRatio { .. } => "软拐点比例必须处于 0.0 到 0.5 之间",
            Self::InvalidFadeMarginRatio { .. } => "最大距离平滑淡出比例须在 0.01 至 0.5",
            Self::TemperatureOutOfRange { .. } => "环境温度超出适用范围（-40 至 60 摄氏度）",
            Self::HumidityOutOfRange { .. } => "相对湿度必须处于 0% 至 100% 之间",
            Self::PressureOutOfRange { .. } => "环境大气压超出合法范围（30 至 150 kPa）",
            Self::FrequencyOutOfRange { .. } => "声学计算频率超出合法范围（16 至 24000 Hz）",
            Self::InvalidRoomVolume { .. } => "房间容积超出合法范围（1 至 1000000 立方米）",
            Self::InvalidRt60 { .. } => "混响时间 RT60 超出合法范围（0.05 至 30 秒）",
            Self::InvalidDirectivityQ { .. } => "声源指向性因数 Q 超出合法范围（0.5 至 50）",
            Self::InvalidCriticalDistanceOverride { .. } => "显式临界距离覆盖值必须为合法正数",
            Self::InvalidCompensationStrength { .. } => "近场补偿强度必须处于 0.0 到 1.0 之间",
            Self::InvalidProximityDistanceWindow { .. } => "近场补偿距离窗口非法",
            Self::InvalidProximityGainLimits { .. } => "近场邻近效应增益限幅区间非法",
            Self::InvalidHpfAnchor { .. } => "低频高通参考频率超出范围（10 至 1000 Hz）",
            Self::InvalidEarlyReflectionRatio { .. } => "早期反射发送占比须在 0.0 至 1.0 之间",
            Self::InvalidTargetLossDb { .. } => "目标衰减分贝损失必须为正且不超过 144 dB",
            Self::InvalidPreDelayBase { .. } => "基础预延迟时间须处于 0.0 至 250.0 毫秒",
            Self::InvalidDepthExponent { .. } => "感知景深曲线指数须处于 0.25 至 4.0 之间",
            Self::InvalidReverbGainBounds { .. } => "直达声与混响发送增益限幅区间非法",
            Self::PresetNotFound { .. } => "未找到指定的空间距离衰减预设配置",
        }
    }

    pub fn is_numerical_error(&self) -> bool {
        matches!(self, Self::NonFiniteValue { .. })
    }

    pub fn is_atmosphere_error(&self) -> bool {
        matches!(
            self,
            Self::TemperatureOutOfRange { .. }
                | Self::HumidityOutOfRange { .. }
                | Self::PressureOutOfRange { .. }
        )
    }
}

impl fmt::Display for SpatialAttenuationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code(), self.message_zh())
    }
}

impl std::error::Error for SpatialAttenuationError {}

pub fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn require_finite(field: &'static str, value: f64) -> Result<f64, SpatialAttenuationError> {
    if value.is_finite() {
        Ok(normalize_zero(value))
    } else {
        Err(SpatialAttenuationError::NonFiniteValue { field, value })
    }
}

pub fn clamp_value(value: f64, min_v: f64, max_v: f64) -> f64 {
    if value < min_v {
        min_v
    } else if value > max_v {
        max_v
    } else {
        normalize_zero(value)
    }
}

pub fn amplitude_to_db(gain_linear: f64) -> f64 {
    if !gain_linear.is_finite() || gain_linear <= LINEAR_EPSILON {
        return MIN_GAIN_DB_FLOOR;
    }
    clamp_value(
        20.0 * gain_linear.log10(),
        MIN_GAIN_DB_FLOOR,
        MAX_GAIN_DB_CEIL,
    )
}

pub fn db_to_amplitude(gain_db: f64) -> f64 {
    if !gain_db.is_finite() || gain_db <= MIN_GAIN_DB_FLOOR {
        return 0.0;
    }
    normalize_zero(10.0_f64.powf(clamp_value(gain_db, MIN_GAIN_DB_FLOOR, MAX_GAIN_DB_CEIL) / 20.0))
}

pub fn power_ratio_to_db(power_ratio: f64) -> f64 {
    if !power_ratio.is_finite() || power_ratio <= LINEAR_EPSILON {
        return MIN_GAIN_DB_FLOOR;
    }
    clamp_value(
        10.0 * power_ratio.log10(),
        MIN_GAIN_DB_FLOOR,
        MAX_GAIN_DB_CEIL,
    )
}

pub fn db_to_power_ratio(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_GAIN_DB_FLOOR {
        return 0.0;
    }
    normalize_zero(10.0_f64.powf(clamp_value(db, MIN_GAIN_DB_FLOOR, MAX_GAIN_DB_CEIL) / 10.0))
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME_64);
    }
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let normalized = if value.is_finite() {
        normalize_zero(value)
    } else {
        0.0
    };
    fnv1a_update_bytes(hash, &normalized.to_bits().to_le_bytes());
}

fn fnv1a_update_str(hash: &mut u64, text: &str) {
    fnv1a_update_bytes(hash, &(text.len() as u64).to_le_bytes());
    fnv1a_update_bytes(hash, text.as_bytes());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DistanceAttenuationModel {
    InverseSquare,
    Linear,
    Logarithmic,
}

impl DistanceAttenuationModel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InverseSquare => "反平方物理衰减",
            Self::Linear => "线性距离衰减",
            Self::Logarithmic => "对数幂律衰减",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::InverseSquare => "inverse_square",
            Self::Linear => "linear",
            Self::Logarithmic => "logarithmic",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DistanceClampMode {
    Clamped,
    Extrapolated,
    SoftKnee,
}

impl DistanceClampMode {
    pub fn code(self) -> &'static str {
        match self {
            Self::Clamped => "clamped",
            Self::Extrapolated => "extrapolated",
            Self::SoftKnee => "soft_knee",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CutoffPolicy {
    ContinueFloor,
    HardMuteAtMax,
    SmoothFadeToMax,
}

impl CutoffPolicy {
    pub fn code(self) -> &'static str {
        match self {
            Self::ContinueFloor => "continue_floor",
            Self::HardMuteAtMax => "hard_mute",
            Self::SmoothFadeToMax => "smooth_fade",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrequencyBandSet {
    Octave10,
    AirCore8,
    ThirdOctave27,
}

impl FrequencyBandSet {
    pub fn code(self) -> &'static str {
        match self {
            Self::Octave10 => "octave_10",
            Self::AirCore8 => "air_core_8",
            Self::ThirdOctave27 => "third_octave_27",
        }
    }

    pub fn center_frequencies_hz(self) -> &'static [f64] {
        match self {
            Self::Octave10 => &OCTAVE_10_FREQS_HZ,
            Self::AirCore8 => &AIR_CORE_8_FREQS_HZ,
            Self::ThirdOctave27 => &THIRD_OCTAVE_27_FREQS_HZ,
        }
    }

    pub fn band_count(self) -> usize {
        self.center_frequencies_hz().len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AtmosphericPresetKind {
    StandardIso,
    StudioDryRoom,
    WarmConcertHall,
    AridDesert,
    HumidTropical,
    ColdAlpine,
    CoastalFog,
    HighAltitudeThinAir,
    Custom,
}

impl AtmosphericPresetKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::StandardIso => "standard_iso",
            Self::StudioDryRoom => "studio_dry",
            Self::WarmConcertHall => "concert_hall",
            Self::AridDesert => "arid_desert",
            Self::HumidTropical => "humid_tropical",
            Self::ColdAlpine => "cold_alpine",
            Self::CoastalFog => "coastal_fog",
            Self::HighAltitudeThinAir => "high_altitude",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MicrophoneDirectivity {
    Omnidirectional,
    Subcardioid,
    Cardioid,
    Supercardioid,
    Hypercardioid,
    FigureEight,
}

impl MicrophoneDirectivity {
    pub fn code(self) -> &'static str {
        match self {
            Self::Omnidirectional => "omni",
            Self::Subcardioid => "subcardioid",
            Self::Cardioid => "cardioid",
            Self::Supercardioid => "supercardioid",
            Self::Hypercardioid => "hypercardioid",
            Self::FigureEight => "figure_eight",
        }
    }

    pub fn pressure_gradient_fraction(self) -> f64 {
        match self {
            Self::Omnidirectional => 0.0,
            Self::Subcardioid => 0.30,
            Self::Cardioid => 0.50,
            Self::Supercardioid => 0.63,
            Self::Hypercardioid => 0.75,
            Self::FigureEight => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProximityCompensationMode {
    Disabled,
    FixedShelf,
    PhysicalSphericalWave,
    HybridClamped,
}

impl ProximityCompensationMode {
    pub fn code(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::FixedShelf => "fixed_shelf",
            Self::PhysicalSphericalWave => "physical_spherical",
            Self::HybridClamped => "hybrid_clamped",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReverbBalanceLaw {
    EnergyConserving,
    EqualPower,
    LinearCrossfade,
    PerceptualDrr,
}

impl ReverbBalanceLaw {
    pub fn code(self) -> &'static str {
        match self {
            Self::EnergyConserving => "energy_conserving",
            Self::EqualPower => "equal_power",
            Self::LinearCrossfade => "linear_crossfade",
            Self::PerceptualDrr => "perceptual_drr",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpatialZoneKind {
    NearField,
    ReferenceZone,
    MidField,
    ReverberantTransition,
    FarField,
    CutoffZone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DistanceCurveSpec {
    pub model: DistanceAttenuationModel,
    pub reference_distance_m: f64,
    pub max_distance_m: f64,
    pub rolloff_factor: f64,
    pub min_gain_db: f64,
    pub max_gain_db: f64,
    pub clamp_mode: DistanceClampMode,
    pub cutoff_policy: CutoffPolicy,
    pub soft_knee_ratio: f64,
    pub fade_margin_ratio: f64,
}

impl DistanceCurveSpec {
    pub fn default_inverse_square() -> Self {
        Self {
            model: DistanceAttenuationModel::InverseSquare,
            reference_distance_m: 1.0,
            max_distance_m: 100.0,
            rolloff_factor: 1.0,
            min_gain_db: -60.0,
            max_gain_db: 0.0,
            clamp_mode: DistanceClampMode::Clamped,
            cutoff_policy: CutoffPolicy::SmoothFadeToMax,
            soft_knee_ratio: 0.15,
            fade_margin_ratio: 0.10,
        }
    }

    pub fn default_linear() -> Self {
        Self {
            model: DistanceAttenuationModel::Linear,
            reference_distance_m: 1.0,
            max_distance_m: 60.0,
            rolloff_factor: 1.0,
            min_gain_db: -60.0,
            max_gain_db: 0.0,
            clamp_mode: DistanceClampMode::Clamped,
            cutoff_policy: CutoffPolicy::HardMuteAtMax,
            soft_knee_ratio: 0.10,
            fade_margin_ratio: 0.10,
        }
    }

    pub fn default_logarithmic() -> Self {
        Self {
            model: DistanceAttenuationModel::Logarithmic,
            reference_distance_m: 1.0,
            max_distance_m: 120.0,
            rolloff_factor: 1.25,
            min_gain_db: -72.0,
            max_gain_db: 0.0,
            clamp_mode: DistanceClampMode::SoftKnee,
            cutoff_policy: CutoffPolicy::ContinueFloor,
            soft_knee_ratio: 0.20,
            fade_margin_ratio: 0.12,
        }
    }

    pub fn validate(&self) -> Result<(), SpatialAttenuationError> {
        let ref_d = require_finite("reference_distance_m", self.reference_distance_m)?;
        let max_d = require_finite("max_distance_m", self.max_distance_m)?;
        let rolloff = require_finite("rolloff_factor", self.rolloff_factor)?;
        let min_db = require_finite("min_gain_db", self.min_gain_db)?;
        let max_db = require_finite("max_gain_db", self.max_gain_db)?;
        let knee = require_finite("soft_knee_ratio", self.soft_knee_ratio)?;
        let fade = require_finite("fade_margin_ratio", self.fade_margin_ratio)?;

        if !(MIN_POSITIVE_DISTANCE_M..=MAX_ALLOWED_DISTANCE_M).contains(&ref_d) {
            return Err(SpatialAttenuationError::InvalidReferenceDistance { value_m: ref_d });
        }
        if max_d <= ref_d || max_d > MAX_ALLOWED_DISTANCE_M {
            return Err(SpatialAttenuationError::InvalidMaxDistance {
                max_m: max_d,
                ref_m: ref_d,
            });
        }
        if !(MIN_ROLLOFF_FACTOR..=MAX_ROLLOFF_FACTOR).contains(&rolloff) {
            return Err(SpatialAttenuationError::InvalidRolloffFactor { value: rolloff });
        }
        if min_db < MIN_GAIN_DB_FLOOR || max_db > MAX_GAIN_DB_CEIL || min_db >= max_db {
            return Err(SpatialAttenuationError::InvalidGainBounds { min_db, max_db });
        }
        if !(0.0..=0.5).contains(&knee) {
            return Err(SpatialAttenuationError::InvalidSoftKneeRatio { value: knee });
        }
        if !(0.01..=0.5).contains(&fade) {
            return Err(SpatialAttenuationError::InvalidFadeMarginRatio { value: fade });
        }
        Ok(())
    }

    pub fn effective_distance_m(&self, distance_m: f64) -> Result<f64, SpatialAttenuationError> {
        self.validate()?;
        let raw = require_finite("distance_m", distance_m)?;
        if !(0.0..=MAX_ALLOWED_DISTANCE_M).contains(&raw) {
            return Err(SpatialAttenuationError::DistanceOutOfRange {
                value_m: raw,
                min_m: 0.0,
                max_m: MAX_ALLOWED_DISTANCE_M,
            });
        }
        let d = match self.clamp_mode {
            DistanceClampMode::Clamped => {
                clamp_value(raw, self.reference_distance_m, self.max_distance_m)
            }
            DistanceClampMode::Extrapolated => raw.max(MIN_POSITIVE_DISTANCE_M),
            DistanceClampMode::SoftKnee => {
                let knee_w = self.reference_distance_m * self.soft_knee_ratio;
                if knee_w <= LINEAR_EPSILON || raw >= self.reference_distance_m + knee_w {
                    raw.min(self.max_distance_m)
                } else if raw <= self.reference_distance_m - knee_w {
                    self.reference_distance_m
                } else {
                    let t = (raw - (self.reference_distance_m - knee_w)) / (2.0 * knee_w);
                    let smooth = t * t * (3.0 - 2.0 * t);
                    (self.reference_distance_m + smooth * knee_w).min(self.max_distance_m)
                }
            }
        };
        Ok(normalize_zero(d))
    }

    pub fn evaluate_gain_linear(&self, distance_m: f64) -> Result<f64, SpatialAttenuationError> {
        self.validate()?;
        let raw = require_finite("distance_m", distance_m)?;
        if !(0.0..=MAX_ALLOWED_DISTANCE_M).contains(&raw) {
            return Err(SpatialAttenuationError::DistanceOutOfRange {
                value_m: raw,
                min_m: 0.0,
                max_m: MAX_ALLOWED_DISTANCE_M,
            });
        }
        if raw >= self.max_distance_m && self.cutoff_policy == CutoffPolicy::HardMuteAtMax {
            return Ok(0.0);
        }
        let eff_d = self.effective_distance_m(raw)?;
        let base_gain = match self.model {
            DistanceAttenuationModel::InverseSquare => {
                let denom = self.reference_distance_m
                    + self.rolloff_factor * (eff_d - self.reference_distance_m);
                if denom <= LINEAR_EPSILON {
                    db_to_amplitude(self.max_gain_db)
                } else {
                    self.reference_distance_m / denom
                }
            }
            DistanceAttenuationModel::Linear => {
                let span = self.max_distance_m - self.reference_distance_m;
                (1.0 - self.rolloff_factor * ((eff_d - self.reference_distance_m) / span))
                    .clamp(0.0, 1.0)
            }
            DistanceAttenuationModel::Logarithmic => {
                let ratio = (eff_d / self.reference_distance_m).max(MIN_POSITIVE_DISTANCE_M);
                db_to_amplitude(-20.0 * self.rolloff_factor * ratio.log10())
            }
        };
        let mut gain = clamp_value(
            base_gain,
            db_to_amplitude(self.min_gain_db),
            db_to_amplitude(self.max_gain_db),
        );
        if self.cutoff_policy == CutoffPolicy::SmoothFadeToMax {
            let fade_span =
                (self.max_distance_m - self.reference_distance_m) * self.fade_margin_ratio;
            let fade_start = self.max_distance_m - fade_span;
            if raw >= self.max_distance_m {
                gain = 0.0;
            } else if raw > fade_start && fade_span > LINEAR_EPSILON {
                let u = ((self.max_distance_m - raw) / fade_span).clamp(0.0, 1.0);
                gain *= 0.5 * (1.0 - (core::f64::consts::PI * u).cos());
            }
        }
        Ok(normalize_zero(gain))
    }

    pub fn evaluate_gain_db(&self, distance_m: f64) -> Result<f64, SpatialAttenuationError> {
        Ok(amplitude_to_db(self.evaluate_gain_linear(distance_m)?))
    }

    pub fn distance_for_loss_db(
        &self,
        target_loss_db: f64,
    ) -> Result<f64, SpatialAttenuationError> {
        self.validate()?;
        let loss = require_finite("target_loss_db", target_loss_db)?;
        if loss <= 0.0 || loss > -MIN_GAIN_DB_FLOOR {
            return Err(SpatialAttenuationError::InvalidTargetLossDb { loss_db: loss });
        }
        if -loss <= self.min_gain_db || self.rolloff_factor <= LINEAR_EPSILON {
            return Ok(self.max_distance_m);
        }
        let target_lin = db_to_amplitude(-loss);
        let solved = match self.model {
            DistanceAttenuationModel::InverseSquare => {
                self.reference_distance_m
                    * (1.0 + ((1.0 / target_lin.max(LINEAR_EPSILON)) - 1.0) / self.rolloff_factor)
            }
            DistanceAttenuationModel::Linear => {
                let span = self.max_distance_m - self.reference_distance_m;
                self.reference_distance_m + span * ((1.0 - target_lin) / self.rolloff_factor)
            }
            DistanceAttenuationModel::Logarithmic => {
                self.reference_distance_m * 10.0_f64.powf(loss / (20.0 * self.rolloff_factor))
            }
        };
        Ok(clamp_value(
            solved,
            self.reference_distance_m,
            self.max_distance_m,
        ))
    }

    pub fn hash_into(&self, hash: &mut u64) {
        fnv1a_update_str(hash, self.model.code());
        fnv1a_update_f64(hash, self.reference_distance_m);
        fnv1a_update_f64(hash, self.max_distance_m);
        fnv1a_update_f64(hash, self.rolloff_factor);
        fnv1a_update_f64(hash, self.min_gain_db);
        fnv1a_update_f64(hash, self.max_gain_db);
        fnv1a_update_str(hash, self.clamp_mode.code());
        fnv1a_update_str(hash, self.cutoff_policy.code());
        fnv1a_update_f64(hash, self.soft_knee_ratio);
        fnv1a_update_f64(hash, self.fade_margin_ratio);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AtmosphereCondition {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub pressure_kpa: f64,
    pub preset_kind: AtmosphericPresetKind,
}

impl AtmosphereCondition {
    pub fn standard_iso() -> Self {
        Self::from_preset(AtmosphericPresetKind::StandardIso)
    }

    pub fn from_preset(preset: AtmosphericPresetKind) -> Self {
        let (t, rh, p) = match preset {
            AtmosphericPresetKind::StandardIso | AtmosphericPresetKind::Custom => {
                (20.0, 50.0, ISO9613_PR_KPA)
            }
            AtmosphericPresetKind::StudioDryRoom => (22.0, 40.0, ISO9613_PR_KPA),
            AtmosphericPresetKind::WarmConcertHall => (23.0, 55.0, 101.0),
            AtmosphericPresetKind::AridDesert => (35.0, 15.0, 98.0),
            AtmosphericPresetKind::HumidTropical => (30.0, 90.0, 100.8),
            AtmosphericPresetKind::ColdAlpine => (-10.0, 35.0, 75.0),
            AtmosphericPresetKind::CoastalFog => (14.0, 95.0, 101.6),
            AtmosphericPresetKind::HighAltitudeThinAir => (5.0, 25.0, 62.0),
        };
        Self {
            temperature_c: t,
            relative_humidity_pct: rh,
            pressure_kpa: p,
            preset_kind: preset,
        }
    }

    pub fn custom(
        temperature_c: f64,
        relative_humidity_pct: f64,
        pressure_kpa: f64,
    ) -> Result<Self, SpatialAttenuationError> {
        let condition = Self {
            temperature_c: normalize_zero(temperature_c),
            relative_humidity_pct: normalize_zero(relative_humidity_pct),
            pressure_kpa: normalize_zero(pressure_kpa),
            preset_kind: AtmosphericPresetKind::Custom,
        };
        condition.validate()?;
        Ok(condition)
    }

    pub fn validate(&self) -> Result<(), SpatialAttenuationError> {
        let temp_c = require_finite("temperature_c", self.temperature_c)?;
        let rh = require_finite("relative_humidity_pct", self.relative_humidity_pct)?;
        let p_kpa = require_finite("pressure_kpa", self.pressure_kpa)?;
        if !(MIN_TEMPERATURE_C..=MAX_TEMPERATURE_C).contains(&temp_c) {
            return Err(SpatialAttenuationError::TemperatureOutOfRange {
                temperature_c: temp_c,
            });
        }
        if !(MIN_HUMIDITY_PCT..=MAX_HUMIDITY_PCT).contains(&rh) {
            return Err(SpatialAttenuationError::HumidityOutOfRange { humidity_pct: rh });
        }
        if !(MIN_PRESSURE_KPA..=MAX_PRESSURE_KPA).contains(&p_kpa) {
            return Err(SpatialAttenuationError::PressureOutOfRange {
                pressure_kpa: p_kpa,
            });
        }
        Ok(())
    }

    pub fn temperature_kelvin(&self) -> Result<f64, SpatialAttenuationError> {
        self.validate()?;
        Ok(normalize_zero(self.temperature_c + KELVIN_OFFSET_C))
    }

    pub fn speed_of_sound_mps(&self) -> Result<f64, SpatialAttenuationError> {
        let temp_k = self.temperature_kelvin()?;
        let base_c = (SPECIFIC_HEAT_RATIO_AIR * DRY_GAS_CONSTANT_AIR * temp_k).sqrt();
        let h_pct = self.molar_concentration_water_vapor_pct()?;
        Ok(normalize_zero(base_c * (1.0 + 0.0016 * h_pct)))
    }

    pub fn saturation_vapor_pressure_ratio(&self) -> Result<f64, SpatialAttenuationError> {
        let temp_k = self.temperature_kelvin()?;
        let c_exp = -6.8346 * (ISO9613_T01_KELVIN / temp_k).powf(1.261) + 4.6151;
        Ok(normalize_zero(10.0_f64.powf(c_exp)))
    }

    pub fn molar_concentration_water_vapor_pct(&self) -> Result<f64, SpatialAttenuationError> {
        self.validate()?;
        let psat_over_pr = self.saturation_vapor_pressure_ratio()?;
        let pa_over_pr = self.pressure_kpa / ISO9613_PR_KPA;
        Ok(normalize_zero(
            (self.relative_humidity_pct * psat_over_pr / pa_over_pr).max(0.0),
        ))
    }

    pub fn oxygen_relaxation_freq_hz(&self) -> Result<f64, SpatialAttenuationError> {
        let h = self.molar_concentration_water_vapor_pct()?;
        let p_ratio = self.pressure_kpa / ISO9613_PR_KPA;
        Ok(normalize_zero(
            p_ratio * (24.0 + 4.04e4 * h * ((0.02 + h) / (0.391 + h))),
        ))
    }

    pub fn nitrogen_relaxation_freq_hz(&self) -> Result<f64, SpatialAttenuationError> {
        let temp_k = self.temperature_kelvin()?;
        let h = self.molar_concentration_water_vapor_pct()?;
        let p_ratio = self.pressure_kpa / ISO9613_PR_KPA;
        let t_ratio = temp_k / ISO9613_T0_KELVIN;
        let exp_arg = -4.170 * (t_ratio.powf(-1.0 / 3.0) - 1.0);
        Ok(normalize_zero(
            p_ratio * t_ratio.powf(-0.5) * (9.0 + 280.0 * h * exp_arg.exp()),
        ))
    }

    pub fn alpha_db_per_meter(&self, freq_hz: f64) -> Result<f64, SpatialAttenuationError> {
        let f = require_finite("freq_hz", freq_hz)?;
        if !(FREQUENCY_MIN_HZ..=FREQUENCY_MAX_HZ).contains(&f) {
            return Err(SpatialAttenuationError::FrequencyOutOfRange { freq_hz: f });
        }
        let temp_k = self.temperature_kelvin()?;
        let t_ratio = temp_k / ISO9613_T0_KELVIN;
        let p_ratio = self.pressure_kpa / ISO9613_PR_KPA;
        let fr_o = self.oxygen_relaxation_freq_hz()?;
        let fr_n = self.nitrogen_relaxation_freq_hz()?;
        let f2 = f * f;
        let classical = 1.84e-11 * (1.0 / p_ratio) * t_ratio.sqrt();
        let oxygen_term = 0.01275 * (-2239.1 / temp_k).exp() / (fr_o + f2 / fr_o);
        let nitrogen_term = 0.1068 * (-3352.0 / temp_k).exp() / (fr_n + f2 / fr_n);
        let alpha = NEPER_TO_DB_FACTOR
            * f2
            * (classical + t_ratio.powf(-2.5) * (oxygen_term + nitrogen_term));
        Ok(normalize_zero(alpha.max(0.0)))
    }

    pub fn absorption_loss_db(
        &self,
        freq_hz: f64,
        distance_m: f64,
    ) -> Result<f64, SpatialAttenuationError> {
        let d = require_finite("distance_m", distance_m)?;
        if !(0.0..=MAX_ALLOWED_DISTANCE_M).contains(&d) {
            return Err(SpatialAttenuationError::DistanceOutOfRange {
                value_m: d,
                min_m: 0.0,
                max_m: MAX_ALLOWED_DISTANCE_M,
            });
        }
        Ok(normalize_zero(
            (self.alpha_db_per_meter(freq_hz)? * d).max(0.0),
        ))
    }

    pub fn absorption_gain_linear(
        &self,
        freq_hz: f64,
        distance_m: f64,
    ) -> Result<f64, SpatialAttenuationError> {
        Ok(db_to_amplitude(
            -self.absorption_loss_db(freq_hz, distance_m)?,
        ))
    }

    pub fn band_coefficients(
        &self,
        band_set: FrequencyBandSet,
    ) -> Result<BTreeMap<u32, f64>, SpatialAttenuationError> {
        let mut table = BTreeMap::new();
        for freq in band_set.center_frequencies_hz() {
            table.insert(freq.round() as u32, self.alpha_db_per_meter(*freq)?);
        }
        Ok(table)
    }

    pub fn spectral_tilt_db(&self, distance_m: f64) -> Result<f64, SpatialAttenuationError> {
        Ok(normalize_zero(
            self.absorption_loss_db(8_000.0, distance_m)?
                - self.absorption_loss_db(250.0, distance_m)?,
        ))
    }

    pub fn estimate_lpf_cutoff_hz(
        &self,
        distance_m: f64,
        target_drop_db: f64,
    ) -> Result<f64, SpatialAttenuationError> {
        let d = require_finite("distance_m", distance_m)?;
        let target = require_finite("target_drop_db", target_drop_db)?;
        if !(0.0..=MAX_ALLOWED_DISTANCE_M).contains(&d) {
            return Err(SpatialAttenuationError::DistanceOutOfRange {
                value_m: d,
                min_m: 0.0,
                max_m: MAX_ALLOWED_DISTANCE_M,
            });
        }
        if target <= 0.0 || target > -MIN_GAIN_DB_FLOOR {
            return Err(SpatialAttenuationError::InvalidTargetLossDb { loss_db: target });
        }
        if d <= LINEAR_EPSILON || self.absorption_loss_db(20_000.0, d)? < target {
            return Ok(20_000.0);
        }
        if self.absorption_loss_db(100.0, d)? >= target {
            return Ok(100.0);
        }
        let mut lo = 100.0_f64;
        let mut hi = 20_000.0_f64;
        for _ in 0..32 {
            let mid = (lo * hi).sqrt();
            if self.absorption_loss_db(mid, d)? < target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Ok(normalize_zero((lo * hi).sqrt()))
    }

    pub fn hash_into(&self, hash: &mut u64) {
        fnv1a_update_str(hash, self.preset_kind.code());
        fnv1a_update_f64(hash, self.temperature_c);
        fnv1a_update_f64(hash, self.relative_humidity_pct);
        fnv1a_update_f64(hash, self.pressure_kpa);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProximityEffectSpec {
    pub mode: ProximityCompensationMode,
    pub directivity: MicrophoneDirectivity,
    pub reference_distance_m: f64,
    pub max_effective_distance_m: f64,
    pub compensation_strength: f64,
    pub max_boost_db: f64,
    pub max_cut_db: f64,
    pub hpf_anchor_hz: f64,
    pub phase_safety_enabled: bool,
}

impl ProximityEffectSpec {
    pub fn default_cardioid() -> Self {
        Self {
            mode: ProximityCompensationMode::HybridClamped,
            directivity: MicrophoneDirectivity::Cardioid,
            reference_distance_m: 0.15,
            max_effective_distance_m: 2.5,
            compensation_strength: 0.85,
            max_boost_db: 12.0,
            max_cut_db: -12.0,
            hpf_anchor_hz: 80.0,
            phase_safety_enabled: true,
        }
    }

    pub fn disabled() -> Self {
        Self {
            mode: ProximityCompensationMode::Disabled,
            directivity: MicrophoneDirectivity::Omnidirectional,
            reference_distance_m: 0.20,
            max_effective_distance_m: 2.0,
            compensation_strength: 0.0,
            max_boost_db: 6.0,
            max_cut_db: -6.0,
            hpf_anchor_hz: 80.0,
            phase_safety_enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), SpatialAttenuationError> {
        let ref_d = require_finite("proximity.reference_distance_m", self.reference_distance_m)?;
        let max_d = require_finite(
            "proximity.max_effective_distance_m",
            self.max_effective_distance_m,
        )?;
        let strength = require_finite(
            "proximity.compensation_strength",
            self.compensation_strength,
        )?;
        let max_boost = require_finite("proximity.max_boost_db", self.max_boost_db)?;
        let max_cut = require_finite("proximity.max_cut_db", self.max_cut_db)?;
        let hpf = require_finite("proximity.hpf_anchor_hz", self.hpf_anchor_hz)?;
        if ref_d < MIN_POSITIVE_DISTANCE_M || max_d <= ref_d || max_d > MAX_ALLOWED_DISTANCE_M {
            return Err(SpatialAttenuationError::InvalidProximityDistanceWindow {
                ref_m: ref_d,
                max_m: max_d,
            });
        }
        if !(0.0..=1.0).contains(&strength) {
            return Err(SpatialAttenuationError::InvalidCompensationStrength { value: strength });
        }
        if max_cut >= 0.0 || max_boost <= 0.0 || max_cut < -36.0 || max_boost > 36.0 {
            return Err(SpatialAttenuationError::InvalidProximityGainLimits {
                max_cut_db: max_cut,
                max_boost_db: max_boost,
            });
        }
        if !(MIN_HPF_ANCHOR_HZ..=MAX_HPF_ANCHOR_HZ).contains(&hpf) {
            return Err(SpatialAttenuationError::InvalidHpfAnchor { freq_hz: hpf });
        }
        Ok(())
    }

    pub fn effective_distance_weight(
        &self,
        distance_m: f64,
    ) -> Result<f64, SpatialAttenuationError> {
        self.validate()?;
        let d = require_finite("distance_m", distance_m)?;
        if d <= self.reference_distance_m {
            return Ok(1.0);
        }
        if d >= self.max_effective_distance_m {
            return Ok(0.0);
        }
        let t = (d - self.reference_distance_m)
            / (self.max_effective_distance_m - self.reference_distance_m);
        Ok(normalize_zero(
            (0.5 * (1.0 + (core::f64::consts::PI * t).cos())).clamp(0.0, 1.0),
        ))
    }

    pub fn raw_boost_db(
        &self,
        freq_hz: f64,
        distance_m: f64,
        speed_of_sound_mps: f64,
    ) -> Result<f64, SpatialAttenuationError> {
        self.validate()?;
        let f = require_finite("freq_hz", freq_hz)?;
        let d = require_finite("distance_m", distance_m)?;
        let c = require_finite("speed_of_sound_mps", speed_of_sound_mps)?;
        if !(FREQUENCY_MIN_HZ..=FREQUENCY_MAX_HZ).contains(&f) {
            return Err(SpatialAttenuationError::FrequencyOutOfRange { freq_hz: f });
        }
        if !(0.0..=MAX_ALLOWED_DISTANCE_M).contains(&d) {
            return Err(SpatialAttenuationError::DistanceOutOfRange {
                value_m: d,
                min_m: 0.0,
                max_m: MAX_ALLOWED_DISTANCE_M,
            });
        }
        let p = self.directivity.pressure_gradient_fraction();
        if p <= LINEAR_EPSILON || d >= self.max_effective_distance_m {
            return Ok(0.0);
        }
        let safe_d = d
            .max(self.reference_distance_m * 0.25)
            .max(MIN_POSITIVE_DISTANCE_M);
        let k_d = 2.0 * core::f64::consts::PI * f * safe_d / c.max(200.0);
        let composite_ratio = (1.0 - p) + p * (1.0 + 1.0 / (k_d * k_d)).sqrt();
        let weight = self.effective_distance_weight(d)?;
        Ok(normalize_zero(
            (20.0 * composite_ratio.log10() * weight).clamp(0.0, self.max_boost_db),
        ))
    }

    pub fn compensated_gain_db(
        &self,
        freq_hz: f64,
        distance_m: f64,
        speed_of_sound_mps: f64,
    ) -> Result<f64, SpatialAttenuationError> {
        let raw_boost = self.raw_boost_db(freq_hz, distance_m, speed_of_sound_mps)?;
        let comp = match self.mode {
            ProximityCompensationMode::Disabled => 0.0,
            ProximityCompensationMode::FixedShelf => {
                let weight = self.effective_distance_weight(distance_m)?;
                -self.compensation_strength * self.max_boost_db * 0.5 * weight
                    / (1.0 + (freq_hz / self.hpf_anchor_hz).powi(2))
            }
            ProximityCompensationMode::PhysicalSphericalWave => {
                -raw_boost * self.compensation_strength
            }
            ProximityCompensationMode::HybridClamped => {
                let phase_factor = if self.phase_safety_enabled && freq_hz < 35.0 {
                    0.85
                } else {
                    1.0
                };
                -raw_boost * self.compensation_strength * phase_factor
            }
        };
        Ok(clamp_value(comp, self.max_cut_db, 0.0))
    }

    pub fn recommended_hpf_hz(
        &self,
        distance_m: f64,
        speed_of_sound_mps: f64,
    ) -> Result<f64, SpatialAttenuationError> {
        let weight = self.effective_distance_weight(distance_m)?;
        let boost = self.raw_boost_db(self.hpf_anchor_hz, distance_m, speed_of_sound_mps)?;
        if self.mode == ProximityCompensationMode::Disabled || weight <= LINEAR_EPSILON {
            return Ok(20.0);
        }
        let lift = 1.0 + (boost / 12.0) * self.compensation_strength * weight;
        Ok(clamp_value(self.hpf_anchor_hz * lift * 0.75, 20.0, 260.0))
    }

    pub fn evaluate_bands(
        &self,
        band_set: FrequencyBandSet,
        distance_m: f64,
        speed_of_sound_mps: f64,
    ) -> Result<Vec<ProximityBandPoint>, SpatialAttenuationError> {
        let mut points = Vec::with_capacity(band_set.band_count());
        for freq in band_set.center_frequencies_hz() {
            let raw_boost_db = self.raw_boost_db(*freq, distance_m, speed_of_sound_mps)?;
            let compensation_db =
                self.compensated_gain_db(*freq, distance_m, speed_of_sound_mps)?;
            points.push(ProximityBandPoint {
                freq_hz: *freq,
                raw_boost_db,
                compensation_db,
                residual_db: normalize_zero(raw_boost_db + compensation_db),
                compensation_gain_linear: db_to_amplitude(compensation_db),
            });
        }
        Ok(points)
    }

    pub fn hash_into(&self, hash: &mut u64) {
        fnv1a_update_str(hash, self.mode.code());
        fnv1a_update_str(hash, self.directivity.code());
        fnv1a_update_f64(hash, self.reference_distance_m);
        fnv1a_update_f64(hash, self.max_effective_distance_m);
        fnv1a_update_f64(hash, self.compensation_strength);
        fnv1a_update_f64(hash, self.max_boost_db);
        fnv1a_update_f64(hash, self.max_cut_db);
        fnv1a_update_f64(hash, self.hpf_anchor_hz);
        fnv1a_update_bytes(hash, &[u8::from(self.phase_safety_enabled)]);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReverbSendRatioSpec {
    pub balance_law: ReverbBalanceLaw,
    pub room_volume_m3: f64,
    pub rt60_sec: f64,
    pub directivity_q: f64,
    pub explicit_critical_distance_m: Option<f64>,
    pub early_reflection_ratio: f64,
    pub max_wet_send_db: f64,
    pub min_dry_gain_db: f64,
    pub pre_delay_base_ms: f64,
    pub distance_depth_exponent: f64,
}

impl ReverbSendRatioSpec {
    pub fn studio_control_room() -> Self {
        Self {
            balance_law: ReverbBalanceLaw::EnergyConserving,
            room_volume_m3: 180.0,
            rt60_sec: 0.35,
            directivity_q: 2.0,
            explicit_critical_distance_m: None,
            early_reflection_ratio: 0.45,
            max_wet_send_db: 0.0,
            min_dry_gain_db: -36.0,
            pre_delay_base_ms: 8.0,
            distance_depth_exponent: 1.0,
        }
    }

    pub fn concert_hall() -> Self {
        Self {
            balance_law: ReverbBalanceLaw::EqualPower,
            room_volume_m3: 16_000.0,
            rt60_sec: 2.0,
            directivity_q: 1.5,
            explicit_critical_distance_m: None,
            early_reflection_ratio: 0.30,
            max_wet_send_db: 3.0,
            min_dry_gain_db: -42.0,
            pre_delay_base_ms: 22.0,
            distance_depth_exponent: 1.15,
        }
    }

    pub fn outdoor_open_air() -> Self {
        Self {
            balance_law: ReverbBalanceLaw::PerceptualDrr,
            room_volume_m3: 250_000.0,
            rt60_sec: 0.45,
            directivity_q: 1.0,
            explicit_critical_distance_m: Some(25.0),
            early_reflection_ratio: 0.70,
            max_wet_send_db: -12.0,
            min_dry_gain_db: -48.0,
            pre_delay_base_ms: 35.0,
            distance_depth_exponent: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), SpatialAttenuationError> {
        let vol = require_finite("room_volume_m3", self.room_volume_m3)?;
        let rt60 = require_finite("rt60_sec", self.rt60_sec)?;
        let q = require_finite("directivity_q", self.directivity_q)?;
        let early = require_finite("early_reflection_ratio", self.early_reflection_ratio)?;
        let max_wet = require_finite("max_wet_send_db", self.max_wet_send_db)?;
        let min_dry = require_finite("min_dry_gain_db", self.min_dry_gain_db)?;
        let pre_delay = require_finite("pre_delay_base_ms", self.pre_delay_base_ms)?;
        let depth_exp = require_finite("distance_depth_exponent", self.distance_depth_exponent)?;
        if !(MIN_ROOM_VOLUME_M3..=MAX_ROOM_VOLUME_M3).contains(&vol) {
            return Err(SpatialAttenuationError::InvalidRoomVolume { volume_m3: vol });
        }
        if !(MIN_RT60_SEC..=MAX_RT60_SEC).contains(&rt60) {
            return Err(SpatialAttenuationError::InvalidRt60 { rt60_sec: rt60 });
        }
        if !(MIN_DIRECTIVITY_Q..=MAX_DIRECTIVITY_Q).contains(&q) {
            return Err(SpatialAttenuationError::InvalidDirectivityQ { value: q });
        }
        if let Some(override_dc) = self.explicit_critical_distance_m {
            let dc = require_finite("explicit_critical_distance_m", override_dc)?;
            if !(MIN_POSITIVE_DISTANCE_M..=MAX_ALLOWED_DISTANCE_M).contains(&dc) {
                return Err(SpatialAttenuationError::InvalidCriticalDistanceOverride {
                    value_m: dc,
                });
            }
        }
        if !(0.0..=1.0).contains(&early) {
            return Err(SpatialAttenuationError::InvalidEarlyReflectionRatio { value: early });
        }
        if min_dry < MIN_GAIN_DB_FLOOR || min_dry >= 0.0 || max_wet < -60.0 || max_wet > 12.0 {
            return Err(SpatialAttenuationError::InvalidReverbGainBounds {
                min_dry_db: min_dry,
                max_wet_db: max_wet,
            });
        }
        if !(0.0..=250.0).contains(&pre_delay) {
            return Err(SpatialAttenuationError::InvalidPreDelayBase {
                pre_delay_ms: pre_delay,
            });
        }
        if !(0.25..=4.0).contains(&depth_exp) {
            return Err(SpatialAttenuationError::InvalidDepthExponent {
                exponent: depth_exp,
            });
        }
        Ok(())
    }

    pub fn critical_distance_m(&self) -> Result<f64, SpatialAttenuationError> {
        self.validate()?;
        if let Some(dc) = self.explicit_critical_distance_m {
            return Ok(normalize_zero(dc));
        }
        let dc = SABINE_CRITICAL_DISTANCE_FACTOR
            * (self.directivity_q * self.room_volume_m3 / self.rt60_sec).sqrt();
        Ok(clamp_value(
            dc,
            MIN_POSITIVE_DISTANCE_M,
            MAX_ALLOWED_DISTANCE_M,
        ))
    }

    pub fn evaluate_ratio(
        &self,
        distance_m: f64,
        speed_of_sound_mps: f64,
    ) -> Result<ReverbSendEvaluation, SpatialAttenuationError> {
        let dc = self.critical_distance_m()?;
        let d = require_finite("distance_m", distance_m)?;
        let c = require_finite("speed_of_sound_mps", speed_of_sound_mps)?;
        if !(0.0..=MAX_ALLOWED_DISTANCE_M).contains(&d) {
            return Err(SpatialAttenuationError::DistanceOutOfRange {
                value_m: d,
                min_m: 0.0,
                max_m: MAX_ALLOWED_DISTANCE_M,
            });
        }
        let ratio = d.max(MIN_POSITIVE_DISTANCE_M) / dc;
        let drr_db = power_ratio_to_db(1.0 / (ratio * ratio));
        let depth_norm = ratio.powf(self.distance_depth_exponent)
            / (1.0 + ratio.powf(self.distance_depth_exponent));
        let (raw_dry, raw_wet) = match self.balance_law {
            ReverbBalanceLaw::EnergyConserving => {
                let dry_e = 1.0 / (1.0 + ratio * ratio);
                (dry_e.sqrt(), (1.0 - dry_e).sqrt())
            }
            ReverbBalanceLaw::EqualPower => {
                let angle = depth_norm * core::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            ReverbBalanceLaw::LinearCrossfade => (1.0 - depth_norm, depth_norm),
            ReverbBalanceLaw::PerceptualDrr => {
                let angle = ((12.0 - drr_db) / 24.0).clamp(0.0, 1.0) * core::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
        };
        let dry_gain_linear = clamp_value(raw_dry, db_to_amplitude(self.min_dry_gain_db), 1.0);
        let wet_gain_linear = clamp_value(raw_wet, 0.0, db_to_amplitude(self.max_wet_send_db));
        let early_send_linear = normalize_zero(wet_gain_linear * self.early_reflection_ratio);
        let late_send_linear =
            normalize_zero(wet_gain_linear * (1.0 - self.early_reflection_ratio));
        let wet_dry_ratio = if dry_gain_linear <= LINEAR_EPSILON {
            100.0
        } else {
            normalize_zero(wet_gain_linear / dry_gain_linear)
        };
        let energy_sum =
            normalize_zero(dry_gain_linear * dry_gain_linear + wet_gain_linear * wet_gain_linear);
        let pre_delay_ms = normalize_zero(
            (self.pre_delay_base_ms - (d.max(MIN_POSITIVE_DISTANCE_M) / c.max(200.0)) * 250.0)
                .clamp(0.0, 250.0),
        );
        Ok(ReverbSendEvaluation {
            critical_distance_m: dc,
            drr_db,
            dry_gain_linear,
            dry_gain_db: amplitude_to_db(dry_gain_linear),
            wet_gain_linear,
            wet_gain_db: amplitude_to_db(wet_gain_linear),
            early_send_linear,
            late_send_linear,
            wet_dry_ratio,
            energy_sum,
            pre_delay_ms,
            zone_kind: classify_zone(d, dc, 1.0, MAX_ALLOWED_DISTANCE_M),
        })
    }

    pub fn hash_into(&self, hash: &mut u64) {
        fnv1a_update_str(hash, self.balance_law.code());
        fnv1a_update_f64(hash, self.room_volume_m3);
        fnv1a_update_f64(hash, self.rt60_sec);
        fnv1a_update_f64(hash, self.directivity_q);
        match self.explicit_critical_distance_m {
            Some(dc) => {
                fnv1a_update_bytes(hash, &[1]);
                fnv1a_update_f64(hash, dc);
            }
            None => fnv1a_update_bytes(hash, &[0]),
        }
        fnv1a_update_f64(hash, self.early_reflection_ratio);
        fnv1a_update_f64(hash, self.max_wet_send_db);
        fnv1a_update_f64(hash, self.min_dry_gain_db);
        fnv1a_update_f64(hash, self.pre_delay_base_ms);
        fnv1a_update_f64(hash, self.distance_depth_exponent);
    }
}

fn classify_zone(
    distance_m: f64,
    critical_distance_m: f64,
    ref_distance_m: f64,
    max_distance_m: f64,
) -> SpatialZoneKind {
    if distance_m >= max_distance_m {
        SpatialZoneKind::CutoffZone
    } else if distance_m < ref_distance_m * 0.65 {
        SpatialZoneKind::NearField
    } else if distance_m <= ref_distance_m * 1.35 {
        SpatialZoneKind::ReferenceZone
    } else if distance_m < critical_distance_m * 0.7 {
        SpatialZoneKind::MidField
    } else if distance_m <= critical_distance_m * 1.5 {
        SpatialZoneKind::ReverberantTransition
    } else {
        SpatialZoneKind::FarField
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandAttenuationPoint {
    pub freq_hz: f64,
    pub alpha_db_per_meter: f64,
    pub air_loss_db: f64,
    pub air_gain_linear: f64,
    pub combined_gain_db: f64,
    pub combined_gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProximityBandPoint {
    pub freq_hz: f64,
    pub raw_boost_db: f64,
    pub compensation_db: f64,
    pub residual_db: f64,
    pub compensation_gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReverbSendEvaluation {
    pub critical_distance_m: f64,
    pub drr_db: f64,
    pub dry_gain_linear: f64,
    pub dry_gain_db: f64,
    pub wet_gain_linear: f64,
    pub wet_gain_db: f64,
    pub early_send_linear: f64,
    pub late_send_linear: f64,
    pub wet_dry_ratio: f64,
    pub energy_sum: f64,
    pub pre_delay_ms: f64,
    pub zone_kind: SpatialZoneKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AttenuationEvaluation {
    pub distance_m: f64,
    pub speed_of_sound_mps: f64,
    pub distance_gain_linear: f64,
    pub distance_gain_db: f64,
    pub spectral_tilt_db: f64,
    pub recommended_lpf_cutoff_hz: f64,
    pub recommended_hpf_cutoff_hz: f64,
    pub band_points: Vec<BandAttenuationPoint>,
    pub proximity_points: Vec<ProximityBandPoint>,
    pub reverb_send: ReverbSendEvaluation,
    pub zone_kind: SpatialZoneKind,
}

impl AttenuationEvaluation {
    pub fn maximum_air_loss_db(&self) -> f64 {
        self.band_points
            .iter()
            .map(|p| p.air_loss_db)
            .fold(0.0_f64, f64::max)
    }

    pub fn minimum_combined_gain_db(&self) -> f64 {
        self.band_points
            .iter()
            .map(|p| p.combined_gain_db)
            .fold(MAX_GAIN_DB_CEIL, f64::min)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeterministicFingerprint {
    pub version: u32,
    pub fnv1a_64: u64,
    pub hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialAttenuationSpec {
    pub profile_id: String,
    pub label_zh: String,
    pub distance_curve: DistanceCurveSpec,
    pub atmosphere: AtmosphereCondition,
    pub proximity: ProximityEffectSpec,
    pub reverb_send: ReverbSendRatioSpec,
    pub band_set: FrequencyBandSet,
}

impl SpatialAttenuationSpec {
    pub fn standard_studio() -> Self {
        Self {
            profile_id: "studio_standard_v1".to_string(),
            label_zh: "录音棚标准参考空间".to_string(),
            distance_curve: DistanceCurveSpec::default_inverse_square(),
            atmosphere: AtmosphereCondition::from_preset(AtmosphericPresetKind::StudioDryRoom),
            proximity: ProximityEffectSpec::default_cardioid(),
            reverb_send: ReverbSendRatioSpec::studio_control_room(),
            band_set: FrequencyBandSet::Octave10,
        }
    }

    pub fn concert_hall_reference() -> Self {
        Self {
            profile_id: "concert_hall_v1".to_string(),
            label_zh: "音乐厅物理声场规范".to_string(),
            distance_curve: DistanceCurveSpec {
                reference_distance_m: 1.5,
                max_distance_m: 80.0,
                clamp_mode: DistanceClampMode::SoftKnee,
                ..DistanceCurveSpec::default_inverse_square()
            },
            atmosphere: AtmosphereCondition::from_preset(AtmosphericPresetKind::WarmConcertHall),
            proximity: ProximityEffectSpec::disabled(),
            reverb_send: ReverbSendRatioSpec::concert_hall(),
            band_set: FrequencyBandSet::Octave10,
        }
    }

    pub fn outdoor_arid_desert() -> Self {
        Self {
            profile_id: "outdoor_arid_desert_v1".to_string(),
            label_zh: "干旱荒漠远场衰减".to_string(),
            distance_curve: DistanceCurveSpec {
                max_distance_m: 500.0,
                min_gain_db: -84.0,
                cutoff_policy: CutoffPolicy::ContinueFloor,
                ..DistanceCurveSpec::default_inverse_square()
            },
            atmosphere: AtmosphereCondition::from_preset(AtmosphericPresetKind::AridDesert),
            proximity: ProximityEffectSpec::disabled(),
            reverb_send: ReverbSendRatioSpec::outdoor_open_air(),
            band_set: FrequencyBandSet::ThirdOctave27,
        }
    }

    pub fn preset_catalog() -> BTreeMap<String, Self> {
        let mut catalog = BTreeMap::new();
        for preset in [
            Self::standard_studio(),
            Self::concert_hall_reference(),
            Self::outdoor_arid_desert(),
        ] {
            catalog.insert(preset.profile_id.clone(), preset);
        }
        catalog
    }

    pub fn from_preset_id(preset_id: &str) -> Result<Self, SpatialAttenuationError> {
        Self::preset_catalog().remove(preset_id).ok_or_else(|| {
            SpatialAttenuationError::PresetNotFound {
                preset_id: preset_id.to_string(),
            }
        })
    }

    pub fn validate(&self) -> Result<(), SpatialAttenuationError> {
        if self.profile_id.trim().is_empty() {
            return Err(SpatialAttenuationError::EmptyProfileId);
        }
        if self.label_zh.trim().is_empty() {
            return Err(SpatialAttenuationError::EmptyProfileLabel);
        }
        self.distance_curve.validate()?;
        self.atmosphere.validate()?;
        self.proximity.validate()?;
        self.reverb_send.validate()?;
        Ok(())
    }

    pub fn evaluate_at_distance(
        &self,
        distance_m: f64,
    ) -> Result<AttenuationEvaluation, SpatialAttenuationError> {
        self.validate()?;
        let d = require_finite("distance_m", distance_m)?;
        if !(0.0..=MAX_ALLOWED_DISTANCE_M).contains(&d) {
            return Err(SpatialAttenuationError::DistanceOutOfRange {
                value_m: d,
                min_m: 0.0,
                max_m: MAX_ALLOWED_DISTANCE_M,
            });
        }
        let speed_mps = self.atmosphere.speed_of_sound_mps()?;
        let distance_gain_linear = self.distance_curve.evaluate_gain_linear(d)?;
        let freqs = self.band_set.center_frequencies_hz();
        let mut band_points = Vec::with_capacity(freqs.len());
        for freq in freqs {
            let alpha = self.atmosphere.alpha_db_per_meter(*freq)?;
            let air_loss_db = normalize_zero((alpha * d).max(0.0));
            let air_gain_linear = db_to_amplitude(-air_loss_db);
            let combined_gain_linear = normalize_zero(distance_gain_linear * air_gain_linear);
            band_points.push(BandAttenuationPoint {
                freq_hz: *freq,
                alpha_db_per_meter: alpha,
                air_loss_db,
                air_gain_linear,
                combined_gain_db: amplitude_to_db(combined_gain_linear),
                combined_gain_linear,
            });
        }
        let proximity_points = self.proximity.evaluate_bands(self.band_set, d, speed_mps)?;
        let mut reverb_send = self.reverb_send.evaluate_ratio(d, speed_mps)?;
        let zone_kind = classify_zone(
            d,
            reverb_send.critical_distance_m,
            self.distance_curve.reference_distance_m,
            self.distance_curve.max_distance_m,
        );
        reverb_send.zone_kind = zone_kind;
        Ok(AttenuationEvaluation {
            distance_m: d,
            speed_of_sound_mps: speed_mps,
            distance_gain_linear,
            distance_gain_db: amplitude_to_db(distance_gain_linear),
            spectral_tilt_db: self.atmosphere.spectral_tilt_db(d)?,
            recommended_lpf_cutoff_hz: self.atmosphere.estimate_lpf_cutoff_hz(d, 3.0)?,
            recommended_hpf_cutoff_hz: self.proximity.recommended_hpf_hz(d, speed_mps)?,
            band_points,
            proximity_points,
            reverb_send,
            zone_kind,
        })
    }

    pub fn compute_fingerprint(&self) -> DeterministicFingerprint {
        let mut hash = FNV1A_OFFSET_BASIS_64;
        fnv1a_update_bytes(&mut hash, &DEFAULT_SPEC_VERSION.to_le_bytes());
        fnv1a_update_str(&mut hash, &self.profile_id);
        fnv1a_update_str(&mut hash, &self.label_zh);
        fnv1a_update_str(&mut hash, self.band_set.code());
        self.distance_curve.hash_into(&mut hash);
        self.atmosphere.hash_into(&mut hash);
        self.proximity.hash_into(&mut hash);
        self.reverb_send.hash_into(&mut hash);
        DeterministicFingerprint {
            version: DEFAULT_SPEC_VERSION,
            fnv1a_64: hash,
            hex: format!("{hash:016x}"),
        }
    }
}

#[cfg(test)]
mod tests;
