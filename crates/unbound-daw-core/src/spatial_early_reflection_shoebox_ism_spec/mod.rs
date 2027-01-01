use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_ROOM_DIMENSION_M: f64 = 0.5;
const MAX_ROOM_DIMENSION_M: f64 = 200.0;
const MIN_WALL_MARGIN_M: f64 = 1e-4;
const MIN_SOURCE_LISTENER_DISTANCE_M: f64 = 1e-4;
const MIN_REFLECTION_ORDER: u8 = 1;
const MAX_REFLECTION_ORDER: u8 = 3;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_SPEED_OF_SOUND_MPS: f64 = 200.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 500.0;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const DEFAULT_REFERENCE_DISTANCE_M: f64 = 1.0;
const MAX_DELAY_WINDOW_MS: f64 = 5_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WallFace {
    WestXMin,
    EastXMax,
    SouthYMin,
    NorthYMax,
    FloorZMin,
    CeilingZMax,
}

impl WallFace {
    #[must_use]
    pub fn all() -> [WallFace; 6] {
        [
            WallFace::WestXMin,
            WallFace::EastXMax,
            WallFace::SouthYMin,
            WallFace::NorthYMax,
            WallFace::FloorZMin,
            WallFace::CeilingZMax,
        ]
    }

    #[must_use]
    pub fn label_zh(self) -> &'static str {
        match self {
            WallFace::WestXMin => "西墙（X 最小面）",
            WallFace::EastXMax => "东墙（X 最大面）",
            WallFace::SouthYMin => "南墙（Y 最小面）",
            WallFace::NorthYMax => "北墙（Y 最大面）",
            WallFace::FloorZMin => "地面（Z 最小面）",
            WallFace::CeilingZMax => "顶面（Z 最大面）",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ShoeboxIsmError {
    InvalidRoomDimension {
        axis_zh: &'static str,
        value_m: f64,
    },
    PointOutOfBounds {
        role_zh: &'static str,
        axis_zh: &'static str,
        coord_m: f64,
        limit_m: f64,
    },
    SourceListenerTooClose {
        distance_m: f64,
        min_distance_m: f64,
    },
    InvalidWallAbsorption {
        wall: WallFace,
        alpha: f64,
    },
    InvalidMaxOrder {
        order: u8,
    },
    InvalidMaxDelayMs {
        max_delay_ms: f64,
    },
    InvalidSampleRateHz {
        sample_rate_hz: u32,
    },
    InvalidSpeedOfSound {
        speed_of_sound_mps: f64,
    },
    InvalidReferenceDistance {
        reference_distance_m: f64,
    },
    InvalidAirAbsorption {
        air_absorption_neper_per_m: f64,
    },
    DirectSoundExceedsWindow {
        direct_delay_ms: f64,
        max_delay_ms: f64,
    },
}

impl fmt::Display for ShoeboxIsmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShoeboxIsmError::InvalidRoomDimension { axis_zh, value_m } => write!(
                f,
                "房间{axis_zh}尺寸无效（{value_m} 米），必须在 {MIN_ROOM_DIMENSION_M} 至 {MAX_ROOM_DIMENSION_M} 米之间的有限数值范围内"
            ),
            ShoeboxIsmError::PointOutOfBounds {
                role_zh,
                axis_zh,
                coord_m,
                limit_m,
            } => write!(
                f,
                "{role_zh}的{axis_zh}坐标越界（{coord_m} 米），必须严格位于房间边界 ({MIN_WALL_MARGIN_M}, {limit_m}) 内"
            ),
            ShoeboxIsmError::SourceListenerTooClose {
                distance_m,
                min_distance_m,
            } => write!(
                f,
                "声源与听者距离过近（{distance_m} 米），不得小于 {min_distance_m} 米"
            ),
            ShoeboxIsmError::InvalidWallAbsorption { wall, alpha } => write!(
                f,
                "{}的吸声系数无效（{alpha}），必须为 0.0 到 1.0 之间的有限数值",
                wall.label_zh()
            ),
            ShoeboxIsmError::InvalidMaxOrder { order } => write!(
                f,
                "最大反射阶数无效（{order}），仅支持 {MIN_REFLECTION_ORDER} 至 {MAX_REFLECTION_ORDER} 阶"
            ),
            ShoeboxIsmError::InvalidMaxDelayMs { max_delay_ms } => write!(
                f,
                "最大时延窗口无效（{max_delay_ms} 毫秒），必须大于 0.0 且不超过 {MAX_DELAY_WINDOW_MS} 毫秒"
            ),
            ShoeboxIsmError::InvalidSampleRateHz { sample_rate_hz } => write!(
                f,
                "采样率无效（{sample_rate_hz} 赫兹），必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} 赫兹范围内"
            ),
            ShoeboxIsmError::InvalidSpeedOfSound { speed_of_sound_mps } => write!(
                f,
                "声速无效（{speed_of_sound_mps} 米/秒），必须在 {MIN_SPEED_OF_SOUND_MPS} 至 {MAX_SPEED_OF_SOUND_MPS} 米/秒范围内"
            ),
            ShoeboxIsmError::InvalidReferenceDistance {
                reference_distance_m,
            } => write!(
                f,
                "参考距离无效（{reference_distance_m} 米），必须为正有限数值"
            ),
            ShoeboxIsmError::InvalidAirAbsorption {
                air_absorption_neper_per_m,
            } => write!(
                f,
                "空气吸收衰减系数无效（{air_absorption_neper_per_m} 奈培/米），必须为非负有限数值"
            ),
            ShoeboxIsmError::DirectSoundExceedsWindow {
                direct_delay_ms,
                max_delay_ms,
            } => write!(
                f,
                "直达声传播时延（{direct_delay_ms:.3} 毫秒）超出最大时延窗口（{max_delay_ms:.3} 毫秒）"
            ),
        }
    }
}

