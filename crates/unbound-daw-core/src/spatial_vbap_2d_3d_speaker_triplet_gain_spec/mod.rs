use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const DEFAULT_MIN_DETERMINANT: f64 = 1e-4;
const DEFAULT_GAIN_EPSILON: f64 = 1e-7;
const DEFAULT_PLANE_EPSILON: f64 = 1e-5;
const DEFAULT_MIN_SPEAKER_SEPARATION_DEG: f64 = 1.0;
const DEFAULT_MAX_2D_PAIR_SPAN_DEG: f64 = 179.0;
const DEFAULT_ZENITH_CAP_THRESHOLD_DEG: f64 = 75.0;
const DEFAULT_NADIR_CAP_THRESHOLD_DEG: f64 = -75.0;
const VIRTUAL_ZENITH_ID: u32 = u32::MAX - 1;
const VIRTUAL_NADIR_ID: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }

    pub fn norm_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn from_azimuth_deg(azimuth_deg: f64) -> Self {
        let rad = azimuth_deg.to_radians();
        Self {
            x: rad.cos(),
            y: rad.sin(),
        }
    }
}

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

    pub fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
            z: self.z * factor,
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    pub fn norm_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn normalized(self) -> Option<Self> {
        let n = self.norm();
        if !n.is_finite() || n <= 1e-12 {
            return None;
        }
        Some(self.scale(1.0 / n))
    }

    pub fn angle_deg(self, other: Self) -> f64 {
        let denom = self.norm() * other.norm();
        if denom <= 1e-12 {
            return 0.0;
        }
        (self.dot(other) / denom)
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SphericalDirection {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, VbapError> {
        if !azimuth_deg.is_finite() || !elevation_deg.is_finite() {
            return Err(VbapError::InvalidDirection {
                speaker_id: None,
                reason: String::from("方位角或俯仰角包含非有限数值"),
            });
        }
        if !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(VbapError::InvalidDirection {
                speaker_id: None,
                reason: format!("俯仰角 {:.3}° 超出 [-90°, 90°] 有效范围", elevation_deg),
            });
        }
        Ok(Self {
            azimuth_deg: normalize_azimuth_deg(azimuth_deg),
            elevation_deg,
        })
    }

    pub fn horizontal(azimuth_deg: f64) -> Result<Self, VbapError> {
        Self::new(azimuth_deg, 0.0)
    }

    pub fn to_unit_vec3(self) -> Vec3 {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        Vec3 {
            x: cos_el * az.cos(),
            y: cos_el * az.sin(),
            z: el.sin(),
        }
    }

    pub fn from_unit_vec3(vec: Vec3) -> Result<Self, VbapError> {
        let unit = match vec.normalized() {
            Some(u) => u,
            None => {
                return Err(VbapError::InvalidDirection {
                    speaker_id: None,
                    reason: String::from("零向量无法转换为球面方向"),
                });
            }
        };
        let elevation_deg = unit.z.clamp(-1.0, 1.0).asin().to_degrees();
        let azimuth_deg = if unit.x.abs() < 1e-12 && unit.y.abs() < 1e-12 {
            0.0
        } else {
            normalize_azimuth_deg(unit.y.atan2(unit.x).to_degrees())
        };
        Ok(Self {
            azimuth_deg,
            elevation_deg,
        })
    }
}

