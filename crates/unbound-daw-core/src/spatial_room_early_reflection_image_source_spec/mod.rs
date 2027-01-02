use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SABINE_COEFFICIENT: f64 = 0.161;
const MIN_DIRECTION_NORM: f64 = 1.0e-12;
const MAX_SUPPORTED_ORDER: u8 = 3;
const MIN_SUPPORTED_ORDER: u8 = 1;
const BAND_COUNT: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

    pub fn display_label(self) -> &'static str {
        match self {
            WallSurface::NegX => "左侧墙面(-X)",
            WallSurface::PosX => "右侧墙面(+X)",
            WallSurface::NegY => "后侧墙面(-Y)",
            WallSurface::PosY => "前侧墙面(+Y)",
            WallSurface::NegZ => "地面(-Z)",
            WallSurface::PosZ => "顶面(+Z)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrequencyBand {
    Hz125,
    Hz250,
    Hz500,
    Hz1000,
    Hz2000,
    Hz4000,
}

impl FrequencyBand {
    pub fn all() -> [FrequencyBand; BAND_COUNT] {
        [
            FrequencyBand::Hz125,
            FrequencyBand::Hz250,
            FrequencyBand::Hz500,
            FrequencyBand::Hz1000,
            FrequencyBand::Hz2000,
            FrequencyBand::Hz4000,
        ]
    }