impl Error for ShoeboxIsmError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Point3 {
    #[must_use]
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    #[must_use]
    pub fn distance_to(self, other: Point3) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Direction3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Direction3 {
    #[must_use]
    pub fn norm(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrivalDirection {
    pub unit_vector: Direction3,
    pub azimuth_rad: f64,
    pub elevation_rad: f64,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomDimensions {
    pub length_x_m: f64,
    pub width_y_m: f64,
    pub height_z_m: f64,
}

impl RoomDimensions {
    pub fn new(length_x_m: f64, width_y_m: f64, height_z_m: f64) -> Result<Self, ShoeboxIsmError> {
        let dims = Self {
            length_x_m,
            width_y_m,
            height_z_m,
        };
        dims.validate()?;
        Ok(dims)
    }

    pub fn validate(&self) -> Result<(), ShoeboxIsmError> {
        validate_dimension("长度（X 轴）", self.length_x_m)?;
        validate_dimension("宽度（Y 轴）", self.width_y_m)?;
        validate_dimension("高度（Z 轴）", self.height_z_m)?;
        Ok(())
    }

    #[must_use]
    pub fn volume_m3(&self) -> f64 {
        self.length_x_m * self.width_y_m * self.height_z_m
    }

    #[must_use]
    pub fn surface_area_m2(&self) -> f64 {
        2.0 * (self.length_x_m * self.width_y_m
            + self.length_x_m * self.height_z_m
            + self.width_y_m * self.height_z_m)
    }

    #[must_use]
    pub fn mean_free_path_m(&self) -> f64 {
        4.0 * self.volume_m3() / self.surface_area_m2()
    }

    #[must_use]
    pub fn wall_area_m2(&self, face: WallFace) -> f64 {
        match face {
            WallFace::WestXMin | WallFace::EastXMax => self.width_y_m * self.height_z_m,
            WallFace::SouthYMin | WallFace::NorthYMax => self.length_x_m * self.height_z_m,
            WallFace::FloorZMin | WallFace::CeilingZMax => self.length_x_m * self.width_y_m,
        }
    }

    #[must_use]
    pub fn contains_point(&self, point: Point3) -> bool {
        validate_point_in_room("采样点", point, self).is_ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallAbsorption {
    pub west_x_min: f64,
    pub east_x_max: f64,
    pub south_y_min: f64,
    pub north_y_max: f64,
    pub floor_z_min: f64,
    pub ceiling_z_max: f64,
}

impl WallAbsorption {
    pub fn uniform(alpha: f64) -> Result<Self, ShoeboxIsmError> {
        Self::new(alpha, alpha, alpha, alpha, alpha, alpha)
    }

    pub fn new(
        west_x_min: f64,
        east_x_max: f64,
        south_y_min: f64,
        north_y_max: f64,
        floor_z_min: f64,
        ceiling_z_max: f64,
    ) -> Result<Self, ShoeboxIsmError> {
        let absorption = Self {
            west_x_min,
            east_x_max,
            south_y_min,
            north_y_max,
            floor_z_min,
            ceiling_z_max,
        };
        absorption.validate()?;
        Ok(absorption)
    }

    pub fn validate(&self) -> Result<(), ShoeboxIsmError> {
        for face in WallFace::all() {
            let alpha = self.alpha(face);
            if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
                return Err(ShoeboxIsmError::InvalidWallAbsorption { wall: face, alpha });
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn alpha(&self, face: WallFace) -> f64 {
        match face {
            WallFace::WestXMin => self.west_x_min,
            WallFace::EastXMax => self.east_x_max,
            WallFace::SouthYMin => self.south_y_min,
            WallFace::NorthYMax => self.north_y_max,
            WallFace::FloorZMin => self.floor_z_min,
            WallFace::CeilingZMax => self.ceiling_z_max,
        }
    }

    #[must_use]
    pub fn reflection_gain(&self, face: WallFace) -> f64 {
        (1.0 - self.alpha(face)).max(0.0).sqrt()
    }

    #[must_use]
    pub fn reflection_gains(&self) -> BTreeMap<WallFace, f64> {
        let mut map = BTreeMap::new();
        for face in WallFace::all() {
            map.insert(face, self.reflection_gain(face));
        }
        map
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ImageIndex {
    pub kx: i32,
    pub ky: i32,
    pub kz: i32,
}

impl ImageIndex {
    #[must_use]
    pub fn new(kx: i32, ky: i32, kz: i32) -> Self {
        Self { kx, ky, kz }
    }

    #[must_use]
    pub fn order(self) -> u8 {
        let sum = self.kx.unsigned_abs() + self.ky.unsigned_abs() + self.kz.unsigned_abs();
        match u8::try_from(sum) {
            Ok(v) => v,
            Err(_) => u8::MAX,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShoeboxIsmConfig {
    pub room: RoomDimensions,
    pub absorption: WallAbsorption,
    pub source: Point3,
    pub listener: Point3,
    pub max_order: u8,
    pub max_delay_ms: f64,
    pub sample_rate_hz: u32,
    pub speed_of_sound_mps: f64,
    pub reference_distance_m: f64,
    pub air_absorption_neper_per_m: f64,
}

impl ShoeboxIsmConfig {
    #[must_use]
    pub fn standard(
        room: RoomDimensions,
        absorption: WallAbsorption,
        source: Point3,
        listener: Point3,
        max_order: u8,
        max_delay_ms: f64,
        sample_rate_hz: u32,
    ) -> Self {
        Self {
            room,
            absorption,
            source,
            listener,
            max_order,
            max_delay_ms,
            sample_rate_hz,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            reference_distance_m: DEFAULT_REFERENCE_DISTANCE_M,
            air_absorption_neper_per_m: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), ShoeboxIsmError> {
        self.room.validate()?;
        self.absorption.validate()?;
        validate_point_in_room("声源", self.source, &self.room)?;
        validate_point_in_room("听者", self.listener, &self.room)?;
        let direct_dist = self.source.distance_to(self.listener);
        if !direct_dist.is_finite() || direct_dist < MIN_SOURCE_LISTENER_DISTANCE_M {
            return Err(ShoeboxIsmError::SourceListenerTooClose {
                distance_m: direct_dist,
                min_distance_m: MIN_SOURCE_LISTENER_DISTANCE_M,
            });
        }
        if !(MIN_REFLECTION_ORDER..=MAX_REFLECTION_ORDER).contains(&self.max_order) {
            return Err(ShoeboxIsmError::InvalidMaxOrder {
                order: self.max_order,
            });
        }
        if !self.max_delay_ms.is_finite()
            || self.max_delay_ms <= 0.0
            || self.max_delay_ms > MAX_DELAY_WINDOW_MS
        {
            return Err(ShoeboxIsmError::InvalidMaxDelayMs {
                max_delay_ms: self.max_delay_ms,
            });
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(ShoeboxIsmError::InvalidSampleRateHz {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        validate_speed_of_sound(self.speed_of_sound_mps)?;
        if !self.reference_distance_m.is_finite() || self.reference_distance_m <= 0.0 {
            return Err(ShoeboxIsmError::InvalidReferenceDistance {
                reference_distance_m: self.reference_distance_m,
            });
        }
        if !self.air_absorption_neper_per_m.is_finite() || self.air_absorption_neper_per_m < 0.0 {
            return Err(ShoeboxIsmError::InvalidAirAbsorption {
                air_absorption_neper_per_m: self.air_absorption_neper_per_m,
            });
        }
        let direct_delay_ms = (direct_dist / self.speed_of_sound_mps) * 1000.0;
        if direct_delay_ms > self.max_delay_ms {
            return Err(ShoeboxIsmError::DirectSoundExceedsWindow {
                direct_delay_ms,
                max_delay_ms: self.max_delay_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionPath {
    pub image_index: ImageIndex,
    pub order: u8,
    pub is_direct: bool,
    pub image_position: Point3,
    pub distance_m: f64,
    pub delay_ms: f64,
    pub relative_delay_ms: f64,
    pub delay_samples_fractional: f64,
    pub delay_samples: u64,
    pub wall_gain: f64,
    pub distance_attenuation: f64,
    pub air_attenuation: f64,
    pub gain: f64,
    pub doa: ArrivalDirection,
    pub wall_bounces: BTreeMap<WallFace, u8>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReverbTimeEstimate {
    pub volume_m3: f64,
    pub surface_area_m2: f64,
    pub mean_free_path_m: f64,
    pub total_absorption_sabins: f64,
    pub mean_absorption: f64,
    pub sabine_rt60_s: Option<f64>,
    pub eyring_rt60_s: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShoeboxIsmPlan {
    pub direct_path: ReflectionPath,
    pub paths: Vec<ReflectionPath>,
    pub total_enumerated_images: usize,
    pub pruned_by_delay_count: usize,
    pub order_counts: BTreeMap<u8, usize>,
    pub engaged_walls: BTreeSet<WallFace>,
    pub reverb_estimate: ReverbTimeEstimate,
}

impl ShoeboxIsmPlan {
    #[must_use]
    pub fn early_reflections(&self) -> Vec<&ReflectionPath> {
        self.paths.iter().filter(|p| !p.is_direct).collect()
    }

    #[must_use]
    pub fn paths_for_order(&self, order: u8) -> Vec<&ReflectionPath> {
        self.paths.iter().filter(|p| p.order == order).collect()
    }

    #[must_use]
    pub fn early_energy_ratio(&self) -> f64 {
        let direct_energy = self.direct_path.gain * self.direct_path.gain;
        if direct_energy <= 0.0 {
            return 0.0;
        }
        let early_energy: f64 = self
            .paths
            .iter()
            .filter(|p| !p.is_direct)
            .map(|p| p.gain * p.gain)
            .sum();
        early_energy / direct_energy
    }
}

pub fn estimate_rt60(
    room: &RoomDimensions,
    absorption: &WallAbsorption,
    speed_of_sound_mps: f64,
) -> Result<ReverbTimeEstimate, ShoeboxIsmError> {
    room.validate()?;
    absorption.validate()?;
    validate_speed_of_sound(speed_of_sound_mps)?;

    let volume_m3 = room.volume_m3();
    let surface_area_m2 = room.surface_area_m2();
    let mean_free_path_m = room.mean_free_path_m();

    let mut total_absorption_sabins = 0.0;
    for face in WallFace::all() {
        total_absorption_sabins += room.wall_area_m2(face) * absorption.alpha(face);
    }

    let mean_absorption = (total_absorption_sabins / surface_area_m2).clamp(0.0, 1.0);
    let constant_k = (24.0 * std::f64::consts::LN_10) / speed_of_sound_mps;

    let sabine_rt60_s = if total_absorption_sabins > 0.0 {
        Some(constant_k * volume_m3 / total_absorption_sabins)
    } else {
        None
    };

    let eyring_rt60_s = if mean_absorption <= 0.0 {
        None
    } else if mean_absorption >= 1.0 {
        Some(0.0)
    } else {
        let denom = -surface_area_m2 * (1.0 - mean_absorption).ln();
        if denom > 0.0 {
            Some(constant_k * volume_m3 / denom)
        } else {
            None
        }
    };

    Ok(ReverbTimeEstimate {
        volume_m3,
        surface_area_m2,
        mean_free_path_m,
        total_absorption_sabins,
        mean_absorption,
        sabine_rt60_s,
        eyring_rt60_s,
    })
}

pub fn compute_shoebox_ism(config: &ShoeboxIsmConfig) -> Result<ShoeboxIsmPlan, ShoeboxIsmError> {
    config.validate()?;

    let reverb_estimate =
        estimate_rt60(&config.room, &config.absorption, config.speed_of_sound_mps)?;

    let direct_distance_m = config.source.distance_to(config.listener);
    let direct_delay_ms = (direct_distance_m / config.speed_of_sound_mps) * 1000.0;

    let max_n = i32::from(config.max_order);
    let mut paths = Vec::new();
    let mut total_enumerated_images: usize = 0;
    let mut pruned_by_delay_count: usize = 0;
    let mut order_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut engaged_walls: BTreeSet<WallFace> = BTreeSet::new();

    for kx in -max_n..=max_n {
        let rem_y = max_n - kx.abs();
        for ky in -rem_y..=rem_y {
            let rem_z = rem_y - ky.abs();
            for kz in -rem_z..=rem_z {
                total_enumerated_images += 1;
                let idx = ImageIndex::new(kx, ky, kz);
                let path = build_reflection_path(config, idx, direct_delay_ms);
                if path.delay_ms <= config.max_delay_ms {
                    *order_counts.entry(path.order).or_insert(0) += 1;
                    for &face in path.wall_bounces.keys() {
                        engaged_walls.insert(face);
                    }
                    paths.push(path);
                } else {
                    pruned_by_delay_count += 1;
                }
            }
        }
    }

    paths.sort_by(compare_reflection_paths);

    let direct_path = paths.iter().find(|p| p.is_direct).cloned().ok_or(
        ShoeboxIsmError::DirectSoundExceedsWindow {
            direct_delay_ms,
            max_delay_ms: config.max_delay_ms,
        },
    )?;

    Ok(ShoeboxIsmPlan {
        direct_path,
        paths,
        total_enumerated_images,
        pruned_by_delay_count,
        order_counts,
        engaged_walls,
        reverb_estimate,
    })
}

fn validate_dimension(axis_zh: &'static str, value_m: f64) -> Result<(), ShoeboxIsmError> {
    if !value_m.is_finite() || !(MIN_ROOM_DIMENSION_M..=MAX_ROOM_DIMENSION_M).contains(&value_m) {
        return Err(ShoeboxIsmError::InvalidRoomDimension { axis_zh, value_m });
    }
    Ok(())
}

fn validate_speed_of_sound(speed_of_sound_mps: f64) -> Result<(), ShoeboxIsmError> {
    if !speed_of_sound_mps.is_finite()
        || !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&speed_of_sound_mps)
    {
        return Err(ShoeboxIsmError::InvalidSpeedOfSound { speed_of_sound_mps });
    }
    Ok(())
}

fn validate_point_in_room(
    role_zh: &'static str,
    point: Point3,
    room: &RoomDimensions,
) -> Result<(), ShoeboxIsmError> {
    validate_axis_coord(role_zh, "X", point.x, room.length_x_m)?;
    validate_axis_coord(role_zh, "Y", point.y, room.width_y_m)?;
    validate_axis_coord(role_zh, "Z", point.z, room.height_z_m)?;
    Ok(())
}

fn validate_axis_coord(
    role_zh: &'static str,
    axis_zh: &'static str,
    coord_m: f64,
    limit_m: f64,
) -> Result<(), ShoeboxIsmError> {
    let upper = limit_m - MIN_WALL_MARGIN_M;
    if !coord_m.is_finite() || coord_m < MIN_WALL_MARGIN_M || coord_m > upper {
        return Err(ShoeboxIsmError::PointOutOfBounds {
            role_zh,
            axis_zh,
            coord_m,
            limit_m,
        });
    }
    Ok(())
}

fn mirror_axis_1d(source_coord: f64, room_len: f64, k: i32) -> (f64, u8, u8) {
    let abs_k = k.unsigned_abs();
    if k % 2 == 0 {
        let half = match u8::try_from(abs_k / 2) {
            Ok(v) => v,
            Err(_) => u8::MAX,
        };
        let pos = f64::from(k) * room_len + source_coord;
        (pos, half, half)
    } else if k > 0 {
        let max_bounces = match u8::try_from((abs_k + 1) / 2) {
            Ok(v) => v,
            Err(_) => u8::MAX,
        };
        let min_bounces = match u8::try_from((abs_k - 1) / 2) {
            Ok(v) => v,
            Err(_) => u8::MAX,
        };
        let pos = f64::from(k + 1) * room_len - source_coord;
        (pos, min_bounces, max_bounces)
    } else {
        let min_bounces = match u8::try_from((abs_k + 1) / 2) {
            Ok(v) => v,
            Err(_) => u8::MAX,
        };
        let max_bounces = match u8::try_from((abs_k - 1) / 2) {
            Ok(v) => v,
            Err(_) => u8::MAX,
        };
        let pos = f64::from(k + 1) * room_len - source_coord;
        (pos, min_bounces, max_bounces)
    }
}

fn compute_doa(from_listener: Point3, to_image: Point3, distance_m: f64) -> ArrivalDirection {
    let dx = to_image.x - from_listener.x;
    let dy = to_image.y - from_listener.y;
    let dz = to_image.z - from_listener.z;
    let inv_d = 1.0 / distance_m;
    let unit_vector = Direction3 {
        x: dx * inv_d,
        y: dy * inv_d,
        z: dz * inv_d,
    };
    let azimuth_rad = dy.atan2(dx);
    let horizontal = dx.hypot(dy);
    let elevation_rad = dz.atan2(horizontal);
    ArrivalDirection {
        unit_vector,
        azimuth_rad,
        elevation_rad,
        azimuth_deg: azimuth_rad.to_degrees(),
        elevation_deg: elevation_rad.to_degrees(),
    }
}

fn build_reflection_path(
    config: &ShoeboxIsmConfig,
    image_index: ImageIndex,
    direct_delay_ms: f64,
) -> ReflectionPath {
    let (ix, nx_min, nx_max) =
        mirror_axis_1d(config.source.x, config.room.length_x_m, image_index.kx);
    let (iy, ny_min, ny_max) =
        mirror_axis_1d(config.source.y, config.room.width_y_m, image_index.ky);
    let (iz, nz_min, nz_max) =
        mirror_axis_1d(config.source.z, config.room.height_z_m, image_index.kz);

    let image_position = Point3::new(ix, iy, iz);
    let distance_m = image_position.distance_to(config.listener);
    let delay_s = distance_m / config.speed_of_sound_mps;
    let delay_ms = delay_s * 1000.0;
    let relative_delay_ms = (delay_ms - direct_delay_ms).max(0.0);
    let delay_samples_fractional = delay_s * f64::from(config.sample_rate_hz);
    let delay_samples = delay_samples_fractional.round().max(0.0) as u64;

    let mut wall_bounces = BTreeMap::new();
    let counts = [
        (WallFace::WestXMin, nx_min),
        (WallFace::EastXMax, nx_max),
        (WallFace::SouthYMin, ny_min),
        (WallFace::NorthYMax, ny_max),
        (WallFace::FloorZMin, nz_min),
        (WallFace::CeilingZMax, nz_max),
    ];

    let mut wall_gain = 1.0;
    for (face, count) in counts {
        if count > 0 {
            wall_bounces.insert(face, count);
            wall_gain *= config
                .absorption
                .reflection_gain(face)
                .powi(i32::from(count));
        }
    }

    let distance_attenuation = config.reference_distance_m / distance_m;
    let air_attenuation = (-config.air_absorption_neper_per_m * distance_m).exp();
    let gain = wall_gain * distance_attenuation * air_attenuation;
    let doa = compute_doa(config.listener, image_position, distance_m);
    let order = image_index.order();

    ReflectionPath {
        image_index,
        order,
        is_direct: order == 0,
        image_position,
        distance_m,
        delay_ms,
        relative_delay_ms,
        delay_samples_fractional,
        delay_samples,
        wall_gain,
        distance_attenuation,
        air_attenuation,
        gain,
        doa,
        wall_bounces,
    }
}

fn compare_reflection_paths(a: &ReflectionPath, b: &ReflectionPath) -> Ordering {
    a.delay_ms
        .total_cmp(&b.delay_ms)
        .then_with(|| a.order.cmp(&b.order))
        .then_with(|| a.image_index.cmp(&b.image_index))
}

#[cfg(test)]
mod tests;
