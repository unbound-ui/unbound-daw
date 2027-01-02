use core::fmt;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WallSurface {
    WestX0,
    EastXMax,
    SouthY0,
    NorthYMax,
    FloorZ0,
    CeilingZMax,
}

impl WallSurface {
    pub fn all() -> [WallSurface; 6] {
        [
            WallSurface::WestX0,
            WallSurface::EastXMax,
            WallSurface::SouthY0,
            WallSurface::NorthYMax,
            WallSurface::FloorZ0,
            WallSurface::CeilingZMax,
        ]
    }

    pub fn opposite(self) -> WallSurface {
        match self {
            WallSurface::WestX0 => WallSurface::EastXMax,
            WallSurface::EastXMax => WallSurface::WestX0,
            WallSurface::SouthY0 => WallSurface::NorthYMax,
            WallSurface::NorthYMax => WallSurface::SouthY0,
            WallSurface::FloorZ0 => WallSurface::CeilingZMax,
            WallSurface::CeilingZMax => WallSurface::FloorZ0,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            WallSurface::WestX0 => "X0",
            WallSurface::EastXMax => "X1",
            WallSurface::SouthY0 => "Y0",
            WallSurface::NorthYMax => "Y1",
            WallSurface::FloorZ0 => "Z0",
            WallSurface::CeilingZMax => "Z1",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            WallSurface::WestX0 => "西侧墙(X=0)",
            WallSurface::EastXMax => "东侧墙(X=L)",
            WallSurface::SouthY0 => "南侧墙(Y=0)",
            WallSurface::NorthYMax => "北侧墙(Y=W)",
            WallSurface::FloorZ0 => "地面(Z=0)",
            WallSurface::CeilingZMax => "顶棚(Z=H)",
        }
    }

    fn axis_index(self) -> u8 {
        match self {
            WallSurface::WestX0 | WallSurface::EastXMax => 0,
            WallSurface::SouthY0 | WallSurface::NorthYMax => 1,
            WallSurface::FloorZ0 | WallSurface::CeilingZMax => 2,
        }
    }
}

impl fmt::Display for WallSurface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrequencyBand {
    Hz125,
    Hz250,
    Hz500,
    Hz1000,
    Hz2000,
    Hz4000,
    Hz8000,
}

impl FrequencyBand {
    pub fn all() -> [FrequencyBand; 7] {
        [
            FrequencyBand::Hz125,
            FrequencyBand::Hz250,
            FrequencyBand::Hz500,
            FrequencyBand::Hz1000,
            FrequencyBand::Hz2000,
            FrequencyBand::Hz4000,
            FrequencyBand::Hz8000,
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
            FrequencyBand::Hz8000 => 8000.0,
        }
    }

    pub fn default_air_absorption_np_per_m(self) -> f64 {
        match self {
            FrequencyBand::Hz125 => 0.00005,
            FrequencyBand::Hz250 => 0.00014,
            FrequencyBand::Hz500 => 0.00028,
            FrequencyBand::Hz1000 => 0.00055,
            FrequencyBand::Hz2000 => 0.00120,
            FrequencyBand::Hz4000 => 0.00330,
            FrequencyBand::Hz8000 => 0.01150,
        }
    }
}

impl fmt::Display for FrequencyBand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} Hz", self.center_hz() as u32)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EarlyReflectionsIsmError {
    InvalidRoomDimension {
        axis: &'static str,
        value_m: String,
    },
    PointOutsideRoom {
        role: &'static str,
        axis: &'static str,
        coord_m: String,
        limit_m: String,
    },
    InvalidSoundSpeed {
        speed_m_s: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidMaxOrder {
        order: u8,
    },
    InvalidAbsorptionCoefficient {
        wall: WallSurface,
        band: FrequencyBand,
        value: String,
    },
    InvalidAirAbsorption {
        band: FrequencyBand,
        value: String,
    },
    InvalidMinDistance {
        min_distance_m: String,
    },
    EmptyAbsorptionProfile {
        wall: WallSurface,
    },
    DegenerateDirectDistance {
        distance_m: String,
    },
}