pub fn normalize_azimuth_deg(azimuth_deg: f64) -> f64 {
    let mut a = (azimuth_deg + 180.0).rem_euclid(360.0) - 180.0;
    if (a + 180.0).abs() < 1e-12 {
        a = -180.0;
    }
    if a.abs() < 1e-12 {
        a = 0.0;
    }
    a
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VbapDimension {
    TwoD,
    ThreeD,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerRole {
    Physical,
    VirtualZenith,
    VirtualNadir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VirtualSpeakerGainPolicy {
    DropAndRenormalize,
    RedistributeToActivePhysical,
    KeepForDiagnostics,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerSpec {
    pub id: u32,
    pub direction: SphericalDirection,
    pub unit_vec: Vec3,
    pub role: SpeakerRole,
}

impl SpeakerSpec {
    pub fn physical(id: u32, azimuth_deg: f64, elevation_deg: f64) -> Result<Self, VbapError> {
        let direction = match SphericalDirection::new(azimuth_deg, elevation_deg) {
            Ok(dir) => dir,
            Err(VbapError::InvalidDirection { reason, .. }) => {
                return Err(VbapError::InvalidDirection {
                    speaker_id: Some(id),
                    reason,
                });
            }
            Err(other) => return Err(other),
        };
        Ok(Self {
            id,
            direction,
            unit_vec: direction.to_unit_vec3(),
            role: SpeakerRole::Physical,
        })
    }

    pub fn physical_2d(id: u32, azimuth_deg: f64) -> Result<Self, VbapError> {
        Self::physical(id, azimuth_deg, 0.0)
    }

    fn virtual_zenith() -> Self {
        let direction = SphericalDirection {
            azimuth_deg: 0.0,
            elevation_deg: 90.0,
        };
        Self {
            id: VIRTUAL_ZENITH_ID,
            direction,
            unit_vec: Vec3::new(0.0, 0.0, 1.0),
            role: SpeakerRole::VirtualZenith,
        }
    }

    fn virtual_nadir() -> Self {
        let direction = SphericalDirection {
            azimuth_deg: 0.0,
            elevation_deg: -90.0,
        };
        Self {
            id: VIRTUAL_NADIR_ID,
            direction,
            unit_vec: Vec3::new(0.0, 0.0, -1.0),
            role: SpeakerRole::VirtualNadir,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapConfig {
    pub dimension: VbapDimension,
    pub min_determinant: f64,
    pub gain_epsilon: f64,
    pub min_speaker_separation_deg: f64,
    pub max_2d_pair_span_deg: f64,
    pub allow_open_2d_arc: bool,
    pub auto_add_virtual_zenith: bool,
    pub auto_add_virtual_nadir: bool,
    pub zenith_cap_threshold_deg: f64,
    pub nadir_cap_threshold_deg: f64,
    pub virtual_gain_policy: VirtualSpeakerGainPolicy,
}

impl VbapConfig {
    pub fn default_2d() -> Self {
        Self {
            dimension: VbapDimension::TwoD,
            min_determinant: DEFAULT_MIN_DETERMINANT,
            gain_epsilon: DEFAULT_GAIN_EPSILON,
            min_speaker_separation_deg: DEFAULT_MIN_SPEAKER_SEPARATION_DEG,
            max_2d_pair_span_deg: DEFAULT_MAX_2D_PAIR_SPAN_DEG,
            allow_open_2d_arc: false,
            auto_add_virtual_zenith: false,
            auto_add_virtual_nadir: false,
            zenith_cap_threshold_deg: DEFAULT_ZENITH_CAP_THRESHOLD_DEG,
            nadir_cap_threshold_deg: DEFAULT_NADIR_CAP_THRESHOLD_DEG,
            virtual_gain_policy: VirtualSpeakerGainPolicy::DropAndRenormalize,
        }
    }

    pub fn default_3d() -> Self {
        Self {
            dimension: VbapDimension::ThreeD,
            min_determinant: DEFAULT_MIN_DETERMINANT,
            gain_epsilon: DEFAULT_GAIN_EPSILON,
            min_speaker_separation_deg: DEFAULT_MIN_SPEAKER_SEPARATION_DEG,
            max_2d_pair_span_deg: DEFAULT_MAX_2D_PAIR_SPAN_DEG,
            allow_open_2d_arc: false,
            auto_add_virtual_zenith: true,
            auto_add_virtual_nadir: true,
            zenith_cap_threshold_deg: DEFAULT_ZENITH_CAP_THRESHOLD_DEG,
            nadir_cap_threshold_deg: DEFAULT_NADIR_CAP_THRESHOLD_DEG,
            virtual_gain_policy: VirtualSpeakerGainPolicy::DropAndRenormalize,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mat2x2Inverse {
    pub r00: f64,
    pub r01: f64,
    pub r10: f64,
    pub r11: f64,
    pub determinant: f64,
}

impl Mat2x2Inverse {
    pub fn invert_columns(c0: Vec2, c1: Vec2, min_det: f64) -> Option<Self> {
        let det = c0.x * c1.y - c1.x * c0.y;
        if !det.is_finite() || det.abs() < min_det {
            return None;
        }
        let inv = 1.0 / det;
        Some(Self {
            r00: c1.y * inv,
            r01: -c1.x * inv,
            r10: -c0.y * inv,
            r11: c0.x * inv,
            determinant: det,
        })
    }

    pub fn mul_vec2(&self, v: Vec2) -> (f64, f64) {
        (
            self.r00 * v.x + self.r01 * v.y,
            self.r10 * v.x + self.r11 * v.y,
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mat3x3Inverse {
    pub row0: Vec3,
    pub row1: Vec3,
    pub row2: Vec3,
    pub determinant: f64,
}

impl Mat3x3Inverse {
    pub fn invert_columns(c0: Vec3, c1: Vec3, c2: Vec3, min_det: f64) -> Option<Self> {
        let det = c0.dot(c1.cross(c2));
        if !det.is_finite() || det.abs() < min_det {
            return None;
        }
        let inv = 1.0 / det;
        Some(Self {
            row0: c1.cross(c2).scale(inv),
            row1: c2.cross(c0).scale(inv),
            row2: c0.cross(c1).scale(inv),
            determinant: det,
        })
    }

    pub fn mul_vec3(&self, v: Vec3) -> (f64, f64, f64) {
        (self.row0.dot(v), self.row1.dot(v), self.row2.dot(v))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerPair2D {
    pub speaker_ids: [u32; 2],
    pub azimuth_span_deg: f64,
    pub inverse_matrix: Mat2x2Inverse,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerTriplet3D {
    pub speaker_ids: [u32; 3],
    pub outward_normal: Vec3,
    pub inverse_matrix: Mat3x3Inverse,
    pub contains_virtual_speaker: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RejectedTripletRecord {
    pub speaker_ids: [u32; 3],
    pub determinant: f64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VirtualSpeakerAudit {
    pub added_virtual_zenith: bool,
    pub added_virtual_nadir: bool,
    pub max_physical_elevation_deg: f64,
    pub min_physical_elevation_deg: f64,
    pub hull_closed: bool,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TriangulationReport {
    pub dimension: VbapDimension,
    pub physical_speaker_count: usize,
    pub total_speaker_count: usize,
    pub pair_count_2d: usize,
    pub triplet_count_3d: usize,
    pub rejected_coplanar_count: usize,
    pub rejected_triplets: Vec<RejectedTripletRecord>,
    pub virtual_audit: VirtualSpeakerAudit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapGainSolution {
    pub speaker_gains: BTreeMap<u32, f64>,
    pub active_speaker_ids: Vec<u32>,
    pub total_power_l2_sq: f64,
    pub used_virtual_speaker_fallback: bool,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MdapSpreadConfig {
    pub spread_deg: f64,
    pub ring_sample_count: usize,
    pub layer_count: usize,
    pub center_weight: f64,
}

impl MdapSpreadConfig {
    pub fn new(spread_deg: f64) -> Result<Self, VbapError> {
        let cfg = Self {
            spread_deg,
            ring_sample_count: 8,
            layer_count: 2,
            center_weight: 1.0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), VbapError> {
        if !self.spread_deg.is_finite() || !(0.0..=180.0).contains(&self.spread_deg) {
            return Err(VbapError::InvalidSpreadConfig {
                reason: format!("扩散角 {:.3}° 超出 [0°, 180°] 合法范围", self.spread_deg),
            });
        }
        if self.ring_sample_count < 3 {
            return Err(VbapError::InvalidSpreadConfig {
                reason: format!(
                    "每环多方向采样数 {} 过少，至少需要 3 个采样点",
                    self.ring_sample_count
                ),
            });
        }
        if self.layer_count == 0 {
            return Err(VbapError::InvalidSpreadConfig {
                reason: String::from("扩散采样层数不能为 0"),
            });
        }
        if !self.center_weight.is_finite() || self.center_weight < 0.0 {
            return Err(VbapError::InvalidSpreadConfig {
                reason: String::from("主方向中心权重必须为非负有限数值"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MdapPanResult {
    pub speaker_gains: BTreeMap<u32, f64>,
    pub virtual_source_count: usize,
    pub spread_deg: f64,
    pub active_physical_speaker_count: usize,
    pub total_power_l2_sq: f64,
    pub energy_deviation_db: f64,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VbapError {
    InsufficientSpeakers {
        dimension: VbapDimension,
        required: usize,
        actual: usize,
    },
    DuplicateSpeakerId {
        speaker_id: u32,
    },
    InvalidDirection {
        speaker_id: Option<u32>,
        reason: String,
    },
    DuplicateSpeakerDirection {
        first_id: u32,
        second_id: u32,
        angle_deg: f64,
    },
    DegenerateSpeakerSpan {
        first_id: u32,
        second_id: u32,
        span_deg: f64,
    },
    SingularTripletMatrix {
        speaker_ids: [u32; 3],
        determinant: f64,
    },
    NoValidTriangulation {
        reason: String,
    },
    DirectionOutsideCoverage {
        reason: String,
    },
    ZeroEnergyGainVector,
    InvalidSpreadConfig {
        reason: String,
    },
}

impl fmt::Display for VbapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InsufficientSpeakers {
                dimension,
                required,
                actual,
            } => {
                let dim_label = match dimension {
                    VbapDimension::TwoD => "二维平面",
                    VbapDimension::ThreeD => "三维球面",
                };
                write!(
                    f,
                    "{}扬声器阵列数量不足：至少需要 {} 只扬声器，当前仅有 {} 只",
                    dim_label, required, actual
                )
            }
            Self::DuplicateSpeakerId { speaker_id } => {
                write!(f, "扬声器编号重复：编号 {} 出现多次", speaker_id)
            }
            Self::InvalidDirection { speaker_id, reason } => match speaker_id {
                Some(id) => write!(f, "扬声器 {} 方向参数非法：{}", id, reason),
                None => write!(f, "目标方向参数非法：{}", reason),
            },
            Self::DuplicateSpeakerDirection {
                first_id,
                second_id,
                angle_deg,
            } => {
                write!(
                    f,
                    "扬声器 {} 与 {} 方向过于接近（夹角 {:.3}°），无法构成有效基向量",
                    first_id, second_id, angle_deg
                )
            }
            Self::DegenerateSpeakerSpan {
                first_id,
                second_id,
                span_deg,
            } => {
                write!(
                    f,
                    "二维扬声器对 ({}, {}) 夹角跨度 {:.3}° 达到或超过上限，存在覆盖缺口或共线奇异",
                    first_id, second_id, span_deg
                )
            }
            Self::SingularTripletMatrix {
                speaker_ids,
                determinant,
            } => {
                write!(
                    f,
                    "三维扬声器三元组 ({}, {}, {}) 矩阵奇异或共面（行列式 {:.6}）",
                    speaker_ids[0], speaker_ids[1], speaker_ids[2], determinant
                )
            }
            Self::NoValidTriangulation { reason } => {
                write!(f, "无法构建有效的扬声器三角剖分：{}", reason)
            }
            Self::DirectionOutsideCoverage { reason } => {
                write!(f, "目标声源方向超出扬声器阵列有效覆盖范围：{}", reason)
            }
            Self::ZeroEnergyGainVector => {
                write!(f, "增益向量总能量为零，无法执行等功率归一化")
            }
            Self::InvalidSpreadConfig { reason } => {
                write!(f, "多方向扩散（MDAP）参数配置非法：{}", reason)
            }
        }
    }
}

impl Error for VbapError {}

#[derive(Debug, Clone)]
pub struct VbapSpeakerArray {
    config: VbapConfig,
    speakers: BTreeMap<u32, SpeakerSpec>,
    pairs_2d: Vec<SpeakerPair2D>,
    triplets_3d: Vec<SpeakerTriplet3D>,
    report: TriangulationReport,
}

impl VbapSpeakerArray {
    pub fn build(
        physical_speakers: Vec<SpeakerSpec>,
        config: VbapConfig,
    ) -> Result<Self, VbapError> {
        let required = match config.dimension {
            VbapDimension::TwoD => {
                if config.allow_open_2d_arc {
                    2
                } else {
                    3
                }
            }
            VbapDimension::ThreeD => 3,
        };
        if physical_speakers.len() < required {
            return Err(VbapError::InsufficientSpeakers {
                dimension: config.dimension,
                required,
                actual: physical_speakers.len(),
            });
        }

        let mut speakers: BTreeMap<u32, SpeakerSpec> = BTreeMap::new();
        for spk in physical_speakers {
            if speakers.contains_key(&spk.id) {
                return Err(VbapError::DuplicateSpeakerId { speaker_id: spk.id });
            }
            if spk.role == SpeakerRole::Physical
                && (spk.id == VIRTUAL_ZENITH_ID || spk.id == VIRTUAL_NADIR_ID)
            {
                return Err(VbapError::DuplicateSpeakerId { speaker_id: spk.id });
            }
            speakers.insert(spk.id, spk);
        }

        let ordered_physical: Vec<SpeakerSpec> = speakers.values().cloned().collect();
        for i in 0..ordered_physical.len() {
            for j in (i + 1)..ordered_physical.len() {
                let angle_deg = match config.dimension {
                    VbapDimension::TwoD => {
                        let a = Vec2::from_azimuth_deg(ordered_physical[i].direction.azimuth_deg);
                        let b = Vec2::from_azimuth_deg(ordered_physical[j].direction.azimuth_deg);
                        a.dot(b).clamp(-1.0, 1.0).acos().to_degrees()
                    }
                    VbapDimension::ThreeD => ordered_physical[i]
                        .unit_vec
                        .angle_deg(ordered_physical[j].unit_vec),
                };
                if angle_deg < config.min_speaker_separation_deg {
                    return Err(VbapError::DuplicateSpeakerDirection {
                        first_id: ordered_physical[i].id,
                        second_id: ordered_physical[j].id,
                        angle_deg,
                    });
                }
            }
        }

        match config.dimension {
            VbapDimension::TwoD => Self::build_2d(speakers, config),
            VbapDimension::ThreeD => Self::build_3d(speakers, config),
        }
    }

    fn build_2d(
        speakers: BTreeMap<u32, SpeakerSpec>,
        config: VbapConfig,
    ) -> Result<Self, VbapError> {
        let mut sorted_list: Vec<SpeakerSpec> = speakers.values().cloned().collect();
        sorted_list.sort_by(|a, b| {
            a.direction
                .azimuth_deg
                .total_cmp(&b.direction.azimuth_deg)
                .then_with(|| a.id.cmp(&b.id))
        });

        let n = sorted_list.len();
        let mut pairs = Vec::new();
        for i in 0..n {
            let next = (i + 1) % n;
            let first = &sorted_list[i];
            let second = &sorted_list[next];
            let mut span_deg = second.direction.azimuth_deg - first.direction.azimuth_deg;
            if span_deg <= 0.0 {
                span_deg += 360.0;
            }
            if span_deg >= config.max_2d_pair_span_deg {
                if config.allow_open_2d_arc {
                    continue;
                }
                return Err(VbapError::DegenerateSpeakerSpan {
                    first_id: first.id,
                    second_id: second.id,
                    span_deg,
                });
            }
            let c0 = Vec2::from_azimuth_deg(first.direction.azimuth_deg);
            let c1 = Vec2::from_azimuth_deg(second.direction.azimuth_deg);
            let inv = match Mat2x2Inverse::invert_columns(c0, c1, config.min_determinant) {
                Some(m) => m,
                None => {
                    return Err(VbapError::DegenerateSpeakerSpan {
                        first_id: first.id,
                        second_id: second.id,
                        span_deg,
                    });
                }
            };
            pairs.push(SpeakerPair2D {
                speaker_ids: [first.id, second.id],
                azimuth_span_deg: span_deg,
                inverse_matrix: inv,
            });
        }

        if pairs.is_empty() {
            return Err(VbapError::NoValidTriangulation {
                reason: String::from("未能构建任何有效的二维扬声器对"),
            });
        }

        let virtual_audit = VirtualSpeakerAudit {
            added_virtual_zenith: false,
            added_virtual_nadir: false,
            max_physical_elevation_deg: 0.0,
            min_physical_elevation_deg: 0.0,
            hull_closed: !config.allow_open_2d_arc,
            diagnostics: vec![String::from("二维平面阵列无需顶面或底面虚扬声器补齐")],
        };

        let report = TriangulationReport {
            dimension: VbapDimension::TwoD,
            physical_speaker_count: speakers.len(),
            total_speaker_count: speakers.len(),
            pair_count_2d: pairs.len(),
            triplet_count_3d: 0,
            rejected_coplanar_count: 0,
            rejected_triplets: Vec::new(),
            virtual_audit,
        };

        Ok(Self {
            config,
            speakers,
            pairs_2d: pairs,
            triplets_3d: Vec::new(),
            report,
        })
    }

    fn build_3d(
        mut speakers: BTreeMap<u32, SpeakerSpec>,
        config: VbapConfig,
    ) -> Result<Self, VbapError> {
        let physical_count = speakers.len();
        let mut max_el = f64::NEG_INFINITY;
        let mut min_el = f64::INFINITY;
        for spk in speakers.values() {
            if spk.direction.elevation_deg > max_el {
                max_el = spk.direction.elevation_deg;
            }
            if spk.direction.elevation_deg < min_el {
                min_el = spk.direction.elevation_deg;
            }
        }

        let mut audit_diag = Vec::new();
        let mut added_zenith = false;
        let mut added_nadir = false;

        if max_el < config.zenith_cap_threshold_deg {
            if config.auto_add_virtual_zenith {
                let vz = SpeakerSpec::virtual_zenith();
                speakers.insert(vz.id, vz);
                added_zenith = true;
                audit_diag.push(format!(
                    "物理扬声器最高俯仰角为 {:.2}°，低于顶面阈值 {:.2}°，已自动补齐顶面虚扬声器",
                    max_el, config.zenith_cap_threshold_deg
                ));
            } else {
                audit_diag.push(format!(
                    "物理扬声器最高俯仰角为 {:.2}°，未启用顶面虚扬声器补齐，上半球极区可能存在覆盖缺口",
                    max_el
                ));
            }
        }

        if min_el > config.nadir_cap_threshold_deg {
            if config.auto_add_virtual_nadir {
                let vn = SpeakerSpec::virtual_nadir();
                speakers.insert(vn.id, vn);
                added_nadir = true;
                audit_diag.push(format!(
                    "物理扬声器最低俯仰角为 {:.2}°，高于底面阈值 {:.2}°，已自动补齐底面虚扬声器",
                    min_el, config.nadir_cap_threshold_deg
                ));
            } else {
                audit_diag.push(format!(
                    "物理扬声器最低俯仰角为 {:.2}°，未启用底面虚扬声器补齐，下半球极区可能存在覆盖缺口",
                    min_el
                ));
            }
        }

        let all_speakers: Vec<SpeakerSpec> = speakers.values().cloned().collect();
        let n = all_speakers.len();
        if n < 4 {
            return Err(VbapError::InsufficientSpeakers {
                dimension: VbapDimension::ThreeD,
                required: 4,
                actual: n,
            });
        }

        let mut rejected_triplets = Vec::new();
        let mut unique_hull_faces: BTreeSet<Vec<usize>> = BTreeSet::new();

        for i in 0..n {
            for j in (i + 1)..n {
                for k in (j + 1)..n {
                    let vi = all_speakers[i].unit_vec;
                    let vj = all_speakers[j].unit_vec;
                    let vk = all_speakers[k].unit_vec;
                    let vol = vi.dot(vj.cross(vk));
                    let raw_normal = vj.sub(vi).cross(vk.sub(vi));
                    let normal_norm = raw_normal.norm();

                    if vol.abs() < config.min_determinant || normal_norm < 1e-9 {
                        rejected_triplets.push(RejectedTripletRecord {
                            speaker_ids: [
                                all_speakers[i].id,
                                all_speakers[j].id,
                                all_speakers[k].id,
                            ],
                            determinant: vol,
                            reason: String::from(
                                "三元组共面或接近奇异，混合积行列式绝对值低于阈值，已剔除",
                            ),
                        });
                        continue;
                    }

                    let mut unit_n = raw_normal.scale(1.0 / normal_norm);
                    let mut plane_d = unit_n.dot(vi);
                    if plane_d.abs() < 1e-9 {
                        rejected_triplets.push(RejectedTripletRecord {
                            speaker_ids: [
                                all_speakers[i].id,
                                all_speakers[j].id,
                                all_speakers[k].id,
                            ],
                            determinant: vol,
                            reason: String::from(
                                "三元组所在平面穿过球心原点，无法形成外凸球面网格，已剔除",
                            ),
                        });
                        continue;
                    }
                    if plane_d < 0.0 {
                        unit_n = unit_n.scale(-1.0);
                        plane_d = -plane_d;
                    }

                    let mut is_hull_face = true;
                    let mut coplanar_indices = Vec::new();
                    for (m, spk) in all_speakers.iter().enumerate() {
                        let proj = unit_n.dot(spk.unit_vec);
                        if proj > plane_d + DEFAULT_PLANE_EPSILON {
                            is_hull_face = false;
                            break;
                        }
                        if (proj - plane_d).abs() <= DEFAULT_PLANE_EPSILON {
                            coplanar_indices.push(m);
                        }
                    }

                    if is_hull_face && coplanar_indices.len() >= 3 {
                        coplanar_indices.sort_unstable();
                        coplanar_indices.dedup();
                        unique_hull_faces.insert(coplanar_indices);
                    }
                }
            }
        }

        let mut triplets = Vec::new();
        for face in unique_hull_faces {
            let mut center = Vec3::new(0.0, 0.0, 0.0);
            for &idx in &face {
                center = center.add(all_speakers[idx].unit_vec);
            }
            center = center.scale(1.0 / face.len() as f64);

            let v0 = all_speakers[face[0]].unit_vec;
            let v1 = all_speakers[face[1]].unit_vec;
            let mut face_normal = Vec3::new(0.0, 0.0, 0.0);
            for &idx in face.iter().skip(2) {
                let candidate = v1.sub(v0).cross(all_speakers[idx].unit_vec.sub(v0));
                if candidate.norm() > 1e-9 {
                    face_normal = candidate;
                    break;
                }
            }
            let mut face_n = match face_normal.normalized() {
                Some(n_vec) => n_vec,
                None => continue,
            };
            if face_n.dot(center) < 0.0 {
                face_n = face_n.scale(-1.0);
            }

            let (u_axis, v_axis) = orthonormal_tangent_basis(face_n);
            let mut ordered: Vec<(f64, usize)> = face
                .iter()
                .map(|&idx| {
                    let rel = all_speakers[idx].unit_vec.sub(center);
                    let ang = rel.dot(v_axis).atan2(rel.dot(u_axis));
                    (ang, idx)
                })
                .collect();
            ordered.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

            let anchor = ordered[0].1;
            for t in 1..(ordered.len() - 1) {
                let mut ia = anchor;
                let mut ib = ordered[t].1;
                let mut ic = ordered[t + 1].1;
                let va = all_speakers[ia].unit_vec;
                let mut vb = all_speakers[ib].unit_vec;
                let mut vc = all_speakers[ic].unit_vec;
                let mut det = va.dot(vb.cross(vc));
                if det < 0.0 {
                    std::mem::swap(&mut ib, &mut ic);
                    std::mem::swap(&mut vb, &mut vc);
                    det = -det;
                }
                if det < config.min_determinant {
                    rejected_triplets.push(RejectedTripletRecord {
                        speaker_ids: [
                            all_speakers[ia].id,
                            all_speakers[ib].id,
                            all_speakers[ic].id,
                        ],
                        determinant: det,
                        reason: String::from("多边形扇形剖分子三元组行列式过小，已剔除"),
                    });
                    continue;
                }
                if let Some(inv) = Mat3x3Inverse::invert_columns(va, vb, vc, config.min_determinant)
                {
                    let contains_virtual = all_speakers[ia].role != SpeakerRole::Physical
                        || all_speakers[ib].role != SpeakerRole::Physical
                        || all_speakers[ic].role != SpeakerRole::Physical;
                    let tri_ids = [
                        all_speakers[ia].id,
                        all_speakers[ib].id,
                        all_speakers[ic].id,
                    ];
                    let _ = &mut ia;
                    triplets.push(SpeakerTriplet3D {
                        speaker_ids: tri_ids,
                        outward_normal: face_n,
                        inverse_matrix: inv,
                        contains_virtual_speaker: contains_virtual,
                    });
                }
            }
        }

        if triplets.is_empty() {
            return Err(VbapError::NoValidTriangulation {
                reason: String::from(
                    "全部候选三维扬声器三元组均共面或奇异，未能构建非退化球面三角剖分",
                ),
            });
        }

        let hull_closed = verify_spherical_hull_closure(&triplets);
        if hull_closed {
            audit_diag.push(String::from("三维球面凸包闭合校验通过，全方向无覆盖空洞"));
        } else {
            audit_diag.push(String::from(
                "三维球面凸包未完全闭合，部分方向可能缺少有效三元组覆盖",
            ));
        }

        let report = TriangulationReport {
            dimension: VbapDimension::ThreeD,
            physical_speaker_count: physical_count,
            total_speaker_count: speakers.len(),
            pair_count_2d: 0,
            triplet_count_3d: triplets.len(),
            rejected_coplanar_count: rejected_triplets.len(),
            rejected_triplets,
            virtual_audit: VirtualSpeakerAudit {
                added_virtual_zenith: added_zenith,
                added_virtual_nadir: added_nadir,
                max_physical_elevation_deg: max_el,
                min_physical_elevation_deg: min_el,
                hull_closed,
                diagnostics: audit_diag,
            },
        };

        Ok(Self {
            config,
            speakers,
            pairs_2d: Vec::new(),
            triplets_3d: triplets,
            report,
        })
    }

    pub fn config(&self) -> &VbapConfig {
        &self.config
    }

    pub fn speakers(&self) -> &BTreeMap<u32, SpeakerSpec> {
        &self.speakers
    }

    pub fn pairs_2d(&self) -> &[SpeakerPair2D] {
        &self.pairs_2d
    }

    pub fn triplets_3d(&self) -> &[SpeakerTriplet3D] {
        &self.triplets_3d
    }

    pub fn report(&self) -> &TriangulationReport {
        &self.report
    }

    pub fn solve_gains(
        &self,
        direction: SphericalDirection,
    ) -> Result<VbapGainSolution, VbapError> {
        match self.config.dimension {
            VbapDimension::TwoD => self.solve_gains_2d(direction),
            VbapDimension::ThreeD => self.solve_gains_3d(direction),
        }
    }

    fn solve_gains_2d(&self, direction: SphericalDirection) -> Result<VbapGainSolution, VbapError> {
        let p = Vec2::from_azimuth_deg(direction.azimuth_deg);
        let eps = self.config.gain_epsilon;
        let mut best: Option<(f64, [u32; 2], [f64; 2])> = None;

        for pair in &self.pairs_2d {
            let (g0, g1) = pair.inverse_matrix.mul_vec2(p);
            if g0 >= -eps && g1 >= -eps {
                let min_g = g0.min(g1);
                let replace = match &best {
                    None => true,
                    Some((best_min, _, _)) => min_g > *best_min,
                };
                if replace {
                    best = Some((min_g, pair.speaker_ids, [g0.max(0.0), g1.max(0.0)]));
                }
            }
        }

        let (_, ids, raw_gains) = match best {
            Some(found) => found,
            None => {
                return Err(VbapError::DirectionOutsideCoverage {
                    reason: format!(
                        "二维方位角 {:.2}° 未落入任何有效扬声器对夹角区间",
                        direction.azimuth_deg
                    ),
                });
            }
        };

        let mut gains = BTreeMap::new();
        for spk in self.speakers.values() {
            gains.insert(spk.id, 0.0);
        }
        gains.insert(ids[0], raw_gains[0]);
        gains.insert(ids[1], raw_gains[1]);

        normalize_equal_power_l2(&mut gains)?;
        let active_ids = collect_active_ids(&gains);
        let total_power = total_power_l2_sq(&gains);

        Ok(VbapGainSolution {
            speaker_gains: gains,
            active_speaker_ids: active_ids,
            total_power_l2_sq: total_power,
            used_virtual_speaker_fallback: false,
            diagnostics: vec![format!(
                "二维平移命中扬声器对 ({}, {})，已完成等功率归一化",
                ids[0], ids[1]
            )],
        })
    }

    fn solve_gains_3d(&self, direction: SphericalDirection) -> Result<VbapGainSolution, VbapError> {
        let p = direction.to_unit_vec3();
        let eps = self.config.gain_epsilon;
        let mut best: Option<(f64, [u32; 3], [f64; 3])> = None;

        for tri in &self.triplets_3d {
            let (g0, g1, g2) = tri.inverse_matrix.mul_vec3(p);
            if g0 >= -eps && g1 >= -eps && g2 >= -eps {
                let min_g = g0.min(g1).min(g2);
                let replace = match &best {
                    None => true,
                    Some((best_min, _, _)) => min_g > *best_min,
                };
                if replace {
                    best = Some((
                        min_g,
                        tri.speaker_ids,
                        [g0.max(0.0), g1.max(0.0), g2.max(0.0)],
                    ));
                }
            }
        }

        let (_, ids, raw_gains) = match best {
            Some(found) => found,
            None => {
                return Err(VbapError::DirectionOutsideCoverage {
                    reason: format!(
                        "三维方向（方位角 {:.2}°，俯仰角 {:.2}°）未落入任何有效扬声器三元组",
                        direction.azimuth_deg, direction.elevation_deg
                    ),
                });
            }
        };

        let mut gains = BTreeMap::new();
        for spk in self.speakers.values() {
            if self.config.virtual_gain_policy == VirtualSpeakerGainPolicy::KeepForDiagnostics
                || spk.role == SpeakerRole::Physical
            {
                gains.insert(spk.id, 0.0);
            }
        }

        let mut diagnostics = Vec::new();
        let mut used_virtual_fallback = false;

        match self.config.virtual_gain_policy {
            VirtualSpeakerGainPolicy::KeepForDiagnostics => {
                for idx in 0..3 {
                    gains.insert(ids[idx], raw_gains[idx]);
                }
                normalize_equal_power_l2(&mut gains)?;
                diagnostics.push(format!(
                    "三维平移命中三元组 ({}, {}, {})，按诊断模式保留虚扬声器增益",
                    ids[0], ids[1], ids[2]
                ));
            }
            VirtualSpeakerGainPolicy::DropAndRenormalize
            | VirtualSpeakerGainPolicy::RedistributeToActivePhysical => {
                let mut virtual_power_sq = 0.0;
                let mut active_physical = Vec::new();
                for idx in 0..3 {
                    let id = ids[idx];
                    let g = raw_gains[idx];
                    let is_physical = match self.speakers.get(&id) {
                        Some(s) => s.role == SpeakerRole::Physical,
                        None => false,
                    };
                    if is_physical {
                        gains.insert(id, g);
                        if g > 1e-12 {
                            active_physical.push(id);
                        }
                    } else if g > 1e-12 {
                        virtual_power_sq += g * g;
                        used_virtual_fallback = true;
                    }
                }

                if used_virtual_fallback
                    && self.config.virtual_gain_policy
                        == VirtualSpeakerGainPolicy::RedistributeToActivePhysical
                    && !active_physical.is_empty()
                {
                    let share = (virtual_power_sq / active_physical.len() as f64).sqrt();
                    for id in &active_physical {
                        if let Some(val) = gains.get_mut(id) {
                            *val = (*val * *val + share * share).sqrt();
                        }
                    }
                    diagnostics.push(String::from(
                        "命中含虚扬声器的三元组，已将虚扬声器能量按等功率原则重分配至同组物理扬声器",
                    ));
                }

                if total_power_l2_sq(&gains) <= 1e-18 {
                    let pole_ring = self.collect_pole_boundary_physical_speakers(p.z >= 0.0);
                    if pole_ring.is_empty() {
                        return Err(VbapError::ZeroEnergyGainVector);
                    }
                    for id in &pole_ring {
                        gains.insert(*id, 1.0);
                    }
                    used_virtual_fallback = true;
                    diagnostics.push(String::from(
                        "目标方向正对虚扬声器极点，已等功率均分至最近极环物理扬声器",
                    ));
                }

                normalize_equal_power_l2(&mut gains)?;
                if diagnostics.is_empty() {
                    diagnostics.push(format!(
                        "三维平移命中三元组 ({}, {}, {})，已完成物理扬声器等功率归一化",
                        ids[0], ids[1], ids[2]
                    ));
                }
            }
        }

        let active_ids = collect_active_ids(&gains);
        let total_power = total_power_l2_sq(&gains);

        Ok(VbapGainSolution {
            speaker_gains: gains,
            active_speaker_ids: active_ids,
            total_power_l2_sq: total_power,
            used_virtual_speaker_fallback: used_virtual_fallback,
            diagnostics,
        })
    }

    fn collect_pole_boundary_physical_speakers(&self, upper: bool) -> Vec<u32> {
        let mut target_el = if upper {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
        for spk in self.speakers.values() {
            if spk.role != SpeakerRole::Physical {
                continue;
            }
            if upper && spk.direction.elevation_deg > target_el {
                target_el = spk.direction.elevation_deg;
            }
            if !upper && spk.direction.elevation_deg < target_el {
                target_el = spk.direction.elevation_deg;
            }
        }
        let mut ring = Vec::new();
        for spk in self.speakers.values() {
            if spk.role == SpeakerRole::Physical
                && (spk.direction.elevation_deg - target_el).abs() <= 5.0
            {
                ring.push(spk.id);
            }
        }
        ring
    }

    pub fn solve_mdap_spread(
        &self,
        direction: SphericalDirection,
        spread: &MdapSpreadConfig,
    ) -> Result<MdapPanResult, VbapError> {
        spread.validate()?;

        if spread.spread_deg <= 1e-9 {
            let base = self.solve_gains(direction)?;
            let active_physical = self.count_active_physical(&base.speaker_gains);
            let dev_db = energy_deviation_db(&base.speaker_gains);
            return Ok(MdapPanResult {
                speaker_gains: base.speaker_gains,
                virtual_source_count: 1,
                spread_deg: 0.0,
                active_physical_speaker_count: active_physical,
                total_power_l2_sq: base.total_power_l2_sq,
                energy_deviation_db: dev_db,
                diagnostics: vec![String::from("扩散角为 0°，退化为标准单点矢量基幅值平移")],
            });
        }

        let sample_directions =
            build_mdap_sample_directions(self.config.dimension, direction, spread)?;
        let mut accum_gains: BTreeMap<u32, f64> = BTreeMap::new();
        for spk in self.speakers.values() {
            if self.config.virtual_gain_policy == VirtualSpeakerGainPolicy::KeepForDiagnostics
                || spk.role == SpeakerRole::Physical
            {
                accum_gains.insert(spk.id, 0.0);
            }
        }

        let mut valid_samples = 0usize;
        for (sample_dir, weight) in &sample_directions {
            if *weight <= 0.0 {
                continue;
            }
            if let Ok(sol) = self.solve_gains(*sample_dir) {
                valid_samples += 1;
                for (id, g) in sol.speaker_gains {
                    if let Some(slot) = accum_gains.get_mut(&id) {
                        *slot += g * *weight;
                    }
                }
            }
        }

        if valid_samples == 0 {
            return Err(VbapError::DirectionOutsideCoverage {
                reason: String::from("多方向扩散采样点全部落于有效扬声器覆盖区之外"),
            });
        }

        normalize_equal_power_l2(&mut accum_gains)?;
        let total_power = total_power_l2_sq(&accum_gains);
        let dev_db = energy_deviation_db(&accum_gains);
        let active_physical = self.count_active_physical(&accum_gains);

        let diag = vec![format!(
            "多方向扩散（MDAP）合成完成：扩散角 {:.2}°，有效虚拟采样点 {} 个，激活物理扬声器 {} 只，总能量 {:.6}",
            spread.spread_deg, valid_samples, active_physical, total_power
        )];

        Ok(MdapPanResult {
            speaker_gains: accum_gains,
            virtual_source_count: valid_samples,
            spread_deg: spread.spread_deg,
            active_physical_speaker_count: active_physical,
            total_power_l2_sq: total_power,
            energy_deviation_db: dev_db,
            diagnostics: diag,
        })
    }

    fn count_active_physical(&self, gains: &BTreeMap<u32, f64>) -> usize {
        let mut count = 0usize;
        for (id, g) in gains {
            if *g > 1e-6 {
                if let Some(spk) = self.speakers.get(id) {
                    if spk.role == SpeakerRole::Physical {
                        count += 1;
                    }
                }
            }
        }
        count
    }
}

pub fn normalize_equal_power_l2(gains: &mut BTreeMap<u32, f64>) -> Result<f64, VbapError> {
    let mut power_sq = 0.0;
    for val in gains.values_mut() {
        if !val.is_finite() || *val < 0.0 {
            *val = 0.0;
        }
        power_sq += *val * *val;
    }
    if power_sq <= 1e-18 {
        return Err(VbapError::ZeroEnergyGainVector);
    }
    let norm = power_sq.sqrt();
    let inv = 1.0 / norm;
    for val in gains.values_mut() {
        *val *= inv;
    }
    Ok(norm)
}

pub fn total_power_l2_sq(gains: &BTreeMap<u32, f64>) -> f64 {
    let mut sum = 0.0;
    for val in gains.values() {
        sum += val * val;
    }
    sum
}

pub fn energy_deviation_db(gains: &BTreeMap<u32, f64>) -> f64 {
    let power = total_power_l2_sq(gains);
    if power <= 1e-18 {
        return f64::NEG_INFINITY;
    }
    10.0 * power.log10()
}

pub fn build_mdap_sample_directions(
    dimension: VbapDimension,
    center: SphericalDirection,
    spread: &MdapSpreadConfig,
) -> Result<Vec<(SphericalDirection, f64)>, VbapError> {
    spread.validate()?;
    let mut samples = Vec::new();
    if spread.center_weight > 0.0 {
        samples.push((center, spread.center_weight));
    }

    let half_spread_deg = spread.spread_deg * 0.5;
    match dimension {
        VbapDimension::TwoD => {
            for layer in 1..=spread.layer_count {
                let frac = layer as f64 / spread.layer_count as f64;
                let offset = half_spread_deg * frac;
                let left = SphericalDirection::horizontal(center.azimuth_deg + offset)?;
                let right = SphericalDirection::horizontal(center.azimuth_deg - offset)?;
                samples.push((left, 1.0));
                samples.push((right, 1.0));
            }
        }
        VbapDimension::ThreeD => {
            let p = center.to_unit_vec3();
            let (u_axis, v_axis) = orthonormal_tangent_basis(p);
            for layer in 1..=spread.layer_count {
                let frac = layer as f64 / spread.layer_count as f64;
                let radius_rad = (half_spread_deg * frac).to_radians();
                let cos_r = radius_rad.cos();
                let sin_r = radius_rad.sin();
                for m in 0..spread.ring_sample_count {
                    let phi = (2.0 * PI * m as f64) / spread.ring_sample_count as f64;
                    let tangent = u_axis.scale(phi.cos()).add(v_axis.scale(phi.sin()));
                    let dir_vec = p.scale(cos_r).add(tangent.scale(sin_r));
                    let dir = SphericalDirection::from_unit_vec3(dir_vec)?;
                    samples.push((dir, 1.0));
                }
            }
        }
    }

    Ok(samples)
}

fn collect_active_ids(gains: &BTreeMap<u32, f64>) -> Vec<u32> {
    let mut ids = Vec::new();
    for (id, g) in gains {
        if *g > 1e-6 {
            ids.push(*id);
        }
    }
    ids
}

fn orthonormal_tangent_basis(unit_dir: Vec3) -> (Vec3, Vec3) {
    let reference = if unit_dir.z.abs() < 0.9 {
        Vec3::new(0.0, 0.0, 1.0)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let u = match reference.cross(unit_dir).normalized() {
        Some(vec) => vec,
        None => Vec3::new(1.0, 0.0, 0.0),
    };
    let v = match unit_dir.cross(u).normalized() {
        Some(vec) => vec,
        None => Vec3::new(0.0, 1.0, 0.0),
    };
    (u, v)
}

fn verify_spherical_hull_closure(triplets: &[SpeakerTriplet3D]) -> bool {
    let mut directed_edges: BTreeSet<(u32, u32)> = BTreeSet::new();
    for tri in triplets {
        let [a, b, c] = tri.speaker_ids;
        directed_edges.insert((a, b));
        directed_edges.insert((b, c));
        directed_edges.insert((c, a));
    }
    if directed_edges.is_empty() {
        return false;
    }
    for &(u, v) in &directed_edges {
        if !directed_edges.contains(&(v, u)) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests;
