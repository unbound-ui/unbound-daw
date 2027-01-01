use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_ROOM_SIDE_M: f64 = 0.5;
const MAX_ROOM_SIDE_M: f64 = 200.0;
const MIN_SOURCE_LISTENER_DIST_M: f64 = 0.05;
const MIN_TEMPERATURE_C: f64 = -40.0;
const MAX_TEMPERATURE_C: f64 = 80.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768000.0;
const MAX_SUPPORTED_ORDER: u8 = 6;
const MAX_MERGE_THRESHOLD_MS: f64 = 50.0;
const MAX_EARLY_DELAY_LIMIT_MS: f64 = 500.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WallFace {
    WestNegX,
    EastPosX,
    SouthNegY,
    NorthPosY,
    FloorNegZ,
    CeilingPosZ,
}

impl WallFace {
    pub fn code(self) -> u8 {
        match self {
            Self::WestNegX => 0,
            Self::EastPosX => 1,
            Self::SouthNegY => 2,
            Self::NorthPosY => 3,
            Self::FloorNegZ => 4,
            Self::CeilingPosZ => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WestNegX => "左墙(-X)",
            Self::EastPosX => "右墙(+X)",
            Self::SouthNegY => "前墙(-Y)",
            Self::NorthPosY => "后墙(+Y)",
            Self::FloorNegZ => "地面(-Z)",
            Self::CeilingPosZ => "顶棚(+Z)",
        }
    }

    pub fn all() -> [WallFace; 6] {
        [
            Self::WestNegX,
            Self::EastPosX,
            Self::SouthNegY,
            Self::NorthPosY,
            Self::FloorNegZ,
            Self::CeilingPosZ,
        ]
    }
}

impl fmt::Display for WallFace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImageSourceRoomError {
    InvalidRoomDimension {
        axis: &'static str,
        value_m: f64,
    },
    InvalidWallMargin {
        margin_m: f64,
        max_allowed_m: f64,
    },
    PointOutsideRoom {
        role: &'static str,
        axis: &'static str,
        coord_m: f64,
        min_m: f64,
        max_m: f64,
    },
    SourceListenerCoincident {
        distance_m: f64,
        min_distance_m: f64,
    },
    InvalidTemperature {
        temperature_c: f64,
    },
    InvalidHumidity {
        relative_humidity_pct: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidMaxOrder {
        max_order: u8,
        limit: u8,
    },
    InvalidAbsorptionCoefficient {
        wall: WallFace,
        band: &'static str,
        value: f64,
    },
    InvalidAirAbsorption {
        band: &'static str,
        db_per_m: f64,
    },
    InvalidMergeThreshold {
        merge_threshold_ms: f64,
    },
    InvalidMaxEarlyDelay {
        max_early_delay_ms: f64,
    },
    InvalidMinGainLinear {
        min_gain_linear: f64,
    },
}

impl fmt::Display for ImageSourceRoomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRoomDimension { axis, value_m } => write!(
                f,
                "房间尺寸非法：{} 轴长度为 {:.4} 米，必须为有限数值且位于 [{:.1}, {:.1}] 米内",
                axis, value_m, MIN_ROOM_SIDE_M, MAX_ROOM_SIDE_M
            ),
            Self::InvalidWallMargin {
                margin_m,
                max_allowed_m,
            } => write!(
                f,
                "最小墙距安全边距非法：{:.4} 米，必须为非负有限数值且严格小于最小边长一半 {:.4} 米",
                margin_m, max_allowed_m
            ),
            Self::PointOutsideRoom {
                role,
                axis,
                coord_m,
                min_m,
                max_m,
            } => write!(
                f,
                "坐标超出房间安全边界：{}在 {} 轴位置 {:.4} 米不在允许区间 [{:.4}, {:.4}] 米内",
                role, axis, coord_m, min_m, max_m
            ),
            Self::SourceListenerCoincident {
                distance_m,
                min_distance_m,
            } => write!(
                f,
                "声源与听者距离过近：当前距离 {:.6} 米，必须大于最小允许间距 {:.4} 米",
                distance_m, min_distance_m
            ),
            Self::InvalidTemperature { temperature_c } => write!(
                f,
                "空气温度非法：{:.2} 摄氏度，必须为有限数值且位于 [{:.1}, {:.1}] 摄氏度内",
                temperature_c, MIN_TEMPERATURE_C, MAX_TEMPERATURE_C
            ),
            Self::InvalidHumidity {
                relative_humidity_pct,
            } => write!(
                f,
                "相对湿度非法：{:.2}%，必须为有限数值且位于 [0.0, 100.0]% 内",
                relative_humidity_pct
            ),
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率非法：{:.2} 赫兹，必须为有限正数且位于 [{:.1}, {:.1}] 赫兹内",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidMaxOrder { max_order, limit } => write!(
                f,
                "最大反射阶数非法：请求 {} 阶，允许范围为 1 至 {} 阶",
                max_order, limit
            ),
            Self::InvalidAbsorptionCoefficient { wall, band, value } => write!(
                f,
                "墙体吸声系数非法：{} 的{}吸声系数 {:.4} 必须为有限数值且位于 [0.0, 1.0] 内",
                wall.label_zh(),
                band,
                value
            ),
            Self::InvalidAirAbsorption { band, db_per_m } => write!(
                f,
                "空气吸收衰减系数非法：{}衰减系数 {:.6} 分贝每米必须为非负有限数值且不超过 5.0",
                band, db_per_m
            ),
            Self::InvalidMergeThreshold { merge_threshold_ms } => write!(
                f,
                "同延迟合并阈值非法：{:.4} 毫秒，必须为非负有限数值且不超过 {:.1} 毫秒",
                merge_threshold_ms, MAX_MERGE_THRESHOLD_MS
            ),
            Self::InvalidMaxEarlyDelay { max_early_delay_ms } => write!(
                f,
                "早期反射截断延迟非法：{:.4} 毫秒，必须为正有限数值且不超过 {:.1} 毫秒",
                max_early_delay_ms, MAX_EARLY_DELAY_LIMIT_MS
            ),
            Self::InvalidMinGainLinear { min_gain_linear } => write!(
                f,
                "最小线性增益阈值非法：{:.6}，必须为非负有限数值且严格小于 1.0",
                min_gain_linear
            ),
        }
    }
}

