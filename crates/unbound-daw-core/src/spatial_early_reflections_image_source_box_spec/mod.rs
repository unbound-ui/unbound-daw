use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const DEFAULT_MAX_ORDER: u8 = 2;
const DEFAULT_MAX_DELAY_MS: f64 = 80.0;
const DEFAULT_MIN_WALL_CLEARANCE_M: f64 = 0.05;
const DEFAULT_MIN_SOURCE_LISTENER_DISTANCE_M: f64 = 0.1;
const DEFAULT_MIN_GAIN_LINEAR: f64 = 1.0e-4;
const DEFAULT_MAX_REFLECTIONS: usize = 32;
const SABINE_CONSTANT_METRIC: f64 = 0.161;
const FLOAT_TOLERANCE: f64 = 1.0e-6;
const DB_TOLERANCE: f64 = 1.0e-4;
const MAX_ROOM_EXTENT_M: f64 = 500.0;
const MIN_ROOM_EXTENT_M: f64 = 0.5;
const MIN_SPEED_OF_SOUND_MPS: f64 = 250.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 450.0;
const MAX_SUPPORTED_ORDER: u8 = 2;
const ALL_WALL_FACES: [WallFace; 6] = [
    WallFace::NegX,
    WallFace::PosX,
    WallFace::NegY,
    WallFace::PosY,
    WallFace::NegZ,
    WallFace::PosZ,
];

