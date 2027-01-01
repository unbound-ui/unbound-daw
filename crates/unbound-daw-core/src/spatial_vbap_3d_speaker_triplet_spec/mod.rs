use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const UNIT_EPSILON: f64 = 1.0e-12;
const DEFAULT_MIN_DETERMINANT: f64 = 1.0e-3;
const DEFAULT_GAIN_EPSILON: f64 = -1.0e-6;
const DEFAULT_MAX_TRIPLET_ANGLE_DEG: f64 = 135.0;
const DEFAULT_MAX_SPEAKERS: usize = 64;
const MAX_SPREAD_DEG: f64 = 90.0;
const MAX_SPREAD_RING_COUNT: usize = 32;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpeakerId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat3 {
    pub rows: [[f64; 3]; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerNode {
    pub id: SpeakerId,
    pub direction: Vec3,
    pub gain_trim: f64,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerLayoutPreset {
    Atmos514,
    Atmos712,
    Atmos714,
    Atmos916,
    Octahedron6,
    Cube8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GainNormalizationMode {
    EnergyL2,
    AmplitudeL1,
    PeakUnit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VbapConfig {
    pub min_determinant: f64,
    pub gain_epsilon: f64,
    pub max_triplet_angle_deg: f64,
    pub max_speakers: usize,
    pub normalization: GainNormalizationMode,
    pub allow_fallback: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerTriplet {
    pub indices: [usize; 3],
    pub ids: [SpeakerId; 3],
    pub basis_inv: Mat3,
    pub determinant: f64,
    pub mean_separation_deg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VbapPanResult {
    pub triplet_index: usize,
    pub speaker_ids: [SpeakerId; 3],
    pub raw_gains: [f64; 3],
    pub normalized_gains: [f64; 3],
    pub energy_norm: f64,
    pub amplitude_sum: f64,
    pub reconstructed_direction: Vec3,
    pub angular_error_deg: f64,
    pub used_fallback: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapTripletSet {
    pub speakers: Vec<SpeakerNode>,
    pub triplets: Vec<SpeakerTriplet>,
    pub config: VbapConfig,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VbapTripletError {
    EmptySpeakers,
    TooFewSpeakers { count: usize },
    TooManySpeakers { count: usize, max_allowed: usize },
    DuplicateSpeakerId { id: u16 },
    NonFiniteValue { field: &'static str },
    ZeroLengthVector { field: &'static str },
    InvalidAngle { field: &'static str, value_deg: f64 },
    InvalidGainTrim { id: u16, value: f64 },
    InvalidConfig { field: &'static str },
    NoValidTriplets,
    NoEnclosingTriplet,
    InvalidSpreadParameters,
    SingularTripletMatrix,
    EmptyBatch,
}

impl VbapTripletError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::EmptySpeakers => "扬声器列表为空，无法构建三维声像三元组",
            Self::TooFewSpeakers { .. } => "扬声器数量不足，三维声像至少需要三个扬声器",
            Self::TooManySpeakers { .. } => "扬声器数量超出当前配置的上限",
            Self::DuplicateSpeakerId { .. } => "扬声器编号存在重复，请确保编号唯一",
            Self::NonFiniteValue { .. } => "输入参数包含非法非有限数值（NaN 或无穷大）",
            Self::ZeroLengthVector { .. } => "方向向量长度为零，无法进行归一化",
            Self::InvalidAngle { .. } => "方位角或仰角超出合法范围",
            Self::InvalidGainTrim { .. } => "扬声器增益微调系数必须为大于零的有限数值",
            Self::InvalidConfig { .. } => "三维声像配置参数非法",
            Self::NoValidTriplets => "无法从当前扬声器布局中构建任何有效的非退化三元组",
            Self::NoEnclosingTriplet => "目标声源方向不在任何有效扬声器三元组的张成范围内",
            Self::InvalidSpreadParameters => "扩散角度或采样环点数超出合法范围",
            Self::SingularTripletMatrix => "扬声器三元组方向矩阵奇异或接近共面",
            Self::EmptyBatch => "批量声像定位输入切片为空",
        }
    }
}

impl fmt::Display for VbapTripletError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFewSpeakers { count } => {
                write!(f, "{}（当前数量：{}）", self.message_zh(), count)
            }
            Self::TooManySpeakers { count, max_allowed } => {
                write!(
                    f,
                    "{}（当前数量：{}，上限：{}）",
                    self.message_zh(),
                    count,
                    max_allowed
                )
            }
            Self::DuplicateSpeakerId { id } => {
                write!(f, "{}（重复编号：{}）", self.message_zh(), id)
            }
            Self::NonFiniteValue { field } => {
                write!(f, "{}（字段：{}）", self.message_zh(), field)
            }
            Self::ZeroLengthVector { field } => {
                write!(f, "{}（字段：{}）", self.message_zh(), field)
            }
            Self::InvalidAngle { field, value_deg } => {
                write!(
                    f,
                    "{}（字段：{}，角度：{}）",
                    self.message_zh(),
                    field,
                    value_deg
                )
            }
            Self::InvalidGainTrim { id, value } => {
                write!(f, "{}（编号：{}，数值：{}）", self.message_zh(), id, value)
            }
            Self::InvalidConfig { field } => {
                write!(f, "{}（字段：{}）", self.message_zh(), field)
            }
            _ => write!(f, "{}", self.message_zh()),
        }
    }
}

impl Error for VbapTripletError {}

impl Default for VbapConfig {
    fn default() -> Self {
        Self {
            min_determinant: DEFAULT_MIN_DETERMINANT,
            gain_epsilon: DEFAULT_GAIN_EPSILON,
            max_triplet_angle_deg: DEFAULT_MAX_TRIPLET_ANGLE_DEG,
            max_speakers: DEFAULT_MAX_SPEAKERS,
            normalization: GainNormalizationMode::EnergyL2,
            allow_fallback: true,
        }
    }
}

impl VbapConfig {
    pub fn validate(&self) -> Result<(), VbapTripletError> {
        if !self.min_determinant.is_finite()
            || self.min_determinant <= 0.0
            || self.min_determinant >= 1.0
        {
            return Err(VbapTripletError::InvalidConfig {
                field: "min_determinant",
            });
        }
        if !self.gain_epsilon.is_finite() || self.gain_epsilon > 0.0 || self.gain_epsilon < -0.1 {
            return Err(VbapTripletError::InvalidConfig {
                field: "gain_epsilon",
            });
        }
        if !self.max_triplet_angle_deg.is_finite()
            || self.max_triplet_angle_deg <= 0.0
            || self.max_triplet_angle_deg > 180.0
        {
            return Err(VbapTripletError::InvalidConfig {
                field: "max_triplet_angle_deg",
            });
        }
        if self.max_speakers < 3 {
            return Err(VbapTripletError::InvalidConfig {
                field: "max_speakers",
            });
        }
        Ok(())
    }
}

fn flush_f64(value: f64) -> f64 {
    if value == 0.0 || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn ensure_finite(value: f64, field: &'static str) -> Result<f64, VbapTripletError> {
    if value.is_finite() {
        Ok(flush_f64(value))
    } else {
        Err(VbapTripletError::NonFiniteValue { field })
    }
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, VbapTripletError> {
        Ok(Self {
            x: ensure_finite(x, "x")?,
            y: ensure_finite(y, "y")?,
            z: ensure_finite(z, "z")?,
        })
    }

    pub fn from_spherical_deg(
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<Self, VbapTripletError> {
        let az = ensure_finite(azimuth_deg, "azimuth_deg")?;
        let el = ensure_finite(elevation_deg, "elevation_deg")?;
        if !(-180.0..=180.0).contains(&az) {
            return Err(VbapTripletError::InvalidAngle {
                field: "azimuth_deg",
                value_deg: az,
            });
        }
        if !(-90.0..=90.0).contains(&el) {
            return Err(VbapTripletError::InvalidAngle {
                field: "elevation_deg",
                value_deg: el,
            });
        }
        let az_rad = az * (PI / 180.0);
        let el_rad = el * (PI / 180.0);
        let cos_el = el_rad.cos();
        Ok(Self {
            x: flush_f64(cos_el * az_rad.sin()),
            y: flush_f64(cos_el * az_rad.cos()),
            z: flush_f64(el_rad.sin()),
        })
    }

    pub fn to_spherical_deg(self) -> Result<(f64, f64), VbapTripletError> {
        let unit = self.normalized("direction")?;
        let azimuth_deg = flush_f64(unit.x.atan2(unit.y) * (180.0 / PI));
        let elevation_deg = flush_f64(unit.z.clamp(-1.0, 1.0).asin() * (180.0 / PI));
        Ok((azimuth_deg, elevation_deg))
    }

    pub fn dot(self, other: Self) -> f64 {
        flush_f64(self.x * other.x + self.y * other.y + self.z * other.z)
    }

    pub fn cross(self, other: Self) -> Self {
        Self {
            x: flush_f64(self.y * other.z - self.z * other.y),
            y: flush_f64(self.z * other.x - self.x * other.z),
            z: flush_f64(self.x * other.y - self.y * other.x),
        }
    }

    pub fn norm_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        flush_f64(self.norm_sq().sqrt())
    }

    pub fn normalized(self, field: &'static str) -> Result<Self, VbapTripletError> {
        let _ = ensure_finite(self.x, field)?;
        let _ = ensure_finite(self.y, field)?;
        let _ = ensure_finite(self.z, field)?;
        let len = self.norm();
        if len <= UNIT_EPSILON {
            return Err(VbapTripletError::ZeroLengthVector { field });
        }
        Ok(Self {
            x: flush_f64(self.x / len),
            y: flush_f64(self.y / len),
            z: flush_f64(self.z / len),
        })
    }

    pub fn angle_deg(self, other: Self) -> Result<f64, VbapTripletError> {
        let a = self.normalized("angle_a")?;
        let b = other.normalized("angle_b")?;
        let cos_theta = a.dot(b).clamp(-1.0, 1.0);
        Ok(flush_f64(cos_theta.acos() * (180.0 / PI)))
    }
}

impl Mat3 {
    pub fn from_columns(c0: Vec3, c1: Vec3, c2: Vec3) -> Self {
        Self {
            rows: [[c0.x, c1.x, c2.x], [c0.y, c1.y, c2.y], [c0.z, c1.z, c2.z]],
        }
    }

    pub fn determinant(self) -> f64 {
        let r = self.rows;
        flush_f64(
            r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1])
                - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0])
                + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0]),
        )
    }

    pub fn inverse(self, min_determinant: f64) -> Result<(Self, f64), VbapTripletError> {
        let det = self.determinant();
        if !det.is_finite() || det.abs() < min_determinant {
            return Err(VbapTripletError::SingularTripletMatrix);
        }
        let inv_det = 1.0 / det;
        let r = self.rows;
        let rows = [
            [
                flush_f64((r[1][1] * r[2][2] - r[1][2] * r[2][1]) * inv_det),
                flush_f64((r[0][2] * r[2][1] - r[0][1] * r[2][2]) * inv_det),
                flush_f64((r[0][1] * r[1][2] - r[0][2] * r[1][1]) * inv_det),
            ],
            [
                flush_f64((r[1][2] * r[2][0] - r[1][0] * r[2][2]) * inv_det),
                flush_f64((r[0][0] * r[2][2] - r[0][2] * r[2][0]) * inv_det),
                flush_f64((r[0][2] * r[1][0] - r[0][0] * r[1][2]) * inv_det),
            ],
            [
                flush_f64((r[1][0] * r[2][1] - r[1][1] * r[2][0]) * inv_det),
                flush_f64((r[0][1] * r[2][0] - r[0][0] * r[2][1]) * inv_det),
                flush_f64((r[0][0] * r[1][1] - r[0][1] * r[1][0]) * inv_det),
            ],
        ];
        Ok((Self { rows }, det))
    }

    pub fn mul_vec(self, v: Vec3) -> [f64; 3] {
        let r = self.rows;
        [
            flush_f64(r[0][0] * v.x + r[0][1] * v.y + r[0][2] * v.z),
            flush_f64(r[1][0] * v.x + r[1][1] * v.y + r[1][2] * v.z),
            flush_f64(r[2][0] * v.x + r[2][1] * v.y + r[2][2] * v.z),
        ]
    }
}

impl SpeakerNode {
    pub fn from_spherical_deg(
        id: u16,
        azimuth_deg: f64,
        elevation_deg: f64,
        gain_trim: f64,
        label: &str,
    ) -> Result<Self, VbapTripletError> {
        let direction = Vec3::from_spherical_deg(azimuth_deg, elevation_deg)?;
        if !gain_trim.is_finite() || gain_trim <= 0.0 {
            return Err(VbapTripletError::InvalidGainTrim {
                id,
                value: gain_trim,
            });
        }
        Ok(Self {
            id: SpeakerId(id),
            direction,
            gain_trim: flush_f64(gain_trim),
            label: label.to_owned(),
        })
    }

    pub fn validate(&self) -> Result<Self, VbapTripletError> {
        let direction = self.direction.normalized("speaker_direction")?;
        if !self.gain_trim.is_finite() || self.gain_trim <= 0.0 {
            return Err(VbapTripletError::InvalidGainTrim {
                id: self.id.0,
                value: self.gain_trim,
            });
        }
        Ok(Self {
            id: self.id,
            direction,
            gain_trim: flush_f64(self.gain_trim),
            label: self.label.clone(),
        })
    }
}

impl SpeakerTriplet {
    pub fn solve_raw_gains(&self, source: Vec3) -> [f64; 3] {
        self.basis_inv.mul_vec(source)
    }
}

pub fn preset_speakers(preset: SpeakerLayoutPreset) -> Result<Vec<SpeakerNode>, VbapTripletError> {
    let defs: &[(u16, f64, f64, &str)] = match preset {
        SpeakerLayoutPreset::Atmos514 => &[
            (1, -30.0, 0.0, "左前"),
            (2, 30.0, 0.0, "右前"),
            (3, 0.0, 0.0, "中置"),
            (4, -110.0, 0.0, "左环绕"),
            (5, 110.0, 0.0, "右环绕"),
            (6, -30.0, 45.0, "左上前"),
            (7, 30.0, 45.0, "右上前"),
            (8, -110.0, 45.0, "左上后"),
            (9, 110.0, 45.0, "右上后"),
        ],
        SpeakerLayoutPreset::Atmos712 => &[
            (1, -30.0, 0.0, "左前"),
            (2, 30.0, 0.0, "右前"),
            (3, 0.0, 0.0, "中置"),
            (4, -90.0, 0.0, "左侧环绕"),
            (5, 90.0, 0.0, "右侧环绕"),
            (6, -150.0, 0.0, "左后环绕"),
            (7, 150.0, 0.0, "右后环绕"),
            (8, -90.0, 45.0, "左上中"),
            (9, 90.0, 45.0, "右上中"),
        ],
        SpeakerLayoutPreset::Atmos714 => &[
            (1, -30.0, 0.0, "左前"),
            (2, 30.0, 0.0, "右前"),
            (3, 0.0, 0.0, "中置"),
            (4, -90.0, 0.0, "左侧环绕"),
            (5, 90.0, 0.0, "右侧环绕"),
            (6, -150.0, 0.0, "左后环绕"),
            (7, 150.0, 0.0, "右后环绕"),
            (8, -30.0, 45.0, "左上前"),
            (9, 30.0, 45.0, "右上前"),
            (10, -150.0, 45.0, "左上后"),
            (11, 150.0, 45.0, "右上后"),
        ],
        SpeakerLayoutPreset::Atmos916 => &[
            (1, -30.0, 0.0, "左前"),
            (2, 30.0, 0.0, "右前"),
            (3, 0.0, 0.0, "中置"),
            (4, -60.0, 0.0, "左宽"),
            (5, 60.0, 0.0, "右宽"),
            (6, -90.0, 0.0, "左侧环绕"),
            (7, 90.0, 0.0, "右侧环绕"),
            (8, -150.0, 0.0, "左后环绕"),
            (9, 150.0, 0.0, "右后环绕"),
            (10, -30.0, 45.0, "左上前"),
            (11, 30.0, 45.0, "右上前"),
            (12, -90.0, 45.0, "左上中"),
            (13, 90.0, 45.0, "右上中"),
            (14, -150.0, 45.0, "左上后"),
            (15, 150.0, 45.0, "右上后"),
        ],
        SpeakerLayoutPreset::Octahedron6 => &[
            (1, 0.0, 0.0, "正前"),
            (2, 90.0, 0.0, "正右"),
            (3, 180.0, 0.0, "正后"),
            (4, -90.0, 0.0, "正左"),
            (5, 0.0, 90.0, "天顶"),
            (6, 0.0, -90.0, "正底"),
        ],
        SpeakerLayoutPreset::Cube8 => &[
            (1, -45.0, 35.264, "左上前"),
            (2, 45.0, 35.264, "右上前"),
            (3, 135.0, 35.264, "右上后"),
            (4, -135.0, 35.264, "左上后"),
            (5, -45.0, -35.264, "左下前"),
            (6, 45.0, -35.264, "右下前"),
            (7, 135.0, -35.264, "右下后"),
            (8, -135.0, -35.264, "左下后"),
        ],
    };
    let mut nodes = Vec::with_capacity(defs.len());
    for &(id, az, el, label) in defs {
        nodes.push(SpeakerNode::from_spherical_deg(id, az, el, 1.0, label)?);
    }
    Ok(nodes)
}

pub fn normalize_triplet_gains(
    gains: [f64; 3],
    mode: GainNormalizationMode,
) -> Result<[f64; 3], VbapTripletError> {
    let cleaned = [
        flush_f64(ensure_finite(gains[0], "gain_0")?.max(0.0)),
        flush_f64(ensure_finite(gains[1], "gain_1")?.max(0.0)),
        flush_f64(ensure_finite(gains[2], "gain_2")?.max(0.0)),
    ];
    let denom = match mode {
        GainNormalizationMode::EnergyL2 => {
            (cleaned[0] * cleaned[0] + cleaned[1] * cleaned[1] + cleaned[2] * cleaned[2]).sqrt()
        }
        GainNormalizationMode::AmplitudeL1 => cleaned[0] + cleaned[1] + cleaned[2],
        GainNormalizationMode::PeakUnit => cleaned[0].max(cleaned[1]).max(cleaned[2]),
    };
    if !denom.is_finite() || denom <= UNIT_EPSILON {
        return Err(VbapTripletError::ZeroLengthVector {
            field: "triplet_gains",
        });
    }
    Ok([
        flush_f64(cleaned[0] / denom),
        flush_f64(cleaned[1] / denom),
        flush_f64(cleaned[2] / denom),
    ])
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let normalized = flush_f64(value);
    fnv1a_update_bytes(hash, &normalized.to_le_bytes());
}

fn build_local_orthonormal_basis(center: Vec3) -> (Vec3, Vec3) {
    let reference = if center.z.abs() < 0.9 {
        Vec3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }
    } else {
        Vec3 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        }
    };
    let u_raw = center.cross(reference);
    let u_len = u_raw.norm();
    let u = Vec3 {
        x: flush_f64(u_raw.x / u_len),
        y: flush_f64(u_raw.y / u_len),
        z: flush_f64(u_raw.z / u_len),
    };
    let v_raw = center.cross(u);
    let v_len = v_raw.norm();
    let v = Vec3 {
        x: flush_f64(v_raw.x / v_len),
        y: flush_f64(v_raw.y / v_len),
        z: flush_f64(v_raw.z / v_len),
    };
    (u, v)
}

