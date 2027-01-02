use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;
const MIN_HEAD_RADIUS_M: f64 = 0.05;
const MAX_HEAD_RADIUS_M: f64 = 0.14;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 300.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 380.0;
const DEFAULT_EAR_ANGLE_OFFSET_DEG: f64 = 90.0;
const MIN_EAR_ANGLE_OFFSET_DEG: f64 = 75.0;
const MAX_EAR_ANGLE_OFFSET_DEG: f64 = 115.0;
const DEFAULT_REFERENCE_DISTANCE_M: f64 = 1.5;
const DEFAULT_NEARFIELD_THRESHOLD_M: f64 = 1.0;
const DEFAULT_MIN_SAFE_CLEARANCE_M: f64 = 0.02;
const DEFAULT_MAX_PROXIMITY_BOOST_DB: f64 = 12.0;
const DEFAULT_ALPHA_MIN: f64 = 0.1;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48000.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const DEFAULT_AIR_ABSORPTION_DB_PER_M: f64 = 0.08;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const EPSILON: f64 = 1e-12;
const MIN_LINEAR_GAIN: f64 = 1e-6;
const DEFAULT_LOW_SHELF_HZ: f64 = 320.0;
const DEFAULT_AIR_LP_MIN_HZ: f64 = 4500.0;
const DEFAULT_AIR_LP_MAX_HZ: f64 = 18000.0;

#[derive(Debug, Clone, PartialEq)]
pub enum NearFieldError {
    InvalidSampleRate { value: f64 },
    InvalidHeadRadius { value: f64 },
    InvalidSpeedOfSound { value: f64 },
    InvalidEarAngleOffset { value: f64 },
    InvalidReferenceDistance { value: f64 },
    InvalidNearFieldThreshold { value: f64 },
    InvalidSafeClearance { value: f64 },
    InvalidMaxBoostDb { value: f64 },
    InvalidAlphaMin { value: f64 },
    InvalidAirAbsorption { value: f64 },
    InvalidSourceDistance { value: f64, min_allowed: f64 },
    InvalidAzimuth { value: f64 },
    InvalidElevation { value: f64 },
    InvalidFrequency { value: f64, sample_rate_hz: f64 },
    InvalidSourceId { id: String },
    DuplicateSourceId { id: String },
    SourceNotFound { id: String },
    InvalidBufferLength { left_len: usize, right_len: usize },
    NonFiniteSample { sample_index: usize },
    InvalidSmoothingFactor { value: f64 },
    InvalidTemperature { value: f64 },
    InvalidHumidity { value: f64 },
    InvalidShelfFrequency { value: f64 },
    SceneCapacityExceeded { limit: usize },
}

impl NearFieldError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate { .. } => "无效采样率",
            Self::InvalidHeadRadius { .. } => "无效头半径",
            Self::InvalidSpeedOfSound { .. } => "无效声速",
            Self::InvalidEarAngleOffset { .. } => "无效耳位偏移角",
            Self::InvalidReferenceDistance { .. } => "无效参考距离",
            Self::InvalidNearFieldThreshold { .. } => "无效近场阈值",
            Self::InvalidSafeClearance { .. } => "无效安全净距",
            Self::InvalidMaxBoostDb { .. } => "无效最大增益上限",
            Self::InvalidAlphaMin { .. } => "无效最小阴影系数",
            Self::InvalidAirAbsorption { .. } => "无效空气吸收系数",
            Self::InvalidSourceDistance { .. } => "无效声源距离",
            Self::InvalidAzimuth { .. } => "无效方位角",
            Self::InvalidElevation { .. } => "无效仰角",
            Self::InvalidFrequency { .. } => "无效频率",
            Self::InvalidSourceId { .. } => "无效声源标识",
            Self::DuplicateSourceId { .. } => "重复声源标识",
            Self::SourceNotFound { .. } => "未找到声源",
            Self::InvalidBufferLength { .. } => "缓冲区长度不一致",
            Self::NonFiniteSample { .. } => "非有限采样值",
            Self::InvalidSmoothingFactor { .. } => "无效平滑系数",
            Self::InvalidTemperature { .. } => "无效环境温度",
            Self::InvalidHumidity { .. } => "无效相对湿度",
            Self::InvalidShelfFrequency { .. } => "无效低架频率",
            Self::SceneCapacityExceeded { .. } => "场景声源数量超限",
        }
    }
}

