use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_ROOM_DIM_M: f64 = 1.0;
const MAX_ROOM_DIM_M: f64 = 120.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 300.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 400.0;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_TEMPERATURE_C: f64 = -20.0;
const MAX_TEMPERATURE_C: f64 = 60.0;
const MIN_HUMIDITY_PCT: f64 = 0.0;
const MAX_HUMIDITY_PCT: f64 = 100.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_REFLECTION_ORDER: u8 = 1;
const MAX_REFLECTION_ORDER: u8 = 3;
const OCTAVE_BAND_COUNT: usize = 6;
const WALL_COUNT: usize = 6;
const MIN_DISTANCE_EPS_M: f64 = 1.0e-4;
const WALL_BOUND_TOLERANCE_M: f64 = 1.0e-5;
const DENORMAL_FLOOR: f64 = 1.0e-20;
const MAX_TAP_BUDGET_LIMIT: usize = 62;
const MAX_DELAY_WINDOW_MS: f64 = 2_000.0;
const MIN_ENERGY_FLOOR_DB: f64 = -160.0;
const MAX_ENERGY_FLOOR_DB: f64 = 0.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const RAD_TO_DEG: f64 = 180.0 / std::f64::consts::PI;
const SABINE_FACTOR: f64 = 0.161;
const MIN_AIR_ABS_DB_PER_M: f64 = 0.0;
const MAX_AIR_ABS_DB_PER_M: f64 = 0.25;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImageSourceSpecError {
    NonFiniteInput {
        field: &'static str,
    },
    RoomDimensionOutOfRange {
        axis: &'static str,
    },
    PositionOutsideRoom {
        entity: &'static str,
    },
    PositionOnWallBoundary {
        entity: &'static str,
    },
    SpeedOfSoundOutOfRange,
    TemperatureOutOfRange,
    HumidityOutOfRange,
    SampleRateOutOfRange,
    ReflectionOrderOutOfRange {
        order: u8,
    },
    AbsorptionOutOfRange {
        wall_label: &'static str,
        band_hz: u32,
    },
    ScatteringOutOfRange {
        wall_label: &'static str,
    },
    InvalidTapBudget {
        requested: usize,
    },
    InvalidDelayWindow,
    DegenerateDirectPath,
    InvalidEnergyFloorDb,
    InvalidAirAbsorption,
    MissingWallMaterial {
        wall_label: &'static str,
    },
    InvalidReferenceDistance,
    InvalidDirectionVector,
    InvalidVisibilityCone,
    InvalidMergeTolerance,
}

impl ImageSourceSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteInput { .. } => "输入参数包含非法非有限数值",
            Self::RoomDimensionOutOfRange { .. } => "矩形房间尺寸超出允许范围（1.0 至 120.0 米）",
            Self::PositionOutsideRoom { .. } => "声源或听音位置位于矩形房间边界之外",
            Self::PositionOnWallBoundary { .. } => "声源或听音位置过近或紧贴墙面边界",
            Self::SpeedOfSoundOutOfRange => "声速超出允许范围（300.0 至 400.0 米/秒）",
            Self::TemperatureOutOfRange => "环境温度超出允许范围（-20.0 至 60.0 摄氏度）",
            Self::HumidityOutOfRange => "相对湿度超出允许范围（0.0% 至 100.0%）",
            Self::SampleRateOutOfRange => "采样率超出允许范围（8000 至 384000 赫兹）",
            Self::ReflectionOrderOutOfRange { .. } => "虚声源反射阶数超出支持范围（仅限一至三阶）",
            Self::AbsorptionOutOfRange { .. } => "墙面频段吸声系数超出合法区间 [0.0, 0.9999]",
            Self::ScatteringOutOfRange { .. } => "墙面散射系数超出合法区间 [0.0, 1.0]",
            Self::InvalidTapBudget { .. } => "最大反射抽头预算必须位于 1 至 62 之间",
            Self::InvalidDelayWindow => "反射到达时间差窗口无效",
            Self::DegenerateDirectPath => "直达声路径长度过小，声源与听音位置重合",
            Self::InvalidEnergyFloorDb => "能量裁剪阈值分贝值超出合法区间 [-160.0, 0.0]",
            Self::InvalidAirAbsorption => "空气吸声衰减系数超出合法区间 [0.0, 0.25]",
            Self::MissingWallMaterial { .. } => "六面墙体材质配置不完整，存在缺失墙面",
            Self::InvalidReferenceDistance => "参考衰减距离必须大于零且为有限正数",
            Self::InvalidDirectionVector => "反射方向矢量模长过小，无法归一化为单位矢量",
            Self::InvalidVisibilityCone => "听音可见性锥角配置超出合法区间（0 至 180 度）",
            Self::InvalidMergeTolerance => "重合抽头合并时间容差无效",
        }
    }
}

impl fmt::Display for ImageSourceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => {
                write!(f, "{}（字段：{}）", self.message_zh(), field)
            }
            Self::RoomDimensionOutOfRange { axis } => {
                write!(f, "{}（轴向：{}）", self.message_zh(), axis)
            }
            Self::PositionOutsideRoom { entity } => {
                write!(f, "{}（对象：{}）", self.message_zh(), entity)
            }
            Self::PositionOnWallBoundary { entity } => {
                write!(f, "{}（对象：{}）", self.message_zh(), entity)
            }
            Self::ReflectionOrderOutOfRange { order } => {
                write!(f, "{}（当前值：{}）", self.message_zh(), order)
            }
            Self::AbsorptionOutOfRange {
                wall_label,
                band_hz,
            } => {
                write!(
                    f,
                    "{}（墙面：{}，频段：{} Hz）",
                    self.message_zh(),
                    wall_label,
                    band_hz
                )
            }
            Self::ScatteringOutOfRange { wall_label } => {
                write!(f, "{}（墙面：{}）", self.message_zh(), wall_label)
            }
            Self::InvalidTapBudget { requested } => {
                write!(f, "{}（请求值：{}）", self.message_zh(), requested)
            }
            Self::MissingWallMaterial { wall_label } => {
                write!(f, "{}（缺失墙面：{}）", self.message_zh(), wall_label)
            }
            _ => write!(f, "{}", self.message_zh()),
        }
    }
}

impl std::error::Error for ImageSourceSpecError {}

#[inline]
pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

#[inline]
fn require_finite(value: f64, field: &'static str) -> Result<f64, ImageSourceSpecError> {
    if value.is_finite() {
        Ok(sanitize_f64(value))
    } else {
        Err(ImageSourceSpecError::NonFiniteInput { field })
    }
}

#[inline]
fn fnv1a_extend_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[inline]
fn fnv1a_extend_u64(hash: u64, value: u64) -> u64 {
    fnv1a_extend_bytes(hash, &value.to_le_bytes())
}

