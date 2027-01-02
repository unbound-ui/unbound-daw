use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const WALL_COUNT: usize = 6;
const BAND_COUNT: usize = 7;
const MIN_ORDER: u8 = 1;
const MAX_ORDER: u8 = 3;
const MIN_DISTANCE_M: f64 = 1.0e-6;
const SABINE_CONSTANT: f64 = 0.161;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoomWall {
    LeftMinusX,
    RightPlusX,
    BackMinusY,
    FrontPlusY,
    FloorMinusZ,
    CeilingPlusZ,
}

impl RoomWall {
    pub fn all() -> [Self; WALL_COUNT] {
        [
            Self::LeftMinusX,
            Self::RightPlusX,
            Self::BackMinusY,
            Self::FrontPlusY,
            Self::FloorMinusZ,
            Self::CeilingPlusZ,
        ]
    }

    pub fn index(self) -> usize {
        match self {
            Self::LeftMinusX => 0,
            Self::RightPlusX => 1,
            Self::BackMinusY => 2,
            Self::FrontPlusY => 3,
            Self::FloorMinusZ => 4,
            Self::CeilingPlusZ => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LeftMinusX => "左墙（-X）",
            Self::RightPlusX => "右墙（+X）",
            Self::BackMinusY => "后墙（-Y）",
            Self::FrontPlusY => "前墙（+Y）",
            Self::FloorMinusZ => "地面（-Z）",
            Self::CeilingPlusZ => "天花板（+Z）",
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
    Hz8000,
}

impl FrequencyBand {
    pub fn all() -> [Self; BAND_COUNT] {
        [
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
        match self {
            Self::Hz125 => 0,
            Self::Hz250 => 1,
            Self::Hz500 => 2,
            Self::Hz1000 => 3,
            Self::Hz2000 => 4,
            Self::Hz4000 => 5,
            Self::Hz8000 => 6,
        }
    }

    pub fn center_hz(self) -> f64 {
        match self {
            Self::Hz125 => 125.0,
            Self::Hz250 => 250.0,
            Self::Hz500 => 500.0,
            Self::Hz1000 => 1000.0,
            Self::Hz2000 => 2000.0,
            Self::Hz4000 => 4000.0,
            Self::Hz8000 => 8000.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WallMaterialPreset {
    Concrete,
    Brick,
    Drywall,
    WoodPanel,
    Glass,
    Carpet,
    HeavyCurtain,
    AcousticFoam,
}

impl WallMaterialPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Concrete => "混凝土",
            Self::Brick => "砖墙",
            Self::Drywall => "石膏板",
            Self::WoodPanel => "木饰面",
            Self::Glass => "玻璃",
            Self::Carpet => "地毯",
            Self::HeavyCurtain => "厚重窗帘",
            Self::AcousticFoam => "吸声海绵",
        }
    }

    pub fn absorption_spectrum(self) -> BandAbsorption {
        let coefficients = match self {
            Self::Concrete => [0.01, 0.01, 0.02, 0.02, 0.02, 0.03, 0.04],
            Self::Brick => [0.03, 0.03, 0.03, 0.04, 0.05, 0.07, 0.08],
            Self::Drywall => [0.29, 0.10, 0.05, 0.04, 0.07, 0.09, 0.10],
            Self::WoodPanel => [0.28, 0.22, 0.17, 0.09, 0.10, 0.11, 0.12],
            Self::Glass => [0.35, 0.25, 0.18, 0.12, 0.07, 0.04, 0.04],
            Self::Carpet => [0.02, 0.06, 0.14, 0.37, 0.60, 0.65, 0.70],
            Self::HeavyCurtain => [0.14, 0.35, 0.55, 0.72, 0.70, 0.65, 0.60],
            Self::AcousticFoam => [0.12, 0.30, 0.68, 0.85, 0.90, 0.92, 0.94],
        };
        BandAbsorption { coefficients }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandAbsorption {
    pub coefficients: [f64; BAND_COUNT],
}

impl BandAbsorption {
    pub fn new(coefficients: [f64; BAND_COUNT]) -> Result<Self, EarlyReflectionSpecError> {
        let spectrum = Self { coefficients };
        spectrum.validate()?;
        Ok(spectrum)
    }

    pub fn validate(&self) -> Result<(), EarlyReflectionSpecError> {
        for &alpha in &self.coefficients {
            if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
                return Err(EarlyReflectionSpecError::InvalidAbsorptionCoefficient);
            }
        }
        Ok(())
    }

    pub fn absorption_at(&self, band: FrequencyBand) -> f64 {
        self.coefficients[band.index()]
    }

    pub fn reflection_factor(&self, band: FrequencyBand) -> f64 {
        let alpha = self.absorption_at(band).clamp(0.0, 1.0);
        (1.0 - alpha).sqrt()
    }

    pub fn mean_absorption(&self) -> f64 {
        let sum: f64 = self.coefficients.iter().copied().sum();
        sum / (BAND_COUNT as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallAbsorptionMatrix {
    pub walls: [BandAbsorption; WALL_COUNT],
}

impl WallAbsorptionMatrix {
    pub fn uniform(preset: WallMaterialPreset) -> Self {
        let spec = preset.absorption_spectrum();
        Self {
            walls: [spec; WALL_COUNT],
        }
    }

    pub fn from_presets(presets: [WallMaterialPreset; WALL_COUNT]) -> Self {
        let mut walls = [WallMaterialPreset::Concrete.absorption_spectrum(); WALL_COUNT];
        for idx in 0..WALL_COUNT {
            walls[idx] = presets[idx].absorption_spectrum();
        }
        Self { walls }
    }

    pub fn set_wall(
        &mut self,
        wall: RoomWall,
        absorption: BandAbsorption,
    ) -> Result<(), EarlyReflectionSpecError> {
        absorption.validate()?;
        self.walls[wall.index()] = absorption;
        Ok(())
    }

    pub fn get_wall(&self, wall: RoomWall) -> BandAbsorption {
        self.walls[wall.index()]
    }

    pub fn validate(&self) -> Result<(), EarlyReflectionSpecError> {
        for wall in &self.walls {
            wall.validate()?;
        }
        Ok(())
    }

    pub fn path_attenuation(&self, bounces: [u8; WALL_COUNT], band: FrequencyBand) -> f64 {
        let mut factor = 1.0_f64;
        for wall_idx in 0..WALL_COUNT {
            let count = bounces[wall_idx];
            if count > 0 {
                let single = self.walls[wall_idx].reflection_factor(band);
                factor *= single.powi(i32::from(count));
            }
        }
        sanitize_zero(factor)
    }

    pub fn path_attenuation_all_bands(&self, bounces: [u8; WALL_COUNT]) -> [f64; BAND_COUNT] {
        let mut out = [0.0_f64; BAND_COUNT];
        for band in FrequencyBand::all() {
            out[band.index()] = self.path_attenuation(bounces, band);
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomVec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl RoomVec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self {
            x: sanitize_zero(x),
            y: sanitize_zero(y),
            z: sanitize_zero(z),
        }
    }

    pub fn is_finite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = other.x - self.x;
        let dy = other.y - self.y;
        let dz = other.z - self.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomDimensions {
    pub length_x: f64,
    pub depth_y: f64,
    pub height_z: f64,
}

impl RoomDimensions {
    pub fn validate(&self) -> Result<(), EarlyReflectionSpecError> {
        if !self.length_x.is_finite()
            || !self.depth_y.is_finite()
            || !self.height_z.is_finite()
            || self.length_x <= 0.0
            || self.depth_y <= 0.0
            || self.height_z <= 0.0
        {
            return Err(EarlyReflectionSpecError::InvalidRoomDimensions);
        }
        Ok(())
    }

    pub fn contains_interior(&self, point: RoomVec3) -> bool {
        point.is_finite()
            && point.x > 0.0
            && point.x < self.length_x
            && point.y > 0.0
            && point.y < self.depth_y
            && point.z > 0.0
            && point.z < self.height_z
    }

    pub fn volume_m3(&self) -> f64 {
        self.length_x * self.depth_y * self.height_z
    }

    pub fn surface_area_m2(&self) -> f64 {
        2.0 * (self.length_x * self.depth_y
            + self.length_x * self.height_z
            + self.depth_y * self.height_z)
    }

    pub fn sabine_rt60_seconds(
        &self,
        matrix: &WallAbsorptionMatrix,
        band: FrequencyBand,
    ) -> Result<f64, EarlyReflectionSpecError> {
        self.validate()?;
        matrix.validate()?;
        let area_x = self.depth_y * self.height_z;
        let area_y = self.length_x * self.height_z;
        let area_z = self.length_x * self.depth_y;
        let equivalent_area = area_x * matrix.get_wall(RoomWall::LeftMinusX).absorption_at(band)
            + area_x * matrix.get_wall(RoomWall::RightPlusX).absorption_at(band)
            + area_y * matrix.get_wall(RoomWall::BackMinusY).absorption_at(band)
            + area_y * matrix.get_wall(RoomWall::FrontPlusY).absorption_at(band)
            + area_z * matrix.get_wall(RoomWall::FloorMinusZ).absorption_at(band)
            + area_z * matrix.get_wall(RoomWall::CeilingPlusZ).absorption_at(band);
        if equivalent_area <= 0.0 {
            return Err(EarlyReflectionSpecError::ZeroAcousticAbsorption);
        }
        Ok(SABINE_CONSTANT * self.volume_m3() / equivalent_area)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageSourceConfig {
    pub room: RoomDimensions,
    pub source: RoomVec3,
    pub listener: RoomVec3,
    pub max_order: u8,
    pub sample_rate_hz: f64,
    pub speed_of_sound_mps: f64,
    pub reference_distance_m: f64,
    pub include_direct: bool,
    pub wall_materials: WallAbsorptionMatrix,
}

impl ImageSourceConfig {
    pub fn validate(&self) -> Result<(), EarlyReflectionSpecError> {
        self.room.validate()?;
        if !self.source.is_finite() || !self.room.contains_interior(self.source) {
            return Err(EarlyReflectionSpecError::SourceOutOfRoom);
        }
        if !self.listener.is_finite() || !self.room.contains_interior(self.listener) {
            return Err(EarlyReflectionSpecError::ListenerOutOfRoom);
        }
        if !(MIN_ORDER..=MAX_ORDER).contains(&self.max_order) {
            return Err(EarlyReflectionSpecError::InvalidReflectionOrder);
        }
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(EarlyReflectionSpecError::InvalidSampleRate);
        }
        if !self.speed_of_sound_mps.is_finite() || self.speed_of_sound_mps <= 0.0 {
            return Err(EarlyReflectionSpecError::InvalidSpeedOfSound);
        }
        if !self.reference_distance_m.is_finite() || self.reference_distance_m <= 0.0 {
            return Err(EarlyReflectionSpecError::InvalidReferenceDistance);
        }
        self.wall_materials.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImageSourceIndex {
    pub nx: i8,
    pub ny: i8,
    pub nz: i8,
    pub px: u8,
    pub py: u8,
    pub pz: u8,
}

impl ImageSourceIndex {
    pub fn axis_bounces(cell: i8, parity: u8) -> (u8, u8) {
        let cell_i16 = i16::from(cell);
        let parity_i16 = i16::from(parity);
        let neg = (cell_i16 - parity_i16).unsigned_abs() as u8;
        let pos = cell_i16.unsigned_abs() as u8;
        (neg, pos)
    }

    pub fn wall_bounces(&self) -> [u8; WALL_COUNT] {
        let (x_neg, x_pos) = Self::axis_bounces(self.nx, self.px);
        let (y_neg, y_pos) = Self::axis_bounces(self.ny, self.py);
        let (z_neg, z_pos) = Self::axis_bounces(self.nz, self.pz);
        [x_neg, x_pos, y_neg, y_pos, z_neg, z_pos]
    }

    pub fn order(&self) -> u8 {
        let bounces = self.wall_bounces();
        let mut total: u8 = 0;
        for &count in &bounces {
            total = total.saturating_add(count);
        }
        total
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarlyReflectionEntry {
    pub index: ImageSourceIndex,
    pub order: u8,
    pub image_position: RoomVec3,
    pub distance_m: f64,
    pub arrival_time_ms: f64,
    pub arrival_samples: f64,
    pub arrival_sample_index: usize,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub inverse_distance_gain: f64,
    pub wall_bounces: [u8; WALL_COUNT],
    pub band_reflection_factors: [f64; BAND_COUNT],
    pub band_gains: [f64; BAND_COUNT],
    pub broadband_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionMatrix {
    pub entries: Vec<EarlyReflectionEntry>,
    pub order_counts: BTreeMap<u8, usize>,
    pub wall_hit_totals: BTreeMap<RoomWall, usize>,
    pub direct_distance_m: f64,
    pub direct_delay_ms: f64,
    pub max_delay_ms: f64,
    pub energy_decay_by_band: [f64; BAND_COUNT],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EarlyReflectionSpecError {
    InvalidRoomDimensions,
    SourceOutOfRoom,
    ListenerOutOfRoom,
    InvalidReflectionOrder,
    InvalidSampleRate,
    InvalidSpeedOfSound,
    InvalidReferenceDistance,
    InvalidAbsorptionCoefficient,
    ZeroAcousticAbsorption,
}

impl EarlyReflectionSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidRoomDimensions => "房间三维尺寸必须为大于零的有限数值",
            Self::SourceOutOfRoom => "声源坐标必须位于房间内部（严禁贴墙或越界）",
            Self::ListenerOutOfRoom => "听音点坐标必须位于房间内部（严禁贴墙或越界）",
            Self::InvalidReflectionOrder => "镜像声源反射阶数仅支持 1 至 3 阶",
            Self::InvalidSampleRate => "采样率必须为大于零的有限数值",
            Self::InvalidSpeedOfSound => "声速必须为大于零的有限数值",
            Self::InvalidReferenceDistance => "参考距离必须为大于零的有限数值",
            Self::InvalidAbsorptionCoefficient => "墙面吸声系数必须为 [0.0, 1.0] 范围内的有限数值",
            Self::ZeroAcousticAbsorption => "房间总等效吸声面积为零，无法计算混响时间",
        }
    }
}

impl fmt::Display for EarlyReflectionSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

pub fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn compute_incident_direction_deg(listener: RoomVec3, target: RoomVec3) -> (f64, f64) {
    let dx = target.x - listener.x;
    let dy = target.y - listener.y;
    let dz = target.z - listener.z;
    let horizontal = (dx * dx + dy * dy).sqrt();
    let azimuth_deg = if horizontal <= MIN_DISTANCE_M {
        0.0
    } else {
        dx.atan2(dy).to_degrees()
    };
    let elevation_deg = if horizontal <= MIN_DISTANCE_M && dz.abs() <= MIN_DISTANCE_M {
        0.0
    } else {
        dz.atan2(horizontal).to_degrees()
    };
    (sanitize_zero(azimuth_deg), sanitize_zero(elevation_deg))
}

fn reflect_axis(source_coord: f64, room_length: f64, cell: i8, parity: u8) -> f64 {
    let sign = if parity == 0 { 1.0 } else { -1.0 };
    let reflected = sign * source_coord + 2.0 * f64::from(cell) * room_length;
    sanitize_zero(reflected)
}

pub fn enumerate_image_sources(
    config: &ImageSourceConfig,
) -> Result<EarlyReflectionMatrix, EarlyReflectionSpecError> {
    config.validate()?;

    let max_order = config.max_order;
    let cell_limit = i8::try_from(max_order).unwrap_or(MAX_ORDER as i8);
    let mut visited = BTreeSet::new();
    let mut entries = Vec::new();
    let mut order_counts = BTreeMap::new();
    let mut wall_hit_totals = BTreeMap::new();
    for wall in RoomWall::all() {
        wall_hit_totals.insert(wall, 0_usize);
    }

    let direct_distance_m = config
        .listener
        .distance_to(config.source)
        .max(MIN_DISTANCE_M);
    let direct_delay_ms = direct_distance_m / config.speed_of_sound_mps * 1000.0;

    for nx in -cell_limit..=cell_limit {
        for ny in -cell_limit..=cell_limit {
            for nz in -cell_limit..=cell_limit {
                for px in 0_u8..=1_u8 {
                    for py in 0_u8..=1_u8 {
                        for pz in 0_u8..=1_u8 {
                            let idx = ImageSourceIndex {
                                nx,
                                ny,
                                nz,
                                px,
                                py,
                                pz,
                            };
                            let order = idx.order();
                            if order > max_order {
                                continue;
                            }
                            if order == 0 && !config.include_direct {
                                continue;
                            }
                            if !visited.insert(idx) {
                                continue;
                            }

                            let image_position = RoomVec3::new(
                                reflect_axis(config.source.x, config.room.length_x, nx, px),
                                reflect_axis(config.source.y, config.room.depth_y, ny, py),
                                reflect_axis(config.source.z, config.room.height_z, nz, pz),
                            );
                            let distance_m = config
                                .listener
                                .distance_to(image_position)
                                .max(MIN_DISTANCE_M);
                            let arrival_time_s = distance_m / config.speed_of_sound_mps;
                            let arrival_time_ms = sanitize_zero(arrival_time_s * 1000.0);
                            let arrival_samples =
                                sanitize_zero(arrival_time_s * config.sample_rate_hz);
                            let arrival_sample_index = arrival_samples.round() as usize;
                            let (azimuth_deg, elevation_deg) =
                                compute_incident_direction_deg(config.listener, image_position);
                            let inverse_distance_gain =
                                sanitize_zero(config.reference_distance_m / distance_m);
                            let wall_bounces = idx.wall_bounces();
                            let band_reflection_factors = config
                                .wall_materials
                                .path_attenuation_all_bands(wall_bounces);
                            let mut band_gains = [0.0_f64; BAND_COUNT];
                            let mut gain_sum = 0.0_f64;
                            for band_idx in 0..BAND_COUNT {
                                let gain = sanitize_zero(
                                    inverse_distance_gain * band_reflection_factors[band_idx],
                                );
                                band_gains[band_idx] = gain;
                                gain_sum += gain;
                            }
                            let broadband_gain = sanitize_zero(gain_sum / (BAND_COUNT as f64));

                            *order_counts.entry(order).or_insert(0_usize) += 1;
                            for wall in RoomWall::all() {
                                let hits = usize::from(wall_bounces[wall.index()]);
                                *wall_hit_totals.entry(wall).or_insert(0_usize) += hits;
                            }

                            entries.push(EarlyReflectionEntry {
                                index: idx,
                                order,
                                image_position,
                                distance_m,
                                arrival_time_ms,
                                arrival_samples,
                                arrival_sample_index,
                                azimuth_deg,
                                elevation_deg,
                                inverse_distance_gain,
                                wall_bounces,
                                band_reflection_factors,
                                band_gains,
                                broadband_gain,
                            });
                        }
                    }
                }
            }
        }
    }

    entries.sort_by(|left, right| {
        left.arrival_time_ms
            .total_cmp(&right.arrival_time_ms)
            .then_with(|| left.order.cmp(&right.order))
            .then_with(|| left.index.cmp(&right.index))
    });

    let max_delay_ms = entries
        .last()
        .map(|entry| entry.arrival_time_ms)
        .unwrap_or(0.0);

    let mut energy_decay_by_band = [0.0_f64; BAND_COUNT];
    for entry in &entries {
        for band_idx in 0..BAND_COUNT {
            let g = entry.band_gains[band_idx];
            energy_decay_by_band[band_idx] += g * g;
        }
    }
    for value in &mut energy_decay_by_band {
        *value = sanitize_zero(*value);
    }

    Ok(EarlyReflectionMatrix {
        entries,
        order_counts,
        wall_hit_totals,
        direct_distance_m,
        direct_delay_ms,
        max_delay_ms,
        energy_decay_by_band,
    })
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

pub fn fnv1a_digest_matrix(matrix: &EarlyReflectionMatrix) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for entry in &matrix.entries {
        fnv1a_update_bytes(&mut hash, &[entry.order]);
        fnv1a_update_bytes(&mut hash, &entry.index.nx.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &entry.index.ny.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &entry.index.nz.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &[entry.index.px, entry.index.py, entry.index.pz]);
        fnv1a_update_bytes(&mut hash, &entry.distance_m.to_bits().to_le_bytes());
        fnv1a_update_bytes(&mut hash, &entry.arrival_time_ms.to_bits().to_le_bytes());
        fnv1a_update_bytes(&mut hash, &entry.azimuth_deg.to_bits().to_le_bytes());
        fnv1a_update_bytes(&mut hash, &entry.elevation_deg.to_bits().to_le_bytes());
        fnv1a_update_bytes(
            &mut hash,
            &entry.inverse_distance_gain.to_bits().to_le_bytes(),
        );
        fnv1a_update_bytes(&mut hash, &entry.wall_bounces);
        for &gain in &entry.band_gains {
            fnv1a_update_bytes(&mut hash, &gain.to_bits().to_le_bytes());
        }
    }
    hash
}

#[cfg(test)]
mod tests;