impl fmt::Display for EarlyReflectionsIsmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EarlyReflectionsIsmError::InvalidRoomDimension { axis, value_m } => {
                write!(f, "房间{}轴尺寸无效：{} 米，必须为有限正数", axis, value_m)
            }
            EarlyReflectionsIsmError::PointOutsideRoom {
                role,
                axis,
                coord_m,
                limit_m,
            } => write!(
                f,
                "{}位置超出房间{}轴范围：{} 米（合法范围 0..={} 米）",
                role, axis, coord_m, limit_m
            ),
            EarlyReflectionsIsmError::InvalidSoundSpeed { speed_m_s } => {
                write!(f, "声速参数无效：{} 米/秒，必须为有限正数", speed_m_s)
            }
            EarlyReflectionsIsmError::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{} Hz，必须大于 0", sample_rate_hz)
            }
            EarlyReflectionsIsmError::InvalidMaxOrder { order } => {
                write!(
                    f,
                    "不支持的反射阶数：{}，当前规范仅允许 0、1 或 2 阶",
                    order
                )
            }
            EarlyReflectionsIsmError::InvalidAbsorptionCoefficient { wall, band, value } => write!(
                f,
                "{}在 {} 频段的吸声系数无效：{}，必须在 0.0..=1.0 范围内",
                wall, band, value
            ),
            EarlyReflectionsIsmError::InvalidAirAbsorption { band, value } => write!(
                f,
                "{} 频段的空气吸收系数无效：{}，必须为非负有限数",
                band, value
            ),
            EarlyReflectionsIsmError::InvalidMinDistance { min_distance_m } => {
                write!(f, "最小距离阈值无效：{} 米，必须为有限正数", min_distance_m)
            }
            EarlyReflectionsIsmError::EmptyAbsorptionProfile { wall } => {
                write!(f, "{}的吸声系数配置不能为空", wall)
            }
            EarlyReflectionsIsmError::DegenerateDirectDistance { distance_m } => {
                write!(f, "声源与听音点直达距离过近或无效：{} 米", distance_m)
            }
        }
    }
}

