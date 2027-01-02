use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrequencyBand {
    Hz125,
    Hz250,
    Hz500,
    Hz1000,
    Hz2000,
    Hz4000,
}

impl FrequencyBand {
    pub fn all() -> [FrequencyBand; 6] {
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

    pub fn label(self) -> &'static str {
        match self {
            FrequencyBand::Hz125 => "125 Hz",
            FrequencyBand::Hz250 => "250 Hz",
            FrequencyBand::Hz500 => "500 Hz",
            FrequencyBand::Hz1000 => "1000 Hz",
            FrequencyBand::Hz2000 => "2000 Hz",
            FrequencyBand::Hz4000 => "4000 Hz",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WallFace {
    NegX,
    PosX,
    NegY,
    PosY,
    NegZ,
    PosZ,
}

impl WallFace {
    pub fn all() -> [WallFace; 6] {
        [
            WallFace::NegX,
            WallFace::PosX,
            WallFace::NegY,
            WallFace::PosY,
            WallFace::NegZ,
            WallFace::PosZ,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            WallFace::NegX => "左墙(-X)",
            WallFace::PosX => "右墙(+X)",
            WallFace::NegY => "后墙(-Y)",
            WallFace::PosY => "前墙(+Y)",
            WallFace::NegZ => "地面(-Z)",
            WallFace::PosZ => "天花板(+Z)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WallMaterial {
    Concrete,
    WoodPanel,
    Carpet,
    Glass,
    AcousticFoam,
}

impl WallMaterial {
    pub fn all() -> [WallMaterial; 5] {
        [
            WallMaterial::Concrete,
            WallMaterial::WoodPanel,
            WallMaterial::Carpet,
            WallMaterial::Glass,
            WallMaterial::AcousticFoam,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            WallMaterial::Concrete => "混泥土",
            WallMaterial::WoodPanel => "木板",
            WallMaterial::Carpet => "地毯",
            WallMaterial::Glass => "玻璃",
            WallMaterial::AcousticFoam => "吸音棉",
        }
    }

    pub fn absorption_spectrum(self) -> AbsorptionSpectrum {
        let values = match self {
            WallMaterial::Concrete => [0.01, 0.01, 0.02, 0.02, 0.02, 0.03],
            WallMaterial::WoodPanel => [0.15, 0.11, 0.10, 0.07, 0.06, 0.07],
            WallMaterial::Carpet => [0.02, 0.06, 0.14, 0.37, 0.60, 0.65],
            WallMaterial::Glass => [0.18, 0.06, 0.04, 0.03, 0.02, 0.02],
            WallMaterial::AcousticFoam => [0.12, 0.32, 0.65, 0.85, 0.90, 0.92],
        };
        let mut coeffs = BTreeMap::new();
        for (band, value) in FrequencyBand::all().into_iter().zip(values) {
            coeffs.insert(band, value);
        }
        AbsorptionSpectrum { coeffs }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ReflectionSpecError {
    InvalidDimension {
        axis: &'static str,
        value_m: f64,
    },
    PointOutOfRoom {
        role: &'static str,
        x: f64,
        y: f64,
        z: f64,
    },
    InvalidAbsorptionCoefficient {
        band_hz: f64,
        value: f64,
    },
    MissingBandAbsorption {
        band_hz: f64,
    },
    MissingWallMaterial {
        face: &'static str,
    },
    InvalidSpeedOfSound {
        value_mps: f64,
    },
    InvalidMaxOrder {
        value: u8,
    },
    InvalidRayBudget {
        value: usize,
    },
    InvalidReferenceDistance {
        value_m: f64,
    },
    InvalidMaxDelayMs {
        value_ms: f64,
    },
    ZeroDistance,
    ZeroTotalAbsorption {
        band_hz: f64,
    },
}

impl fmt::Display for ReflectionSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReflectionSpecError::InvalidDimension { axis, value_m } => {
                write!(
                    f,
                    "房间尺寸非法：{axis} 轴长度必须为有限正数，当前值为 {value_m} 米"
                )
            }
            ReflectionSpecError::PointOutOfRoom { role, x, y, z } => {
                write!(
                    f,
                    "{role} 坐标越界：({x}, {y}, {z}) 不在房间内部或包含非有限值"
                )
            }
            ReflectionSpecError::InvalidAbsorptionCoefficient { band_hz, value } => {
                write!(
                    f,
                    "吸声系数非法：{band_hz} Hz 频段吸声系数必须位于 [0.0, 1.0]，当前值为 {value}"
                )
            }
            ReflectionSpecError::MissingBandAbsorption { band_hz } => {
                write!(f, "吸声谱不完整：缺少 {band_hz} Hz 频段的吸声系数")
            }
            ReflectionSpecError::MissingWallMaterial { face } => {
                write!(f, "房间墙面材料配置不完整：缺少 {face} 的吸声谱")
            }
            ReflectionSpecError::InvalidSpeedOfSound { value_mps } => {
                write!(
                    f,
                    "声速参数非法：必须为有限正数，当前值为 {value_mps} 米/秒"
                )
            }
            ReflectionSpecError::InvalidMaxOrder { value } => {
                write!(
                    f,
                    "反射阶数预算非法：最大反射阶数必须位于 1..=6，当前值为 {value}"
                )
            }
            ReflectionSpecError::InvalidRayBudget { value } => {
                write!(
                    f,
                    "声线数量预算非法：最大声线数必须大于 0，当前值为 {value}"
                )
            }
            ReflectionSpecError::InvalidReferenceDistance { value_m } => {
                write!(f, "参考距离非法：必须为有限正数，当前值为 {value_m} 米")
            }
            ReflectionSpecError::InvalidMaxDelayMs { value_ms } => {
                write!(
                    f,
                    "最大反射延迟非法：必须为有限正数，当前值为 {value_ms} 毫秒"
                )
            }
            ReflectionSpecError::ZeroDistance => {
                write!(f, "声线距离为零：无法计算逆平方衰减或到达角度")
            }
            ReflectionSpecError::ZeroTotalAbsorption { band_hz } => {
                write!(
                    f,
                    "总吸声量非法：{band_hz} Hz 频段总吸声面积为零，无法估算混响时间"
                )
            }
        }
    }
}

impl std::error::Error for ReflectionSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn distance_to(self, other: Vec3) -> f64 {
        let dx = other.x - self.x;
        let dy = other.y - self.y;
        let dz = other.z - self.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AbsorptionSpectrum {
    coeffs: BTreeMap<FrequencyBand, f64>,
}

impl AbsorptionSpectrum {
    pub fn from_map(coeffs: BTreeMap<FrequencyBand, f64>) -> Result<Self, ReflectionSpecError> {
        let spectrum = Self { coeffs };
        spectrum.validate()?;
        Ok(spectrum)
    }

    pub fn from_array(values: [f64; 6]) -> Result<Self, ReflectionSpecError> {
        let mut coeffs = BTreeMap::new();
        for (band, value) in FrequencyBand::all().into_iter().zip(values) {
            coeffs.insert(band, value);
        }
        Self::from_map(coeffs)
    }

    pub fn get(&self, band: FrequencyBand) -> Result<f64, ReflectionSpecError> {
        match self.coeffs.get(&band) {
            Some(&value) => Ok(value),
            None => Err(ReflectionSpecError::MissingBandAbsorption {
                band_hz: band.center_hz(),
            }),
        }
    }

    pub fn as_map(&self) -> &BTreeMap<FrequencyBand, f64> {
        &self.coeffs
    }

    pub fn validate(&self) -> Result<(), ReflectionSpecError> {
        for band in FrequencyBand::all() {
            let value = self.get(band)?;
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(ReflectionSpecError::InvalidAbsorptionCoefficient {
                    band_hz: band.center_hz(),
                    value,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomDimensions {
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
}

impl RoomDimensions {
    pub fn new(length_m: f64, width_m: f64, height_m: f64) -> Result<Self, ReflectionSpecError> {
        let dims = Self {
            length_m,
            width_m,
            height_m,
        };
        dims.validate()?;
        Ok(dims)
    }

    pub fn validate(&self) -> Result<(), ReflectionSpecError> {
        if !self.length_m.is_finite() || self.length_m <= 0.0 {
            return Err(ReflectionSpecError::InvalidDimension {
                axis: "X",
                value_m: self.length_m,
            });
        }
        if !self.width_m.is_finite() || self.width_m <= 0.0 {
            return Err(ReflectionSpecError::InvalidDimension {
                axis: "Y",
                value_m: self.width_m,
            });
        }
        if !self.height_m.is_finite() || self.height_m <= 0.0 {
            return Err(ReflectionSpecError::InvalidDimension {
                axis: "Z",
                value_m: self.height_m,
            });
        }
        Ok(())
    }

    pub fn volume_m3(&self) -> f64 {
        self.length_m * self.width_m * self.height_m
    }

    pub fn face_area_m2(&self, face: WallFace) -> f64 {
        match face {
            WallFace::NegX | WallFace::PosX => self.width_m * self.height_m,
            WallFace::NegY | WallFace::PosY => self.length_m * self.height_m,
            WallFace::NegZ | WallFace::PosZ => self.length_m * self.width_m,
        }
    }

    pub fn total_surface_area_m2(&self) -> f64 {
        2.0 * (self.length_m * self.width_m
            + self.length_m * self.height_m
            + self.width_m * self.height_m)
    }

    pub fn contains_point(&self, point: Vec3) -> bool {
        point.is_finite()
            && point.x >= 0.0
            && point.x <= self.length_m
            && point.y >= 0.0
            && point.y <= self.width_m
            && point.z >= 0.0
            && point.z <= self.height_m
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReverberationReport {
    pub sabine_rt60_s: BTreeMap<FrequencyBand, f64>,
    pub eyring_rt60_s: BTreeMap<FrequencyBand, f64>,
    pub mean_absorption: BTreeMap<FrequencyBand, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomAcoustics {
    pub dimensions: RoomDimensions,
    materials: BTreeMap<WallFace, AbsorptionSpectrum>,
}

impl RoomAcoustics {
    pub fn new(
        dimensions: RoomDimensions,
        materials: BTreeMap<WallFace, AbsorptionSpectrum>,
    ) -> Result<Self, ReflectionSpecError> {
        dimensions.validate()?;
        for face in WallFace::all() {
            match materials.get(&face) {
                Some(spectrum) => spectrum.validate()?,
                None => {
                    return Err(ReflectionSpecError::MissingWallMaterial { face: face.label() });
                }
            }
        }
        Ok(Self {
            dimensions,
            materials,
        })
    }

    pub fn uniform_material(
        dimensions: RoomDimensions,
        material: WallMaterial,
    ) -> Result<Self, ReflectionSpecError> {
        let mut materials = BTreeMap::new();
        let spectrum = material.absorption_spectrum();
        for face in WallFace::all() {
            materials.insert(face, spectrum.clone());
        }
        Self::new(dimensions, materials)
    }

    pub fn material_for(&self, face: WallFace) -> Result<&AbsorptionSpectrum, ReflectionSpecError> {
        self.materials
            .get(&face)
            .ok_or(ReflectionSpecError::MissingWallMaterial { face: face.label() })
    }

    pub fn total_absorption_area_m2(
        &self,
        band: FrequencyBand,
    ) -> Result<f64, ReflectionSpecError> {
        let mut total = 0.0;
        for face in WallFace::all() {
            let alpha = self.material_for(face)?.get(band)?;
            total += self.dimensions.face_area_m2(face) * alpha;
        }
        Ok(total)
    }

    pub fn mean_absorption_coeff(&self, band: FrequencyBand) -> Result<f64, ReflectionSpecError> {
        let total = self.total_absorption_area_m2(band)?;
        let surface = self.dimensions.total_surface_area_m2();
        Ok(total / surface)
    }

    pub fn sabine_rt60_s(&self, band: FrequencyBand) -> Result<f64, ReflectionSpecError> {
        let absorption_area = self.total_absorption_area_m2(band)?;
        if absorption_area <= 0.0 {
            return Err(ReflectionSpecError::ZeroTotalAbsorption {
                band_hz: band.center_hz(),
            });
        }
        Ok(0.161 * self.dimensions.volume_m3() / absorption_area)
    }

    pub fn eyring_rt60_s(&self, band: FrequencyBand) -> Result<f64, ReflectionSpecError> {
        let mean_alpha = self.mean_absorption_coeff(band)?;
        if mean_alpha <= 0.0 {
            return Err(ReflectionSpecError::ZeroTotalAbsorption {
                band_hz: band.center_hz(),
            });
        }
        if mean_alpha >= 1.0 {
            return Ok(0.0);
        }
        let surface = self.dimensions.total_surface_area_m2();
        let denominator = -surface * (1.0 - mean_alpha).ln();
        Ok(0.161 * self.dimensions.volume_m3() / denominator)
    }

    pub fn rt60_report(&self) -> Result<ReverberationReport, ReflectionSpecError> {
        let mut sabine_rt60_s = BTreeMap::new();
        let mut eyring_rt60_s = BTreeMap::new();
        let mut mean_absorption = BTreeMap::new();
        for band in FrequencyBand::all() {
            sabine_rt60_s.insert(band, self.sabine_rt60_s(band)?);
            eyring_rt60_s.insert(band, self.eyring_rt60_s(band)?);
            mean_absorption.insert(band, self.mean_absorption_coeff(band)?);
        }
        Ok(ReverberationReport {
            sabine_rt60_s,
            eyring_rt60_s,
            mean_absorption,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayBudgetConfig {
    pub max_order: u8,
    pub max_rays: usize,
    pub max_delay_ms: f64,
    pub reference_distance_m: f64,
    pub speed_of_sound_mps: f64,
}

impl RayBudgetConfig {
    pub fn validate(&self) -> Result<(), ReflectionSpecError> {
        if self.max_order == 0 || self.max_order > 6 {
            return Err(ReflectionSpecError::InvalidMaxOrder {
                value: self.max_order,
            });
        }
        if self.max_rays == 0 {
            return Err(ReflectionSpecError::InvalidRayBudget {
                value: self.max_rays,
            });
        }
        if !self.max_delay_ms.is_finite() || self.max_delay_ms <= 0.0 {
            return Err(ReflectionSpecError::InvalidMaxDelayMs {
                value_ms: self.max_delay_ms,
            });
        }
        if !self.reference_distance_m.is_finite() || self.reference_distance_m <= 0.0 {
            return Err(ReflectionSpecError::InvalidReferenceDistance {
                value_m: self.reference_distance_m,
            });
        }
        if !self.speed_of_sound_mps.is_finite() || self.speed_of_sound_mps <= 0.0 {
            return Err(ReflectionSpecError::InvalidSpeedOfSound {
                value_mps: self.speed_of_sound_mps,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrivalDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionRay {
    pub image_index: (i32, i32, i32),
    pub order: u8,
    pub image_position: Vec3,
    pub distance_m: f64,
    pub delay_ms: f64,
    pub arrival: ArrivalDirection,
    pub face_bounces: BTreeMap<WallFace, u8>,
    pub distance_gain: f64,
    pub distance_attenuation_db: f64,
    pub band_energy: BTreeMap<FrequencyBand, f64>,
    pub band_attenuation_db: BTreeMap<FrequencyBand, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionTraceResult {
    pub rays: Vec<ReflectionRay>,
    pub order_counts: BTreeMap<u8, usize>,
    pub truncated_by_budget: bool,
    pub visited_faces: BTreeSet<WallFace>,
    pub aggregate_spectrum: BTreeMap<FrequencyBand, f64>,
}

fn mirror_axis(length_m: f64, coord_m: f64, index: i32) -> f64 {
    let n = f64::from(index);
    if index % 2 == 0 {
        n * length_m + coord_m
    } else {
        (n + 1.0) * length_m - coord_m
    }
}

pub fn compute_image_position(
    room: &RoomDimensions,
    source: Vec3,
    nx: i32,
    ny: i32,
    nz: i32,
) -> Vec3 {
    Vec3::new(
        mirror_axis(room.length_m, source.x, nx),
        mirror_axis(room.width_m, source.y, ny),
        mirror_axis(room.height_m, source.z, nz),
    )
}

fn split_axis_bounces(index: i32) -> (u8, u8) {
    let total = index.unsigned_abs() as u8;
    if index > 0 {
        ((total + 1) / 2, total / 2)
    } else if index < 0 {
        (total / 2, (total + 1) / 2)
    } else {
        (0, 0)
    }
}

pub fn compute_face_bounces(nx: i32, ny: i32, nz: i32) -> BTreeMap<WallFace, u8> {
    let (pos_x, neg_x) = split_axis_bounces(nx);
    let (pos_y, neg_y) = split_axis_bounces(ny);
    let (pos_z, neg_z) = split_axis_bounces(nz);
    let mut map = BTreeMap::new();
    map.insert(WallFace::NegX, neg_x);
    map.insert(WallFace::PosX, pos_x);
    map.insert(WallFace::NegY, neg_y);
    map.insert(WallFace::PosY, pos_y);
    map.insert(WallFace::NegZ, neg_z);
    map.insert(WallFace::PosZ, pos_z);
    map
}

pub fn compute_arrival_direction(
    listener: Vec3,
    image_pos: Vec3,
) -> Result<ArrivalDirection, ReflectionSpecError> {
    let dx = image_pos.x - listener.x;
    let dy = image_pos.y - listener.y;
    let dz = image_pos.z - listener.z;
    let dist_sq = dx * dx + dy * dy + dz * dz;
    if !dist_sq.is_finite() || dist_sq <= 0.0 {
        return Err(ReflectionSpecError::ZeroDistance);
    }
    let horiz = (dx * dx + dy * dy).sqrt();
    let azimuth_deg = dy.atan2(dx).to_degrees();
    let elevation_deg = dz.atan2(horiz).to_degrees();
    Ok(ArrivalDirection {
        azimuth_deg,
        elevation_deg,
    })
}

pub fn inverse_square_energy_gain(
    distance_m: f64,
    reference_distance_m: f64,
) -> Result<f64, ReflectionSpecError> {
    if !reference_distance_m.is_finite() || reference_distance_m <= 0.0 {
        return Err(ReflectionSpecError::InvalidReferenceDistance {
            value_m: reference_distance_m,
        });
    }
    if !distance_m.is_finite() || distance_m <= 0.0 {
        return Err(ReflectionSpecError::ZeroDistance);
    }
    let ratio = reference_distance_m / distance_m;
    let gain = ratio * ratio;
    Ok(gain.min(1.0))
}

pub fn count_theoretical_images_for_order(order: u8) -> usize {
    if order == 0 {
        1
    } else {
        let k = usize::from(order);
        4 * k * k + 2
    }
}

fn energy_to_attenuation_db(energy: f64) -> f64 {
    if energy <= 0.0 {
        f64::INFINITY
    } else {
        -10.0 * energy.log10()
    }
}

pub fn trace_early_reflections(
    room: &RoomAcoustics,
    source: Vec3,
    listener: Vec3,
    config: &RayBudgetConfig,
) -> Result<ReflectionTraceResult, ReflectionSpecError> {
    room.dimensions.validate()?;
    config.validate()?;
    if !room.dimensions.contains_point(source) {
        return Err(ReflectionSpecError::PointOutOfRoom {
            role: "声源",
            x: source.x,
            y: source.y,
            z: source.z,
        });
    }
    if !room.dimensions.contains_point(listener) {
        return Err(ReflectionSpecError::PointOutOfRoom {
            role: "听音点",
            x: listener.x,
            y: listener.y,
            z: listener.z,
        });
    }

    let mut rays = Vec::new();
    let max_i = i32::from(config.max_order);

    for order in 1..=config.max_order {
        let ord_i = i32::from(order);
        for nx in -max_i..=max_i {
            let rem_x = ord_i - nx.abs();
            if rem_x < 0 {
                continue;
            }
            for ny in -rem_x..=rem_x {
                let abs_z = rem_x - ny.abs();
                let z_candidates: [i32; 2] = if abs_z == 0 { [0, 0] } else { [-abs_z, abs_z] };
                let z_len = if abs_z == 0 { 1 } else { 2 };
                for &nz in &z_candidates[..z_len] {
                    let image_position =
                        compute_image_position(&room.dimensions, source, nx, ny, nz);
                    let distance_m = listener.distance_to(image_position);
                    if distance_m <= 0.0 {
                        return Err(ReflectionSpecError::ZeroDistance);
                    }
                    let delay_ms = distance_m / config.speed_of_sound_mps * 1000.0;
                    if delay_ms > config.max_delay_ms {
                        continue;
                    }
                    let arrival = compute_arrival_direction(listener, image_position)?;
                    let distance_gain =
                        inverse_square_energy_gain(distance_m, config.reference_distance_m)?;
                    let distance_attenuation_db = energy_to_attenuation_db(distance_gain);
                    let face_bounces = compute_face_bounces(nx, ny, nz);

                    let mut band_energy = BTreeMap::new();
                    let mut band_attenuation_db = BTreeMap::new();
                    for band in FrequencyBand::all() {
                        let mut energy = distance_gain;
                        for (face, &count) in &face_bounces {
                            if count > 0 {
                                let alpha = room.material_for(*face)?.get(band)?;
                                let reflection_factor = 1.0 - alpha;
                                energy *= reflection_factor.powi(i32::from(count));
                            }
                        }
                        band_energy.insert(band, energy);
                        band_attenuation_db.insert(band, energy_to_attenuation_db(energy));
                    }

                    rays.push(ReflectionRay {
                        image_index: (nx, ny, nz),
                        order,
                        image_position,
                        distance_m,
                        delay_ms,
                        arrival,
                        face_bounces,
                        distance_gain,
                        distance_attenuation_db,
                        band_energy,
                        band_attenuation_db,
                    });
                }
            }
        }
    }

    rays.sort_by(|a, b| {
        a.delay_ms
            .total_cmp(&b.delay_ms)
            .then_with(|| a.order.cmp(&b.order))
            .then_with(|| a.image_index.cmp(&b.image_index))
    });

    let truncated_by_budget = rays.len() > config.max_rays;
    if truncated_by_budget {
        rays.truncate(config.max_rays);
    }

    let mut order_counts = BTreeMap::new();
    let mut visited_faces = BTreeSet::new();
    let mut aggregate_spectrum = BTreeMap::new();
    for band in FrequencyBand::all() {
        aggregate_spectrum.insert(band, 0.0);
    }

    for ray in &rays {
        *order_counts.entry(ray.order).or_insert(0) += 1;
        for (face, &count) in &ray.face_bounces {
            if count > 0 {
                visited_faces.insert(*face);
            }
        }
        for band in FrequencyBand::all() {
            if let (Some(total), Some(&val)) = (
                aggregate_spectrum.get_mut(&band),
                ray.band_energy.get(&band),
            ) {
                *total += val;
            }
        }
    }

    Ok(ReflectionTraceResult {
        rays,
        order_counts,
        truncated_by_budget,
        visited_faces,
        aggregate_spectrum,
    })
}

#[cfg(test)]
mod tests;
