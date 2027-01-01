use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub fn default_reference_spl_nearfield_db() -> f64 {
    79.0
}

pub fn default_reference_spl_cinema_db() -> f64 {
    85.0
}

pub fn default_lfe_inband_offset_db() -> f64 {
    10.0
}

pub fn default_subwoofer_crossover_hz() -> f64 {
    80.0
}

pub fn default_temperature_celsius() -> f64 {
    20.0
}

pub fn default_relative_humidity_percent() -> f64 {
    50.0
}

pub fn default_atmospheric_pressure_kpa() -> f64 {
    101.325
}

pub fn fnv1a64_offset_basis() -> u64 {
    0xcbf2_9ce4_8422_2325
}

pub fn fnv1a64_prime() -> u64 {
    0x0000_0100_0000_01b3
}

#[derive(Debug, Clone, PartialEq)]
pub enum AlignmentError {
    InvalidCoordinate {
        field: String,
    },
    InvalidListeningPointList,
    InvalidListeningPointWeight {
        point_id: String,
        weight: f64,
    },
    InvalidTemperature {
        temperature_celsius: f64,
    },
    InvalidHumidity {
        relative_humidity_percent: f64,
    },
    InvalidPressure {
        atmospheric_pressure_kpa: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    EmptySpeakerArray,
    EmptyChannelId,
    DuplicateChannelId {
        channel_id: String,
    },
    DuplicateStandardRole {
        role_label: String,
    },
    SpeakerAtSweetSpot {
        channel_id: String,
    },
    InvalidSpeakerDistance {
        channel_id: String,
        distance_m: f64,
    },
    InvalidElevation {
        channel_id: String,
        elevation_deg: f64,
    },
    InvalidSensitivity {
        channel_id: String,
        sensitivity_db: f64,
    },
    InvalidMeasuredSpl {
        channel_id: String,
        measured_spl_db: f64,
    },
    InvalidIntrinsicLatency {
        channel_id: String,
        latency_ms: f64,
    },
    LfeRoleMismatch {
        channel_id: String,
    },
    MissingRequiredPresetRole {
        preset_label: String,
        role_label: String,
    },
    InsufficientChannelCount {
        preset_label: String,
        expected_min: usize,
        actual: usize,
    },
    InvalidFractionalDelayBudget {
        detail: String,
    },
    DelayBudgetExceeded {
        channel_id: String,
        required_ms: f64,
        max_allowed_ms: f64,
    },
    InvalidSubwooferConfig {
        detail: String,
    },
    InvalidSplConfig {
        detail: String,
    },
    InvalidSymmetryThreshold {
        detail: String,
    },
}

impl fmt::Display for AlignmentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCoordinate { field } => {
                write!(f, "三维坐标分量非法或非有限数值：{}", field)
            }
            Self::InvalidListeningPointList => {
                write!(f, "多听音点列表不能为空")
            }
            Self::InvalidListeningPointWeight { point_id, weight } => {
                write!(
                    f,
                    "听音点「{}」权重必须为正有限数值，当前为 {}",
                    point_id, weight
                )
            }
            Self::InvalidTemperature {
                temperature_celsius,
            } => {
                write!(
                    f,
                    "环境温度超出合法范围（-20.0 至 60.0 摄氏度）：{}",
                    temperature_celsius
                )
            }
            Self::InvalidHumidity {
                relative_humidity_percent,
            } => {
                write!(
                    f,
                    "相对湿度超出合法范围（0.0 至 100.0 百分比）：{}",
                    relative_humidity_percent
                )
            }
            Self::InvalidPressure {
                atmospheric_pressure_kpa,
            } => {
                write!(
                    f,
                    "大气压强超出合法范围（50.0 至 120.0 千帕）：{}",
                    atmospheric_pressure_kpa
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出合法范围（8000 至 768000 赫兹）：{}",
                    sample_rate_hz
                )
            }
            Self::EmptySpeakerArray => {
                write!(f, "扬声器阵列不能为空")
            }
            Self::EmptyChannelId => {
                write!(f, "扬声器通道标识不能为空白字符串")
            }
            Self::DuplicateChannelId { channel_id } => {
                write!(f, "存在重复的扬声器通道标识：{}", channel_id)
            }
            Self::DuplicateStandardRole { role_label } => {
                write!(f, "标准声道角色重复配置：{}", role_label)
            }
            Self::SpeakerAtSweetSpot { channel_id } => {
                write!(
                    f,
                    "扬声器「{}」与有效监听甜点位置重合，距离为零",
                    channel_id
                )
            }
            Self::InvalidSpeakerDistance {
                channel_id,
                distance_m,
            } => {
                write!(
                    f,
                    "扬声器「{}」球坐标距离必须为正有限数值，当前为 {} 米",
                    channel_id, distance_m
                )
            }
            Self::InvalidElevation {
                channel_id,
                elevation_deg,
            } => {
                write!(
                    f,
                    "扬声器「{}」仰角超出合法范围（-90.0 至 90.0 度）：{}",
                    channel_id, elevation_deg
                )
            }
            Self::InvalidSensitivity {
                channel_id,
                sensitivity_db,
            } => {
                write!(
                    f,
                    "扬声器「{}」标称灵敏度超出合法范围（60.0 至 130.0 分贝）：{}",
                    channel_id, sensitivity_db
                )
            }
            Self::InvalidMeasuredSpl {
                channel_id,
                measured_spl_db,
            } => {
                write!(
                    f,
                    "扬声器「{}」实测声压级超出合法范围（30.0 至 130.0 分贝）：{}",
                    channel_id, measured_spl_db
                )
            }
            Self::InvalidIntrinsicLatency {
                channel_id,
                latency_ms,
            } => {
                write!(
                    f,
                    "扬声器「{}」固有延迟必须为非负有限数值，当前为 {} 毫秒",
                    channel_id, latency_ms
                )
            }
            Self::LfeRoleMismatch { channel_id } => {
                write!(
                    f,
                    "扬声器「{}」的低音炮角色与低频效果标志不一致",
                    channel_id
                )
            }
            Self::MissingRequiredPresetRole {
                preset_label,
                role_label,
            } => {
                write!(
                    f,
                    "布局预设「{}」缺少必需声道角色：{}",
                    preset_label, role_label
                )
            }
            Self::InsufficientChannelCount {
                preset_label,
                expected_min,
                actual,
            } => {
                write!(
                    f,
                    "布局预设「{}」至少需要 {} 个扬声器，当前仅有 {} 个",
                    preset_label, expected_min, actual
                )
            }
            Self::InvalidFractionalDelayBudget { detail } => {
                write!(f, "分数延迟预算配置非法：{}", detail)
            }
            Self::DelayBudgetExceeded {
                channel_id,
                required_ms,
                max_allowed_ms,
            } => {
                write!(
                    f,
                    "扬声器「{}」所需对齐延迟 {:.3} 毫秒超过最大允许预算 {:.3} 毫秒",
                    channel_id, required_ms, max_allowed_ms
                )
            }
            Self::InvalidSubwooferConfig { detail } => {
                write!(f, "低音炮相位对齐配置非法：{}", detail)
            }
            Self::InvalidSplConfig { detail } => {
                write!(f, "声压级配平配置非法：{}", detail)
            }
            Self::InvalidSymmetryThreshold { detail } => {
                write!(f, "对称声道审计阈值配置非法：{}", detail)
            }
        }
    }
}

impl std::error::Error for AlignmentError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