#[inline]
fn fnv1a_extend_f64(hash: u64, value: f64) -> u64 {
    let cleaned = sanitize_f64(value);
    fnv1a_extend_bytes(hash, &cleaned.to_bits().to_le_bytes())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn validate(self, entity: &'static str) -> Result<Self, ImageSourceSpecError> {
        Ok(Self {
            x: require_finite(self.x, entity)?,
            y: require_finite(self.y, entity)?,
            z: require_finite(self.z, entity)?,
        })
    }

    #[inline]
    pub fn add(self, other: Self) -> Self {
        Self {
            x: sanitize_f64(self.x + other.x),
            y: sanitize_f64(self.y + other.y),
            z: sanitize_f64(self.z + other.z),
        }
    }

    #[inline]
    pub fn sub(self, other: Self) -> Self {
        Self {
            x: sanitize_f64(self.x - other.x),
            y: sanitize_f64(self.y - other.y),
            z: sanitize_f64(self.z - other.z),
        }
    }

    #[inline]
    pub fn scale(self, factor: f64) -> Self {
        Self {
            x: sanitize_f64(self.x * factor),
            y: sanitize_f64(self.y * factor),
            z: sanitize_f64(self.z * factor),
        }
    }

    #[inline]
    pub fn dot(self, other: Self) -> f64 {
        sanitize_f64(self.x * other.x + self.y * other.y + self.z * other.z)
    }

    #[inline]
    pub fn cross(self, other: Self) -> Self {
        Self {
            x: sanitize_f64(self.y * other.z - self.z * other.y),
            y: sanitize_f64(self.z * other.x - self.x * other.z),
            z: sanitize_f64(self.x * other.y - self.y * other.x),
        }
    }

    #[inline]
    pub fn norm_sq(self) -> f64 {
        self.dot(self)
    }

    #[inline]
    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    #[inline]
    pub fn distance_to(self, other: Self) -> f64 {
        self.sub(other).norm()
    }

    #[inline]
    pub fn lerp(self, other: Self, t: f64) -> Self {
        let clamped_t = if t.is_finite() { t } else { 0.0 };
        Self {
            x: sanitize_f64(self.x + (other.x - self.x) * clamped_t),
            y: sanitize_f64(self.y + (other.y - self.y) * clamped_t),
            z: sanitize_f64(self.z + (other.z - self.z) * clamped_t),
        }
    }

    pub fn axis(self, index: usize) -> f64 {
        match index {
            0 => self.x,
            1 => self.y,
            _ => self.z,
        }
    }

    pub fn to_unit_direction(self) -> Result<UnitDirection, ImageSourceSpecError> {
        UnitDirection::from_vec3(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitDirection {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl UnitDirection {
    pub fn from_vec3(vector: Vec3) -> Result<Self, ImageSourceSpecError> {
        let clean = vector.validate("direction")?;
        let length = clean.norm();
        if length < MIN_DISTANCE_EPS_M {
            return Err(ImageSourceSpecError::InvalidDirectionVector);
        }
        let inv = 1.0 / length;
        Ok(Self {
            x: sanitize_f64(clean.x * inv),
            y: sanitize_f64(clean.y * inv),
            z: sanitize_f64(clean.z * inv),
        })
    }

    pub fn default_forward() -> Self {
        Self {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        }
    }

    #[inline]
    pub fn as_vec3(self) -> Vec3 {
        Vec3::new(self.x, self.y, self.z)
    }

    #[inline]
    pub fn dot(self, other: Self) -> f64 {
        sanitize_f64(self.x * other.x + self.y * other.y + self.z * other.z).clamp(-1.0, 1.0)
    }

    #[inline]
    pub fn norm(self) -> f64 {
        self.as_vec3().norm()
    }

    #[inline]
    pub fn azimuth_rad(self) -> f64 {
        sanitize_f64(self.x.atan2(self.y))
    }

    #[inline]
    pub fn azimuth_deg(self) -> f64 {
        sanitize_f64(self.azimuth_rad() * RAD_TO_DEG)
    }

    #[inline]
    pub fn elevation_rad(self) -> f64 {
        let z_clamped = self.z.clamp(-1.0, 1.0);
        sanitize_f64(z_clamped.asin())
    }

    #[inline]
    pub fn elevation_deg(self) -> f64 {
        sanitize_f64(self.elevation_rad() * RAD_TO_DEG)
    }

    #[inline]
    pub fn angle_between_deg(self, other: Self) -> f64 {
        sanitize_f64(self.dot(other).acos() * RAD_TO_DEG)
    }

    #[inline]
    pub fn to_spherical(self, distance_m: f64) -> SphericalCoords {
        SphericalCoords {
            azimuth_deg: self.azimuth_deg(),
            elevation_deg: self.elevation_deg(),
            distance_m: sanitize_f64(distance_m),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SphericalCoords {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum WallId {
    LeftXMin,
    RightXMax,
    FrontYMin,
    BackYMax,
    FloorZMin,
    CeilingZMax,
}

impl WallId {
    pub fn all() -> [Self; WALL_COUNT] {
        [
            Self::LeftXMin,
            Self::RightXMax,
            Self::FrontYMin,
            Self::BackYMax,
            Self::FloorZMin,
            Self::CeilingZMax,
        ]
    }

    pub fn axis_index(self) -> usize {
        match self {
            Self::LeftXMin | Self::RightXMax => 0,
            Self::FrontYMin | Self::BackYMax => 1,
            Self::FloorZMin | Self::CeilingZMax => 2,
        }
    }

    pub fn is_max_face(self) -> bool {
        matches!(self, Self::RightXMax | Self::BackYMax | Self::CeilingZMax)
    }

    pub fn from_axis_face(axis_index: usize, is_max: bool) -> Self {
        match (axis_index, is_max) {
            (0, false) => Self::LeftXMin,
            (0, true) => Self::RightXMax,
            (1, false) => Self::FrontYMin,
            (1, true) => Self::BackYMax,
            (_, false) => Self::FloorZMin,
            (_, true) => Self::CeilingZMax,
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::LeftXMin => Self::RightXMax,
            Self::RightXMax => Self::LeftXMin,
            Self::FrontYMin => Self::BackYMax,
            Self::BackYMax => Self::FrontYMin,
            Self::FloorZMin => Self::CeilingZMax,
            Self::CeilingZMax => Self::FloorZMin,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LeftXMin => "左墙",
            Self::RightXMax => "右墙",
            Self::FrontYMin => "前墙",
            Self::BackYMax => "后墙",
            Self::FloorZMin => "地板",
            Self::CeilingZMax => "天花板",
        }
    }

    pub fn inward_normal(self) -> UnitDirection {
        match self {
            Self::LeftXMin => UnitDirection {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
            Self::RightXMax => UnitDirection {
                x: -1.0,
                y: 0.0,
                z: 0.0,
            },
            Self::FrontYMin => UnitDirection {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            Self::BackYMax => UnitDirection {
                x: 0.0,
                y: -1.0,
                z: 0.0,
            },
            Self::FloorZMin => UnitDirection {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
            Self::CeilingZMax => UnitDirection {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum OctaveBand {
    Hz125,
    Hz250,
    Hz500,
    Hz1000,
    Hz2000,
    Hz4000,
}

impl OctaveBand {
    pub fn all() -> [Self; OCTAVE_BAND_COUNT] {
        [
            Self::Hz125,
            Self::Hz250,
            Self::Hz500,
            Self::Hz1000,
            Self::Hz2000,
            Self::Hz4000,
        ]
    }

    pub fn index(self) -> usize {
        match self {
            Self::Hz125 => 0,
            Self::Hz250 => 1,
            Self::Hz500 => 2,
            Self::Hz1000 => 3,
            Self::Hz2000 => 4,
            Self::Hz4000 => 5,
        }
    }

    pub fn center_hz(self) -> u32 {
        match self {
            Self::Hz125 => 125,
            Self::Hz250 => 250,
            Self::Hz500 => 500,
            Self::Hz1000 => 1000,
            Self::Hz2000 => 2000,
            Self::Hz4000 => 4000,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Hz125 => "125 赫兹",
            Self::Hz250 => "250 赫兹",
            Self::Hz500 => "500 赫兹",
            Self::Hz1000 => "1000 赫兹",
            Self::Hz2000 => "2000 赫兹",
            Self::Hz4000 => "4000 赫兹",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandSpectrum {
    pub values: [f64; OCTAVE_BAND_COUNT],
}

impl BandSpectrum {
    pub fn new(values: [f64; OCTAVE_BAND_COUNT]) -> Self {
        let mut cleaned = [0.0; OCTAVE_BAND_COUNT];
        for (idx, value) in values.iter().enumerate() {
            cleaned[idx] = sanitize_f64(*value);
        }
        Self { values: cleaned }
    }

    pub fn uniform(value: f64) -> Self {
        let v = sanitize_f64(value);
        Self {
            values: [v; OCTAVE_BAND_COUNT],
        }
    }

    pub fn unity() -> Self {
        Self::uniform(1.0)
    }

    pub fn get(self, band: OctaveBand) -> f64 {
        self.values[band.index()]
    }

    pub fn set(&mut self, band: OctaveBand, value: f64) {
        self.values[band.index()] = sanitize_f64(value);
    }

    pub fn mul_elem(self, other: Self) -> Self {
        let mut out = [0.0; OCTAVE_BAND_COUNT];
        for idx in 0..OCTAVE_BAND_COUNT {
            out[idx] = sanitize_f64(self.values[idx] * other.values[idx]);
        }
        Self { values: out }
    }

    pub fn scale(self, factor: f64) -> Self {
        let mut out = [0.0; OCTAVE_BAND_COUNT];
        for idx in 0..OCTAVE_BAND_COUNT {
            out[idx] = sanitize_f64(self.values[idx] * factor);
        }
        Self { values: out }
    }

    pub fn add_elem(self, other: Self) -> Self {
        let mut out = [0.0; OCTAVE_BAND_COUNT];
        for idx in 0..OCTAVE_BAND_COUNT {
            out[idx] = sanitize_f64(self.values[idx] + other.values[idx]);
        }
        Self { values: out }
    }

    pub fn validate_absorption(self, wall_label: &'static str) -> Result<(), ImageSourceSpecError> {
        for band in OctaveBand::all() {
            let v = self.get(band);
            if !v.is_finite() || !(0.0..=0.9999).contains(&v) {
                return Err(ImageSourceSpecError::AbsorptionOutOfRange {
                    wall_label,
                    band_hz: band.center_hz(),
                });
            }
        }
        Ok(())
    }

    pub fn mean(self) -> f64 {
        let mut sum = 0.0;
        for v in self.values {
            sum += v;
        }
        sanitize_f64(sum / OCTAVE_BAND_COUNT as f64)
    }

    pub fn rms(self) -> f64 {
        let mut sum_sq = 0.0;
        for v in self.values {
            sum_sq += v * v;
        }
        sanitize_f64((sum_sq / OCTAVE_BAND_COUNT as f64).sqrt())
    }

    pub fn broadband_energy(self) -> f64 {
        let mut sum_sq = 0.0;
        for v in self.values {
            sum_sq += v * v;
        }
        sanitize_f64(sum_sq / OCTAVE_BAND_COUNT as f64)
    }

    pub fn min_value(self) -> f64 {
        let mut min_v = self.values[0];
        for v in &self.values[1..] {
            if *v < min_v {
                min_v = *v;
            }
        }
        sanitize_f64(min_v)
    }

    pub fn max_value(self) -> f64 {
        let mut max_v = self.values[0];
        for v in &self.values[1..] {
            if *v > max_v {
                max_v = *v;
            }
        }
        sanitize_f64(max_v)
    }

    pub fn to_btree_map(self) -> BTreeMap<OctaveBand, f64> {
        let mut map = BTreeMap::new();
        for band in OctaveBand::all() {
            map.insert(band, self.get(band));
        }
        map
    }

    pub fn from_btree_map(map: &BTreeMap<OctaveBand, f64>, fallback: f64) -> Self {
        let mut values = [sanitize_f64(fallback); OCTAVE_BAND_COUNT];
        for band in OctaveBand::all() {
            if let Some(val) = map.get(&band) {
                values[band.index()] = sanitize_f64(*val);
            }
        }
        Self { values }
    }

    pub fn pow_scalar(self, count: u8) -> Self {
        if count == 0 {
            return Self::unity();
        }
        let mut out = [0.0; OCTAVE_BAND_COUNT];
        let exp = i32::from(count);
        for idx in 0..OCTAVE_BAND_COUNT {
            out[idx] = sanitize_f64(self.values[idx].powi(exp));
        }
        Self { values: out }
    }

    pub fn extend_hash(self, mut hash: u64) -> u64 {
        for v in self.values {
            hash = fnv1a_extend_f64(hash, v);
        }
        hash
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum WallMaterialPreset {
    Concrete,
    Brick,
    GypsumBoard,
    WoodPanel,
    HeavyCurtain,
    AcousticFoam,
    CarpetFloor,
    GlassWindow,
    MineralWool,
    DiffuserWood,
}

impl WallMaterialPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Concrete => "清水混凝土",
            Self::Brick => "实心砖墙",
            Self::GypsumBoard => "石膏板隔墙",
            Self::WoodPanel => "实木饰面板",
            Self::HeavyCurtain => "厚重吸声幕布",
            Self::AcousticFoam => "聚氨酯吸声海绵",
            Self::CarpetFloor => "厚绒地毯",
            Self::GlassWindow => "双层玻璃窗",
            Self::MineralWool => "岩棉吸声板",
            Self::DiffuserWood => "木质二次余数扩散体",
        }
    }

    pub fn into_material(self) -> WallMaterial {
        let (coeffs, scattering, phase_inversion) = match self {
            Self::Concrete => ([0.01, 0.01, 0.02, 0.02, 0.02, 0.03], 0.05, false),
            Self::Brick => ([0.03, 0.03, 0.03, 0.04, 0.05, 0.07], 0.12, false),
            Self::GypsumBoard => ([0.29, 0.10, 0.05, 0.04, 0.07, 0.09], 0.08, false),
            Self::WoodPanel => ([0.15, 0.11, 0.10, 0.07, 0.06, 0.07], 0.15, false),
            Self::HeavyCurtain => ([0.14, 0.35, 0.55, 0.72, 0.70, 0.65], 0.35, true),
            Self::AcousticFoam => ([0.12, 0.32, 0.68, 0.85, 0.90, 0.88], 0.30, false),
            Self::CarpetFloor => ([0.02, 0.06, 0.14, 0.37, 0.60, 0.65], 0.25, false),
            Self::GlassWindow => ([0.18, 0.06, 0.04, 0.03, 0.02, 0.02], 0.04, false),
            Self::MineralWool => ([0.20, 0.52, 0.82, 0.92, 0.95, 0.93], 0.32, false),
            Self::DiffuserWood => ([0.08, 0.10, 0.14, 0.16, 0.18, 0.20], 0.65, false),
        };
        WallMaterial {
            label_zh: self.label_zh(),
            absorption: BandSpectrum::new(coeffs),
            scattering,
            phase_inversion,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WallMaterial {
    pub label_zh: &'static str,
    pub absorption: BandSpectrum,
    pub scattering: f64,
    pub phase_inversion: bool,
}

impl WallMaterial {
    pub fn custom(
        label_zh: &'static str,
        absorption: BandSpectrum,
        scattering: f64,
        phase_inversion: bool,
    ) -> Result<Self, ImageSourceSpecError> {
        let material = Self {
            label_zh,
            absorption,
            scattering: require_finite(scattering, "scattering")?,
            phase_inversion,
        };
        material.validate(label_zh)?;
        Ok(material)
    }

    pub fn validate(&self, wall_label: &'static str) -> Result<(), ImageSourceSpecError> {
        self.absorption.validate_absorption(wall_label)?;
        if !self.scattering.is_finite() || !(0.0..=1.0).contains(&self.scattering) {
            return Err(ImageSourceSpecError::ScatteringOutOfRange { wall_label });
        }
        Ok(())
    }

    pub fn reflection_amplitude_spectrum(&self, use_scattering_penalty: bool) -> BandSpectrum {
        let scatter_factor = if use_scattering_penalty {
            (1.0 - self.scattering).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let mut amps = [0.0; OCTAVE_BAND_COUNT];
        for idx in 0..OCTAVE_BAND_COUNT {
            let alpha = self.absorption.values[idx].clamp(0.0, 0.9999);
            let specular_energy = ((1.0 - alpha) * scatter_factor).max(0.0);
            amps[idx] = sanitize_f64(specular_energy.sqrt());
        }
        BandSpectrum::new(amps)
    }

    pub fn reflection_amplitude_for_band(
        &self,
        band: OctaveBand,
        use_scattering_penalty: bool,
    ) -> f64 {
        self.reflection_amplitude_spectrum(use_scattering_penalty)
            .get(band)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RoomMaterials {
    walls: BTreeMap<WallId, WallMaterial>,
}

impl RoomMaterials {
    pub fn new(walls: BTreeMap<WallId, WallMaterial>) -> Result<Self, ImageSourceSpecError> {
        let materials = Self { walls };
        materials.validate()?;
        Ok(materials)
    }

    pub fn from_preset_all(preset: WallMaterialPreset) -> Self {
        let mut walls = BTreeMap::new();
        for wall in WallId::all() {
            walls.insert(wall, preset.into_material());
        }
        Self { walls }
    }

    pub fn studio_control_room() -> Self {
        let mut walls = BTreeMap::new();
        walls.insert(
            WallId::LeftXMin,
            WallMaterialPreset::AcousticFoam.into_material(),
        );
        walls.insert(
            WallId::RightXMax,
            WallMaterialPreset::AcousticFoam.into_material(),
        );
        walls.insert(
            WallId::FrontYMin,
            WallMaterialPreset::MineralWool.into_material(),
        );
        walls.insert(
            WallId::BackYMax,
            WallMaterialPreset::DiffuserWood.into_material(),
        );
        walls.insert(
            WallId::FloorZMin,
            WallMaterialPreset::CarpetFloor.into_material(),
        );
        walls.insert(
            WallId::CeilingZMax,
            WallMaterialPreset::MineralWool.into_material(),
        );
        Self { walls }
    }

    pub fn live_recording_room() -> Self {
        let mut walls = BTreeMap::new();
        walls.insert(
            WallId::LeftXMin,
            WallMaterialPreset::WoodPanel.into_material(),
        );
        walls.insert(
            WallId::RightXMax,
            WallMaterialPreset::WoodPanel.into_material(),
        );
        walls.insert(WallId::FrontYMin, WallMaterialPreset::Brick.into_material());
        walls.insert(
            WallId::BackYMax,
            WallMaterialPreset::DiffuserWood.into_material(),
        );
        walls.insert(
            WallId::FloorZMin,
            WallMaterialPreset::WoodPanel.into_material(),
        );
        walls.insert(
            WallId::CeilingZMax,
            WallMaterialPreset::GypsumBoard.into_material(),
        );
        Self { walls }
    }

    pub fn concert_box() -> Self {
        let mut walls = BTreeMap::new();
        walls.insert(
            WallId::LeftXMin,
            WallMaterialPreset::WoodPanel.into_material(),
        );
        walls.insert(
            WallId::RightXMax,
            WallMaterialPreset::WoodPanel.into_material(),
        );
        walls.insert(
            WallId::FrontYMin,
            WallMaterialPreset::Concrete.into_material(),
        );
        walls.insert(
            WallId::BackYMax,
            WallMaterialPreset::HeavyCurtain.into_material(),
        );
        walls.insert(
            WallId::FloorZMin,
            WallMaterialPreset::WoodPanel.into_material(),
        );
        walls.insert(
            WallId::CeilingZMax,
            WallMaterialPreset::GypsumBoard.into_material(),
        );
        Self { walls }
    }

    pub fn living_room() -> Self {
        let mut walls = BTreeMap::new();
        walls.insert(
            WallId::LeftXMin,
            WallMaterialPreset::GypsumBoard.into_material(),
        );
        walls.insert(
            WallId::RightXMax,
            WallMaterialPreset::GlassWindow.into_material(),
        );
        walls.insert(
            WallId::FrontYMin,
            WallMaterialPreset::GypsumBoard.into_material(),
        );
        walls.insert(
            WallId::BackYMax,
            WallMaterialPreset::HeavyCurtain.into_material(),
        );
        walls.insert(
            WallId::FloorZMin,
            WallMaterialPreset::CarpetFloor.into_material(),
        );
        walls.insert(
            WallId::CeilingZMax,
            WallMaterialPreset::GypsumBoard.into_material(),
        );
        Self { walls }
    }

    pub fn with_wall(
        mut self,
        wall: WallId,
        material: WallMaterial,
    ) -> Result<Self, ImageSourceSpecError> {
        material.validate(wall.label_zh())?;
        self.walls.insert(wall, material);
        Ok(self)
    }

    pub fn get(&self, wall: WallId) -> Result<&WallMaterial, ImageSourceSpecError> {
        self.walls
            .get(&wall)
            .ok_or(ImageSourceSpecError::MissingWallMaterial {
                wall_label: wall.label_zh(),
            })
    }

    pub fn validate(&self) -> Result<(), ImageSourceSpecError> {
        for wall in WallId::all() {
            let material = self.get(wall)?;
            material.validate(wall.label_zh())?;
        }
        Ok(())
    }

    pub fn as_map(&self) -> &BTreeMap<WallId, WallMaterial> {
        &self.walls
    }

    pub fn total_absorption_sabin_per_band(
        &self,
        room: &ShoeboxRoom,
    ) -> Result<BandSpectrum, ImageSourceSpecError> {
        let mut totals = [0.0; OCTAVE_BAND_COUNT];
        for wall in WallId::all() {
            let area = room.wall_area_m2(wall);
            let mat = self.get(wall)?;
            for idx in 0..OCTAVE_BAND_COUNT {
                totals[idx] += area * mat.absorption.values[idx];
            }
        }
        Ok(BandSpectrum::new(totals))
    }

    pub fn area_weighted_mean_absorption(
        &self,
        room: &ShoeboxRoom,
    ) -> Result<BandSpectrum, ImageSourceSpecError> {
        let surface_area = room.surface_area_m2();
        let sabins = self.total_absorption_sabin_per_band(room)?;
        Ok(sabins.scale(1.0 / surface_area.max(MIN_DISTANCE_EPS_M)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AcousticMedium {
    pub speed_of_sound_mps: f64,
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub air_absorption_db_per_m: BandSpectrum,
}

impl AcousticMedium {
    pub fn default_studio() -> Self {
        Self {
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            temperature_c: 20.0,
            relative_humidity_pct: 50.0,
            air_absorption_db_per_m: BandSpectrum::new([
                0.0004, 0.0011, 0.0028, 0.0050, 0.0099, 0.0228,
            ]),
        }
    }

    pub fn from_speed_mps(speed_of_sound_mps: f64) -> Result<Self, ImageSourceSpecError> {
        let speed = require_finite(speed_of_sound_mps, "speed_of_sound_mps")?;
        if !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&speed) {
            return Err(ImageSourceSpecError::SpeedOfSoundOutOfRange);
        }
        let mut medium = Self::default_studio();
        medium.speed_of_sound_mps = speed;
        Ok(medium)
    }

    pub fn from_temperature_humidity(
        temperature_c: f64,
        relative_humidity_pct: f64,
    ) -> Result<Self, ImageSourceSpecError> {
        let temp = require_finite(temperature_c, "temperature_c")?;
        if !(MIN_TEMPERATURE_C..=MAX_TEMPERATURE_C).contains(&temp) {
            return Err(ImageSourceSpecError::TemperatureOutOfRange);
        }
        let humidity = require_finite(relative_humidity_pct, "relative_humidity_pct")?;
        if !(MIN_HUMIDITY_PCT..=MAX_HUMIDITY_PCT).contains(&humidity) {
            return Err(ImageSourceSpecError::HumidityOutOfRange);
        }
        let base_speed = 331.3 * (1.0 + temp / 273.15).sqrt();
        let humidity_correction = 0.0124 * humidity;
        let speed = sanitize_f64(base_speed + humidity_correction)
            .clamp(MIN_SPEED_OF_SOUND_MPS, MAX_SPEED_OF_SOUND_MPS);
        let dry_factor = 1.0 + ((50.0 - humidity) / 100.0) * 0.45;
        let base_air = [0.0004, 0.0011, 0.0028, 0.0050, 0.0099, 0.0228];
        let mut adjusted = [0.0; OCTAVE_BAND_COUNT];
        for idx in 0..OCTAVE_BAND_COUNT {
            adjusted[idx] = (base_air[idx] * dry_factor).clamp(0.0, MAX_AIR_ABS_DB_PER_M);
        }
        Ok(Self {
            speed_of_sound_mps: speed,
            temperature_c: temp,
            relative_humidity_pct: humidity,
            air_absorption_db_per_m: BandSpectrum::new(adjusted),
        })
    }

    pub fn validate(&self) -> Result<(), ImageSourceSpecError> {
        let speed = require_finite(self.speed_of_sound_mps, "speed_of_sound_mps")?;
        if !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&speed) {
            return Err(ImageSourceSpecError::SpeedOfSoundOutOfRange);
        }
        let temp = require_finite(self.temperature_c, "temperature_c")?;
        if !(MIN_TEMPERATURE_C..=MAX_TEMPERATURE_C).contains(&temp) {
            return Err(ImageSourceSpecError::TemperatureOutOfRange);
        }
        let humidity = require_finite(self.relative_humidity_pct, "relative_humidity_pct")?;
        if !(MIN_HUMIDITY_PCT..=MAX_HUMIDITY_PCT).contains(&humidity) {
            return Err(ImageSourceSpecError::HumidityOutOfRange);
        }
        for value in self.air_absorption_db_per_m.values {
            if !value.is_finite() || !(MIN_AIR_ABS_DB_PER_M..=MAX_AIR_ABS_DB_PER_M).contains(&value)
            {
                return Err(ImageSourceSpecError::InvalidAirAbsorption);
            }
        }
        Ok(())
    }

    pub fn distance_to_delay_ms(&self, distance_m: f64) -> f64 {
        sanitize_f64((distance_m / self.speed_of_sound_mps) * 1_000.0)
    }

    pub fn delay_ms_to_samples(&self, delay_ms: f64, sample_rate_hz: f64) -> f64 {
        sanitize_f64((delay_ms / 1_000.0) * sample_rate_hz)
    }

    pub fn air_attenuation_linear(&self, distance_m: f64) -> BandSpectrum {
        let d = distance_m.max(0.0);
        let mut gains = [1.0; OCTAVE_BAND_COUNT];
        for idx in 0..OCTAVE_BAND_COUNT {
            let atten_db = self.air_absorption_db_per_m.values[idx] * d;
            gains[idx] = sanitize_f64(10.0_f64.powf(-atten_db / 20.0)).clamp(0.0, 1.0);
        }
        BandSpectrum::new(gains)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShoeboxRoom {
    pub length_x_m: f64,
    pub width_y_m: f64,
    pub height_z_m: f64,
}

impl ShoeboxRoom {
    pub fn new(
        length_x_m: f64,
        width_y_m: f64,
        height_z_m: f64,
    ) -> Result<Self, ImageSourceSpecError> {
        let room = Self {
            length_x_m: require_finite(length_x_m, "length_x_m")?,
            width_y_m: require_finite(width_y_m, "width_y_m")?,
            height_z_m: require_finite(height_z_m, "height_z_m")?,
        };
        room.validate()?;
        Ok(room)
    }

    pub fn validate(&self) -> Result<(), ImageSourceSpecError> {
        let dims = [
            ("X", self.length_x_m),
            ("Y", self.width_y_m),
            ("Z", self.height_z_m),
        ];
        for (axis, value) in dims {
            if !value.is_finite() || !(MIN_ROOM_DIM_M..=MAX_ROOM_DIM_M).contains(&value) {
                return Err(ImageSourceSpecError::RoomDimensionOutOfRange { axis });
            }
        }
        Ok(())
    }

    pub fn dimension_on_axis(&self, axis_index: usize) -> f64 {
        match axis_index {
            0 => self.length_x_m,
            1 => self.width_y_m,
            _ => self.height_z_m,
        }
    }

    pub fn wall_coordinate(&self, wall: WallId) -> f64 {
        if wall.is_max_face() {
            self.dimension_on_axis(wall.axis_index())
        } else {
            0.0
        }
    }

    pub fn volume_m3(&self) -> f64 {
        sanitize_f64(self.length_x_m * self.width_y_m * self.height_z_m)
    }

    pub fn surface_area_m2(&self) -> f64 {
        sanitize_f64(
            2.0 * (self.length_x_m * self.width_y_m
                + self.length_x_m * self.height_z_m
                + self.width_y_m * self.height_z_m),
        )
    }

    pub fn wall_area_m2(&self, wall: WallId) -> f64 {
        match wall {
            WallId::LeftXMin | WallId::RightXMax => sanitize_f64(self.width_y_m * self.height_z_m),
            WallId::FrontYMin | WallId::BackYMax => sanitize_f64(self.length_x_m * self.height_z_m),
            WallId::FloorZMin | WallId::CeilingZMax => {
                sanitize_f64(self.length_x_m * self.width_y_m)
            }
        }
    }

    pub fn mean_free_path_m(&self) -> f64 {
        sanitize_f64(4.0 * self.volume_m3() / self.surface_area_m2().max(MIN_DISTANCE_EPS_M))
    }

    pub fn contains_point(&self, point: Vec3, tolerance_m: f64) -> bool {
        point.x >= -tolerance_m
            && point.x <= self.length_x_m + tolerance_m
            && point.y >= -tolerance_m
            && point.y <= self.width_y_m + tolerance_m
            && point.z >= -tolerance_m
            && point.z <= self.height_z_m + tolerance_m
    }

    pub fn validate_interior_point(
        &self,
        point: Vec3,
        entity: &'static str,
    ) -> Result<Vec3, ImageSourceSpecError> {
        let p = point.validate(entity)?;
        if !self.contains_point(p, 0.0) {
            return Err(ImageSourceSpecError::PositionOutsideRoom { entity });
        }
        let near_x = p.x <= MIN_DISTANCE_EPS_M || (self.length_x_m - p.x) <= MIN_DISTANCE_EPS_M;
        let near_y = p.y <= MIN_DISTANCE_EPS_M || (self.width_y_m - p.y) <= MIN_DISTANCE_EPS_M;
        let near_z = p.z <= MIN_DISTANCE_EPS_M || (self.height_z_m - p.z) <= MIN_DISTANCE_EPS_M;
        if near_x || near_y || near_z {
            return Err(ImageSourceSpecError::PositionOnWallBoundary { entity });
        }
        Ok(p)
    }

    pub fn sabine_rt60_per_band(
        &self,
        materials: &RoomMaterials,
    ) -> Result<BandSpectrum, ImageSourceSpecError> {
        let volume = self.volume_m3();
        let sabins = materials.total_absorption_sabin_per_band(self)?;
        let mut rt60 = [0.0; OCTAVE_BAND_COUNT];
        for idx in 0..OCTAVE_BAND_COUNT {
            let denom = sabins.values[idx].max(MIN_DISTANCE_EPS_M);
            rt60[idx] = sanitize_f64(SABINE_FACTOR * volume / denom);
        }
        Ok(BandSpectrum::new(rt60))
    }

    pub fn eyring_rt60_per_band(
        &self,
        materials: &RoomMaterials,
    ) -> Result<BandSpectrum, ImageSourceSpecError> {
        let volume = self.volume_m3();
        let surface_area = self.surface_area_m2();
        let mean_alpha = materials.area_weighted_mean_absorption(self)?;
        let mut rt60 = [0.0; OCTAVE_BAND_COUNT];
        for idx in 0..OCTAVE_BAND_COUNT {
            let alpha = mean_alpha.values[idx].clamp(0.0, 0.9999);
            let ln_term = (-(1.0 - alpha).ln()).max(MIN_DISTANCE_EPS_M);
            rt60[idx] = sanitize_f64(SABINE_FACTOR * volume / (surface_area * ln_term));
        }
        Ok(BandSpectrum::new(rt60))
    }

    pub fn schroeder_frequency_hz(&self, rt60_mid_s: f64) -> f64 {
        let vol = self.volume_m3().max(MIN_DISTANCE_EPS_M);
        let rt = rt60_mid_s.max(MIN_DISTANCE_EPS_M);
        sanitize_f64(2_000.0 * (rt / vol).sqrt())
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ImageIndex {
    pub nx: i32,
    pub ny: i32,
    pub nz: i32,
    pub px: u8,
    pub py: u8,
    pub pz: u8,
}

impl ImageIndex {
    pub fn new(nx: i32, ny: i32, nz: i32, px: u8, py: u8, pz: u8) -> Self {
        Self {
            nx,
            ny,
            nz,
            px,
            py,
            pz,
        }
    }

    pub fn axis_signed_bounces(n: i32, p: u8) -> i32 {
        2 * n - (p as i32)
    }

    pub fn x_signed_bounces(self) -> i32 {
        Self::axis_signed_bounces(self.nx, self.px)
    }

    pub fn y_signed_bounces(self) -> i32 {
        Self::axis_signed_bounces(self.ny, self.py)
    }

    pub fn z_signed_bounces(self) -> i32 {
        Self::axis_signed_bounces(self.nz, self.pz)
    }

    pub fn reflection_order(self) -> u8 {
        let total = self.x_signed_bounces().unsigned_abs()
            + self.y_signed_bounces().unsigned_abs()
            + self.z_signed_bounces().unsigned_abs();
        total as u8
    }

    pub fn image_position(self, room: &ShoeboxRoom, source: Vec3) -> Vec3 {
        let sx = (1.0 - 2.0 * f64::from(self.px)) * source.x
            + 2.0 * f64::from(self.nx) * room.length_x_m;
        let sy =
            (1.0 - 2.0 * f64::from(self.py)) * source.y + 2.0 * f64::from(self.ny) * room.width_y_m;
        let sz = (1.0 - 2.0 * f64::from(self.pz)) * source.z
            + 2.0 * f64::from(self.nz) * room.height_z_m;
        Vec3::new(sanitize_f64(sx), sanitize_f64(sy), sanitize_f64(sz))
    }

    pub fn wall_bounce_counts(self) -> BTreeMap<WallId, u8> {
        let mut counts = BTreeMap::new();
        for wall in WallId::all() {
            counts.insert(wall, 0);
        }
        let axes = [
            (0_usize, self.x_signed_bounces()),
            (1_usize, self.y_signed_bounces()),
            (2_usize, self.z_signed_bounces()),
        ];
        for (axis, signed) in axes {
            let abs_hits = signed.unsigned_abs() as u8;
            if abs_hits == 0 {
                continue;
            }
            let min_wall = WallId::from_axis_face(axis, false);
            let max_wall = WallId::from_axis_face(axis, true);
            if signed > 0 {
                counts.insert(max_wall, abs_hits.div_ceil(2));
                counts.insert(min_wall, abs_hits / 2);
            } else {
                counts.insert(min_wall, abs_hits.div_ceil(2));
                counts.insert(max_wall, abs_hits / 2);
            }
        }
        counts
    }

    pub fn extend_hash(self, mut hash: u64) -> u64 {
        hash = fnv1a_extend_u64(hash, self.nx as u64);
        hash = fnv1a_extend_u64(hash, self.ny as u64);
        hash = fnv1a_extend_u64(hash, self.nz as u64);
        hash = fnv1a_extend_bytes(hash, &[self.px, self.py, self.pz]);
        hash
    }
}

pub fn enumerate_image_indices(max_order: u8) -> Result<Vec<ImageIndex>, ImageSourceSpecError> {
    if !(MIN_REFLECTION_ORDER..=MAX_REFLECTION_ORDER).contains(&max_order) {
        return Err(ImageSourceSpecError::ReflectionOrderOutOfRange { order: max_order });
    }
    let range = i32::from(max_order);
    let mut unique = BTreeSet::new();
    for nx in -range..=range {
        for ny in -range..=range {
            for nz in -range..=range {
                for px in 0_u8..=1 {
                    for py in 0_u8..=1 {
                        for pz in 0_u8..=1 {
                            let idx = ImageIndex::new(nx, ny, nz, px, py, pz);
                            let order = idx.reflection_order();
                            if order >= MIN_REFLECTION_ORDER && order <= max_order {
                                unique.insert(idx);
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(unique.into_iter().collect())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VisibilityPolicy {
    pub require_in_room_intersections: bool,
    pub min_elevation_deg: f64,
    pub max_elevation_deg: f64,
    pub front_cone_half_angle_deg: f64,
    pub receiver_forward: UnitDirection,
}

impl VisibilityPolicy {
    pub fn omnidirectional() -> Self {
        Self {
            require_in_room_intersections: true,
            min_elevation_deg: -90.0,
            max_elevation_deg: 90.0,
            front_cone_half_angle_deg: 180.0,
            receiver_forward: UnitDirection::default_forward(),
        }
    }

    pub fn validate(&self) -> Result<(), ImageSourceSpecError> {
        let min_el = require_finite(self.min_elevation_deg, "min_elevation_deg")?;
        let max_el = require_finite(self.max_elevation_deg, "max_elevation_deg")?;
        if !(-90.0..=90.0).contains(&min_el) || !(-90.0..=90.0).contains(&max_el) || min_el > max_el
        {
            return Err(ImageSourceSpecError::InvalidVisibilityCone);
        }
        let cone = require_finite(self.front_cone_half_angle_deg, "front_cone_half_angle_deg")?;
        if !(0.0..=180.0).contains(&cone) {
            return Err(ImageSourceSpecError::InvalidVisibilityCone);
        }
        let forward_norm = self.receiver_forward.norm();
        if !forward_norm.is_finite() || forward_norm < 0.5 {
            return Err(ImageSourceSpecError::InvalidDirectionVector);
        }
        Ok(())
    }

    pub fn allows_direction(&self, direction: UnitDirection) -> bool {
        let el = direction.elevation_deg();
        if el < self.min_elevation_deg || el > self.max_elevation_deg {
            return false;
        }
        if self.front_cone_half_angle_deg < 180.0 {
            let angle = direction.angle_between_deg(self.receiver_forward);
            if angle > self.front_cone_half_angle_deg {
                return false;
            }
        }
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReflectionIntersection {
    pub param_t: f64,
    pub wall: WallId,
    pub point: Vec3,
}

pub fn trace_wall_intersections(
    room: &ShoeboxRoom,
    receiver: Vec3,
    image_pos: Vec3,
    index: ImageIndex,
) -> Vec<ReflectionIntersection> {
    let mut hits = Vec::new();
    let delta = image_pos.sub(receiver);
    let axes = [
        (0_usize, index.x_signed_bounces()),
        (1_usize, index.y_signed_bounces()),
        (2_usize, index.z_signed_bounces()),
    ];
    for (axis, signed) in axes {
        let abs_hits = signed.unsigned_abs() as usize;
        if abs_hits == 0 {
            continue;
        }
        let dim = room.dimension_on_axis(axis);
        let d_axis = delta.axis(axis);
        if d_axis.abs() < MIN_DISTANCE_EPS_M {
            continue;
        }
        let r_axis = receiver.axis(axis);
        for step in 0..abs_hits {
            let (plane_coord, is_max) = if signed > 0 {
                let plane_idx = (step + 1) as i32;
                let max_face = step % 2 == 0;
                (f64::from(plane_idx) * dim, max_face)
            } else {
                let plane_idx = -(step as i32);
                let max_face = step % 2 == 1;
                (f64::from(plane_idx) * dim, max_face)
            };
            let t = (plane_coord - r_axis) / d_axis;
            if t.is_finite() && t > 0.0 && t < 1.0 {
                let world_pt = receiver.lerp(image_pos, t);
                let folded_pt = fold_point_into_shoebox(room, world_pt);
                hits.push(ReflectionIntersection {
                    param_t: sanitize_f64(t),
                    wall: WallId::from_axis_face(axis, is_max),
                    point: folded_pt,
                });
            }
        }
    }
    hits.sort_by(|a, b| a.param_t.total_cmp(&b.param_t));
    hits
}

fn fold_coord_into_span(value: f64, span: f64) -> f64 {
    if span <= MIN_DISTANCE_EPS_M {
        return 0.0;
    }
    let period = 2.0 * span;
    let wrapped = value.rem_euclid(period);
    if wrapped > span {
        sanitize_f64(period - wrapped)
    } else {
        sanitize_f64(wrapped)
    }
}

pub fn fold_point_into_shoebox(room: &ShoeboxRoom, point: Vec3) -> Vec3 {
    Vec3::new(
        fold_coord_into_span(point.x, room.length_x_m),
        fold_coord_into_span(point.y, room.width_y_m),
        fold_coord_into_span(point.z, room.height_z_m),
    )
}

fn are_intersections_valid(room: &ShoeboxRoom, hits: &[ReflectionIntersection]) -> bool {
    for hit in hits {
        if !room.contains_point(hit.point, WALL_BOUND_TOLERANCE_M) {
            return false;
        }
    }
    true
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImageSourceConfig {
    pub room: ShoeboxRoom,
    pub materials: RoomMaterials,
    pub medium: AcousticMedium,
    pub sample_rate_hz: f64,
    pub max_order: u8,
    pub reference_distance_m: f64,
    pub include_air_absorption: bool,
    pub use_scattering_penalty: bool,
    pub max_tap_budget: usize,
    pub min_delay_diff_ms: f64,
    pub max_delay_diff_ms: f64,
    pub energy_floor_db: f64,
    pub visibility: VisibilityPolicy,
}

impl ImageSourceConfig {
    pub fn default_studio(room: ShoeboxRoom) -> Self {
        Self {
            room,
            materials: RoomMaterials::studio_control_room(),
            medium: AcousticMedium::default_studio(),
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            max_order: MAX_REFLECTION_ORDER,
            reference_distance_m: 1.0,
            include_air_absorption: true,
            use_scattering_penalty: false,
            max_tap_budget: 32,
            min_delay_diff_ms: 0.0,
            max_delay_diff_ms: 250.0,
            energy_floor_db: -60.0,
            visibility: VisibilityPolicy::omnidirectional(),
        }
    }

    pub fn validate(&self) -> Result<(), ImageSourceSpecError> {
        self.room.validate()?;
        self.materials.validate()?;
        self.medium.validate()?;
        let sr = require_finite(self.sample_rate_hz, "sample_rate_hz")?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
            return Err(ImageSourceSpecError::SampleRateOutOfRange);
        }
        if !(MIN_REFLECTION_ORDER..=MAX_REFLECTION_ORDER).contains(&self.max_order) {
            return Err(ImageSourceSpecError::ReflectionOrderOutOfRange {
                order: self.max_order,
            });
        }
        let ref_dist = require_finite(self.reference_distance_m, "reference_distance_m")?;
        if ref_dist <= MIN_DISTANCE_EPS_M {
            return Err(ImageSourceSpecError::InvalidReferenceDistance);
        }
        if self.max_tap_budget == 0 || self.max_tap_budget > MAX_TAP_BUDGET_LIMIT {
            return Err(ImageSourceSpecError::InvalidTapBudget {
                requested: self.max_tap_budget,
            });
        }
        let min_d = require_finite(self.min_delay_diff_ms, "min_delay_diff_ms")?;
        let max_d = require_finite(self.max_delay_diff_ms, "max_delay_diff_ms")?;
        if min_d < 0.0 || max_d <= min_d || max_d > MAX_DELAY_WINDOW_MS {
            return Err(ImageSourceSpecError::InvalidDelayWindow);
        }
        let floor_db = require_finite(self.energy_floor_db, "energy_floor_db")?;
        if !(MIN_ENERGY_FLOOR_DB..=MAX_ENERGY_FLOOR_DB).contains(&floor_db) {
            return Err(ImageSourceSpecError::InvalidEnergyFloorDb);
        }
        self.visibility.validate()?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DirectPathInfo {
    pub distance_m: f64,
    pub arrival_time_ms: f64,
    pub arrival_samples: f64,
    pub direction: UnitDirection,
    pub spherical: SphericalCoords,
    pub distance_gain: f64,
    pub air_band_gain: BandSpectrum,
    pub total_band_gain: BandSpectrum,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReflectionTap {
    pub index: ImageIndex,
    pub order: u8,
    pub image_pos: Vec3,
    pub wall_hits: BTreeMap<WallId, u8>,
    pub intersections: Vec<ReflectionIntersection>,
    pub first_hit_wall: Option<WallId>,
    pub last_hit_wall: Option<WallId>,
    pub distance_m: f64,
    pub relative_distance_m: f64,
    pub arrival_time_ms: f64,
    pub tap_delay_ms: f64,
    pub tap_delay_samples: f64,
    pub tap_delay_samples_rounded: usize,
    pub direction: UnitDirection,
    pub spherical: SphericalCoords,
    pub distance_gain: f64,
    pub wall_band_gain: BandSpectrum,
    pub air_band_gain: BandSpectrum,
    pub total_band_gain: BandSpectrum,
    pub broadband_gain: f64,
    pub broadband_energy: f64,
    pub gain_db: f64,
    pub phase_sign: i8,
    pub visible: bool,
    pub digest_fnv1a: u64,
}

impl ReflectionTap {
    fn compute_digest(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = self.index.extend_hash(hash);
        hash = fnv1a_extend_f64(hash, self.distance_m);
        hash = fnv1a_extend_f64(hash, self.tap_delay_ms);
        hash = self.total_band_gain.extend_hash(hash);
        hash = fnv1a_extend_f64(hash, self.direction.x);
        hash = fnv1a_extend_f64(hash, self.direction.y);
        hash = fnv1a_extend_f64(hash, self.direction.z);
        hash
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EarlyReflectionPlan {
    pub direct: DirectPathInfo,
    pub taps: Vec<ReflectionTap>,
    pub total_candidates: usize,
    pub culled_by_visibility: usize,
    pub culled_by_delay_window: usize,
    pub culled_by_energy_floor: usize,
    pub truncated_by_budget: usize,
    pub retained_energy_ratio: f64,
    pub energy_by_order: BTreeMap<u8, f64>,
    pub count_by_order: BTreeMap<u8, usize>,
    pub count_by_last_wall: BTreeMap<WallId, usize>,
    pub band_energy_summary: BandSpectrum,
    pub plan_digest_fnv1a: u64,
}

impl EarlyReflectionPlan {
    pub fn taps_sorted_by_delay(&self) -> Vec<&ReflectionTap> {
        let mut list: Vec<&ReflectionTap> = self.taps.iter().collect();
        list.sort_by(|a, b| {
            a.tap_delay_ms
                .total_cmp(&b.tap_delay_ms)
                .then_with(|| a.index.cmp(&b.index))
        });
        list
    }

    pub fn taps_by_order(&self, order: u8) -> Vec<&ReflectionTap> {
        self.taps.iter().filter(|t| t.order == order).collect()
    }

    pub fn dominant_tap(&self) -> Option<&ReflectionTap> {
        self.taps.first()
    }

    pub fn total_tap_energy(&self) -> f64 {
        let mut sum = 0.0;
        for tap in &self.taps {
            sum += tap.broadband_energy;
        }
        sanitize_f64(sum)
    }

    pub fn centroid_delay_ms(&self) -> f64 {
        let total = self.total_tap_energy();
        if total < DENORMAL_FLOOR {
            return 0.0;
        }
        let mut weighted = 0.0;
        for tap in &self.taps {
            weighted += tap.broadband_energy * tap.tap_delay_ms;
        }
        sanitize_f64(weighted / total)
    }

    pub fn itdg_ms(&self) -> Option<f64> {
        self.taps
            .iter()
            .map(|t| t.tap_delay_ms)
            .min_by(|a, b| a.total_cmp(b))
    }

    pub fn lateral_energy_fraction(&self) -> f64 {
        let total = self.total_tap_energy();
        if total < DENORMAL_FLOOR {
            return 0.0;
        }
        let mut lateral = 0.0;
        for tap in &self.taps {
            lateral += tap.broadband_energy * tap.direction.x * tap.direction.x;
        }
        sanitize_f64((lateral / total).clamp(0.0, 1.0))
    }

    pub fn export_delay_gain_map(&self) -> BTreeMap<usize, f64> {
        let mut map = BTreeMap::new();
        for tap in &self.taps {
            let entry = map.entry(tap.tap_delay_samples_rounded).or_insert(0.0);
            *entry = sanitize_f64(*entry + tap.broadband_energy);
        }
        for value in map.values_mut() {
            *value = sanitize_f64(value.sqrt());
        }
        map
    }
}

pub fn compute_wall_band_attenuation(
    materials: &RoomMaterials,
    wall_hits: &BTreeMap<WallId, u8>,
    use_scattering_penalty: bool,
) -> Result<(BandSpectrum, i8), ImageSourceSpecError> {
    let mut gain = BandSpectrum::unity();
    let mut phase_sign: i8 = 1;
    for wall in WallId::all() {
        let count = wall_hits.get(&wall).copied().unwrap_or(0);
        if count == 0 {
            continue;
        }
        let mat = materials.get(wall)?;
        let wall_amp = mat.reflection_amplitude_spectrum(use_scattering_penalty);
        gain = gain.mul_elem(wall_amp.pow_scalar(count));
        if mat.phase_inversion && (count % 2 == 1) {
            phase_sign = -phase_sign;
        }
    }
    Ok((gain, phase_sign))
}

fn gain_to_db(gain_linear: f64) -> f64 {
    let clamped = gain_linear.max(1.0e-12);
    sanitize_f64(20.0 * clamped.log10())
}

pub fn compute_early_reflection_plan(
    config: &ImageSourceConfig,
    source: Vec3,
    receiver: Vec3,
) -> Result<EarlyReflectionPlan, ImageSourceSpecError> {
    config.validate()?;
    let clean_source = config.room.validate_interior_point(source, "source")?;
    let clean_receiver = config.room.validate_interior_point(receiver, "receiver")?;

    let direct_vec = clean_source.sub(clean_receiver);
    let direct_dist = direct_vec.norm();
    if direct_dist < MIN_DISTANCE_EPS_M {
        return Err(ImageSourceSpecError::DegenerateDirectPath);
    }
    let direct_dir = UnitDirection::from_vec3(direct_vec)?;
    let direct_arrival_ms = config.medium.distance_to_delay_ms(direct_dist);
    let direct_arrival_samples = config
        .medium
        .delay_ms_to_samples(direct_arrival_ms, config.sample_rate_hz);
    let direct_dist_gain =
        sanitize_f64(config.reference_distance_m / direct_dist.max(config.reference_distance_m));
    let direct_air_gain = if config.include_air_absorption {
        config.medium.air_attenuation_linear(direct_dist)
    } else {
        BandSpectrum::unity()
    };
    let direct_total_gain = direct_air_gain.scale(direct_dist_gain);
    let direct = DirectPathInfo {
        distance_m: sanitize_f64(direct_dist),
        arrival_time_ms: direct_arrival_ms,
        arrival_samples: direct_arrival_samples,
        direction: direct_dir,
        spherical: direct_dir.to_spherical(direct_dist),
        distance_gain: direct_dist_gain,
        air_band_gain: direct_air_gain,
        total_band_gain: direct_total_gain,
    };

    let indices = enumerate_image_indices(config.max_order)?;
    let total_candidates = indices.len();
    let mut culled_by_visibility = 0_usize;
    let mut culled_by_delay_window = 0_usize;
    let mut culled_by_energy_floor = 0_usize;
    let mut valid_taps = Vec::with_capacity(total_candidates);

    for idx in indices {
        let image_pos = idx.image_position(&config.room, clean_source);
        let rel_vec = image_pos.sub(clean_receiver);
        let distance_m = rel_vec.norm();
        if distance_m < MIN_DISTANCE_EPS_M {
            culled_by_visibility += 1;
            continue;
        }
        let direction = UnitDirection::from_vec3(rel_vec)?;
        let intersections = trace_wall_intersections(&config.room, clean_receiver, image_pos, idx);
        let bounds_ok = if config.visibility.require_in_room_intersections {
            are_intersections_valid(&config.room, &intersections)
        } else {
            true
        };
        let cone_ok = config.visibility.allows_direction(direction);
        let visible = bounds_ok && cone_ok;
        if !visible {
            culled_by_visibility += 1;
            continue;
        }

        let arrival_time_ms = config.medium.distance_to_delay_ms(distance_m);
        let tap_delay_ms = sanitize_f64((arrival_time_ms - direct_arrival_ms).max(0.0));
        if tap_delay_ms < config.min_delay_diff_ms || tap_delay_ms > config.max_delay_diff_ms {
            culled_by_delay_window += 1;
            continue;
        }

        let wall_hits = idx.wall_bounce_counts();
        let (wall_band_gain, phase_sign) = compute_wall_band_attenuation(
            &config.materials,
            &wall_hits,
            config.use_scattering_penalty,
        )?;
        let distance_gain =
            sanitize_f64(config.reference_distance_m / distance_m.max(config.reference_distance_m));
        let air_band_gain = if config.include_air_absorption {
            config.medium.air_attenuation_linear(distance_m)
        } else {
            BandSpectrum::unity()
        };
        let total_band_gain = wall_band_gain.mul_elem(air_band_gain).scale(distance_gain);
        let broadband_energy = total_band_gain.broadband_energy();
        let broadband_gain = sanitize_f64(broadband_energy.sqrt());
        let gain_db = gain_to_db(broadband_gain);
        if gain_db < config.energy_floor_db {
            culled_by_energy_floor += 1;
            continue;
        }

        let tap_delay_samples = config
            .medium
            .delay_ms_to_samples(tap_delay_ms, config.sample_rate_hz);
        let tap_delay_samples_rounded = tap_delay_samples.round().max(0.0) as usize;
        let first_hit_wall = intersections.first().map(|h| h.wall);
        let last_hit_wall = intersections.last().map(|h| h.wall);
        let mut tap = ReflectionTap {
            index: idx,
            order: idx.reflection_order(),
            image_pos,
            wall_hits,
            intersections,
            first_hit_wall,
            last_hit_wall,
            distance_m: sanitize_f64(distance_m),
            relative_distance_m: sanitize_f64((distance_m - direct_dist).max(0.0)),
            arrival_time_ms,
            tap_delay_ms,
            tap_delay_samples,
            tap_delay_samples_rounded,
            direction,
            spherical: direction.to_spherical(distance_m),
            distance_gain,
            wall_band_gain,
            air_band_gain,
            total_band_gain,
            broadband_gain,
            broadband_energy,
            gain_db,
            phase_sign,
            visible,
            digest_fnv1a: 0,
        };
        tap.digest_fnv1a = tap.compute_digest();
        valid_taps.push(tap);
    }

    valid_taps.sort_by(|a, b| {
        b.broadband_energy
            .total_cmp(&a.broadband_energy)
            .then_with(|| a.tap_delay_ms.total_cmp(&b.tap_delay_ms))
            .then_with(|| a.index.cmp(&b.index))
    });

    let mut total_valid_energy = 0.0;
    for tap in &valid_taps {
        total_valid_energy += tap.broadband_energy;
    }

    let truncated_by_budget = valid_taps.len().saturating_sub(config.max_tap_budget);
    if valid_taps.len() > config.max_tap_budget {
        valid_taps.truncate(config.max_tap_budget);
    }

    let mut retained_energy = 0.0;
    let mut energy_by_order: BTreeMap<u8, f64> = BTreeMap::new();
    let mut count_by_order: BTreeMap<u8, usize> = BTreeMap::new();
    let mut count_by_last_wall: BTreeMap<WallId, usize> = BTreeMap::new();
    let mut band_energy_accum = [0.0; OCTAVE_BAND_COUNT];
    let mut plan_hash = FNV1A_OFFSET_BASIS;
    plan_hash = fnv1a_extend_f64(plan_hash, direct.distance_m);

    for tap in &valid_taps {
        retained_energy += tap.broadband_energy;
        let ord_e = energy_by_order.entry(tap.order).or_insert(0.0);
        *ord_e = sanitize_f64(*ord_e + tap.broadband_energy);
        let ord_c = count_by_order.entry(tap.order).or_insert(0);
        *ord_c += 1;
        if let Some(wall) = tap.last_hit_wall {
            let wall_c = count_by_last_wall.entry(wall).or_insert(0);
            *wall_c += 1;
        }
        for idx in 0..OCTAVE_BAND_COUNT {
            let v = tap.total_band_gain.values[idx];
            band_energy_accum[idx] = sanitize_f64(band_energy_accum[idx] + v * v);
        }
        plan_hash = fnv1a_extend_u64(plan_hash, tap.digest_fnv1a);
    }

    let retained_energy_ratio = if total_valid_energy > DENORMAL_FLOOR {
        sanitize_f64((retained_energy / total_valid_energy).clamp(0.0, 1.0))
    } else {
        1.0
    };

    Ok(EarlyReflectionPlan {
        direct,
        taps: valid_taps,
        total_candidates,
        culled_by_visibility,
        culled_by_delay_window,
        culled_by_energy_floor,
        truncated_by_budget,
        retained_energy_ratio,
        energy_by_order,
        count_by_order,
        count_by_last_wall,
        band_energy_summary: BandSpectrum::new(band_energy_accum),
        plan_digest_fnv1a: plan_hash,
    })
}

pub fn merge_coincident_taps(
    taps: &[ReflectionTap],
    tolerance_ms: f64,
) -> Result<Vec<ReflectionTap>, ImageSourceSpecError> {
    let tol = require_finite(tolerance_ms, "tolerance_ms")?;
    if tol < 0.0 || tol > MAX_DELAY_WINDOW_MS {
        return Err(ImageSourceSpecError::InvalidMergeTolerance);
    }
    if taps.is_empty() {
        return Ok(Vec::new());
    }
    let mut sorted = taps.to_vec();
    sorted.sort_by(|a, b| {
        a.tap_delay_ms
            .total_cmp(&b.tap_delay_ms)
            .then_with(|| a.index.cmp(&b.index))
    });
    let mut merged: Vec<ReflectionTap> = Vec::new();
    for tap in sorted {
        let should_merge = match merged.last() {
            Some(prev) => (tap.tap_delay_ms - prev.tap_delay_ms).abs() <= tol,
            None => false,
        };
        if should_merge {
            if let Some(prev) = merged.last_mut() {
                let total_e = sanitize_f64(prev.broadband_energy + tap.broadband_energy);
                let mut combined_bands = [0.0; OCTAVE_BAND_COUNT];
                for idx in 0..OCTAVE_BAND_COUNT {
                    let a = prev.total_band_gain.values[idx];
                    let b = tap.total_band_gain.values[idx];
                    combined_bands[idx] = sanitize_f64((a * a + b * b).sqrt());
                }
                let prev_weight = prev.broadband_energy.max(DENORMAL_FLOOR);
                let tap_weight = tap.broadband_energy.max(DENORMAL_FLOOR);
                let w_sum = prev_weight + tap_weight;
                let dir_vec = prev
                    .direction
                    .as_vec3()
                    .scale(prev_weight)
                    .add(tap.direction.as_vec3().scale(tap_weight));
                if let Ok(new_dir) = UnitDirection::from_vec3(dir_vec) {
                    prev.direction = new_dir;
                    prev.spherical = new_dir.to_spherical(prev.distance_m);
                }
                prev.tap_delay_ms = sanitize_f64(
                    (prev.tap_delay_ms * prev_weight + tap.tap_delay_ms * tap_weight) / w_sum,
                );
                prev.total_band_gain = BandSpectrum::new(combined_bands);
                prev.broadband_energy = total_e;
                prev.broadband_gain = sanitize_f64(total_e.sqrt());
                prev.gain_db = gain_to_db(prev.broadband_gain);
                prev.digest_fnv1a = prev.compute_digest();
            }
        } else {
            merged.push(tap);
        }
    }
    merged.sort_by(|a, b| b.broadband_energy.total_cmp(&a.broadband_energy));
    Ok(merged)
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReflectionEnergyReport {
    pub room_volume_m3: f64,
    pub room_surface_area_m2: f64,
    pub mean_free_path_m: f64,
    pub sabine_rt60: BandSpectrum,
    pub eyring_rt60: BandSpectrum,
    pub schroeder_hz: f64,
    pub total_early_energy: f64,
    pub direct_to_early_ratio_db: f64,
    pub itdg_ms: Option<f64>,
    pub centroid_delay_ms: f64,
    pub lateral_energy_fraction: f64,
    pub retained_energy_ratio: f64,
    pub active_tap_count: usize,
}

pub fn build_energy_report(
    config: &ImageSourceConfig,
    plan: &EarlyReflectionPlan,
) -> Result<ReflectionEnergyReport, ImageSourceSpecError> {
    let sabine_rt60 = config.room.sabine_rt60_per_band(&config.materials)?;
    let eyring_rt60 = config.room.eyring_rt60_per_band(&config.materials)?;
    let rt60_mid = 0.5 * (eyring_rt60.get(OctaveBand::Hz500) + eyring_rt60.get(OctaveBand::Hz1000));
    let schroeder_hz = config.room.schroeder_frequency_hz(rt60_mid);
    let direct_energy = plan.direct.total_band_gain.broadband_energy();
    let total_early_energy = plan.total_tap_energy();
    let d_to_e_ratio = if total_early_energy > DENORMAL_FLOOR {
        sanitize_f64(10.0 * (direct_energy.max(1.0e-12) / total_early_energy).log10())
    } else {
        120.0
    };
    Ok(ReflectionEnergyReport {
        room_volume_m3: config.room.volume_m3(),
        room_surface_area_m2: config.room.surface_area_m2(),
        mean_free_path_m: config.room.mean_free_path_m(),
        sabine_rt60,
        eyring_rt60,
        schroeder_hz,
        total_early_energy,
        direct_to_early_ratio_db: d_to_e_ratio,
        itdg_ms: plan.itdg_ms(),
        centroid_delay_ms: plan.centroid_delay_ms(),
        lateral_energy_fraction: plan.lateral_energy_fraction(),
        retained_energy_ratio: plan.retained_energy_ratio,
        active_tap_count: plan.taps.len(),
    })
}

pub fn verify_mirror_distance_symmetry(
    room: &ShoeboxRoom,
    source: Vec3,
    receiver: Vec3,
    max_order: u8,
) -> Result<bool, ImageSourceSpecError> {
    let indices = enumerate_image_indices(max_order)?;
    for idx in indices {
        let img_sr = idx.image_position(room, source);
        let d1 = img_sr.distance_to(receiver);
        let mirror_idx = ImageIndex::new(-idx.nx, -idx.ny, -idx.nz, idx.px, idx.py, idx.pz);
        let img_rs = mirror_idx.image_position(room, receiver);
        let d2 = img_rs.distance_to(source);
        if (d1 - d2).abs() > 1.0e-9 && idx.px == 0 && idx.py == 0 && idx.pz == 0 {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn compute_first_order_wall_delays_ms(
    room: &ShoeboxRoom,
    medium: &AcousticMedium,
    source: Vec3,
    receiver: Vec3,
) -> Result<BTreeMap<WallId, f64>, ImageSourceSpecError> {
    room.validate()?;
    medium.validate()?;
    let s = room.validate_interior_point(source, "source")?;
    let r = room.validate_interior_point(receiver, "receiver")?;
    let direct_d = s.distance_to(r);
    if direct_d < MIN_DISTANCE_EPS_M {
        return Err(ImageSourceSpecError::DegenerateDirectPath);
    }
    let direct_ms = medium.distance_to_delay_ms(direct_d);
    let mut delays = BTreeMap::new();
    let entries = [
        (WallId::LeftXMin, ImageIndex::new(0, 0, 0, 1, 0, 0)),
        (WallId::RightXMax, ImageIndex::new(1, 0, 0, 1, 0, 0)),
        (WallId::FrontYMin, ImageIndex::new(0, 0, 0, 0, 1, 0)),
        (WallId::BackYMax, ImageIndex::new(0, 1, 0, 0, 1, 0)),
        (WallId::FloorZMin, ImageIndex::new(0, 0, 0, 0, 0, 1)),
        (WallId::CeilingZMax, ImageIndex::new(0, 0, 1, 0, 0, 1)),
    ];
    for (wall, idx) in entries {
        let img = idx.image_position(room, s);
        let d = img.distance_to(r);
        let delay_diff = sanitize_f64((medium.distance_to_delay_ms(d) - direct_ms).max(0.0));
        delays.insert(wall, delay_diff);
    }
    Ok(delays)
}

pub fn estimate_comb_notch_hz(tap_delay_ms: f64) -> Option<f64> {
    let clean = sanitize_f64(tap_delay_ms);
    if clean <= 1.0e-6 {
        None
    } else {
        Some(sanitize_f64(500.0 / clean))
    }
}

pub fn compute_band_decay_slope_db_per_order(
    materials: &RoomMaterials,
    wall_hits_per_order: &BTreeMap<WallId, u8>,
    use_scattering_penalty: bool,
) -> Result<BandSpectrum, ImageSourceSpecError> {
    let (gain, _) =
        compute_wall_band_attenuation(materials, wall_hits_per_order, use_scattering_penalty)?;
    let mut db = [0.0; OCTAVE_BAND_COUNT];
    for idx in 0..OCTAVE_BAND_COUNT {
        db[idx] = gain_to_db(gain.values[idx]);
    }
    Ok(BandSpectrum::new(db))
}

#[cfg(test)]
mod tests;
