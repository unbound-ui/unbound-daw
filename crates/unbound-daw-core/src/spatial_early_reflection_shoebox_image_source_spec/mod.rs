use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

const SPEC_VERSION: u32 = 1;
const MIN_REFLECTION_ORDER: u8 = 1;
const MAX_REFLECTION_ORDER: u8 = 4;
const DEFAULT_SPEED_OF_SOUND_M_S: f64 = 343.0;
const MIN_SPEED_OF_SOUND_M_S: f64 = 280.0;
const MAX_SPEED_OF_SOUND_M_S: f64 = 400.0;
const MIN_ROOM_DIM_M: f64 = 1.0;
const MAX_ROOM_DIM_M: f64 = 200.0;
const WALL_COUNT: usize = 6;
const BAND_COUNT: usize = 8;
const BAND_CENTER_HZ: [f64; BAND_COUNT] =
    [63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0];
const AIR_ABSORPTION_NP_PER_M: [f64; BAND_COUNT] = [
    0.00001, 0.00004, 0.00014, 0.00028, 0.00055, 0.00120, 0.00330, 0.01150,
];
const BAND_PERCEPTUAL_WEIGHTS: [f64; BAND_COUNT] = [0.03, 0.06, 0.12, 0.22, 0.26, 0.17, 0.09, 0.05];
const MIN_WALL_CLEARANCE_M: f64 = 0.05;
const MIN_SOURCE_LISTENER_DIST_M: f64 = 0.05;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_MAX_TAPS: usize = 128;
const MAX_ALLOWED_TAPS: usize = 4096;
const DEFAULT_EARLY_CUTOFF_MS: f64 = 250.0;
const DEFAULT_MIN_GAIN_DB: f64 = -96.0;
const MIN_ABSORPTION: f64 = 0.001;
const MAX_ABSORPTION: f64 = 0.999;
const PI: f64 = core::f64::consts::PI;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const GAIN_EPSILON: f64 = 1.0e-15;

pub fn spec_version() -> u32 {
    SPEC_VERSION
}

pub fn band_center_frequencies_hz() -> [f64; BAND_COUNT] {
    BAND_CENTER_HZ
}

pub fn supported_order_range() -> (u8, u8) {
    (MIN_REFLECTION_ORDER, MAX_REFLECTION_ORDER)
}

#[derive(Debug, Clone, PartialEq)]
pub enum ShoeboxImageSourceError {
    InvalidDimension {
        axis: &'static str,
        value: f64,
    },
    NonFiniteValue {
        field: &'static str,
    },
    OutOfRoomBounds {
        entity: &'static str,
        axis: &'static str,
        value: f64,
        room_extent: f64,
    },
    SourceListenerOverlap {
        distance_m: f64,
    },
    InvalidAbsorption {
        wall: WallFace,
        band_hz: f64,
        value: f64,
    },
    InvalidScattering {
        wall: WallFace,
        value: f64,
    },
    InvalidOrder {
        order: u8,
    },
    InvalidTapBudget {
        requested: usize,
    },
    InvalidConfig {
        field: &'static str,
        value: f64,
    },
    ReportIntegrityMismatch {
        detail: String,
    },
}

impl ShoeboxImageSourceError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidDimension { .. } => "房间三维尺寸超出合法物理范围 [1.0, 200.0] 米",
            Self::NonFiniteValue { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::OutOfRoomBounds { .. } => "声源或听音者坐标超出房间安全内边界",
            Self::SourceListenerOverlap { .. } => "声源与听音者距离过近，无法求解有效直达声",
            Self::InvalidAbsorption { .. } => "墙面吸声系数超出合法区间 [0.001, 0.999]",
            Self::InvalidScattering { .. } => "墙面散射系数超出合法区间 [0.0, 1.0]",
            Self::InvalidOrder { .. } => "虚声源反射阶数仅支持 1 至 4 阶",
            Self::InvalidTapBudget { .. } => "最大反射抽头预算超出允许范围 [1, 4096]",
            Self::InvalidConfig { .. } => "求解配置参数超出合法范围",
            Self::ReportIntegrityMismatch { .. } => "求解报告完整性校验未通过",
        }
    }
}

impl fmt::Display for ShoeboxImageSourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())?;
        match self {
            Self::InvalidDimension { axis, value } => {
                write!(f, "：{} 轴 = {:.3} 米", axis, value)
            }
            Self::NonFiniteValue { field } => write!(f, "：{}", field),
            Self::OutOfRoomBounds {
                entity,
                axis,
                value,
                room_extent,
            } => write!(f, "：{} {}={:.3}/{:.2}", entity, axis, value, room_extent),
            Self::SourceListenerOverlap { distance_m } => write!(f, "：{:.4} 米", distance_m),
            Self::InvalidAbsorption {
                wall,
                band_hz,
                value,
            } => write!(f, "：{} {:.0}Hz={:.4}", wall.label_zh(), band_hz, value),
            Self::InvalidScattering { wall, value } => {
                write!(f, "：{}={:.4}", wall.label_zh(), value)
            }
            Self::InvalidOrder { order } => write!(f, "：{}", order),
            Self::InvalidTapBudget { requested } => write!(f, "：{}", requested),
            Self::InvalidConfig { field, value } => write!(f, "：{}={:.3}", field, value),
            Self::ReportIntegrityMismatch { detail } => write!(f, "：{}", detail),
        }
    }
}

impl std::error::Error for ShoeboxImageSourceError {}

fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn ensure_finite(value: f64, field: &'static str) -> Result<f64, ShoeboxImageSourceError> {
    if value.is_finite() {
        Ok(sanitize_zero(value))
    } else {
        Err(ShoeboxImageSourceError::NonFiniteValue { field })
    }
}