impl fmt::Display for NearFieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率 {value:.2} Hz 超出有效范围 [{MIN_SAMPLE_RATE_HZ:.0}, {MAX_SAMPLE_RATE_HZ:.0}]"
                )
            }
            Self::InvalidHeadRadius { value } => {
                write!(
                    f,
                    "球头模型半径 {value:.4} m 超出有效范围 [{MIN_HEAD_RADIUS_M:.2}, {MAX_HEAD_RADIUS_M:.2}]"
                )
            }
            Self::InvalidSpeedOfSound { value } => {
                write!(
                    f,
                    "声速 {value:.2} m/s 超出有效范围 [{MIN_SPEED_OF_SOUND_MPS:.0}, {MAX_SPEED_OF_SOUND_MPS:.0}]"
                )
            }
            Self::InvalidEarAngleOffset { value } => {
                write!(
                    f,
                    "耳位偏移角 {value:.2}° 超出有效范围 [{MIN_EAR_ANGLE_OFFSET_DEG:.0}, {MAX_EAR_ANGLE_OFFSET_DEG:.0}]"
                )
            }
            Self::InvalidReferenceDistance { value } => {
                write!(
                    f,
                    "远场参考距离 {value:.3} m 必须为有限值且大于近场安全下界"
                )
            }
            Self::InvalidNearFieldThreshold { value } => {
                write!(f, "近场判定阈值 {value:.3} m 必须为有限值且大于头半径")
            }
            Self::InvalidSafeClearance { value } => {
                write!(
                    f,
                    "最小安全净距 {value:.4} m 必须为有限值且处于 (0, 0.5] 区间"
                )
            }
            Self::InvalidMaxBoostDb { value } => {
                write!(
                    f,
                    "最大邻近增益上限 {value:.2} dB 必须为有限值且处于 [0, 24] 区间"
                )
            }
            Self::InvalidAlphaMin { value } => {
                write!(
                    f,
                    "最小头影系数 {value:.4} 必须为有限值且处于 [0.02, 1.0] 区间"
                )
            }
            Self::InvalidAirAbsorption { value } => {
                write!(
                    f,
                    "空气吸收系数 {value:.4} dB/m 必须为有限值且处于 [0, 5] 区间"
                )
            }
            Self::InvalidSourceDistance { value, min_allowed } => {
                write!(
                    f,
                    "声源距离 {value:.4} m 非法，必须为有限值且不小于 {min_allowed:.4} m"
                )
            }
            Self::InvalidAzimuth { value } => {
                write!(
                    f,
                    "方位角 {value:.2}° 非法，必须为有限值且处于 [-180, 180] 区间"
                )
            }
            Self::InvalidElevation { value } => {
                write!(
                    f,
                    "仰角 {value:.2}° 非法，必须为有限值且处于 [-90, 90] 区间"
                )
            }
            Self::InvalidFrequency {
                value,
                sample_rate_hz,
            } => {
                write!(
                    f,
                    "测试频率 {value:.2} Hz 超出有效区间 (0, {:.2})",
                    sample_rate_hz * 0.5
                )
            }
            Self::InvalidSourceId { id } => {
                write!(
                    f,
                    "声源标识 \"{id}\" 非法，不能为空且不得包含控制字符或首尾空白"
                )
            }
            Self::DuplicateSourceId { id } => {
                write!(f, "声源标识 \"{id}\" 已存在，请勿重复注册")
            }
            Self::SourceNotFound { id } => {
                write!(f, "未找到标识为 \"{id}\" 的近场声源")
            }
            Self::InvalidBufferLength {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "左右声道输出缓冲区长度不一致：左 {left_len}，右 {right_len}"
                )
            }
            Self::NonFiniteSample { sample_index } => {
                write!(
                    f,
                    "第 {sample_index} 个输入采样点为非有限数值（NaN 或 Inf）"
                )
            }
            Self::InvalidSmoothingFactor { value } => {
                write!(
                    f,
                    "参数平滑系数 {value:.5} 非法，必须为有限值且处于 (0, 1] 区间"
                )
            }
            Self::InvalidTemperature { value } => {
                write!(f, "环境温度 {value:.2} °C 超出有效区间 [-20, 55]")
            }
            Self::InvalidHumidity { value } => {
                write!(f, "相对湿度 {value:.2}% 超出有效区间 [5, 100]")
            }
            Self::InvalidShelfFrequency { value } => {
                write!(
                    f,
                    "低架邻近滤波中心频率 {value:.2} Hz 超出有效区间 [40, 2000]"
                )
            }
            Self::SceneCapacityExceeded { limit } => {
                write!(f, "场景声源数量已达上限 {limit}，无法继续添加")
            }
        }
    }
}

impl std::error::Error for NearFieldError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProximityFilterMode {
    Disabled,
    HeadShadowOnly,
    NearFieldFull,
    BroadcastIntimate,
    HeadphoneExternalization,
}

impl ProximityFilterMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disabled => "直通禁用",
            Self::HeadShadowOnly => "仅头影滤波",
            Self::NearFieldFull => "完整近场邻近效应",
            Self::BroadcastIntimate => "广播近讲增强",
            Self::HeadphoneExternalization => "耳机外化监听",
        }
    }

    pub fn tag(self) -> u8 {
        match self {
            Self::Disabled => 0,
            Self::HeadShadowOnly => 1,
            Self::NearFieldFull => 2,
            Self::BroadcastIntimate => 3,
            Self::HeadphoneExternalization => 4,
        }
    }

    pub fn proximity_scale(self) -> f64 {
        match self {
            Self::Disabled => 0.0,
            Self::HeadShadowOnly => 0.0,
            Self::NearFieldFull => 1.0,
            Self::BroadcastIntimate => 1.25,
            Self::HeadphoneExternalization => 0.85,
        }
    }

    pub fn itd_scale(self) -> f64 {
        match self {
            Self::Disabled => 0.0,
            Self::HeadShadowOnly => 1.0,
            Self::NearFieldFull => 1.0,
            Self::BroadcastIntimate => 0.9,
            Self::HeadphoneExternalization => 1.15,
        }
    }

    pub fn head_shadow_strength(self) -> f64 {
        match self {
            Self::Disabled => 0.0,
            Self::HeadShadowOnly => 1.0,
            Self::NearFieldFull => 1.0,
            Self::BroadcastIntimate => 0.75,
            Self::HeadphoneExternalization => 1.1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistanceClampPolicy {
    StrictReject,
    ClampToSafeSphere,
}

impl DistanceClampPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StrictReject => "严格拒绝过近声源",
            Self::ClampToSafeSphere => "钳制至安全球面",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarSide {
    Left,
    Right,
}

impl EarSide {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左耳",
            Self::Right => "右耳",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadModelConfig {
    pub sample_rate_hz: f64,
    pub head_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub ear_angle_offset_deg: f64,
    pub reference_distance_m: f64,
    pub nearfield_threshold_m: f64,
    pub min_safe_clearance_m: f64,
    pub max_proximity_boost_db: f64,
    pub alpha_min: f64,
    pub air_absorption_db_per_m: f64,
    pub low_shelf_freq_hz: f64,
    pub clamp_policy: DistanceClampPolicy,
    pub mode: ProximityFilterMode,
}

impl Default for HeadModelConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            head_radius_m: DEFAULT_HEAD_RADIUS_M,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            ear_angle_offset_deg: DEFAULT_EAR_ANGLE_OFFSET_DEG,
            reference_distance_m: DEFAULT_REFERENCE_DISTANCE_M,
            nearfield_threshold_m: DEFAULT_NEARFIELD_THRESHOLD_M,
            min_safe_clearance_m: DEFAULT_MIN_SAFE_CLEARANCE_M,
            max_proximity_boost_db: DEFAULT_MAX_PROXIMITY_BOOST_DB,
            alpha_min: DEFAULT_ALPHA_MIN,
            air_absorption_db_per_m: DEFAULT_AIR_ABSORPTION_DB_PER_M,
            low_shelf_freq_hz: DEFAULT_LOW_SHELF_HZ,
            clamp_policy: DistanceClampPolicy::ClampToSafeSphere,
            mode: ProximityFilterMode::NearFieldFull,
        }
    }
}

impl HeadModelConfig {
    pub fn min_safe_distance_m(&self) -> f64 {
        self.head_radius_m + self.min_safe_clearance_m
    }

    pub fn characteristic_freq_hz(&self) -> f64 {
        self.speed_of_sound_mps / (2.0 * PI * self.head_radius_m)
    }