impl Error for EarlyReflectionsIsmError {}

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

    pub fn distance_to(self, other: Point3D) -> f64 {
        let dx = self.x_m - other.x_m;
        let dy = self.y_m - other.y_m;
        let dz = self.z_m - other.z_m;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    fn is_finite(self) -> bool {
        self.x_m.is_finite() && self.y_m.is_finite() && self.z_m.is_finite()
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

    pub fn validate(&self) -> Result<(), EarlyReflectionsIsmError> {
        if !self.length_x_m.is_finite() || self.length_x_m <= 0.0 {
            return Err(EarlyReflectionsIsmError::InvalidRoomDimension {
                axis: "X",
                value_m: format!("{:.4}", self.length_x_m),
            });
        }
        if !self.width_y_m.is_finite() || self.width_y_m <= 0.0 {
            return Err(EarlyReflectionsIsmError::InvalidRoomDimension {
                axis: "Y",
                value_m: format!("{:.4}", self.width_y_m),
            });
        }
        if !self.height_z_m.is_finite() || self.height_z_m <= 0.0 {
            return Err(EarlyReflectionsIsmError::InvalidRoomDimension {
                axis: "Z",
                value_m: format!("{:.4}", self.height_z_m),
            });
        }
        Ok(())
    }

    pub fn validate_point(
        &self,
        role: &'static str,
        point: Point3D,
    ) -> Result<(), EarlyReflectionsIsmError> {
        if !point.x_m.is_finite() || point.x_m < 0.0 || point.x_m > self.length_x_m {
            return Err(EarlyReflectionsIsmError::PointOutsideRoom {
                role,
                axis: "X",
                coord_m: format!("{:.4}", point.x_m),
                limit_m: format!("{:.4}", self.length_x_m),
            });
        }
        if !point.y_m.is_finite() || point.y_m < 0.0 || point.y_m > self.width_y_m {
            return Err(EarlyReflectionsIsmError::PointOutsideRoom {
                role,
                axis: "Y",
                coord_m: format!("{:.4}", point.y_m),
                limit_m: format!("{:.4}", self.width_y_m),
            });
        }
        if !point.z_m.is_finite() || point.z_m < 0.0 || point.z_m > self.height_z_m {
            return Err(EarlyReflectionsIsmError::PointOutsideRoom {
                role,
                axis: "Z",
                coord_m: format!("{:.4}", point.z_m),
                limit_m: format!("{:.4}", self.height_z_m),
            });
        }
        Ok(())
    }

    pub fn volume_m3(&self) -> f64 {
        self.length_x_m * self.width_y_m * self.height_z_m
    }

    pub fn surface_area_of(&self, wall: WallSurface) -> f64 {
        match wall {
            WallSurface::WestX0 | WallSurface::EastXMax => self.width_y_m * self.height_z_m,
            WallSurface::SouthY0 | WallSurface::NorthYMax => self.length_x_m * self.height_z_m,
            WallSurface::FloorZ0 | WallSurface::CeilingZMax => self.length_x_m * self.width_y_m,
        }
    }

    pub fn total_surface_area_m2(&self) -> f64 {
        2.0 * (self.length_x_m * self.width_y_m
            + self.length_x_m * self.height_z_m
            + self.width_y_m * self.height_z_m)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AbsorptionProfile {
    coefficients: BTreeMap<FrequencyBand, f64>,
}

impl AbsorptionProfile {
    pub fn uniform(alpha: f64) -> Self {
        let mut coefficients = BTreeMap::new();
        for band in FrequencyBand::all() {
            coefficients.insert(band, alpha);
        }
        Self { coefficients }
    }

    pub fn from_map(coefficients: BTreeMap<FrequencyBand, f64>) -> Self {
        Self { coefficients }
    }

    pub fn validate(&self, wall: WallSurface) -> Result<(), EarlyReflectionsIsmError> {
        if self.coefficients.is_empty() {
            return Err(EarlyReflectionsIsmError::EmptyAbsorptionProfile { wall });
        }
        for (&band, &alpha) in &self.coefficients {
            if !alpha.is_finite() || alpha < 0.0 || alpha > 1.0 {
                return Err(EarlyReflectionsIsmError::InvalidAbsorptionCoefficient {
                    wall,
                    band,
                    value: format!("{:.4}", alpha),
                });
            }
        }
        Ok(())
    }

    pub fn coefficient(&self, band: FrequencyBand) -> f64 {
        if let Some(&val) = self.coefficients.get(&band) {
            return val;
        }
        if let Some((&_b, &nearest)) = self.coefficients.iter().next() {
            nearest
        } else {
            0.0
        }
    }

    pub fn pressure_reflection_factor(&self, band: FrequencyBand) -> f64 {
        let alpha = self.coefficient(band).clamp(0.0, 1.0);
        (1.0 - alpha).sqrt()
    }

    pub fn coefficients(&self) -> &BTreeMap<FrequencyBand, f64> {
        &self.coefficients
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomMaterialSet {
    walls: BTreeMap<WallSurface, AbsorptionProfile>,
    fallback: AbsorptionProfile,
}

impl RoomMaterialSet {
    pub fn uniform(alpha: f64) -> Self {
        let fallback = AbsorptionProfile::uniform(alpha);
        let mut walls = BTreeMap::new();
        for wall in WallSurface::all() {
            walls.insert(wall, fallback.clone());
        }
        Self { walls, fallback }
    }

    pub fn with_wall(mut self, wall: WallSurface, profile: AbsorptionProfile) -> Self {
        self.walls.insert(wall, profile);
        self
    }

    pub fn profile_for(&self, wall: WallSurface) -> &AbsorptionProfile {
        self.walls.get(&wall).unwrap_or(&self.fallback)
    }

    pub fn validate(&self) -> Result<(), EarlyReflectionsIsmError> {
        for wall in WallSurface::all() {
            self.profile_for(wall).validate(wall)?;
        }
        Ok(())
    }

    pub fn sabine_total_absorption_m2(&self, room: &RoomDimensions, band: FrequencyBand) -> f64 {
        let mut total = 0.0;
        for wall in WallSurface::all() {
            let area = room.surface_area_of(wall);
            let alpha = self.profile_for(wall).coefficient(band);
            total += area * alpha;
        }
        total
    }

    pub fn mean_absorption(&self, room: &RoomDimensions, band: FrequencyBand) -> f64 {
        let area = room.total_surface_area_m2();
        if area <= 0.0 {
            return 0.0;
        }
        self.sabine_total_absorption_m2(room, band) / area
    }

    pub fn sabine_rt60_s(
        &self,
        room: &RoomDimensions,
        band: FrequencyBand,
        sound_speed_m_s: f64,
    ) -> f64 {
        let absorption = self.sabine_total_absorption_m2(room, band);
        if absorption <= 1e-12 || sound_speed_m_s <= 0.0 {
            return f64::INFINITY;
        }
        let coeff = 24.0 * 10.0_f64.ln() / sound_speed_m_s;
        coeff * room.volume_m3() / absorption
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IsmConfig {
    pub room: RoomDimensions,
    pub source: Point3D,
    pub listener: Point3D,
    pub materials: RoomMaterialSet,
    pub sound_speed_m_s: f64,
    pub sample_rate_hz: u32,
    pub max_order: u8,
    pub min_distance_m: f64,
    pub air_absorption_np_per_m: BTreeMap<FrequencyBand, f64>,
}

impl IsmConfig {
    pub fn default_air_absorption_map() -> BTreeMap<FrequencyBand, f64> {
        let mut map = BTreeMap::new();
        for band in FrequencyBand::all() {
            map.insert(band, band.default_air_absorption_np_per_m());
        }
        map
    }

    pub fn new(
        room: RoomDimensions,
        source: Point3D,
        listener: Point3D,
        materials: RoomMaterialSet,
    ) -> Self {
        Self {
            room,
            source,
            listener,
            materials,
            sound_speed_m_s: 343.0,
            sample_rate_hz: 48_000,
            max_order: 2,
            min_distance_m: 0.05,
            air_absorption_np_per_m: Self::default_air_absorption_map(),
        }
    }

    pub fn validate(&self) -> Result<(), EarlyReflectionsIsmError> {
        self.room.validate()?;
        self.room.validate_point("声源", self.source)?;
        self.room.validate_point("听音点", self.listener)?;
        self.materials.validate()?;

        if !self.sound_speed_m_s.is_finite() || self.sound_speed_m_s <= 0.0 {
            return Err(EarlyReflectionsIsmError::InvalidSoundSpeed {
                speed_m_s: format!("{:.4}", self.sound_speed_m_s),
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(EarlyReflectionsIsmError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.max_order > 2 {
            return Err(EarlyReflectionsIsmError::InvalidMaxOrder {
                order: self.max_order,
            });
        }
        if !self.min_distance_m.is_finite() || self.min_distance_m <= 0.0 {
            return Err(EarlyReflectionsIsmError::InvalidMinDistance {
                min_distance_m: format!("{:.4}", self.min_distance_m),
            });
        }
        for (&band, &m) in &self.air_absorption_np_per_m {
            if !m.is_finite() || m < 0.0 {
                return Err(EarlyReflectionsIsmError::InvalidAirAbsorption {
                    band,
                    value: format!("{:.6}", m),
                });
            }
        }
        let direct_dist = self.source.distance_to(self.listener);
        if !direct_dist.is_finite() || direct_dist < self.min_distance_m {
            return Err(EarlyReflectionsIsmError::DegenerateDirectDistance {
                distance_m: format!("{:.4}", direct_dist),
            });
        }
        Ok(())
    }

    fn air_absorption_for(&self, band: FrequencyBand) -> f64 {
        self.air_absorption_np_per_m
            .get(&band)
            .copied()
            .unwrap_or_else(|| band.default_air_absorption_np_per_m())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionTap {
    pub id: String,
    pub order: u8,
    pub wall_sequence: Vec<WallSurface>,
    pub image_source: Point3D,
    pub distance_m: f64,
    pub delay_ms: f64,
    pub relative_delay_ms: f64,
    pub delay_samples: f64,
    pub rounded_delay_samples: u64,
    pub distance_attenuation: f64,
    pub band_gains: BTreeMap<FrequencyBand, f64>,
    pub band_attenuation_db: BTreeMap<FrequencyBand, f64>,
    pub broadband_gain_1khz: f64,
    pub azimuth_rad: f64,
    pub elevation_rad: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionsIsmReport {
    pub direct_tap: ReflectionTap,
    pub first_order_taps: Vec<ReflectionTap>,
    pub second_order_taps: Vec<ReflectionTap>,
    pub all_taps: Vec<ReflectionTap>,
    pub counts_by_order: BTreeMap<u8, usize>,
    pub wall_hit_counts: BTreeMap<WallSurface, usize>,
    pub initial_time_delay_gap_ms: Option<f64>,
    pub max_delay_ms: f64,
    pub total_early_energy_by_band: BTreeMap<FrequencyBand, f64>,
    pub direct_to_early_ratio_db: BTreeMap<FrequencyBand, f64>,
    pub sabine_rt60_s_by_band: BTreeMap<FrequencyBand, f64>,
    pub summary_zh: String,
}

fn mirror_point(point: Point3D, room: &RoomDimensions, wall: WallSurface) -> Point3D {
    match wall {
        WallSurface::WestX0 => Point3D::new(-point.x_m, point.y_m, point.z_m),
        WallSurface::EastXMax => {
            Point3D::new(2.0 * room.length_x_m - point.x_m, point.y_m, point.z_m)
        }
        WallSurface::SouthY0 => Point3D::new(point.x_m, -point.y_m, point.z_m),
        WallSurface::NorthYMax => {
            Point3D::new(point.x_m, 2.0 * room.width_y_m - point.y_m, point.z_m)
        }
        WallSurface::FloorZ0 => Point3D::new(point.x_m, point.y_m, -point.z_m),
        WallSurface::CeilingZMax => {
            Point3D::new(point.x_m, point.y_m, 2.0 * room.height_z_m - point.z_m)
        }
    }
}

fn gain_to_db(gain: f64) -> f64 {
    if gain <= 1e-12 {
        -240.0
    } else {
        20.0 * gain.log10()
    }
}

fn compute_direction(image: Point3D, listener: Point3D) -> (f64, f64) {
    let dx = image.x_m - listener.x_m;
    let dy = image.y_m - listener.y_m;
    let dz = image.z_m - listener.z_m;
    let horiz = (dx * dx + dy * dy).sqrt();
    let azimuth_rad = dy.atan2(dx);
    let elevation_rad = dz.atan2(horiz);
    (azimuth_rad, elevation_rad)
}

fn build_tap(
    id: String,
    wall_sequence: Vec<WallSurface>,
    image_source: Point3D,
    config: &IsmConfig,
    direct_delay_ms: f64,
) -> ReflectionTap {
    let order = wall_sequence.len() as u8;
    let raw_distance = image_source.distance_to(config.listener);
    let distance_m = if raw_distance.is_finite() {
        raw_distance.max(config.min_distance_m)
    } else {
        config.min_distance_m
    };
    let delay_s = distance_m / config.sound_speed_m_s;
    let delay_ms = delay_s * 1000.0;
    let relative_delay_ms = (delay_ms - direct_delay_ms).max(0.0);
    let delay_samples = delay_s * (config.sample_rate_hz as f64);
    let rounded_delay_samples = delay_samples.round().max(0.0) as u64;
    let distance_attenuation = 1.0 / distance_m;

    let mut band_gains = BTreeMap::new();
    let mut band_attenuation_db = BTreeMap::new();
    for band in FrequencyBand::all() {
        let mut wall_factor = 1.0;
        for &wall in &wall_sequence {
            wall_factor *= config
                .materials
                .profile_for(wall)
                .pressure_reflection_factor(band);
        }
        let air_m = config.air_absorption_for(band);
        let air_factor = (-air_m * distance_m).exp();
        let total_gain = distance_attenuation * wall_factor * air_factor;
        band_gains.insert(band, total_gain);
        band_attenuation_db.insert(band, gain_to_db(total_gain));
    }

    let broadband_gain_1khz = band_gains
        .get(&FrequencyBand::Hz1000)
        .copied()
        .unwrap_or(0.0);
    let (azimuth_rad, elevation_rad) = compute_direction(image_source, config.listener);

    ReflectionTap {
        id,
        order,
        wall_sequence,
        image_source,
        distance_m,
        delay_ms,
        relative_delay_ms,
        delay_samples,
        rounded_delay_samples,
        distance_attenuation,
        band_gains,
        band_attenuation_db,
        broadband_gain_1khz,
        azimuth_rad,
        elevation_rad,
    }
}

fn quantized_image_key(point: Point3D) -> (i64, i64, i64) {
    let scale = 1_000_000.0;
    (
        (point.x_m * scale).round() as i64,
        (point.y_m * scale).round() as i64,
        (point.z_m * scale).round() as i64,
    )
}

pub fn solve_early_reflections_ism(
    config: &IsmConfig,
) -> Result<EarlyReflectionsIsmReport, EarlyReflectionsIsmError> {
    config.validate()?;

    let direct_distance = config
        .source
        .distance_to(config.listener)
        .max(config.min_distance_m);
    let direct_delay_ms = (direct_distance / config.sound_speed_m_s) * 1000.0;
    let direct_tap = build_tap(
        String::from("D"),
        Vec::new(),
        config.source,
        config,
        direct_delay_ms,
    );

    let mut first_order_taps = Vec::new();
    let mut second_order_taps = Vec::new();
    let mut wall_hit_counts: BTreeMap<WallSurface, usize> = BTreeMap::new();
    for wall in WallSurface::all() {
        wall_hit_counts.insert(wall, 0);
    }

    if config.max_order >= 1 {
        for wall in WallSurface::all() {
            let img = mirror_point(config.source, &config.room, wall);
            if !img.is_finite() {
                continue;
            }
            let id = format!("1:{}", wall.code());
            let tap = build_tap(id, vec![wall], img, config, direct_delay_ms);
            if let Some(count) = wall_hit_counts.get_mut(&wall) {
                *count += 1;
            }
            first_order_taps.push(tap);
        }
    }

    if config.max_order >= 2 {
        let mut seen_images: BTreeSet<(i64, i64, i64)> = BTreeSet::new();
        for w1 in WallSurface::all() {
            let img1 = mirror_point(config.source, &config.room, w1);
            for w2 in WallSurface::all() {
                if w2 == w1 {
                    continue;
                }
                let img2 = mirror_point(img1, &config.room, w2);
                if !img2.is_finite() {
                    continue;
                }
                let key = quantized_image_key(img2);
                if !seen_images.insert(key) {
                    continue;
                }
                let seq = if w1.axis_index() == w2.axis_index() {
                    vec![w1, w2]
                } else if w1 < w2 {
                    vec![w1, w2]
                } else {
                    vec![w2, w1]
                };
                let id = format!("2:{}+{}", seq[0].code(), seq[1].code());
                let tap = build_tap(id, seq.clone(), img2, config, direct_delay_ms);
                for wall in seq {
                    if let Some(count) = wall_hit_counts.get_mut(&wall) {
                        *count += 1;
                    }
                }
                second_order_taps.push(tap);
            }
        }
    }

    first_order_taps.sort_by(|a, b| a.delay_ms.total_cmp(&b.delay_ms).then(a.id.cmp(&b.id)));
    second_order_taps.sort_by(|a, b| a.delay_ms.total_cmp(&b.delay_ms).then(a.id.cmp(&b.id)));

    let mut all_taps = Vec::with_capacity(1 + first_order_taps.len() + second_order_taps.len());
    all_taps.push(direct_tap.clone());
    all_taps.extend(first_order_taps.iter().cloned());
    all_taps.extend(second_order_taps.iter().cloned());
    all_taps.sort_by(|a, b| {
        a.delay_ms
            .total_cmp(&b.delay_ms)
            .then(a.order.cmp(&b.order))
            .then(a.id.cmp(&b.id))
    });

    let mut counts_by_order = BTreeMap::new();
    counts_by_order.insert(0, 1);
    if config.max_order >= 1 {
        counts_by_order.insert(1, first_order_taps.len());
    }
    if config.max_order >= 2 {
        counts_by_order.insert(2, second_order_taps.len());
    }

    let initial_time_delay_gap_ms = first_order_taps.first().map(|tap| tap.relative_delay_ms);
    let max_delay_ms = all_taps
        .last()
        .map(|tap| tap.delay_ms)
        .unwrap_or(direct_delay_ms);

    let mut total_early_energy_by_band = BTreeMap::new();
    let mut direct_to_early_ratio_db = BTreeMap::new();
    let mut sabine_rt60_s_by_band = BTreeMap::new();

    for band in FrequencyBand::all() {
        let direct_gain = direct_tap.band_gains.get(&band).copied().unwrap_or(0.0);
        let direct_energy = direct_gain * direct_gain;
        let mut early_energy = 0.0;
        for tap in first_order_taps.iter().chain(second_order_taps.iter()) {
            let g = tap.band_gains.get(&band).copied().unwrap_or(0.0);
            early_energy += g * g;
        }
        total_early_energy_by_band.insert(band, early_energy);
        let ratio_db = if early_energy <= 1e-24 {
            240.0
        } else if direct_energy <= 1e-24 {
            -240.0
        } else {
            10.0 * (direct_energy / early_energy).log10()
        };
        direct_to_early_ratio_db.insert(band, ratio_db);
        sabine_rt60_s_by_band.insert(
            band,
            config
                .materials
                .sabine_rt60_s(&config.room, band, config.sound_speed_m_s),
        );
    }

    let itdg_text = match initial_time_delay_gap_ms {
        Some(gap) => format!("{:.2} ms", gap),
        None => String::from("无早期反射"),
    };
    let summary_zh = format!(
        "房间 {:.2}×{:.2}×{:.2} m，最大反射阶数 {}，共 {} 条路径（直达 1 / 一阶 {} / 二阶 {}），ITDG {}，最远延迟 {:.2} ms",
        config.room.length_x_m,
        config.room.width_y_m,
        config.room.height_z_m,
        config.max_order,
        all_taps.len(),
        first_order_taps.len(),
        second_order_taps.len(),
        itdg_text,
        max_delay_ms
    );

    Ok(EarlyReflectionsIsmReport {
        direct_tap,
        first_order_taps,
        second_order_taps,
        all_taps,
        counts_by_order,
        wall_hit_counts,
        initial_time_delay_gap_ms,
        max_delay_ms,
        total_early_energy_by_band,
        direct_to_early_ratio_db,
        sabine_rt60_s_by_band,
        summary_zh,
    })
}

pub fn filter_taps_by_delay_window(
    report: &EarlyReflectionsIsmReport,
    min_delay_ms: f64,
    max_delay_ms: f64,
) -> Vec<ReflectionTap> {
    report
        .all_taps
        .iter()
        .filter(|tap| tap.delay_ms >= min_delay_ms && tap.delay_ms <= max_delay_ms)
        .cloned()
        .collect()
}

pub fn build_default_control_room_config() -> IsmConfig {
    let room = RoomDimensions::new(6.0, 4.5, 3.0);
    let source = Point3D::new(1.5, 2.25, 1.2);
    let listener = Point3D::new(4.2, 2.25, 1.2);
    let mut ceiling_map = BTreeMap::new();
    ceiling_map.insert(FrequencyBand::Hz125, 0.20);
    ceiling_map.insert(FrequencyBand::Hz250, 0.35);
    ceiling_map.insert(FrequencyBand::Hz500, 0.55);
    ceiling_map.insert(FrequencyBand::Hz1000, 0.65);
    ceiling_map.insert(FrequencyBand::Hz2000, 0.70);
    ceiling_map.insert(FrequencyBand::Hz4000, 0.72);
    ceiling_map.insert(FrequencyBand::Hz8000, 0.75);

    let materials = RoomMaterialSet::uniform(0.22)
        .with_wall(
            WallSurface::CeilingZMax,
            AbsorptionProfile::from_map(ceiling_map),
        )
        .with_wall(WallSurface::FloorZ0, AbsorptionProfile::uniform(0.18));

    IsmConfig::new(room, source, listener, materials)
}

#[cfg(test)]
mod tests;