impl Error for ImageSourceRoomError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3Meters {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

impl Vec3Meters {
    pub fn new(x_m: f64, y_m: f64, z_m: f64) -> Self {
        Self { x_m, y_m, z_m }
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = self.x_m - other.x_m;
        let dy = self.y_m - other.y_m;
        let dz = self.z_m - other.z_m;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomDimensionsMeters {
    pub length_x_m: f64,
    pub width_y_m: f64,
    pub height_z_m: f64,
}

impl RoomDimensionsMeters {
    pub fn new(length_x_m: f64, width_y_m: f64, height_z_m: f64) -> Self {
        Self {
            length_x_m,
            width_y_m,
            height_z_m,
        }
    }

    pub fn volume_m3(self) -> f64 {
        self.length_x_m * self.width_y_m * self.height_z_m
    }

    pub fn surface_area_m2(self) -> f64 {
        2.0 * (self.length_x_m * self.width_y_m
            + self.length_x_m * self.height_z_m
            + self.width_y_m * self.height_z_m)
    }

    pub fn mean_free_path_m(self) -> f64 {
        4.0 * self.volume_m3() / self.surface_area_m2()
    }

    pub fn face_area_m2(self, face: WallFace) -> f64 {
        match face {
            WallFace::WestNegX | WallFace::EastPosX => self.width_y_m * self.height_z_m,
            WallFace::SouthNegY | WallFace::NorthPosY => self.length_x_m * self.height_z_m,
            WallFace::FloorNegZ | WallFace::CeilingPosZ => self.length_x_m * self.width_y_m,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandTriple {
    pub low_250hz: f64,
    pub mid_1000hz: f64,
    pub high_4000hz: f64,
}

impl BandTriple {
    pub fn new(low_250hz: f64, mid_1000hz: f64, high_4000hz: f64) -> Self {
        Self {
            low_250hz,
            mid_1000hz,
            high_4000hz,
        }
    }

    pub fn uniform(value: f64) -> Self {
        Self {
            low_250hz: value,
            mid_1000hz: value,
            high_4000hz: value,
        }
    }

    pub fn broadband_rms(self) -> f64 {
        ((self.low_250hz * self.low_250hz
            + self.mid_1000hz * self.mid_1000hz
            + self.high_4000hz * self.high_4000hz)
            / 3.0)
            .sqrt()
    }

    pub fn reflection_pressure_gain(self) -> Self {
        Self {
            low_250hz: (1.0 - self.low_250hz).max(0.0).sqrt(),
            mid_1000hz: (1.0 - self.mid_1000hz).max(0.0).sqrt(),
            high_4000hz: (1.0 - self.high_4000hz).max(0.0).sqrt(),
        }
    }

    pub fn mul_componentwise(self, other: Self) -> Self {
        Self {
            low_250hz: self.low_250hz * other.low_250hz,
            mid_1000hz: self.mid_1000hz * other.mid_1000hz,
            high_4000hz: self.high_4000hz * other.high_4000hz,
        }
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            low_250hz: self.low_250hz * factor,
            mid_1000hz: self.mid_1000hz * factor,
            high_4000hz: self.high_4000hz * factor,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomWallAbsorptionSpec {
    pub west_neg_x: BandTriple,
    pub east_pos_x: BandTriple,
    pub south_neg_y: BandTriple,
    pub north_pos_y: BandTriple,
    pub floor_neg_z: BandTriple,
    pub ceiling_pos_z: BandTriple,
}

impl RoomWallAbsorptionSpec {
    pub fn uniform(absorption: BandTriple) -> Self {
        Self {
            west_neg_x: absorption,
            east_pos_x: absorption,
            south_neg_y: absorption,
            north_pos_y: absorption,
            floor_neg_z: absorption,
            ceiling_pos_z: absorption,
        }
    }

    pub fn studio_default() -> Self {
        Self {
            west_neg_x: BandTriple::new(0.18, 0.34, 0.48),
            east_pos_x: BandTriple::new(0.18, 0.34, 0.48),
            south_neg_y: BandTriple::new(0.22, 0.42, 0.56),
            north_pos_y: BandTriple::new(0.26, 0.48, 0.62),
            floor_neg_z: BandTriple::new(0.10, 0.20, 0.32),
            ceiling_pos_z: BandTriple::new(0.24, 0.52, 0.68),
        }
    }

    pub fn for_face(self, face: WallFace) -> BandTriple {
        match face {
            WallFace::WestNegX => self.west_neg_x,
            WallFace::EastPosX => self.east_pos_x,
            WallFace::SouthNegY => self.south_neg_y,
            WallFace::NorthPosY => self.north_pos_y,
            WallFace::FloorNegZ => self.floor_neg_z,
            WallFace::CeilingPosZ => self.ceiling_pos_z,
        }
    }

    pub fn area_weighted_average(self, dims: RoomDimensionsMeters) -> BandTriple {
        let total_area = dims.surface_area_m2();
        let mut low = 0.0;
        let mut mid = 0.0;
        let mut high = 0.0;
        for face in WallFace::all() {
            let area = dims.face_area_m2(face);
            let abs = self.for_face(face);
            low += area * abs.low_250hz;
            mid += area * abs.mid_1000hz;
            high += area * abs.high_4000hz;
        }
        BandTriple::new(low / total_area, mid / total_area, high / total_area)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirMediumSpec {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub override_absorption_db_per_m: Option<BandTriple>,
}

impl AirMediumSpec {
    pub fn standard_room() -> Self {
        Self {
            temperature_c: 20.0,
            relative_humidity_pct: 50.0,
            override_absorption_db_per_m: None,
        }
    }

    pub fn speed_of_sound_mps(self) -> f64 {
        331.3 * (1.0 + self.temperature_c / 273.15).sqrt()
    }

    pub fn effective_absorption_db_per_m(self) -> BandTriple {
        if let Some(custom) = self.override_absorption_db_per_m {
            return custom;
        }
        let rh = self.relative_humidity_pct.clamp(5.0, 100.0);
        let temp_factor = (1.0 + 0.008 * (20.0 - self.temperature_c)).clamp(0.65, 1.45);
        let humidity_high_factor = (50.0 / rh).powf(0.45).clamp(0.65, 2.2);
        let humidity_mid_factor = (50.0 / rh).powf(0.25).clamp(0.80, 1.6);
        let low = 0.0012 * temp_factor;
        let mid = 0.0046 * temp_factor * humidity_mid_factor;
        let high = 0.0285 * temp_factor * humidity_high_factor;
        BandTriple::new(low, mid, high)
    }

    pub fn attenuation_for_distance(self, distance_m: f64) -> BandTriple {
        let db_per_m = self.effective_absorption_db_per_m();
        BandTriple::new(
            10.0_f64.powf(-(db_per_m.low_250hz * distance_m) / 20.0),
            10.0_f64.powf(-(db_per_m.mid_1000hz * distance_m) / 20.0),
            10.0_f64.powf(-(db_per_m.high_4000hz * distance_m) / 20.0),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageSourceRoomConfig {
    pub dimensions: RoomDimensionsMeters,
    pub source_m: Vec3Meters,
    pub listener_m: Vec3Meters,
    pub min_wall_margin_m: f64,
    pub air: AirMediumSpec,
    pub sample_rate_hz: f64,
    pub max_order: u8,
    pub walls: RoomWallAbsorptionSpec,
    pub merge_threshold_ms: f64,
    pub max_early_delay_ms: f64,
    pub min_gain_linear: f64,
}

impl ImageSourceRoomConfig {
    pub fn studio_control_room_preset() -> Self {
        Self {
            dimensions: RoomDimensionsMeters::new(6.0, 5.0, 3.0),
            source_m: Vec3Meters::new(2.4, 3.6, 1.3),
            listener_m: Vec3Meters::new(3.0, 1.8, 1.2),
            min_wall_margin_m: 0.25,
            air: AirMediumSpec::standard_room(),
            sample_rate_hz: 48000.0,
            max_order: 2,
            walls: RoomWallAbsorptionSpec::studio_default(),
            merge_threshold_ms: 0.25,
            max_early_delay_ms: 80.0,
            min_gain_linear: 0.001,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
        (self.nx.unsigned_abs() + self.ny.unsigned_abs() + self.nz.unsigned_abs()) as u8
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectSoundPath {
    pub distance_m: f64,
    pub delay_s: f64,
    pub delay_ms: f64,
    pub delay_samples: f64,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub air_attenuation: BandTriple,
    pub total_gain: BandTriple,
    pub broadband_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageReflectionTap {
    pub index: ImageSourceIndex,
    pub order: u8,
    pub image_position_m: Vec3Meters,
    pub distance_m: f64,
    pub delay_s: f64,
    pub delay_ms: f64,
    pub relative_delay_ms: f64,
    pub delay_samples: f64,
    pub relative_delay_samples: f64,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub wall_sequence: Vec<WallFace>,
    pub wall_reflection_gain: BandTriple,
    pub air_attenuation: BandTriple,
    pub geometric_spread_gain: f64,
    pub total_gain: BandTriple,
    pub broadband_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionCluster {
    pub cluster_index: usize,
    pub member_count: usize,
    pub min_order: u8,
    pub max_order: u8,
    pub earliest_delay_ms: f64,
    pub latest_delay_ms: f64,
    pub weighted_delay_ms: f64,
    pub weighted_relative_delay_ms: f64,
    pub weighted_delay_samples: f64,
    pub representative_azimuth_deg: f64,
    pub representative_elevation_deg: f64,
    pub combined_gain: BandTriple,
    pub combined_broadband_gain: f64,
    pub member_indices: Vec<ImageSourceIndex>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionRoomReport {
    pub speed_of_sound_mps: f64,
    pub room_volume_m3: f64,
    pub room_surface_area_m2: f64,
    pub mean_free_path_m: f64,
    pub average_absorption: BandTriple,
    pub effective_air_absorption_db_per_m: BandTriple,
    pub direct_path: DirectSoundPath,
    pub enumerated_image_count: usize,
    pub reflections: Vec<ImageReflectionTap>,
    pub clusters: Vec<ReflectionCluster>,
    pub itdg_ms: Option<f64>,
    pub itdg_samples: Option<f64>,
    pub order_counts: BTreeMap<u8, usize>,
    pub wall_hit_counts: BTreeMap<WallFace, usize>,
    pub active_walls: BTreeSet<WallFace>,
    pub fingerprint_fnv1a64: u64,
    pub diagnostic_summary_zh: String,
}

pub fn validate_room_config(config: &ImageSourceRoomConfig) -> Result<(), ImageSourceRoomError> {
    validate_dimension("X", config.dimensions.length_x_m)?;
    validate_dimension("Y", config.dimensions.width_y_m)?;
    validate_dimension("Z", config.dimensions.height_z_m)?;

    let min_side = config
        .dimensions
        .length_x_m
        .min(config.dimensions.width_y_m)
        .min(config.dimensions.height_z_m);
    let max_allowed_margin = 0.5 * min_side;
    if !config.min_wall_margin_m.is_finite()
        || config.min_wall_margin_m < 0.0
        || config.min_wall_margin_m >= max_allowed_margin
    {
        return Err(ImageSourceRoomError::InvalidWallMargin {
            margin_m: config.min_wall_margin_m,
            max_allowed_m: max_allowed_margin,
        });
    }

    validate_point_in_room(
        "声源",
        config.source_m,
        config.dimensions,
        config.min_wall_margin_m,
    )?;
    validate_point_in_room(
        "听者",
        config.listener_m,
        config.dimensions,
        config.min_wall_margin_m,
    )?;

    let direct_distance = config.source_m.distance_to(config.listener_m);
    if !direct_distance.is_finite() || direct_distance <= MIN_SOURCE_LISTENER_DIST_M {
        return Err(ImageSourceRoomError::SourceListenerCoincident {
            distance_m: direct_distance,
            min_distance_m: MIN_SOURCE_LISTENER_DIST_M,
        });
    }

    if !config.air.temperature_c.is_finite()
        || config.air.temperature_c < MIN_TEMPERATURE_C
        || config.air.temperature_c > MAX_TEMPERATURE_C
    {
        return Err(ImageSourceRoomError::InvalidTemperature {
            temperature_c: config.air.temperature_c,
        });
    }

    if !config.air.relative_humidity_pct.is_finite()
        || config.air.relative_humidity_pct < 0.0
        || config.air.relative_humidity_pct > 100.0
    {
        return Err(ImageSourceRoomError::InvalidHumidity {
            relative_humidity_pct: config.air.relative_humidity_pct,
        });
    }

    if let Some(custom_air) = config.air.override_absorption_db_per_m {
        validate_air_band("低频", custom_air.low_250hz)?;
        validate_air_band("中频", custom_air.mid_1000hz)?;
        validate_air_band("高频", custom_air.high_4000hz)?;
    }

    if !config.sample_rate_hz.is_finite()
        || config.sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(ImageSourceRoomError::InvalidSampleRate {
            sample_rate_hz: config.sample_rate_hz,
        });
    }

    if config.max_order == 0 || config.max_order > MAX_SUPPORTED_ORDER {
        return Err(ImageSourceRoomError::InvalidMaxOrder {
            max_order: config.max_order,
            limit: MAX_SUPPORTED_ORDER,
        });
    }

    for face in WallFace::all() {
        let abs = config.walls.for_face(face);
        validate_absorption(face, "低频", abs.low_250hz)?;
        validate_absorption(face, "中频", abs.mid_1000hz)?;
        validate_absorption(face, "高频", abs.high_4000hz)?;
    }

    if !config.merge_threshold_ms.is_finite()
        || config.merge_threshold_ms < 0.0
        || config.merge_threshold_ms > MAX_MERGE_THRESHOLD_MS
    {
        return Err(ImageSourceRoomError::InvalidMergeThreshold {
            merge_threshold_ms: config.merge_threshold_ms,
        });
    }

    if !config.max_early_delay_ms.is_finite()
        || config.max_early_delay_ms <= 0.0
        || config.max_early_delay_ms > MAX_EARLY_DELAY_LIMIT_MS
    {
        return Err(ImageSourceRoomError::InvalidMaxEarlyDelay {
            max_early_delay_ms: config.max_early_delay_ms,
        });
    }

    if !config.min_gain_linear.is_finite()
        || config.min_gain_linear < 0.0
        || config.min_gain_linear >= 1.0
    {
        return Err(ImageSourceRoomError::InvalidMinGainLinear {
            min_gain_linear: config.min_gain_linear,
        });
    }

    Ok(())
}

pub fn compute_image_source_position(
    dimensions: RoomDimensionsMeters,
    source_m: Vec3Meters,
    index: ImageSourceIndex,
) -> Vec3Meters {
    Vec3Meters::new(
        mirror_axis_coord(source_m.x_m, dimensions.length_x_m, index.nx),
        mirror_axis_coord(source_m.y_m, dimensions.width_y_m, index.ny),
        mirror_axis_coord(source_m.z_m, dimensions.height_z_m, index.nz),
    )
}

pub fn trace_wall_sequence(
    dimensions: RoomDimensionsMeters,
    listener_m: Vec3Meters,
    image_pos_m: Vec3Meters,
    index: ImageSourceIndex,
) -> Vec<WallFace> {
    let mut hits: Vec<(f64, u8, WallFace)> = Vec::with_capacity(usize::from(index.order()));
    collect_axis_hits(
        listener_m.x_m,
        image_pos_m.x_m,
        dimensions.length_x_m,
        index.nx,
        WallFace::WestNegX,
        WallFace::EastPosX,
        &mut hits,
    );
    collect_axis_hits(
        listener_m.y_m,
        image_pos_m.y_m,
        dimensions.width_y_m,
        index.ny,
        WallFace::SouthNegY,
        WallFace::NorthPosY,
        &mut hits,
    );
    collect_axis_hits(
        listener_m.z_m,
        image_pos_m.z_m,
        dimensions.height_z_m,
        index.nz,
        WallFace::FloorNegZ,
        WallFace::CeilingPosZ,
        &mut hits,
    );

    hits.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    hits.into_iter().map(|(_, _, face)| face).collect()
}

pub fn build_early_reflection_room_report(
    config: &ImageSourceRoomConfig,
) -> Result<EarlyReflectionRoomReport, ImageSourceRoomError> {
    validate_room_config(config)?;

    let speed_of_sound_mps = config.air.speed_of_sound_mps();
    let direct_distance_m = config.source_m.distance_to(config.listener_m);
    let direct_delay_s = direct_distance_m / speed_of_sound_mps;
    let direct_delay_ms = direct_delay_s * 1000.0;
    let direct_delay_samples = direct_delay_s * config.sample_rate_hz;
    let (direct_azimuth_deg, direct_elevation_deg) =
        arrival_angles_deg(config.listener_m, config.source_m);
    let direct_air = config.air.attenuation_for_distance(direct_distance_m);
    let direct_geo = geometric_spread_gain(direct_distance_m);
    let direct_total_gain = direct_air.scale(direct_geo);
    let direct_path = DirectSoundPath {
        distance_m: direct_distance_m,
        delay_s: direct_delay_s,
        delay_ms: direct_delay_ms,
        delay_samples: direct_delay_samples,
        azimuth_deg: direct_azimuth_deg,
        elevation_deg: direct_elevation_deg,
        air_attenuation: direct_air,
        total_gain: direct_total_gain,
        broadband_gain: direct_total_gain.broadband_rms(),
    };

    let max_n = i32::from(config.max_order);
    let mut enumerated_image_count = 0_usize;
    let mut reflections: Vec<ImageReflectionTap> = Vec::new();

    for nx in -max_n..=max_n {
        let rem_y = max_n - nx.abs();
        for ny in -rem_y..=rem_y {
            let rem_z = rem_y - ny.abs();
            for nz in -rem_z..=rem_z {
                if nx == 0 && ny == 0 && nz == 0 {
                    continue;
                }
                enumerated_image_count += 1;
                let index = ImageSourceIndex::new(nx, ny, nz);
                let order = index.order();
                let image_position_m =
                    compute_image_source_position(config.dimensions, config.source_m, index);
                let distance_m = image_position_m.distance_to(config.listener_m);
                let delay_s = distance_m / speed_of_sound_mps;
                let delay_ms = delay_s * 1000.0;
                let relative_delay_ms = (delay_ms - direct_delay_ms).max(0.0);
                if relative_delay_ms > config.max_early_delay_ms {
                    continue;
                }

                let wall_sequence = trace_wall_sequence(
                    config.dimensions,
                    config.listener_m,
                    image_position_m,
                    index,
                );
                let mut wall_reflection_gain = BandTriple::uniform(1.0);
                for face in &wall_sequence {
                    let face_gain = config.walls.for_face(*face).reflection_pressure_gain();
                    wall_reflection_gain = wall_reflection_gain.mul_componentwise(face_gain);
                }

                let air_attenuation = config.air.attenuation_for_distance(distance_m);
                let geo_gain = geometric_spread_gain(distance_m);
                let total_gain = wall_reflection_gain
                    .mul_componentwise(air_attenuation)
                    .scale(geo_gain);
                let broadband_gain = total_gain.broadband_rms();

                if broadband_gain < config.min_gain_linear {
                    continue;
                }

                let (azimuth_deg, elevation_deg) =
                    arrival_angles_deg(config.listener_m, image_position_m);
                let delay_samples = delay_s * config.sample_rate_hz;
                let relative_delay_samples = (delay_samples - direct_delay_samples).max(0.0);

                reflections.push(ImageReflectionTap {
                    index,
                    order,
                    image_position_m,
                    distance_m,
                    delay_s,
                    delay_ms,
                    relative_delay_ms,
                    delay_samples,
                    relative_delay_samples,
                    azimuth_deg,
                    elevation_deg,
                    wall_sequence,
                    wall_reflection_gain,
                    air_attenuation,
                    geometric_spread_gain: geo_gain,
                    total_gain,
                    broadband_gain,
                });
            }
        }
    }

    reflections.sort_by(|a, b| {
        a.delay_s
            .total_cmp(&b.delay_s)
            .then_with(|| a.order.cmp(&b.order))
            .then_with(|| a.index.cmp(&b.index))
    });

    let mut order_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut wall_hit_counts: BTreeMap<WallFace, usize> = BTreeMap::new();
    let mut active_walls: BTreeSet<WallFace> = BTreeSet::new();

    for tap in &reflections {
        *order_counts.entry(tap.order).or_insert(0) += 1;
        for face in &tap.wall_sequence {
            *wall_hit_counts.entry(*face).or_insert(0) += 1;
            active_walls.insert(*face);
        }
    }

    let itdg_ms = reflections.first().map(|tap| tap.relative_delay_ms);
    let itdg_samples = reflections.first().map(|tap| tap.relative_delay_samples);
    let clusters = merge_reflection_clusters(
        &reflections,
        direct_delay_ms,
        config.sample_rate_hz,
        config.merge_threshold_ms,
    );

    let room_volume_m3 = config.dimensions.volume_m3();
    let room_surface_area_m2 = config.dimensions.surface_area_m2();
    let mean_free_path_m = config.dimensions.mean_free_path_m();
    let average_absorption = config.walls.area_weighted_average(config.dimensions);
    let effective_air_absorption_db_per_m = config.air.effective_absorption_db_per_m();

    let fingerprint_fnv1a64 = compute_report_fingerprint(
        config,
        speed_of_sound_mps,
        &direct_path,
        &reflections,
        &clusters,
        itdg_ms,
    );

    let diagnostic_summary_zh = format_diagnostic_summary_zh(
        config,
        speed_of_sound_mps,
        room_volume_m3,
        &direct_path,
        enumerated_image_count,
        &reflections,
        &clusters,
        itdg_ms,
        itdg_samples,
        fingerprint_fnv1a64,
    );

    Ok(EarlyReflectionRoomReport {
        speed_of_sound_mps,
        room_volume_m3,
        room_surface_area_m2,
        mean_free_path_m,
        average_absorption,
        effective_air_absorption_db_per_m,
        direct_path,
        enumerated_image_count,
        reflections,
        clusters,
        itdg_ms,
        itdg_samples,
        order_counts,
        wall_hit_counts,
        active_walls,
        fingerprint_fnv1a64,
        diagnostic_summary_zh,
    })
}

fn validate_dimension(axis: &'static str, value_m: f64) -> Result<(), ImageSourceRoomError> {
    if !value_m.is_finite() || value_m < MIN_ROOM_SIDE_M || value_m > MAX_ROOM_SIDE_M {
        return Err(ImageSourceRoomError::InvalidRoomDimension { axis, value_m });
    }
    Ok(())
}

fn validate_point_in_room(
    role: &'static str,
    point: Vec3Meters,
    dims: RoomDimensionsMeters,
    margin: f64,
) -> Result<(), ImageSourceRoomError> {
    validate_axis_bound(role, "X", point.x_m, margin, dims.length_x_m - margin)?;
    validate_axis_bound(role, "Y", point.y_m, margin, dims.width_y_m - margin)?;
    validate_axis_bound(role, "Z", point.z_m, margin, dims.height_z_m - margin)?;
    Ok(())
}

fn validate_axis_bound(
    role: &'static str,
    axis: &'static str,
    coord_m: f64,
    min_m: f64,
    max_m: f64,
) -> Result<(), ImageSourceRoomError> {
    if !coord_m.is_finite() || coord_m < min_m || coord_m > max_m {
        return Err(ImageSourceRoomError::PointOutsideRoom {
            role,
            axis,
            coord_m,
            min_m,
            max_m,
        });
    }
    Ok(())
}

fn validate_absorption(
    wall: WallFace,
    band: &'static str,
    value: f64,
) -> Result<(), ImageSourceRoomError> {
    if !value.is_finite() || value < 0.0 || value > 1.0 {
        return Err(ImageSourceRoomError::InvalidAbsorptionCoefficient { wall, band, value });
    }
    Ok(())
}

fn validate_air_band(band: &'static str, db_per_m: f64) -> Result<(), ImageSourceRoomError> {
    if !db_per_m.is_finite() || db_per_m < 0.0 || db_per_m > 5.0 {
        return Err(ImageSourceRoomError::InvalidAirAbsorption { band, db_per_m });
    }
    Ok(())
}

fn mirror_axis_coord(source_coord: f64, room_length: f64, n: i32) -> f64 {
    if n.rem_euclid(2) == 0 {
        f64::from(n) * room_length + source_coord
    } else {
        f64::from(n + 1) * room_length - source_coord
    }
}

fn collect_axis_hits(
    listener_coord: f64,
    image_coord: f64,
    room_length: f64,
    n: i32,
    neg_face: WallFace,
    pos_face: WallFace,
    out: &mut Vec<(f64, u8, WallFace)>,
) {
    if n == 0 {
        return;
    }
    let delta = image_coord - listener_coord;
    if delta.abs() <= 1e-12 {
        return;
    }
    if n > 0 {
        for plane_idx in 1..=n {
            let plane_pos = f64::from(plane_idx) * room_length;
            let u = (plane_pos - listener_coord) / delta;
            let face = if plane_idx.rem_euclid(2) == 0 {
                neg_face
            } else {
                pos_face
            };
            out.push((u, face.code(), face));
        }
    } else {
        for plane_idx in (n + 1)..=0 {
            let plane_pos = f64::from(plane_idx) * room_length;
            let u = (plane_pos - listener_coord) / delta;
            let face = if plane_idx.rem_euclid(2) == 0 {
                neg_face
            } else {
                pos_face
            };
            out.push((u, face.code(), face));
        }
    }
}

fn arrival_angles_deg(listener: Vec3Meters, target: Vec3Meters) -> (f64, f64) {
    let dx = target.x_m - listener.x_m;
    let dy = target.y_m - listener.y_m;
    let dz = target.z_m - listener.z_m;
    let azimuth_deg = normalize_zero(dx.atan2(dy).to_degrees());
    let horiz = (dx * dx + dy * dy).sqrt();
    let elevation_deg = normalize_zero(dz.atan2(horiz).to_degrees());
    (azimuth_deg, elevation_deg)
}

fn geometric_spread_gain(distance_m: f64) -> f64 {
    1.0 / distance_m.max(MIN_SOURCE_LISTENER_DIST_M)
}

fn merge_reflection_clusters(
    reflections: &[ImageReflectionTap],
    direct_delay_ms: f64,
    sample_rate_hz: f64,
    merge_threshold_ms: f64,
) -> Vec<ReflectionCluster> {
    if reflections.is_empty() {
        return Vec::new();
    }

    let mut groups: Vec<Vec<&ImageReflectionTap>> = Vec::new();
    for tap in reflections {
        let can_merge = match groups.last().and_then(|group| group.first()) {
            Some(anchor) => (tap.delay_ms - anchor.delay_ms) <= merge_threshold_ms + 1e-12,
            None => false,
        };
        if can_merge {
            if let Some(last_group) = groups.last_mut() {
                last_group.push(tap);
            }
        } else {
            groups.push(vec![tap]);
        }
    }

    let mut clusters = Vec::with_capacity(groups.len());
    for (cluster_index, group) in groups.into_iter().enumerate() {
        let mut min_order = u8::MAX;
        let mut max_order = 0_u8;
        let mut earliest_delay_ms = f64::INFINITY;
        let mut latest_delay_ms = 0.0_f64;
        let mut weight_sum = 0.0_f64;
        let mut weighted_delay_acc = 0.0_f64;
        let mut energy_low = 0.0_f64;
        let mut energy_mid = 0.0_f64;
        let mut energy_high = 0.0_f64;
        let mut dir_x = 0.0_f64;
        let mut dir_y = 0.0_f64;
        let mut dir_z = 0.0_f64;
        let mut member_indices = Vec::with_capacity(group.len());

        for tap in &group {
            min_order = min_order.min(tap.order);
            max_order = max_order.max(tap.order);
            earliest_delay_ms = earliest_delay_ms.min(tap.delay_ms);
            latest_delay_ms = latest_delay_ms.max(tap.delay_ms);
            let weight = tap.broadband_gain * tap.broadband_gain;
            weight_sum += weight;
            weighted_delay_acc += weight * tap.delay_ms;
            energy_low += tap.total_gain.low_250hz * tap.total_gain.low_250hz;
            energy_mid += tap.total_gain.mid_1000hz * tap.total_gain.mid_1000hz;
            energy_high += tap.total_gain.high_4000hz * tap.total_gain.high_4000hz;

            let az = tap.azimuth_deg.to_radians();
            let el = tap.elevation_deg.to_radians();
            let cos_el = el.cos();
            dir_x += weight * cos_el * az.sin();
            dir_y += weight * cos_el * az.cos();
            dir_z += weight * el.sin();
            member_indices.push(tap.index);
        }

        let weighted_delay_ms = if weight_sum > 0.0 {
            weighted_delay_acc / weight_sum
        } else {
            earliest_delay_ms
        };
        let weighted_relative_delay_ms = (weighted_delay_ms - direct_delay_ms).max(0.0);
        let weighted_delay_samples = (weighted_delay_ms / 1000.0) * sample_rate_hz;

        let horiz = (dir_x * dir_x + dir_y * dir_y).sqrt();
        let (representative_azimuth_deg, representative_elevation_deg) =
            if horiz <= 1e-12 && dir_z.abs() <= 1e-12 {
                match group.first() {
                    Some(first) => (first.azimuth_deg, first.elevation_deg),
                    None => (0.0, 0.0),
                }
            } else {
                (
                    normalize_zero(dir_x.atan2(dir_y).to_degrees()),
                    normalize_zero(dir_z.atan2(horiz).to_degrees()),
                )
            };

        let combined_gain =
            BandTriple::new(energy_low.sqrt(), energy_mid.sqrt(), energy_high.sqrt());
        let combined_broadband_gain = combined_gain.broadband_rms();

        clusters.push(ReflectionCluster {
            cluster_index,
            member_count: group.len(),
            min_order,
            max_order,
            earliest_delay_ms,
            latest_delay_ms,
            weighted_delay_ms,
            weighted_relative_delay_ms,
            weighted_delay_samples,
            representative_azimuth_deg,
            representative_elevation_deg,
            combined_gain,
            combined_broadband_gain,
            member_indices,
        });
    }

    clusters
}

fn normalize_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn fnv1a_update_bytes(state: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *state ^= u64::from(*byte);
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_update_f64_quantized(state: &mut u64, value: f64, scale: f64) {
    let quantized = (normalize_zero(value) * scale).round() as i64;
    fnv1a_update_bytes(state, &quantized.to_le_bytes());
}

fn fnv1a_update_u64(state: &mut u64, value: u64) {
    fnv1a_update_bytes(state, &value.to_le_bytes());
}

fn fnv1a_update_i32(state: &mut u64, value: i32) {
    fnv1a_update_bytes(state, &value.to_le_bytes());
}

fn compute_report_fingerprint(
    config: &ImageSourceRoomConfig,
    speed_of_sound_mps: f64,
    direct: &DirectSoundPath,
    reflections: &[ImageReflectionTap],
    clusters: &[ReflectionCluster],
    itdg_ms: Option<f64>,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update_bytes(&mut hash, b"spatial-w78-ism-room-v1");
    fnv1a_update_f64_quantized(&mut hash, config.dimensions.length_x_m, 1e6);
    fnv1a_update_f64_quantized(&mut hash, config.dimensions.width_y_m, 1e6);
    fnv1a_update_f64_quantized(&mut hash, config.dimensions.height_z_m, 1e6);
    fnv1a_update_f64_quantized(&mut hash, config.source_m.x_m, 1e6);
    fnv1a_update_f64_quantized(&mut hash, config.source_m.y_m, 1e6);
    fnv1a_update_f64_quantized(&mut hash, config.source_m.z_m, 1e6);
    fnv1a_update_f64_quantized(&mut hash, config.listener_m.x_m, 1e6);
    fnv1a_update_f64_quantized(&mut hash, config.listener_m.y_m, 1e6);
    fnv1a_update_f64_quantized(&mut hash, config.listener_m.z_m, 1e6);
    fnv1a_update_f64_quantized(&mut hash, speed_of_sound_mps, 1e4);
    fnv1a_update_f64_quantized(&mut hash, config.sample_rate_hz, 1e2);
    fnv1a_update_u64(&mut hash, u64::from(config.max_order));
    fnv1a_update_f64_quantized(&mut hash, config.merge_threshold_ms, 1e4);
    fnv1a_update_f64_quantized(&mut hash, direct.distance_m, 1e6);
    fnv1a_update_f64_quantized(&mut hash, direct.delay_ms, 1e4);

    match itdg_ms {
        Some(gap) => {
            fnv1a_update_u64(&mut hash, 1);
            fnv1a_update_f64_quantized(&mut hash, gap, 1e4);
        }
        None => fnv1a_update_u64(&mut hash, 0),
    }

    fnv1a_update_u64(&mut hash, reflections.len() as u64);
    for tap in reflections {
        fnv1a_update_i32(&mut hash, tap.index.nx);
        fnv1a_update_i32(&mut hash, tap.index.ny);
        fnv1a_update_i32(&mut hash, tap.index.nz);
        fnv1a_update_f64_quantized(&mut hash, tap.delay_ms, 1e4);
        fnv1a_update_f64_quantized(&mut hash, tap.azimuth_deg, 1e3);
        fnv1a_update_f64_quantized(&mut hash, tap.elevation_deg, 1e3);
        fnv1a_update_f64_quantized(&mut hash, tap.total_gain.low_250hz, 1e6);
        fnv1a_update_f64_quantized(&mut hash, tap.total_gain.mid_1000hz, 1e6);
        fnv1a_update_f64_quantized(&mut hash, tap.total_gain.high_4000hz, 1e6);
        fnv1a_update_u64(&mut hash, tap.wall_sequence.len() as u64);
        for face in &tap.wall_sequence {
            fnv1a_update_bytes(&mut hash, &[face.code()]);
        }
    }

    fnv1a_update_u64(&mut hash, clusters.len() as u64);
    for cluster in clusters {
        fnv1a_update_u64(&mut hash, cluster.member_count as u64);
        fnv1a_update_f64_quantized(&mut hash, cluster.weighted_delay_ms, 1e4);
        fnv1a_update_f64_quantized(&mut hash, cluster.combined_broadband_gain, 1e6);
    }

    hash
}

#[allow(clippy::too_many_arguments)]
fn format_diagnostic_summary_zh(
    config: &ImageSourceRoomConfig,
    speed_of_sound_mps: f64,
    room_volume_m3: f64,
    direct: &DirectSoundPath,
    enumerated_image_count: usize,
    reflections: &[ImageReflectionTap],
    clusters: &[ReflectionCluster],
    itdg_ms: Option<f64>,
    itdg_samples: Option<f64>,
    fingerprint: u64,
) -> String {
    let itdg_text = match (itdg_ms, itdg_samples) {
        (Some(ms), Some(samples)) => format!("{:.3} 毫秒（{:.1} 采样点）", ms, samples),
        _ => "无有效早期反射".to_string(),
    };
    let first_wall_text = match reflections
        .first()
        .and_then(|tap| tap.wall_sequence.first())
    {
        Some(face) => face.label_zh(),
        None => "无",
    };

    format!(
        "三维镜像声源房间规范摘要：尺寸 {:.2}x{:.2}x{:.2} 米（容积 {:.2} 立方米），温度 {:.1} 摄氏度（声速 {:.2} 米每秒），采样率 {:.0} 赫兹；直达声距离 {:.3} 米（延迟 {:.3} 毫秒），最大阶数 {} 阶（枚举镜像 {} 个，保留有效反射 {} 条，合并后 {} 簇）；初始时间延迟间隙 {}，首反射墙面 {}；确定性指纹 0x{:016x}。",
        config.dimensions.length_x_m,
        config.dimensions.width_y_m,
        config.dimensions.height_z_m,
        room_volume_m3,
        config.air.temperature_c,
        speed_of_sound_mps,
        config.sample_rate_hz,
        direct.distance_m,
        direct.delay_ms,
        config.max_order,
        enumerated_image_count,
        reflections.len(),
        clusters.len(),
        itdg_text,
        first_wall_text,
        fingerprint
    )
}

#[cfg(test)]
mod tests;