    pub fn with_environment(
        mut self,
        temperature_c: f64,
        relative_humidity_pct: f64,
    ) -> Result<Self, NearFieldError> {
        if !temperature_c.is_finite() || !(-20.0..=55.0).contains(&temperature_c) {
            return Err(NearFieldError::InvalidTemperature {
                value: temperature_c,
            });
        }
        if !relative_humidity_pct.is_finite() || !(5.0..=100.0).contains(&relative_humidity_pct) {
            return Err(NearFieldError::InvalidHumidity {
                value: relative_humidity_pct,
            });
        }
        let c = 331.3 + 0.606 * temperature_c + 0.0124 * relative_humidity_pct;
        self.speed_of_sound_mps = c.clamp(MIN_SPEED_OF_SOUND_MPS, MAX_SPEED_OF_SOUND_MPS);
        let dry_penalty = (100.0 - relative_humidity_pct) / 100.0;
        self.air_absorption_db_per_m = (0.04 + 0.14 * dry_penalty).clamp(0.01, 2.0);
        self.validate()?;
        Ok(self)
    }

    pub fn validate(&self) -> Result<(), NearFieldError> {
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(NearFieldError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.head_radius_m.is_finite()
            || !(MIN_HEAD_RADIUS_M..=MAX_HEAD_RADIUS_M).contains(&self.head_radius_m)
        {
            return Err(NearFieldError::InvalidHeadRadius {
                value: self.head_radius_m,
            });
        }
        if !self.speed_of_sound_mps.is_finite()
            || !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&self.speed_of_sound_mps)
        {
            return Err(NearFieldError::InvalidSpeedOfSound {
                value: self.speed_of_sound_mps,
            });
        }
        if !self.ear_angle_offset_deg.is_finite()
            || !(MIN_EAR_ANGLE_OFFSET_DEG..=MAX_EAR_ANGLE_OFFSET_DEG)
                .contains(&self.ear_angle_offset_deg)
        {
            return Err(NearFieldError::InvalidEarAngleOffset {
                value: self.ear_angle_offset_deg,
            });
        }
        if !self.min_safe_clearance_m.is_finite()
            || self.min_safe_clearance_m <= 0.0
            || self.min_safe_clearance_m > 0.5
        {
            return Err(NearFieldError::InvalidSafeClearance {
                value: self.min_safe_clearance_m,
            });
        }
        if !self.reference_distance_m.is_finite()
            || self.reference_distance_m <= self.min_safe_distance_m()
        {
            return Err(NearFieldError::InvalidReferenceDistance {
                value: self.reference_distance_m,
            });
        }
        if !self.nearfield_threshold_m.is_finite()
            || self.nearfield_threshold_m <= self.head_radius_m
        {
            return Err(NearFieldError::InvalidNearFieldThreshold {
                value: self.nearfield_threshold_m,
            });
        }
        if !self.max_proximity_boost_db.is_finite()
            || !(0.0..=24.0).contains(&self.max_proximity_boost_db)
        {
            return Err(NearFieldError::InvalidMaxBoostDb {
                value: self.max_proximity_boost_db,
            });
        }
        if !self.alpha_min.is_finite() || !(0.02..=1.0).contains(&self.alpha_min) {
            return Err(NearFieldError::InvalidAlphaMin {
                value: self.alpha_min,
            });
        }
        if !self.air_absorption_db_per_m.is_finite()
            || !(0.0..=5.0).contains(&self.air_absorption_db_per_m)
        {
            return Err(NearFieldError::InvalidAirAbsorption {
                value: self.air_absorption_db_per_m,
            });
        }
        if !self.low_shelf_freq_hz.is_finite() || !(40.0..=2000.0).contains(&self.low_shelf_freq_hz)
        {
            return Err(NearFieldError::InvalidShelfFrequency {
                value: self.low_shelf_freq_hz,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourcePose {
    pub distance_m: f64,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SourcePose {
    pub fn new(distance_m: f64, azimuth_deg: f64, elevation_deg: f64) -> Self {
        Self {
            distance_m,
            azimuth_deg,
            elevation_deg,
        }
    }

    pub fn validate(&self, config: &HeadModelConfig) -> Result<f64, NearFieldError> {
        if !self.azimuth_deg.is_finite() || !(-180.0..=180.0).contains(&self.azimuth_deg) {
            return Err(NearFieldError::InvalidAzimuth {
                value: self.azimuth_deg,
            });
        }
        if !self.elevation_deg.is_finite() || !(-90.0..=90.0).contains(&self.elevation_deg) {
            return Err(NearFieldError::InvalidElevation {
                value: self.elevation_deg,
            });
        }
        let min_safe = config.min_safe_distance_m();
        if !self.distance_m.is_finite() || self.distance_m <= 0.0 {
            return Err(NearFieldError::InvalidSourceDistance {
                value: self.distance_m,
                min_allowed: min_safe,
            });
        }
        if self.distance_m < min_safe {
            match config.clamp_policy {
                DistanceClampPolicy::StrictReject => {
                    return Err(NearFieldError::InvalidSourceDistance {
                        value: self.distance_m,
                        min_allowed: min_safe,
                    });
                }
                DistanceClampPolicy::ClampToSafeSphere => return Ok(min_safe),
            }
        }
        Ok(self.distance_m)
    }

    pub fn to_cartesian(&self, distance_m: f64) -> [f64; 3] {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        let x = distance_m * cos_el * az.sin();
        let y = distance_m * cos_el * az.cos();
        let z = distance_m * el.sin();
        [x, y, z]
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

    pub fn is_finite(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
    }

    pub fn is_stable(&self) -> bool {
        if !self.is_finite() {
            return false;
        }
        if self.a2.abs() >= 1.0 - 1e-9 {
            return false;
        }
        self.a1.abs() < 1.0 + self.a2 + 1e-9
    }

    pub fn eval_complex(&self, omega: f64) -> (f64, f64) {
        let c1 = omega.cos();
        let s1 = -omega.sin();
        let c2 = (2.0 * omega).cos();
        let s2 = -(2.0 * omega).sin();

        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = self.b1 * s1 + self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = self.a1 * s1 + self.a2 * s2;

        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= EPSILON {
            return (1.0, 0.0);
        }
        let re = (num_re * den_re + num_im * den_im) / den_mag_sq;
        let im = (num_im * den_re - num_re * den_im) / den_mag_sq;
        (re, im)
    }

    pub fn magnitude_db(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let (re, im) = self.eval_complex(omega);
        let mag = (re * re + im * im).sqrt().max(MIN_LINEAR_GAIN);
        20.0 * mag.log10()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarFilterCoeffs {
    pub side: EarSide,
    pub ear_distance_m: f64,
    pub incidence_angle_deg: f64,
    pub head_shadow: BiquadCoeffs,
    pub proximity_shelf: BiquadCoeffs,
    pub air_absorption: BiquadCoeffs,
    pub broadband_gain_linear: f64,
    pub broadband_gain_db: f64,
    pub delay_samples: f64,
    pub alpha_coeff: f64,
    pub shelf_gain_db: f64,
    pub air_cutoff_hz: f64,
}

impl EarFilterCoeffs {
    pub fn response_at(&self, freq_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let h1 = self.head_shadow.eval_complex(omega);
        let h2 = self.proximity_shelf.eval_complex(omega);
        let h3 = self.air_absorption.eval_complex(omega);

        let r12 = h1.0 * h2.0 - h1.1 * h2.1;
        let i12 = h1.0 * h2.1 + h1.1 * h2.0;
        let re = (r12 * h3.0 - i12 * h3.1) * self.broadband_gain_linear;
        let im = (r12 * h3.1 + i12 * h3.0) * self.broadband_gain_linear;
        let mag = (re * re + im * im).sqrt().max(MIN_LINEAR_GAIN);
        let mag_db = 20.0 * mag.log10();
        let phase_rad = im.atan2(re) - omega * self.delay_samples;
        (mag_db, phase_rad)
    }

    pub fn is_all_stable(&self) -> bool {
        self.head_shadow.is_stable()
            && self.proximity_shelf.is_stable()
            && self.air_absorption.is_stable()
            && self.broadband_gain_linear.is_finite()
            && self.delay_samples.is_finite()
            && self.delay_samples >= 0.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProximityWarning {
    DistanceClamped,
    ExtremeProximity,
    HighProximityBoost,
    ContralateralShadowDeep,
    HighFrequencyAirRollOff,
}

impl ProximityWarning {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::DistanceClamped => "声源距离过近，已自动钳制至安全球面",
            Self::ExtremeProximity => "声源处于极近场区域，头影与低频耦合显著增强",
            Self::HighProximityBoost => "邻近效应低频增益已接近或触发安全上限",
            Self::ContralateralShadowDeep => "对侧耳高频头影衰减超过 12 dB",
            Self::HighFrequencyAirRollOff => "远距离空气吸收导致高频明显衰减",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NearFieldEvaluation {
    pub effective_distance_m: f64,
    pub proximity_ratio: f64,
    pub is_near_field: bool,
    pub left: EarFilterCoeffs,
    pub right: EarFilterCoeffs,
    pub itd_ms: f64,
    pub itd_samples: f64,
    pub ild_low_db: f64,
    pub ild_mid_db: f64,
    pub ild_high_db: f64,
    pub mode: ProximityFilterMode,
    pub warnings: BTreeSet<ProximityWarning>,
    pub checksum_fnv1a: u64,
}

impl NearFieldEvaluation {
    pub fn verify_checksum(&self) -> bool {
        compute_evaluation_checksum(self) == self.checksum_fnv1a
    }

    pub fn format_summary_zh(&self) -> String {
        let field_label = if self.is_near_field {
            "近场"
        } else {
            "中远场"
        };
        let mut out = format!(
            "模式={} | 区域={} | 有效距离={:.3}m | ρ={:.2} | ITD={:.3}ms({:.2}采样) | ILD(低/中/高)={:+.2}/{:+.2}/{:+.2}dB | 校验={:016x}",
            self.mode.label_zh(),
            field_label,
            self.effective_distance_m,
            self.proximity_ratio,
            self.itd_ms,
            self.itd_samples,
            self.ild_low_db,
            self.ild_mid_db,
            self.ild_high_db,
            self.checksum_fnv1a
        );
        if !self.warnings.is_empty() {
            let notes: Vec<&str> = self.warnings.iter().map(|w| w.label_zh()).collect();
            out.push_str(" | 提示=");
            out.push_str(&notes.join("；"));
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyResponsePoint {
    pub freq_hz: f64,
    pub left_mag_db: f64,
    pub right_mag_db: f64,
    pub ild_db: f64,
    pub left_phase_rad: f64,
    pub right_phase_rad: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralFilterState {
    left_shadow: [f64; 2],
    left_shelf: [f64; 2],
    left_air: [f64; 2],
    right_shadow: [f64; 2],
    right_shelf: [f64; 2],
    right_air: [f64; 2],
    left_delay_buf: Vec<f64>,
    right_delay_buf: Vec<f64>,
    write_pos: usize,
    current_left_gain: f64,
    current_right_gain: f64,
    current_left_delay: f64,
    current_right_delay: f64,
    smoothing: f64,
    eval: NearFieldEvaluation,
    sample_rate_hz: f64,
}

impl BinauralFilterState {
    pub fn new(
        eval: NearFieldEvaluation,
        sample_rate_hz: f64,
        smoothing: f64,
    ) -> Result<Self, NearFieldError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(NearFieldError::InvalidSampleRate {
                value: sample_rate_hz,
            });
        }
        if !smoothing.is_finite() || smoothing <= 0.0 || smoothing > 1.0 {
            return Err(NearFieldError::InvalidSmoothingFactor { value: smoothing });
        }
        let max_delay_cap = ((sample_rate_hz * 0.005).ceil() as usize).max(64);
        let current_left_gain = eval.left.broadband_gain_linear;
        let current_right_gain = eval.right.broadband_gain_linear;
        let current_left_delay = eval.left.delay_samples;
        let current_right_delay = eval.right.delay_samples;
        Ok(Self {
            left_shadow: [0.0; 2],
            left_shelf: [0.0; 2],
            left_air: [0.0; 2],
            right_shadow: [0.0; 2],
            right_shelf: [0.0; 2],
            right_air: [0.0; 2],
            left_delay_buf: vec![0.0; max_delay_cap],
            right_delay_buf: vec![0.0; max_delay_cap],
            write_pos: 0,
            current_left_gain,
            current_right_gain,
            current_left_delay,
            current_right_delay,
            smoothing,
            eval,
            sample_rate_hz,
        })
    }

    pub fn update_target(&mut self, eval: NearFieldEvaluation) {
        self.eval = eval;
    }

    pub fn reset(&mut self) {
        self.left_shadow = [0.0; 2];
        self.left_shelf = [0.0; 2];
        self.left_air = [0.0; 2];
        self.right_shadow = [0.0; 2];
        self.right_shelf = [0.0; 2];
        self.right_air = [0.0; 2];
        self.left_delay_buf.fill(0.0);
        self.right_delay_buf.fill(0.0);
        self.write_pos = 0;
        self.current_left_gain = self.eval.left.broadband_gain_linear;
        self.current_right_gain = self.eval.right.broadband_gain_linear;
        self.current_left_delay = self.eval.left.delay_samples;
        self.current_right_delay = self.eval.right.delay_samples;
    }

    pub fn current_evaluation(&self) -> &NearFieldEvaluation {
        &self.eval
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn process_sample(&mut self, input: f64) -> (f64, f64) {
        let s = self.smoothing;
        self.current_left_gain +=
            s * (self.eval.left.broadband_gain_linear - self.current_left_gain);
        self.current_right_gain +=
            s * (self.eval.right.broadband_gain_linear - self.current_right_gain);
        self.current_left_delay += s * (self.eval.left.delay_samples - self.current_left_delay);
        self.current_right_delay += s * (self.eval.right.delay_samples - self.current_right_delay);

        let l1 = process_biquad_tdf2(input, &self.eval.left.head_shadow, &mut self.left_shadow);
        let l2 = process_biquad_tdf2(l1, &self.eval.left.proximity_shelf, &mut self.left_shelf);
        let l3 = process_biquad_tdf2(l2, &self.eval.left.air_absorption, &mut self.left_air);
        let l_scaled = l3 * self.current_left_gain;

        let r1 = process_biquad_tdf2(input, &self.eval.right.head_shadow, &mut self.right_shadow);
        let r2 = process_biquad_tdf2(r1, &self.eval.right.proximity_shelf, &mut self.right_shelf);
        let r3 = process_biquad_tdf2(r2, &self.eval.right.air_absorption, &mut self.right_air);
        let r_scaled = r3 * self.current_right_gain;

        let buf_len = self.left_delay_buf.len();
        self.left_delay_buf[self.write_pos] = l_scaled;
        self.right_delay_buf[self.write_pos] = r_scaled;

        let l_out = read_fractional_delay(
            &self.left_delay_buf,
            self.write_pos,
            self.current_left_delay,
        );
        let r_out = read_fractional_delay(
            &self.right_delay_buf,
            self.write_pos,
            self.current_right_delay,
        );

        self.write_pos = (self.write_pos + 1) % buf_len;
        (l_out, r_out)
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(), NearFieldError> {
        if left_out.len() != input.len() || right_out.len() != input.len() {
            return Err(NearFieldError::InvalidBufferLength {
                left_len: left_out.len(),
                right_len: right_out.len(),
            });
        }
        for (idx, &sample) in input.iter().enumerate() {
            if !sample.is_finite() {
                return Err(NearFieldError::NonFiniteSample { sample_index: idx });
            }
            let (l, r) = self.process_sample(sample);
            left_out[idx] = l;
            right_out[idx] = r;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NearFieldSourceEntry {
    pub id: String,
    pub pose: SourcePose,
    pub mode_override: Option<ProximityFilterMode>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneEvaluationReport {
    pub evaluations: BTreeMap<String, NearFieldEvaluation>,
    pub near_field_count: usize,
    pub warning_source_count: usize,
    pub max_itd_ms: f64,
    pub max_abs_ild_high_db: f64,
    pub scene_fingerprint_fnv1a: u64,
}

impl SceneEvaluationReport {
    pub fn format_summary_zh(&self) -> String {
        format!(
            "场景声源总数={} | 近场声源={} | 含提示声源={} | 最大ITD={:.3}ms | 最大高频|ILD|={:.2}dB | 场景指纹={:016x}",
            self.evaluations.len(),
            self.near_field_count,
            self.warning_source_count,
            self.max_itd_ms,
            self.max_abs_ild_high_db,
            self.scene_fingerprint_fnv1a
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NearFieldSceneRegistry {
    config: HeadModelConfig,
    max_sources: usize,
    sources: BTreeMap<String, NearFieldSourceEntry>,
}

impl NearFieldSceneRegistry {
    pub fn new(config: HeadModelConfig, max_sources: usize) -> Result<Self, NearFieldError> {
        config.validate()?;
        Ok(Self {
            config,
            max_sources: max_sources.max(1),
            sources: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &HeadModelConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: HeadModelConfig) -> Result<(), NearFieldError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn source_count(&self) -> usize {
        self.sources.len()
    }

    pub fn register_source(
        &mut self,
        id: &str,
        pose: SourcePose,
        mode_override: Option<ProximityFilterMode>,
    ) -> Result<(), NearFieldError> {
        validate_source_id(id)?;
        if self.sources.contains_key(id) {
            return Err(NearFieldError::DuplicateSourceId { id: id.to_string() });
        }
        if self.sources.len() >= self.max_sources {
            return Err(NearFieldError::SceneCapacityExceeded {
                limit: self.max_sources,
            });
        }
        pose.validate(&self.config)?;
        self.sources.insert(
            id.to_string(),
            NearFieldSourceEntry {
                id: id.to_string(),
                pose,
                mode_override,
            },
        );
        Ok(())
    }

    pub fn update_pose(&mut self, id: &str, pose: SourcePose) -> Result<(), NearFieldError> {
        pose.validate(&self.config)?;
        let entry = self
            .sources
            .get_mut(id)
            .ok_or_else(|| NearFieldError::SourceNotFound { id: id.to_string() })?;
        entry.pose = pose;
        Ok(())
    }

    pub fn remove_source(&mut self, id: &str) -> Result<NearFieldSourceEntry, NearFieldError> {
        self.sources
            .remove(id)
            .ok_or_else(|| NearFieldError::SourceNotFound { id: id.to_string() })
    }

    pub fn source_ids(&self) -> Vec<String> {
        self.sources.keys().cloned().collect()
    }

    pub fn evaluate_source(&self, id: &str) -> Result<NearFieldEvaluation, NearFieldError> {
        let entry = self
            .sources
            .get(id)
            .ok_or_else(|| NearFieldError::SourceNotFound { id: id.to_string() })?;
        let mut cfg = self.config;
        if let Some(m) = entry.mode_override {
            cfg.mode = m;
        }
        evaluate_nearfield_filters(&cfg, &entry.pose)
    }

    pub fn evaluate_scene(&self) -> Result<SceneEvaluationReport, NearFieldError> {
        let mut evaluations = BTreeMap::new();
        let mut near_field_count = 0usize;
        let mut warning_source_count = 0usize;
        let mut max_itd_ms = 0.0f64;
        let mut max_abs_ild_high_db = 0.0f64;
        let mut hash = FNV_OFFSET_BASIS;

        for (id, entry) in &self.sources {
            let mut cfg = self.config;
            if let Some(m) = entry.mode_override {
                cfg.mode = m;
            }
            let eval = evaluate_nearfield_filters(&cfg, &entry.pose)?;
            if eval.is_near_field {
                near_field_count += 1;
            }
            if !eval.warnings.is_empty() {
                warning_source_count += 1;
            }
            let abs_itd = eval.itd_ms.abs();
            if abs_itd > max_itd_ms {
                max_itd_ms = abs_itd;
            }
            let abs_ild = eval.ild_high_db.abs();
            if abs_ild > max_abs_ild_high_db {
                max_abs_ild_high_db = abs_ild;
            }
            fnv_update_bytes(&mut hash, id.as_bytes());
            fnv_update_u64(&mut hash, eval.checksum_fnv1a);
            evaluations.insert(id.clone(), eval);
        }

        Ok(SceneEvaluationReport {
            evaluations,
            near_field_count,
            warning_source_count,
            max_itd_ms,
            max_abs_ild_high_db,
            scene_fingerprint_fnv1a: hash,
        })
    }
}

pub fn evaluate_nearfield_filters(
    config: &HeadModelConfig,
    pose: &SourcePose,
) -> Result<NearFieldEvaluation, NearFieldError> {
    config.validate()?;
    let eff_dist = pose.validate(config)?;
    let mut warnings = BTreeSet::new();

    if eff_dist > pose.distance_m + EPSILON {
        warnings.insert(ProximityWarning::DistanceClamped);
    }

    let rho = eff_dist / config.head_radius_m;
    let is_near_field = eff_dist <= config.nearfield_threshold_m;
    if eff_dist <= config.head_radius_m * 3.0 {
        warnings.insert(ProximityWarning::ExtremeProximity);
    }

    let src = pose.to_cartesian(eff_dist);
    let ear_angle = config.ear_angle_offset_deg.to_radians();
    let ear_left_dir = [-ear_angle.sin(), ear_angle.cos(), 0.0];
    let ear_right_dir = [ear_angle.sin(), ear_angle.cos(), 0.0];

    let left_pos = [
        ear_left_dir[0] * config.head_radius_m,
        ear_left_dir[1] * config.head_radius_m,
        0.0,
    ];
    let right_pos = [
        ear_right_dir[0] * config.head_radius_m,
        ear_right_dir[1] * config.head_radius_m,
        0.0,
    ];

    let d_left = euclidean_distance(&src, &left_pos).max(config.min_safe_clearance_m);
    let d_right = euclidean_distance(&src, &right_pos).max(config.min_safe_clearance_m);

    let src_dir = normalize_vec3(&src);
    let cos_left = dot3(&src_dir, &ear_left_dir).clamp(-1.0, 1.0);
    let cos_right = dot3(&src_dir, &ear_right_dir).clamp(-1.0, 1.0);
    let theta_left = cos_left.acos();
    let theta_right = cos_right.acos();

    let shadow_strength = config.mode.head_shadow_strength();
    let prox_scale = config.mode.proximity_scale();
    let itd_scale = config.mode.itd_scale();

    let omega0 = config.speed_of_sound_mps / config.head_radius_m;
    let rho_eff = rho.max(1.15);
    let near_shadow_boost = 1.0 + 0.35 / (rho_eff - 0.5).max(0.65);

    let alpha_left_raw = compute_head_shadow_alpha(theta_left, config.alpha_min, rho_eff);
    let alpha_right_raw = compute_head_shadow_alpha(theta_right, config.alpha_min, rho_eff);

    let alpha_left = (1.0 + (alpha_left_raw - 1.0) * shadow_strength).clamp(config.alpha_min, 2.5);
    let alpha_right =
        (1.0 + (alpha_right_raw - 1.0) * shadow_strength).clamp(config.alpha_min, 2.5);

    let shadow_left = if config.mode == ProximityFilterMode::Disabled {
        BiquadCoeffs::identity()
    } else {
        design_head_shadow_first_order(alpha_left, omega0, config.sample_rate_hz)
    };
    let shadow_right = if config.mode == ProximityFilterMode::Disabled {
        BiquadCoeffs::identity()
    } else {
        design_head_shadow_first_order(alpha_right, omega0, config.sample_rate_hz)
    };

    let ref_d = config.reference_distance_m;
    let left_prox_db_raw = compute_proximity_shelf_db(
        d_left,
        ref_d,
        cos_left,
        near_shadow_boost,
        config.head_radius_m,
    );
    let right_prox_db_raw = compute_proximity_shelf_db(
        d_right,
        ref_d,
        cos_right,
        near_shadow_boost,
        config.head_radius_m,
    );

    let left_shelf_db = (left_prox_db_raw * prox_scale).clamp(
        -config.max_proximity_boost_db,
        config.max_proximity_boost_db,
    );
    let right_shelf_db = (right_prox_db_raw * prox_scale).clamp(
        -config.max_proximity_boost_db,
        config.max_proximity_boost_db,
    );

    if left_shelf_db.abs() >= config.max_proximity_boost_db * 0.92
        || right_shelf_db.abs() >= config.max_proximity_boost_db * 0.92
    {
        warnings.insert(ProximityWarning::HighProximityBoost);
    }

    let shelf_left = if config.mode == ProximityFilterMode::Disabled || left_shelf_db.abs() < 0.01 {
        BiquadCoeffs::identity()
    } else {
        design_low_shelf_biquad(
            config.low_shelf_freq_hz,
            left_shelf_db,
            0.7071,
            config.sample_rate_hz,
        )
    };
    let shelf_right = if config.mode == ProximityFilterMode::Disabled || right_shelf_db.abs() < 0.01
    {
        BiquadCoeffs::identity()
    } else {
        design_low_shelf_biquad(
            config.low_shelf_freq_hz,
            right_shelf_db,
            0.7071,
            config.sample_rate_hz,
        )
    };

    let air_cut_left = compute_air_absorption_cutoff_hz(
        d_left,
        ref_d,
        config.air_absorption_db_per_m,
        config.sample_rate_hz,
    );
    let air_cut_right = compute_air_absorption_cutoff_hz(
        d_right,
        ref_d,
        config.air_absorption_db_per_m,
        config.sample_rate_hz,
    );

    if (d_left > ref_d + 4.0 || d_right > ref_d + 4.0) && config.air_absorption_db_per_m > 0.02 {
        warnings.insert(ProximityWarning::HighFrequencyAirRollOff);
    }

    let air_left = if config.mode == ProximityFilterMode::Disabled {
        BiquadCoeffs::identity()
    } else {
        design_first_order_lowpass(air_cut_left, config.sample_rate_hz)
    };
    let air_right = if config.mode == ProximityFilterMode::Disabled {
        BiquadCoeffs::identity()
    } else {
        design_first_order_lowpass(air_cut_right, config.sample_rate_hz)
    };

    let (gain_left_db, gain_right_db) = if config.mode == ProximityFilterMode::Disabled {
        (0.0, 0.0)
    } else {
        let g_l = (20.0 * (ref_d / d_left).log10()).clamp(
            -config.max_proximity_boost_db * 1.5,
            config.max_proximity_boost_db,
        );
        let g_r = (20.0 * (ref_d / d_right).log10()).clamp(
            -config.max_proximity_boost_db * 1.5,
            config.max_proximity_boost_db,
        );
        if config.mode == ProximityFilterMode::HeadShadowOnly {
            let diff = (g_r - g_l) * 0.5;
            (-diff, diff)
        } else {
            (g_l, g_r)
        }
    };

    let gain_left_lin = db_to_linear(gain_left_db);
    let gain_right_lin = db_to_linear(gain_right_db);

    let itd_sec_raw = compute_nearfield_itd_seconds(
        config.head_radius_m,
        config.speed_of_sound_mps,
        pose.azimuth_deg.to_radians(),
        pose.elevation_deg.to_radians(),
        eff_dist,
    );
    let itd_sec = itd_sec_raw * itd_scale;
    let itd_ms = itd_sec * 1000.0;
    let itd_samples = itd_sec * config.sample_rate_hz;

    let (delay_left, delay_right) = if itd_samples >= 0.0 {
        (itd_samples, 0.0)
    } else {
        (0.0, -itd_samples)
    };

    let left = EarFilterCoeffs {
        side: EarSide::Left,
        ear_distance_m: d_left,
        incidence_angle_deg: theta_left.to_degrees(),
        head_shadow: shadow_left,
        proximity_shelf: shelf_left,
        air_absorption: air_left,
        broadband_gain_linear: gain_left_lin,
        broadband_gain_db: gain_left_db,
        delay_samples: delay_left,
        alpha_coeff: alpha_left,
        shelf_gain_db: left_shelf_db,
        air_cutoff_hz: air_cut_left,
    };

    let right = EarFilterCoeffs {
        side: EarSide::Right,
        ear_distance_m: d_right,
        incidence_angle_deg: theta_right.to_degrees(),
        head_shadow: shadow_right,
        proximity_shelf: shelf_right,
        air_absorption: air_right,
        broadband_gain_linear: gain_right_lin,
        broadband_gain_db: gain_right_db,
        delay_samples: delay_right,
        alpha_coeff: alpha_right,
        shelf_gain_db: right_shelf_db,
        air_cutoff_hz: air_cut_right,
    };

    let nyquist = config.sample_rate_hz * 0.5;
    let ild_low_db = right
        .response_at(200.0_f64.min(nyquist * 0.4), config.sample_rate_hz)
        .0
        - left
            .response_at(200.0_f64.min(nyquist * 0.4), config.sample_rate_hz)
            .0;
    let ild_mid_db = right
        .response_at(1000.0_f64.min(nyquist * 0.6), config.sample_rate_hz)
        .0
        - left
            .response_at(1000.0_f64.min(nyquist * 0.6), config.sample_rate_hz)
            .0;
    let ild_high_db = right
        .response_at(6000.0_f64.min(nyquist * 0.85), config.sample_rate_hz)
        .0
        - left
            .response_at(6000.0_f64.min(nyquist * 0.85), config.sample_rate_hz)
            .0;

    if ild_high_db.abs() > 12.0 {
        warnings.insert(ProximityWarning::ContralateralShadowDeep);
    }

    let mut eval = NearFieldEvaluation {
        effective_distance_m: eff_dist,
        proximity_ratio: rho,
        is_near_field,
        left,
        right,
        itd_ms,
        itd_samples,
        ild_low_db,
        ild_mid_db,
        ild_high_db,
        mode: config.mode,
        warnings,
        checksum_fnv1a: 0,
    };
    eval.checksum_fnv1a = compute_evaluation_checksum(&eval);
    Ok(eval)
}

pub fn evaluate_frequency_response(
    eval: &NearFieldEvaluation,
    frequencies_hz: &[f64],
    sample_rate_hz: f64,
) -> Result<Vec<FrequencyResponsePoint>, NearFieldError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(NearFieldError::InvalidSampleRate {
            value: sample_rate_hz,
        });
    }
    let nyquist = sample_rate_hz * 0.5;
    let mut out = Vec::with_capacity(frequencies_hz.len());
    for &freq in frequencies_hz {
        if !freq.is_finite() || freq <= 0.0 || freq >= nyquist {
            return Err(NearFieldError::InvalidFrequency {
                value: freq,
                sample_rate_hz,
            });
        }
        let (left_mag_db, left_phase_rad) = eval.left.response_at(freq, sample_rate_hz);
        let (right_mag_db, right_phase_rad) = eval.right.response_at(freq, sample_rate_hz);
        out.push(FrequencyResponsePoint {
            freq_hz: freq,
            left_mag_db,
            right_mag_db,
            ild_db: right_mag_db - left_mag_db,
            left_phase_rad,
            right_phase_rad,
        });
    }
    Ok(out)
}

pub fn compute_woodworth_farfield_itd_seconds(
    head_radius_m: f64,
    speed_of_sound_mps: f64,
    azimuth_rad: f64,
    elevation_rad: f64,
) -> f64 {
    let eff_az = (azimuth_rad.sin() * elevation_rad.cos())
        .clamp(-1.0, 1.0)
        .asin();
    let sign = if eff_az < 0.0 { -1.0 } else { 1.0 };
    let abs_az = eff_az.abs();
    sign * (head_radius_m / speed_of_sound_mps) * (abs_az + abs_az.sin())
}

pub fn compute_nearfield_itd_seconds(
    head_radius_m: f64,
    speed_of_sound_mps: f64,
    azimuth_rad: f64,
    elevation_rad: f64,
    distance_m: f64,
) -> f64 {
    let far = compute_woodworth_farfield_itd_seconds(
        head_radius_m,
        speed_of_sound_mps,
        azimuth_rad,
        elevation_rad,
    );
    let rho = (distance_m / head_radius_m).max(1.1);
    let near_factor = 1.0 + 0.55 / (rho * rho);
    far * near_factor
}

fn compute_head_shadow_alpha(theta_rad: f64, alpha_min: f64, rho: f64) -> f64 {
    let base = (1.0 + alpha_min * 0.5) + (1.0 - alpha_min * 0.5) * theta_rad.cos();
    let near_delta = (0.28 / (rho - 0.6).max(0.5)) * theta_rad.cos();
    (base + near_delta).clamp(alpha_min, 2.4)
}

fn compute_proximity_shelf_db(
    ear_distance_m: f64,
    ref_distance_m: f64,
    cos_incidence: f64,
    near_shadow_boost: f64,
    head_radius_m: f64,
) -> f64 {
    let ratio = (ref_distance_m / ear_distance_m.max(head_radius_m * 0.5)).max(0.25);
    let distance_term = ratio.log2().clamp(-1.5, 4.0);
    let directional_weight = 0.55 * cos_incidence + 0.25;
    let boost = distance_term * directional_weight * 2.2 * near_shadow_boost;
    if cos_incidence < 0.0 && ear_distance_m < ref_distance_m {
        boost - (1.0 - ear_distance_m / ref_distance_m).max(0.0) * 1.8 * (-cos_incidence)
    } else {
        boost
    }
}

fn compute_air_absorption_cutoff_hz(
    ear_distance_m: f64,
    ref_distance_m: f64,
    db_per_m: f64,
    sample_rate_hz: f64,
) -> f64 {
    let excess = (ear_distance_m - ref_distance_m).max(0.0);
    let atten_factor = (excess * db_per_m).clamp(0.0, 6.0) / 6.0;
    let nyquist_cap = (sample_rate_hz * 0.45).min(DEFAULT_AIR_LP_MAX_HZ);
    let min_cut = DEFAULT_AIR_LP_MIN_HZ.min(nyquist_cap);
    nyquist_cap - (nyquist_cap - min_cut) * atten_factor
}

fn design_head_shadow_first_order(alpha: f64, omega0: f64, sample_rate_hz: f64) -> BiquadCoeffs {
    let c = 2.0 * sample_rate_hz;
    let k = c / omega0;
    let a0 = k + 1.0;
    let b0 = (k * alpha + 1.0) / a0;
    let b1 = (-k * alpha + 1.0) / a0;
    let a1 = (-k + 1.0) / a0;
    BiquadCoeffs {
        b0,
        b1,
        b2: 0.0,
        a1,
        a2: 0.0,
    }
}

fn design_first_order_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> BiquadCoeffs {
    let nyquist = sample_rate_hz * 0.48;
    let fc = cutoff_hz.clamp(20.0, nyquist);
    let k = (PI * fc / sample_rate_hz).tan();
    let norm = 1.0 / (1.0 + k);
    let b0 = k * norm;
    let b1 = b0;
    let a1 = (k - 1.0) * norm;
    BiquadCoeffs {
        b0,
        b1,
        b2: 0.0,
        a1,
        a2: 0.0,
    }
}

fn design_low_shelf_biquad(
    freq_hz: f64,
    gain_db: f64,
    q: f64,
    sample_rate_hz: f64,
) -> BiquadCoeffs {
    let fc = freq_hz.clamp(20.0, sample_rate_hz * 0.42);
    let a = 10.0_f64.powf(gain_db / 40.0);
    let w0 = 2.0 * PI * fc / sample_rate_hz;
    let cos_w0 = w0.cos();
    let sin_w0 = w0.sin();
    let alpha = sin_w0 / (2.0 * q.max(0.1));
    let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

    let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
    let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
    let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
    let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
    let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
    let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

    BiquadCoeffs {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
    }
}

fn process_biquad_tdf2(x: f64, c: &BiquadCoeffs, z: &mut [f64; 2]) -> f64 {
    let y = c.b0 * x + z[0];
    z[0] = c.b1 * x - c.a1 * y + z[1];
    z[1] = c.b2 * x - c.a2 * y;
    y
}

fn read_fractional_delay(buf: &[f64], write_pos: usize, delay_samples: f64) -> f64 {
    let len = buf.len();
    let max_d = (len.saturating_sub(2)) as f64;
    let d = delay_samples.clamp(0.0, max_d);
    let int_part = d.floor() as usize;
    let frac = d - d.floor();
    let idx0 = (write_pos + len - int_part) % len;
    let idx1 = (idx0 + len - 1) % len;
    buf[idx0] * (1.0 - frac) + buf[idx1] * frac
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn euclidean_distance(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn dot3(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize_vec3(v: &[f64; 3]) -> [f64; 3] {
    let norm = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if norm <= EPSILON {
        [0.0, 1.0, 0.0]
    } else {
        [v[0] / norm, v[1] / norm, v[2] / norm]
    }
}

fn validate_source_id(id: &str) -> Result<(), NearFieldError> {
    if id.is_empty() || id.trim() != id || id.chars().any(|c| c.is_control()) {
        return Err(NearFieldError::InvalidSourceId { id: id.to_string() });
    }
    Ok(())
}

fn fnv_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= b as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv_update_u64(hash: &mut u64, val: u64) {
    fnv_update_bytes(hash, &val.to_le_bytes());
}

fn fnv_update_f64(hash: &mut u64, val: f64) {
    let normalized = if val == 0.0 { 0.0 } else { val };
    fnv_update_bytes(hash, &normalized.to_le_bytes());
}

fn compute_evaluation_checksum(eval: &NearFieldEvaluation) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv_update_bytes(&mut hash, &[eval.mode.tag()]);
    fnv_update_f64(&mut hash, eval.effective_distance_m);
    fnv_update_f64(&mut hash, eval.proximity_ratio);
    fnv_update_f64(&mut hash, eval.itd_ms);
    fnv_update_f64(&mut hash, eval.ild_low_db);
    fnv_update_f64(&mut hash, eval.ild_mid_db);
    fnv_update_f64(&mut hash, eval.ild_high_db);
    fnv_update_f64(&mut hash, eval.left.broadband_gain_linear);
    fnv_update_f64(&mut hash, eval.left.delay_samples);
    fnv_update_f64(&mut hash, eval.left.alpha_coeff);
    fnv_update_f64(&mut hash, eval.left.shelf_gain_db);
    fnv_update_f64(&mut hash, eval.right.broadband_gain_linear);
    fnv_update_f64(&mut hash, eval.right.delay_samples);
    fnv_update_f64(&mut hash, eval.right.alpha_coeff);
    fnv_update_f64(&mut hash, eval.right.shelf_gain_db);
    hash
}

#[cfg(test)]
mod tests;