impl VbapTripletSet {
    pub fn from_speakers(
        speakers: Vec<SpeakerNode>,
        config: VbapConfig,
    ) -> Result<Self, VbapTripletError> {
        config.validate()?;
        if speakers.is_empty() {
            return Err(VbapTripletError::EmptySpeakers);
        }
        if speakers.len() < 3 {
            return Err(VbapTripletError::TooFewSpeakers {
                count: speakers.len(),
            });
        }
        if speakers.len() > config.max_speakers {
            return Err(VbapTripletError::TooManySpeakers {
                count: speakers.len(),
                max_allowed: config.max_speakers,
            });
        }

        let mut seen = BTreeSet::new();
        let mut normalized_speakers = Vec::with_capacity(speakers.len());
        for node in speakers {
            let valid = node.validate()?;
            if !seen.insert(valid.id) {
                return Err(VbapTripletError::DuplicateSpeakerId { id: valid.id.0 });
            }
            normalized_speakers.push(valid);
        }
        normalized_speakers.sort_by_key(|node| node.id);

        let n = normalized_speakers.len();
        let mut triplets = Vec::new();
        for i in 0..n {
            for j in (i + 1)..n {
                let a = normalized_speakers[i].direction;
                let b = normalized_speakers[j].direction;
                let ab = a.angle_deg(b)?;
                if ab > config.max_triplet_angle_deg {
                    continue;
                }
                for k in (j + 1)..n {
                    let c = normalized_speakers[k].direction;
                    let bc = b.angle_deg(c)?;
                    let ca = c.angle_deg(a)?;
                    if bc > config.max_triplet_angle_deg || ca > config.max_triplet_angle_deg {
                        continue;
                    }
                    let mat = Mat3::from_columns(a, b, c);
                    let Ok((basis_inv, determinant)) = mat.inverse(config.min_determinant) else {
                        continue;
                    };
                    let mean_separation_deg = flush_f64((ab + bc + ca) / 3.0);
                    triplets.push(SpeakerTriplet {
                        indices: [i, j, k],
                        ids: [
                            normalized_speakers[i].id,
                            normalized_speakers[j].id,
                            normalized_speakers[k].id,
                        ],
                        basis_inv,
                        determinant,
                        mean_separation_deg,
                    });
                }
            }
        }

        if triplets.is_empty() {
            return Err(VbapTripletError::NoValidTriplets);
        }

        Ok(Self {
            speakers: normalized_speakers,
            triplets,
            config,
        })
    }

