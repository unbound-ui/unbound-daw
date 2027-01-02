use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_EPSILON: f64 = 1e-9;
const HULL_COPLANAR_EPSILON: f64 = 1e-7;
const DUPLICATE_DOT_THRESHOLD: f64 = 0.999_999;
const MAX_SPEAKER_COUNT: usize = 128;
const MAX_SPREAD_RINGS: usize = 6;
const MIN_TRIPLET_DET: f64 = 1e-7;
const PI: f64 = core::f64::consts::PI;
const DEG_TO_RAD: f64 = PI / 180.0;
const RAD_TO_DEG: f64 = 180.0 / PI;
const SNAPSHOT_MAGIC: &str = "VBAP_3D_HULL_SPEC_V1";
const SNAPSHOT_VERSION: u32 = 1;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const VIRTUAL_NADIR_BASE_ID: u32 = 900_001;
const VIRTUAL_ZENITH_BASE_ID: u32 = 900_002;

#[derive(Debug, Clone, PartialEq)]
pub enum VbapError {
    EmptySpeakerArray,
    InsufficientSpeakers { actual: usize, required: usize },
    SpeakerLimitExceeded { actual: usize, limit: usize },
    DuplicateSpeakerId { id: u32 },
    DuplicateSpeakerDirection { first_id: u32, second_id: u32 },
    InvalidSpeakerLabel { id: u32 },
    InvalidTrimGain { id: u32, value: f64 },
    InvalidDistance { id: u32, value: f64 },
    NonFiniteInput { field: &'static str },
    ZeroLengthVector { context: &'static str },
    DegenerateHull { reason: &'static str },
    OriginOutsideHull,
    SingularTripletMatrix { triplet_index: usize },
    NoValidTripletFound,
    InvalidSpreadAngle { value_deg: f64 },
    InvalidSpreadRingCount { count: usize },
    InvalidTargetEnergy { value: f64 },
    InvalidGainFloor { value: f64 },
    SpeakerNotFound { id: u32 },
    SnapshotHeaderInvalid,
    SnapshotVersionMismatch { expected: u32, actual: u32 },
    SnapshotChecksumMismatch { expected: u64, actual: u64 },
    SnapshotCorrupted { reason: &'static str },
}

impl VbapError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptySpeakerArray => "扬声器列表为空，无法构建三维凸包".to_string(),
            Self::InsufficientSpeakers { actual, required } => {
                format!("扬声器数量不足：当前 {actual} 个，至少需要 {required} 个")
            }
            Self::SpeakerLimitExceeded { actual, limit } => {
                format!("扬声器数量超限：当前 {actual} 个，上限 {limit} 个")
            }
            Self::DuplicateSpeakerId { id } => format!("存在重复的扬声器编号：{id}"),
            Self::DuplicateSpeakerDirection {
                first_id,
                second_id,
            } => format!("扬声器 {first_id} 与 {second_id} 的方向向量过于接近或重合"),
            Self::InvalidSpeakerLabel { id } => format!("扬声器 {id} 的名称为空或包含非法分隔符"),
            Self::InvalidTrimGain { id, value } => {
                format!("扬声器 {id} 的微调增益非法：{value}")
            }
            Self::InvalidDistance { id, value } => {
                format!("扬声器 {id} 的距离参数非法：{value}")
            }
            Self::NonFiniteInput { field } => format!("字段 {field} 包含非有限数值"),
            Self::ZeroLengthVector { context } => format!("{context} 的向量长度为零，无法归一化"),
            Self::DegenerateHull { reason } => format!("三维凸包退化：{reason}"),
            Self::OriginOutsideHull => {
                "坐标原点不在扬声器三维凸包内部，请启用虚拟极点或补充扬声器".to_string()
            }
            Self::SingularTripletMatrix { triplet_index } => {
                format!("三元组 {triplet_index} 的方向矩阵奇异，无法求逆")
            }
            Self::NoValidTripletFound => "未能为目标方向找到合法的扬声器三元组".to_string(),
            Self::InvalidSpreadAngle { value_deg } => {
                format!("扩散角度非法：{value_deg} 度，有效范围为 0 到 180 度")
            }
            Self::InvalidSpreadRingCount { count } => {
                format!("扩散采样环数非法：{count}，有效范围为 0 到 {MAX_SPREAD_RINGS}")
            }
            Self::InvalidTargetEnergy { value } => format!("目标能量非法：{value}，必须为有限正数"),
            Self::InvalidGainFloor { value } => {
                format!("有效增益阈值非法：{value}，必须位于 0 到 1 之间")
            }
            Self::SpeakerNotFound { id } => format!("未找到编号为 {id} 的扬声器"),
            Self::SnapshotHeaderInvalid => "快照魔数头无效或不受支持".to_string(),
            Self::SnapshotVersionMismatch { expected, actual } => {
                format!("快照版本不匹配：期望 {expected}，实际 {actual}")
            }
            Self::SnapshotChecksumMismatch { expected, actual } => {
                format!("快照校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")
            }
            Self::SnapshotCorrupted { reason } => format!("快照数据损坏：{reason}"),
        }
    }
}

impl fmt::Display for VbapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for VbapError {}

fn clean_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn ensure_finite(value: f64, field: &'static str) -> Result<f64, VbapError> {
    if value.is_finite() {
        Ok(clean_zero(value))
    } else {
        Err(VbapError::NonFiniteInput { field })
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_f64(hash: u64, value: f64) -> u64 {
    fnv1a_update(hash, &clean_zero(value).to_bits().to_le_bytes())
}

fn fnv1a_u32(hash: u64, value: u32) -> u64 {
    fnv1a_update(hash, &value.to_le_bytes())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, VbapError> {
        Ok(Self {
            x: ensure_finite(x, "x")?,
            y: ensure_finite(y, "y")?,
            z: ensure_finite(z, "z")?,
        })
    }

    pub fn from_raw(x: f64, y: f64, z: f64) -> Self {
        Self {
            x: clean_zero(x),
            y: clean_zero(y),
            z: clean_zero(z),
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        clean_zero(self.x * other.x + self.y * other.y + self.z * other.z)
    }

    pub fn cross(self, other: Self) -> Self {
        Self::from_raw(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    pub fn sub(self, other: Self) -> Self {
        Self::from_raw(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    pub fn add(self, other: Self) -> Self {
        Self::from_raw(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    pub fn scale(self, s: f64) -> Self {
        Self::from_raw(self.x * s, self.y * s, self.z * s)
    }

    pub fn norm_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn normalize(self, context: &'static str) -> Result<Self, VbapError> {
        let nx = ensure_finite(self.x, "x")?;
        let ny = ensure_finite(self.y, "y")?;
        let nz = ensure_finite(self.z, "z")?;
        let v = Self::from_raw(nx, ny, nz);
        let len = v.norm();
        if !len.is_finite() || len <= DEFAULT_EPSILON {
            return Err(VbapError::ZeroLengthVector { context });
        }
        Ok(Self::from_raw(v.x / len, v.y / len, v.z / len))
    }

    pub fn triple_product(a: Self, b: Self, c: Self) -> f64 {
        a.dot(b.cross(c))
    }

    pub fn to_spherical(self) -> Result<SphericalDir, VbapError> {
        let u = self.normalize("球坐标转换")?;
        let clamped_z = u.z.clamp(-1.0, 1.0);
        let elevation_deg = clean_zero(clamped_z.asin() * RAD_TO_DEG);
        let azimuth_deg = if u.x.abs() <= DEFAULT_EPSILON && u.y.abs() <= DEFAULT_EPSILON {
            0.0
        } else {
            clean_zero(u.x.atan2(u.y) * RAD_TO_DEG)
        };
        Ok(SphericalDir {
            azimuth_deg,
            elevation_deg,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalDir {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SphericalDir {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, VbapError> {
        let az = ensure_finite(azimuth_deg, "方位角")?;
        let el = ensure_finite(elevation_deg, "仰角")?;
        if !(-90.0..=90.0).contains(&el) {
            return Err(VbapError::NonFiniteInput {
                field: "仰角超出范围",
            });
        }
        Ok(Self {
            azimuth_deg: az,
            elevation_deg: el,
        })
    }

    pub fn to_unit_vec3(self) -> Result<Vec3, VbapError> {
        let az = ensure_finite(self.azimuth_deg, "方位角")? * DEG_TO_RAD;
        let el = ensure_finite(self.elevation_deg, "仰角")? * DEG_TO_RAD;
        let cos_el = el.cos();
        let v = Vec3::from_raw(cos_el * az.sin(), cos_el * az.cos(), el.sin());
        v.normalize("球坐标方向")
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat3 {
    pub rows: [[f64; 3]; 3],
}

impl Mat3 {
    pub fn from_columns(c0: Vec3, c1: Vec3, c2: Vec3) -> Self {
        Self {
            rows: [[c0.x, c1.x, c2.x], [c0.y, c1.y, c2.y], [c0.z, c1.z, c2.z]],
        }
    }

    pub fn determinant(self) -> f64 {
        let r = self.rows;
        clean_zero(
            r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1])
                - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0])
                + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0]),
        )
    }

    pub fn frobenius_norm(self) -> f64 {
        let mut sum = 0.0;
        for row in self.rows {
            for val in row {
                sum += val * val;
            }
        }
        sum.sqrt()
    }

    pub fn invert(self, triplet_index: usize) -> Result<(Self, f64), VbapError> {
        let det = self.determinant();
        if !det.is_finite() || det.abs() < MIN_TRIPLET_DET {
            return Err(VbapError::SingularTripletMatrix { triplet_index });
        }
        let inv_det = 1.0 / det;
        let r = self.rows;
        let inv = Self {
            rows: [
                [
                    clean_zero((r[1][1] * r[2][2] - r[1][2] * r[2][1]) * inv_det),
                    clean_zero((r[0][2] * r[2][1] - r[0][1] * r[2][2]) * inv_det),
                    clean_zero((r[0][1] * r[1][2] - r[0][2] * r[1][1]) * inv_det),
                ],
                [
                    clean_zero((r[1][2] * r[2][0] - r[1][0] * r[2][2]) * inv_det),
                    clean_zero((r[0][0] * r[2][2] - r[0][2] * r[2][0]) * inv_det),
                    clean_zero((r[0][2] * r[1][0] - r[0][0] * r[1][2]) * inv_det),
                ],
                [
                    clean_zero((r[1][0] * r[2][1] - r[1][1] * r[2][0]) * inv_det),
                    clean_zero((r[0][1] * r[2][0] - r[0][0] * r[2][1]) * inv_det),
                    clean_zero((r[0][0] * r[1][1] - r[0][1] * r[1][0]) * inv_det),
                ],
            ],
        };
        Ok((inv, det))
    }

    pub fn mul_vec(self, v: Vec3) -> Vec3 {
        let r = self.rows;
        Vec3::from_raw(
            r[0][0] * v.x + r[0][1] * v.y + r[0][2] * v.z,
            r[1][0] * v.x + r[1][1] * v.y + r[1][2] * v.z,
            r[2][0] * v.x + r[2][1] * v.y + r[2][2] * v.z,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerRole {
    Physical,
    VirtualNadir,
    VirtualZenith,
    VirtualHorizon,
}

impl SpeakerRole {
    pub fn is_virtual(self) -> bool {
        self != Self::Physical
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Physical => 0,
            Self::VirtualNadir => 1,
            Self::VirtualZenith => 2,
            Self::VirtualHorizon => 3,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, VbapError> {
        match code {
            0 => Ok(Self::Physical),
            1 => Ok(Self::VirtualNadir),
            2 => Ok(Self::VirtualZenith),
            3 => Ok(Self::VirtualHorizon),
            _ => Err(VbapError::SnapshotCorrupted {
                reason: "扬声器角色编码非法",
            }),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Physical => "物理扬声器",
            Self::VirtualNadir => "虚拟底极点",
            Self::VirtualZenith => "虚拟顶极点",
            Self::VirtualHorizon => "虚拟水平辅助点",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerNode {
    pub id: u32,
    pub label: String,
    pub role: SpeakerRole,
    pub direction: Vec3,
    pub distance_m: f64,
    pub trim_gain: f64,
}

impl SpeakerNode {
    pub fn from_spherical(
        id: u32,
        label: impl Into<String>,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<Self, VbapError> {
        let dir = SphericalDir::new(azimuth_deg, elevation_deg)?.to_unit_vec3()?;
        Self::new(id, label, SpeakerRole::Physical, dir, 2.0, 1.0)
    }

    pub fn new(
        id: u32,
        label: impl Into<String>,
        role: SpeakerRole,
        direction: Vec3,
        distance_m: f64,
        trim_gain: f64,
    ) -> Result<Self, VbapError> {
        let label_str = label.into();
        if label_str.trim().is_empty()
            || label_str.contains('\t')
            || label_str.contains('\n')
            || label_str.contains('\r')
        {
            return Err(VbapError::InvalidSpeakerLabel { id });
        }
        if !distance_m.is_finite() || distance_m <= 0.0 {
            return Err(VbapError::InvalidDistance {
                id,
                value: distance_m,
            });
        }
        if !trim_gain.is_finite() || trim_gain < 0.0 {
            return Err(VbapError::InvalidTrimGain {
                id,
                value: trim_gain,
            });
        }
        let norm_dir = direction.normalize("扬声器方向")?;
        Ok(Self {
            id,
            label: label_str,
            role,
            direction: norm_dir,
            distance_m: clean_zero(distance_m),
            trim_gain: clean_zero(trim_gain),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerLayoutPreset {
    Quad40,
    Surround50,
    Surround70,
    Atmos704,
    Atmos906,
    Octahedron6,
    Cube8,
}

impl SpeakerLayoutPreset {
    pub fn build_speakers(self) -> Result<Vec<SpeakerNode>, VbapError> {
        let entries: Vec<(u32, &str, f64, f64)> = match self {
            Self::Quad40 => vec![
                (1, "左前", -45.0, 0.0),
                (2, "右前", 45.0, 0.0),
                (3, "左后", -135.0, 0.0),
                (4, "右后", 135.0, 0.0),
            ],
            Self::Surround50 => vec![
                (1, "左前", -30.0, 0.0),
                (2, "右前", 30.0, 0.0),
                (3, "中置", 0.0, 0.0),
                (4, "左环绕", -110.0, 0.0),
                (5, "右环绕", 110.0, 0.0),
            ],
            Self::Surround70 => vec![
                (1, "左前", -30.0, 0.0),
                (2, "右前", 30.0, 0.0),
                (3, "中置", 0.0, 0.0),
                (4, "左侧环绕", -90.0, 0.0),
                (5, "右侧环绕", 90.0, 0.0),
                (6, "左后环绕", -145.0, 0.0),
                (7, "右后环绕", 145.0, 0.0),
            ],
            Self::Atmos704 => vec![
                (1, "左前", -30.0, 0.0),
                (2, "右前", 30.0, 0.0),
                (3, "中置", 0.0, 0.0),
                (4, "左侧环绕", -90.0, 0.0),
                (5, "右侧环绕", 90.0, 0.0),
                (6, "左后环绕", -145.0, 0.0),
                (7, "右后环绕", 145.0, 0.0),
                (8, "左前天空", -45.0, 45.0),
                (9, "右前天空", 45.0, 45.0),
                (10, "左后天空", -135.0, 45.0),
                (11, "右后天空", 135.0, 45.0),
            ],
            Self::Atmos906 => vec![
                (1, "左前", -30.0, 0.0),
                (2, "右前", 30.0, 0.0),
                (3, "中置", 0.0, 0.0),
                (4, "左宽", -60.0, 0.0),
                (5, "右宽", 60.0, 0.0),
                (6, "左侧环绕", -90.0, 0.0),
                (7, "右侧环绕", 90.0, 0.0),
                (8, "左后环绕", -145.0, 0.0),
                (9, "右后环绕", 145.0, 0.0),
                (10, "左前天空", -45.0, 45.0),
                (11, "右前天空", 45.0, 45.0),
                (12, "左中天空", -90.0, 45.0),
                (13, "右中天空", 90.0, 45.0),
                (14, "左后天空", -135.0, 45.0),
                (15, "右后天空", 135.0, 45.0),
            ],
            Self::Octahedron6 => vec![
                (1, "正前", 0.0, 0.0),
                (2, "正右", 90.0, 0.0),
                (3, "正后", 180.0, 0.0),
                (4, "正左", -90.0, 0.0),
                (5, "正顶", 0.0, 90.0),
                (6, "正底", 0.0, -90.0),
            ],
            Self::Cube8 => {
                let el = (1.0_f64 / 3.0_f64).sqrt().asin() * RAD_TO_DEG;
                vec![
                    (1, "上前左", -45.0, el),
                    (2, "上前右", 45.0, el),
                    (3, "上后右", 135.0, el),
                    (4, "上后左", -135.0, el),
                    (5, "下前左", -45.0, -el),
                    (6, "下前右", 45.0, -el),
                    (7, "下后右", 135.0, -el),
                    (8, "下后左", -135.0, -el),
                ]
            }
        };
        let mut speakers = Vec::with_capacity(entries.len());
        for (id, label, az, el) in entries {
            speakers.push(SpeakerNode::from_spherical(id, label, az, el)?);
        }
        Ok(speakers)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Quad40 => "4.0 四声道",
            Self::Surround50 => "5.0 环绕声",
            Self::Surround70 => "7.0 环绕声",
            Self::Atmos704 => "7.0.4 全景声",
            Self::Atmos906 => "9.0.6 全景声",
            Self::Octahedron6 => "6 通道对称八面体",
            Self::Cube8 => "8 通道对称立方体",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HullBuildConfig {
    pub auto_virtual_nadir: bool,
    pub auto_virtual_zenith: bool,
    pub require_origin_inside: bool,
    pub min_elevation_span_deg: f64,
}

impl Default for HullBuildConfig {
    fn default() -> Self {
        Self {
            auto_virtual_nadir: true,
            auto_virtual_zenith: true,
            require_origin_inside: true,
            min_elevation_span_deg: 5.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HullTriplet {
    pub triplet_index: usize,
    pub indices: [usize; 3],
    pub speaker_ids: [u32; 3],
    pub normal: Vec3,
    pub plane_offset: f64,
    pub inv_matrix: Mat3,
    pub determinant: f64,
    pub condition_estimate: f64,
    pub solid_angle_sr: f64,
    pub has_virtual_speaker: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConvexHull3D {
    pub speakers: Vec<SpeakerNode>,
    pub triplets: Vec<HullTriplet>,
    pub origin_inside: bool,
    pub total_solid_angle_sr: f64,
    pub euler_characteristic: i64,
    pub edge_count: usize,
    pub virtual_speaker_count: usize,
}

#[derive(Debug, Clone, Copy)]
struct RawFace {
    v: [usize; 3],
    normal: Vec3,
    offset: f64,
    alive: bool,
}

fn make_outward_face(
    points: &[Vec3],
    a: usize,
    b: usize,
    c: usize,
    interior: Vec3,
) -> Option<RawFace> {
    let pa = points[a];
    let pb = points[b];
    let pc = points[c];
    let n_raw = pb.sub(pa).cross(pc.sub(pa));
    let len = n_raw.norm();
    if !len.is_finite() || len <= HULL_COPLANAR_EPSILON {
        return None;
    }
    let mut normal = n_raw.scale(1.0 / len);
    let mut v = [a, b, c];
    let signed_interior = normal.dot(interior.sub(pa));
    if signed_interior > 0.0 {
        normal = normal.scale(-1.0);
        v.swap(1, 2);
    }
    let offset = clean_zero(normal.dot(points[v[0]]));
    Some(RawFace {
        v,
        normal,
        offset,
        alive: true,
    })
}

fn compute_solid_angle(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let num = Vec3::triple_product(a, b, c).abs();
    let den = 1.0 + a.dot(b) + b.dot(c) + c.dot(a);
    let omega = 2.0 * num.atan2(den);
    if omega.is_finite() && omega >= 0.0 {
        omega
    } else {
        0.0
    }
}

fn build_seed_tetrahedron(points: &[Vec3]) -> Result<[usize; 4], VbapError> {
    if points.len() < 4 {
        return Err(VbapError::InsufficientSpeakers {
            actual: points.len(),
            required: 4,
        });
    }
    let i0 = 0usize;
    let mut i1 = 1usize;
    let mut best_dist = -1.0;
    for (i, &p) in points.iter().enumerate().skip(1) {
        let d = p.sub(points[i0]).norm_sq();
        if d > best_dist {
            best_dist = d;
            i1 = i;
        }
    }
    if best_dist <= HULL_COPLANAR_EPSILON {
        return Err(VbapError::DegenerateHull {
            reason: "所有扬声器方向重合",
        });
    }
    let line = points[i1].sub(points[i0]);
    let mut i2 = 0usize;
    let mut best_area = -1.0;
    for (i, &p) in points.iter().enumerate() {
        if i == i0 || i == i1 {
            continue;
        }
        let area = line.cross(p.sub(points[i0])).norm();
        if area > best_area {
            best_area = area;
            i2 = i;
        }
    }
    if best_area <= HULL_COPLANAR_EPSILON {
        return Err(VbapError::DegenerateHull {
            reason: "所有扬声器共线",
        });
    }
    let tri_n = points[i1].sub(points[i0]).cross(points[i2].sub(points[i0]));
    let tri_n_len = tri_n.norm();
    let unit_n = tri_n.scale(1.0 / tri_n_len);
    let mut i3 = 0usize;
    let mut best_vol = -1.0;
    for (i, &p) in points.iter().enumerate() {
        if i == i0 || i == i1 || i == i2 {
            continue;
        }
        let vol = unit_n.dot(p.sub(points[i0])).abs();
        if vol > best_vol {
            best_vol = vol;
            i3 = i;
        }
    }
    if best_vol <= HULL_COPLANAR_EPSILON {
        return Err(VbapError::DegenerateHull {
            reason: "所有扬声器共面，无法构成三维封闭凸包",
        });
    }
    Ok([i0, i1, i2, i3])
}

fn validate_and_sort_speakers(input: &[SpeakerNode]) -> Result<Vec<SpeakerNode>, VbapError> {
    if input.is_empty() {
        return Err(VbapError::EmptySpeakerArray);
    }
    if input.len() > MAX_SPEAKER_COUNT {
        return Err(VbapError::SpeakerLimitExceeded {
            actual: input.len(),
            limit: MAX_SPEAKER_COUNT,
        });
    }
    let mut by_id = BTreeMap::new();
    for s in input {
        if by_id.contains_key(&s.id) {
            return Err(VbapError::DuplicateSpeakerId { id: s.id });
        }
        let norm_s = SpeakerNode::new(
            s.id,
            s.label.clone(),
            s.role,
            s.direction,
            s.distance_m,
            s.trim_gain,
        )?;
        by_id.insert(s.id, norm_s);
    }
    let sorted: Vec<SpeakerNode> = by_id.into_values().collect();
    for i in 0..sorted.len() {
        for j in (i + 1)..sorted.len() {
            if sorted[i].direction.dot(sorted[j].direction) > DUPLICATE_DOT_THRESHOLD {
                return Err(VbapError::DuplicateSpeakerDirection {
                    first_id: sorted[i].id,
                    second_id: sorted[j].id,
                });
            }
        }
    }
    Ok(sorted)
}

fn next_free_id(used: &BTreeSet<u32>, preferred: u32) -> u32 {
    let mut candidate = preferred;
    while used.contains(&candidate) {
        candidate = candidate.saturating_add(1);
    }
    candidate
}

fn inject_virtual_poles(
    mut speakers: Vec<SpeakerNode>,
    config: &HullBuildConfig,
) -> Result<Vec<SpeakerNode>, VbapError> {
    let mut used_ids: BTreeSet<u32> = speakers.iter().map(|s| s.id).collect();
    let mut min_z = f64::INFINITY;
    let mut max_z = f64::NEG_INFINITY;
    for s in &speakers {
        if s.direction.z < min_z {
            min_z = s.direction.z;
        }
        if s.direction.z > max_z {
            max_z = s.direction.z;
        }
    }
    let min_el_rad = config.min_elevation_span_deg.max(0.5) * DEG_TO_RAD;
    let threshold = min_el_rad.sin();
    if config.auto_virtual_nadir && min_z > -threshold {
        let id = next_free_id(&used_ids, VIRTUAL_NADIR_BASE_ID);
        used_ids.insert(id);
        speakers.push(SpeakerNode::new(
            id,
            "虚拟底极点",
            SpeakerRole::VirtualNadir,
            Vec3::from_raw(0.0, 0.0, -1.0),
            2.0,
            1.0,
        )?);
    }
    if config.auto_virtual_zenith && max_z < threshold {
        let id = next_free_id(&used_ids, VIRTUAL_ZENITH_BASE_ID);
        used_ids.insert(id);
        speakers.push(SpeakerNode::new(
            id,
            "虚拟顶极点",
            SpeakerRole::VirtualZenith,
            Vec3::from_raw(0.0, 0.0, 1.0),
            2.0,
            1.0,
        )?);
    }
    speakers.sort_by_key(|s| s.id);
    Ok(speakers)
}

impl ConvexHull3D {
    pub fn build(input: &[SpeakerNode], config: &HullBuildConfig) -> Result<Self, VbapError> {
        let base_speakers = validate_and_sort_speakers(input)?;
        let speakers = inject_virtual_poles(base_speakers, config)?;
        let points: Vec<Vec3> = speakers.iter().map(|s| s.direction).collect();
        let seed = build_seed_tetrahedron(&points)?;
        let interior = points[seed[0]]
            .add(points[seed[1]])
            .add(points[seed[2]])
            .add(points[seed[3]])
            .scale(0.25);

        let mut faces: Vec<RawFace> = Vec::new();
        let seed_tris = [
            (seed[0], seed[1], seed[2]),
            (seed[0], seed[1], seed[3]),
            (seed[0], seed[2], seed[3]),
            (seed[1], seed[2], seed[3]),
        ];
        for (a, b, c) in seed_tris {
            if let Some(face) = make_outward_face(&points, a, b, c, interior) {
                faces.push(face);
            }
        }
        if faces.len() < 4 {
            return Err(VbapError::DegenerateHull {
                reason: "初始四面体构建失败",
            });
        }

        let seed_set: BTreeSet<usize> = seed.into_iter().collect();
        for idx in 0..points.len() {
            if seed_set.contains(&idx) {
                continue;
            }
            let p = points[idx];
            let mut visible_indices = Vec::new();
            for (fi, face) in faces.iter().enumerate() {
                if !face.alive {
                    continue;
                }
                let dist = face.normal.dot(p) - face.offset;
                if dist > HULL_COPLANAR_EPSILON {
                    visible_indices.push(fi);
                }
            }
            if visible_indices.is_empty() {
                continue;
            }
            let mut edge_counts: BTreeMap<(usize, usize), usize> = BTreeMap::new();
            for &fi in &visible_indices {
                let v = faces[fi].v;
                faces[fi].alive = false;
                let edges = [(v[0], v[1]), (v[1], v[2]), (v[2], v[0])];
                for (ea, eb) in edges {
                    let key = if ea < eb { (ea, eb) } else { (eb, ea) };
                    *edge_counts.entry(key).or_insert(0) += 1;
                }
            }
            let mut horizon_directed = Vec::new();
            for &fi in &visible_indices {
                let v = faces[fi].v;
                let edges = [(v[0], v[1]), (v[1], v[2]), (v[2], v[0])];
                for (ea, eb) in edges {
                    let key = if ea < eb { (ea, eb) } else { (eb, ea) };
                    if edge_counts.get(&key).copied().unwrap_or(0) == 1 {
                        horizon_directed.push((ea, eb));
                    }
                }
            }
            for (ea, eb) in horizon_directed {
                if let Some(new_face) = make_outward_face(&points, ea, eb, idx, interior) {
                    faces.push(new_face);
                }
            }
        }

        let alive_faces: Vec<RawFace> = faces.into_iter().filter(|f| f.alive).collect();
        if alive_faces.len() < 4 {
            return Err(VbapError::DegenerateHull {
                reason: "最终凸包三角面数量不足 4 个",
            });
        }

        let mut origin_inside = true;
        let mut vertex_set = BTreeSet::new();
        let mut edge_set = BTreeSet::new();
        let mut triplets = Vec::with_capacity(alive_faces.len());
        let mut total_solid_angle_sr = 0.0;

        for (ti, face) in alive_faces.iter().enumerate() {
            if face.offset <= DEFAULT_EPSILON {
                origin_inside = false;
            }
            let [i0, i1, i2] = face.v;
            vertex_set.insert(i0);
            vertex_set.insert(i1);
            vertex_set.insert(i2);
            for (ea, eb) in [(i0, i1), (i1, i2), (i2, i0)] {
                let key = if ea < eb { (ea, eb) } else { (eb, ea) };
                edge_set.insert(key);
            }
            let mat = Mat3::from_columns(points[i0], points[i1], points[i2]);
            let (inv_matrix, determinant) = mat.invert(ti)?;
            let condition_estimate = clean_zero(mat.frobenius_norm() * inv_matrix.frobenius_norm());
            let solid_angle_sr = compute_solid_angle(points[i0], points[i1], points[i2]);
            total_solid_angle_sr += solid_angle_sr;
            let has_virtual_speaker = speakers[i0].role.is_virtual()
                || speakers[i1].role.is_virtual()
                || speakers[i2].role.is_virtual();
            triplets.push(HullTriplet {
                triplet_index: ti,
                indices: [i0, i1, i2],
                speaker_ids: [speakers[i0].id, speakers[i1].id, speakers[i2].id],
                normal: face.normal,
                plane_offset: face.offset,
                inv_matrix,
                determinant,
                condition_estimate,
                solid_angle_sr,
                has_virtual_speaker,
            });
        }

        if config.require_origin_inside && !origin_inside {
            return Err(VbapError::OriginOutsideHull);
        }

        let v_count = vertex_set.len() as i64;
        let e_count = edge_set.len() as i64;
        let f_count = triplets.len() as i64;
        let virtual_speaker_count = speakers.iter().filter(|s| s.role.is_virtual()).count();

        Ok(Self {
            speakers,
            triplets,
            origin_inside,
            total_solid_angle_sr: clean_zero(total_solid_angle_sr),
            euler_characteristic: v_count - e_count + f_count,
            edge_count: edge_set.len(),
            virtual_speaker_count,
        })
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv1a_update(h, SNAPSHOT_MAGIC.as_bytes());
        h = fnv1a_u32(h, SNAPSHOT_VERSION);
        h = fnv1a_u32(h, self.speakers.len() as u32);
        for s in &self.speakers {
            h = fnv1a_u32(h, s.id);
            h = fnv1a_update(h, &[s.role.code()]);
            h = fnv1a_update(h, s.label.as_bytes());
            h = fnv1a_f64(h, s.direction.x);
            h = fnv1a_f64(h, s.direction.y);
            h = fnv1a_f64(h, s.direction.z);
            h = fnv1a_f64(h, s.distance_m);
            h = fnv1a_f64(h, s.trim_gain);
        }
        h = fnv1a_u32(h, self.triplets.len() as u32);
        for t in &self.triplets {
            for &sid in &t.speaker_ids {
                h = fnv1a_u32(h, sid);
            }
        }
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalizationMode {
    ConstantPower,
    ConstantAmplitude,
    Unnormalized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VirtualHandling {
    Discard,
    RedistributeEqual,
    RedistributeNearest,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolveConfig {
    pub normalization: NormalizationMode,
    pub virtual_handling: VirtualHandling,
    pub target_energy: f64,
    pub active_gain_floor: f64,
    pub apply_speaker_trim: bool,
}

impl Default for SolveConfig {
    fn default() -> Self {
        Self {
            normalization: NormalizationMode::ConstantPower,
            virtual_handling: VirtualHandling::RedistributeNearest,
            target_energy: 1.0,
            active_gain_floor: 1e-6,
            apply_speaker_trim: true,
        }
    }
}

impl SolveConfig {
    pub fn validate(&self) -> Result<(), VbapError> {
        if !self.target_energy.is_finite() || self.target_energy <= 0.0 {
            return Err(VbapError::InvalidTargetEnergy {
                value: self.target_energy,
            });
        }
        if !self.active_gain_floor.is_finite()
            || self.active_gain_floor < 0.0
            || self.active_gain_floor >= 1.0
        {
            return Err(VbapError::InvalidGainFloor {
                value: self.active_gain_floor,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GainSolution {
    pub target_direction: Vec3,
    pub active_triplet_index: usize,
    pub triplet_speaker_ids: [u32; 3],
    pub gains: BTreeMap<u32, f64>,
    pub dominant_speaker_id: u32,
    pub energy_l2: f64,
    pub amplitude_l1: f64,
    pub min_raw_gain: f64,
    pub matrix_condition: f64,
    pub virtual_energy_redistributed: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpreadSolveConfig {
    pub spread_deg: f64,
    pub ring_count: usize,
    pub samples_per_ring: usize,
    pub solve: SolveConfig,
}

impl Default for SpreadSolveConfig {
    fn default() -> Self {
        Self {
            spread_deg: 0.0,
            ring_count: 2,
            samples_per_ring: 8,
            solve: SolveConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GainDiffReport {
    pub max_channel_delta: f64,
    pub rms_delta: f64,
    pub added_speakers: BTreeSet<u32>,
    pub removed_speakers: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HullAuditReport {
    pub speaker_count: usize,
    pub physical_speaker_count: usize,
    pub virtual_speaker_count: usize,
    pub triplet_count: usize,
    pub edge_count: usize,
    pub euler_characteristic: i64,
    pub origin_inside: bool,
    pub total_solid_angle_sr: f64,
    pub solid_angle_error_sr: f64,
    pub min_determinant_abs: f64,
    pub max_condition_estimate: f64,
    pub warnings_zh: Vec<String>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapSnapshot {
    pub magic: String,
    pub version: u32,
    pub speakers: Vec<SpeakerNode>,
    pub triplets: Vec<[u32; 3]>,
    pub checksum: u64,
}

#[derive(Debug, Clone)]
pub struct VbapSolver {
    hull: ConvexHull3D,
    speaker_index_by_id: BTreeMap<u32, usize>,
}

impl VbapSolver {
    pub fn from_speakers(
        speakers: &[SpeakerNode],
        config: &HullBuildConfig,
    ) -> Result<Self, VbapError> {
        let hull = ConvexHull3D::build(speakers, config)?;
        let mut speaker_index_by_id = BTreeMap::new();
        for (idx, s) in hull.speakers.iter().enumerate() {
            speaker_index_by_id.insert(s.id, idx);
        }
        Ok(Self {
            hull,
            speaker_index_by_id,
        })
    }

    pub fn from_preset(
        preset: SpeakerLayoutPreset,
        config: &HullBuildConfig,
    ) -> Result<Self, VbapError> {
        let speakers = preset.build_speakers()?;
        Self::from_speakers(&speakers, config)
    }

    pub fn hull(&self) -> &ConvexHull3D {
        &self.hull
    }

    pub fn audit(&self) -> HullAuditReport {
        let mut min_det = f64::INFINITY;
        let mut max_cond = 0.0_f64;
        for t in &self.hull.triplets {
            let abs_det = t.determinant.abs();
            if abs_det < min_det {
                min_det = abs_det;
            }
            if t.condition_estimate > max_cond {
                max_cond = t.condition_estimate;
            }
        }
        if !min_det.is_finite() {
            min_det = 0.0;
        }
        let target_omega = 4.0 * PI;
        let solid_angle_error_sr = (self.hull.total_solid_angle_sr - target_omega).abs();
        let mut warnings_zh = Vec::new();
        if !self.hull.origin_inside {
            warnings_zh
                .push("坐标原点未严格位于三维凸包内部，部分方向可能出现回退求解".to_string());
        }
        if self.hull.euler_characteristic != 2 {
            warnings_zh.push(format!(
                "欧拉示性数异常：期望 2，实际 {}",
                self.hull.euler_characteristic
            ));
        }
        if solid_angle_error_sr > 1e-2 {
            warnings_zh.push(format!(
                "立体角覆盖偏差偏大：{solid_angle_error_sr:.4} 球面度"
            ));
        }
        if max_cond > 20.0 {
            warnings_zh.push(format!(
                "存在条件数偏高的三元组：最大值 {max_cond:.2}，可能导致局部声像抖动"
            ));
        }
        let physical_speaker_count = self
            .hull
            .speakers
            .iter()
            .filter(|s| !s.role.is_virtual())
            .count();
        HullAuditReport {
            speaker_count: self.hull.speakers.len(),
            physical_speaker_count,
            virtual_speaker_count: self.hull.virtual_speaker_count,
            triplet_count: self.hull.triplets.len(),
            edge_count: self.hull.edge_count,
            euler_characteristic: self.hull.euler_characteristic,
            origin_inside: self.hull.origin_inside,
            total_solid_angle_sr: self.hull.total_solid_angle_sr,
            solid_angle_error_sr,
            min_determinant_abs: min_det,
            max_condition_estimate: max_cond,
            warnings_zh,
            fingerprint: self.hull.fingerprint(),
        }
    }

    pub fn solve_spherical(
        &self,
        azimuth_deg: f64,
        elevation_deg: f64,
        config: &SolveConfig,
    ) -> Result<GainSolution, VbapError> {
        let dir = SphericalDir::new(azimuth_deg, elevation_deg)?.to_unit_vec3()?;
        self.solve_direction(dir, config)
    }

    pub fn solve_direction(
        &self,
        direction: Vec3,
        config: &SolveConfig,
    ) -> Result<GainSolution, VbapError> {
        config.validate()?;
        let target = direction.normalize("目标声源方向")?;
        let mut best: Option<(usize, Vec3, f64)> = None;
        for triplet in &self.hull.triplets {
            let raw = triplet.inv_matrix.mul_vec(target);
            if !raw.x.is_finite() || !raw.y.is_finite() || !raw.z.is_finite() {
                continue;
            }
            let min_g = raw.x.min(raw.y).min(raw.z);
            match best {
                None => best = Some((triplet.triplet_index, raw, min_g)),
                Some((_, _, cur_min)) if min_g > cur_min => {
                    best = Some((triplet.triplet_index, raw, min_g));
                }
                _ => {}
            }
        }
        let Some((triplet_index, raw_gains, min_raw_gain)) = best else {
            return Err(VbapError::NoValidTripletFound);
        };
        let triplet = &self.hull.triplets[triplet_index];
        let clamped = [
            raw_gains.x.max(0.0),
            raw_gains.y.max(0.0),
            raw_gains.z.max(0.0),
        ];

        let mut raw_map: BTreeMap<u32, f64> = BTreeMap::new();
        for k in 0..3 {
            let g = clamped[k];
            if g > 0.0 {
                *raw_map.entry(triplet.speaker_ids[k]).or_insert(0.0) += g;
            }
        }

        let virtual_energy_redistributed =
            self.redistribute_virtual_gains(&mut raw_map, target, config.virtual_handling);

        if config.apply_speaker_trim {
            for (&sid, gain) in raw_map.iter_mut() {
                if let Some(&idx) = self.speaker_index_by_id.get(&sid) {
                    *gain *= self.hull.speakers[idx].trim_gain;
                }
            }
        }

        normalize_gain_map(&mut raw_map, config.normalization, config.target_energy);
        raw_map.retain(|_, g| *g > config.active_gain_floor && g.is_finite());

        let (energy_l2, amplitude_l1, dominant_speaker_id) = summarize_gains(&raw_map);

        Ok(GainSolution {
            target_direction: target,
            active_triplet_index: triplet_index,
            triplet_speaker_ids: triplet.speaker_ids,
            gains: raw_map,
            dominant_speaker_id,
            energy_l2,
            amplitude_l1,
            min_raw_gain: clean_zero(min_raw_gain),
            matrix_condition: triplet.condition_estimate,
            virtual_energy_redistributed: clean_zero(virtual_energy_redistributed),
        })
    }

    pub fn solve_with_spread(
        &self,
        direction: Vec3,
        spread_config: &SpreadSolveConfig,
    ) -> Result<GainSolution, VbapError> {
        spread_config.solve.validate()?;
        if !spread_config.spread_deg.is_finite()
            || !(0.0..=180.0).contains(&spread_config.spread_deg)
        {
            return Err(VbapError::InvalidSpreadAngle {
                value_deg: spread_config.spread_deg,
            });
        }
        if spread_config.ring_count > MAX_SPREAD_RINGS {
            return Err(VbapError::InvalidSpreadRingCount {
                count: spread_config.ring_count,
            });
        }
        if spread_config.spread_deg <= DEFAULT_EPSILON || spread_config.ring_count == 0 {
            return self.solve_direction(direction, &spread_config.solve);
        }

        let center = direction.normalize("扩散中心方向")?;
        let (u, v) = tangent_basis(center);
        let half_rad = (spread_config.spread_deg * 0.5) * DEG_TO_RAD;
        let samples_per_ring = spread_config.samples_per_ring.max(4);
        let mut ray_dirs = Vec::with_capacity(1 + spread_config.ring_count * samples_per_ring);
        ray_dirs.push(center);
        for ring in 1..=spread_config.ring_count {
            let frac = (ring as f64) / (spread_config.ring_count as f64);
            let angle = half_rad * frac;
            let sin_a = angle.sin();
            let cos_a = angle.cos();
            let phase_offset = if ring % 2 == 0 {
                PI / (samples_per_ring as f64)
            } else {
                0.0
            };
            for s in 0..samples_per_ring {
                let phi = 2.0 * PI * (s as f64) / (samples_per_ring as f64) + phase_offset;
                let ray = center
                    .scale(cos_a)
                    .add(u.scale(sin_a * phi.cos()))
                    .add(v.scale(sin_a * phi.sin()));
                if let Ok(norm_ray) = ray.normalize("扩散采样射线") {
                    ray_dirs.push(norm_ray);
                }
            }
        }

        let center_solution = self.solve_direction(center, &spread_config.solve)?;
        let mut accum_power: BTreeMap<u32, f64> = BTreeMap::new();
        for ray in ray_dirs {
            let sol = self.solve_direction(ray, &spread_config.solve)?;
            for (sid, gain) in sol.gains {
                *accum_power.entry(sid).or_insert(0.0) += gain * gain;
            }
        }
        let mut merged: BTreeMap<u32, f64> = accum_power
            .into_iter()
            .map(|(sid, p)| (sid, p.sqrt()))
            .collect();
        normalize_gain_map(
            &mut merged,
            spread_config.solve.normalization,
            spread_config.solve.target_energy,
        );
        merged.retain(|_, g| *g > spread_config.solve.active_gain_floor && g.is_finite());
        let (energy_l2, amplitude_l1, dominant_speaker_id) = summarize_gains(&merged);

        Ok(GainSolution {
            target_direction: center,
            active_triplet_index: center_solution.active_triplet_index,
            triplet_speaker_ids: center_solution.triplet_speaker_ids,
            gains: merged,
            dominant_speaker_id,
            energy_l2,
            amplitude_l1,
            min_raw_gain: center_solution.min_raw_gain,
            matrix_condition: center_solution.matrix_condition,
            virtual_energy_redistributed: center_solution.virtual_energy_redistributed,
        })
    }

    pub fn solve_batch(
        &self,
        directions: &[Vec3],
        config: &SolveConfig,
    ) -> Result<Vec<GainSolution>, VbapError> {
        let mut out = Vec::with_capacity(directions.len());
        for &dir in directions {
            out.push(self.solve_direction(dir, config)?);
        }
        Ok(out)
    }

    pub fn speaker_by_id(&self, id: u32) -> Result<&SpeakerNode, VbapError> {
        let Some(&idx) = self.speaker_index_by_id.get(&id) else {
            return Err(VbapError::SpeakerNotFound { id });
        };
        Ok(&self.hull.speakers[idx])
    }

    pub fn export_snapshot(&self) -> VbapSnapshot {
        let triplets: Vec<[u32; 3]> = self.hull.triplets.iter().map(|t| t.speaker_ids).collect();
        let checksum = compute_snapshot_checksum(&self.hull.speakers, &triplets);
        VbapSnapshot {
            magic: SNAPSHOT_MAGIC.to_string(),
            version: SNAPSHOT_VERSION,
            speakers: self.hull.speakers.clone(),
            triplets,
            checksum,
        }
    }

    pub fn verify_snapshot(snapshot: &VbapSnapshot) -> Result<(), VbapError> {
        if snapshot.magic != SNAPSHOT_MAGIC {
            return Err(VbapError::SnapshotHeaderInvalid);
        }
        if snapshot.version != SNAPSHOT_VERSION {
            return Err(VbapError::SnapshotVersionMismatch {
                expected: SNAPSHOT_VERSION,
                actual: snapshot.version,
            });
        }
        let actual = compute_snapshot_checksum(&snapshot.speakers, &snapshot.triplets);
        if actual != snapshot.checksum {
            return Err(VbapError::SnapshotChecksumMismatch {
                expected: snapshot.checksum,
                actual,
            });
        }
        Ok(())
    }

    pub fn from_snapshot(snapshot: &VbapSnapshot) -> Result<Self, VbapError> {
        Self::verify_snapshot(snapshot)?;
        let config = HullBuildConfig {
            auto_virtual_nadir: false,
            auto_virtual_zenith: false,
            require_origin_inside: false,
            min_elevation_span_deg: 5.0,
        };
        Self::from_speakers(&snapshot.speakers, &config)
    }

    fn redistribute_virtual_gains(
        &self,
        raw_map: &mut BTreeMap<u32, f64>,
        target: Vec3,
        policy: VirtualHandling,
    ) -> f64 {
        let mut virtual_ids = Vec::new();
        for &sid in raw_map.keys() {
            if let Some(&idx) = self.speaker_index_by_id.get(&sid)
                && self.hull.speakers[idx].role.is_virtual()
            {
                virtual_ids.push(sid);
            }
        }
        if virtual_ids.is_empty() {
            return 0.0;
        }
        let mut removed_power = 0.0;
        for vid in virtual_ids {
            if let Some(vg) = raw_map.remove(&vid) {
                removed_power += vg * vg;
            }
        }
        if removed_power <= 0.0 {
            return 0.0;
        }
        match policy {
            VirtualHandling::Discard => 0.0,
            VirtualHandling::RedistributeEqual => {
                let phys_ids: Vec<u32> = self
                    .hull
                    .speakers
                    .iter()
                    .filter(|s| !s.role.is_virtual())
                    .map(|s| s.id)
                    .collect();
                if phys_ids.is_empty() {
                    return 0.0;
                }
                let share = (removed_power / (phys_ids.len() as f64)).sqrt();
                for pid in phys_ids {
                    let existing = raw_map.get(&pid).copied().unwrap_or(0.0);
                    raw_map.insert(pid, (existing * existing + share * share).sqrt());
                }
                removed_power.sqrt()
            }
            VirtualHandling::RedistributeNearest => {
                let mut nearest_id: Option<(u32, f64)> = None;
                for s in &self.hull.speakers {
                    if s.role.is_virtual() {
                        continue;
                    }
                    let d = s.direction.dot(target);
                    match nearest_id {
                        None => nearest_id = Some((s.id, d)),
                        Some((_, best_d)) if d > best_d => nearest_id = Some((s.id, d)),
                        _ => {}
                    }
                }
                if let Some((pid, _)) = nearest_id {
                    let existing = raw_map.get(&pid).copied().unwrap_or(0.0);
                    raw_map.insert(pid, (existing * existing + removed_power).sqrt());
                    removed_power.sqrt()
                } else {
                    0.0
                }
            }
        }
    }
}

pub fn diff_gain_maps(a: &BTreeMap<u32, f64>, b: &BTreeMap<u32, f64>) -> GainDiffReport {
    let mut keys = BTreeSet::new();
    for &k in a.keys() {
        keys.insert(k);
    }
    for &k in b.keys() {
        keys.insert(k);
    }
    let mut max_delta = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut added_speakers = BTreeSet::new();
    let mut removed_speakers = BTreeSet::new();
    for k in &keys {
        let va = a.get(k).copied().unwrap_or(0.0);
        let vb = b.get(k).copied().unwrap_or(0.0);
        let delta = (vb - va).abs();
        if delta > max_delta {
            max_delta = delta;
        }
        sum_sq += delta * delta;
        if va == 0.0 && vb > 0.0 {
            added_speakers.insert(*k);
        } else if va > 0.0 && vb == 0.0 {
            removed_speakers.insert(*k);
        }
    }
    let rms_delta = if keys.is_empty() {
        0.0
    } else {
        (sum_sq / (keys.len() as f64)).sqrt()
    };
    GainDiffReport {
        max_channel_delta: clean_zero(max_delta),
        rms_delta: clean_zero(rms_delta),
        added_speakers,
        removed_speakers,
    }
}

fn tangent_basis(normal: Vec3) -> (Vec3, Vec3) {
    let reference = if normal.z.abs() < 0.9 {
        Vec3::from_raw(0.0, 0.0, 1.0)
    } else {
        Vec3::from_raw(1.0, 0.0, 0.0)
    };
    let u = normal
        .cross(reference)
        .normalize("切向基向量")
        .unwrap_or(Vec3::from_raw(1.0, 0.0, 0.0));
    let v = normal
        .cross(u)
        .normalize("副切向基向量")
        .unwrap_or(Vec3::from_raw(0.0, 1.0, 0.0));
    (u, v)
}

fn normalize_gain_map(gains: &mut BTreeMap<u32, f64>, mode: NormalizationMode, target_energy: f64) {
    match mode {
        NormalizationMode::Unnormalized => {}
        NormalizationMode::ConstantPower => {
            let sum_sq: f64 = gains.values().map(|g| g * g).sum();
            let norm = sum_sq.sqrt();
            if norm > DEFAULT_EPSILON && norm.is_finite() {
                let scale = target_energy / norm;
                for g in gains.values_mut() {
                    *g = clean_zero(*g * scale);
                }
            }
        }
        NormalizationMode::ConstantAmplitude => {
            let sum_abs: f64 = gains.values().map(|g| g.abs()).sum();
            if sum_abs > DEFAULT_EPSILON && sum_abs.is_finite() {
                let scale = target_energy / sum_abs;
                for g in gains.values_mut() {
                    *g = clean_zero(*g * scale);
                }
            }
        }
    }
}

fn summarize_gains(gains: &BTreeMap<u32, f64>) -> (f64, f64, u32) {
    let mut sum_sq = 0.0;
    let mut sum_abs = 0.0;
    let mut dominant_id = 0u32;
    let mut dominant_gain = -1.0;
    for (&sid, &g) in gains {
        sum_sq += g * g;
        sum_abs += g.abs();
        if g > dominant_gain {
            dominant_gain = g;
            dominant_id = sid;
        }
    }
    (clean_zero(sum_sq.sqrt()), clean_zero(sum_abs), dominant_id)
}

fn compute_snapshot_checksum(speakers: &[SpeakerNode], triplets: &[[u32; 3]]) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv1a_update(h, SNAPSHOT_MAGIC.as_bytes());
    h = fnv1a_u32(h, SNAPSHOT_VERSION);
    h = fnv1a_u32(h, speakers.len() as u32);
    for s in speakers {
        h = fnv1a_u32(h, s.id);
        h = fnv1a_update(h, &[s.role.code()]);
        h = fnv1a_update(h, s.label.as_bytes());
        h = fnv1a_f64(h, s.direction.x);
        h = fnv1a_f64(h, s.direction.y);
        h = fnv1a_f64(h, s.direction.z);
        h = fnv1a_f64(h, s.distance_m);
        h = fnv1a_f64(h, s.trim_gain);
    }
    h = fnv1a_u32(h, triplets.len() as u32);
    for t in triplets {
        for &sid in t {
            h = fnv1a_u32(h, sid);
        }
    }
    h
}

#[cfg(test)]
mod tests;
