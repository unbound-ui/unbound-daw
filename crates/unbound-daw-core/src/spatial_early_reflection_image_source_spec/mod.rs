use std::cmp::Ordering;
use std::error::Error;
use std::fmt;

const MIN_ROOM_DIMENSION_M: f64 = 0.5;
const MAX_ROOM_DIMENSION_M: f64 = 200.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 250.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 450.0;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_REFERENCE_DISTANCE_M: f64 = 1.0;
const DEFAULT_MIN_WALL_CLEARANCE_M: f64 = 0.05;
const DEFAULT_MIN_SOURCE_LISTENER_DISTANCE_M: f64 = 0.10;
const MAX_SUPPORTED_ORDER: u8 = 3;
const SABINE_NUMERATOR: f64 = 55.262_042_231_857_095;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point3d {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

impl Point3d {
    pub fn new(x_m: f64, y_m: f64, z_m: f64) -> Self {
        Self { x_m, y_m, z_m }
    }

    pub fn is_finite(&self) -> bool {
        self.x_m.is_finite() && self.y_m.is_finite() && self.z_m.is_finite()
    }

    pub fn vector_to(&self, target: Self) -> (f64, f64, f64) {
        (
            target.x_m - self.x_m,
            target.y_m - self.y_m,
            target.z_m - self.z_m,
        )
    }

    pub fn distance_to(&self, target: Self) -> f64 {
        let (dx, dy, dz) = self.vector_to(target);
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomDimensions {
    pub length_x_m: f64,
    pub width_y_m: f64,
    pub height_z_m: f64,
}

impl RoomDimensions {
    pub fn new(length_x_m: f64, width_y_m: f64, height_z_m: f64) -> Self {
        Self {
            length_x_m,
            width_y_m,
            height_z_m,
        }
    }

    pub fn validate(&self) -> Result<(), ImageSourceError> {
        validate_axis_dimension("X轴长度", self.length_x_m)?;
        validate_axis_dimension("Y轴宽度", self.width_y_m)?;
        validate_axis_dimension("Z轴高度", self.height_z_m)?;
        Ok(())
    }

    pub fn volume_m3(&self) -> f64 {
        self.length_x_m * self.width_y_m * self.height_z_m
    }

    pub fn surface_area_m2(&self) -> f64 {
        2.0 * (self.length_x_m * self.width_y_m
            + self.length_x_m * self.height_z_m
            + self.width_y_m * self.height_z_m)
    }

    pub fn contains_with_clearance(&self, point: Point3d, clearance_m: f64) -> bool {
        point.is_finite()
            && clearance_m.is_finite()
            && clearance_m >= 0.0
            && point.x_m >= clearance_m
            && point.x_m <= self.length_x_m - clearance_m
            && point.y_m >= clearance_m
            && point.y_m <= self.width_y_m - clearance_m
            && point.z_m >= clearance_m
            && point.z_m <= self.height_z_m - clearance_m
    }
}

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
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::NegX => "左墙(-X)",
            Self::PosX => "右墙(+X)",
            Self::NegY => "后墙(-Y)",
            Self::PosY => "前墙(+Y)",
            Self::NegZ => "地面(-Z)",
            Self::PosZ => "顶棚(+Z)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallAbsorptionProfile {
    pub neg_x: f64,
    pub pos_x: f64,
    pub neg_y: f64,
    pub pos_y: f64,
    pub neg_z: f64,
    pub pos_z: f64,
}

impl WallAbsorptionProfile {
    pub fn uniform(alpha: f64) -> Self {
        Self {
            neg_x: alpha,
            pos_x: alpha,
            neg_y: alpha,
            pos_y: alpha,
            neg_z: alpha,
            pos_z: alpha,
        }
    }

    pub fn validate(&self) -> Result<(), ImageSourceError> {
        let walls = [
            (WallSurface::NegX, self.neg_x),
            (WallSurface::PosX, self.pos_x),
            (WallSurface::NegY, self.neg_y),
            (WallSurface::PosY, self.pos_y),
            (WallSurface::NegZ, self.neg_z),
            (WallSurface::PosZ, self.pos_z),
        ];
        for (surface, value) in walls {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(ImageSourceError::InvalidWallAbsorption { surface, value });
            }
        }
        Ok(())
    }

    pub fn absorption_for(&self, surface: WallSurface) -> f64 {
        match surface {
            WallSurface::NegX => self.neg_x,
            WallSurface::PosX => self.pos_x,
            WallSurface::NegY => self.neg_y,
            WallSurface::PosY => self.pos_y,
            WallSurface::NegZ => self.neg_z,
            WallSurface::PosZ => self.pos_z,
        }
    }

    pub fn energy_reflection_for(&self, surface: WallSurface) -> f64 {
        (1.0 - self.absorption_for(surface)).clamp(0.0, 1.0)
    }

    pub fn pressure_reflection_for(&self, surface: WallSurface) -> f64 {
        self.energy_reflection_for(surface).sqrt()
    }

    pub fn mean_absorption(&self, room: RoomDimensions) -> f64 {
        let area_x = room.width_y_m * room.height_z_m;
        let area_y = room.length_x_m * room.height_z_m;
        let area_z = room.length_x_m * room.width_y_m;
        let total_area = room.surface_area_m2();
        if total_area <= 0.0 {
            return 0.0;
        }
        let equivalent_area = area_x * (self.neg_x + self.pos_x)
            + area_y * (self.neg_y + self.pos_y)
            + area_z * (self.neg_z + self.pos_z);
        equivalent_area / total_area
    }

    pub fn sabine_rt60_seconds(
        &self,
        room: RoomDimensions,
        speed_of_sound_mps: f64,
    ) -> Result<f64, ImageSourceError> {
        room.validate()?;
        self.validate()?;
        validate_speed_of_sound(speed_of_sound_mps)?;
        let total_absorption_area = self.mean_absorption(room) * room.surface_area_m2();
        if total_absorption_area <= 0.0 {
            return Err(ImageSourceError::ZeroRoomAbsorption);
        }
        Ok((SABINE_NUMERATOR * room.volume_m3()) / (speed_of_sound_mps * total_absorption_area))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LatticeIndex {
    pub nx: i8,
    pub ny: i8,
    pub nz: i8,
}

impl LatticeIndex {
    pub fn new(nx: i8, ny: i8, nz: i8) -> Self {
        Self { nx, ny, nz }
    }

    pub fn order(&self) -> u8 {
        self.nx
            .unsigned_abs()
            .saturating_add(self.ny.unsigned_abs())
            .saturating_add(self.nz.unsigned_abs())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WallBounceCounts {
    pub neg_x: u8,
    pub pos_x: u8,
    pub neg_y: u8,
    pub pos_y: u8,
    pub neg_z: u8,
    pub pos_z: u8,
}

impl WallBounceCounts {
    pub fn from_lattice(index: LatticeIndex) -> Self {
        let (neg_x, pos_x) = axis_bounce_counts(index.nx);
        let (neg_y, pos_y) = axis_bounce_counts(index.ny);
        let (neg_z, pos_z) = axis_bounce_counts(index.nz);
        Self {
            neg_x,
            pos_x,
            neg_y,
            pos_y,
            neg_z,
            pos_z,
        }
    }

    pub fn total_bounces(&self) -> u8 {
        self.neg_x
            .saturating_add(self.pos_x)
            .saturating_add(self.neg_y)
            .saturating_add(self.pos_y)
            .saturating_add(self.neg_z)
            .saturating_add(self.pos_z)
    }

    pub fn for_surface(&self, surface: WallSurface) -> u8 {
        match surface {
            WallSurface::NegX => self.neg_x,
            WallSurface::PosX => self.pos_x,
            WallSurface::NegY => self.neg_y,
            WallSurface::PosY => self.pos_y,
            WallSurface::NegZ => self.neg_z,
            WallSurface::PosZ => self.pos_z,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectionOfArrival {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapSortMode {
    ByArrivalDelay,
    ByAzimuthThenElevation,
    ByElevationThenAzimuth,
    ByEnergyDescending,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionConfig {
    pub room: RoomDimensions,
    pub absorption: WallAbsorptionProfile,
    pub source: Point3d,
    pub listener: Point3d,
    pub max_order: u8,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: f64,
    pub reference_distance_m: f64,
    pub min_wall_clearance_m: f64,
    pub min_source_listener_distance_m: f64,
    pub include_direct_path: bool,
    pub sort_mode: TapSortMode,
}

impl EarlyReflectionConfig {
    pub fn new(
        room: RoomDimensions,
        absorption: WallAbsorptionProfile,
        source: Point3d,
        listener: Point3d,
        max_order: u8,
    ) -> Self {
        Self {
            room,
            absorption,
            source,
            listener,
            max_order,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            reference_distance_m: DEFAULT_REFERENCE_DISTANCE_M,
            min_wall_clearance_m: DEFAULT_MIN_WALL_CLEARANCE_M,
            min_source_listener_distance_m: DEFAULT_MIN_SOURCE_LISTENER_DISTANCE_M,
            include_direct_path: true,
            sort_mode: TapSortMode::ByArrivalDelay,
        }
    }

    pub fn validate(&self) -> Result<(), ImageSourceError> {
        self.room.validate()?;
        self.absorption.validate()?;
        if self.max_order == 0 || self.max_order > MAX_SUPPORTED_ORDER {
            return Err(ImageSourceError::InvalidReflectionOrder {
                order: self.max_order,
            });
        }
        validate_speed_of_sound(self.speed_of_sound_mps)?;
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ImageSourceError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.reference_distance_m.is_finite() || self.reference_distance_m <= 0.0 {
            return Err(ImageSourceError::InvalidReferenceDistance {
                reference_distance_m: self.reference_distance_m,
            });
        }
        if !self.min_wall_clearance_m.is_finite() || self.min_wall_clearance_m < 0.0 {
            return Err(ImageSourceError::InvalidWallClearance {
                clearance_m: self.min_wall_clearance_m,
            });
        }
        if !self.min_source_listener_distance_m.is_finite()
            || self.min_source_listener_distance_m <= 0.0
        {
            return Err(ImageSourceError::InvalidMinSeparation {
                min_distance_m: self.min_source_listener_distance_m,
            });
        }
        if !self
            .room
            .contains_with_clearance(self.source, self.min_wall_clearance_m)
        {
            return Err(ImageSourceError::PointOutsideRoom {
                role: "声源",
                point: self.source,
            });
        }
        if !self
            .room
            .contains_with_clearance(self.listener, self.min_wall_clearance_m)
        {
            return Err(ImageSourceError::PointOutsideRoom {
                role: "听音点",
                point: self.listener,
            });
        }
        let direct_distance = self.listener.distance_to(self.source);
        if direct_distance < self.min_source_listener_distance_m {
            return Err(ImageSourceError::SourceListenerCoincident {
                distance_m: direct_distance,
                min_distance_m: self.min_source_listener_distance_m,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionTap {
    pub lattice_index: LatticeIndex,
    pub order: u8,
    pub is_direct: bool,
    pub image_position: Point3d,
    pub wall_bounces: WallBounceCounts,
    pub distance_m: f64,
    pub delay_seconds: f64,
    pub relative_delay_seconds: f64,
    pub delay_samples_exact: f64,
    pub delay_samples_rounded: u64,
    pub geometric_pressure_gain: f64,
    pub wall_energy_product: f64,
    pub wall_pressure_product: f64,
    pub pressure_gain: f64,
    pub energy_gain: f64,
    pub gain_db: f64,
    pub direction: DirectionOfArrival,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionSummary {
    pub total_taps: usize,
    pub direct_tap_count: usize,
    pub reflection_tap_count: usize,
    pub counts_by_order: [usize; 4],
    pub direct_delay_seconds: f64,
    pub first_reflection_delay_seconds: Option<f64>,
    pub initial_time_delay_gap_seconds: Option<f64>,
    pub max_delay_seconds: f64,
    pub direct_energy: f64,
    pub reflected_energy: f64,
    pub direct_to_reflected_ratio_db: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionPlan {
    pub direct_tap: ReflectionTap,
    pub taps: Vec<ReflectionTap>,
    pub summary: EarlyReflectionSummary,
}

impl EarlyReflectionPlan {
    pub fn sorted_by(&self, mode: TapSortMode) -> Vec<ReflectionTap> {
        let mut cloned = self.taps.clone();
        cloned.sort_by(|lhs, rhs| compare_taps(lhs, rhs, mode));
        cloned
    }

    pub fn taps_for_order(&self, order: u8) -> Vec<&ReflectionTap> {
        self.taps.iter().filter(|tap| tap.order == order).collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImageSourceError {
    InvalidRoomDimension {
        axis: &'static str,
        value_m: f64,
    },
    InvalidWallAbsorption {
        surface: WallSurface,
        value: f64,
    },
    InvalidWallClearance {
        clearance_m: f64,
    },
    InvalidMinSeparation {
        min_distance_m: f64,
    },
    PointOutsideRoom {
        role: &'static str,
        point: Point3d,
    },
    SourceListenerCoincident {
        distance_m: f64,
        min_distance_m: f64,
    },
    InvalidReflectionOrder {
        order: u8,
    },
    InvalidSpeedOfSound {
        speed_mps: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidReferenceDistance {
        reference_distance_m: f64,
    },
    ZeroRoomAbsorption,
}

impl fmt::Display for ImageSourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRoomDimension { axis, value_m } => write!(
                f,
                "房间{axis}尺寸无效：{value_m} 米，必须在 {MIN_ROOM_DIMENSION_M} 至 {MAX_ROOM_DIMENSION_M} 米之间且为有限数值"
            ),
            Self::InvalidWallAbsorption { surface, value } => write!(
                f,
                "{}吸声系数无效：{value}，必须在 0.0 至 1.0 之间且为有限数值",
                surface.label_zh()
            ),
            Self::InvalidWallClearance { clearance_m } => write!(
                f,
                "最小墙面安全间距无效：{clearance_m} 米，必须为非负有限数值"
            ),
            Self::InvalidMinSeparation { min_distance_m } => write!(
                f,
                "声源与听音点最小间距阈值无效：{min_distance_m} 米，必须为正有限数值"
            ),
            Self::PointOutsideRoom { role, point } => write!(
                f,
                "{role}三维坐标 ({:.3}, {:.3}, {:.3}) 超出房间有效安全边界",
                point.x_m, point.y_m, point.z_m
            ),
            Self::SourceListenerCoincident {
                distance_m,
                min_distance_m,
            } => write!(
                f,
                "声源与听音点距离过近：当前 {distance_m:.4} 米，低于最小允许间距 {min_distance_m:.4} 米"
            ),
            Self::InvalidReflectionOrder { order } => write!(
                f,
                "早期反射最大阶数无效：{order}，仅支持 1 至 {MAX_SUPPORTED_ORDER} 阶镜像声源展开"
            ),
            Self::InvalidSpeedOfSound { speed_mps } => write!(
                f,
                "声速配置无效：{speed_mps} 米/秒，必须在 {MIN_SPEED_OF_SOUND_MPS} 至 {MAX_SPEED_OF_SOUND_MPS} 米/秒之间且为有限数值"
            ),
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率配置无效：{sample_rate_hz} 赫兹，必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} 赫兹之间且为有限数值"
            ),
            Self::InvalidReferenceDistance {
                reference_distance_m,
            } => write!(
                f,
                "几何扩散参考距离无效：{reference_distance_m} 米，必须为正有限数值"
            ),
            Self::ZeroRoomAbsorption => {
                write!(f, "房间六面总吸声量为零，无法计算赛宾混响时间")
            }
        }
    }
}

impl Error for ImageSourceError {}

pub fn synthesize_early_reflections(
    config: &EarlyReflectionConfig,
) -> Result<EarlyReflectionPlan, ImageSourceError> {
    config.validate()?;

    let direct_tap = build_tap(config, LatticeIndex::new(0, 0, 0), 0.0);
    let direct_delay_seconds = direct_tap.delay_seconds;
    let max_order_i8 = config.max_order as i8;

    let mut taps = Vec::new();
    let mut counts_by_order = [0_usize; 4];

    if config.include_direct_path {
        taps.push(direct_tap.clone());
        counts_by_order[0] = 1;
    }

    let mut first_reflection_delay_seconds: Option<f64> = None;
    let mut reflected_energy = 0.0_f64;

    for nx in -max_order_i8..=max_order_i8 {
        let rem_y = max_order_i8 - nx.abs();
        for ny in -rem_y..=rem_y {
            let rem_z = rem_y - ny.abs();
            for nz in -rem_z..=rem_z {
                if nx == 0 && ny == 0 && nz == 0 {
                    continue;
                }
                let index = LatticeIndex::new(nx, ny, nz);
                let tap = build_tap(config, index, direct_delay_seconds);
                let order_slot = tap.order as usize;
                if order_slot < counts_by_order.len() {
                    counts_by_order[order_slot] += 1;
                }
                first_reflection_delay_seconds = match first_reflection_delay_seconds {
                    Some(current_min) if current_min <= tap.delay_seconds => Some(current_min),
                    _ => Some(tap.delay_seconds),
                };
                reflected_energy += tap.energy_gain;
                taps.push(tap);
            }
        }
    }

    taps.sort_by(|lhs, rhs| compare_taps(lhs, rhs, config.sort_mode));

    let max_delay_seconds = taps
        .iter()
        .map(|tap| tap.delay_seconds)
        .fold(direct_delay_seconds, f64::max);

    let initial_time_delay_gap_seconds = first_reflection_delay_seconds
        .map(|first_delay| normalize_zero((first_delay - direct_delay_seconds).max(0.0)));

    let direct_tap_count = if config.include_direct_path { 1 } else { 0 };
    let reflection_tap_count = taps.len().saturating_sub(direct_tap_count);
    let direct_energy = direct_tap.energy_gain;
    let direct_to_reflected_ratio_db = if direct_energy > 0.0 && reflected_energy > 0.0 {
        Some(10.0 * (direct_energy / reflected_energy).log10())
    } else {
        None
    };

    let summary = EarlyReflectionSummary {
        total_taps: taps.len(),
        direct_tap_count,
        reflection_tap_count,
        counts_by_order,
        direct_delay_seconds,
        first_reflection_delay_seconds,
        initial_time_delay_gap_seconds,
        max_delay_seconds,
        direct_energy,
        reflected_energy,
        direct_to_reflected_ratio_db,
    };

    Ok(EarlyReflectionPlan {
        direct_tap,
        taps,
        summary,
    })
}

fn validate_axis_dimension(axis: &'static str, value_m: f64) -> Result<(), ImageSourceError> {
    if !value_m.is_finite() || value_m < MIN_ROOM_DIMENSION_M || value_m > MAX_ROOM_DIMENSION_M {
        return Err(ImageSourceError::InvalidRoomDimension { axis, value_m });
    }
    Ok(())
}

fn validate_speed_of_sound(speed_mps: f64) -> Result<(), ImageSourceError> {
    if !speed_mps.is_finite()
        || speed_mps < MIN_SPEED_OF_SOUND_MPS
        || speed_mps > MAX_SPEED_OF_SOUND_MPS
    {
        return Err(ImageSourceError::InvalidSpeedOfSound { speed_mps });
    }
    Ok(())
}

fn axis_bounce_counts(n: i8) -> (u8, u8) {
    if n == 0 {
        (0, 0)
    } else if n > 0 {
        let m = n as u8;
        (m / 2, (m + 1) / 2)
    } else {
        let m = n.unsigned_abs();
        ((m + 1) / 2, m / 2)
    }
}

fn mirror_axis_coord(source_coord: f64, room_extent: f64, n: i8) -> f64 {
    let n_f64 = f64::from(n);
    if n % 2 == 0 {
        n_f64 * room_extent + source_coord
    } else {
        (n_f64 + 1.0) * room_extent - source_coord
    }
}

fn compute_image_position(room: RoomDimensions, source: Point3d, index: LatticeIndex) -> Point3d {
    Point3d::new(
        mirror_axis_coord(source.x_m, room.length_x_m, index.nx),
        mirror_axis_coord(source.y_m, room.width_y_m, index.ny),
        mirror_axis_coord(source.z_m, room.height_z_m, index.nz),
    )
}

fn compute_wall_energy_product(
    absorption: &WallAbsorptionProfile,
    bounces: &WallBounceCounts,
) -> f64 {
    let surfaces = [
        (WallSurface::NegX, bounces.neg_x),
        (WallSurface::PosX, bounces.pos_x),
        (WallSurface::NegY, bounces.neg_y),
        (WallSurface::PosY, bounces.pos_y),
        (WallSurface::NegZ, bounces.neg_z),
        (WallSurface::PosZ, bounces.pos_z),
    ];
    let mut energy = 1.0_f64;
    for (surface, count) in surfaces {
        if count > 0 {
            energy *= absorption
                .energy_reflection_for(surface)
                .powi(i32::from(count));
        }
    }
    energy
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn direction_from_delta(dx: f64, dy: f64, dz: f64) -> DirectionOfArrival {
    let horizontal = dx.hypot(dy);
    let azimuth_deg = normalize_zero(dx.atan2(dy).to_degrees());
    let elevation_deg = normalize_zero(dz.atan2(horizontal).to_degrees());
    DirectionOfArrival {
        azimuth_deg,
        elevation_deg,
    }
}

fn build_tap(
    config: &EarlyReflectionConfig,
    lattice_index: LatticeIndex,
    direct_delay_seconds: f64,
) -> ReflectionTap {
    let order = lattice_index.order();
    let is_direct = order == 0;
    let image_position = compute_image_position(config.room, config.source, lattice_index);
    let wall_bounces = WallBounceCounts::from_lattice(lattice_index);
    let (dx, dy, dz) = config.listener.vector_to(image_position);
    let distance_m = (dx * dx + dy * dy + dz * dz).sqrt();
    let delay_seconds = distance_m / config.speed_of_sound_mps;
    let relative_delay_seconds = if is_direct {
        0.0
    } else {
        normalize_zero((delay_seconds - direct_delay_seconds).max(0.0))
    };
    let delay_samples_exact = delay_seconds * config.sample_rate_hz;
    let delay_samples_rounded = delay_samples_exact.round().max(0.0) as u64;
    let geometric_pressure_gain = config.reference_distance_m / distance_m;
    let wall_energy_product = compute_wall_energy_product(&config.absorption, &wall_bounces);
    let wall_pressure_product = wall_energy_product.sqrt();
    let pressure_gain = geometric_pressure_gain * wall_pressure_product;
    let energy_gain = geometric_pressure_gain * geometric_pressure_gain * wall_energy_product;
    let gain_db = if pressure_gain > 0.0 {
        20.0 * pressure_gain.log10()
    } else {
        f64::NEG_INFINITY
    };
    let direction = direction_from_delta(dx, dy, dz);

    ReflectionTap {
        lattice_index,
        order,
        is_direct,
        image_position,
        wall_bounces,
        distance_m,
        delay_seconds,
        relative_delay_seconds,
        delay_samples_exact,
        delay_samples_rounded,
        geometric_pressure_gain,
        wall_energy_product,
        wall_pressure_product,
        pressure_gain,
        energy_gain,
        gain_db,
        direction,
    }
}

fn compare_taps(lhs: &ReflectionTap, rhs: &ReflectionTap, mode: TapSortMode) -> Ordering {
    match mode {
        TapSortMode::ByArrivalDelay => lhs
            .delay_seconds
            .total_cmp(&rhs.delay_seconds)
            .then_with(|| lhs.order.cmp(&rhs.order))
            .then_with(|| {
                lhs.direction
                    .azimuth_deg
                    .total_cmp(&rhs.direction.azimuth_deg)
            })
            .then_with(|| {
                lhs.direction
                    .elevation_deg
                    .total_cmp(&rhs.direction.elevation_deg)
            })
            .then_with(|| lhs.lattice_index.cmp(&rhs.lattice_index)),
        TapSortMode::ByAzimuthThenElevation => lhs
            .direction
            .azimuth_deg
            .total_cmp(&rhs.direction.azimuth_deg)
            .then_with(|| {
                lhs.direction
                    .elevation_deg
                    .total_cmp(&rhs.direction.elevation_deg)
            })
            .then_with(|| lhs.delay_seconds.total_cmp(&rhs.delay_seconds))
            .then_with(|| lhs.order.cmp(&rhs.order))
            .then_with(|| lhs.lattice_index.cmp(&rhs.lattice_index)),
        TapSortMode::ByElevationThenAzimuth => lhs
            .direction
            .elevation_deg
            .total_cmp(&rhs.direction.elevation_deg)
            .then_with(|| {
                lhs.direction
                    .azimuth_deg
                    .total_cmp(&rhs.direction.azimuth_deg)
            })
            .then_with(|| lhs.delay_seconds.total_cmp(&rhs.delay_seconds))
            .then_with(|| lhs.order.cmp(&rhs.order))
            .then_with(|| lhs.lattice_index.cmp(&rhs.lattice_index)),
        TapSortMode::ByEnergyDescending => rhs
            .energy_gain
            .total_cmp(&lhs.energy_gain)
            .then_with(|| lhs.delay_seconds.total_cmp(&rhs.delay_seconds))
            .then_with(|| lhs.order.cmp(&rhs.order))
            .then_with(|| {
                lhs.direction
                    .azimuth_deg
                    .total_cmp(&rhs.direction.azimuth_deg)
            })
            .then_with(|| {
                lhs.direction
                    .elevation_deg
                    .total_cmp(&rhs.direction.elevation_deg)
            })
            .then_with(|| lhs.lattice_index.cmp(&rhs.lattice_index)),
    }
}

#[cfg(test)]
mod tests;