    pub fn center_hz(self) -> f64 {
        match self {
            FrequencyBand::Hz125 => 125.0,
            FrequencyBand::Hz250 => 250.0,
            FrequencyBand::Hz500 => 500.0,
            FrequencyBand::Hz1000 => 1000.0,
            FrequencyBand::Hz2000 => 2000.0,
            FrequencyBand::Hz4000 => 4000.0,
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            FrequencyBand::Hz125 => "125赫兹频段",
            FrequencyBand::Hz250 => "250赫兹频段",
            FrequencyBand::Hz500 => "500赫兹频段",
            FrequencyBand::Hz1000 => "1000赫兹频段",
            FrequencyBand::Hz2000 => "2000赫兹频段",
            FrequencyBand::Hz4000 => "4000赫兹频段",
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
pub struct RoomDimensionsMeters {
    pub width_x: f64,
    pub depth_y: f64,
    pub height_z: f64,
}

impl RoomDimensionsMeters {
    pub fn new(width_x: f64, depth_y: f64, height_z: f64) -> Self {
        Self {
            width_x,
            depth_y,
            height_z,
        }
    }

    pub fn volume_m3(self) -> f64 {
        self.width_x * self.depth_y * self.height_z
    }

    pub fn wall_area_m2(self, wall: WallSurface) -> f64 {
        match wall {
            WallSurface::NegX | WallSurface::PosX => self.depth_y * self.height_z,
            WallSurface::NegY | WallSurface::PosY => self.width_x * self.height_z,
            WallSurface::NegZ | WallSurface::PosZ => self.width_x * self.depth_y,
        }
    }

    pub fn total_surface_area_m2(self) -> f64 {
        2.0 * (self.width_x * self.depth_y
            + self.width_x * self.height_z
            + self.depth_y * self.height_z)
    }

    pub fn contains_with_clearance(self, point: Vec3Meters, clearance_m: f64) -> bool {
        point.x >= clearance_m
            && point.x <= self.width_x - clearance_m
            && point.y >= clearance_m
            && point.y <= self.depth_y - clearance_m
            && point.z >= clearance_m
            && point.z <= self.height_z - clearance_m
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WallAbsorptionProfile {
    pub band_coefficients: BTreeMap<FrequencyBand, f64>,
}

impl WallAbsorptionProfile {
    pub fn uniform(alpha: f64) -> Self {
        let mut band_coefficients = BTreeMap::new();
        for band in FrequencyBand::all() {
            band_coefficients.insert(band, alpha);
        }
        Self { band_coefficients }
    }

    pub fn from_bands(band_coefficients: BTreeMap<FrequencyBand, f64>) -> Self {
        Self { band_coefficients }
    }

    pub fn coefficient_for(&self, band: FrequencyBand) -> Option<f64> {
        self.band_coefficients.get(&band).copied()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomAcousticConfig {
    pub dimensions: RoomDimensionsMeters,
    pub wall_absorptions: BTreeMap<WallSurface, WallAbsorptionProfile>,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: u32,
    pub reference_distance_m: f64,
}

impl RoomAcousticConfig {
    pub fn with_uniform_absorption(
        dimensions: RoomDimensionsMeters,
        alpha: f64,
        sample_rate_hz: u32,
    ) -> Self {
        let mut wall_absorptions = BTreeMap::new();
        for wall in WallSurface::all() {
            wall_absorptions.insert(wall, WallAbsorptionProfile::uniform(alpha));
        }
        Self {
            dimensions,
            wall_absorptions,
            speed_of_sound_mps: 343.0,
            sample_rate_hz,
            reference_distance_m: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageSourceSolverConfig {
    pub max_order: u8,
    pub include_direct_sound: bool,
    pub max_tap_count: usize,
    pub max_toa_ms: f64,
    pub min_gain_linear: f64,
    pub wall_clearance_m: f64,
}

impl Default for ImageSourceSolverConfig {
    fn default() -> Self {
        Self {
            max_order: 2,
            include_direct_sound: true,
            max_tap_count: 64,
            max_toa_ms: 120.0,
            min_gain_linear: 1.0e-4,
            wall_clearance_m: 0.05,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImageIndex {
    pub nx: i32,
    pub ny: i32,
    pub nz: i32,
}

impl ImageIndex {
    pub fn new(nx: i32, ny: i32, nz: i32) -> Self {
        Self { nx, ny, nz }
    }

    pub fn order(self) -> u8 {
        let sum = self.nx.unsigned_abs() + self.ny.unsigned_abs() + self.nz.unsigned_abs();
        sum as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectionAnglesDeg {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionTap {
    pub image_index: ImageIndex,
    pub order: u8,
    pub virtual_source_position: Vec3Meters,
    pub distance_m: f64,
    pub toa_ms: f64,
    pub delay_samples_exact: f64,
    pub delay_samples: u64,
    pub spherical_attenuation: f64,
    pub band_gains: BTreeMap<FrequencyBand, f64>,
    pub broadband_gain: f64,
    pub direction_unit: Vec3Meters,
    pub direction_angles: DirectionAnglesDeg,
    pub wall_bounces: BTreeMap<WallSurface, u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionSummary {
    pub direct_energy: f64,
    pub early_reflection_energy: f64,
    pub total_energy: f64,
    pub direct_to_early_ratio_db: Option<f64>,
    pub band_energy: BTreeMap<FrequencyBand, f64>,
    pub sabine_rt60_by_band_sec: BTreeMap<FrequencyBand, f64>,
    pub eyring_rt60_by_band_sec: BTreeMap<FrequencyBand, f64>,
    pub mean_sabine_rt60_sec: f64,
    pub mean_eyring_rt60_sec: f64,
    pub order_tap_counts: BTreeMap<u8, usize>,
    pub active_walls: BTreeSet<WallSurface>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionTapTable {
    pub source_position: Vec3Meters,
    pub listener_position: Vec3Meters,
    pub total_candidates_evaluated: usize,
    pub filtered_by_toa_count: usize,
    pub filtered_by_gain_count: usize,
    pub truncated_by_budget_count: usize,
    pub taps: Vec<EarlyReflectionTap>,
    pub summary: EarlyReflectionSummary,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImageSourceSpecError {
    InvalidRoomDimensions {
        width_x: f64,
        depth_y: f64,
        height_z: f64,
    },
    InvalidSpeedOfSound {
        speed_of_sound_mps: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidReferenceDistance {
        reference_distance_m: f64,
    },
    MissingWallAbsorption {
        wall: WallSurface,
    },
    MissingBandAbsorption {
        wall: WallSurface,
        band: FrequencyBand,
    },
    InvalidAbsorptionCoefficient {
        wall: WallSurface,
        band: FrequencyBand,
        value: f64,
    },
    InvalidMaxOrder {
        max_order: u8,
    },
    InvalidTapBudget {
        max_tap_count: usize,
    },
    InvalidMaxToaMs {
        max_toa_ms: f64,
    },
    InvalidMinGainLinear {
        min_gain_linear: f64,
    },
    InvalidWallClearance {
        wall_clearance_m: f64,
    },
    NonFiniteCoordinate {
        role: &'static str,
    },
    PositionOutOfRoomBounds {
        role: &'static str,
        position: Vec3Meters,
        clearance_m: f64,
    },
}

impl fmt::Display for ImageSourceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImageSourceSpecError::InvalidRoomDimensions {
                width_x,
                depth_y,
                height_z,
            } => write!(
                f,
                "矩形房间尺寸非法，宽({width_x}米)、深({depth_y}米)、高({height_z}米)必须均为有限正数"
            ),
            ImageSourceSpecError::InvalidSpeedOfSound { speed_of_sound_mps } => {
                write!(f, "声速配置非法({speed_of_sound_mps}米/秒)，必须为有限正数")
            }
            ImageSourceSpecError::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率配置非法({sample_rate_hz}赫兹)，必须大于零")
            }
            ImageSourceSpecError::InvalidReferenceDistance {
                reference_distance_m,
            } => write!(
                f,
                "参考衰减距离非法({reference_distance_m}米)，必须为有限正数"
            ),
            ImageSourceSpecError::MissingWallAbsorption { wall } => {
                write!(f, "缺少墙面吸声配置：{}", wall.display_label())
            }
            ImageSourceSpecError::MissingBandAbsorption { wall, band } => write!(
                f,
                "墙面{}缺少{}的吸声系数配置",
                wall.display_label(),
                band.display_label()
            ),
            ImageSourceSpecError::InvalidAbsorptionCoefficient { wall, band, value } => write!(
                f,
                "墙面{}在{}的吸声系数非法({value})，必须处于闭区间0.0到1.0内",
                wall.display_label(),
                band.display_label()
            ),
            ImageSourceSpecError::InvalidMaxOrder { max_order } => write!(
                f,
                "镜像声源最高反射阶数非法({max_order})，仅支持1至3阶早期反射建模"
            ),
            ImageSourceSpecError::InvalidTapBudget { max_tap_count } => write!(
                f,
                "早期反射抽头预算非法({max_tap_count})，最大抽头数量必须至少为1"
            ),
            ImageSourceSpecError::InvalidMaxToaMs { max_toa_ms } => write!(
                f,
                "最大到达时间截断阈值非法({max_toa_ms}毫秒)，必须为有限正数"
            ),
            ImageSourceSpecError::InvalidMinGainLinear { min_gain_linear } => write!(
                f,
                "最小线性增益截断阈值非法({min_gain_linear})，必须处于区间0.0到1.0内"
            ),
            ImageSourceSpecError::InvalidWallClearance { wall_clearance_m } => write!(
                f,
                "墙面安全边距非法({wall_clearance_m}米)，必须为非负有限数且小于房间最小边长的一半"
            ),
            ImageSourceSpecError::NonFiniteCoordinate { role } => {
                write!(f, "{role}坐标包含非有限数值，无法执行空间反射计算")
            }
            ImageSourceSpecError::PositionOutOfRoomBounds {
                role,
                position,
                clearance_m,
            } => write!(
                f,
                "{role}坐标({:.3}, {:.3}, {:.3})超出矩形房间有效范围(墙面安全边距{:.3}米)",
                position.x, position.y, position.z, clearance_m
            ),
        }
    }
}

impl Error for ImageSourceSpecError {}

fn validate_room_config(room: &RoomAcousticConfig) -> Result<(), ImageSourceSpecError> {
    let dims = room.dimensions;
    if !dims.width_x.is_finite()
        || !dims.depth_y.is_finite()
        || !dims.height_z.is_finite()
        || dims.width_x <= 0.0
        || dims.depth_y <= 0.0
        || dims.height_z <= 0.0
    {
        return Err(ImageSourceSpecError::InvalidRoomDimensions {
            width_x: dims.width_x,
            depth_y: dims.depth_y,
            height_z: dims.height_z,
        });
    }

    if !room.speed_of_sound_mps.is_finite() || room.speed_of_sound_mps <= 0.0 {
        return Err(ImageSourceSpecError::InvalidSpeedOfSound {
            speed_of_sound_mps: room.speed_of_sound_mps,
        });
    }

    if room.sample_rate_hz == 0 {
        return Err(ImageSourceSpecError::InvalidSampleRate {
            sample_rate_hz: room.sample_rate_hz,
        });
    }

    if !room.reference_distance_m.is_finite() || room.reference_distance_m <= 0.0 {
        return Err(ImageSourceSpecError::InvalidReferenceDistance {
            reference_distance_m: room.reference_distance_m,
        });
    }

    for wall in WallSurface::all() {
        let Some(profile) = room.wall_absorptions.get(&wall) else {
            return Err(ImageSourceSpecError::MissingWallAbsorption { wall });
        };
        for band in FrequencyBand::all() {
            let Some(alpha) = profile.coefficient_for(band) else {
                return Err(ImageSourceSpecError::MissingBandAbsorption { wall, band });
            };
            if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
                return Err(ImageSourceSpecError::InvalidAbsorptionCoefficient {
                    wall,
                    band,
                    value: alpha,
                });
            }
        }
    }

    Ok(())
}

fn validate_solver_config(
    room: &RoomAcousticConfig,
    solver: ImageSourceSolverConfig,
) -> Result<(), ImageSourceSpecError> {
    if !(MIN_SUPPORTED_ORDER..=MAX_SUPPORTED_ORDER).contains(&solver.max_order) {
        return Err(ImageSourceSpecError::InvalidMaxOrder {
            max_order: solver.max_order,
        });
    }

    if solver.max_tap_count == 0 {
        return Err(ImageSourceSpecError::InvalidTapBudget {
            max_tap_count: solver.max_tap_count,
        });
    }

    if !solver.max_toa_ms.is_finite() || solver.max_toa_ms <= 0.0 {
        return Err(ImageSourceSpecError::InvalidMaxToaMs {
            max_toa_ms: solver.max_toa_ms,
        });
    }

    if !solver.min_gain_linear.is_finite()
        || solver.min_gain_linear < 0.0
        || solver.min_gain_linear >= 1.0
    {
        return Err(ImageSourceSpecError::InvalidMinGainLinear {
            min_gain_linear: solver.min_gain_linear,
        });
    }

    let min_dim = room
        .dimensions
        .width_x
        .min(room.dimensions.depth_y)
        .min(room.dimensions.height_z);
    if !solver.wall_clearance_m.is_finite()
        || solver.wall_clearance_m < 0.0
        || solver.wall_clearance_m * 2.0 >= min_dim
    {
        return Err(ImageSourceSpecError::InvalidWallClearance {
            wall_clearance_m: solver.wall_clearance_m,
        });
    }

    Ok(())
}

fn validate_point(
    role: &'static str,
    point: Vec3Meters,
    dims: RoomDimensionsMeters,
    clearance_m: f64,
) -> Result<(), ImageSourceSpecError> {
    if !point.is_finite() {
        return Err(ImageSourceSpecError::NonFiniteCoordinate { role });
    }
    if !dims.contains_with_clearance(point, clearance_m) {
        return Err(ImageSourceSpecError::PositionOutOfRoomBounds {
            role,
            position: point,
            clearance_m,
        });
    }
    Ok(())
}

fn mirror_axis_coordinate(index: i32, source_coord: f64, room_length: f64) -> f64 {
    if index % 2 == 0 {
        f64::from(index) * room_length + source_coord
    } else {
        f64::from(index + 1) * room_length - source_coord
    }
}

fn axis_wall_bounces(index: i32) -> (u32, u32) {
    if index == 0 {
        (0, 0)
    } else if index > 0 {
        let count = index as u32;
        let neg_bounces = count / 2;
        let pos_bounces = count.div_ceil(2);
        (neg_bounces, pos_bounces)
    } else {
        let count = index.unsigned_abs();
        let neg_bounces = count.div_ceil(2);
        let pos_bounces = count / 2;
        (neg_bounces, pos_bounces)
    }
}

fn collect_wall_bounces(index: ImageIndex) -> BTreeMap<WallSurface, u32> {
    let mut bounces = BTreeMap::new();
    let (neg_x, pos_x) = axis_wall_bounces(index.nx);
    let (neg_y, pos_y) = axis_wall_bounces(index.ny);
    let (neg_z, pos_z) = axis_wall_bounces(index.nz);

    if neg_x > 0 {
        bounces.insert(WallSurface::NegX, neg_x);
    }
    if pos_x > 0 {
        bounces.insert(WallSurface::PosX, pos_x);
    }
    if neg_y > 0 {
        bounces.insert(WallSurface::NegY, neg_y);
    }
    if pos_y > 0 {
        bounces.insert(WallSurface::PosY, pos_y);
    }
    if neg_z > 0 {
        bounces.insert(WallSurface::NegZ, neg_z);
    }
    if pos_z > 0 {
        bounces.insert(WallSurface::PosZ, pos_z);
    }
    bounces
}

fn compute_direction_and_angles(
    virtual_source: Vec3Meters,
    listener: Vec3Meters,
) -> (Vec3Meters, DirectionAnglesDeg) {
    let delta = virtual_source.sub(listener);
    let norm = delta.norm();
    if norm <= MIN_DIRECTION_NORM {
        return (
            Vec3Meters::new(0.0, 1.0, 0.0),
            DirectionAnglesDeg {
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
            },
        );
    }
    let unit = Vec3Meters::new(delta.x / norm, delta.y / norm, delta.z / norm);
    let horizontal = (delta.x * delta.x + delta.y * delta.y).sqrt();
    let azimuth_deg = delta.x.atan2(delta.y).to_degrees();
    let elevation_deg = delta.z.atan2(horizontal).to_degrees();
    (
        unit,
        DirectionAnglesDeg {
            azimuth_deg,
            elevation_deg,
        },
    )
}

fn estimate_rt60_by_band(
    room: &RoomAcousticConfig,
) -> (
    BTreeMap<FrequencyBand, f64>,
    BTreeMap<FrequencyBand, f64>,
    f64,
    f64,
) {
    let volume = room.dimensions.volume_m3();
    let total_area = room.dimensions.total_surface_area_m2();
    let mut sabine_map = BTreeMap::new();
    let mut eyring_map = BTreeMap::new();
    let mut sabine_sum = 0.0;
    let mut eyring_sum = 0.0;

    for band in FrequencyBand::all() {
        let mut equivalent_absorption_area = 0.0;
        for wall in WallSurface::all() {
            let wall_area = room.dimensions.wall_area_m2(wall);
            let alpha = match room
                .wall_absorptions
                .get(&wall)
                .and_then(|profile| profile.coefficient_for(band))
            {
                Some(value) => value,
                None => 0.0,
            };
            equivalent_absorption_area += wall_area * alpha;
        }

        let mean_alpha = if total_area > 0.0 {
            (equivalent_absorption_area / total_area).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let sabine = if equivalent_absorption_area > 1.0e-12 {
            SABINE_COEFFICIENT * volume / equivalent_absorption_area
        } else {
            f64::INFINITY
        };

        let eyring = if mean_alpha >= 1.0 - 1.0e-12 {
            0.0
        } else if mean_alpha > 1.0e-12 {
            let denom = -total_area * (1.0 - mean_alpha).ln();
            if denom > 1.0e-12 {
                SABINE_COEFFICIENT * volume / denom
            } else {
                f64::INFINITY
            }
        } else {
            f64::INFINITY
        };

        sabine_map.insert(band, sabine);
        eyring_map.insert(band, eyring);
        sabine_sum += sabine;
        eyring_sum += eyring;
    }

    let mean_sabine = sabine_sum / (BAND_COUNT as f64);
    let mean_eyring = eyring_sum / (BAND_COUNT as f64);
    (sabine_map, eyring_map, mean_sabine, mean_eyring)
}

pub fn expand_image_indices(max_order: u8, include_direct_sound: bool) -> Vec<ImageIndex> {
    let limit = i32::from(max_order);
    let mut indices = Vec::new();
    for nx in -limit..=limit {
        let rem_x = limit - nx.abs();
        for ny in -rem_x..=rem_x {
            let rem_xy = rem_x - ny.abs();
            for nz in -rem_xy..=rem_xy {
                let order = (nx.abs() + ny.abs() + nz.abs()) as u8;
                if order == 0 && !include_direct_sound {
                    continue;
                }
                indices.push(ImageIndex::new(nx, ny, nz));
            }
        }
    }
    indices
}

pub fn compute_virtual_source_position(
    dimensions: RoomDimensionsMeters,
    source_position: Vec3Meters,
    index: ImageIndex,
) -> Vec3Meters {
    Vec3Meters::new(
        mirror_axis_coordinate(index.nx, source_position.x, dimensions.width_x),
        mirror_axis_coordinate(index.ny, source_position.y, dimensions.depth_y),
        mirror_axis_coordinate(index.nz, source_position.z, dimensions.height_z),
    )
}

pub fn build_early_reflection_tap_table(
    room: &RoomAcousticConfig,
    source_position: Vec3Meters,
    listener_position: Vec3Meters,
    solver: ImageSourceSolverConfig,
) -> Result<EarlyReflectionTapTable, ImageSourceSpecError> {
    validate_room_config(room)?;
    validate_solver_config(room, solver)?;
    validate_point(
        "声源",
        source_position,
        room.dimensions,
        solver.wall_clearance_m,
    )?;
    validate_point(
        "听者",
        listener_position,
        room.dimensions,
        solver.wall_clearance_m,
    )?;

    let candidates = expand_image_indices(solver.max_order, solver.include_direct_sound);
    let total_candidates_evaluated = candidates.len();
    let mut filtered_by_toa_count = 0usize;
    let mut filtered_by_gain_count = 0usize;
    let mut taps = Vec::new();

    for image_index in candidates {
        let order = image_index.order();
        let virtual_source_position =
            compute_virtual_source_position(room.dimensions, source_position, image_index);
        let distance_m = virtual_source_position.distance_to(listener_position);
        let toa_sec = distance_m / room.speed_of_sound_mps;
        let toa_ms = toa_sec * 1000.0;

        if order > 0 && toa_ms > solver.max_toa_ms {
            filtered_by_toa_count += 1;
            continue;
        }

        let effective_distance = distance_m.max(room.reference_distance_m);
        let spherical_attenuation = room.reference_distance_m / effective_distance;
        let wall_bounces = collect_wall_bounces(image_index);

        let mut band_gains = BTreeMap::new();
        let mut energy_sum = 0.0;
        for band in FrequencyBand::all() {
            let mut wall_reflection_factor = 1.0;
            for (&wall, &bounce_count) in &wall_bounces {
                let alpha = match room
                    .wall_absorptions
                    .get(&wall)
                    .and_then(|profile| profile.coefficient_for(band))
                {
                    Some(value) => value,
                    None => 0.0,
                };
                let single_reflection = (1.0 - alpha).max(0.0).sqrt();
                wall_reflection_factor *= single_reflection.powi(bounce_count as i32);
            }
            let gain = spherical_attenuation * wall_reflection_factor;
            band_gains.insert(band, gain);
            energy_sum += gain * gain;
        }

        let broadband_gain = (energy_sum / (BAND_COUNT as f64)).sqrt();
        if order > 0 && broadband_gain < solver.min_gain_linear {
            filtered_by_gain_count += 1;
            continue;
        }

        let delay_samples_exact = toa_sec * f64::from(room.sample_rate_hz);
        let delay_samples = delay_samples_exact.round().max(0.0) as u64;
        let (direction_unit, direction_angles) =
            compute_direction_and_angles(virtual_source_position, listener_position);

        taps.push(EarlyReflectionTap {
            image_index,
            order,
            virtual_source_position,
            distance_m,
            toa_ms,
            delay_samples_exact,
            delay_samples,
            spherical_attenuation,
            band_gains,
            broadband_gain,
            direction_unit,
            direction_angles,
            wall_bounces,
        });
    }

    taps.sort_by(|left, right| {
        left.toa_ms
            .total_cmp(&right.toa_ms)
            .then_with(|| left.order.cmp(&right.order))
            .then_with(|| left.image_index.cmp(&right.image_index))
    });

    let truncated_by_budget_count = if taps.len() > solver.max_tap_count {
        let excess = taps.len() - solver.max_tap_count;
        taps.truncate(solver.max_tap_count);
        excess
    } else {
        0
    };

    let mut direct_energy = 0.0;
    let mut early_reflection_energy = 0.0;
    let mut band_energy = BTreeMap::new();
    for band in FrequencyBand::all() {
        band_energy.insert(band, 0.0);
    }
    let mut order_tap_counts = BTreeMap::new();
    let mut active_walls = BTreeSet::new();

    for tap in &taps {
        let tap_energy = tap.broadband_gain * tap.broadband_gain;
        if tap.order == 0 {
            direct_energy += tap_energy;
        } else {
            early_reflection_energy += tap_energy;
        }

        for (&band, &gain) in &tap.band_gains {
            if let Some(slot) = band_energy.get_mut(&band) {
                *slot += gain * gain;
            }
        }

        let counter = order_tap_counts.entry(tap.order).or_insert(0);
        *counter += 1;

        for &wall in tap.wall_bounces.keys() {
            active_walls.insert(wall);
        }
    }

    let total_energy = direct_energy + early_reflection_energy;
    let direct_to_early_ratio_db = if direct_energy > 0.0 && early_reflection_energy > 0.0 {
        Some(10.0 * (direct_energy / early_reflection_energy).log10())
    } else {
        None
    };

    let (
        sabine_rt60_by_band_sec,
        eyring_rt60_by_band_sec,
        mean_sabine_rt60_sec,
        mean_eyring_rt60_sec,
    ) = estimate_rt60_by_band(room);

    let summary = EarlyReflectionSummary {
        direct_energy,
        early_reflection_energy,
        total_energy,
        direct_to_early_ratio_db,
        band_energy,
        sabine_rt60_by_band_sec,
        eyring_rt60_by_band_sec,
        mean_sabine_rt60_sec,
        mean_eyring_rt60_sec,
        order_tap_counts,
        active_walls,
    };

    Ok(EarlyReflectionTapTable {
        source_position,
        listener_position,
        total_candidates_evaluated,
        filtered_by_toa_count,
        filtered_by_gain_count,
        truncated_by_budget_count,
        taps,
        summary,
    })
}

#[cfg(test)]
mod tests;
