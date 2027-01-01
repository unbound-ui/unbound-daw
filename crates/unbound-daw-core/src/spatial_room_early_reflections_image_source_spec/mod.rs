use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{FRAC_PI_2, PI};
use std::fmt;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

pub fn min_room_dimension_m() -> f64 {
    1.0
}

pub fn max_room_dimension_m() -> f64 {
    100.0
}

pub fn min_wall_safety_margin_m() -> f64 {
    0.05
}

pub fn min_source_listener_distance_m() -> f64 {
    0.05
}

pub fn max_reflection_order_limit() -> u8 {
    8
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcousticSpecError {
    pub code: &'static str,
    pub message: String,
}

impl AcousticSpecError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for AcousticSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for AcousticSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point3D {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

impl Point3D {
    pub fn new(x_m: f64, y_m: f64, z_m: f64) -> Self {
        Self { x_m, y_m, z_m }
    }

    pub fn is_finite(&self) -> bool {
        self.x_m.is_finite() && self.y_m.is_finite() && self.z_m.is_finite()
    }

    pub fn euclidean_distance_to(&self, other: &Self) -> f64 {
        let dx = self.x_m - other.x_m;
        let dy = self.y_m - other.y_m;
        let dz = self.z_m - other.z_m;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    pub fn manhattan_distance_to(&self, other: &Self) -> f64 {
        (self.x_m - other.x_m).abs() + (self.y_m - other.y_m).abs() + (self.z_m - other.z_m).abs()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShoeboxRoomGeometry {
    pub length_x_m: f64,
    pub width_y_m: f64,
    pub height_z_m: f64,
    pub wall_safety_margin_m: f64,
}

impl ShoeboxRoomGeometry {
    pub fn new(
        length_x_m: f64,
        width_y_m: f64,
        height_z_m: f64,
        wall_safety_margin_m: f64,
    ) -> Result<Self, AcousticSpecError> {
        let geometry = Self {
            length_x_m,
            width_y_m,
            height_z_m,
            wall_safety_margin_m,
        };
        geometry.validate()?;
        Ok(geometry)
    }

    pub fn validate(&self) -> Result<(), AcousticSpecError> {
        validate_finite_range(
            self.length_x_m,
            min_room_dimension_m(),
            max_room_dimension_m(),
            "房间长度",
        )?;
        validate_finite_range(
            self.width_y_m,
            min_room_dimension_m(),
            max_room_dimension_m(),
            "房间宽度",
        )?;
        validate_finite_range(
            self.height_z_m,
            min_room_dimension_m(),
            max_room_dimension_m(),
            "房间高度",
        )?;
        if !self.wall_safety_margin_m.is_finite()
            || self.wall_safety_margin_m < min_wall_safety_margin_m()
        {
            return Err(AcousticSpecError::new(
                "E_MARGIN_INVALID",
                format!(
                    "墙体安全边距必须为有限数值且不小于 {:.2} 米",
                    min_wall_safety_margin_m()
                ),
            ));
        }
        let min_axis = self.length_x_m.min(self.width_y_m).min(self.height_z_m);
        if self.wall_safety_margin_m * 2.0 >= min_axis {
            return Err(AcousticSpecError::new(
                "E_MARGIN_EXCEEDS_ROOM",
                "墙体安全边距的两倍必须严格小于房间最短边尺寸",
            ));
        }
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

    pub fn validate_interior_point(
        &self,
        point: &Point3D,
        role_label: &str,
    ) -> Result<(), AcousticSpecError> {
        if !point.is_finite() {
            return Err(AcousticSpecError::new(
                "E_POINT_NON_FINITE",
                format!("{}坐标包含非有限数值", role_label),
            ));
        }
        let m = self.wall_safety_margin_m;
        if point.x_m < m || point.x_m > self.length_x_m - m {
            return Err(AcousticSpecError::new(
                "E_POINT_X_OUT_OF_BOUNDS",
                format!(
                    "{}的 X 坐标超出墙体安全边距允许范围 [{:.3}, {:.3}] 米",
                    role_label,
                    m,
                    self.length_x_m - m
                ),
            ));
        }
        if point.y_m < m || point.y_m > self.width_y_m - m {
            return Err(AcousticSpecError::new(
                "E_POINT_Y_OUT_OF_BOUNDS",
                format!(
                    "{}的 Y 坐标超出墙体安全边距允许范围 [{:.3}, {:.3}] 米",
                    role_label,
                    m,
                    self.width_y_m - m
                ),
            ));
        }
        if point.z_m < m || point.z_m > self.height_z_m - m {
            return Err(AcousticSpecError::new(
                "E_POINT_Z_OUT_OF_BOUNDS",
                format!(
                    "{}的 Z 坐标超出墙体安全边距允许范围 [{:.3}, {:.3}] 米",
                    role_label,
                    m,
                    self.height_z_m - m
                ),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AcousticBand {
    Low250Hz,
    Mid1000Hz,
    High4000Hz,
    Air8000Hz,
}

impl AcousticBand {
    pub fn all() -> [Self; 4] {
        [
            Self::Low250Hz,
            Self::Mid1000Hz,
            Self::High4000Hz,
            Self::Air8000Hz,
        ]
    }

    pub fn center_freq_hz(&self) -> f64 {
        match self {
            Self::Low250Hz => 250.0,
            Self::Mid1000Hz => 1000.0,
            Self::High4000Hz => 4000.0,
            Self::Air8000Hz => 8000.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirMediumConfig {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub static_pressure_kpa: f64,
}

impl AirMediumConfig {
    pub fn standard_studio() -> Self {
        Self {
            temperature_c: 20.0,
            relative_humidity_pct: 50.0,
            static_pressure_kpa: 101.325,
        }
    }

    pub fn validate(&self) -> Result<(), AcousticSpecError> {
        validate_finite_range(self.temperature_c, -20.0, 50.0, "环境温度")?;
        validate_finite_range(self.relative_humidity_pct, 5.0, 100.0, "相对湿度")?;
        validate_finite_range(self.static_pressure_kpa, 70.0, 115.0, "大气静压")?;
        Ok(())
    }

    pub fn speed_of_sound_m_s(&self) -> f64 {
        331.3 + 0.606 * self.temperature_c + 0.0124 * self.relative_humidity_pct
    }

    pub fn air_absorption_db_per_m(&self, band: AcousticBand) -> f64 {
        let freq_khz = band.center_freq_hz() / 1000.0;
        let humidity_factor = 1.0 + 0.75 * ((100.0 - self.relative_humidity_pct) / 95.0);
        let temp_factor = 1.0 + 0.008 * (20.0 - self.temperature_c).abs();
        let pressure_factor = 101.325 / self.static_pressure_kpa;
        let base_db_per_m = 0.0018 * freq_khz * freq_khz + 0.0004 * freq_khz;
        base_db_per_m * humidity_factor * temp_factor * pressure_factor
    }

    pub fn air_transmission_gain(&self, band: AcousticBand, distance_m: f64) -> f64 {
        let atten_db = self.air_absorption_db_per_m(band) * distance_m.max(0.0);
        10.0_f64.powf(-atten_db / 20.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WallFace {
    NegX,
    PosX,
    NegY,
    PosY,
    NegZ,
    PosZ,
}

impl WallFace {
    pub fn all() -> [Self; 6] {
        [
            Self::NegX,
            Self::PosX,
            Self::NegY,
            Self::PosY,
            Self::NegZ,
            Self::PosZ,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandAbsorptionProfile {
    pub low_250hz: f64,
    pub mid_1000hz: f64,
    pub high_4000hz: f64,
    pub air_8000hz: f64,
}

impl BandAbsorptionProfile {
    pub fn new(
        low_250hz: f64,
        mid_1000hz: f64,
        high_4000hz: f64,
        air_8000hz: f64,
    ) -> Result<Self, AcousticSpecError> {
        let profile = Self {
            low_250hz,
            mid_1000hz,
            high_4000hz,
            air_8000hz,
        };
        profile.validate()?;
        Ok(profile)
    }

    pub fn validate(&self) -> Result<(), AcousticSpecError> {
        validate_finite_range(self.low_250hz, 0.0, 0.999, "250Hz 吸声系数")?;
        validate_finite_range(self.mid_1000hz, 0.0, 0.999, "1000Hz 吸声系数")?;
        validate_finite_range(self.high_4000hz, 0.0, 0.999, "4000Hz 吸声系数")?;
        validate_finite_range(self.air_8000hz, 0.0, 0.999, "8000Hz 吸声系数")?;
        Ok(())
    }

    pub fn absorption_for(&self, band: AcousticBand) -> f64 {
        match band {
            AcousticBand::Low250Hz => self.low_250hz,
            AcousticBand::Mid1000Hz => self.mid_1000hz,
            AcousticBand::High4000Hz => self.high_4000hz,
            AcousticBand::Air8000Hz => self.air_8000hz,
        }
    }

    pub fn reflection_gain_for(&self, band: AcousticBand) -> f64 {
        (1.0 - self.absorption_for(band)).clamp(0.0, 1.0).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WallMaterialPreset {
    Concrete,
    GypsumBoard,
    WoodPanel,
    GlassWindow,
    CarpetedFloor,
    HeavyCurtain,
    AcousticFoam,
    Custom(BandAbsorptionProfile),
}

impl WallMaterialPreset {
    pub fn absorption_profile(&self) -> BandAbsorptionProfile {
        match self {
            Self::Concrete => BandAbsorptionProfile {
                low_250hz: 0.02,
                mid_1000hz: 0.04,
                high_4000hz: 0.07,
                air_8000hz: 0.10,
            },
            Self::GypsumBoard => BandAbsorptionProfile {
                low_250hz: 0.10,
                mid_1000hz: 0.06,
                high_4000hz: 0.09,
                air_8000hz: 0.12,
            },
            Self::WoodPanel => BandAbsorptionProfile {
                low_250hz: 0.15,
                mid_1000hz: 0.10,
                high_4000hz: 0.08,
                air_8000hz: 0.11,
            },
            Self::GlassWindow => BandAbsorptionProfile {
                low_250hz: 0.25,
                mid_1000hz: 0.12,
                high_4000hz: 0.04,
                air_8000hz: 0.05,
            },
            Self::CarpetedFloor => BandAbsorptionProfile {
                low_250hz: 0.08,
                mid_1000hz: 0.30,
                high_4000hz: 0.65,
                air_8000hz: 0.72,
            },
            Self::HeavyCurtain => BandAbsorptionProfile {
                low_250hz: 0.28,
                mid_1000hz: 0.55,
                high_4000hz: 0.72,
                air_8000hz: 0.78,
            },
            Self::AcousticFoam => BandAbsorptionProfile {
                low_250hz: 0.35,
                mid_1000hz: 0.78,
                high_4000hz: 0.90,
                air_8000hz: 0.94,
            },
            Self::Custom(profile) => *profile,
        }
    }

    pub fn validate(&self) -> Result<(), AcousticSpecError> {
        self.absorption_profile().validate()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WallMaterialMatrix {
    pub faces: BTreeMap<WallFace, WallMaterialPreset>,
}

impl WallMaterialMatrix {
    pub fn uniform(preset: WallMaterialPreset) -> Self {
        let mut faces = BTreeMap::new();
        for face in WallFace::all() {
            faces.insert(face, preset);
        }
        Self { faces }
    }

    pub fn studio_control_room() -> Self {
        let mut faces = BTreeMap::new();
        faces.insert(WallFace::NegX, WallMaterialPreset::AcousticFoam);
        faces.insert(WallFace::PosX, WallMaterialPreset::AcousticFoam);
        faces.insert(WallFace::NegY, WallMaterialPreset::WoodPanel);
        faces.insert(WallFace::PosY, WallMaterialPreset::HeavyCurtain);
        faces.insert(WallFace::NegZ, WallMaterialPreset::CarpetedFloor);
        faces.insert(WallFace::PosZ, WallMaterialPreset::AcousticFoam);
        Self { faces }
    }

    pub fn set_face(&mut self, face: WallFace, preset: WallMaterialPreset) {
        self.faces.insert(face, preset);
    }

    pub fn validate(&self) -> Result<(), AcousticSpecError> {
        for face in WallFace::all() {
            let Some(preset) = self.faces.get(&face) else {
                return Err(AcousticSpecError::new(
                    "E_WALL_MATERIAL_MISSING",
                    format!("墙体材质矩阵缺少表面 {:?} 的配置", face),
                ));
            };
            preset.validate()?;
        }
        Ok(())
    }

    pub fn reflection_gain_matrix(
        &self,
    ) -> Result<BTreeMap<WallFace, BTreeMap<AcousticBand, f64>>, AcousticSpecError> {
        self.validate()?;
        let mut matrix = BTreeMap::new();
        for face in WallFace::all() {
            let Some(preset) = self.faces.get(&face) else {
                return Err(AcousticSpecError::new(
                    "E_WALL_MATERIAL_MISSING",
                    format!("墙体材质矩阵缺少表面 {:?} 的配置", face),
                ));
            };
            let profile = preset.absorption_profile();
            let mut band_gains = BTreeMap::new();
            for band in AcousticBand::all() {
                band_gains.insert(band, profile.reflection_gain_for(band));
            }
            matrix.insert(face, band_gains);
        }
        Ok(matrix)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarlyReflectionSearchConfig {
    pub sample_rate_hz: u32,
    pub max_order: u8,
    pub max_delay_ms: f64,
    pub min_gain_db: f64,
    pub reference_distance_m: f64,
    pub merge_window_ms: f64,
    pub head_radius_m: f64,
    pub listener_yaw_deg: f64,
    pub include_direct_sound: bool,
}

impl EarlyReflectionSearchConfig {
    pub fn default_studio() -> Self {
        Self {
            sample_rate_hz: 48_000,
            max_order: 3,
            max_delay_ms: 120.0,
            min_gain_db: -60.0,
            reference_distance_m: 1.0,
            merge_window_ms: 0.25,
            head_radius_m: 0.0875,
            listener_yaw_deg: 0.0,
            include_direct_sound: true,
        }
    }

    pub fn validate(&self) -> Result<(), AcousticSpecError> {
        if self.sample_rate_hz < 8_000 || self.sample_rate_hz > 384_000 {
            return Err(AcousticSpecError::new(
                "E_SAMPLE_RATE_OUT_OF_RANGE",
                "采样率必须位于 8000 Hz 至 384000 Hz 之间",
            ));
        }
        if self.max_order == 0 || self.max_order > max_reflection_order_limit() {
            return Err(AcousticSpecError::new(
                "E_MAX_ORDER_OUT_OF_RANGE",
                format!(
                    "最大反射阶数必须位于 1 至 {} 之间",
                    max_reflection_order_limit()
                ),
            ));
        }
        validate_finite_range(self.max_delay_ms, 1.0, 500.0, "最大截断时窗")?;
        validate_finite_range(self.min_gain_db, -120.0, -1.0, "最小能量阈值")?;
        validate_finite_range(self.reference_distance_m, 0.1, 10.0, "参考扩散距离")?;
        validate_finite_range(self.merge_window_ms, 0.0, 5.0, "抽头合并时间窗口")?;
        validate_finite_range(self.head_radius_m, 0.05, 0.15, "双耳头模半径")?;
        if !self.listener_yaw_deg.is_finite() {
            return Err(AcousticSpecError::new(
                "E_LISTENER_YAW_NON_FINITE",
                "听音者偏航角必须为有限数值",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomEarlyReflectionSpec {
    pub geometry: ShoeboxRoomGeometry,
    pub air: AirMediumConfig,
    pub materials: WallMaterialMatrix,
    pub source_position: Point3D,
    pub listener_position: Point3D,
    pub search: EarlyReflectionSearchConfig,
}

impl RoomEarlyReflectionSpec {
    pub fn validate(&self) -> Result<(), AcousticSpecError> {
        self.geometry.validate()?;
        self.air.validate()?;
        self.materials.validate()?;
        self.search.validate()?;
        self.geometry
            .validate_interior_point(&self.source_position, "声源")?;
        self.geometry
            .validate_interior_point(&self.listener_position, "听音点")?;
        let direct_distance = self
            .source_position
            .euclidean_distance_to(&self.listener_position);
        if direct_distance < min_source_listener_distance_m() {
            return Err(AcousticSpecError::new(
                "E_SOURCE_LISTENER_TOO_CLOSE",
                format!(
                    "声源与听音点间距过小，必须不小于 {:.2} 米",
                    min_source_listener_distance_m()
                ),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ImageSourceIndex {
    pub nx: i32,
    pub ny: i32,
    pub nz: i32,
}

impl ImageSourceIndex {
    pub fn order(&self) -> u8 {
        (self.nx.unsigned_abs() + self.ny.unsigned_abs() + self.nz.unsigned_abs()) as u8
    }

    pub fn wall_bounce_counts(&self) -> BTreeMap<WallFace, u32> {
        let (neg_x, pos_x) = axis_bounce_counts(self.nx);
        let (neg_y, pos_y) = axis_bounce_counts(self.ny);
        let (neg_z, pos_z) = axis_bounce_counts(self.nz);
        let mut counts = BTreeMap::new();
        counts.insert(WallFace::NegX, neg_x);
        counts.insert(WallFace::PosX, pos_x);
        counts.insert(WallFace::NegY, neg_y);
        counts.insert(WallFace::PosY, pos_y);
        counts.insert(WallFace::NegZ, neg_z);
        counts.insert(WallFace::PosZ, pos_z);
        counts
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralProjection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub itd_ms: f64,
    pub pan_left_weight: f64,
    pub pan_right_weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageSourceReflection {
    pub index: ImageSourceIndex,
    pub order: u8,
    pub image_position: Point3D,
    pub wall_bounces: BTreeMap<WallFace, u32>,
    pub euclidean_distance_m: f64,
    pub manhattan_distance_m: f64,
    pub delay_ms: f64,
    pub delay_samples_exact: f64,
    pub delay_samples_rounded: u64,
    pub spherical_spreading_gain: f64,
    pub band_gains: BTreeMap<AcousticBand, f64>,
    pub broadband_gain: f64,
    pub broadband_gain_db: f64,
    pub binaural: BinauralProjection,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionTap {
    pub representative_index: ImageSourceIndex,
    pub is_direct: bool,
    pub min_order: u8,
    pub max_order: u8,
    pub merged_source_count: usize,
    pub delay_ms: f64,
    pub delay_samples_rounded: u64,
    pub band_gains: BTreeMap<AcousticBand, f64>,
    pub broadband_gain: f64,
    pub broadband_gain_db: f64,
    pub binaural: BinauralProjection,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomAcousticSummary {
    pub speed_of_sound_m_s: f64,
    pub direct_distance_m: f64,
    pub direct_delay_ms: f64,
    pub direct_gain_db: f64,
    pub total_raw_reflections: usize,
    pub total_merged_taps: usize,
    pub order_distribution: BTreeMap<u8, usize>,
    pub band_mean_gain_db: BTreeMap<AcousticBand, f64>,
    pub band_total_energy: BTreeMap<AcousticBand, f64>,
    pub d50_ratio: f64,
    pub c80_db: f64,
    pub early_to_direct_energy_ratio_db: f64,
    pub mean_first_order_delay_ms: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomEarlyReflectionPlan {
    pub raw_reflections: Vec<ImageSourceReflection>,
    pub merged_taps: Vec<EarlyReflectionTap>,
    pub summary: RoomAcousticSummary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConfigDiffField {
    RoomGeometry,
    AirMedium,
    WallMaterials,
    SourcePosition,
    ListenerPosition,
    SearchParameters,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConfigDiffReport {
    pub changed_fields: BTreeSet<ConfigDiffField>,
    pub is_equivalent: bool,
    pub volume_delta_m3: f64,
    pub speed_of_sound_delta_m_s: f64,
    pub raw_reflection_count_delta: i64,
    pub merged_tap_count_delta: i64,
    pub d50_delta: f64,
    pub c80_delta_db: f64,
}

pub fn compute_image_position(
    geometry: &ShoeboxRoomGeometry,
    source: &Point3D,
    index: ImageSourceIndex,
) -> Point3D {
    Point3D {
        x_m: mirror_axis_coord(source.x_m, geometry.length_x_m, index.nx),
        y_m: mirror_axis_coord(source.y_m, geometry.width_y_m, index.ny),
        z_m: mirror_axis_coord(source.z_m, geometry.height_z_m, index.nz),
    }
}

pub fn project_binaural(
    listener: &Point3D,
    target: &Point3D,
    listener_yaw_deg: f64,
    head_radius_m: f64,
    speed_of_sound_m_s: f64,
) -> BinauralProjection {
    let dx = target.x_m - listener.x_m;
    let dy = target.y_m - listener.y_m;
    let dz = target.z_m - listener.z_m;
    let yaw_rad = listener_yaw_deg.to_radians();
    let cos_y = yaw_rad.cos();
    let sin_y = yaw_rad.sin();
    let local_x = dx * cos_y - dy * sin_y;
    let local_y = dx * sin_y + dy * cos_y;
    let horiz = (local_x * local_x + local_y * local_y).sqrt();
    let azimuth_rad = local_x.atan2(local_y);
    let elevation_rad = dz.atan2(horiz);
    let lateral = (azimuth_rad.sin() * elevation_rad.cos()).clamp(-1.0, 1.0);
    let alpha = lateral.asin();
    let itd_s = (head_radius_m / speed_of_sound_m_s) * (alpha + alpha.sin());
    let pan_norm = 0.5 * (lateral + 1.0);
    let pan_angle = pan_norm * FRAC_PI_2;
    BinauralProjection {
        azimuth_deg: azimuth_rad * (180.0 / PI),
        elevation_deg: elevation_rad * (180.0 / PI),
        itd_ms: itd_s * 1000.0,
        pan_left_weight: pan_angle.cos(),
        pan_right_weight: pan_angle.sin(),
    }
}

pub fn build_early_reflection_plan(
    spec: &RoomEarlyReflectionSpec,
) -> Result<RoomEarlyReflectionPlan, AcousticSpecError> {
    spec.validate()?;
    let speed_of_sound = spec.air.speed_of_sound_m_s();
    let gain_matrix = spec.materials.reflection_gain_matrix()?;
    let min_gain_linear = db_to_linear(spec.search.min_gain_db);
    let max_order = i32::from(spec.search.max_order);

    let mut raw_reflections = Vec::new();
    for nx in -max_order..=max_order {
        let rem_yz = max_order - nx.abs();
        for ny in -rem_yz..=rem_yz {
            let rem_z = rem_yz - ny.abs();
            for nz in -rem_z..=rem_z {
                let index = ImageSourceIndex { nx, ny, nz };
                let order = index.order();
                if order == 0 && !spec.search.include_direct_sound {
                    continue;
                }
                let image_pos =
                    compute_image_position(&spec.geometry, &spec.source_position, index);
                let euclidean_distance_m = image_pos.euclidean_distance_to(&spec.listener_position);
                let manhattan_distance_m = image_pos.manhattan_distance_to(&spec.listener_position);
                let delay_ms = (euclidean_distance_m / speed_of_sound) * 1000.0;
                if delay_ms > spec.search.max_delay_ms {
                    continue;
                }
                let wall_bounces = index.wall_bounce_counts();
                let spreading_gain = (spec.search.reference_distance_m
                    / euclidean_distance_m.max(spec.search.reference_distance_m))
                .min(1.0);
                let mut band_gains = BTreeMap::new();
                let mut sum_sq = 0.0;
                for band in AcousticBand::all() {
                    let mut wall_gain = 1.0;
                    for face in WallFace::all() {
                        let count = match wall_bounces.get(&face).copied() {
                            Some(v) => v,
                            None => 0,
                        };
                        if count > 0 {
                            let face_gain =
                                match gain_matrix.get(&face).and_then(|m| m.get(&band)).copied() {
                                    Some(v) => v,
                                    None => 1.0,
                                };
                            wall_gain *= face_gain.powi(count as i32);
                        }
                    }
                    let air_gain = spec.air.air_transmission_gain(band, euclidean_distance_m);
                    let total_band_gain = spreading_gain * wall_gain * air_gain;
                    sum_sq += total_band_gain * total_band_gain;
                    band_gains.insert(band, total_band_gain);
                }
                let broadband_gain = (sum_sq / AcousticBand::all().len() as f64).sqrt();
                if order > 0 && broadband_gain < min_gain_linear {
                    continue;
                }
                let delay_samples_exact = delay_ms * f64::from(spec.search.sample_rate_hz) / 1000.0;
                let delay_samples_rounded = delay_samples_exact.round().max(0.0) as u64;
                let binaural = project_binaural(
                    &spec.listener_position,
                    &image_pos,
                    spec.search.listener_yaw_deg,
                    spec.search.head_radius_m,
                    speed_of_sound,
                );
                raw_reflections.push(ImageSourceReflection {
                    index,
                    order,
                    image_position: image_pos,
                    wall_bounces,
                    euclidean_distance_m,
                    manhattan_distance_m,
                    delay_ms,
                    delay_samples_exact,
                    delay_samples_rounded,
                    spherical_spreading_gain: spreading_gain,
                    band_gains,
                    broadband_gain,
                    broadband_gain_db: linear_to_db(broadband_gain),
                    binaural,
                });
            }
        }
    }

    raw_reflections.sort_by(compare_reflections);
    let merged_taps = merge_reflection_taps(
        &raw_reflections,
        spec.search.merge_window_ms,
        spec.search.sample_rate_hz,
        spec.search.head_radius_m,
        speed_of_sound,
    );
    let summary = compute_acoustic_summary(spec, speed_of_sound, &raw_reflections, &merged_taps);

    Ok(RoomEarlyReflectionPlan {
        raw_reflections,
        merged_taps,
        summary,
    })
}

pub fn compare_room_configs(
    baseline: &RoomEarlyReflectionSpec,
    candidate: &RoomEarlyReflectionSpec,
) -> Result<ConfigDiffReport, AcousticSpecError> {
    let base_plan = build_early_reflection_plan(baseline)?;
    let cand_plan = build_early_reflection_plan(candidate)?;
    let mut changed_fields = BTreeSet::new();
    if baseline.geometry != candidate.geometry {
        changed_fields.insert(ConfigDiffField::RoomGeometry);
    }
    if baseline.air != candidate.air {
        changed_fields.insert(ConfigDiffField::AirMedium);
    }
    if baseline.materials != candidate.materials {
        changed_fields.insert(ConfigDiffField::WallMaterials);
    }
    if baseline.source_position != candidate.source_position {
        changed_fields.insert(ConfigDiffField::SourcePosition);
    }
    if baseline.listener_position != candidate.listener_position {
        changed_fields.insert(ConfigDiffField::ListenerPosition);
    }
    if baseline.search != candidate.search {
        changed_fields.insert(ConfigDiffField::SearchParameters);
    }
    let is_equivalent = changed_fields.is_empty();
    Ok(ConfigDiffReport {
        changed_fields,
        is_equivalent,
        volume_delta_m3: candidate.geometry.volume_m3() - baseline.geometry.volume_m3(),
        speed_of_sound_delta_m_s: cand_plan.summary.speed_of_sound_m_s
            - base_plan.summary.speed_of_sound_m_s,
        raw_reflection_count_delta: cand_plan.raw_reflections.len() as i64
            - base_plan.raw_reflections.len() as i64,
        merged_tap_count_delta: cand_plan.merged_taps.len() as i64
            - base_plan.merged_taps.len() as i64,
        d50_delta: cand_plan.summary.d50_ratio - base_plan.summary.d50_ratio,
        c80_delta_db: cand_plan.summary.c80_db - base_plan.summary.c80_db,
    })
}

fn validate_finite_range(
    value: f64,
    min_val: f64,
    max_val: f64,
    label: &str,
) -> Result<(), AcousticSpecError> {
    if !value.is_finite() || value < min_val || value > max_val {
        return Err(AcousticSpecError::new(
            "E_PARAM_OUT_OF_RANGE",
            format!(
                "{}必须为有限数值且位于 [{:.3}, {:.3}] 范围内",
                label, min_val, max_val
            ),
        ));
    }
    Ok(())
}

fn mirror_axis_coord(source_coord: f64, room_dim: f64, n: i32) -> f64 {
    if n.rem_euclid(2) == 0 {
        f64::from(n) * room_dim + source_coord
    } else {
        f64::from(n + 1) * room_dim - source_coord
    }
}

fn axis_bounce_counts(n: i32) -> (u32, u32) {
    if n == 0 {
        (0, 0)
    } else if n > 0 {
        let k = n as u32;
        (k / 2, k.div_ceil(2))
    } else {
        let k = n.unsigned_abs();
        (k.div_ceil(2), k / 2)
    }
}

fn compare_reflections(a: &ImageSourceReflection, b: &ImageSourceReflection) -> Ordering {
    a.delay_ms
        .total_cmp(&b.delay_ms)
        .then_with(|| a.order.cmp(&b.order))
        .then_with(|| a.index.cmp(&b.index))
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    20.0 * linear.max(1e-12).log10()
}

fn merge_reflection_taps(
    reflections: &[ImageSourceReflection],
    merge_window_ms: f64,
    sample_rate_hz: u32,
    head_radius_m: f64,
    speed_of_sound_m_s: f64,
) -> Vec<EarlyReflectionTap> {
    let mut taps = Vec::new();
    let mut idx = 0;
    while idx < reflections.len() {
        let anchor = &reflections[idx];
        if anchor.order == 0 || merge_window_ms <= 0.0 {
            taps.push(EarlyReflectionTap {
                representative_index: anchor.index,
                is_direct: anchor.order == 0,
                min_order: anchor.order,
                max_order: anchor.order,
                merged_source_count: 1,
                delay_ms: anchor.delay_ms,
                delay_samples_rounded: anchor.delay_samples_rounded,
                band_gains: anchor.band_gains.clone(),
                broadband_gain: anchor.broadband_gain,
                broadband_gain_db: anchor.broadband_gain_db,
                binaural: anchor.binaural,
            });
            idx += 1;
            continue;
        }

        let mut end = idx + 1;
        while end < reflections.len() {
            let candidate = &reflections[end];
            if candidate.order == 0 || candidate.delay_ms - anchor.delay_ms > merge_window_ms {
                break;
            }
            end += 1;
        }

        let cluster = &reflections[idx..end];
        let mut band_energy: BTreeMap<AcousticBand, f64> = BTreeMap::new();
        for band in AcousticBand::all() {
            band_energy.insert(band, 0.0);
        }
        let mut total_weight = 0.0;
        let mut weighted_delay = 0.0;
        let mut dir_x = 0.0;
        let mut dir_y = 0.0;
        let mut dir_z = 0.0;
        let mut min_order = u8::MAX;
        let mut max_order = 0_u8;

        for item in cluster {
            let w = item.broadband_gain * item.broadband_gain;
            total_weight += w;
            weighted_delay += w * item.delay_ms;
            min_order = min_order.min(item.order);
            max_order = max_order.max(item.order);
            let az = item.binaural.azimuth_deg.to_radians();
            let el = item.binaural.elevation_deg.to_radians();
            dir_x += w * az.sin() * el.cos();
            dir_y += w * az.cos() * el.cos();
            dir_z += w * el.sin();
            for band in AcousticBand::all() {
                let g = match item.band_gains.get(&band).copied() {
                    Some(v) => v,
                    None => 0.0,
                };
                if let Some(slot) = band_energy.get_mut(&band) {
                    *slot += g * g;
                }
            }
        }

        let mut merged_band_gains = BTreeMap::new();
        let mut sum_sq = 0.0;
        for band in AcousticBand::all() {
            let e = match band_energy.get(&band).copied() {
                Some(v) => v,
                None => 0.0,
            };
            let g = e.sqrt();
            sum_sq += g * g;
            merged_band_gains.insert(band, g);
        }
        let broadband_gain = (sum_sq / AcousticBand::all().len() as f64).sqrt();
        let delay_ms = if total_weight > 0.0 {
            weighted_delay / total_weight
        } else {
            anchor.delay_ms
        };
        let delay_samples_rounded = (delay_ms * f64::from(sample_rate_hz) / 1000.0)
            .round()
            .max(0.0) as u64;
        let binaural = if (dir_x * dir_x + dir_y * dir_y + dir_z * dir_z) > 1e-18 {
            let origin = Point3D::new(0.0, 0.0, 0.0);
            let dir_pt = Point3D::new(dir_x, dir_y, dir_z);
            project_binaural(&origin, &dir_pt, 0.0, head_radius_m, speed_of_sound_m_s)
        } else {
            anchor.binaural
        };

        taps.push(EarlyReflectionTap {
            representative_index: anchor.index,
            is_direct: false,
            min_order,
            max_order,
            merged_source_count: cluster.len(),
            delay_ms,
            delay_samples_rounded,
            band_gains: merged_band_gains,
            broadband_gain,
            broadband_gain_db: linear_to_db(broadband_gain),
            binaural,
        });
        idx = end;
    }
    taps
}

fn compute_acoustic_summary(
    spec: &RoomEarlyReflectionSpec,
    speed_of_sound_m_s: f64,
    raw_reflections: &[ImageSourceReflection],
    merged_taps: &[EarlyReflectionTap],
) -> RoomAcousticSummary {
    let direct_distance_m = spec
        .source_position
        .euclidean_distance_to(&spec.listener_position);
    let direct_delay_ms = (direct_distance_m / speed_of_sound_m_s) * 1000.0;
    let direct_spreading = (spec.search.reference_distance_m
        / direct_distance_m.max(spec.search.reference_distance_m))
    .min(1.0);
    let mut direct_sq_sum = 0.0;
    for band in AcousticBand::all() {
        let g = direct_spreading * spec.air.air_transmission_gain(band, direct_distance_m);
        direct_sq_sum += g * g;
    }
    let direct_broadband_gain = (direct_sq_sum / AcousticBand::all().len() as f64).sqrt();
    let direct_energy = direct_broadband_gain * direct_broadband_gain;

    let mut order_distribution: BTreeMap<u8, usize> = BTreeMap::new();
    let mut band_total_energy: BTreeMap<AcousticBand, f64> = BTreeMap::new();
    let mut band_gain_sum: BTreeMap<AcousticBand, f64> = BTreeMap::new();
    for band in AcousticBand::all() {
        band_total_energy.insert(band, 0.0);
        band_gain_sum.insert(band, 0.0);
    }

    let mut energy_0_50 = 0.0;
    let mut energy_0_80 = 0.0;
    let mut energy_after_80 = 0.0;
    let mut total_energy = 0.0;
    let mut reflection_only_energy = 0.0;
    let mut first_order_delay_sum = 0.0;
    let mut first_order_count = 0_usize;

    for item in raw_reflections {
        *order_distribution.entry(item.order).or_insert(0) += 1;
        let e = item.broadband_gain * item.broadband_gain;
        total_energy += e;
        if item.order > 0 {
            reflection_only_energy += e;
        }
        if item.order == 1 {
            first_order_delay_sum += item.delay_ms;
            first_order_count += 1;
        }
        let rel_ms = (item.delay_ms - direct_delay_ms).max(0.0);
        if rel_ms <= 50.0 {
            energy_0_50 += e;
        }
        if rel_ms <= 80.0 {
            energy_0_80 += e;
        } else {
            energy_after_80 += e;
        }
        for band in AcousticBand::all() {
            let bg = match item.band_gains.get(&band).copied() {
                Some(v) => v,
                None => 0.0,
            };
            if let Some(slot) = band_total_energy.get_mut(&band) {
                *slot += bg * bg;
            }
            if let Some(slot) = band_gain_sum.get_mut(&band) {
                *slot += bg;
            }
        }
    }

    let mut band_mean_gain_db = BTreeMap::new();
    let count_f = raw_reflections.len().max(1) as f64;
    for band in AcousticBand::all() {
        let mean_g = match band_gain_sum.get(&band).copied() {
            Some(v) => v,
            None => 0.0,
        } / count_f;
        band_mean_gain_db.insert(band, linear_to_db(mean_g));
    }

    let d50_ratio = if total_energy > 0.0 {
        (energy_0_50 / total_energy).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let c80_db = 10.0 * (energy_0_80.max(1e-12) / energy_after_80.max(1e-12)).log10();
    let early_to_direct_energy_ratio_db =
        10.0 * (reflection_only_energy.max(1e-12) / direct_energy.max(1e-12)).log10();
    let mean_first_order_delay_ms = if first_order_count > 0 {
        Some(first_order_delay_sum / first_order_count as f64)
    } else {
        None
    };

    RoomAcousticSummary {
        speed_of_sound_m_s,
        direct_distance_m,
        direct_delay_ms,
        direct_gain_db: linear_to_db(direct_broadband_gain),
        total_raw_reflections: raw_reflections.len(),
        total_merged_taps: merged_taps.len(),
        order_distribution,
        band_mean_gain_db,
        band_total_energy,
        d50_ratio,
        c80_db,
        early_to_direct_energy_ratio_db,
        mean_first_order_delay_ms,
    }
}