    pub fn from_preset(
        preset: SpeakerLayoutPreset,
        config: VbapConfig,
    ) -> Result<Self, VbapTripletError> {
        let nodes = preset_speakers(preset)?;
        Self::from_speakers(nodes, config)
    }

    fn build_result(
        &self,
        source: Vec3,
        triplet_index: usize,
        raw_gains: [f64; 3],
        used_fallback: bool,
    ) -> Result<VbapPanResult, VbapTripletError> {
        let triplet = self.triplets[triplet_index];
        let trimmed = [
            raw_gains[0].max(0.0) * self.speakers[triplet.indices[0]].gain_trim,
            raw_gains[1].max(0.0) * self.speakers[triplet.indices[1]].gain_trim,
            raw_gains[2].max(0.0) * self.speakers[triplet.indices[2]].gain_trim,
        ];
        let normalized_gains = normalize_triplet_gains(trimmed, self.config.normalization)?;
        let energy_norm = flush_f64(
            (normalized_gains[0] * normalized_gains[0]
                + normalized_gains[1] * normalized_gains[1]
                + normalized_gains[2] * normalized_gains[2])
                .sqrt(),
        );
        let amplitude_sum =
            flush_f64(normalized_gains[0] + normalized_gains[1] + normalized_gains[2]);

        let raw_sum = [
            raw_gains[0].max(0.0),
            raw_gains[1].max(0.0),
            raw_gains[2].max(0.0),
        ];
        let d0 = self.speakers[triplet.indices[0]].direction;
        let d1 = self.speakers[triplet.indices[1]].direction;
        let d2 = self.speakers[triplet.indices[2]].direction;
        let recon_raw = Vec3 {
            x: d0.x * raw_sum[0] + d1.x * raw_sum[1] + d2.x * raw_sum[2],
            y: d0.y * raw_sum[0] + d1.y * raw_sum[1] + d2.y * raw_sum[2],
            z: d0.z * raw_sum[0] + d1.z * raw_sum[1] + d2.z * raw_sum[2],
        };
        let reconstructed_direction = recon_raw.normalized("reconstructed_direction")?;
        let angular_error_deg = source.angle_deg(reconstructed_direction)?;

        Ok(VbapPanResult {
            triplet_index,
            speaker_ids: triplet.ids,
            raw_gains,
            normalized_gains,
            energy_norm,
            amplitude_sum,
            reconstructed_direction,
            angular_error_deg,
            used_fallback,
        })
    }