fn linear_to_db(linear: f64) -> f64 {
    sanitize_zero(20.0 * linear.max(GAIN_EPSILON).log10())
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self {
            x: sanitize_zero(x),
            y: sanitize_zero(y),
            z: sanitize_zero(z),
        }
    }

    pub fn is_finite_all(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn sub(&self, other: &Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    pub fn length(&self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn distance_to(&self, other: &Self) -> f64 {
        self.sub(other).length()
    }

    pub fn normalize(&self) -> Self {
        let len = self.length();
        if len <= GAIN_EPSILON {
            Self::new(0.0, 1.0, 0.0)
        } else {
            Self::new(self.x / len, self.y / len, self.z / len)
        }
    }

    pub fn rotate_for_listener(&self, orientation: &ListenerOrientation) -> Self {
        let (sin_y, cos_y) = (orientation.yaw_deg * PI / 180.0).sin_cos();
        let rx = self.x * cos_y - self.y * sin_y;
        let ry = self.x * sin_y + self.y * cos_y;
        let (sin_p, cos_p) = (-orientation.pitch_deg * PI / 180.0).sin_cos();
        Self::new(rx, ry * cos_p - self.z * sin_p, ry * sin_p + self.z * cos_p)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ListenerOrientation {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
}

impl ListenerOrientation {
    pub fn new(yaw_deg: f64, pitch_deg: f64) -> Self {
        Self {
            yaw_deg: sanitize_zero(yaw_deg),
            pitch_deg: sanitize_zero(pitch_deg),
        }
    }

    pub fn validate(&self) -> Result<(), ShoeboxImageSourceError> {
        ensure_finite(self.yaw_deg, "听音者偏航角")?;
        let pitch = ensure_finite(self.pitch_deg, "听音者俯仰角")?;
        if !(-90.0..=90.0).contains(&pitch) {
            return Err(ShoeboxImageSourceError::InvalidConfig {
                field: "听音者俯仰角",
                value: pitch,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IncidenceAngles {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub azimuth_rad: f64,
    pub elevation_rad: f64,
    pub unit_direction: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WallFace {
    LeftNegX,
    RightPosX,
    BackNegY,
    FrontPosY,
    FloorNegZ,
    CeilingPosZ,
}

impl WallFace {
    pub fn all() -> [Self; WALL_COUNT] {
        [
            Self::LeftNegX,
            Self::RightPosX,
            Self::BackNegY,
            Self::FrontPosY,
            Self::FloorNegZ,
            Self::CeilingPosZ,
        ]
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::LeftNegX => Self::RightPosX,
            Self::RightPosX => Self::LeftNegX,
            Self::BackNegY => Self::FrontPosY,
            Self::FrontPosY => Self::BackNegY,
            Self::FloorNegZ => Self::CeilingPosZ,
            Self::CeilingPosZ => Self::FloorNegZ,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LeftNegX => "左墙（-X）",
            Self::RightPosX => "右墙（+X）",
            Self::BackNegY => "后墙（-Y）",
            Self::FrontPosY => "前墙（+Y）",
            Self::FloorNegZ => "地板（-Z）",
            Self::CeilingPosZ => "天花板（+Z）",
        }
    }

    pub fn normal(self) -> Vec3 {
        match self {
            Self::LeftNegX => Vec3::new(1.0, 0.0, 0.0),
            Self::RightPosX => Vec3::new(-1.0, 0.0, 0.0),
            Self::BackNegY => Vec3::new(0.0, 1.0, 0.0),
            Self::FrontPosY => Vec3::new(0.0, -1.0, 0.0),
            Self::FloorNegZ => Vec3::new(0.0, 0.0, 1.0),
            Self::CeilingPosZ => Vec3::new(0.0, 0.0, -1.0),
        }
    }

    pub fn area_in_room(self, dims: &RoomDimensions) -> f64 {
        match self {
            Self::LeftNegX | Self::RightPosX => dims.depth_y_m * dims.height_z_m,
            Self::BackNegY | Self::FrontPosY => dims.width_x_m * dims.height_z_m,
            Self::FloorNegZ | Self::CeilingPosZ => dims.width_x_m * dims.depth_y_m,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrequencyBand {
    Hz63,
    Hz125,
    Hz250,
    Hz500,
    Hz1000,
    Hz2000,
    Hz4000,
    Hz8000,
}

impl FrequencyBand {
    pub fn all() -> [Self; BAND_COUNT] {
        [
            Self::Hz63,
            Self::Hz125,
            Self::Hz250,
            Self::Hz500,
            Self::Hz1000,
            Self::Hz2000,
            Self::Hz4000,
            Self::Hz8000,
        ]
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn center_hz(self) -> f64 {
        BAND_CENTER_HZ[self.index()]
    }

    pub fn base_air_absorption_np_per_m(self) -> f64 {
        AIR_ABSORPTION_NP_PER_M[self.index()]
    }

    pub fn perceptual_weight(self) -> f64 {
        BAND_PERCEPTUAL_WEIGHTS[self.index()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WallMaterialPreset {
    Concrete,
    PaintedDrywall,
    Hardwood,
    AcousticFoam,
    Carpet,
    DiffuserWood,
}

impl WallMaterialPreset {
    pub fn all() -> [Self; 6] {
        [
            Self::Concrete,
            Self::PaintedDrywall,
            Self::Hardwood,
            Self::AcousticFoam,
            Self::Carpet,
            Self::DiffuserWood,
        ]
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Concrete => "素混凝土墙面",
            Self::PaintedDrywall => "乳胶漆石膏板",
            Self::Hardwood => "实木硬地板",
            Self::AcousticFoam => "聚氨酯吸音海绵",
            Self::Carpet => "厚绒地毯",
            Self::DiffuserWood => "木质扩散板",
        }
    }

    pub fn absorption_profile(self) -> [f64; BAND_COUNT] {
        match self {
            Self::Concrete => [0.01, 0.01, 0.01, 0.02, 0.02, 0.02, 0.03, 0.04],
            Self::PaintedDrywall => [0.22, 0.16, 0.10, 0.06, 0.05, 0.04, 0.06, 0.08],
            Self::Hardwood => [0.18, 0.15, 0.11, 0.10, 0.07, 0.06, 0.07, 0.08],
            Self::AcousticFoam => [0.06, 0.12, 0.30, 0.65, 0.85, 0.90, 0.88, 0.84],
            Self::Carpet => [0.02, 0.04, 0.08, 0.21, 0.37, 0.52, 0.65, 0.68],
            Self::DiffuserWood => [0.08, 0.10, 0.12, 0.15, 0.18, 0.20, 0.22, 0.24],
        }
    }

    pub fn default_scattering(self) -> f64 {
        match self {
            Self::Concrete => 0.08,
            Self::PaintedDrywall => 0.10,
            Self::Hardwood => 0.12,
            Self::AcousticFoam => 0.32,
            Self::Carpet => 0.28,
            Self::DiffuserWood => 0.68,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WallSurfaceSpec {
    pub material_name: String,
    pub absorption: [f64; BAND_COUNT],
    pub scattering: f64,
    pub phase_inversion: bool,
}

impl WallSurfaceSpec {
    pub fn from_preset(preset: WallMaterialPreset) -> Self {
        Self {
            material_name: String::from(preset.name_zh()),
            absorption: preset.absorption_profile(),
            scattering: preset.default_scattering(),
            phase_inversion: false,
        }
    }

    pub fn reflection_amplitude_coeff(&self, band: FrequencyBand) -> f64 {
        let alpha = self.absorption[band.index()].clamp(MIN_ABSORPTION, MAX_ABSORPTION);
        sanitize_zero((1.0 - alpha).max(0.0).sqrt())
    }

    pub fn effective_reflection_amplitude(
        &self,
        band: FrequencyBand,
        apply_scattering_loss: bool,
    ) -> f64 {
        let base = self.reflection_amplitude_coeff(band);
        if apply_scattering_loss {
            base * (1.0 - self.scattering.clamp(0.0, 1.0)).max(0.0).sqrt()
        } else {
            base
        }
    }

    pub fn broadband_reflection(&self) -> f64 {
        let abs: f64 = FrequencyBand::all()
            .into_iter()
            .map(|b| self.absorption[b.index()] * b.perceptual_weight())
            .sum();
        sanitize_zero((1.0 - abs).max(0.0).sqrt())
    }

    pub fn validate(&self, wall: WallFace) -> Result<(), ShoeboxImageSourceError> {
        for band in FrequencyBand::all() {
            let alpha = self.absorption[band.index()];
            if !alpha.is_finite() {
                return Err(ShoeboxImageSourceError::NonFiniteValue {
                    field: "墙面吸声系数",
                });
            }
            if !(MIN_ABSORPTION..=MAX_ABSORPTION).contains(&alpha) {
                return Err(ShoeboxImageSourceError::InvalidAbsorption {
                    wall,
                    band_hz: band.center_hz(),
                    value: alpha,
                });
            }
        }
        if !self.scattering.is_finite() {
            return Err(ShoeboxImageSourceError::NonFiniteValue {
                field: "墙面散射系数",
            });
        }
        if !(0.0..=1.0).contains(&self.scattering) {
            return Err(ShoeboxImageSourceError::InvalidScattering {
                wall,
                value: self.scattering,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomWallMaterials {
    pub walls: [WallSurfaceSpec; WALL_COUNT],
}

impl RoomWallMaterials {
    pub fn uniform(preset: WallMaterialPreset) -> Self {
        Self {
            walls: [preset; WALL_COUNT].map(WallSurfaceSpec::from_preset),
        }
    }

    pub fn from_room_preset(preset: RoomAcousticPreset) -> Self {
        use WallMaterialPreset as M;
        let list = match preset {
            RoomAcousticPreset::ControlRoom => [
                M::AcousticFoam,
                M::AcousticFoam,
                M::DiffuserWood,
                M::AcousticFoam,
                M::Hardwood,
                M::AcousticFoam,
            ],
            RoomAcousticPreset::VocalBooth => [M::AcousticFoam; WALL_COUNT],
            RoomAcousticPreset::ConcertHall => [
                M::DiffuserWood,
                M::DiffuserWood,
                M::PaintedDrywall,
                M::Carpet,
                M::Carpet,
                M::PaintedDrywall,
            ],
            RoomAcousticPreset::EmptyWarehouse => [M::Concrete; WALL_COUNT],
        };
        Self {
            walls: list.map(WallSurfaceSpec::from_preset),
        }
    }

    pub fn get(&self, wall: WallFace) -> &WallSurfaceSpec {
        &self.walls[wall.index()]
    }

    pub fn set(&mut self, wall: WallFace, spec: WallSurfaceSpec) {
        self.walls[wall.index()] = spec;
    }

    pub fn sabine_total_absorption_band(&self, dims: &RoomDimensions, band: FrequencyBand) -> f64 {
        let total: f64 = WallFace::all()
            .into_iter()
            .map(|w| w.area_in_room(dims) * self.get(w).absorption[band.index()])
            .sum();
        sanitize_zero(total)
    }

    pub fn validate(&self) -> Result<(), ShoeboxImageSourceError> {
        for wall in WallFace::all() {
            self.get(wall).validate(wall)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoomAcousticPreset {
    ControlRoom,
    VocalBooth,
    ConcertHall,
    EmptyWarehouse,
}

impl RoomAcousticPreset {
    pub fn all() -> [Self; 4] {
        [
            Self::ControlRoom,
            Self::VocalBooth,
            Self::ConcertHall,
            Self::EmptyWarehouse,
        ]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ControlRoom => "混音控制室",
            Self::VocalBooth => "人声录制隔间",
            Self::ConcertHall => "中型音乐厅",
            Self::EmptyWarehouse => "空旷混凝土仓库",
        }
    }

    pub fn dimensions(self) -> RoomDimensions {
        match self {
            Self::ControlRoom => RoomDimensions::new(6.2, 7.8, 3.4),
            Self::VocalBooth => RoomDimensions::new(2.4, 2.8, 2.6),
            Self::ConcertHall => RoomDimensions::new(20.0, 32.0, 14.0),
            Self::EmptyWarehouse => RoomDimensions::new(18.0, 30.0, 10.0),
        }
    }

    pub fn default_scene(self) -> ShoeboxScene {
        let dimensions = self.dimensions();
        ShoeboxScene {
            dimensions,
            materials: RoomWallMaterials::from_room_preset(self),
            source_pos: Vec3::new(dimensions.width_x_m * 0.5, dimensions.depth_y_m * 0.72, 1.5),
            listener_pos: Vec3::new(dimensions.width_x_m * 0.5, dimensions.depth_y_m * 0.34, 1.2),
            listener_orientation: ListenerOrientation::default(),
            speed_of_sound_m_s: DEFAULT_SPEED_OF_SOUND_M_S,
            use_air_absorption: true,
            config: SolverConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomDimensions {
    pub width_x_m: f64,
    pub depth_y_m: f64,
    pub height_z_m: f64,
}

impl RoomDimensions {
    pub fn new(width_x_m: f64, depth_y_m: f64, height_z_m: f64) -> Self {
        Self {
            width_x_m: sanitize_zero(width_x_m),
            depth_y_m: sanitize_zero(depth_y_m),
            height_z_m: sanitize_zero(height_z_m),
        }
    }

    pub fn volume_m3(&self) -> f64 {
        sanitize_zero(self.width_x_m * self.depth_y_m * self.height_z_m)
    }

    pub fn surface_area_m2(&self) -> f64 {
        sanitize_zero(
            2.0 * (self.width_x_m * self.depth_y_m
                + self.width_x_m * self.height_z_m
                + self.depth_y_m * self.height_z_m),
        )
    }

    pub fn mean_free_path_m(&self) -> f64 {
        let area = self.surface_area_m2();
        if area <= GAIN_EPSILON {
            0.0
        } else {
            sanitize_zero(4.0 * self.volume_m3() / area)
        }
    }

    pub fn validate(&self) -> Result<(), ShoeboxImageSourceError> {
        for (axis, value) in [
            ("X", self.width_x_m),
            ("Y", self.depth_y_m),
            ("Z", self.height_z_m),
        ] {
            if !value.is_finite() {
                return Err(ShoeboxImageSourceError::NonFiniteValue {
                    field: "房间尺寸"
                });
            }
            if !(MIN_ROOM_DIM_M..=MAX_ROOM_DIM_M).contains(&value) {
                return Err(ShoeboxImageSourceError::InvalidDimension { axis, value });
            }
        }
        Ok(())
    }

    pub fn validate_point(
        &self,
        point: &Vec3,
        entity: &'static str,
        clearance: f64,
    ) -> Result<(), ShoeboxImageSourceError> {
        if !point.is_finite_all() {
            return Err(ShoeboxImageSourceError::NonFiniteValue { field: entity });
        }
        for (axis, val, extent) in [
            ("X", point.x, self.width_x_m),
            ("Y", point.y, self.depth_y_m),
            ("Z", point.z, self.height_z_m),
        ] {
            if val < clearance || val > extent - clearance {
                return Err(ShoeboxImageSourceError::OutOfRoomBounds {
                    entity,
                    axis,
                    value: val,
                    room_extent: extent,
                });
            }
        }
        Ok(())
    }
}

pub fn air_attenuation_factor(enabled: bool, distance_m: f64, band: FrequencyBand) -> f64 {
    if !enabled || distance_m <= 0.0 {
        1.0
    } else {
        (-band.base_air_absorption_np_per_m() * distance_m).exp()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TapTruncationPolicy {
    ArrivalTime,
    BroadbandEnergy,
    OrderThenEnergy,
}

impl TapTruncationPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ArrivalTime => "按到达时间优先保留",
            Self::BroadbandEnergy => "按宽带能量优先保留",
            Self::OrderThenEnergy => "按反射阶数与能量综合保留",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MixingTimeMethod {
    SabineSquareRoot,
    EchoDensityThreshold,
    SchroederHybrid,
}

impl MixingTimeMethod {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SabineSquareRoot => "体积平方根经验法",
            Self::EchoDensityThreshold => "目标回声密度阈值法",
            Self::SchroederHybrid => "施罗德混合过渡法",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolverConfig {
    pub max_order: u8,
    pub max_taps: usize,
    pub sample_rate_hz: u32,
    pub truncation_policy: TapTruncationPolicy,
    pub mixing_time_method: MixingTimeMethod,
    pub target_echo_density: f64,
    pub include_direct_sound: bool,
    pub normalize_to_direct: bool,
    pub apply_scattering_loss: bool,
    pub early_cutoff_ms: f64,
    pub min_gain_db: f64,
}

impl Default for SolverConfig {
    fn default() -> Self {
        Self {
            max_order: 3,
            max_taps: DEFAULT_MAX_TAPS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            truncation_policy: TapTruncationPolicy::BroadbandEnergy,
            mixing_time_method: MixingTimeMethod::EchoDensityThreshold,
            target_echo_density: 1000.0,
            include_direct_sound: false,
            normalize_to_direct: true,
            apply_scattering_loss: false,
            early_cutoff_ms: DEFAULT_EARLY_CUTOFF_MS,
            min_gain_db: DEFAULT_MIN_GAIN_DB,
        }
    }
}

impl SolverConfig {
    pub fn validate(&self) -> Result<(), ShoeboxImageSourceError> {
        if !(MIN_REFLECTION_ORDER..=MAX_REFLECTION_ORDER).contains(&self.max_order) {
            return Err(ShoeboxImageSourceError::InvalidOrder {
                order: self.max_order,
            });
        }
        if !(1..=MAX_ALLOWED_TAPS).contains(&self.max_taps) {
            return Err(ShoeboxImageSourceError::InvalidTapBudget {
                requested: self.max_taps,
            });
        }
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(ShoeboxImageSourceError::InvalidConfig {
                field: "采样率",
                value: f64::from(self.sample_rate_hz),
            });
        }
        let density = ensure_finite(self.target_echo_density, "目标回声密度")?;
        if !(50.0..=100_000.0).contains(&density) {
            return Err(ShoeboxImageSourceError::InvalidConfig {
                field: "目标回声密度",
                value: density,
            });
        }
        let cutoff = ensure_finite(self.early_cutoff_ms, "早期反射截止时间")?;
        if !(5.0..=2000.0).contains(&cutoff) {
            return Err(ShoeboxImageSourceError::InvalidConfig {
                field: "早期反射截止时间",
                value: cutoff,
            });
        }
        let floor_db = ensure_finite(self.min_gain_db, "最小增益门限")?;
        if !(-144.0..=0.0).contains(&floor_db) {
            return Err(ShoeboxImageSourceError::InvalidConfig {
                field: "最小增益门限",
                value: floor_db,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShoeboxScene {
    pub dimensions: RoomDimensions,
    pub materials: RoomWallMaterials,
    pub source_pos: Vec3,
    pub listener_pos: Vec3,
    pub listener_orientation: ListenerOrientation,
    pub speed_of_sound_m_s: f64,
    pub use_air_absorption: bool,
    pub config: SolverConfig,
}

impl Default for ShoeboxScene {
    fn default() -> Self {
        RoomAcousticPreset::ControlRoom.default_scene()
    }
}

impl ShoeboxScene {
    pub fn validate(&self) -> Result<(), ShoeboxImageSourceError> {
        self.dimensions.validate()?;
        self.materials.validate()?;
        self.dimensions
            .validate_point(&self.source_pos, "声源", MIN_WALL_CLEARANCE_M)?;
        self.dimensions
            .validate_point(&self.listener_pos, "听音者", MIN_WALL_CLEARANCE_M)?;
        let direct_dist = self.direct_distance_m();
        if !direct_dist.is_finite() {
            return Err(ShoeboxImageSourceError::NonFiniteValue {
                field: "直达距离"
            });
        }
        if direct_dist < MIN_SOURCE_LISTENER_DIST_M {
            return Err(ShoeboxImageSourceError::SourceListenerOverlap {
                distance_m: direct_dist,
            });
        }
        let speed = ensure_finite(self.speed_of_sound_m_s, "声速")?;
        if !(MIN_SPEED_OF_SOUND_M_S..=MAX_SPEED_OF_SOUND_M_S).contains(&speed) {
            return Err(ShoeboxImageSourceError::InvalidConfig {
                field: "声速",
                value: speed,
            });
        }
        self.listener_orientation.validate()?;
        self.config.validate()
    }

    pub fn direct_distance_m(&self) -> f64 {
        self.source_pos.distance_to(&self.listener_pos)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ImageSourceIndex {
    pub mx: i8,
    pub my: i8,
    pub mz: i8,
    pub px: u8,
    pub py: u8,
    pub pz: u8,
    pub order: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WallBounceCounts {
    pub counts: [u16; WALL_COUNT],
}

impl WallBounceCounts {
    pub fn get(&self, wall: WallFace) -> u16 {
        self.counts[wall.index()]
    }

    pub fn total_bounces(&self) -> u16 {
        self.counts.iter().copied().sum()
    }

    pub fn dominant_wall(&self) -> Option<WallFace> {
        WallFace::all()
            .into_iter()
            .filter(|w| self.get(*w) > 0)
            .max_by_key(|w| self.get(*w))
    }

    pub fn phase_sign(&self, materials: &RoomWallMaterials) -> f64 {
        let inv: u32 = WallFace::all()
            .into_iter()
            .filter(|w| materials.get(*w).phase_inversion)
            .map(|w| u32::from(self.get(w)))
            .sum();
        if inv.is_multiple_of(2) { 1.0 } else { -1.0 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageSourceTap {
    pub tap_id: usize,
    pub index: ImageSourceIndex,
    pub position: Vec3,
    pub distance_m: f64,
    pub delay_s: f64,
    pub delay_ms: f64,
    pub delay_samples: u64,
    pub angles: IncidenceAngles,
    pub bounces: WallBounceCounts,
    pub band_gains: [f64; BAND_COUNT],
    pub broadband_gain: f64,
    pub gain_db: f64,
    pub relative_to_direct_db: f64,
    pub phase_sign: f64,
    pub energy: f64,
    pub is_direct: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rt60Estimate {
    pub sabine_band_s: [f64; BAND_COUNT],
    pub eyring_band_s: [f64; BAND_COUNT],
    pub sabine_broadband_s: f64,
    pub eyring_broadband_s: f64,
    pub schroeder_freq_hz: f64,
    pub critical_distance_m: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixingTimeEstimate {
    pub sabine_sqrt_ms: f64,
    pub echo_density_ms: f64,
    pub schroeder_hybrid_ms: f64,
    pub selected_ms: f64,
    pub selected_method: MixingTimeMethod,
    pub echo_density_at_selected: f64,
    pub early_late_transition_start_ms: f64,
    pub early_late_transition_end_ms: f64,
}

impl MixingTimeEstimate {
    pub fn crossfade_weights_at_ms(&self, time_ms: f64) -> (f64, f64) {
        if time_ms <= self.early_late_transition_start_ms {
            return (1.0, 0.0);
        }
        if time_ms >= self.early_late_transition_end_ms {
            return (0.0, 1.0);
        }
        let span = self.early_late_transition_end_ms - self.early_late_transition_start_ms;
        if span <= GAIN_EPSILON {
            return (0.0, 1.0);
        }
        let t = ((time_ms - self.early_late_transition_start_ms) / span).clamp(0.0, 1.0);
        let (s, c) = (0.5 * PI * t).sin_cos();
        (sanitize_zero(c), sanitize_zero(s))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TruncationReport {
    pub total_candidates: usize,
    pub retained_count: usize,
    pub dropped_count: usize,
    pub policy: TapTruncationPolicy,
    pub total_candidate_energy: f64,
    pub retained_energy: f64,
    pub retained_energy_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrderStats {
    pub order: u8,
    pub tap_count: usize,
    pub min_delay_ms: f64,
    pub max_delay_ms: f64,
    pub total_energy: f64,
    pub energy_share: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WallContributionStats {
    pub wall: WallFace,
    pub bounce_sum: u64,
    pub tap_touches: usize,
    pub weighted_energy: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomClarityMetrics {
    pub direct_delay_ms: f64,
    pub first_reflection_ms: Option<f64>,
    pub itdg_ms: Option<f64>,
    pub c50_db: f64,
    pub c80_db: f64,
    pub d50_ratio: f64,
    pub lf80_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShoeboxSolveReport {
    pub spec_version: u32,
    pub fingerprint_fnv1a64: u64,
    pub scene_volume_m3: f64,
    pub scene_surface_area_m2: f64,
    pub mean_free_path_m: f64,
    pub direct_sound: ImageSourceTap,
    pub taps: Vec<ImageSourceTap>,
    pub truncation: TruncationReport,
    pub rt60: Rt60Estimate,
    pub mixing_time: MixingTimeEstimate,
    pub order_stats: BTreeMap<u8, OrderStats>,
    pub wall_stats: BTreeMap<WallFace, WallContributionStats>,
    pub clarity: RoomClarityMetrics,
}

pub fn theoretical_image_source_count(max_order: u8) -> usize {
    let mut total = 0usize;
    let m = i32::from(max_order);
    for mx in -m..=m {
        for my in -m..=m {
            for mz in -m..=m {
                for bits in 0..8i32 {
                    let order = axis_order(mx, bits & 1)
                        + axis_order(my, (bits >> 1) & 1)
                        + axis_order(mz, (bits >> 2) & 1);
                    if order >= 1 && order <= max_order {
                        total += 1;
                    }
                }
            }
        }
    }
    total
}

fn axis_order(m: i32, p: i32) -> u8 {
    (2 * m - p).unsigned_abs().min(u8::MAX as u32) as u8
}

fn axis_bounces(m: i8, p: u8) -> (u16, u16) {
    let total = axis_order(i32::from(m), i32::from(p));
    if total == 0 {
        return (0, 0);
    }
    let (neg_c, pos_c) = (u16::from(total.div_ceil(2)), u16::from(total / 2));
    if 2 * i32::from(m) - i32::from(p) < 0 {
        (neg_c, pos_c)
    } else {
        (pos_c, neg_c)
    }
}

pub fn compute_wall_bounce_counts(
    mx: i8,
    my: i8,
    mz: i8,
    px: u8,
    py: u8,
    pz: u8,
) -> WallBounceCounts {
    let (left, right) = axis_bounces(mx, px);
    let (back, front) = axis_bounces(my, py);
    let (floor, ceiling) = axis_bounces(mz, pz);
    WallBounceCounts {
        counts: [left, right, back, front, floor, ceiling],
    }
}

pub fn compute_image_source_position(
    dims: &RoomDimensions,
    source: &Vec3,
    mx: i8,
    my: i8,
    mz: i8,
    px: u8,
    py: u8,
    pz: u8,
) -> Vec3 {
    let sx = if px == 0 { source.x } else { -source.x };
    let sy = if py == 0 { source.y } else { -source.y };
    let sz = if pz == 0 { source.z } else { -source.z };
    Vec3::new(
        sx + 2.0 * f64::from(mx) * dims.width_x_m,
        sy + 2.0 * f64::from(my) * dims.depth_y_m,
        sz + 2.0 * f64::from(mz) * dims.height_z_m,
    )
}

pub fn compute_incidence_angles(
    image_pos: &Vec3,
    listener_pos: &Vec3,
    orientation: &ListenerOrientation,
) -> IncidenceAngles {
    let v = image_pos
        .sub(listener_pos)
        .rotate_for_listener(orientation)
        .normalize();
    let horiz = (v.x * v.x + v.y * v.y).sqrt();
    let az = sanitize_zero(v.x.atan2(v.y));
    let el = sanitize_zero(v.z.atan2(horiz));
    IncidenceAngles {
        azimuth_deg: sanitize_zero(az * 180.0 / PI),
        elevation_deg: sanitize_zero(el * 180.0 / PI),
        azimuth_rad: az,
        elevation_rad: el,
        unit_direction: v,
    }
}

pub fn estimate_rt60(
    dims: &RoomDimensions,
    materials: &RoomWallMaterials,
    speed_of_sound_m_s: f64,
    use_air_absorption: bool,
) -> Rt60Estimate {
    let (volume, surface_area) = (dims.volume_m3(), dims.surface_area_m2());
    let c = speed_of_sound_m_s.max(MIN_SPEED_OF_SOUND_M_S);
    let k = 24.0 * 10.0_f64.ln() * volume / c;
    let (mut sabine_band_s, mut eyring_band_s) = ([0.0; BAND_COUNT], [0.0; BAND_COUNT]);
    let (mut sab_w, mut eyr_w) = (0.0, 0.0);
    for band in FrequencyBand::all() {
        let a = materials.sabine_total_absorption_band(dims, band);
        let air = if use_air_absorption {
            4.0 * band.base_air_absorption_np_per_m() * volume
        } else {
            0.0
        };
        let rt_s = k / (a + air).max(GAIN_EPSILON);
        let alpha_avg = (a / surface_area.max(GAIN_EPSILON)).clamp(MIN_ABSORPTION, MAX_ABSORPTION);
        let rt_e = k / (-surface_area * (1.0 - alpha_avg).ln() + air).max(GAIN_EPSILON);
        sabine_band_s[band.index()] = sanitize_zero(rt_s);
        eyring_band_s[band.index()] = sanitize_zero(rt_e);
        sab_w += rt_s * band.perceptual_weight();
        eyr_w += rt_e * band.perceptual_weight();
    }
    Rt60Estimate {
        sabine_band_s,
        eyring_band_s,
        sabine_broadband_s: sanitize_zero(sab_w),
        eyring_broadband_s: sanitize_zero(eyr_w),
        schroeder_freq_hz: if volume > GAIN_EPSILON {
            sanitize_zero(2000.0 * (sab_w / volume).sqrt())
        } else {
            0.0
        },
        critical_distance_m: sanitize_zero(0.057 * (volume / sab_w.max(0.01)).sqrt()).max(0.1),
    }
}

pub fn echo_density_at_time_s(volume_m3: f64, speed_of_sound_m_s: f64, time_s: f64) -> f64 {
    if volume_m3 <= GAIN_EPSILON || time_s <= 0.0 {
        return 0.0;
    }
    sanitize_zero(4.0 * PI * speed_of_sound_m_s.powi(3) * time_s * time_s / volume_m3)
}

pub fn estimate_mixing_time(
    dims: &RoomDimensions,
    rt60: &Rt60Estimate,
    speed_of_sound_m_s: f64,
    method: MixingTimeMethod,
    target_echo_density: f64,
) -> MixingTimeEstimate {
    let volume = dims.volume_m3();
    let c = speed_of_sound_m_s.max(MIN_SPEED_OF_SOUND_M_S);
    let sabine_sqrt_ms = sanitize_zero(volume.sqrt().max(5.0));
    let echo_s = (volume * target_echo_density.max(50.0) / (4.0 * PI * c.powi(3))).sqrt();
    let echo_density_ms = sanitize_zero((echo_s * 1000.0).max(5.0));
    let schroeder_hybrid_ms = sanitize_zero(
        (0.60 * echo_density_ms + 0.40 * sabine_sqrt_ms)
            .max(10.0)
            .min((rt60.sabine_broadband_s * 500.0).max(20.0)),
    );
    let selected_ms = match method {
        MixingTimeMethod::SabineSquareRoot => sabine_sqrt_ms,
        MixingTimeMethod::EchoDensityThreshold => echo_density_ms,
        MixingTimeMethod::SchroederHybrid => schroeder_hybrid_ms,
    };
    let half = (selected_ms * 0.25).clamp(4.0, 25.0);
    MixingTimeEstimate {
        sabine_sqrt_ms,
        echo_density_ms,
        schroeder_hybrid_ms,
        selected_ms,
        selected_method: method,
        echo_density_at_selected: echo_density_at_time_s(volume, c, selected_ms / 1000.0),
        early_late_transition_start_ms: sanitize_zero((selected_ms - half).max(0.0)),
        early_late_transition_end_ms: sanitize_zero(selected_ms + half),
    }
}

fn compute_band_gains(
    materials: &RoomWallMaterials,
    bounces: &WallBounceCounts,
    use_air_absorption: bool,
    distance_m: f64,
    reference_dist_m: f64,
    apply_scattering_loss: bool,
) -> ([f64; BAND_COUNT], f64) {
    let numer = if reference_dist_m > 0.0 {
        reference_dist_m
    } else {
        1.0
    };
    let geom = numer / distance_m.max(MIN_SOURCE_LISTENER_DIST_M);
    let mut band_gains = [0.0; BAND_COUNT];
    let mut weighted_energy = 0.0;
    for band in FrequencyBand::all() {
        let mut wall_factor = 1.0;
        for wall in WallFace::all() {
            let count = bounces.get(wall);
            if count > 0 {
                wall_factor *= materials
                    .get(wall)
                    .effective_reflection_amplitude(band, apply_scattering_loss)
                    .powi(i32::from(count));
            }
        }
        let g = sanitize_zero(
            (geom * wall_factor * air_attenuation_factor(use_air_absorption, distance_m, band))
                .max(0.0),
        );
        band_gains[band.index()] = g;
        weighted_energy += g * g * band.perceptual_weight();
    }
    (band_gains, sanitize_zero(weighted_energy.sqrt()))
}

fn build_tap(
    scene: &ShoeboxScene,
    idx: ImageSourceIndex,
    position: Vec3,
    ref_dist: f64,
    direct_db: f64,
    is_direct: bool,
) -> ImageSourceTap {
    let distance_m = position.distance_to(&scene.listener_pos);
    let delay_s = distance_m / scene.speed_of_sound_m_s;
    let frac = sanitize_zero(delay_s * f64::from(scene.config.sample_rate_hz));
    let bounces = compute_wall_bounce_counts(idx.mx, idx.my, idx.mz, idx.px, idx.py, idx.pz);
    let (band_gains, broadband_gain) = compute_band_gains(
        &scene.materials,
        &bounces,
        scene.use_air_absorption,
        distance_m,
        ref_dist,
        !is_direct && scene.config.apply_scattering_loss,
    );
    let gain_db = linear_to_db(broadband_gain);
    ImageSourceTap {
        tap_id: 0,
        index: idx,
        position,
        distance_m: sanitize_zero(distance_m),
        delay_s: sanitize_zero(delay_s),
        delay_ms: sanitize_zero(delay_s * 1000.0),
        delay_samples: frac.round() as u64,
        angles: compute_incidence_angles(
            &position,
            &scene.listener_pos,
            &scene.listener_orientation,
        ),
        bounces,
        band_gains,
        broadband_gain,
        gain_db,
        relative_to_direct_db: if is_direct {
            0.0
        } else {
            sanitize_zero(gain_db - direct_db)
        },
        phase_sign: if is_direct {
            1.0
        } else {
            bounces.phase_sign(&scene.materials)
        },
        energy: sanitize_zero(broadband_gain * broadband_gain),
        is_direct,
    }
}

fn build_direct_sound_tap(scene: &ShoeboxScene) -> ImageSourceTap {
    let ref_dist = if scene.config.normalize_to_direct {
        scene.direct_distance_m()
    } else {
        0.0
    };
    let idx = ImageSourceIndex {
        mx: 0,
        my: 0,
        mz: 0,
        px: 0,
        py: 0,
        pz: 0,
        order: 0,
    };
    build_tap(scene, idx, scene.source_pos, ref_dist, 0.0, true)
}

pub fn truncate_taps(
    mut candidates: Vec<ImageSourceTap>,
    policy: TapTruncationPolicy,
    max_taps: usize,
) -> (Vec<ImageSourceTap>, TruncationReport) {
    let total_candidates = candidates.len();
    let total_candidate_energy: f64 = candidates.iter().map(|t| t.energy).sum();
    candidates.sort_by(|a, b| match policy {
        TapTruncationPolicy::ArrivalTime => a
            .delay_ms
            .total_cmp(&b.delay_ms)
            .then_with(|| b.energy.total_cmp(&a.energy))
            .then_with(|| a.index.cmp(&b.index)),
        TapTruncationPolicy::OrderThenEnergy => a
            .index
            .order
            .cmp(&b.index.order)
            .then_with(|| b.energy.total_cmp(&a.energy))
            .then_with(|| a.delay_ms.total_cmp(&b.delay_ms))
            .then_with(|| a.index.cmp(&b.index)),
        TapTruncationPolicy::BroadbandEnergy => b
            .energy
            .total_cmp(&a.energy)
            .then_with(|| a.delay_ms.total_cmp(&b.delay_ms))
            .then_with(|| a.index.cmp(&b.index)),
    });
    let dropped_count = candidates.len().saturating_sub(max_taps);
    candidates.truncate(max_taps);
    candidates.sort_by(|a, b| {
        a.delay_ms
            .total_cmp(&b.delay_ms)
            .then_with(|| a.index.cmp(&b.index))
    });
    for (idx, tap) in candidates.iter_mut().enumerate() {
        tap.tap_id = idx + 1;
    }
    let retained_energy: f64 = candidates.iter().map(|t| t.energy).sum();
    let ratio = if total_candidate_energy > GAIN_EPSILON * GAIN_EPSILON {
        sanitize_zero((retained_energy / total_candidate_energy).clamp(0.0, 1.0))
    } else {
        1.0
    };
    let report = TruncationReport {
        total_candidates,
        retained_count: candidates.len(),
        dropped_count,
        policy,
        total_candidate_energy: sanitize_zero(total_candidate_energy),
        retained_energy: sanitize_zero(retained_energy),
        retained_energy_ratio: ratio,
    };
    (candidates, report)
}

pub fn compute_order_stats(taps: &[ImageSourceTap]) -> BTreeMap<u8, OrderStats> {
    let total_energy: f64 = taps.iter().map(|t| t.energy).sum();
    let mut grouped: BTreeMap<u8, Vec<&ImageSourceTap>> = BTreeMap::new();
    for tap in taps {
        grouped.entry(tap.index.order).or_default().push(tap);
    }
    grouped
        .into_iter()
        .map(|(order, list)| {
            let sum_e: f64 = list.iter().map(|t| t.energy).sum();
            let share = if total_energy > GAIN_EPSILON * GAIN_EPSILON {
                sum_e / total_energy
            } else {
                0.0
            };
            (
                order,
                OrderStats {
                    order,
                    tap_count: list.len(),
                    min_delay_ms: list
                        .iter()
                        .map(|t| t.delay_ms)
                        .reduce(f64::min)
                        .map_or(0.0, sanitize_zero),
                    max_delay_ms: list
                        .iter()
                        .map(|t| t.delay_ms)
                        .reduce(f64::max)
                        .map_or(0.0, sanitize_zero),
                    total_energy: sanitize_zero(sum_e),
                    energy_share: sanitize_zero(share),
                },
            )
        })
        .collect()
}

pub fn compute_wall_stats(taps: &[ImageSourceTap]) -> BTreeMap<WallFace, WallContributionStats> {
    WallFace::all()
        .into_iter()
        .map(|wall| {
            let (mut bounce_sum, mut tap_touches, mut weighted_energy) = (0u64, 0usize, 0.0);
            for tap in taps {
                let count = tap.bounces.get(wall);
                if count > 0 {
                    bounce_sum += u64::from(count);
                    tap_touches += 1;
                    weighted_energy += tap.energy
                        * (f64::from(count) / f64::from(tap.bounces.total_bounces().max(1)));
                }
            }
            (
                wall,
                WallContributionStats {
                    wall,
                    bounce_sum,
                    tap_touches,
                    weighted_energy: sanitize_zero(weighted_energy),
                },
            )
        })
        .collect()
}

pub fn compute_clarity_metrics(
    direct: &ImageSourceTap,
    taps: &[ImageSourceTap],
) -> RoomClarityMetrics {
    let t0 = direct.delay_ms;
    let first_reflection_ms = taps
        .iter()
        .filter(|t| !t.is_direct)
        .map(|t| t.delay_ms)
        .reduce(f64::min)
        .map(sanitize_zero);
    let (mut e0_50, mut e50p, mut e0_80, mut e80p) = (direct.energy, 0.0, direct.energy, 0.0);
    let (mut e_lat_80, mut e_ref_80) = (0.0, 0.0);
    for tap in taps.iter().filter(|t| !t.is_direct) {
        let rel = (tap.delay_ms - t0).max(0.0);
        let sin_sq = tap.angles.azimuth_rad.sin().powi(2);
        if rel <= 50.0 {
            e0_50 += tap.energy;
        } else {
            e50p += tap.energy;
        }
        if rel <= 80.0 {
            e0_80 += tap.energy;
            e_ref_80 += tap.energy;
            if rel >= 5.0 {
                e_lat_80 += tap.energy * sin_sq;
            }
        } else {
            e80p += tap.energy;
        }
    }
    RoomClarityMetrics {
        direct_delay_ms: t0,
        first_reflection_ms,
        itdg_ms: first_reflection_ms.map(|fr| sanitize_zero((fr - t0).max(0.0))),
        c50_db: sanitize_zero(10.0 * (e0_50.max(GAIN_EPSILON) / e50p.max(GAIN_EPSILON)).log10()),
        c80_db: sanitize_zero(10.0 * (e0_80.max(GAIN_EPSILON) / e80p.max(GAIN_EPSILON)).log10()),
        d50_ratio: sanitize_zero((e0_50 / (e0_50 + e50p).max(GAIN_EPSILON)).clamp(0.0, 1.0)),
        lf80_ratio: if e_ref_80 > GAIN_EPSILON * GAIN_EPSILON {
            sanitize_zero((e_lat_80 / e_ref_80).clamp(0.0, 1.0))
        } else {
            0.0
        },
    }
}

fn fnv1a_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

pub fn compute_report_fingerprint(
    scene: &ShoeboxScene,
    taps: &[ImageSourceTap],
    mixing_time: &MixingTimeEstimate,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    fnv1a_u64(&mut h, u64::from(SPEC_VERSION));
    for v in [
        scene.dimensions.width_x_m,
        scene.dimensions.depth_y_m,
        scene.dimensions.height_z_m,
        scene.source_pos.x,
        scene.source_pos.y,
        scene.source_pos.z,
        scene.listener_pos.x,
        scene.listener_pos.y,
        scene.listener_pos.z,
        mixing_time.selected_ms,
    ] {
        fnv1a_u64(&mut h, sanitize_zero(v).to_bits());
    }
    for n in [
        u64::from(scene.config.max_order),
        scene.config.max_taps as u64,
        u64::from(scene.config.sample_rate_hz),
        taps.len() as u64,
    ] {
        fnv1a_u64(&mut h, n);
    }
    for tap in taps {
        for n in [
            tap.tap_id as u64,
            u64::from(tap.index.order),
            tap.index.mx as i64 as u64,
            tap.index.my as i64 as u64,
            tap.index.mz as i64 as u64,
        ] {
            fnv1a_u64(&mut h, n);
        }
        for v in [
            tap.delay_ms,
            tap.broadband_gain,
            tap.angles.azimuth_deg,
            tap.angles.elevation_deg,
        ] {
            fnv1a_u64(&mut h, sanitize_zero(v).to_bits());
        }
    }
    h
}

pub fn solve_shoebox_image_sources(
    scene: &ShoeboxScene,
) -> Result<ShoeboxSolveReport, ShoeboxImageSourceError> {
    scene.validate()?;
    let direct_sound = build_direct_sound_tap(scene);
    let ref_dist = if scene.config.normalize_to_direct {
        direct_sound.distance_m
    } else {
        0.0
    };
    let max_order = i32::from(scene.config.max_order);
    let (mut candidates, mut seen) = (Vec::new(), BTreeSet::new());

    for mx in -max_order..=max_order {
        for my in -max_order..=max_order {
            for mz in -max_order..=max_order {
                for bits in 0..8u8 {
                    let (px, py, pz) = (bits & 1, (bits >> 1) & 1, (bits >> 2) & 1);
                    let order = axis_order(mx, i32::from(px))
                        + axis_order(my, i32::from(py))
                        + axis_order(mz, i32::from(pz));
                    if order == 0 || order > scene.config.max_order {
                        continue;
                    }
                    let idx = ImageSourceIndex {
                        mx: mx as i8,
                        my: my as i8,
                        mz: mz as i8,
                        px,
                        py,
                        pz,
                        order,
                    };
                    if !seen.insert(idx) {
                        continue;
                    }
                    let pos = compute_image_source_position(
                        &scene.dimensions,
                        &scene.source_pos,
                        idx.mx,
                        idx.my,
                        idx.mz,
                        px,
                        py,
                        pz,
                    );
                    let tap = build_tap(scene, idx, pos, ref_dist, direct_sound.gain_db, false);
                    if tap.delay_ms <= scene.config.early_cutoff_ms
                        && tap.gain_db >= scene.config.min_gain_db
                    {
                        candidates.push(tap);
                    }
                }
            }
        }
    }

    let (mut taps, truncation) = truncate_taps(
        candidates,
        scene.config.truncation_policy,
        scene.config.max_taps,
    );
    if scene.config.include_direct_sound {
        taps.insert(0, direct_sound.clone());
    }
    let rt60 = estimate_rt60(
        &scene.dimensions,
        &scene.materials,
        scene.speed_of_sound_m_s,
        scene.use_air_absorption,
    );
    let mixing_time = estimate_mixing_time(
        &scene.dimensions,
        &rt60,
        scene.speed_of_sound_m_s,
        scene.config.mixing_time_method,
        scene.config.target_echo_density,
    );
    let fingerprint_fnv1a64 = compute_report_fingerprint(scene, &taps, &mixing_time);

    Ok(ShoeboxSolveReport {
        spec_version: SPEC_VERSION,
        fingerprint_fnv1a64,
        scene_volume_m3: scene.dimensions.volume_m3(),
        scene_surface_area_m2: scene.dimensions.surface_area_m2(),
        mean_free_path_m: scene.dimensions.mean_free_path_m(),
        order_stats: compute_order_stats(&taps),
        wall_stats: compute_wall_stats(&taps),
        clarity: compute_clarity_metrics(&direct_sound, &taps),
        direct_sound,
        taps,
        truncation,
        rt60,
        mixing_time,
    })
}

pub fn validate_solve_report(
    report: &ShoeboxSolveReport,
    scene: &ShoeboxScene,
) -> Result<(), ShoeboxImageSourceError> {
    if report.spec_version != SPEC_VERSION {
        return Err(ShoeboxImageSourceError::ReportIntegrityMismatch {
            detail: String::from("规范版本号不一致"),
        });
    }
    if compute_report_fingerprint(scene, &report.taps, &report.mixing_time)
        != report.fingerprint_fnv1a64
    {
        return Err(ShoeboxImageSourceError::ReportIntegrityMismatch {
            detail: String::from("FNV-1a 指纹不匹配"),
        });
    }
    if report.truncation.retained_count + report.truncation.dropped_count
        != report.truncation.total_candidates
    {
        return Err(ShoeboxImageSourceError::ReportIntegrityMismatch {
            detail: String::from("抽头截断计数不守恒"),
        });
    }
    if report.truncation.retained_count > scene.config.max_taps {
        return Err(ShoeboxImageSourceError::ReportIntegrityMismatch {
            detail: String::from("保留抽头数量超过预算上限"),
        });
    }
    let mut prev = -1.0;
    for tap in &report.taps {
        if !tap.distance_m.is_finite()
            || !tap.delay_ms.is_finite()
            || !tap.broadband_gain.is_finite()
        {
            return Err(ShoeboxImageSourceError::ReportIntegrityMismatch {
                detail: String::from("反射抽头存在非有限数值"),
            });
        }
        if tap.delay_ms + 1.0e-12 < prev {
            return Err(ShoeboxImageSourceError::ReportIntegrityMismatch {
                detail: String::from("反射抽头未按到达延迟升序排列"),
            });
        }
        prev = tap.delay_ms;
    }
    Ok(())
}