#[derive(Clone, Copy, Debug, PartialEq)]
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

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    pub fn midpoint(self, other: Self) -> Self {
        Self {
            x: (self.x + other.x) * 0.5,
            y: (self.y + other.y) * 0.5,
            z: (self.z + other.z) * 0.5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
        ALL_WALL_FACES
    }

    pub fn opposite(self) -> Self {
        match self {
            WallFace::NegX => WallFace::PosX,
            WallFace::PosX => WallFace::NegX,
            WallFace::NegY => WallFace::PosY,
            WallFace::PosY => WallFace::NegY,
            WallFace::NegZ => WallFace::PosZ,
            WallFace::PosZ => WallFace::NegZ,
        }
    }

    pub fn axis_index(self) -> usize {
        match self {
            WallFace::NegX | WallFace::PosX => 0,
            WallFace::NegY | WallFace::PosY => 1,
            WallFace::NegZ | WallFace::PosZ => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            WallFace::NegX => "左墙(-X)",
            WallFace::PosX => "右墙(+X)",
            WallFace::NegY => "前墙(-Y)",
            WallFace::PosY => "后墙(+Y)",
            WallFace::NegZ => "地面(-Z)",
            WallFace::PosZ => "天花板(+Z)",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WallAbsorption {
    pub coeffs: BTreeMap<WallFace, f64>,
}

impl WallAbsorption {
    pub fn uniform(alpha: f64) -> Self {
        let mut coeffs = BTreeMap::new();
        for face in ALL_WALL_FACES {
            coeffs.insert(face, alpha);
        }
        Self { coeffs }
    }

    pub fn from_map(coeffs: BTreeMap<WallFace, f64>) -> Self {
        Self { coeffs }
    }

    pub fn set(&mut self, face: WallFace, alpha: f64) {
        self.coeffs.insert(face, alpha);
    }

    pub fn get(&self, face: WallFace) -> Option<f64> {
        self.coeffs.get(&face).copied()
    }

    pub fn validate(&self) -> Result<(), EarlyReflectionError> {
        for face in ALL_WALL_FACES {
            let value = match self.coeffs.get(&face).copied() {
                Some(v) => v,
                None => {
                    return Err(EarlyReflectionError::InvalidAbsorption {
                        face,
                        value: f64::NAN,
                        message: format!("缺少墙面 {} 的吸声系数", face.label_zh()),
                    });
                }
            };
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(EarlyReflectionError::InvalidAbsorption {
                    face,
                    value,
                    message: format!(
                        "墙面 {} 吸声系数 {} 非法，必须在 [0.0, 1.0] 范围内",
                        face.label_zh(),
                        value
                    ),
                });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShoeboxRoom {
    pub width_x_m: f64,
    pub length_y_m: f64,
    pub height_z_m: f64,
    pub absorption: WallAbsorption,
}

impl ShoeboxRoom {
    pub fn new(
        width_x_m: f64,
        length_y_m: f64,
        height_z_m: f64,
        absorption: WallAbsorption,
    ) -> Self {
        Self {
            width_x_m,
            length_y_m,
            height_z_m,
            absorption,
        }
    }

    pub fn extent_on_axis(&self, axis: usize) -> f64 {
        match axis {
            0 => self.width_x_m,
            1 => self.length_y_m,
            _ => self.height_z_m,
        }
    }

    pub fn volume_m3(&self) -> f64 {
        self.width_x_m * self.length_y_m * self.height_z_m
    }

    pub fn face_area_m2(&self, face: WallFace) -> f64 {
        match face {
            WallFace::NegX | WallFace::PosX => self.length_y_m * self.height_z_m,
            WallFace::NegY | WallFace::PosY => self.width_x_m * self.height_z_m,
            WallFace::NegZ | WallFace::PosZ => self.width_x_m * self.length_y_m,
        }
    }

    pub fn surface_area_m2(&self) -> f64 {
        2.0 * (self.width_x_m * self.length_y_m
            + self.width_x_m * self.height_z_m
            + self.length_y_m * self.height_z_m)
    }

    pub fn validate(&self) -> Result<(), EarlyReflectionError> {
        let checks = [
            ("房间宽度(X)", self.width_x_m),
            ("房间长度(Y)", self.length_y_m),
            ("房间高度(Z)", self.height_z_m),
        ];
        for (label, value) in checks {
            if !value.is_finite() || !(MIN_ROOM_EXTENT_M..=MAX_ROOM_EXTENT_M).contains(&value) {
                return Err(EarlyReflectionError::InvalidDimension {
                    message: format!(
                        "{} 尺寸 {} 米非法，必须在 [{}, {}] 米范围内",
                        label, value, MIN_ROOM_EXTENT_M, MAX_ROOM_EXTENT_M
                    ),
                });
            }
        }
        self.absorption.validate()
    }

    pub fn equivalent_absorption_area_m2(&self) -> Result<f64, EarlyReflectionError> {
        self.validate()?;
        let mut total = 0.0;
        for face in ALL_WALL_FACES {
            let alpha = self.absorption.get(face).unwrap_or(0.0);
            total += self.face_area_m2(face) * alpha;
        }
        Ok(total)
    }

    pub fn sabine_rt60_s(&self) -> Result<f64, EarlyReflectionError> {
        let equiv = self.equivalent_absorption_area_m2()?;
        if equiv <= FLOAT_TOLERANCE {
            return Err(EarlyReflectionError::DegenerateGeometry {
                message: "等效吸声面积接近于零，无法计算赛宾混响时间 RT60".to_string(),
            });
        }
        Ok(SABINE_CONSTANT_METRIC * self.volume_m3() / equiv)
    }

    pub fn eyring_rt60_s(&self) -> Result<f64, EarlyReflectionError> {
        let equiv = self.equivalent_absorption_area_m2()?;
        let area = self.surface_area_m2();
        let mean_alpha = (equiv / area).clamp(0.0, 1.0);
        if mean_alpha <= FLOAT_TOLERANCE {
            return Err(EarlyReflectionError::DegenerateGeometry {
                message: "平均吸声系数接近于零，无法计算艾林混响时间 RT60".to_string(),
            });
        }
        if mean_alpha >= 1.0 - FLOAT_TOLERANCE {
            return Ok(0.0);
        }
        Ok(-SABINE_CONSTANT_METRIC * self.volume_m3() / (area * (1.0 - mean_alpha).ln()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EarlyReflectionSpec {
    pub sample_rate_hz: u32,
    pub speed_of_sound_mps: f64,
    pub max_order: u8,
    pub max_delay_ms: f64,
    pub min_wall_clearance_m: f64,
    pub min_source_listener_distance_m: f64,
    pub min_gain_linear: f64,
    pub max_reflections: usize,
}

impl Default for EarlyReflectionSpec {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            max_order: DEFAULT_MAX_ORDER,
            max_delay_ms: DEFAULT_MAX_DELAY_MS,
            min_wall_clearance_m: DEFAULT_MIN_WALL_CLEARANCE_M,
            min_source_listener_distance_m: DEFAULT_MIN_SOURCE_LISTENER_DISTANCE_M,
            min_gain_linear: DEFAULT_MIN_GAIN_LINEAR,
            max_reflections: DEFAULT_MAX_REFLECTIONS,
        }
    }
}

impl EarlyReflectionSpec {
    pub fn validate(&self) -> Result<(), EarlyReflectionError> {
        if self.sample_rate_hz == 0 {
            return Err(EarlyReflectionError::InvalidSpec {
                message: "采样率必须大于 0 Hz".to_string(),
            });
        }
        if !self.speed_of_sound_mps.is_finite()
            || !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&self.speed_of_sound_mps)
        {
            return Err(EarlyReflectionError::InvalidSpec {
                message: format!(
                    "声速 {} m/s 非法，必须在 [{}, {}] m/s 范围内",
                    self.speed_of_sound_mps, MIN_SPEED_OF_SOUND_MPS, MAX_SPEED_OF_SOUND_MPS
                ),
            });
        }
        if self.max_order == 0 || self.max_order > MAX_SUPPORTED_ORDER {
            return Err(EarlyReflectionError::InvalidSpec {
                message: format!(
                    "镜像反射最高阶数 {} 非法，仅支持 1..={} 阶",
                    self.max_order, MAX_SUPPORTED_ORDER
                ),
            });
        }
        if !self.max_delay_ms.is_finite() || self.max_delay_ms <= 0.0 {
            return Err(EarlyReflectionError::InvalidSpec {
                message: "最大早期反射延时必须为正有限数值".to_string(),
            });
        }
        if !self.min_wall_clearance_m.is_finite() || self.min_wall_clearance_m < 0.0 {
            return Err(EarlyReflectionError::InvalidSpec {
                message: "最小离墙间距必须为非负有限数值".to_string(),
            });
        }
        if !self.min_source_listener_distance_m.is_finite()
            || self.min_source_listener_distance_m <= 0.0
        {
            return Err(EarlyReflectionError::InvalidSpec {
                message: "最小声源与听者距离必须为正有限数值".to_string(),
            });
        }
        if !self.min_gain_linear.is_finite() || !(0.0..=1.0).contains(&self.min_gain_linear) {
            return Err(EarlyReflectionError::InvalidSpec {
                message: "最小线性增益阈值必须在 [0.0, 1.0] 范围内".to_string(),
            });
        }
        if self.max_reflections == 0 {
            return Err(EarlyReflectionError::InvalidSpec {
                message: "最大反射抽头数量必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EarlyReflectionTap {
    pub order: u8,
    pub wall_sequence: Vec<WallFace>,
    pub image_source_m: Vec3Meters,
    pub path_length_m: f64,
    pub delay_ms: f64,
    pub delay_samples: f64,
    pub relative_delay_ms: f64,
    pub reflection_energy_factor: f64,
    pub attenuation_amplitude: f64,
    pub gain_db: f64,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EarlyReflectionReport {
    pub direct_distance_m: f64,
    pub direct_delay_ms: f64,
    pub itdg_ms: Option<f64>,
    pub total_first_order: usize,
    pub total_second_order: usize,
    pub taps: Vec<EarlyReflectionTap>,
    pub wall_hit_counts: BTreeMap<WallFace, usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EarlyReflectionError {
    InvalidDimension {
        message: String,
    },
    InvalidAbsorption {
        face: WallFace,
        value: f64,
        message: String,
    },
    InvalidPosition {
        label: &'static str,
        message: String,
    },
    InvalidSpec {
        message: String,
    },
    DegenerateGeometry {
        message: String,
    },
    ValidationFailed {
        message: String,
    },
}

impl fmt::Display for EarlyReflectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EarlyReflectionError::InvalidDimension { message } => write!(f, "{}", message),
            EarlyReflectionError::InvalidAbsorption { message, .. } => write!(f, "{}", message),
            EarlyReflectionError::InvalidPosition { message, .. } => write!(f, "{}", message),
            EarlyReflectionError::InvalidSpec { message } => write!(f, "{}", message),
            EarlyReflectionError::DegenerateGeometry { message } => write!(f, "{}", message),
            EarlyReflectionError::ValidationFailed { message } => write!(f, "{}", message),
        }
    }
}

impl std::error::Error for EarlyReflectionError {}

pub fn validate_position_in_room(
    room: &ShoeboxRoom,
    pos: Vec3Meters,
    clearance_m: f64,
    label: &'static str,
) -> Result<(), EarlyReflectionError> {
    if !pos.is_finite() {
        return Err(EarlyReflectionError::InvalidPosition {
            label,
            message: format!("{} 坐标包含非有限数值", label),
        });
    }
    let bounds = [
        ("X", pos.x, room.width_x_m),
        ("Y", pos.y, room.length_y_m),
        ("Z", pos.z, room.height_z_m),
    ];
    for (axis, coord, extent) in bounds {
        if coord < clearance_m || coord > extent - clearance_m {
            return Err(EarlyReflectionError::InvalidPosition {
                label,
                message: format!(
                    "{} 的 {} 坐标 {} 米越界，需位于 [{}, {}] 米内",
                    label,
                    axis,
                    coord,
                    clearance_m,
                    extent - clearance_m
                ),
            });
        }
    }
    Ok(())
}

fn mirror_coord(coord: f64, extent: f64, index: i32) -> f64 {
    match index {
        0 => coord,
        1 => 2.0 * extent - coord,
        -1 => -coord,
        2 => 2.0 * extent + coord,
        -2 => -2.0 * extent + coord,
        _ => coord,
    }
}

fn axis_faces(axis: usize) -> (WallFace, WallFace) {
    match axis {
        0 => (WallFace::NegX, WallFace::PosX),
        1 => (WallFace::NegY, WallFace::PosY),
        _ => (WallFace::NegZ, WallFace::PosZ),
    }
}

fn axis_crossing_t(listener_c: f64, image_c: f64, plane_c: f64) -> f64 {
    let denom = image_c - listener_c;
    if denom.abs() <= FLOAT_TOLERANCE {
        return 1.0;
    }
    ((plane_c - listener_c) / denom).clamp(0.0, 1.0)
}

fn build_wall_sequence(
    room: &ShoeboxRoom,
    listener: Vec3Meters,
    image: Vec3Meters,
    indices: [i32; 3],
) -> Vec<WallFace> {
    let mut hits: Vec<(f64, WallFace)> = Vec::new();
    let listener_arr = [listener.x, listener.y, listener.z];
    let image_arr = [image.x, image.y, image.z];

    for axis in 0..3 {
        let idx = indices[axis];
        if idx == 0 {
            continue;
        }
        let extent = room.extent_on_axis(axis);
        let (neg_face, pos_face) = axis_faces(axis);
        match idx {
            1 => {
                let t = axis_crossing_t(listener_arr[axis], image_arr[axis], extent);
                hits.push((t, pos_face));
            }
            -1 => {
                let t = axis_crossing_t(listener_arr[axis], image_arr[axis], 0.0);
                hits.push((t, neg_face));
            }
            2 => {
                let t_pos = axis_crossing_t(listener_arr[axis], image_arr[axis], extent);
                let t_neg = axis_crossing_t(listener_arr[axis], image_arr[axis], 2.0 * extent);
                hits.push((t_pos, pos_face));
                hits.push((t_neg, neg_face));
            }
            -2 => {
                let t_neg = axis_crossing_t(listener_arr[axis], image_arr[axis], 0.0);
                let t_pos = axis_crossing_t(listener_arr[axis], image_arr[axis], -extent);
                hits.push((t_neg, neg_face));
                hits.push((t_pos, pos_face));
            }
            _ => {}
        }
    }

    hits.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    hits.into_iter().map(|(_, face)| face).collect()
}

fn reflection_angles_deg(listener: Vec3Meters, image: Vec3Meters) -> (f64, f64) {
    let dx = image.x - listener.x;
    let dy = image.y - listener.y;
    let dz = image.z - listener.z;
    let horiz = (dx * dx + dy * dy).sqrt();
    let azimuth_deg = dy.atan2(dx).to_degrees();
    let elevation_deg = dz.atan2(horiz).to_degrees();
    (azimuth_deg, elevation_deg)
}

fn energy_factor_for_sequence(room: &ShoeboxRoom, wall_sequence: &[WallFace]) -> f64 {
    let mut energy = 1.0;
    for &face in wall_sequence {
        let alpha = room.absorption.get(face).unwrap_or(1.0);
        energy *= (1.0 - alpha).clamp(0.0, 1.0);
    }
    energy
}

pub fn enumerate_image_indices(max_order: u8) -> Vec<[i32; 3]> {
    let mut out = Vec::new();
    let bound = max_order as i32;
    for nx in -bound..=bound {
        for ny in -bound..=bound {
            for nz in -bound..=bound {
                let order = nx.abs() + ny.abs() + nz.abs();
                if order >= 1 && order <= bound {
                    out.push([nx, ny, nz]);
                }
            }
        }
    }
    out
}

pub fn compute_early_reflections(
    room: &ShoeboxRoom,
    source: Vec3Meters,
    listener: Vec3Meters,
    spec: &EarlyReflectionSpec,
) -> Result<EarlyReflectionReport, EarlyReflectionError> {
    room.validate()?;
    spec.validate()?;
    validate_position_in_room(room, source, spec.min_wall_clearance_m, "声源")?;
    validate_position_in_room(room, listener, spec.min_wall_clearance_m, "听者")?;

    let direct_distance_m = source.distance_to(listener);
    if direct_distance_m < spec.min_source_listener_distance_m {
        return Err(EarlyReflectionError::DegenerateGeometry {
            message: format!(
                "声源与听者距离 {} 米小于最小允许值 {} 米",
                direct_distance_m, spec.min_source_listener_distance_m
            ),
        });
    }

    let direct_delay_ms = direct_distance_m / spec.speed_of_sound_mps * 1000.0;
    let mut taps = Vec::new();

    for indices in enumerate_image_indices(spec.max_order) {
        let order = (indices[0].abs() + indices[1].abs() + indices[2].abs()) as u8;
        let image = Vec3Meters::new(
            mirror_coord(source.x, room.width_x_m, indices[0]),
            mirror_coord(source.y, room.length_y_m, indices[1]),
            mirror_coord(source.z, room.height_z_m, indices[2]),
        );
        let path_length_m = image.distance_to(listener);
        let delay_ms = path_length_m / spec.speed_of_sound_mps * 1000.0;
        if delay_ms > spec.max_delay_ms + FLOAT_TOLERANCE {
            continue;
        }
        let wall_sequence = build_wall_sequence(room, listener, image, indices);
        let reflection_energy_factor = energy_factor_for_sequence(room, &wall_sequence);
        let attenuation_amplitude =
            (direct_distance_m / path_length_m) * reflection_energy_factor.sqrt();
        if attenuation_amplitude < spec.min_gain_linear {
            continue;
        }
        let gain_db = 20.0 * attenuation_amplitude.log10();
        let delay_samples = delay_ms * (spec.sample_rate_hz as f64) / 1000.0;
        let relative_delay_ms = (delay_ms - direct_delay_ms).max(0.0);
        let (azimuth_deg, elevation_deg) = reflection_angles_deg(listener, image);

        taps.push(EarlyReflectionTap {
            order,
            wall_sequence,
            image_source_m: image,
            path_length_m,
            delay_ms,
            delay_samples,
            relative_delay_ms,
            reflection_energy_factor,
            attenuation_amplitude,
            gain_db,
            azimuth_deg,
            elevation_deg,
        });
    }

    taps.sort_by(|a, b| {
        a.delay_ms
            .total_cmp(&b.delay_ms)
            .then_with(|| a.order.cmp(&b.order))
            .then_with(|| a.wall_sequence.cmp(&b.wall_sequence))
    });
    if taps.len() > spec.max_reflections {
        taps.truncate(spec.max_reflections);
    }

    let mut total_first_order = 0usize;
    let mut total_second_order = 0usize;
    let mut wall_hit_counts: BTreeMap<WallFace, usize> = BTreeMap::new();
    for tap in &taps {
        if tap.order == 1 {
            total_first_order += 1;
        } else if tap.order == 2 {
            total_second_order += 1;
        }
        for &face in &tap.wall_sequence {
            *wall_hit_counts.entry(face).or_insert(0) += 1;
        }
    }

    let itdg_ms = taps.first().map(|t| t.relative_delay_ms);

    Ok(EarlyReflectionReport {
        direct_distance_m,
        direct_delay_ms,
        itdg_ms,
        total_first_order,
        total_second_order,
        taps,
        wall_hit_counts,
    })
}

pub fn validate_early_reflection_report(
    room: &ShoeboxRoom,
    spec: &EarlyReflectionSpec,
    report: &EarlyReflectionReport,
) -> Result<(), EarlyReflectionError> {
    room.validate()?;
    spec.validate()?;

    if !report.direct_distance_m.is_finite()
        || report.direct_distance_m < spec.min_source_listener_distance_m
    {
        return Err(EarlyReflectionError::ValidationFailed {
            message: format!("直达声距离 {} 米非法", report.direct_distance_m),
        });
    }

    let expected_direct_delay = report.direct_distance_m / spec.speed_of_sound_mps * 1000.0;
    if (report.direct_delay_ms - expected_direct_delay).abs() > FLOAT_TOLERANCE {
        return Err(EarlyReflectionError::ValidationFailed {
            message: format!(
                "直达声延时 {} ms 与声程计算值 {} ms 不一致",
                report.direct_delay_ms, expected_direct_delay
            ),
        });
    }

    let mut prev_delay_ms = 0.0;
    let mut seen_sequences: BTreeSet<(u8, Vec<WallFace>)> = BTreeSet::new();
    let mut count_first = 0usize;
    let mut count_second = 0usize;

    for tap in &report.taps {
        if tap.order == 0 || tap.order > spec.max_order {
            return Err(EarlyReflectionError::ValidationFailed {
                message: format!("存在越界反射阶数 {} 阶", tap.order),
            });
        }
        if tap.wall_sequence.len() != tap.order as usize {
            return Err(EarlyReflectionError::ValidationFailed {
                message: format!(
                    "反射墙面序列长度 {} 与阶数 {} 不匹配",
                    tap.wall_sequence.len(),
                    tap.order
                ),
            });
        }
        if !seen_sequences.insert((tap.order, tap.wall_sequence.clone())) {
            return Err(EarlyReflectionError::ValidationFailed {
                message: "存在重复的墙面反射序列".to_string(),
            });
        }
        if tap.path_length_m + FLOAT_TOLERANCE < report.direct_distance_m {
            return Err(EarlyReflectionError::ValidationFailed {
                message: format!(
                    "反射声程 {} 米小于直达声程 {} 米",
                    tap.path_length_m, report.direct_distance_m
                ),
            });
        }
        let expected_delay = tap.path_length_m / spec.speed_of_sound_mps * 1000.0;
        if (tap.delay_ms - expected_delay).abs() > FLOAT_TOLERANCE {
            return Err(EarlyReflectionError::ValidationFailed {
                message: format!(
                    "反射延时 {} ms 与理论延时 {} ms 不一致",
                    tap.delay_ms, expected_delay
                ),
            });
        }
        if tap.delay_ms > spec.max_delay_ms + FLOAT_TOLERANCE {
            return Err(EarlyReflectionError::ValidationFailed {
                message: format!(
                    "反射延时 {} ms 超过上限 {} ms",
                    tap.delay_ms, spec.max_delay_ms
                ),
            });
        }
        if tap.delay_ms + FLOAT_TOLERANCE < prev_delay_ms {
            return Err(EarlyReflectionError::ValidationFailed {
                message: "早期反射抽头未按延时升序排列".to_string(),
            });
        }
        prev_delay_ms = tap.delay_ms;

        let expected_samples = tap.delay_ms * (spec.sample_rate_hz as f64) / 1000.0;
        if (tap.delay_samples - expected_samples).abs() > FLOAT_TOLERANCE {
            return Err(EarlyReflectionError::ValidationFailed {
                message: format!(
                    "反射采样延时 {} 与理论值 {} 不一致",
                    tap.delay_samples, expected_samples
                ),
            });
        }

        let expected_rel = (tap.delay_ms - report.direct_delay_ms).max(0.0);
        if (tap.relative_delay_ms - expected_rel).abs() > FLOAT_TOLERANCE {
            return Err(EarlyReflectionError::ValidationFailed {
                message: format!(
                    "相对延时 {} ms 与理论值 {} ms 不一致",
                    tap.relative_delay_ms, expected_rel
                ),
            });
        }

        let expected_energy = energy_factor_for_sequence(room, &tap.wall_sequence);
        if (tap.reflection_energy_factor - expected_energy).abs() > FLOAT_TOLERANCE {
            return Err(EarlyReflectionError::ValidationFailed {
                message: format!(
                    "反射能量因子 {} 与墙面吸声理论值 {} 不一致",
                    tap.reflection_energy_factor, expected_energy
                ),
            });
        }

        let expected_amp = (report.direct_distance_m / tap.path_length_m) * expected_energy.sqrt();
        if (tap.attenuation_amplitude - expected_amp).abs() > FLOAT_TOLERANCE {
            return Err(EarlyReflectionError::ValidationFailed {
                message: format!(
                    "反射幅值衰减 {} 与理论值 {} 不一致",
                    tap.attenuation_amplitude, expected_amp
                ),
            });
        }
        if tap.attenuation_amplitude < spec.min_gain_linear - FLOAT_TOLERANCE {
            return Err(EarlyReflectionError::ValidationFailed {
                message: format!(
                    "反射幅值衰减 {} 低于最小增益阈值 {}",
                    tap.attenuation_amplitude, spec.min_gain_linear
                ),
            });
        }

        let expected_db = 20.0 * expected_amp.log10();
        if (tap.gain_db - expected_db).abs() > DB_TOLERANCE {
            return Err(EarlyReflectionError::ValidationFailed {
                message: format!(
                    "反射分贝增益 {} dB 与理论值 {} dB 不一致",
                    tap.gain_db, expected_db
                ),
            });
        }

        if tap.order == 1 {
            count_first += 1;
        } else if tap.order == 2 {
            count_second += 1;
        }
    }

    if count_first != report.total_first_order || count_second != report.total_second_order {
        return Err(EarlyReflectionError::ValidationFailed {
            message: "一二阶反射统计数量与抽头列表不一致".to_string(),
        });
    }

    let expected_itdg = report.taps.first().map(|t| t.relative_delay_ms);
    match (report.itdg_ms, expected_itdg) {
        (Some(a), Some(b)) if (a - b).abs() > FLOAT_TOLERANCE => {
            return Err(EarlyReflectionError::ValidationFailed {
                message: format!("ITDG {} ms 与首个抽头相对延时 {} ms 不一致", a, b),
            });
        }
        (None, Some(_)) | (Some(_), None) => {
            return Err(EarlyReflectionError::ValidationFailed {
                message: "ITDG 存在状态与抽头列表不一致".to_string(),
            });
        }
        _ => {}
    }

    Ok(())
}

#[cfg(test)]
mod tests;
