use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.2;
const DEFAULT_REFERENCE_DISTANCE_M: f64 = 1.0;
const MAX_SUPPORTED_REFLECTION_ORDER: u8 = 8;
const MIN_ROOM_DIMENSION_M: f64 = 0.2;
const MAX_ROOM_DIMENSION_M: f64 = 500.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 100.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 1_500.0;
const MIN_TEMPERATURE_C: f64 = -40.0;
const MAX_TEMPERATURE_C: f64 = 80.0;
const DISTANCE_EPSILON_M: f64 = 1.0e-9;
const SABINE_DECAY_LN_FACTOR: f64 = 24.0 * std::f64::consts::LN_10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WallSurface {
    NegX,
    PosX,
    NegY,
    PosY,
    NegZ,
    PosZ,
}

impl WallSurface {
    pub fn all() -> [WallSurface; 6] {
        [
            WallSurface::NegX,
            WallSurface::PosX,
            WallSurface::NegY,
            WallSurface::PosY,
            WallSurface::NegZ,
            WallSurface::PosZ,
        ]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            WallSurface::NegX => "前墙(-X)",
            WallSurface::PosX => "后墙(+X)",
            WallSurface::NegY => "右墙(-Y)",
            WallSurface::PosY => "左墙(+Y)",
            WallSurface::NegZ => "地面(-Z)",
            WallSurface::PosZ => "顶面(+Z)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrequencyBand {
    Low,
    Mid,
    High,
}

impl FrequencyBand {
    pub fn all() -> [FrequencyBand; 3] {
        [FrequencyBand::Low, FrequencyBand::Mid, FrequencyBand::High]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            FrequencyBand::Low => "低频",
            FrequencyBand::Mid => "中频",
            FrequencyBand::High => "高频",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3Meters {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3Meters {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    pub fn norm(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        self.sub(other).norm()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3Velocity {
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
}

impl Vec3Velocity {
    pub fn zero() -> Self {
        Self {
            vx: 0.0,
            vy: 0.0,
            vz: 0.0,
        }
    }

    pub fn new(vx: f64, vy: f64, vz: f64) -> Self {
        Self { vx, vy, vz }
    }

    pub fn is_finite(self) -> bool {
        self.vx.is_finite() && self.vy.is_finite() && self.vz.is_finite()
    }

    pub fn dot_direction(self, dir: Vec3Meters) -> f64 {
        self.vx * dir.x + self.vy * dir.y + self.vz * dir.z
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomDimensions {
    pub length_x_m: f64,
    pub width_y_m: f64,
    pub height_z_m: f64,
}

impl RoomDimensions {
    pub fn new(
        length_x_m: f64,
        width_y_m: f64,
        height_z_m: f64,
    ) -> Result<Self, RoomAcousticError> {
        let dims = Self {
            length_x_m,
            width_y_m,
            height_z_m,
        };
        dims.validate()?;
        Ok(dims)
    }

    pub fn validate(self) -> Result<(), RoomAcousticError> {
        validate_axis_dimension("长度(X)", self.length_x_m)?;
        validate_axis_dimension("宽度(Y)", self.width_y_m)?;
        validate_axis_dimension("高度(Z)", self.height_z_m)?;
        Ok(())
    }

    pub fn volume_m3(self) -> f64 {
        self.length_x_m * self.width_y_m * self.height_z_m
    }

    pub fn wall_area_m2(self, wall: WallSurface) -> f64 {
        match wall {
            WallSurface::NegX | WallSurface::PosX => self.width_y_m * self.height_z_m,
            WallSurface::NegY | WallSurface::PosY => self.length_x_m * self.height_z_m,
            WallSurface::NegZ | WallSurface::PosZ => self.length_x_m * self.width_y_m,
        }
    }

    pub fn total_surface_area_m2(self) -> f64 {
        2.0 * (self.length_x_m * self.width_y_m
            + self.width_y_m * self.height_z_m
            + self.height_z_m * self.length_x_m)
    }

    pub fn contains_point(self, point: Vec3Meters) -> bool {
        point.is_finite()
            && point.x >= 0.0
            && point.x <= self.length_x_m
            && point.y >= 0.0
            && point.y <= self.width_y_m
            && point.z >= 0.0
            && point.z <= self.height_z_m
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandTriple {
    pub low: f64,
    pub mid: f64,
    pub high: f64,
}

impl BandTriple {
    pub fn new(low: f64, mid: f64, high: f64) -> Self {
        Self { low, mid, high }
    }

    pub fn uniform(value: f64) -> Self {
        Self {
            low: value,
            mid: value,
            high: value,
        }
    }

    pub fn get(self, band: FrequencyBand) -> f64 {
        match band {
            FrequencyBand::Low => self.low,
            FrequencyBand::Mid => self.mid,
            FrequencyBand::High => self.high,
        }
    }

    pub fn broadband_mean(self) -> f64 {
        (self.low + self.mid + self.high) / 3.0
    }

    pub fn mul_componentwise(self, other: Self) -> Self {
        Self {
            low: self.low * other.low,
            mid: self.mid * other.mid,
            high: self.high * other.high,
        }
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            low: self.low * factor,
            mid: self.mid * factor,
            high: self.high * factor,
        }
    }

    pub fn rms_combine(self, other: Self) -> Self {
        Self {
            low: (self.low * self.low + other.low * other.low).sqrt(),
            mid: (self.mid * self.mid + other.mid * other.mid).sqrt(),
            high: (self.high * self.high + other.high * other.high).sqrt(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WallAbsorptionProfile {
    walls: BTreeMap<WallSurface, BandTriple>,
}

impl WallAbsorptionProfile {
    pub fn uniform(absorption: BandTriple) -> Result<Self, RoomAcousticError> {
        let mut walls = BTreeMap::new();
        for wall in WallSurface::all() {
            walls.insert(wall, absorption);
        }
        let profile = Self { walls };
        profile.validate()?;
        Ok(profile)
    }

    pub fn from_walls(walls: BTreeMap<WallSurface, BandTriple>) -> Result<Self, RoomAcousticError> {
        let profile = Self { walls };
        profile.validate()?;
        Ok(profile)
    }

    pub fn studio_default() -> Self {
        let mut walls = BTreeMap::new();
        walls.insert(WallSurface::NegX, BandTriple::new(0.18, 0.28, 0.40));
        walls.insert(WallSurface::PosX, BandTriple::new(0.22, 0.34, 0.48));
        walls.insert(WallSurface::NegY, BandTriple::new(0.15, 0.24, 0.36));
        walls.insert(WallSurface::PosY, BandTriple::new(0.15, 0.24, 0.36));
        walls.insert(WallSurface::NegZ, BandTriple::new(0.10, 0.20, 0.32));
        walls.insert(WallSurface::PosZ, BandTriple::new(0.25, 0.42, 0.58));
        Self { walls }
    }

    pub fn set_wall(
        &mut self,
        wall: WallSurface,
        absorption: BandTriple,
    ) -> Result<(), RoomAcousticError> {
        validate_wall_absorption(wall, absorption)?;
        self.walls.insert(wall, absorption);
        Ok(())
    }

    pub fn get_wall(&self, wall: WallSurface) -> Result<BandTriple, RoomAcousticError> {
        match self.walls.get(&wall) {
            Some(value) => Ok(*value),
            None => Err(RoomAcousticError::MissingWallAbsorption { wall }),
        }
    }

    pub fn as_map(&self) -> &BTreeMap<WallSurface, BandTriple> {
        &self.walls
    }

    pub fn validate(&self) -> Result<(), RoomAcousticError> {
        for wall in WallSurface::all() {
            let absorption = self.get_wall(wall)?;
            validate_wall_absorption(wall, absorption)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtmosphericCondition {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub air_absorption_db_per_m: BandTriple,
}

impl AtmosphericCondition {
    pub fn standard_room() -> Self {
        let temperature_c = 20.0;
        let relative_humidity_pct = 50.0;
        Self {
            temperature_c,
            relative_humidity_pct,
            air_absorption_db_per_m: approximate_air_absorption_db_per_m(
                temperature_c,
                relative_humidity_pct,
            ),
        }
    }

    pub fn from_temperature_humidity(
        temperature_c: f64,
        relative_humidity_pct: f64,
    ) -> Result<Self, RoomAcousticError> {
        validate_atmosphere(temperature_c, relative_humidity_pct)?;
        Ok(Self {
            temperature_c,
            relative_humidity_pct,
            air_absorption_db_per_m: approximate_air_absorption_db_per_m(
                temperature_c,
                relative_humidity_pct,
            ),
        })
    }

    pub fn with_air_absorption_db_per_m(
        self,
        air_absorption_db_per_m: BandTriple,
    ) -> Result<Self, RoomAcousticError> {
        validate_air_absorption(air_absorption_db_per_m)?;
        Ok(Self {
            air_absorption_db_per_m,
            ..self
        })
    }

    pub fn validate(self) -> Result<(), RoomAcousticError> {
        validate_atmosphere(self.temperature_c, self.relative_humidity_pct)?;
        validate_air_absorption(self.air_absorption_db_per_m)?;
        Ok(())
    }

    pub fn speed_of_sound_mps(self) -> f64 {
        331.3 + 0.606 * self.temperature_c
    }

    pub fn air_attenuation_gain(self, distance_m: f64) -> BandTriple {
        let d = distance_m.max(0.0);
        BandTriple {
            low: 10.0_f64.powf(-self.air_absorption_db_per_m.low * d / 20.0),
            mid: 10.0_f64.powf(-self.air_absorption_db_per_m.mid * d / 20.0),
            high: 10.0_f64.powf(-self.air_absorption_db_per_m.high * d / 20.0),
        }
    }

    pub fn energy_attenuation_neper_per_m(self) -> BandTriple {
        let factor = std::f64::consts::LN_10 / 10.0;
        self.air_absorption_db_per_m.scale(factor)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShoeboxRoomSpec {
    pub dimensions: RoomDimensions,
    pub absorption: WallAbsorptionProfile,
    pub atmosphere: AtmosphericCondition,
    pub sample_rate_hz: f64,
    pub speed_of_sound_mps: f64,
    pub reference_distance_m: f64,
}

impl ShoeboxRoomSpec {
    pub fn new(
        dimensions: RoomDimensions,
        absorption: WallAbsorptionProfile,
        sample_rate_hz: f64,
    ) -> Result<Self, RoomAcousticError> {
        let atmosphere = AtmosphericCondition::standard_room();
        let spec = Self {
            dimensions,
            absorption,
            atmosphere,
            sample_rate_hz,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            reference_distance_m: DEFAULT_REFERENCE_DISTANCE_M,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), RoomAcousticError> {
        self.dimensions.validate()?;
        self.absorption.validate()?;
        self.atmosphere.validate()?;
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(RoomAcousticError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.speed_of_sound_mps.is_finite()
            || self.speed_of_sound_mps < MIN_SPEED_OF_SOUND_MPS
            || self.speed_of_sound_mps > MAX_SPEED_OF_SOUND_MPS
        {
            return Err(RoomAcousticError::InvalidSpeedOfSound {
                speed_of_sound_mps: self.speed_of_sound_mps,
            });
        }
        if !self.reference_distance_m.is_finite() || self.reference_distance_m <= 0.0 {
            return Err(RoomAcousticError::InvalidReferenceDistance {
                reference_distance_m: self.reference_distance_m,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticSceneState {
    pub source_position: Vec3Meters,
    pub listener_position: Vec3Meters,
    pub source_velocity: Vec3Velocity,
    pub listener_velocity: Vec3Velocity,
}

impl AcousticSceneState {
    pub fn static_scene(source_position: Vec3Meters, listener_position: Vec3Meters) -> Self {
        Self {
            source_position,
            listener_position,
            source_velocity: Vec3Velocity::zero(),
            listener_velocity: Vec3Velocity::zero(),
        }
    }

    pub fn moving_scene(
        source_position: Vec3Meters,
        listener_position: Vec3Meters,
        source_velocity: Vec3Velocity,
        listener_velocity: Vec3Velocity,
    ) -> Self {
        Self {
            source_position,
            listener_position,
            source_velocity,
            listener_velocity,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ImageSourceIndex {
    pub nx: i32,
    pub ny: i32,
    pub nz: i32,
}

impl ImageSourceIndex {
    pub fn new(nx: i32, ny: i32, nz: i32) -> Self {
        Self { nx, ny, nz }
    }

    pub fn order(self) -> u8 {
        let sum = self.nx.unsigned_abs() + self.ny.unsigned_abs() + self.nz.unsigned_abs();
        u8::try_from(sum).map_or(u8::MAX, |value| value)
    }

    pub fn is_direct(self) -> bool {
        self.nx == 0 && self.ny == 0 && self.nz == 0
    }

    pub fn wall_hit_counts(self) -> BTreeMap<WallSurface, u32> {
        let (neg_x, pos_x) = axis_wall_hits(self.nx);
        let (neg_y, pos_y) = axis_wall_hits(self.ny);
        let (neg_z, pos_z) = axis_wall_hits(self.nz);
        let mut counts = BTreeMap::new();
        counts.insert(WallSurface::NegX, neg_x);
        counts.insert(WallSurface::PosX, pos_x);
        counts.insert(WallSurface::NegY, neg_y);
        counts.insert(WallSurface::PosY, pos_y);
        counts.insert(WallSurface::NegZ, neg_z);
        counts.insert(WallSurface::PosZ, pos_z);
        counts
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageSourceReflection {
    pub index: ImageSourceIndex,
    pub order: u8,
    pub image_position: Vec3Meters,
    pub image_velocity: Vec3Velocity,
    pub distance_m: f64,
    pub arrival_time_sec: f64,
    pub arrival_delay_samples_exact: f64,
    pub arrival_delay_samples: u64,
    pub azimuth_rad: f64,
    pub elevation_rad: f64,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_gain: f64,
    pub wall_gain: BandTriple,
    pub air_gain: BandTriple,
    pub total_gain: BandTriple,
    pub broadband_gain: f64,
    pub radial_velocity_mps: f64,
    pub doppler_ratio: f64,
    pub wall_hits: BTreeMap<WallSurface, u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rt60BandEstimate {
    pub sabine_sec: f64,
    pub eyring_sec: f64,
    pub mean_absorption: f64,
    pub equivalent_absorption_area_m2: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rt60Report {
    pub volume_m3: f64,
    pub total_surface_area_m2: f64,
    pub low: Rt60BandEstimate,
    pub mid: Rt60BandEstimate,
    pub high: Rt60BandEstimate,
    pub broadband_sabine_sec: f64,
    pub broadband_eyring_sec: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarlyReflectionTapConfig {
    pub max_order: u8,
    pub include_direct: bool,
    pub max_early_time_ms: f64,
    pub min_broadband_gain: f64,
    pub dedup_sample_tolerance: u64,
    pub max_taps: usize,
}

impl EarlyReflectionTapConfig {
    pub fn default_room_config() -> Self {
        Self {
            max_order: 3,
            include_direct: true,
            max_early_time_ms: 80.0,
            min_broadband_gain: 1.0e-4,
            dedup_sample_tolerance: 0,
            max_taps: 64,
        }
    }

    pub fn validate(self) -> Result<(), RoomAcousticError> {
        if self.max_order > MAX_SUPPORTED_REFLECTION_ORDER {
            return Err(RoomAcousticError::ReflectionOrderTooHigh {
                requested: self.max_order,
                max_supported: MAX_SUPPORTED_REFLECTION_ORDER,
            });
        }
        if !self.max_early_time_ms.is_finite() || self.max_early_time_ms <= 0.0 {
            return Err(RoomAcousticError::InvalidTapConfig {
                detail: "早期反射时间窗必须为有限正数",
            });
        }
        if !self.min_broadband_gain.is_finite() || self.min_broadband_gain < 0.0 {
            return Err(RoomAcousticError::InvalidTapConfig {
                detail: "最小宽带增益阈值必须为有限非负数",
            });
        }
        if self.max_taps == 0 {
            return Err(RoomAcousticError::InvalidTapConfig {
                detail: "最大抽头数量必须大于零",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarlyReflectionTap {
    pub delay_samples: u64,
    pub relative_delay_samples: u64,
    pub arrival_time_ms: f64,
    pub distance_m: f64,
    pub order: u8,
    pub is_direct: bool,
    pub primary_index: ImageSourceIndex,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub band_gain: BandTriple,
    pub broadband_gain: f64,
    pub doppler_ratio: f64,
    pub merged_image_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionTapList {
    pub taps: Vec<EarlyReflectionTap>,
    pub direct_delay_samples: Option<u64>,
    pub total_candidate_images: usize,
    pub pruned_by_time_window: usize,
    pub pruned_by_gain_threshold: usize,
    pub merged_duplicate_taps: usize,
    pub truncated_by_max_taps: usize,
    pub order_histogram: BTreeMap<u8, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RoomAcousticError {
    InvalidRoomDimension {
        axis: &'static str,
        value_m: f64,
    },
    MissingWallAbsorption {
        wall: WallSurface,
    },
    InvalidAbsorptionCoefficient {
        wall: WallSurface,
        band: FrequencyBand,
        value: f64,
    },
    InvalidPositionComponent {
        role: &'static str,
    },
    PositionOutOfRoom {
        role: &'static str,
        position: Vec3Meters,
        room: RoomDimensions,
    },
    InvalidVelocityComponent {
        role: &'static str,
    },
    SupersonicRadialSpeed {
        radial_speed_mps: f64,
        speed_of_sound_mps: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidSpeedOfSound {
        speed_of_sound_mps: f64,
    },
    InvalidReferenceDistance {
        reference_distance_m: f64,
    },
    InvalidAtmosphere {
        temperature_c: f64,
        relative_humidity_pct: f64,
    },
    InvalidAirAbsorption {
        band: FrequencyBand,
        db_per_meter: f64,
    },
    ReflectionOrderTooHigh {
        requested: u8,
        max_supported: u8,
    },
    InvalidTapConfig {
        detail: &'static str,
    },
    ZeroTotalAbsorption {
        band: FrequencyBand,
    },
}

impl fmt::Display for RoomAcousticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RoomAcousticError::InvalidRoomDimension { axis, value_m } => {
                write!(
                    f,
                    "房间{}尺寸非法：{:.4} 米（需在 {:.1} 至 {:.1} 米范围内）",
                    axis, value_m, MIN_ROOM_DIMENSION_M, MAX_ROOM_DIMENSION_M
                )
            }
            RoomAcousticError::MissingWallAbsorption { wall } => {
                write!(f, "缺少{}的频带吸声系数配置", wall.label_zh())
            }
            RoomAcousticError::InvalidAbsorptionCoefficient { wall, band, value } => {
                write!(
                    f,
                    "{}{}吸声系数非法：{:.4}（需在 0.0 至 1.0 范围内）",
                    wall.label_zh(),
                    band.label_zh(),
                    value
                )
            }
            RoomAcousticError::InvalidPositionComponent { role } => {
                write!(f, "{}三维坐标包含非有限数值", role)
            }
            RoomAcousticError::PositionOutOfRoom {
                role,
                position,
                room,
            } => {
                write!(
                    f,
                    "{}坐标 ({:.3}, {:.3}, {:.3}) 超出房间范围 [0..{:.3}, 0..{:.3}, 0..{:.3}]",
                    role,
                    position.x,
                    position.y,
                    position.z,
                    room.length_x_m,
                    room.width_y_m,
                    room.height_z_m
                )
            }
            RoomAcousticError::InvalidVelocityComponent { role } => {
                write!(f, "{}三维速度向量包含非有限数值", role)
            }
            RoomAcousticError::SupersonicRadialSpeed {
                radial_speed_mps,
                speed_of_sound_mps,
            } => {
                write!(
                    f,
                    "相对径向速度 {:.3} 米/秒 达到或超过当前声速 {:.3} 米/秒，无法计算亚音速多普勒频移",
                    radial_speed_mps, speed_of_sound_mps
                )
            }
            RoomAcousticError::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率非法：{:.2} 赫兹（需在 {:.0} 至 {:.0} 赫兹范围内）",
                    sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            RoomAcousticError::InvalidSpeedOfSound { speed_of_sound_mps } => {
                write!(
                    f,
                    "声速参数非法：{:.2} 米/秒（需在 {:.0} 至 {:.0} 米/秒范围内）",
                    speed_of_sound_mps, MIN_SPEED_OF_SOUND_MPS, MAX_SPEED_OF_SOUND_MPS
                )
            }
            RoomAcousticError::InvalidReferenceDistance {
                reference_distance_m,
            } => {
                write!(
                    f,
                    "参考距离非法：{:.4} 米（必须为有限正数）",
                    reference_distance_m
                )
            }
            RoomAcousticError::InvalidAtmosphere {
                temperature_c,
                relative_humidity_pct,
            } => {
                write!(
                    f,
                    "空气环境参数非法：温度 {:.2} 摄氏度、相对湿度 {:.2}%（温度需在 {:.0} 至 {:.0} 摄氏度且湿度需在 0% 至 100%）",
                    temperature_c, relative_humidity_pct, MIN_TEMPERATURE_C, MAX_TEMPERATURE_C
                )
            }
            RoomAcousticError::InvalidAirAbsorption { band, db_per_meter } => {
                write!(
                    f,
                    "空气{}吸收系数非法：{:.6} 分贝/米（必须为有限非负数）",
                    band.label_zh(),
                    db_per_meter
                )
            }
            RoomAcousticError::ReflectionOrderTooHigh {
                requested,
                max_supported,
            } => {
                write!(
                    f,
                    "镜像声源反射阶数 {} 超出上限 {} 阶",
                    requested, max_supported
                )
            }
            RoomAcousticError::InvalidTapConfig { detail } => {
                write!(f, "早期反射抽头配置非法：{}", detail)
            }
            RoomAcousticError::ZeroTotalAbsorption { band } => {
                write!(
                    f,
                    "{}等效吸声面积与空气吸收均为零，无法估算有限混响时间",
                    band.label_zh()
                )
            }
        }
    }
}

impl Error for RoomAcousticError {}

pub fn compute_image_position(
    dimensions: RoomDimensions,
    source: Vec3Meters,
    index: ImageSourceIndex,
) -> Vec3Meters {
    Vec3Meters {
        x: reflect_axis_coord(source.x, dimensions.length_x_m, index.nx),
        y: reflect_axis_coord(source.y, dimensions.width_y_m, index.ny),
        z: reflect_axis_coord(source.z, dimensions.height_z_m, index.nz),
    }
}

pub fn compute_image_velocity(velocity: Vec3Velocity, index: ImageSourceIndex) -> Vec3Velocity {
    Vec3Velocity {
        vx: reflect_axis_velocity(velocity.vx, index.nx),
        vy: reflect_axis_velocity(velocity.vy, index.ny),
        vz: reflect_axis_velocity(velocity.vz, index.nz),
    }
}

pub fn expected_image_count_for_order(order: u8) -> usize {
    if order == 0 {
        1
    } else {
        let k = usize::from(order);
        4 * k * k + 2
    }
}

pub fn enumerate_image_sources(
    room: &ShoeboxRoomSpec,
    scene: &AcousticSceneState,
    max_order: u8,
    include_direct: bool,
) -> Result<Vec<ImageSourceReflection>, RoomAcousticError> {
    room.validate()?;
    validate_scene(room.dimensions, scene)?;
    if max_order > MAX_SUPPORTED_REFLECTION_ORDER {
        return Err(RoomAcousticError::ReflectionOrderTooHigh {
            requested: max_order,
            max_supported: MAX_SUPPORTED_REFLECTION_ORDER,
        });
    }

    let limit = i32::from(max_order);
    let mut visited = BTreeSet::new();
    let mut reflections = Vec::new();

    for nx in -limit..=limit {
        let rem_y = limit - nx.abs();
        for ny in -rem_y..=rem_y {
            let rem_z = rem_y - ny.abs();
            for nz in -rem_z..=rem_z {
                let index = ImageSourceIndex::new(nx, ny, nz);
                if index.is_direct() && !include_direct {
                    continue;
                }
                if !visited.insert(index) {
                    continue;
                }
                let reflection = evaluate_single_image_source(room, scene, index)?;
                reflections.push(reflection);
            }
        }
    }

    reflections.sort_by(|a, b| {
        a.arrival_time_sec
            .total_cmp(&b.arrival_time_sec)
            .then_with(|| a.order.cmp(&b.order))
            .then_with(|| a.index.cmp(&b.index))
    });

    Ok(reflections)
}

pub fn estimate_rt60(room: &ShoeboxRoomSpec) -> Result<Rt60Report, RoomAcousticError> {
    room.validate()?;
    let volume_m3 = room.dimensions.volume_m3();
    let total_surface_area_m2 = room.dimensions.total_surface_area_m2();
    let air_neper = room.atmosphere.energy_attenuation_neper_per_m();

    let low = estimate_band_rt60(
        room,
        FrequencyBand::Low,
        volume_m3,
        total_surface_area_m2,
        air_neper.low,
    )?;
    let mid = estimate_band_rt60(
        room,
        FrequencyBand::Mid,
        volume_m3,
        total_surface_area_m2,
        air_neper.mid,
    )?;
    let high = estimate_band_rt60(
        room,
        FrequencyBand::High,
        volume_m3,
        total_surface_area_m2,
        air_neper.high,
    )?;

    Ok(Rt60Report {
        volume_m3,
        total_surface_area_m2,
        low,
        mid,
        high,
        broadband_sabine_sec: (low.sabine_sec + mid.sabine_sec + high.sabine_sec) / 3.0,
        broadband_eyring_sec: (low.eyring_sec + mid.eyring_sec + high.eyring_sec) / 3.0,
    })
}

pub fn build_early_reflection_tap_list(
    room: &ShoeboxRoomSpec,
    scene: &AcousticSceneState,
    config: &EarlyReflectionTapConfig,
) -> Result<EarlyReflectionTapList, RoomAcousticError> {
    config.validate()?;
    let reflections =
        enumerate_image_sources(room, scene, config.max_order, config.include_direct)?;
    let total_candidate_images = reflections.len();

    let direct_delay_samples = reflections
        .iter()
        .find(|item| item.index.is_direct())
        .map(|item| item.arrival_delay_samples);

    let bin_width = config.dedup_sample_tolerance.saturating_add(1);
    let mut pruned_by_time_window = 0usize;
    let mut pruned_by_gain_threshold = 0usize;
    let mut merged_duplicate_taps = 0usize;
    let mut buckets: BTreeMap<u64, EarlyReflectionTap> = BTreeMap::new();

    for item in reflections {
        let arrival_time_ms = item.arrival_time_sec * 1_000.0;
        if arrival_time_ms > config.max_early_time_ms {
            pruned_by_time_window += 1;
            continue;
        }
        if item.broadband_gain < config.min_broadband_gain {
            pruned_by_gain_threshold += 1;
            continue;
        }

        let bucket_key = item.arrival_delay_samples / bin_width;
        let relative_delay_samples = match direct_delay_samples {
            Some(direct_samples) => item.arrival_delay_samples.saturating_sub(direct_samples),
            None => item.arrival_delay_samples,
        };

        let candidate_tap = EarlyReflectionTap {
            delay_samples: item.arrival_delay_samples,
            relative_delay_samples,
            arrival_time_ms,
            distance_m: item.distance_m,
            order: item.order,
            is_direct: item.index.is_direct(),
            primary_index: item.index,
            azimuth_deg: item.azimuth_deg,
            elevation_deg: item.elevation_deg,
            band_gain: item.total_gain,
            broadband_gain: item.broadband_gain,
            doppler_ratio: item.doppler_ratio,
            merged_image_count: 1,
        };

        match buckets.get_mut(&bucket_key) {
            Some(existing) => {
                merged_duplicate_taps += 1;
                let combined_gain = existing.band_gain.rms_combine(candidate_tap.band_gain);
                let prefer_candidate = candidate_tap.is_direct
                    || (!existing.is_direct
                        && candidate_tap.broadband_gain > existing.broadband_gain);
                if prefer_candidate {
                    let count = existing.merged_image_count + 1;
                    *existing = candidate_tap;
                    existing.merged_image_count = count;
                } else {
                    existing.merged_image_count += 1;
                }
                existing.band_gain = combined_gain;
                existing.broadband_gain = combined_gain.broadband_mean();
            }
            None => {
                buckets.insert(bucket_key, candidate_tap);
            }
        }
    }

    let mut taps: Vec<EarlyReflectionTap> = buckets.into_values().collect();
    taps.sort_by(|a, b| {
        a.delay_samples
            .cmp(&b.delay_samples)
            .then_with(|| a.arrival_time_ms.total_cmp(&b.arrival_time_ms))
            .then_with(|| a.primary_index.cmp(&b.primary_index))
    });

    let truncated_by_max_taps = if taps.len() > config.max_taps {
        let dropped = taps.len() - config.max_taps;
        taps.truncate(config.max_taps);
        dropped
    } else {
        0
    };

    let mut order_histogram = BTreeMap::new();
    for tap in &taps {
        *order_histogram.entry(tap.order).or_insert(0) += 1;
    }

    Ok(EarlyReflectionTapList {
        taps,
        direct_delay_samples,
        total_candidate_images,
        pruned_by_time_window,
        pruned_by_gain_threshold,
        merged_duplicate_taps,
        truncated_by_max_taps,
        order_histogram,
    })
}

fn evaluate_single_image_source(
    room: &ShoeboxRoomSpec,
    scene: &AcousticSceneState,
    index: ImageSourceIndex,
) -> Result<ImageSourceReflection, RoomAcousticError> {
    let image_position = compute_image_position(room.dimensions, scene.source_position, index);
    let image_velocity = compute_image_velocity(scene.source_velocity, index);

    let delta_to_image = image_position.sub(scene.listener_position);
    let distance_m = delta_to_image.norm();
    let arrival_time_sec = distance_m / room.speed_of_sound_mps;
    let arrival_delay_samples_exact = arrival_time_sec * room.sample_rate_hz;
    let arrival_delay_samples = arrival_delay_samples_exact.round() as u64;

    let horizontal =
        (delta_to_image.x * delta_to_image.x + delta_to_image.y * delta_to_image.y).sqrt();
    let azimuth_rad = if horizontal > DISTANCE_EPSILON_M {
        delta_to_image.y.atan2(delta_to_image.x)
    } else {
        0.0
    };
    let elevation_rad = if distance_m > DISTANCE_EPSILON_M {
        delta_to_image.z.atan2(horizontal)
    } else {
        0.0
    };

    let effective_distance = distance_m.max(room.reference_distance_m);
    let distance_gain = room.reference_distance_m / effective_distance;

    let wall_hits = index.wall_hit_counts();
    let wall_gain = compute_wall_gain(&room.absorption, &wall_hits)?;
    let air_gain = room.atmosphere.air_attenuation_gain(distance_m);
    let total_gain = wall_gain.mul_componentwise(air_gain).scale(distance_gain);
    let broadband_gain = total_gain.broadband_mean();

    let (radial_velocity_mps, doppler_ratio) = compute_doppler(
        image_position,
        scene.listener_position,
        image_velocity,
        scene.listener_velocity,
        distance_m,
        room.speed_of_sound_mps,
    )?;

    Ok(ImageSourceReflection {
        index,
        order: index.order(),
        image_position,
        image_velocity,
        distance_m,
        arrival_time_sec,
        arrival_delay_samples_exact,
        arrival_delay_samples,
        azimuth_rad,
        elevation_rad,
        azimuth_deg: azimuth_rad.to_degrees(),
        elevation_deg: elevation_rad.to_degrees(),
        distance_gain,
        wall_gain,
        air_gain,
        total_gain,
        broadband_gain,
        radial_velocity_mps,
        doppler_ratio,
        wall_hits,
    })
}

fn compute_wall_gain(
    profile: &WallAbsorptionProfile,
    wall_hits: &BTreeMap<WallSurface, u32>,
) -> Result<BandTriple, RoomAcousticError> {
    let mut low = 1.0_f64;
    let mut mid = 1.0_f64;
    let mut high = 1.0_f64;

    for wall in WallSurface::all() {
        let hits = wall_hits.get(&wall).copied().map_or(0, |value| value);
        if hits == 0 {
            continue;
        }
        let abs = profile.get_wall(wall)?;
        let exp = f64::from(hits) * 0.5;
        low *= (1.0 - abs.low).max(0.0).powf(exp);
        mid *= (1.0 - abs.mid).max(0.0).powf(exp);
        high *= (1.0 - abs.high).max(0.0).powf(exp);
    }

    Ok(BandTriple::new(low, mid, high))
}

fn compute_doppler(
    image_position: Vec3Meters,
    listener_position: Vec3Meters,
    image_velocity: Vec3Velocity,
    listener_velocity: Vec3Velocity,
    distance_m: f64,
    speed_of_sound_mps: f64,
) -> Result<(f64, f64), RoomAcousticError> {
    if distance_m <= DISTANCE_EPSILON_M {
        return Ok((0.0, 1.0));
    }
    let to_listener = Vec3Meters::new(
        (listener_position.x - image_position.x) / distance_m,
        (listener_position.y - image_position.y) / distance_m,
        (listener_position.z - image_position.z) / distance_m,
    );
    let source_radial = image_velocity.dot_direction(to_listener);
    let listener_radial = -listener_velocity.dot_direction(to_listener);
    let relative_radial = source_radial + listener_radial;

    if source_radial.abs() >= speed_of_sound_mps {
        return Err(RoomAcousticError::SupersonicRadialSpeed {
            radial_speed_mps: source_radial.abs(),
            speed_of_sound_mps,
        });
    }
    if listener_radial.abs() >= speed_of_sound_mps {
        return Err(RoomAcousticError::SupersonicRadialSpeed {
            radial_speed_mps: listener_radial.abs(),
            speed_of_sound_mps,
        });
    }

    let ratio = (speed_of_sound_mps + listener_radial) / (speed_of_sound_mps - source_radial);
    Ok((relative_radial, ratio))
}

fn estimate_band_rt60(
    room: &ShoeboxRoomSpec,
    band: FrequencyBand,
    volume_m3: f64,
    total_surface_area_m2: f64,
    air_neper_per_m: f64,
) -> Result<Rt60BandEstimate, RoomAcousticError> {
    let mut equivalent_absorption_area_m2 = 0.0;
    for wall in WallSurface::all() {
        let area = room.dimensions.wall_area_m2(wall);
        let alpha = room.absorption.get_wall(wall)?.get(band);
        equivalent_absorption_area_m2 += area * alpha;
    }

    let mean_absorption = (equivalent_absorption_area_m2 / total_surface_area_m2).clamp(0.0, 1.0);
    let air_term = 4.0 * air_neper_per_m * volume_m3;
    let sabine_denom = equivalent_absorption_area_m2 + air_term;

    if sabine_denom <= DISTANCE_EPSILON_M {
        return Err(RoomAcousticError::ZeroTotalAbsorption { band });
    }

    let sabine_coeff = SABINE_DECAY_LN_FACTOR / room.speed_of_sound_mps;
    let sabine_sec = sabine_coeff * volume_m3 / sabine_denom;

    let eyring_sec = if mean_absorption >= 1.0 - DISTANCE_EPSILON_M {
        0.0
    } else {
        let eyring_denom = -total_surface_area_m2 * (1.0 - mean_absorption).ln() + air_term;
        if eyring_denom <= DISTANCE_EPSILON_M {
            return Err(RoomAcousticError::ZeroTotalAbsorption { band });
        }
        sabine_coeff * volume_m3 / eyring_denom
    };

    Ok(Rt60BandEstimate {
        sabine_sec,
        eyring_sec,
        mean_absorption,
        equivalent_absorption_area_m2,
    })
}

fn reflect_axis_coord(source_coord: f64, room_length: f64, index: i32) -> f64 {
    if index % 2 == 0 {
        f64::from(index) * room_length + source_coord
    } else {
        f64::from(index + 1) * room_length - source_coord
    }
}

fn reflect_axis_velocity(velocity_component: f64, index: i32) -> f64 {
    if index % 2 == 0 {
        velocity_component
    } else {
        -velocity_component
    }
}

fn axis_wall_hits(index: i32) -> (u32, u32) {
    if index == 0 {
        (0, 0)
    } else if index > 0 {
        let m = index.unsigned_abs();
        (m / 2, m.div_ceil(2))
    } else {
        let m = index.unsigned_abs();
        (m.div_ceil(2), m / 2)
    }
}

fn approximate_air_absorption_db_per_m(
    temperature_c: f64,
    relative_humidity_pct: f64,
) -> BandTriple {
    let humidity_factor = 1.0 + (50.0 - relative_humidity_pct).abs() * 0.004;
    let temp_factor = 1.0 + (temperature_c - 20.0).abs() * 0.003;
    let scale = humidity_factor * temp_factor;
    BandTriple::new(0.0011 * scale, 0.0048 * scale, 0.0280 * scale)
}

fn validate_axis_dimension(axis: &'static str, value_m: f64) -> Result<(), RoomAcousticError> {
    if !value_m.is_finite() || value_m < MIN_ROOM_DIMENSION_M || value_m > MAX_ROOM_DIMENSION_M {
        return Err(RoomAcousticError::InvalidRoomDimension { axis, value_m });
    }
    Ok(())
}

fn validate_wall_absorption(
    wall: WallSurface,
    absorption: BandTriple,
) -> Result<(), RoomAcousticError> {
    for band in FrequencyBand::all() {
        let value = absorption.get(band);
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err(RoomAcousticError::InvalidAbsorptionCoefficient { wall, band, value });
        }
    }
    Ok(())
}

fn validate_atmosphere(
    temperature_c: f64,
    relative_humidity_pct: f64,
) -> Result<(), RoomAcousticError> {
    if !temperature_c.is_finite()
        || !relative_humidity_pct.is_finite()
        || !(MIN_TEMPERATURE_C..=MAX_TEMPERATURE_C).contains(&temperature_c)
        || !(0.0..=100.0).contains(&relative_humidity_pct)
    {
        return Err(RoomAcousticError::InvalidAtmosphere {
            temperature_c,
            relative_humidity_pct,
        });
    }
    Ok(())
}

fn validate_air_absorption(air_absorption_db_per_m: BandTriple) -> Result<(), RoomAcousticError> {
    for band in FrequencyBand::all() {
        let db_per_meter = air_absorption_db_per_m.get(band);
        if !db_per_meter.is_finite() || db_per_meter < 0.0 {
            return Err(RoomAcousticError::InvalidAirAbsorption { band, db_per_meter });
        }
    }
    Ok(())
}

fn validate_scene(
    room: RoomDimensions,
    scene: &AcousticSceneState,
) -> Result<(), RoomAcousticError> {
    if !scene.source_position.is_finite() {
        return Err(RoomAcousticError::InvalidPositionComponent { role: "声源" });
    }
    if !scene.listener_position.is_finite() {
        return Err(RoomAcousticError::InvalidPositionComponent { role: "听者" });
    }
    if !room.contains_point(scene.source_position) {
        return Err(RoomAcousticError::PositionOutOfRoom {
            role: "声源",
            position: scene.source_position,
            room,
        });
    }
    if !room.contains_point(scene.listener_position) {
        return Err(RoomAcousticError::PositionOutOfRoom {
            role: "听者",
            position: scene.listener_position,
            room,
        });
    }
    if !scene.source_velocity.is_finite() {
        return Err(RoomAcousticError::InvalidVelocityComponent { role: "声源" });
    }
    if !scene.listener_velocity.is_finite() {
        return Err(RoomAcousticError::InvalidVelocityComponent { role: "听者" });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