impl Vec3 {
    pub fn new(x_m: f64, y_m: f64, z_m: f64) -> Result<Self, AlignmentError> {
        if !x_m.is_finite() {
            return Err(AlignmentError::InvalidCoordinate {
                field: String::from("横坐标"),
            });
        }
        if !y_m.is_finite() {
            return Err(AlignmentError::InvalidCoordinate {
                field: String::from("纵坐标"),
            });
        }
        if !z_m.is_finite() {
            return Err(AlignmentError::InvalidCoordinate {
                field: String::from("竖坐标"),
            });
        }
        Ok(Self { x_m, y_m, z_m })
    }

    pub fn origin() -> Self {
        Self {
            x_m: 0.0,
            y_m: 0.0,
            z_m: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), AlignmentError> {
        let _ = Self::new(self.x_m, self.y_m, self.z_m)?;
        Ok(())
    }

    pub fn distance_to(&self, other: Self) -> f64 {
        let dx = self.x_m - other.x_m;
        let dy = self.y_m - other.y_m;
        let dz = self.z_m - other.z_m;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

impl SphericalCoord {
    pub fn to_cartesian(&self, origin: Vec3) -> Vec3 {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let horiz = self.distance_m * el.cos();
        Vec3 {
            x_m: origin.x_m + horiz * az.sin(),
            y_m: origin.y_m + horiz * az.cos(),
            z_m: origin.z_m + self.distance_m * el.sin(),
        }
    }

    pub fn from_cartesian(point: Vec3, origin: Vec3) -> Self {
        let dx = point.x_m - origin.x_m;
        let dy = point.y_m - origin.y_m;
        let dz = point.z_m - origin.z_m;
        let distance_m = (dx * dx + dy * dy + dz * dz).sqrt();
        if distance_m <= 1e-12 {
            return Self {
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
                distance_m: 0.0,
            };
        }
        let azimuth_deg = dx.atan2(dy).to_degrees();
        let sin_el = (dz / distance_m).clamp(-1.0, 1.0);
        let elevation_deg = sin_el.asin().to_degrees();
        Self {
            azimuth_deg,
            elevation_deg,
            distance_m,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListeningPoint {
    pub id: String,
    pub position: Vec3,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SweetSpotSpec {
    Single(Vec3),
    WeightedMultiPoint(Vec<ListeningPoint>),
}

impl SweetSpotSpec {
    pub fn effective_position_and_radius(&self) -> Result<(Vec3, f64), AlignmentError> {
        match self {
            Self::Single(pos) => {
                pos.validate()?;
                Ok((*pos, 0.0))
            }
            Self::WeightedMultiPoint(points) => {
                if points.is_empty() {
                    return Err(AlignmentError::InvalidListeningPointList);
                }
                let mut total_weight = 0.0;
                let mut sum_x = 0.0;
                let mut sum_y = 0.0;
                let mut sum_z = 0.0;
                for pt in points {
                    pt.position.validate()?;
                    if !pt.weight.is_finite() || pt.weight <= 0.0 {
                        return Err(AlignmentError::InvalidListeningPointWeight {
                            point_id: pt.id.clone(),
                            weight: pt.weight,
                        });
                    }
                    total_weight += pt.weight;
                    sum_x += pt.position.x_m * pt.weight;
                    sum_y += pt.position.y_m * pt.weight;
                    sum_z += pt.position.z_m * pt.weight;
                }
                let centroid = Vec3::new(
                    sum_x / total_weight,
                    sum_y / total_weight,
                    sum_z / total_weight,
                )?;
                let mut max_radius = 0.0_f64;
                for pt in points {
                    let dist = pt.position.distance_to(centroid);
                    if dist > max_radius {
                        max_radius = dist;
                    }
                }
                Ok((centroid, max_radius))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticEnvironment {
    pub temperature_celsius: f64,
    pub relative_humidity_percent: f64,
    pub atmospheric_pressure_kpa: f64,
}

impl AcousticEnvironment {
    pub fn standard() -> Self {
        Self {
            temperature_celsius: default_temperature_celsius(),
            relative_humidity_percent: default_relative_humidity_percent(),
            atmospheric_pressure_kpa: default_atmospheric_pressure_kpa(),
        }
    }

    pub fn validate(&self) -> Result<(), AlignmentError> {
        if !self.temperature_celsius.is_finite()
            || self.temperature_celsius < -20.0
            || self.temperature_celsius > 60.0
        {
            return Err(AlignmentError::InvalidTemperature {
                temperature_celsius: self.temperature_celsius,
            });
        }
        if !self.relative_humidity_percent.is_finite()
            || self.relative_humidity_percent < 0.0
            || self.relative_humidity_percent > 100.0
        {
            return Err(AlignmentError::InvalidHumidity {
                relative_humidity_percent: self.relative_humidity_percent,
            });
        }
        if !self.atmospheric_pressure_kpa.is_finite()
            || self.atmospheric_pressure_kpa < 50.0
            || self.atmospheric_pressure_kpa > 120.0
        {
            return Err(AlignmentError::InvalidPressure {
                atmospheric_pressure_kpa: self.atmospheric_pressure_kpa,
            });
        }
        Ok(())
    }

    pub fn speed_of_sound_mps(&self) -> Result<f64, AlignmentError> {
        self.validate()?;
        let t = self.temperature_celsius;
        let dry_c = 331.3 * (1.0 + t / 273.15).sqrt();
        let saturation_vapor_kpa = 0.61078 * ((17.27 * t) / (t + 237.3)).exp();
        let vapor_pressure_kpa = (self.relative_humidity_percent / 100.0) * saturation_vapor_kpa;
        let water_mole_fraction =
            (vapor_pressure_kpa / self.atmospheric_pressure_kpa).clamp(0.0, 0.25);
        Ok(dry_c * (1.0 + 0.16 * water_mole_fraction))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArrayLayoutPreset {
    Stereo,
    Surround51,
    Surround71,
    Atmos714,
    Atmos916,
    Custom3d,
}

impl ArrayLayoutPreset {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Stereo => "双声道立体声",
            Self::Surround51 => "五点一环绕声",
            Self::Surround71 => "七点一环绕声",
            Self::Atmos714 => "七点一点四沉浸声",
            Self::Atmos916 => "九点一点六沉浸声",
            Self::Custom3d => "自定义三维阵列",
        }
    }

    pub fn required_roles(&self) -> Vec<SpeakerRole> {
        match self {
            Self::Stereo => vec![SpeakerRole::Left, SpeakerRole::Right],
            Self::Surround51 => vec![
                SpeakerRole::Left,
                SpeakerRole::Right,
                SpeakerRole::Center,
                SpeakerRole::Lfe,
                SpeakerRole::LeftSurround,
                SpeakerRole::RightSurround,
            ],
            Self::Surround71 => vec![
                SpeakerRole::Left,
                SpeakerRole::Right,
                SpeakerRole::Center,
                SpeakerRole::Lfe,
                SpeakerRole::LeftSurround,
                SpeakerRole::RightSurround,
                SpeakerRole::LeftRearSurround,
                SpeakerRole::RightRearSurround,
            ],
            Self::Atmos714 => vec![
                SpeakerRole::Left,
                SpeakerRole::Right,
                SpeakerRole::Center,
                SpeakerRole::Lfe,
                SpeakerRole::LeftSurround,
                SpeakerRole::RightSurround,
                SpeakerRole::LeftRearSurround,
                SpeakerRole::RightRearSurround,
                SpeakerRole::LeftTopFront,
                SpeakerRole::RightTopFront,
                SpeakerRole::LeftTopRear,
                SpeakerRole::RightTopRear,
            ],
            Self::Atmos916 => vec![
                SpeakerRole::Left,
                SpeakerRole::Right,
                SpeakerRole::Center,
                SpeakerRole::Lfe,
                SpeakerRole::LeftWide,
                SpeakerRole::RightWide,
                SpeakerRole::LeftSurround,
                SpeakerRole::RightSurround,
                SpeakerRole::LeftRearSurround,
                SpeakerRole::RightRearSurround,
                SpeakerRole::LeftTopFront,
                SpeakerRole::RightTopFront,
                SpeakerRole::LeftTopMiddle,
                SpeakerRole::RightTopMiddle,
                SpeakerRole::LeftTopRear,
                SpeakerRole::RightTopRear,
            ],
            Self::Custom3d => Vec::new(),
        }
    }

    pub fn min_channel_count(&self) -> usize {
        match self {
            Self::Custom3d => 1,
            other => other.required_roles().len(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerRole {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRearSurround,
    RightRearSurround,
    LeftWide,
    RightWide,
    LeftTopFront,
    RightTopFront,
    LeftTopMiddle,
    RightTopMiddle,
    LeftTopRear,
    RightTopRear,
    Custom(String),
}

impl SpeakerRole {
    pub fn label_zh(&self) -> String {
        match self {
            Self::Left => String::from("左主声道"),
            Self::Right => String::from("右主声道"),
            Self::Center => String::from("中置声道"),
            Self::Lfe => String::from("低频效果声道"),
            Self::LeftSurround => String::from("左环绕声道"),
            Self::RightSurround => String::from("右环绕声道"),
            Self::LeftRearSurround => String::from("左后环绕声道"),
            Self::RightRearSurround => String::from("右后环绕声道"),
            Self::LeftWide => String::from("左宽声道"),
            Self::RightWide => String::from("右宽声道"),
            Self::LeftTopFront => String::from("左前天空声道"),
            Self::RightTopFront => String::from("右前天空声道"),
            Self::LeftTopMiddle => String::from("左中天空声道"),
            Self::RightTopMiddle => String::from("右中天空声道"),
            Self::LeftTopRear => String::from("左后天空声道"),
            Self::RightTopRear => String::from("右后天空声道"),
            Self::Custom(name) => format!("自定义声道({})", name),
        }
    }

    pub fn standard_angles_deg(&self) -> Option<(f64, f64)> {
        match self {
            Self::Left => Some((-30.0, 0.0)),
            Self::Right => Some((30.0, 0.0)),
            Self::Center => Some((0.0, 0.0)),
            Self::Lfe => Some((15.0, -5.0)),
            Self::LeftWide => Some((-60.0, 0.0)),
            Self::RightWide => Some((60.0, 0.0)),
            Self::LeftSurround => Some((-110.0, 0.0)),
            Self::RightSurround => Some((110.0, 0.0)),
            Self::LeftRearSurround => Some((-145.0, 0.0)),
            Self::RightRearSurround => Some((145.0, 0.0)),
            Self::LeftTopFront => Some((-45.0, 45.0)),
            Self::RightTopFront => Some((45.0, 45.0)),
            Self::LeftTopMiddle => Some((-90.0, 45.0)),
            Self::RightTopMiddle => Some((90.0, 45.0)),
            Self::LeftTopRear => Some((-135.0, 45.0)),
            Self::RightTopRear => Some((135.0, 45.0)),
            Self::Custom(_) => None,
        }
    }

    pub fn is_custom(&self) -> bool {
        matches!(self, Self::Custom(_))
    }

    fn code_tag(&self) -> u8 {
        match self {
            Self::Left => 1,
            Self::Right => 2,
            Self::Center => 3,
            Self::Lfe => 4,
            Self::LeftSurround => 5,
            Self::RightSurround => 6,
            Self::LeftRearSurround => 7,
            Self::RightRearSurround => 8,
            Self::LeftWide => 9,
            Self::RightWide => 10,
            Self::LeftTopFront => 11,
            Self::RightTopFront => 12,
            Self::LeftTopMiddle => 13,
            Self::RightTopMiddle => 14,
            Self::LeftTopRear => 15,
            Self::RightTopRear => 16,
            Self::Custom(_) => 99,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpeakerPosition {
    Cartesian(Vec3),
    SphericalRelativeToOrigin(SphericalCoord),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerChannelDescriptor {
    pub channel_id: String,
    pub role: SpeakerRole,
    pub position: SpeakerPosition,
    pub is_lfe: bool,
    pub nominal_sensitivity_db_spl: f64,
    pub measured_spl_db: f64,
    pub polarity_inverted: bool,
    pub intrinsic_latency_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignmentReferenceMode {
    AllSpeakers,
    MainSpeakersOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FractionalDelayBudget {
    pub max_total_delay_ms: f64,
    pub max_integer_samples: u64,
    pub allpass_order: u8,
    pub min_fractional_threshold_samples: f64,
    pub max_residual_phase_error_deg: f64,
    pub fail_on_budget_exceeded: bool,
}

impl FractionalDelayBudget {
    pub fn standard() -> Self {
        Self {
            max_total_delay_ms: 50.0,
            max_integer_samples: 8192,
            allpass_order: 2,
            min_fractional_threshold_samples: 0.01,
            max_residual_phase_error_deg: 5.0,
            fail_on_budget_exceeded: false,
        }
    }

    pub fn validate(&self) -> Result<(), AlignmentError> {
        if !self.max_total_delay_ms.is_finite() || self.max_total_delay_ms <= 0.0 {
            return Err(AlignmentError::InvalidFractionalDelayBudget {
                detail: String::from("最大总延迟上限必须为正有限数值"),
            });
        }
        if self.max_integer_samples == 0 {
            return Err(AlignmentError::InvalidFractionalDelayBudget {
                detail: String::from("最大整数采样延迟缓冲必须大于零"),
            });
        }
        if self.allpass_order == 0 || self.allpass_order > 8 {
            return Err(AlignmentError::InvalidFractionalDelayBudget {
                detail: String::from("全通分数延迟滤波器阶数必须在 1 至 8 之间"),
            });
        }
        if !self.min_fractional_threshold_samples.is_finite()
            || self.min_fractional_threshold_samples < 0.0
            || self.min_fractional_threshold_samples >= 1.0
        {
            return Err(AlignmentError::InvalidFractionalDelayBudget {
                detail: String::from("分数延迟启用阈值必须在 0.0 至 1.0 采样点之间"),
            });
        }
        if !self.max_residual_phase_error_deg.is_finite()
            || self.max_residual_phase_error_deg <= 0.0
        {
            return Err(AlignmentError::InvalidFractionalDelayBudget {
                detail: String::from("允许残余相位误差必须为正有限数值"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubwooferPhaseConfig {
    pub crossover_hz: f64,
    pub fine_delay_search_max_ms: f64,
    pub fine_delay_step_ms: f64,
    pub inversion_threshold_deg: f64,
}

impl SubwooferPhaseConfig {
    pub fn standard() -> Self {
        Self {
            crossover_hz: default_subwoofer_crossover_hz(),
            fine_delay_search_max_ms: 12.5,
            fine_delay_step_ms: 0.05,
            inversion_threshold_deg: 90.0,
        }
    }

    pub fn validate(&self) -> Result<(), AlignmentError> {
        if !self.crossover_hz.is_finite() || self.crossover_hz < 20.0 || self.crossover_hz > 300.0 {
            return Err(AlignmentError::InvalidSubwooferConfig {
                detail: String::from("分频点频率必须在 20.0 至 300.0 赫兹之间"),
            });
        }
        if !self.fine_delay_search_max_ms.is_finite()
            || self.fine_delay_search_max_ms <= 0.0
            || self.fine_delay_search_max_ms > 50.0
        {
            return Err(AlignmentError::InvalidSubwooferConfig {
                detail: String::from("微调延迟搜索上限必须在 0.0 至 50.0 毫秒之间"),
            });
        }
        if !self.fine_delay_step_ms.is_finite()
            || self.fine_delay_step_ms <= 0.0
            || self.fine_delay_step_ms > self.fine_delay_search_max_ms
        {
            return Err(AlignmentError::InvalidSubwooferConfig {
                detail: String::from("微调延迟搜索步长必须为正且不超过搜索上限"),
            });
        }
        if !self.inversion_threshold_deg.is_finite()
            || self.inversion_threshold_deg < 45.0
            || self.inversion_threshold_deg > 175.0
        {
            return Err(AlignmentError::InvalidSubwooferConfig {
                detail: String::from("反相判定相位阈值必须在 45.0 至 175.0 度之间"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SplCalibrationConfig {
    pub target_reference_spl_db: f64,
    pub lfe_inband_offset_db: f64,
    pub max_safe_boost_db: f64,
    pub max_safe_cut_db: f64,
    pub nominal_headroom_db: f64,
    pub min_safe_headroom_db: f64,
}

impl SplCalibrationConfig {
    pub fn nearfield_79db() -> Self {
        Self {
            target_reference_spl_db: default_reference_spl_nearfield_db(),
            lfe_inband_offset_db: default_lfe_inband_offset_db(),
            max_safe_boost_db: 6.0,
            max_safe_cut_db: -18.0,
            nominal_headroom_db: 20.0,
            min_safe_headroom_db: 15.0,
        }
    }

    pub fn cinema_85db() -> Self {
        Self {
            target_reference_spl_db: default_reference_spl_cinema_db(),
            lfe_inband_offset_db: default_lfe_inband_offset_db(),
            max_safe_boost_db: 6.0,
            max_safe_cut_db: -18.0,
            nominal_headroom_db: 20.0,
            min_safe_headroom_db: 15.0,
        }
    }

    pub fn validate(&self) -> Result<(), AlignmentError> {
        if !self.target_reference_spl_db.is_finite()
            || self.target_reference_spl_db < 50.0
            || self.target_reference_spl_db > 110.0
        {
            return Err(AlignmentError::InvalidSplConfig {
                detail: String::from("目标参考声压级必须在 50.0 至 110.0 分贝之间"),
            });
        }
        if !self.lfe_inband_offset_db.is_finite()
            || self.lfe_inband_offset_db < -10.0
            || self.lfe_inband_offset_db > 20.0
        {
            return Err(AlignmentError::InvalidSplConfig {
                detail: String::from("低频效果声道带内偏移必须在 -10.0 至 20.0 分贝之间"),
            });
        }
        if !self.max_safe_boost_db.is_finite() || self.max_safe_boost_db < 0.0 {
            return Err(AlignmentError::InvalidSplConfig {
                detail: String::from("最大安全增益补偿必须为非负有限数值"),
            });
        }
        if !self.max_safe_cut_db.is_finite() || self.max_safe_cut_db > 0.0 {
            return Err(AlignmentError::InvalidSplConfig {
                detail: String::from("最大安全衰减补偿必须为非正有限数值"),
            });
        }
        if !self.nominal_headroom_db.is_finite() || self.nominal_headroom_db <= 0.0 {
            return Err(AlignmentError::InvalidSplConfig {
                detail: String::from("标称动态余量必须为正有限数值"),
            });
        }
        if !self.min_safe_headroom_db.is_finite()
            || self.min_safe_headroom_db < 0.0
            || self.min_safe_headroom_db > self.nominal_headroom_db
        {
            return Err(AlignmentError::InvalidSplConfig {
                detail: String::from("最小安全余量必须介于 0.0 与标称动态余量之间"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SymmetryAuditThresholds {
    pub max_distance_delta_m: f64,
    pub max_azimuth_delta_deg: f64,
    pub max_elevation_delta_deg: f64,
    pub max_spl_delta_db: f64,
}

impl SymmetryAuditThresholds {
    pub fn standard() -> Self {
        Self {
            max_distance_delta_m: 0.05,
            max_azimuth_delta_deg: 2.5,
            max_elevation_delta_deg: 2.5,
            max_spl_delta_db: 1.5,
        }
    }

    pub fn validate(&self) -> Result<(), AlignmentError> {
        if !self.max_distance_delta_m.is_finite() || self.max_distance_delta_m < 0.0 {
            return Err(AlignmentError::InvalidSymmetryThreshold {
                detail: String::from("最大允许距离偏差必须为非负有限数值"),
            });
        }
        if !self.max_azimuth_delta_deg.is_finite() || self.max_azimuth_delta_deg < 0.0 {
            return Err(AlignmentError::InvalidSymmetryThreshold {
                detail: String::from("最大允许方位角偏差必须为非负有限数值"),
            });
        }
        if !self.max_elevation_delta_deg.is_finite() || self.max_elevation_delta_deg < 0.0 {
            return Err(AlignmentError::InvalidSymmetryThreshold {
                detail: String::from("最大允许仰角偏差必须为非负有限数值"),
            });
        }
        if !self.max_spl_delta_db.is_finite() || self.max_spl_delta_db < 0.0 {
            return Err(AlignmentError::InvalidSymmetryThreshold {
                detail: String::from("最大允许电平偏差必须为非负有限数值"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerArrayCalibrationSpec {
    pub layout_preset: ArrayLayoutPreset,
    pub sweet_spot: SweetSpotSpec,
    pub environment: AcousticEnvironment,
    pub sample_rate_hz: u32,
    pub reference_mode: AlignmentReferenceMode,
    pub delay_budget: FractionalDelayBudget,
    pub subwoofer_phase: SubwooferPhaseConfig,
    pub spl_config: SplCalibrationConfig,
    pub symmetry_thresholds: SymmetryAuditThresholds,
    pub speakers: Vec<SpeakerChannelDescriptor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelAlignmentResult {
    pub channel_id: String,
    pub role: SpeakerRole,
    pub is_lfe: bool,
    pub cartesian_position: Vec3,
    pub relative_spherical: SphericalCoord,
    pub distance_to_sweet_spot_m: f64,
    pub acoustic_toa_ms: f64,
    pub total_toa_ms: f64,
    pub alignment_delay_ms: f64,
    pub alignment_delay_us: f64,
    pub total_delay_samples: f64,
    pub integer_delay_samples: u64,
    pub fractional_delay_samples: f64,
    pub needs_allpass_fractional_filter: bool,
    pub estimated_allpass_phase_error_deg: f64,
    pub delay_budget_exceeded: bool,
    pub target_spl_db: f64,
    pub raw_spl_trim_db: f64,
    pub applied_spl_trim_db: f64,
    pub boost_clamped: bool,
    pub cut_clamped: bool,
    pub projected_spl_db: f64,
    pub remaining_headroom_db: f64,
    pub headroom_warning: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubwooferPhaseAlignment {
    pub channel_id: String,
    pub crossover_hz: f64,
    pub relative_delay_to_mains_ms: f64,
    pub initial_phase_diff_deg: f64,
    pub recommend_polarity_invert: bool,
    pub optimal_fine_delay_ms: f64,
    pub optimal_invert_polarity: bool,
    pub residual_phase_error_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SymmetryPairAudit {
    pub left_channel_id: String,
    pub right_channel_id: String,
    pub left_role: SpeakerRole,
    pub right_role: SpeakerRole,
    pub distance_delta_m: f64,
    pub azimuth_mirror_delta_deg: f64,
    pub elevation_delta_deg: f64,
    pub spl_delta_db: f64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WarningCategory {
    DelayBudgetOverflow,
    FractionalPhaseError,
    SplBoostClamped,
    SplCutClamped,
    ClippingHeadroomRisk,
    SubwooferPolarityInversionRecommended,
    SymmetryDeviation,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentWarning {
    pub category: WarningCategory,
    pub channel_id: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerArrayCalibrationReport {
    pub layout_preset: ArrayLayoutPreset,
    pub effective_sweet_spot: Vec3,
    pub listening_zone_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: u32,
    pub reference_channel_id: String,
    pub reference_max_toa_ms: f64,
    pub channel_results: BTreeMap<String, ChannelAlignmentResult>,
    pub subwoofer_phase_results: BTreeMap<String, SubwooferPhaseAlignment>,
    pub symmetry_audits: Vec<SymmetryPairAudit>,
    pub warnings: Vec<AlignmentWarning>,
    pub config_fingerprint_fnv1a64: u64,
    pub config_fingerprint_hex: String,
}

pub fn build_preset_template(
    preset: ArrayLayoutPreset,
    nominal_radius_m: f64,
    target_spl_db: f64,
) -> Result<Vec<SpeakerChannelDescriptor>, AlignmentError> {
    if !nominal_radius_m.is_finite() || nominal_radius_m <= 0.0 {
        return Err(AlignmentError::InvalidSpeakerDistance {
            channel_id: String::from("预设模板"),
            distance_m: nominal_radius_m,
        });
    }
    if !target_spl_db.is_finite() || target_spl_db < 30.0 || target_spl_db > 130.0 {
        return Err(AlignmentError::InvalidMeasuredSpl {
            channel_id: String::from("预设模板"),
            measured_spl_db: target_spl_db,
        });
    }
    let roles = if preset == ArrayLayoutPreset::Custom3d {
        vec![SpeakerRole::Left, SpeakerRole::Right]
    } else {
        preset.required_roles()
    };
    let mut list = Vec::with_capacity(roles.len());
    for (idx, role) in roles.into_iter().enumerate() {
        let (az, el) = role.standard_angles_deg().unwrap_or((0.0, 0.0));
        let is_lfe = role == SpeakerRole::Lfe;
        let measured = if is_lfe {
            target_spl_db + default_lfe_inband_offset_db()
        } else {
            target_spl_db
        };
        let channel_id = format!("CH{:02}_{}", idx + 1, preset_role_code(&role));
        list.push(SpeakerChannelDescriptor {
            channel_id,
            role,
            position: SpeakerPosition::SphericalRelativeToOrigin(SphericalCoord {
                azimuth_deg: az,
                elevation_deg: el,
                distance_m: nominal_radius_m,
            }),
            is_lfe,
            nominal_sensitivity_db_spl: 88.0,
            measured_spl_db: measured,
            polarity_inverted: false,
            intrinsic_latency_ms: 0.0,
        });
    }
    Ok(list)
}

fn preset_role_code(role: &SpeakerRole) -> &'static str {
    match role {
        SpeakerRole::Left => "L",
        SpeakerRole::Right => "R",
        SpeakerRole::Center => "C",
        SpeakerRole::Lfe => "LFE",
        SpeakerRole::LeftSurround => "LS",
        SpeakerRole::RightSurround => "RS",
        SpeakerRole::LeftRearSurround => "LRS",
        SpeakerRole::RightRearSurround => "RRS",
        SpeakerRole::LeftWide => "LW",
        SpeakerRole::RightWide => "RW",
        SpeakerRole::LeftTopFront => "LTF",
        SpeakerRole::RightTopFront => "RTF",
        SpeakerRole::LeftTopMiddle => "LTM",
        SpeakerRole::RightTopMiddle => "RTM",
        SpeakerRole::LeftTopRear => "LTR",
        SpeakerRole::RightTopRear => "RTR",
        SpeakerRole::Custom(_) => "CUSTOM",
    }
}

fn standard_mirror_pairs() -> Vec<(SpeakerRole, SpeakerRole)> {
    vec![
        (SpeakerRole::Left, SpeakerRole::Right),
        (SpeakerRole::LeftWide, SpeakerRole::RightWide),
        (SpeakerRole::LeftSurround, SpeakerRole::RightSurround),
        (
            SpeakerRole::LeftRearSurround,
            SpeakerRole::RightRearSurround,
        ),
        (SpeakerRole::LeftTopFront, SpeakerRole::RightTopFront),
        (SpeakerRole::LeftTopMiddle, SpeakerRole::RightTopMiddle),
        (SpeakerRole::LeftTopRear, SpeakerRole::RightTopRear),
    ]
}

fn wrap_phase_deg(phase_deg: f64) -> f64 {
    let mut wrapped = (phase_deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped <= -180.0 {
        wrapped += 360.0;
    }
    wrapped
}

fn estimate_allpass_phase_error_deg(
    fractional_samples: f64,
    allpass_order: u8,
    reference_freq_hz: f64,
    sample_rate_hz: u32,
) -> f64 {
    if fractional_samples <= 1e-9 {
        return 0.0;
    }
    let normalized_omega = (reference_freq_hz / (sample_rate_hz as f64)).clamp(0.0, 0.5);
    let dist_from_half = (fractional_samples - 0.5).abs();
    let base_scale = 1.0 - dist_from_half * 0.5;
    let order_attenuation = 1.0 / (f64::from(allpass_order) * f64::from(allpass_order));
    let error_deg = 360.0 * normalized_omega * normalized_omega * base_scale * order_attenuation;
    error_deg.max(0.0)
}

fn normalize_f64_bits(val: f64) -> u64 {
    if val == 0.0 {
        0.0_f64.to_bits()
    } else {
        val.to_bits()
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime = fnv1a64_prime();
    for b in bytes {
        *hash ^= u64::from(*b);
        *hash = hash.wrapping_mul(prime);
    }
}

fn fnv1a_update_f64(hash: &mut u64, val: f64) {
    fnv1a_update(hash, &normalize_f64_bits(val).to_le_bytes());
}

fn fnv1a_update_str(hash: &mut u64, text: &str) {
    fnv1a_update(hash, &(text.len() as u64).to_le_bytes());
    fnv1a_update(hash, text.as_bytes());
}

pub fn compute_config_fingerprint_fnv1a64(spec: &SpeakerArrayCalibrationSpec) -> u64 {
    let mut hash = fnv1a64_offset_basis();
    fnv1a_update(&mut hash, &[spec.layout_preset as u8]);
    match &spec.sweet_spot {
        SweetSpotSpec::Single(pos) => {
            fnv1a_update(&mut hash, &[1]);
            fnv1a_update_f64(&mut hash, pos.x_m);
            fnv1a_update_f64(&mut hash, pos.y_m);
            fnv1a_update_f64(&mut hash, pos.z_m);
        }
        SweetSpotSpec::WeightedMultiPoint(points) => {
            fnv1a_update(&mut hash, &[2]);
            let mut sorted_pts: BTreeMap<&str, &ListeningPoint> = BTreeMap::new();
            for pt in points {
                sorted_pts.insert(pt.id.as_str(), pt);
            }
            for (id, pt) in sorted_pts {
                fnv1a_update_str(&mut hash, id);
                fnv1a_update_f64(&mut hash, pt.position.x_m);
                fnv1a_update_f64(&mut hash, pt.position.y_m);
                fnv1a_update_f64(&mut hash, pt.position.z_m);
                fnv1a_update_f64(&mut hash, pt.weight);
            }
        }
    }
    fnv1a_update_f64(&mut hash, spec.environment.temperature_celsius);
    fnv1a_update_f64(&mut hash, spec.environment.relative_humidity_percent);
    fnv1a_update_f64(&mut hash, spec.environment.atmospheric_pressure_kpa);
    fnv1a_update(&mut hash, &spec.sample_rate_hz.to_le_bytes());
    let ref_mode_byte = match spec.reference_mode {
        AlignmentReferenceMode::AllSpeakers => 1,
        AlignmentReferenceMode::MainSpeakersOnly => 2,
    };
    fnv1a_update(&mut hash, &[ref_mode_byte]);
    fnv1a_update_f64(&mut hash, spec.delay_budget.max_total_delay_ms);
    fnv1a_update(
        &mut hash,
        &spec.delay_budget.max_integer_samples.to_le_bytes(),
    );
    fnv1a_update(&mut hash, &[spec.delay_budget.allpass_order]);
    fnv1a_update_f64(
        &mut hash,
        spec.delay_budget.min_fractional_threshold_samples,
    );
    fnv1a_update_f64(&mut hash, spec.delay_budget.max_residual_phase_error_deg);
    fnv1a_update(
        &mut hash,
        &[u8::from(spec.delay_budget.fail_on_budget_exceeded)],
    );
    fnv1a_update_f64(&mut hash, spec.subwoofer_phase.crossover_hz);
    fnv1a_update_f64(&mut hash, spec.subwoofer_phase.fine_delay_search_max_ms);
    fnv1a_update_f64(&mut hash, spec.subwoofer_phase.fine_delay_step_ms);
    fnv1a_update_f64(&mut hash, spec.subwoofer_phase.inversion_threshold_deg);
    fnv1a_update_f64(&mut hash, spec.spl_config.target_reference_spl_db);
    fnv1a_update_f64(&mut hash, spec.spl_config.lfe_inband_offset_db);
    fnv1a_update_f64(&mut hash, spec.spl_config.max_safe_boost_db);
    fnv1a_update_f64(&mut hash, spec.spl_config.max_safe_cut_db);
    fnv1a_update_f64(&mut hash, spec.spl_config.nominal_headroom_db);
    fnv1a_update_f64(&mut hash, spec.spl_config.min_safe_headroom_db);
    fnv1a_update_f64(&mut hash, spec.symmetry_thresholds.max_distance_delta_m);
    fnv1a_update_f64(&mut hash, spec.symmetry_thresholds.max_azimuth_delta_deg);
    fnv1a_update_f64(&mut hash, spec.symmetry_thresholds.max_elevation_delta_deg);
    fnv1a_update_f64(&mut hash, spec.symmetry_thresholds.max_spl_delta_db);

    let mut ordered_speakers: BTreeMap<&str, &SpeakerChannelDescriptor> = BTreeMap::new();
    for spk in &spec.speakers {
        ordered_speakers.insert(spk.channel_id.as_str(), spk);
    }
    for (cid, spk) in ordered_speakers {
        fnv1a_update_str(&mut hash, cid);
        fnv1a_update(&mut hash, &[spk.role.code_tag()]);
        if let SpeakerRole::Custom(custom_name) = &spk.role {
            fnv1a_update_str(&mut hash, custom_name);
        }
        match spk.position {
            SpeakerPosition::Cartesian(v) => {
                fnv1a_update(&mut hash, &[1]);
                fnv1a_update_f64(&mut hash, v.x_m);
                fnv1a_update_f64(&mut hash, v.y_m);
                fnv1a_update_f64(&mut hash, v.z_m);
            }
            SpeakerPosition::SphericalRelativeToOrigin(s) => {
                fnv1a_update(&mut hash, &[2]);
                fnv1a_update_f64(&mut hash, s.azimuth_deg);
                fnv1a_update_f64(&mut hash, s.elevation_deg);
                fnv1a_update_f64(&mut hash, s.distance_m);
            }
        }
        fnv1a_update(&mut hash, &[u8::from(spk.is_lfe)]);
        fnv1a_update_f64(&mut hash, spk.nominal_sensitivity_db_spl);
        fnv1a_update_f64(&mut hash, spk.measured_spl_db);
        fnv1a_update(&mut hash, &[u8::from(spk.polarity_inverted)]);
        fnv1a_update_f64(&mut hash, spk.intrinsic_latency_ms);
    }
    hash
}

fn validate_and_resolve_speakers(
    spec: &SpeakerArrayCalibrationSpec,
    effective_sweet_spot: Vec3,
    speed_of_sound_mps: f64,
) -> Result<BTreeMap<String, ResolvedSpeaker>, AlignmentError> {
    if spec.speakers.is_empty() {
        return Err(AlignmentError::EmptySpeakerArray);
    }
    let min_channels = spec.layout_preset.min_channel_count();
    if spec.speakers.len() < min_channels {
        return Err(AlignmentError::InsufficientChannelCount {
            preset_label: String::from(spec.layout_preset.label_zh()),
            expected_min: min_channels,
            actual: spec.speakers.len(),
        });
    }

    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    let mut seen_standard_roles: BTreeSet<SpeakerRole> = BTreeSet::new();
    let mut resolved: BTreeMap<String, ResolvedSpeaker> = BTreeMap::new();

    for spk in &spec.speakers {
        if spk.channel_id.trim().is_empty() {
            return Err(AlignmentError::EmptyChannelId);
        }
        if !seen_ids.insert(spk.channel_id.clone()) {
            return Err(AlignmentError::DuplicateChannelId {
                channel_id: spk.channel_id.clone(),
            });
        }
        if !spk.role.is_custom() && !seen_standard_roles.insert(spk.role.clone()) {
            return Err(AlignmentError::DuplicateStandardRole {
                role_label: spk.role.label_zh(),
            });
        }
        if (spk.role == SpeakerRole::Lfe) != spk.is_lfe {
            return Err(AlignmentError::LfeRoleMismatch {
                channel_id: spk.channel_id.clone(),
            });
        }
        if !spk.nominal_sensitivity_db_spl.is_finite()
            || spk.nominal_sensitivity_db_spl < 60.0
            || spk.nominal_sensitivity_db_spl > 130.0
        {
            return Err(AlignmentError::InvalidSensitivity {
                channel_id: spk.channel_id.clone(),
                sensitivity_db: spk.nominal_sensitivity_db_spl,
            });
        }
        if !spk.measured_spl_db.is_finite()
            || spk.measured_spl_db < 30.0
            || spk.measured_spl_db > 130.0
        {
            return Err(AlignmentError::InvalidMeasuredSpl {
                channel_id: spk.channel_id.clone(),
                measured_spl_db: spk.measured_spl_db,
            });
        }
        if !spk.intrinsic_latency_ms.is_finite() || spk.intrinsic_latency_ms < 0.0 {
            return Err(AlignmentError::InvalidIntrinsicLatency {
                channel_id: spk.channel_id.clone(),
                latency_ms: spk.intrinsic_latency_ms,
            });
        }

        let cartesian = match spk.position {
            SpeakerPosition::Cartesian(v) => {
                v.validate()?;
                v
            }
            SpeakerPosition::SphericalRelativeToOrigin(s) => {
                if !s.azimuth_deg.is_finite() {
                    return Err(AlignmentError::InvalidCoordinate {
                        field: String::from("方位角"),
                    });
                }
                if !s.elevation_deg.is_finite() || s.elevation_deg < -90.0 || s.elevation_deg > 90.0
                {
                    return Err(AlignmentError::InvalidElevation {
                        channel_id: spk.channel_id.clone(),
                        elevation_deg: s.elevation_deg,
                    });
                }
                if !s.distance_m.is_finite() || s.distance_m <= 0.0 {
                    return Err(AlignmentError::InvalidSpeakerDistance {
                        channel_id: spk.channel_id.clone(),
                        distance_m: s.distance_m,
                    });
                }
                s.to_cartesian(Vec3::origin())
            }
        };

        let distance_m = cartesian.distance_to(effective_sweet_spot);
        if distance_m <= 1e-6 {
            return Err(AlignmentError::SpeakerAtSweetSpot {
                channel_id: spk.channel_id.clone(),
            });
        }
        let relative_spherical = SphericalCoord::from_cartesian(cartesian, effective_sweet_spot);
        let acoustic_toa_ms = (distance_m / speed_of_sound_mps) * 1000.0;
        let total_toa_ms = acoustic_toa_ms + spk.intrinsic_latency_ms;

        resolved.insert(
            spk.channel_id.clone(),
            ResolvedSpeaker {
                descriptor: spk.clone(),
                cartesian,
                relative_spherical,
                distance_m,
                acoustic_toa_ms,
                total_toa_ms,
            },
        );
    }

    for required_role in spec.layout_preset.required_roles() {
        if !seen_standard_roles.contains(&required_role) {
            return Err(AlignmentError::MissingRequiredPresetRole {
                preset_label: String::from(spec.layout_preset.label_zh()),
                role_label: required_role.label_zh(),
            });
        }
    }

    Ok(resolved)
}

struct ResolvedSpeaker {
    descriptor: SpeakerChannelDescriptor,
    cartesian: Vec3,
    relative_spherical: SphericalCoord,
    distance_m: f64,
    acoustic_toa_ms: f64,
    total_toa_ms: f64,
}

fn evaluate_subwoofer_phase(
    sub: &ResolvedSpeaker,
    mains_reference_toa_ms: f64,
    config: &SubwooferPhaseConfig,
) -> SubwooferPhaseAlignment {
    let period_ms = 1000.0 / config.crossover_hz;
    let relative_delay_to_mains_ms = mains_reference_toa_ms - sub.total_toa_ms;
    let polarity_offset_deg = if sub.descriptor.polarity_inverted {
        180.0
    } else {
        0.0
    };
    let initial_phase_diff_deg =
        wrap_phase_deg((relative_delay_to_mains_ms / period_ms) * 360.0 + polarity_offset_deg);
    let recommend_polarity_invert = initial_phase_diff_deg.abs() > config.inversion_threshold_deg;

    let total_steps = (config.fine_delay_search_max_ms / config.fine_delay_step_ms).ceil() as u64;
    let mut best_delay_ms = 0.0_f64;
    let mut best_invert = false;
    let mut best_abs_err = f64::INFINITY;

    for invert_candidate in [false, true] {
        let extra_polarity_deg = if invert_candidate { 180.0 } else { 0.0 };
        for step in 0..=total_steps {
            let candidate_delay_ms =
                (step as f64 * config.fine_delay_step_ms).min(config.fine_delay_search_max_ms);
            let net_delay_ms = relative_delay_to_mains_ms - candidate_delay_ms;
            let phase_err = wrap_phase_deg(
                (net_delay_ms / period_ms) * 360.0 + polarity_offset_deg + extra_polarity_deg,
            )
            .abs();
            let strictly_better = phase_err + 1e-6 < best_abs_err;
            let tie_shorter_delay = (phase_err - best_abs_err).abs() <= 1e-6
                && candidate_delay_ms + 1e-9 < best_delay_ms;
            if strictly_better || tie_shorter_delay {
                best_abs_err = phase_err;
                best_delay_ms = candidate_delay_ms;
                best_invert = invert_candidate;
            }
        }
    }

    SubwooferPhaseAlignment {
        channel_id: sub.descriptor.channel_id.clone(),
        crossover_hz: config.crossover_hz,
        relative_delay_to_mains_ms,
        initial_phase_diff_deg,
        recommend_polarity_invert,
        optimal_fine_delay_ms: best_delay_ms,
        optimal_invert_polarity: best_invert,
        residual_phase_error_deg: best_abs_err,
    }
}

pub fn calibrate_speaker_array(
    spec: &SpeakerArrayCalibrationSpec,
) -> Result<SpeakerArrayCalibrationReport, AlignmentError> {
    if spec.sample_rate_hz < 8000 || spec.sample_rate_hz > 768_000 {
        return Err(AlignmentError::InvalidSampleRate {
            sample_rate_hz: spec.sample_rate_hz,
        });
    }
    spec.delay_budget.validate()?;
    spec.subwoofer_phase.validate()?;
    spec.spl_config.validate()?;
    spec.symmetry_thresholds.validate()?;

    let (effective_sweet_spot, listening_zone_radius_m) =
        spec.sweet_spot.effective_position_and_radius()?;
    let speed_of_sound_mps = spec.environment.speed_of_sound_mps()?;
    let resolved = validate_and_resolve_speakers(spec, effective_sweet_spot, speed_of_sound_mps)?;

    let mut reference_channel_id = String::new();
    let mut reference_max_toa_ms = -1.0_f64;
    let mut mains_max_toa_ms = -1.0_f64;

    for (cid, item) in &resolved {
        if !item.descriptor.is_lfe && item.total_toa_ms > mains_max_toa_ms {
            mains_max_toa_ms = item.total_toa_ms;
        }
        let eligible = match spec.reference_mode {
            AlignmentReferenceMode::AllSpeakers => true,
            AlignmentReferenceMode::MainSpeakersOnly => !item.descriptor.is_lfe,
        };
        if eligible && item.total_toa_ms > reference_max_toa_ms {
            reference_max_toa_ms = item.total_toa_ms;
            reference_channel_id = cid.clone();
        }
    }

    if reference_max_toa_ms < 0.0 {
        for (cid, item) in &resolved {
            if item.total_toa_ms > reference_max_toa_ms {
                reference_max_toa_ms = item.total_toa_ms;
                reference_channel_id = cid.clone();
            }
        }
    }
    if mains_max_toa_ms < 0.0 {
        mains_max_toa_ms = reference_max_toa_ms;
    }

    let mut channel_results: BTreeMap<String, ChannelAlignmentResult> = BTreeMap::new();
    let mut subwoofer_phase_results: BTreeMap<String, SubwooferPhaseAlignment> = BTreeMap::new();
    let mut warnings: Vec<AlignmentWarning> = Vec::new();
    let mut role_to_channel: BTreeMap<SpeakerRole, String> = BTreeMap::new();

    for (cid, item) in &resolved {
        if !item.descriptor.role.is_custom() {
            role_to_channel.insert(item.descriptor.role.clone(), cid.clone());
        }

        let alignment_delay_ms = if cid == &reference_channel_id {
            0.0
        } else {
            (reference_max_toa_ms - item.total_toa_ms).max(0.0)
        };
        let alignment_delay_us = alignment_delay_ms * 1000.0;
        let total_delay_samples = alignment_delay_ms * (spec.sample_rate_hz as f64) / 1000.0;
        let integer_delay_samples = total_delay_samples.floor() as u64;
        let fractional_delay_samples =
            (total_delay_samples - (integer_delay_samples as f64)).max(0.0);
        let needs_allpass_fractional_filter =
            fractional_delay_samples >= spec.delay_budget.min_fractional_threshold_samples;
        let estimated_allpass_phase_error_deg = if needs_allpass_fractional_filter {
            estimate_allpass_phase_error_deg(
                fractional_delay_samples,
                spec.delay_budget.allpass_order,
                10_000.0,
                spec.sample_rate_hz,
            )
        } else {
            0.0
        };

        let delay_budget_exceeded = alignment_delay_ms > spec.delay_budget.max_total_delay_ms
            || integer_delay_samples > spec.delay_budget.max_integer_samples;

        if delay_budget_exceeded {
            if spec.delay_budget.fail_on_budget_exceeded {
                return Err(AlignmentError::DelayBudgetExceeded {
                    channel_id: cid.clone(),
                    required_ms: alignment_delay_ms,
                    max_allowed_ms: spec.delay_budget.max_total_delay_ms,
                });
            }
            warnings.push(AlignmentWarning {
                category: WarningCategory::DelayBudgetOverflow,
                channel_id: cid.clone(),
                message_zh: format!(
                    "通道「{}」所需对齐延迟 {:.3} 毫秒（{} 整数采样点）超出延迟预算上限",
                    cid, alignment_delay_ms, integer_delay_samples
                ),
            });
        }

        if needs_allpass_fractional_filter
            && estimated_allpass_phase_error_deg > spec.delay_budget.max_residual_phase_error_deg
        {
            warnings.push(AlignmentWarning {
                category: WarningCategory::FractionalPhaseError,
                channel_id: cid.clone(),
                message_zh: format!(
                    "通道「{}」分数延迟估算残余相位误差 {:.2} 度超过容差 {:.2} 度",
                    cid,
                    estimated_allpass_phase_error_deg,
                    spec.delay_budget.max_residual_phase_error_deg
                ),
            });
        }

        let target_spl_db = if item.descriptor.is_lfe {
            spec.spl_config.target_reference_spl_db + spec.spl_config.lfe_inband_offset_db
        } else {
            spec.spl_config.target_reference_spl_db
        };
        let raw_spl_trim_db = target_spl_db - item.descriptor.measured_spl_db;
        let boost_clamped = raw_spl_trim_db > spec.spl_config.max_safe_boost_db;
        let cut_clamped = raw_spl_trim_db < spec.spl_config.max_safe_cut_db;
        let applied_spl_trim_db = raw_spl_trim_db.clamp(
            spec.spl_config.max_safe_cut_db,
            spec.spl_config.max_safe_boost_db,
        );
        let projected_spl_db = item.descriptor.measured_spl_db + applied_spl_trim_db;
        let remaining_headroom_db =
            spec.spl_config.nominal_headroom_db - applied_spl_trim_db.max(0.0);
        let headroom_warning =
            remaining_headroom_db < spec.spl_config.min_safe_headroom_db || boost_clamped;

        if boost_clamped {
            warnings.push(AlignmentWarning {
                category: WarningCategory::SplBoostClamped,
                channel_id: cid.clone(),
                message_zh: format!(
                    "通道「{}」所需正向增益 {:.2} 分贝已钳位至安全上限 {:.2} 分贝",
                    cid, raw_spl_trim_db, spec.spl_config.max_safe_boost_db
                ),
            });
        }
        if cut_clamped {
            warnings.push(AlignmentWarning {
                category: WarningCategory::SplCutClamped,
                channel_id: cid.clone(),
                message_zh: format!(
                    "通道「{}」所需衰减 {:.2} 分贝已钳位至安全下限 {:.2} 分贝",
                    cid, raw_spl_trim_db, spec.spl_config.max_safe_cut_db
                ),
            });
        }
        if headroom_warning {
            warnings.push(AlignmentWarning {
                category: WarningCategory::ClippingHeadroomRisk,
                channel_id: cid.clone(),
                message_zh: format!(
                    "通道「{}」补偿后剩余动态余量 {:.2} 分贝低于安全阈值 {:.2} 分贝，存在削波风险",
                    cid, remaining_headroom_db, spec.spl_config.min_safe_headroom_db
                ),
            });
        }

        if item.descriptor.is_lfe {
            let sub_phase = evaluate_subwoofer_phase(item, mains_max_toa_ms, &spec.subwoofer_phase);
            if sub_phase.recommend_polarity_invert {
                warnings.push(AlignmentWarning {
                    category: WarningCategory::SubwooferPolarityInversionRecommended,
                    channel_id: cid.clone(),
                    message_zh: format!(
                        "低音炮「{}」在 {:.1} 赫兹分频点处相位差为 {:.1} 度，建议反相并配合 {:.2} 毫秒微调延迟",
                        cid,
                        sub_phase.crossover_hz,
                        sub_phase.initial_phase_diff_deg,
                        sub_phase.optimal_fine_delay_ms
                    ),
                });
            }
            subwoofer_phase_results.insert(cid.clone(), sub_phase);
        }

        channel_results.insert(
            cid.clone(),
            ChannelAlignmentResult {
                channel_id: cid.clone(),
                role: item.descriptor.role.clone(),
                is_lfe: item.descriptor.is_lfe,
                cartesian_position: item.cartesian,
                relative_spherical: item.relative_spherical,
                distance_to_sweet_spot_m: item.distance_m,
                acoustic_toa_ms: item.acoustic_toa_ms,
                total_toa_ms: item.total_toa_ms,
                alignment_delay_ms,
                alignment_delay_us,
                total_delay_samples,
                integer_delay_samples,
                fractional_delay_samples,
                needs_allpass_fractional_filter,
                estimated_allpass_phase_error_deg,
                delay_budget_exceeded,
                target_spl_db,
                raw_spl_trim_db,
                applied_spl_trim_db,
                boost_clamped,
                cut_clamped,
                projected_spl_db,
                remaining_headroom_db,
                headroom_warning,
            },
        );
    }

    let mut symmetry_audits: Vec<SymmetryPairAudit> = Vec::new();
    for (left_role, right_role) in standard_mirror_pairs() {
        let (Some(left_id), Some(right_id)) = (
            role_to_channel.get(&left_role),
            role_to_channel.get(&right_role),
        ) else {
            continue;
        };
        let (Some(left_item), Some(right_item)) = (resolved.get(left_id), resolved.get(right_id))
        else {
            continue;
        };
        let distance_delta_m = (left_item.distance_m - right_item.distance_m).abs();
        let azimuth_mirror_delta_deg = (left_item.relative_spherical.azimuth_deg
            + right_item.relative_spherical.azimuth_deg)
            .abs();
        let elevation_delta_deg = (left_item.relative_spherical.elevation_deg
            - right_item.relative_spherical.elevation_deg)
            .abs();
        let spl_delta_db =
            (left_item.descriptor.measured_spl_db - right_item.descriptor.measured_spl_db).abs();

        let within_tolerance = distance_delta_m <= spec.symmetry_thresholds.max_distance_delta_m
            && azimuth_mirror_delta_deg <= spec.symmetry_thresholds.max_azimuth_delta_deg
            && elevation_delta_deg <= spec.symmetry_thresholds.max_elevation_delta_deg
            && spl_delta_db <= spec.symmetry_thresholds.max_spl_delta_db;

        if !within_tolerance {
            warnings.push(AlignmentWarning {
                category: WarningCategory::SymmetryDeviation,
                channel_id: format!("{}/{}", left_id, right_id),
                message_zh: format!(
                    "对称声道对「{} / {}」镜像偏差超限：距离差 {:.3} 米，方位镜像差 {:.2} 度，仰角差 {:.2} 度，电平差 {:.2} 分贝",
                    left_id,
                    right_id,
                    distance_delta_m,
                    azimuth_mirror_delta_deg,
                    elevation_delta_deg,
                    spl_delta_db
                ),
            });
        }

        symmetry_audits.push(SymmetryPairAudit {
            left_channel_id: left_id.clone(),
            right_channel_id: right_id.clone(),
            left_role,
            right_role,
            distance_delta_m,
            azimuth_mirror_delta_deg,
            elevation_delta_deg,
            spl_delta_db,
            within_tolerance,
        });
    }

    let config_fingerprint_fnv1a64 = compute_config_fingerprint_fnv1a64(spec);
    let config_fingerprint_hex = format!("{:016x}", config_fingerprint_fnv1a64);

    Ok(SpeakerArrayCalibrationReport {
        layout_preset: spec.layout_preset,
        effective_sweet_spot,
        listening_zone_radius_m,
        speed_of_sound_mps,
        sample_rate_hz: spec.sample_rate_hz,
        reference_channel_id,
        reference_max_toa_ms,
        channel_results,
        subwoofer_phase_results,
        symmetry_audits,
        warnings,
        config_fingerprint_fnv1a64,
        config_fingerprint_hex,
    })
}

#[cfg(test)]
mod tests;
