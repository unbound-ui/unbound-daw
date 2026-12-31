use std::error::Error;
use std::fmt;

const SPEED_OF_SOUND_MIN_MPS: f64 = 300.0;
const SPEED_OF_SOUND_MAX_MPS: f64 = 380.0;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_ROOM_DIMENSION_M: f64 = 0.5;
const MAX_ROOM_DIMENSION_M: f64 = 200.0;
const MIN_WALL_CLEARANCE_M: f64 = 0.05;
const MAX_REFLECTION_ORDER: u8 = 4;
const MIN_ABSORPTION: f64 = 0.0;
const MAX_ABSORPTION: f64 = 1.0;
const MIN_DISTANCE_EPSILON_M: f64 = 1e-6;
const MAX_REFLECTIONS_LIMIT: usize = 2048;
const OCTAVE_BAND_COUNT: usize = 6;

const OCTAVE_BAND_FREQS_HZ: [f64; OCTAVE_BAND_COUNT] =
    [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];

const ALL_WALL_FACES: [WallFace; 6] = [
    WallFace::LeftXMin,
    WallFace::RightXMax,
    WallFace::BackYMin,
    WallFace::FrontYMax,
    WallFace::FloorZMin,
    WallFace::CeilingZMax,
];

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn require_finite(field: &'static str, value: f64) -> Result<f64, SpatialEarlyReflectionsError> {
    if !value.is_finite() {
        return Err(SpatialEarlyReflectionsError::NonFiniteValue { field });
    }
    Ok(normalize_zero(value))
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum WallFace {
    LeftXMin,
    RightXMax,
    BackYMin,
    FrontYMax,
    FloorZMin,
    CeilingZMax,
}

impl WallFace {
    pub fn all() -> [WallFace; 6] {
        ALL_WALL_FACES
    }

    pub fn index(self) -> usize {
        match self {
            Self::LeftXMin => 0,
            Self::RightXMax => 1,
            Self::BackYMin => 2,
            Self::FrontYMax => 3,
            Self::FloorZMin => 4,
            Self::CeilingZMax => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LeftXMin => "左墙（X=0）",
            Self::RightXMax => "右墙（X=宽）",
            Self::BackYMin => "后墙（Y=0）",
            Self::FrontYMax => "前墙（Y=长）",
            Self::FloorZMin => "地面（Z=0）",
            Self::CeilingZMax => "天花板（Z=高）",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum WallMaterialPreset {
    Concrete,
    Plasterboard,
    WoodPanel,
    CarpetedFloor,
    AcousticFoam,
    GlassWindow,
    HeavyCurtain,
}

impl WallMaterialPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Concrete => "混凝土墙面",
            Self::Plasterboard => "石膏板墙面",
            Self::WoodPanel => "木质饰面板",
            Self::CarpetedFloor => "地毯地面",
            Self::AcousticFoam => "吸音海绵",
            Self::GlassWindow => "玻璃窗面",
            Self::HeavyCurtain => "厚重窗帘",
        }
    }

    pub fn absorption_spectrum(self) -> AbsorptionSpectrum {
        let bands = match self {
            Self::Concrete => [0.01, 0.01, 0.02, 0.02, 0.02, 0.03],
            Self::Plasterboard => [0.29, 0.10, 0.05, 0.04, 0.07, 0.09],
            Self::WoodPanel => [0.28, 0.22, 0.17, 0.09, 0.10, 0.11],
            Self::CarpetedFloor => [0.08, 0.24, 0.57, 0.69, 0.71, 0.73],
            Self::AcousticFoam => [0.12, 0.28, 0.55, 0.78, 0.85, 0.82],
            Self::GlassWindow => [0.18, 0.06, 0.04, 0.03, 0.02, 0.02],
            Self::HeavyCurtain => [0.14, 0.35, 0.55, 0.72, 0.70, 0.65],
        };
        AbsorptionSpectrum { bands }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point3D {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Point3D {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, SpatialEarlyReflectionsError> {
        Ok(Self {
            x: require_finite("三维坐标 X", x)?,
            y: require_finite("三维坐标 Y", y)?,
            z: require_finite("三维坐标 Z", z)?,
        })
    }

    pub fn validate(self, role: &'static str) -> Result<(), SpatialEarlyReflectionsError> {
        if !self.x.is_finite() || !self.y.is_finite() || !self.z.is_finite() {
            return Err(SpatialEarlyReflectionsError::NonFiniteValue { field: role });
        }
        Ok(())
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        normalize_zero((dx * dx + dy * dy + dz * dz).sqrt())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomDimensions {
    pub width_x_m: f64,
    pub length_y_m: f64,
    pub height_z_m: f64,
}

impl RoomDimensions {
    pub fn new(
        width_x_m: f64,
        length_y_m: f64,
        height_z_m: f64,
    ) -> Result<Self, SpatialEarlyReflectionsError> {
        let dims = Self {
            width_x_m: require_finite("房间宽度 X", width_x_m)?,
            length_y_m: require_finite("房间长度 Y", length_y_m)?,
            height_z_m: require_finite("房间高度 Z", height_z_m)?,
        };
        dims.validate()?;
        Ok(dims)
    }

    pub fn validate(self) -> Result<(), SpatialEarlyReflectionsError> {
        for (axis, value) in [
            ("X", self.width_x_m),
            ("Y", self.length_y_m),
            ("Z", self.height_z_m),
        ] {
            if !value.is_finite() {
                return Err(SpatialEarlyReflectionsError::NonFiniteValue { field: axis });
            }
            if !(MIN_ROOM_DIMENSION_M..=MAX_ROOM_DIMENSION_M).contains(&value) {
                return Err(SpatialEarlyReflectionsError::InvalidRoomDimension { axis, value });
            }
        }
        Ok(())
    }

    pub fn volume_m3(self) -> f64 {
        normalize_zero(self.width_x_m * self.length_y_m * self.height_z_m)
    }

    pub fn surface_area_m2(self) -> f64 {
        let yz = self.length_y_m * self.height_z_m;
        let xz = self.width_x_m * self.height_z_m;
        let xy = self.width_x_m * self.length_y_m;
        normalize_zero(2.0 * (yz + xz + xy))
    }

    pub fn face_area_m2(self, face: WallFace) -> f64 {
        let area = match face {
            WallFace::LeftXMin | WallFace::RightXMax => self.length_y_m * self.height_z_m,
            WallFace::BackYMin | WallFace::FrontYMax => self.width_x_m * self.height_z_m,
            WallFace::FloorZMin | WallFace::CeilingZMax => self.width_x_m * self.length_y_m,
        };
        normalize_zero(area)
    }

    pub fn validate_point(
        self,
        role: &'static str,
        point: Point3D,
    ) -> Result<(), SpatialEarlyReflectionsError> {
        point.validate(role)?;
        for (axis, value, limit) in [
            ("X", point.x, self.width_x_m),
            ("Y", point.y, self.length_y_m),
            ("Z", point.z, self.height_z_m),
        ] {
            if value < MIN_WALL_CLEARANCE_M || value > limit - MIN_WALL_CLEARANCE_M {
                return Err(SpatialEarlyReflectionsError::PointOutOfBounds {
                    role,
                    axis,
                    value,
                    limit,
                });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AbsorptionSpectrum {
    pub bands: [f64; OCTAVE_BAND_COUNT],
}

impl AbsorptionSpectrum {
    pub fn band_frequencies_hz() -> [f64; OCTAVE_BAND_COUNT] {
        OCTAVE_BAND_FREQS_HZ
    }

    pub fn new(bands: [f64; OCTAVE_BAND_COUNT]) -> Result<Self, SpatialEarlyReflectionsError> {
        let normalized = [
            require_finite("125Hz 吸声系数", bands[0])?,
            require_finite("250Hz 吸声系数", bands[1])?,
            require_finite("500Hz 吸声系数", bands[2])?,
            require_finite("1000Hz 吸声系数", bands[3])?,
            require_finite("2000Hz 吸声系数", bands[4])?,
            require_finite("4000Hz 吸声系数", bands[5])?,
        ];
        let spectrum = Self { bands: normalized };
        spectrum.validate(WallFace::LeftXMin)?;
        Ok(spectrum)
    }

    pub fn uniform(alpha: f64) -> Result<Self, SpatialEarlyReflectionsError> {
        let a = require_finite("统一吸声系数", alpha)?;
        Self::new([a; OCTAVE_BAND_COUNT])
    }

    pub fn validate(self, wall: WallFace) -> Result<(), SpatialEarlyReflectionsError> {
        for (band_index, &value) in self.bands.iter().enumerate() {
            if !value.is_finite() || !(MIN_ABSORPTION..=MAX_ABSORPTION).contains(&value) {
                return Err(SpatialEarlyReflectionsError::InvalidAbsorption {
                    wall,
                    band_index,
                    value,
                });
            }
        }
        Ok(())
    }

    pub fn mean_absorption(self) -> f64 {
        let sum: f64 = self.bands.iter().copied().sum();
        normalize_zero(sum / (OCTAVE_BAND_COUNT as f64))
    }

    pub fn reflection_gains(self) -> [f64; OCTAVE_BAND_COUNT] {
        let mut out = [0.0; OCTAVE_BAND_COUNT];
        for (dst, &alpha) in out.iter_mut().zip(self.bands.iter()) {
            *dst = normalize_zero((1.0 - alpha).max(0.0).sqrt());
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomAbsorptionProfile {
    pub walls: [AbsorptionSpectrum; 6],
}

impl RoomAbsorptionProfile {
    pub fn uniform(alpha: f64) -> Result<Self, SpatialEarlyReflectionsError> {
        let spectrum = AbsorptionSpectrum::uniform(alpha)?;
        Ok(Self {
            walls: [spectrum; 6],
        })
    }

    pub fn from_presets(presets: [WallMaterialPreset; 6]) -> Self {
        Self {
            walls: [
                presets[0].absorption_spectrum(),
                presets[1].absorption_spectrum(),
                presets[2].absorption_spectrum(),
                presets[3].absorption_spectrum(),
                presets[4].absorption_spectrum(),
                presets[5].absorption_spectrum(),
            ],
        }
    }

    pub fn studio_default() -> Self {
        Self::from_presets([
            WallMaterialPreset::WoodPanel,
            WallMaterialPreset::WoodPanel,
            WallMaterialPreset::AcousticFoam,
            WallMaterialPreset::Plasterboard,
            WallMaterialPreset::CarpetedFloor,
            WallMaterialPreset::AcousticFoam,
        ])
    }

    pub fn wall(self, face: WallFace) -> AbsorptionSpectrum {
        self.walls[face.index()]
    }

    pub fn set_wall(
        &mut self,
        face: WallFace,
        spectrum: AbsorptionSpectrum,
    ) -> Result<(), SpatialEarlyReflectionsError> {
        spectrum.validate(face)?;
        self.walls[face.index()] = spectrum;
        Ok(())
    }

    pub fn validate(self) -> Result<(), SpatialEarlyReflectionsError> {
        for face in ALL_WALL_FACES {
            self.walls[face.index()].validate(face)?;
        }
        Ok(())
    }

    pub fn equivalent_absorption_area_m2(self, dims: RoomDimensions) -> f64 {
        let mut total = 0.0;
        for face in ALL_WALL_FACES {
            total += dims.face_area_m2(face) * self.walls[face.index()].mean_absorption();
        }
        normalize_zero(total)
    }

    pub fn mean_absorption(self, dims: RoomDimensions) -> f64 {
        let area = dims.surface_area_m2();
        if area <= 0.0 {
            return 0.0;
        }
        normalize_zero((self.equivalent_absorption_area_m2(dims) / area).clamp(0.0, 1.0))
    }

    pub fn sabine_rt60_s(self, dims: RoomDimensions) -> Result<f64, SpatialEarlyReflectionsError> {
        dims.validate()?;
        self.validate()?;
        let abs_area = self.equivalent_absorption_area_m2(dims);
        if abs_area <= MIN_DISTANCE_EPSILON_M {
            return Err(SpatialEarlyReflectionsError::ZeroAbsorptionForRt60);
        }
        Ok(normalize_zero(0.161 * dims.volume_m3() / abs_area))
    }

    pub fn eyring_rt60_s(self, dims: RoomDimensions) -> Result<f64, SpatialEarlyReflectionsError> {
        dims.validate()?;
        self.validate()?;
        let mean_alpha = self.mean_absorption(dims);
        if mean_alpha <= MIN_DISTANCE_EPSILON_M {
            return Err(SpatialEarlyReflectionsError::ZeroAbsorptionForRt60);
        }
        if mean_alpha >= 1.0 - MIN_DISTANCE_EPSILON_M {
            return Ok(0.0);
        }
        let denom = -dims.surface_area_m2() * (1.0 - mean_alpha).ln();
        Ok(normalize_zero(0.161 * dims.volume_m3() / denom))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EarlyReflectionConfig {
    pub dimensions: RoomDimensions,
    pub source: Point3D,
    pub listener: Point3D,
    pub absorption: RoomAbsorptionProfile,
    pub max_order: u8,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: f64,
    pub max_delay_ms: f64,
    pub include_direct_path: bool,
    pub max_reflections: usize,
}

impl EarlyReflectionConfig {
    pub fn studio_default(dimensions: RoomDimensions, source: Point3D, listener: Point3D) -> Self {
        Self {
            dimensions,
            source,
            listener,
            absorption: RoomAbsorptionProfile::studio_default(),
            max_order: 2,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            max_delay_ms: 120.0,
            include_direct_path: true,
            max_reflections: 256,
        }
    }

    pub fn validate(self) -> Result<(), SpatialEarlyReflectionsError> {
        self.dimensions.validate()?;
        self.dimensions.validate_point("声源", self.source)?;
        self.dimensions.validate_point("听音点", self.listener)?;
        self.absorption.validate()?;

        let direct_dist = self.source.distance_to(self.listener);
        if direct_dist < MIN_DISTANCE_EPSILON_M {
            return Err(SpatialEarlyReflectionsError::CoincidentSourceAndListener {
                distance_m: direct_dist,
            });
        }
        if self.max_order > MAX_REFLECTION_ORDER {
            return Err(SpatialEarlyReflectionsError::InvalidReflectionOrder {
                order: self.max_order,
                max_order: MAX_REFLECTION_ORDER,
            });
        }
        if !self.speed_of_sound_mps.is_finite()
            || !(SPEED_OF_SOUND_MIN_MPS..=SPEED_OF_SOUND_MAX_MPS).contains(&self.speed_of_sound_mps)
        {
            return Err(SpatialEarlyReflectionsError::InvalidSpeedOfSound {
                value: self.speed_of_sound_mps,
            });
        }
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(SpatialEarlyReflectionsError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.max_delay_ms.is_finite() || self.max_delay_ms <= 0.0 {
            return Err(SpatialEarlyReflectionsError::InvalidMaxDelayMs {
                value: self.max_delay_ms,
            });
        }
        if self.max_reflections == 0 || self.max_reflections > MAX_REFLECTIONS_LIMIT {
            return Err(SpatialEarlyReflectionsError::InvalidMaxReflections {
                value: self.max_reflections,
                max_allowed: MAX_REFLECTIONS_LIMIT,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReflectionTap {
    pub image_index: (i32, i32, i32),
    pub source_parity: (bool, bool, bool),
    pub image_position: Point3D,
    pub order: u8,
    pub bounce_counts: [u32; 6],
    pub distance_m: f64,
    pub delay_ms: f64,
    pub delay_samples: f64,
    pub distance_attenuation: f64,
    pub pressure_gain_bands: [f64; OCTAVE_BAND_COUNT],
    pub pressure_gain_broadband: f64,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EarlyReflectionPlan {
    pub direct_distance_m: f64,
    pub direct_delay_ms: f64,
    pub sabine_rt60_s: f64,
    pub eyring_rt60_s: f64,
    pub taps: Vec<ReflectionTap>,
}

impl EarlyReflectionPlan {
    pub fn first_order_taps(&self) -> Vec<&ReflectionTap> {
        self.taps.iter().filter(|tap| tap.order == 1).collect()
    }

    pub fn early_energy_ratio(&self) -> f64 {
        let mut energy = 0.0;
        for tap in &self.taps {
            if tap.order > 0 {
                energy += tap.pressure_gain_broadband * tap.pressure_gain_broadband;
            }
        }
        normalize_zero(energy)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SpatialEarlyReflectionsError {
    NonFiniteValue {
        field: &'static str,
    },
    InvalidRoomDimension {
        axis: &'static str,
        value: f64,
    },
    PointOutOfBounds {
        role: &'static str,
        axis: &'static str,
        value: f64,
        limit: f64,
    },
    CoincidentSourceAndListener {
        distance_m: f64,
    },
    InvalidAbsorption {
        wall: WallFace,
        band_index: usize,
        value: f64,
    },
    InvalidReflectionOrder {
        order: u8,
        max_order: u8,
    },
    InvalidSpeedOfSound {
        value: f64,
    },
    InvalidSampleRate {
        value: f64,
    },
    InvalidMaxDelayMs {
        value: f64,
    },
    InvalidMaxReflections {
        value: usize,
        max_allowed: usize,
    },
    ZeroAbsorptionForRt60,
}

impl SpatialEarlyReflectionsError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteValue { field } => {
                format!("{field}包含非法数值（NaN 或无穷大）")
            }
            Self::InvalidRoomDimension { axis, value } => {
                format!(
                    "房间 {axis} 轴尺寸 {value:.3} 米超出允许范围（{MIN_ROOM_DIMENSION_M}..={MAX_ROOM_DIMENSION_M} 米）"
                )
            }
            Self::PointOutOfBounds {
                role,
                axis,
                value,
                limit,
            } => {
                format!(
                    "{role}在 {axis} 轴坐标 {value:.3} 米越界，需保留至少 {MIN_WALL_CLEARANCE_M} 米墙距（房间上限 {limit:.3} 米）"
                )
            }
            Self::CoincidentSourceAndListener { distance_m } => {
                format!("声源与听音点距离过近（{distance_m:.6} 米），无法计算早期反射方向")
            }
            Self::InvalidAbsorption {
                wall,
                band_index,
                value,
            } => {
                let freq = OCTAVE_BAND_FREQS_HZ
                    .get(*band_index)
                    .copied()
                    .unwrap_or(0.0);
                format!(
                    "{}在 {freq:.0} Hz 频带的吸声系数 {value:.4} 超出合法区间 [0.0, 1.0]",
                    wall.label_zh()
                )
            }
            Self::InvalidReflectionOrder { order, max_order } => {
                format!("早期反射阶数 {order} 超出允许上限 {max_order}")
            }
            Self::InvalidSpeedOfSound { value } => {
                format!(
                    "声速 {value:.2} m/s 超出合法范围（{SPEED_OF_SOUND_MIN_MPS}..={SPEED_OF_SOUND_MAX_MPS} m/s）"
                )
            }
            Self::InvalidSampleRate { value } => {
                format!(
                    "采样率 {value:.1} Hz 超出合法范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidMaxDelayMs { value } => {
                format!("最大反射延迟窗口 {value:.3} ms 必须为有限正数")
            }
            Self::InvalidMaxReflections { value, max_allowed } => {
                format!("最大反射抽头数量 {value} 超出合法范围（1..={max_allowed}）")
            }
            Self::ZeroAbsorptionForRt60 => {
                "房间总吸声面积接近于零，无法计算 Sabine 或 Eyring 混响时间".to_string()
            }
        }
    }
}

impl fmt::Display for SpatialEarlyReflectionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for SpatialEarlyReflectionsError {}

fn axis_bounce_counts(n: i32, reflected: bool) -> (u32, u32) {
    if !reflected {
        let abs_n = n.unsigned_abs();
        (abs_n, abs_n)
    } else if n <= 0 {
        let min_bounces = (1 - n) as u32;
        let max_bounces = (-n) as u32;
        (min_bounces, max_bounces)
    } else {
        let min_bounces = (n - 1) as u32;
        let max_bounces = n as u32;
        (min_bounces, max_bounces)
    }
}

fn image_axis_coord(n: i32, reflected: bool, source_coord: f64, room_len: f64) -> f64 {
    let sign = if reflected { -1.0 } else { 1.0 };
    normalize_zero(2.0 * (n as f64) * room_len + sign * source_coord)
}

fn direction_angles_deg(listener: Point3D, target: Point3D) -> (f64, f64) {
    let dx = target.x - listener.x;
    let dy = target.y - listener.y;
    let dz = target.z - listener.z;
    let azimuth = normalize_zero(dx.atan2(dy).to_degrees());
    let horizontal = dx.hypot(dy);
    let elevation = normalize_zero(dz.atan2(horizontal).to_degrees());
    (azimuth, elevation)
}

pub fn compute_early_reflections(
    config: &EarlyReflectionConfig,
) -> Result<EarlyReflectionPlan, SpatialEarlyReflectionsError> {
    config.validate()?;

    let direct_distance_m = config.source.distance_to(config.listener);
    let direct_delay_ms = normalize_zero(direct_distance_m / config.speed_of_sound_mps * 1000.0);
    let sabine_rt60_s = config.absorption.sabine_rt60_s(config.dimensions)?;
    let eyring_rt60_s = config.absorption.eyring_rt60_s(config.dimensions)?;

    let wall_gains: [[f64; OCTAVE_BAND_COUNT]; 6] = [
        config.absorption.walls[0].reflection_gains(),
        config.absorption.walls[1].reflection_gains(),
        config.absorption.walls[2].reflection_gains(),
        config.absorption.walls[3].reflection_gains(),
        config.absorption.walls[4].reflection_gains(),
        config.absorption.walls[5].reflection_gains(),
    ];

    let order_limit = config.max_order as i32;
    let mut taps = Vec::new();

    for nx in -order_limit..=order_limit {
        for px in [false, true] {
            let (left_bounces, right_bounces) = axis_bounce_counts(nx, px);
            let order_x = left_bounces + right_bounces;
            if order_x > u32::from(config.max_order) {
                continue;
            }
            let img_x = image_axis_coord(nx, px, config.source.x, config.dimensions.width_x_m);

            for ny in -order_limit..=order_limit {
                for py in [false, true] {
                    let (back_bounces, front_bounces) = axis_bounce_counts(ny, py);
                    let order_xy = order_x + back_bounces + front_bounces;
                    if order_xy > u32::from(config.max_order) {
                        continue;
                    }
                    let img_y =
                        image_axis_coord(ny, py, config.source.y, config.dimensions.length_y_m);

                    for nz in -order_limit..=order_limit {
                        for pz in [false, true] {
                            let (floor_bounces, ceiling_bounces) = axis_bounce_counts(nz, pz);
                            let total_order = order_xy + floor_bounces + ceiling_bounces;
                            if total_order > u32::from(config.max_order) {
                                continue;
                            }
                            if total_order == 0 && !config.include_direct_path {
                                continue;
                            }

                            let img_z = image_axis_coord(
                                nz,
                                pz,
                                config.source.z,
                                config.dimensions.height_z_m,
                            );
                            let image_position = Point3D {
                                x: img_x,
                                y: img_y,
                                z: img_z,
                            };
                            let distance_m = image_position.distance_to(config.listener);
                            let delay_ms =
                                normalize_zero(distance_m / config.speed_of_sound_mps * 1000.0);
                            if delay_ms > config.max_delay_ms {
                                continue;
                            }

                            let delay_samples =
                                normalize_zero(delay_ms * 0.001 * config.sample_rate_hz);
                            let distance_attenuation = normalize_zero(
                                (direct_distance_m / distance_m.max(MIN_DISTANCE_EPSILON_M))
                                    .min(1.0),
                            );
                            let bounce_counts = [
                                left_bounces,
                                right_bounces,
                                back_bounces,
                                front_bounces,
                                floor_bounces,
                                ceiling_bounces,
                            ];

                            let mut pressure_gain_bands = [distance_attenuation; OCTAVE_BAND_COUNT];
                            for (wall_idx, &count) in bounce_counts.iter().enumerate() {
                                if count == 0 {
                                    continue;
                                }
                                let exponent = count as i32;
                                for (band_idx, gain) in pressure_gain_bands.iter_mut().enumerate() {
                                    *gain *= wall_gains[wall_idx][band_idx].powi(exponent);
                                }
                            }
                            let mut gain_sum = 0.0;
                            for gain in &mut pressure_gain_bands {
                                *gain = normalize_zero(*gain);
                                gain_sum += *gain;
                            }
                            let pressure_gain_broadband =
                                normalize_zero(gain_sum / (OCTAVE_BAND_COUNT as f64));
                            let (azimuth_deg, elevation_deg) =
                                direction_angles_deg(config.listener, image_position);

                            taps.push(ReflectionTap {
                                image_index: (nx, ny, nz),
                                source_parity: (px, py, pz),
                                image_position,
                                order: total_order as u8,
                                bounce_counts,
                                distance_m,
                                delay_ms,
                                delay_samples,
                                distance_attenuation,
                                pressure_gain_bands,
                                pressure_gain_broadband,
                                azimuth_deg,
                                elevation_deg,
                            });
                        }
                    }
                }
            }
        }
    }

    taps.sort_by(|a, b| {
        a.delay_ms
            .total_cmp(&b.delay_ms)
            .then_with(|| a.order.cmp(&b.order))
            .then_with(|| a.image_index.cmp(&b.image_index))
            .then_with(|| a.source_parity.cmp(&b.source_parity))
    });
    if taps.len() > config.max_reflections {
        taps.truncate(config.max_reflections);
    }

    Ok(EarlyReflectionPlan {
        direct_distance_m,
        direct_delay_ms,
        sabine_rt60_s,
        eyring_rt60_s,
        taps,
    })
}

#[cfg(test)]
mod tests;