    pub fn select_triplet(&self, source: Vec3) -> Result<VbapPanResult, VbapTripletError> {
        let unit = source.normalized("source_direction")?;
        let mut best: Option<(usize, [f64; 3], f64, f64)> = None;

        for (idx, triplet) in self.triplets.iter().enumerate() {
            let gains = triplet.solve_raw_gains(unit);
            if !gains[0].is_finite() || !gains[1].is_finite() || !gains[2].is_finite() {
                continue;
            }
            let min_gain = gains[0].min(gains[1]).min(gains[2]);
            if min_gain < self.config.gain_epsilon {
                continue;
            }
            let sep = triplet.mean_separation_deg;
            let replace = match best {
                None => true,
                Some((_, _, best_min, best_sep)) => {
                    if sep + 1.0e-6 < best_sep {
                        true
                    } else if (sep - best_sep).abs() <= 1.0e-6 && min_gain > best_min + 1.0e-9 {
                        true
                    } else {
                        false
                    }
                }
            };
            if replace {
                best = Some((idx, gains, min_gain, sep));
            }
        }

        if let Some((idx, gains, _, _)) = best {
            return self.build_result(unit, idx, gains, false);
        }

        if !self.config.allow_fallback {
            return Err(VbapTripletError::NoEnclosingTriplet);
        }

        let mut fallback: Option<(usize, [f64; 3], f64)> = None;
        for (idx, triplet) in self.triplets.iter().enumerate() {
            let gains = triplet.solve_raw_gains(unit);
            if !gains[0].is_finite() || !gains[1].is_finite() || !gains[2].is_finite() {
                continue;
            }
            let clamped = [gains[0].max(0.0), gains[1].max(0.0), gains[2].max(0.0)];
            if clamped[0] + clamped[1] + clamped[2] <= UNIT_EPSILON {
                continue;
            }
            let d0 = self.speakers[triplet.indices[0]].direction;
            let d1 = self.speakers[triplet.indices[1]].direction;
            let d2 = self.speakers[triplet.indices[2]].direction;
            let recon_raw = Vec3 {
                x: d0.x * clamped[0] + d1.x * clamped[1] + d2.x * clamped[2],
                y: d0.y * clamped[0] + d1.y * clamped[1] + d2.y * clamped[2],
                z: d0.z * clamped[0] + d1.z * clamped[1] + d2.z * clamped[2],
            };
            let Ok(recon) = recon_raw.normalized("fallback_direction") else {
                continue;
            };
            let err_deg = unit.angle_deg(recon)?;
            let replace = match fallback {
                None => true,
                Some((_, _, best_err)) => err_deg + 1.0e-9 < best_err,
            };
            if replace {
                fallback = Some((idx, clamped, err_deg));
            }
        }

        if let Some((idx, gains, _)) = fallback {
            self.build_result(unit, idx, gains, true)
        } else {
            Err(VbapTripletError::NoEnclosingTriplet)
        }
    }

    pub fn pan_with_spread(
        &self,
        source: Vec3,
        spread_deg: f64,
        ring_count: usize,
    ) -> Result<BTreeMap<SpeakerId, f64>, VbapTripletError> {
        let unit = source.normalized("source_direction")?;
        let spread = ensure_finite(spread_deg, "spread_deg")?;
        if !(0.0..=MAX_SPREAD_DEG).contains(&spread) || ring_count > MAX_SPREAD_RING_COUNT {
            return Err(VbapTripletError::InvalidSpreadParameters);
        }

        let mut energy_accum: BTreeMap<SpeakerId, f64> = BTreeMap::new();
        for node in &self.speakers {
            energy_accum.insert(node.id, 0.0);
        }

        let center_res = self.select_triplet(unit)?;
        for i in 0..3 {
            let entry = energy_accum.entry(center_res.speaker_ids[i]).or_insert(0.0);
            let g = center_res.normalized_gains[i];
            *entry += g * g;
        }

        if spread > 0.0 && ring_count > 0 {
            let (u, v) = build_local_orthonormal_basis(unit);
            let radius_rad = spread * (PI / 180.0);
            let cos_r = radius_rad.cos();
            let sin_r = radius_rad.sin();
            for step in 0..ring_count {
                let phi = 2.0 * PI * (step as f64) / (ring_count as f64);
                let dir = Vec3 {
                    x: unit.x * cos_r + (u.x * phi.cos() + v.x * phi.sin()) * sin_r,
                    y: unit.y * cos_r + (u.y * phi.cos() + v.y * phi.sin()) * sin_r,
                    z: unit.z * cos_r + (u.z * phi.cos() + v.z * phi.sin()) * sin_r,
                };
                let res = self.select_triplet(dir)?;
                for i in 0..3 {
                    let entry = energy_accum.entry(res.speaker_ids[i]).or_insert(0.0);
                    let g = res.normalized_gains[i];
                    *entry += g * g;
                }
            }
        }

        let total_energy: f64 = energy_accum.values().copied().sum();
        if !total_energy.is_finite() || total_energy <= UNIT_EPSILON {
            return Err(VbapTripletError::NoEnclosingTriplet);
        }

        let mut output = BTreeMap::new();
        for (id, e) in energy_accum {
            if e > DENORMAL_THRESHOLD {
                output.insert(id, flush_f64((e / total_energy).sqrt()));
            }
        }
        Ok(output)
    }

    pub fn evaluate_batch(&self, sources: &[Vec3]) -> Result<Vec<VbapPanResult>, VbapTripletError> {
        if sources.is_empty() {
            return Err(VbapTripletError::EmptyBatch);
        }
        let mut results = Vec::with_capacity(sources.len());
        for &src in sources {
            results.push(self.select_triplet(src)?);
        }
        Ok(results)
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fnv1a_update_f64(&mut hash, self.config.min_determinant);
        fnv1a_update_f64(&mut hash, self.config.gain_epsilon);
        fnv1a_update_f64(&mut hash, self.config.max_triplet_angle_deg);
        fnv1a_update_bytes(&mut hash, &(self.config.max_speakers as u64).to_le_bytes());
        let mode_tag = match self.config.normalization {
            GainNormalizationMode::EnergyL2 => 1u8,
            GainNormalizationMode::AmplitudeL1 => 2u8,
            GainNormalizationMode::PeakUnit => 3u8,
        };
        fnv1a_update_bytes(&mut hash, &[mode_tag, u8::from(self.config.allow_fallback)]);
        for spk in &self.speakers {
            fnv1a_update_bytes(&mut hash, &spk.id.0.to_le_bytes());
            fnv1a_update_f64(&mut hash, spk.direction.x);
            fnv1a_update_f64(&mut hash, spk.direction.y);
            fnv1a_update_f64(&mut hash, spk.direction.z);
            fnv1a_update_f64(&mut hash, spk.gain_trim);
        }
        for triplet in &self.triplets {
            for id in triplet.ids {
                fnv1a_update_bytes(&mut hash, &id.0.to_le_bytes());
            }
            fnv1a_update_f64(&mut hash, triplet.determinant);
        }
        hash
    }
}

#[cfg(test)]
mod tests;
