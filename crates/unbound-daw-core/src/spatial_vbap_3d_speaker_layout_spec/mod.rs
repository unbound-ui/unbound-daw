use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const DENORMAL_FLUSH_THRESHOLD: f64 = 1.0e-20;
const DEFAULT_MIN_DETERMINANT: f64 = 1.0e-3;
const DEFAULT_MAX_CONDITION_NUMBER: f64 = 40.0;
const DEFAULT_HULL_EPSILON: f64 = 1.0e-6;
const DEFAULT_NON_NEGATIVE_EPSILON: f64 = 1.0e-7;
const DEFAULT_COINCIDENT_ANGLE_DEG: f64 = 1.0;
const MIN_SPEAKER_DISTANCE_M: f64 = 0.25;
const MAX_SPEAKER_DISTANCE_M: f64 = 100.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const VIRTUAL_ZENITH_ID: u16 = 65_001;
const VIRTUAL_NADIR_ID: u16 = 65_002;

#[derive(Debug, Clone, PartialEq)]
pub enum Vbap3dLayoutError {
    NonFiniteInput {
        field: &'static str,
    },
    OutOfRangeValue {
        field: &'static str,
        min: f64,
        max: f64,
        actual: f64,
    },
    InsufficientActiveSpeakers {
        count: usize,
        min_required: usize,
    },
    DuplicateSpeakerId {
        speaker_id: u16,
    },
    EmptySpeakerLabel {
        speaker_id: u16,
    },
    CoincidentSpeakerDirections {
        first_id: u16,
        second_id: u16,
        angle_deg: f64,
    },
    ZeroLengthVector {
        field: &'static str,
    },
    NoValidConvexTriplets {
        active_speaker_count: usize,
    },
    IllConditionedTriplet {
        speakers: [u16; 3],
        determinant: f64,
        condition_number: f64,
    },
}

impl Vbap3dLayoutError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteInput { field } => {
                format!("参数「{field}」包含非法非有限数值（NaN 或无穷大）")
            }
            Self::OutOfRangeValue {
                field,
                min,
                max,
                actual,
            } => {
                format!("参数「{field}」超出允许范围 [{min:.4}, {max:.4}]，当前值为 {actual:.4}")
            }
            Self::InsufficientActiveSpeakers {
                count,
                min_required,
            } => {
                format!(
                    "有效扬声器数量不足：当前仅 {count} 只，三维 VBAP 至少需要 {min_required} 只"
                )
            }
            Self::DuplicateSpeakerId { speaker_id } => {
                format!("检测到重复的扬声器编号：{speaker_id}")
            }
            Self::EmptySpeakerLabel { speaker_id } => {
                format!("扬声器编号 {speaker_id} 的名称标签为空")
            }
            Self::CoincidentSpeakerDirections {
                first_id,
                second_id,
                angle_deg,
            } => {
                format!(
                    "扬声器 {first_id} 与 {second_id} 空间方位过于接近（夹角 {angle_deg:.3} 度），无法构建稳定三角剖分"
                )
            }
            Self::ZeroLengthVector { field } => {
                format!("向量「{field}」模长为零，无法归一化为单位方向向量")
            }
            Self::NoValidConvexTriplets {
                active_speaker_count,
            } => {
                format!(
                    "无法在 {active_speaker_count} 只有效扬声器上构造任何非退化的三维凸包三元组（可能全部共面或矩阵病态）"
                )
            }
            Self::IllConditionedTriplet {
                speakers,
                determinant,
                condition_number,
            } => {
                format!(
                    "扬声器三元组 [{}, {}, {}] 矩阵病态（行列式 {:.6}，条件数 {:.2}）",
                    speakers[0], speakers[1], speakers[2], determinant, condition_number
                )
            }
        }
    }
}

impl fmt::Display for Vbap3dLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl Error for Vbap3dLayoutError {}

fn flush_zero(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLUSH_THRESHOLD || value == 0.0 {
        0.0
    } else {
        value
    }
}

fn ensure_finite(value: f64, field: &'static str) -> Result<f64, Vbap3dLayoutError> {
    if !value.is_finite() {
        return Err(Vbap3dLayoutError::NonFiniteInput { field });
    }
    Ok(flush_zero(value))
}

fn ensure_range(
    value: f64,
    min: f64,
    max: f64,
    field: &'static str,
) -> Result<f64, Vbap3dLayoutError> {
    let clean = ensure_finite(value, field)?;
    if clean < min || clean > max {
        return Err(Vbap3dLayoutError::OutOfRangeValue {
            field,
            min,
            max,
            actual: clean,
        });
    }
    Ok(clean)
}

fn normalize_azimuth_deg(azimuth_deg: f64) -> f64 {
    let mut wrapped = (azimuth_deg + 180.0).rem_euclid(360.0) - 180.0;
    if (wrapped + 180.0).abs() < 1.0e-12 {
        wrapped = 180.0;
    }
    flush_zero(wrapped)
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let clean = flush_zero(value);
    let quantized = (clean * 1_000_000.0).round() as i64;
    fnv1a_update_bytes(hash, &quantized.to_le_bytes());
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitVec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl UnitVec3 {
    pub fn from_raw(x: f64, y: f64, z: f64) -> Result<Self, Vbap3dLayoutError> {
        let cx = ensure_finite(x, "向量分量 X")?;
        let cy = ensure_finite(y, "向量分量 Y")?;
        let cz = ensure_finite(z, "向量分量 Z")?;
        let norm_sq = cx * cx + cy * cy + cz * cz;
        if norm_sq <= 1.0e-24 {
            return Err(Vbap3dLayoutError::ZeroLengthVector {
                field: "三维方向向量",
            });
        }
        let inv_norm = norm_sq.sqrt().recip();
        Ok(Self {
            x: flush_zero(cx * inv_norm),
            y: flush_zero(cy * inv_norm),
            z: flush_zero(cz * inv_norm),
        })
    }

    pub fn dot(self, other: Self) -> f64 {
        flush_zero(self.x * other.x + self.y * other.y + self.z * other.z)
    }

    pub fn cross(self, other: Self) -> [f64; 3] {
        [
            flush_zero(self.y * other.z - self.z * other.y),
            flush_zero(self.z * other.x - self.x * other.z),
            flush_zero(self.x * other.y - self.y * other.x),
        ]
    }

    pub fn angle_rad(self, other: Self) -> f64 {
        self.dot(other).clamp(-1.0, 1.0).acos()
    }

    pub fn angle_deg(self, other: Self) -> f64 {
        flush_zero(self.angle_rad(other).to_degrees())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalSpeakerCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

impl SphericalSpeakerCoord {
    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        distance_m: f64,
    ) -> Result<Self, Vbap3dLayoutError> {
        let az = ensure_finite(azimuth_deg, "方位角")?;
        let el = ensure_range(elevation_deg, -90.0, 90.0, "仰角")?;
        let dist = ensure_range(
            distance_m,
            MIN_SPEAKER_DISTANCE_M,
            MAX_SPEAKER_DISTANCE_M,
            "扬声器距离",
        )?;
        Ok(Self {
            azimuth_deg: normalize_azimuth_deg(az),
            elevation_deg: el,
            distance_m: dist,
        })
    }

    pub fn to_unit_vector(self) -> UnitVec3 {
        let az_rad = self.azimuth_deg.to_radians();
        let el_rad = self.elevation_deg.to_radians();
        let cos_el = el_rad.cos();
        let x = cos_el * az_rad.sin();
        let y = cos_el * az_rad.cos();
        let z = el_rad.sin();
        let norm = (x * x + y * y + z * z).sqrt();
        if norm <= 1.0e-18 {
            return UnitVec3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            };
        }
        UnitVec3 {
            x: flush_zero(x / norm),
            y: flush_zero(y / norm),
            z: flush_zero(z / norm),
        }
    }

    pub fn from_unit_vector(
        direction: UnitVec3,
        distance_m: f64,
    ) -> Result<Self, Vbap3dLayoutError> {
        let dist = ensure_range(
            distance_m,
            MIN_SPEAKER_DISTANCE_M,
            MAX_SPEAKER_DISTANCE_M,
            "扬声器距离",
        )?;
        let el_deg = flush_zero(direction.z.clamp(-1.0, 1.0).asin().to_degrees());
        let az_deg = if (direction.x * direction.x + direction.y * direction.y) < 1.0e-18 {
            0.0
        } else {
            normalize_azimuth_deg(direction.x.atan2(direction.y).to_degrees())
        };
        Ok(Self {
            azimuth_deg: az_deg,
            elevation_deg: el_deg,
            distance_m: dist,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerChannelRole {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftSideSurround,
    RightSideSurround,
    LeftRearSurround,
    RightRearSurround,
    LeftWide,
    RightWide,
    LeftTopFront,
    RightTopFront,
    LeftTopMiddle,
    RightTopMiddle,
    LeftTopRear,
    RightTopRear,
    TopZenith,
    VirtualAnchor,
    Custom,
}

impl SpeakerChannelRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "前置左",
            Self::Right => "前置右",
            Self::Center => "中置",
            Self::Lfe => "低频效果",
            Self::LeftSurround => "左环绕",
            Self::RightSurround => "右环绕",
            Self::LeftSideSurround => "左侧环绕",
            Self::RightSideSurround => "右侧环绕",
            Self::LeftRearSurround => "左后环绕",
            Self::RightRearSurround => "右后环绕",
            Self::LeftWide => "左宽声道",
            Self::RightWide => "右宽声道",
            Self::LeftTopFront => "前顶左",
            Self::RightTopFront => "前顶右",
            Self::LeftTopMiddle => "中顶左",
            Self::RightTopMiddle => "中顶右",
            Self::LeftTopRear => "后顶左",
            Self::RightTopRear => "后顶右",
            Self::TopZenith => "天顶中心",
            Self::VirtualAnchor => "虚拟球面锚点",
            Self::Custom => "自定义扬声器",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerDescriptor {
    pub id: u16,
    pub label: String,
    pub role: SpeakerChannelRole,
    pub coord: SphericalSpeakerCoord,
    pub direction: UnitVec3,
    pub is_lfe: bool,
    pub is_virtual_anchor: bool,
}

impl SpeakerDescriptor {
    pub fn new(
        id: u16,
        label: impl Into<String>,
        role: SpeakerChannelRole,
        coord: SphericalSpeakerCoord,
        is_lfe: bool,
        is_virtual_anchor: bool,
    ) -> Result<Self, Vbap3dLayoutError> {
        let label_text = label.into();
        if label_text.trim().is_empty() {
            return Err(Vbap3dLayoutError::EmptySpeakerLabel { speaker_id: id });
        }
        Ok(Self {
            id,
            label: label_text,
            role,
            coord,
            direction: coord.to_unit_vector(),
            is_lfe,
            is_virtual_anchor,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerLayoutPreset {
    Surround51,
    Atmos714,
    Atmos916,
    Dome,
}

impl SpeakerLayoutPreset {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Surround51 => "5.1 环绕声阵列",
            Self::Atmos714 => "7.1.4 全景声阵列",
            Self::Atmos916 => "9.1.6 全景声阵列",
            Self::Dome => "三维半球穹顶阵列",
        }
    }

    pub fn build_speakers(
        self,
        reference_distance_m: f64,
        include_virtual_anchors: bool,
    ) -> Result<Vec<SpeakerDescriptor>, Vbap3dLayoutError> {
        let dist = ensure_range(
            reference_distance_m,
            MIN_SPEAKER_DISTANCE_M,
            MAX_SPEAKER_DISTANCE_M,
            "阵列参考半径",
        )?;
        let mut specs: Vec<(u16, SpeakerChannelRole, f64, f64, bool, bool)> = match self {
            Self::Surround51 => vec![
                (1, SpeakerChannelRole::Left, -30.0, 0.0, false, false),
                (2, SpeakerChannelRole::Right, 30.0, 0.0, false, false),
                (3, SpeakerChannelRole::Center, 0.0, 0.0, false, false),
                (4, SpeakerChannelRole::Lfe, 0.0, 0.0, true, false),
                (
                    5,
                    SpeakerChannelRole::LeftSurround,
                    -110.0,
                    0.0,
                    false,
                    false,
                ),
                (
                    6,
                    SpeakerChannelRole::RightSurround,
                    110.0,
                    0.0,
                    false,
                    false,
                ),
            ],
            Self::Atmos714 => vec![
                (1, SpeakerChannelRole::Left, -30.0, 0.0, false, false),
                (2, SpeakerChannelRole::Right, 30.0, 0.0, false, false),
                (3, SpeakerChannelRole::Center, 0.0, 0.0, false, false),
                (4, SpeakerChannelRole::Lfe, 0.0, 0.0, true, false),
                (
                    5,
                    SpeakerChannelRole::LeftSideSurround,
                    -90.0,
                    0.0,
                    false,
                    false,
                ),
                (
                    6,
                    SpeakerChannelRole::RightSideSurround,
                    90.0,
                    0.0,
                    false,
                    false,
                ),
                (
                    7,
                    SpeakerChannelRole::LeftRearSurround,
                    -135.0,
                    0.0,
                    false,
                    false,
                ),
                (
                    8,
                    SpeakerChannelRole::RightRearSurround,
                    135.0,
                    0.0,
                    false,
                    false,
                ),
                (
                    9,
                    SpeakerChannelRole::LeftTopFront,
                    -45.0,
                    45.0,
                    false,
                    false,
                ),
                (
                    10,
                    SpeakerChannelRole::RightTopFront,
                    45.0,
                    45.0,
                    false,
                    false,
                ),
                (
                    11,
                    SpeakerChannelRole::LeftTopRear,
                    -135.0,
                    45.0,
                    false,
                    false,
                ),
                (
                    12,
                    SpeakerChannelRole::RightTopRear,
                    135.0,
                    45.0,
                    false,
                    false,
                ),
            ],
            Self::Atmos916 => vec![
                (1, SpeakerChannelRole::Left, -30.0, 0.0, false, false),
                (2, SpeakerChannelRole::Right, 30.0, 0.0, false, false),
                (3, SpeakerChannelRole::Center, 0.0, 0.0, false, false),
                (4, SpeakerChannelRole::Lfe, 0.0, 0.0, true, false),
                (5, SpeakerChannelRole::LeftWide, -60.0, 0.0, false, false),
                (6, SpeakerChannelRole::RightWide, 60.0, 0.0, false, false),
                (
                    7,
                    SpeakerChannelRole::LeftSideSurround,
                    -90.0,
                    0.0,
                    false,
                    false,
                ),
                (
                    8,
                    SpeakerChannelRole::RightSideSurround,
                    90.0,
                    0.0,
                    false,
                    false,
                ),
                (
                    9,
                    SpeakerChannelRole::LeftRearSurround,
                    -135.0,
                    0.0,
                    false,
                    false,
                ),
                (
                    10,
                    SpeakerChannelRole::RightRearSurround,
                    135.0,
                    0.0,
                    false,
                    false,
                ),
                (
                    11,
                    SpeakerChannelRole::LeftTopFront,
                    -45.0,
                    45.0,
                    false,
                    false,
                ),
                (
                    12,
                    SpeakerChannelRole::RightTopFront,
                    45.0,
                    45.0,
                    false,
                    false,
                ),
                (
                    13,
                    SpeakerChannelRole::LeftTopMiddle,
                    -90.0,
                    45.0,
                    false,
                    false,
                ),
                (
                    14,
                    SpeakerChannelRole::RightTopMiddle,
                    90.0,
                    45.0,
                    false,
                    false,
                ),
                (
                    15,
                    SpeakerChannelRole::LeftTopRear,
                    -135.0,
                    45.0,
                    false,
                    false,
                ),
                (
                    16,
                    SpeakerChannelRole::RightTopRear,
                    135.0,
                    45.0,
                    false,
                    false,
                ),
            ],
            Self::Dome => vec![
                (1, SpeakerChannelRole::Center, 0.0, 0.0, false, false),
                (2, SpeakerChannelRole::Right, 45.0, 0.0, false, false),
                (
                    3,
                    SpeakerChannelRole::RightSideSurround,
                    90.0,
                    0.0,
                    false,
                    false,
                ),
                (
                    4,
                    SpeakerChannelRole::RightRearSurround,
                    135.0,
                    0.0,
                    false,
                    false,
                ),
                (5, SpeakerChannelRole::Custom, 180.0, 0.0, false, false),
                (
                    6,
                    SpeakerChannelRole::LeftRearSurround,
                    -135.0,
                    0.0,
                    false,
                    false,
                ),
                (
                    7,
                    SpeakerChannelRole::LeftSideSurround,
                    -90.0,
                    0.0,
                    false,
                    false,
                ),
                (8, SpeakerChannelRole::Left, -45.0, 0.0, false, false),
                (
                    9,
                    SpeakerChannelRole::RightTopFront,
                    45.0,
                    45.0,
                    false,
                    false,
                ),
                (
                    10,
                    SpeakerChannelRole::RightTopRear,
                    135.0,
                    45.0,
                    false,
                    false,
                ),
                (
                    11,
                    SpeakerChannelRole::LeftTopRear,
                    -135.0,
                    45.0,
                    false,
                    false,
                ),
                (
                    12,
                    SpeakerChannelRole::LeftTopFront,
                    -45.0,
                    45.0,
                    false,
                    false,
                ),
                (13, SpeakerChannelRole::TopZenith, 0.0, 90.0, false, false),
            ],
        };

        if include_virtual_anchors {
            match self {
                Self::Surround51 => {
                    specs.push((
                        VIRTUAL_ZENITH_ID,
                        SpeakerChannelRole::VirtualAnchor,
                        0.0,
                        90.0,
                        false,
                        true,
                    ));
                    specs.push((
                        VIRTUAL_NADIR_ID,
                        SpeakerChannelRole::VirtualAnchor,
                        0.0,
                        -90.0,
                        false,
                        true,
                    ));
                }
                Self::Atmos714 | Self::Atmos916 | Self::Dome => {
                    specs.push((
                        VIRTUAL_NADIR_ID,
                        SpeakerChannelRole::VirtualAnchor,
                        0.0,
                        -90.0,
                        false,
                        true,
                    ));
                }
            }
        }

        let mut speakers = Vec::with_capacity(specs.len());
        for (id, role, az, el, is_lfe, is_virtual) in specs {
            let coord = SphericalSpeakerCoord::new(az, el, dist)?;
            let label = if is_virtual {
                if el >= 0.0 {
                    String::from("虚拟天顶锚点")
                } else {
                    String::from("虚拟地底锚点")
                }
            } else {
                String::from(role.label_zh())
            };
            speakers.push(SpeakerDescriptor::new(
                id, label, role, coord, is_lfe, is_virtual,
            )?);
        }
        Ok(speakers)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VirtualAnchorPolicy {
    DiscardAndRenormalize,
    RedistributeToRealNeighbors,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizationLaw {
    EqualPowerL2,
    EqualAmplitudeL1,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriangulationConfig {
    pub min_determinant: f64,
    pub max_condition_number: f64,
    pub hull_epsilon: f64,
    pub non_negative_epsilon: f64,
    pub coincident_angle_deg: f64,
    pub virtual_anchor_policy: VirtualAnchorPolicy,
}

impl Default for TriangulationConfig {
    fn default() -> Self {
        Self {
            min_determinant: DEFAULT_MIN_DETERMINANT,
            max_condition_number: DEFAULT_MAX_CONDITION_NUMBER,
            hull_epsilon: DEFAULT_HULL_EPSILON,
            non_negative_epsilon: DEFAULT_NON_NEGATIVE_EPSILON,
            coincident_angle_deg: DEFAULT_COINCIDENT_ANGLE_DEG,
            virtual_anchor_policy: VirtualAnchorPolicy::RedistributeToRealNeighbors,
        }
    }
}

impl TriangulationConfig {
    pub fn validate(&self) -> Result<(), Vbap3dLayoutError> {
        let _ = ensure_range(self.min_determinant, 1.0e-9, 0.5, "最小行列式阈值")?;
        let _ = ensure_range(self.max_condition_number, 1.0, 1.0e6, "最大条件数上限")?;
        let _ = ensure_range(self.hull_epsilon, 1.0e-12, 1.0e-2, "凸包平面容差")?;
        let _ = ensure_range(self.non_negative_epsilon, 1.0e-12, 1.0e-2, "非负增益容差")?;
        let _ = ensure_range(self.coincident_angle_deg, 0.01, 30.0, "最小扬声器夹角阈值")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Mat3 {
    rows: [[f64; 3]; 3],
}

impl Mat3 {
    fn from_columns(c0: UnitVec3, c1: UnitVec3, c2: UnitVec3) -> Self {
        Self {
            rows: [[c0.x, c1.x, c2.x], [c0.y, c1.y, c2.y], [c0.z, c1.z, c2.z]],
        }
    }

    fn determinant(&self) -> f64 {
        let a = self.rows;
        let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
            - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
        flush_zero(det)
    }

    fn frobenius_norm(&self) -> f64 {
        let mut sum = 0.0;
        for row in self.rows {
            for val in row {
                sum += val * val;
            }
        }
        sum.sqrt()
    }

    fn invert(&self) -> Option<(Self, f64, f64)> {
        let det = self.determinant();
        if det.abs() <= 1.0e-15 {
            return None;
        }
        let inv_det = det.recip();
        let a = self.rows;
        let inv_rows = [
            [
                flush_zero((a[1][1] * a[2][2] - a[1][2] * a[2][1]) * inv_det),
                flush_zero((a[0][2] * a[2][1] - a[0][1] * a[2][2]) * inv_det),
                flush_zero((a[0][1] * a[1][2] - a[0][2] * a[1][1]) * inv_det),
            ],
            [
                flush_zero((a[1][2] * a[2][0] - a[1][0] * a[2][2]) * inv_det),
                flush_zero((a[0][0] * a[2][2] - a[0][2] * a[2][0]) * inv_det),
                flush_zero((a[0][2] * a[1][0] - a[0][0] * a[1][2]) * inv_det),
            ],
            [
                flush_zero((a[1][0] * a[2][1] - a[1][1] * a[2][0]) * inv_det),
                flush_zero((a[0][1] * a[2][0] - a[0][0] * a[2][1]) * inv_det),
                flush_zero((a[0][0] * a[1][1] - a[0][1] * a[1][0]) * inv_det),
            ],
        ];
        let inv = Self { rows: inv_rows };
        let cond = flush_zero(self.frobenius_norm() * inv.frobenius_norm());
        Some((inv, det, cond))
    }

    fn mul_vec(&self, v: UnitVec3) -> [f64; 3] {
        [
            flush_zero(self.rows[0][0] * v.x + self.rows[0][1] * v.y + self.rows[0][2] * v.z),
            flush_zero(self.rows[1][0] * v.x + self.rows[1][1] * v.y + self.rows[1][2] * v.z),
            flush_zero(self.rows[2][0] * v.x + self.rows[2][1] * v.y + self.rows[2][2] * v.z),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VbapTriplet {
    pub speaker_ids: [u16; 3],
    pub determinant: f64,
    pub condition_number: f64,
    pub outward_normal: UnitVec3,
    pub inverse_basis: [[f64; 3]; 3],
    pub contains_virtual_anchor: bool,
}

impl VbapTriplet {
    pub fn solve_raw_gains(&self, direction: UnitVec3) -> [f64; 3] {
        let inv = Mat3 {
            rows: self.inverse_basis,
        };
        inv.mul_vec(direction)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanningFallbackKind {
    ExactTriplet,
    NearestTripletFallback,
    NearestSpeakerFallback,
}

impl PanningFallbackKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExactTriplet => "精确凸包三元组求解",
            Self::NearestTripletFallback => "最近三元组边界回退",
            Self::NearestSpeakerFallback => "最近扬声器安全回退",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VirtualSourceSpec {
    pub coord: SphericalSpeakerCoord,
    pub spread: f64,
    pub divergence: f64,
    pub gain_linear: f64,
    pub reference_distance_m: f64,
    pub rolloff_factor: f64,
}

impl VirtualSourceSpec {
    pub fn new(
        coord: SphericalSpeakerCoord,
        spread: f64,
        divergence: f64,
        gain_linear: f64,
        reference_distance_m: f64,
        rolloff_factor: f64,
    ) -> Result<Self, Vbap3dLayoutError> {
        let clean_spread = ensure_range(spread, 0.0, 1.0, "声源扩散度")?;
        let clean_div = ensure_range(divergence, 0.0, 1.0, "声源散度")?;
        let clean_gain = ensure_range(gain_linear, 0.0, 4.0, "声源线性增益")?;
        let clean_ref = ensure_range(
            reference_distance_m,
            MIN_SPEAKER_DISTANCE_M,
            MAX_SPEAKER_DISTANCE_M,
            "参考衰减距离",
        )?;
        let clean_rolloff = ensure_range(rolloff_factor, 0.0, 4.0, "距离滚降系数")?;
        Ok(Self {
            coord,
            spread: clean_spread,
            divergence: clean_div,
            gain_linear: clean_gain,
            reference_distance_m: clean_ref,
            rolloff_factor: clean_rolloff,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirAbsorptionConfig {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub pressure_kpa: f64,
}

impl Default for AirAbsorptionConfig {
    fn default() -> Self {
        Self {
            temperature_c: 20.0,
            relative_humidity_pct: 50.0,
            pressure_kpa: 101.325,
        }
    }
}

impl AirAbsorptionConfig {
    pub fn validate(&self) -> Result<(), Vbap3dLayoutError> {
        let _ = ensure_range(self.temperature_c, -40.0, 60.0, "环境温度")?;
        let _ = ensure_range(self.relative_humidity_pct, 5.0, 100.0, "相对湿度")?;
        let _ = ensure_range(self.pressure_kpa, 50.0, 120.0, "大气压强")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirAbsorptionEstimate {
    pub distance_m: f64,
    pub attenuation_db_1khz: f64,
    pub attenuation_db_4khz: f64,
    pub attenuation_db_8khz: f64,
    pub attenuation_db_16khz: f64,
    pub equivalent_lpf_cutoff_hz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceAttenuationResult {
    pub distance_m: f64,
    pub reference_distance_m: f64,
    pub linear_gain: f64,
    pub attenuation_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapPanResult {
    pub speaker_gains: BTreeMap<u16, f64>,
    pub active_triplet: Option<[u16; 3]>,
    pub fallback_kind: PanningFallbackKind,
    pub normalization_law: NormalizationLaw,
    pub total_power: f64,
    pub total_amplitude: f64,
    pub distance_attenuation: DistanceAttenuationResult,
    pub air_absorption: AirAbsorptionEstimate,
    pub state_fingerprint: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "信息",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VbapDiagnosticEntry {
    pub severity: DiagnosticSeverity,
    pub code: &'static str,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapTopologySnapshot {
    pub layout_name_zh: String,
    pub total_speaker_count: usize,
    pub active_real_speaker_count: usize,
    pub virtual_anchor_count: usize,
    pub lfe_channel_count: usize,
    pub valid_triplet_count: usize,
    pub rejected_degenerate_count: usize,
    pub rejected_ill_conditioned_count: usize,
    pub min_determinant: f64,
    pub max_determinant: f64,
    pub max_condition_number: f64,
    pub spherical_coverage_ratio: f64,
    pub state_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapDiagnosticReport {
    pub snapshot: VbapTopologySnapshot,
    pub entries: Vec<VbapDiagnosticEntry>,
    pub is_healthy: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vbap3dSpeakerLayout {
    layout_name_zh: String,
    speakers: BTreeMap<u16, SpeakerDescriptor>,
    triplets: Vec<VbapTriplet>,
    config: TriangulationConfig,
    rejected_degenerate_count: usize,
    rejected_ill_conditioned_count: usize,
}

impl Vbap3dSpeakerLayout {
    pub fn from_preset(
        preset: SpeakerLayoutPreset,
        reference_distance_m: f64,
        include_virtual_anchors: bool,
        config: TriangulationConfig,
    ) -> Result<Self, Vbap3dLayoutError> {
        let speakers = preset.build_speakers(reference_distance_m, include_virtual_anchors)?;
        Self::from_speakers(preset.name_zh(), speakers, config)
    }

    pub fn from_speakers(
        layout_name_zh: impl Into<String>,
        speaker_list: Vec<SpeakerDescriptor>,
        config: TriangulationConfig,
    ) -> Result<Self, Vbap3dLayoutError> {
        config.validate()?;
        let mut speakers = BTreeMap::new();
        for spk in speaker_list {
            if speakers.contains_key(&spk.id) {
                return Err(Vbap3dLayoutError::DuplicateSpeakerId { speaker_id: spk.id });
            }
            speakers.insert(spk.id, spk);
        }

        let active: Vec<&SpeakerDescriptor> = speakers.values().filter(|s| !s.is_lfe).collect();
        if active.len() < 3 {
            return Err(Vbap3dLayoutError::InsufficientActiveSpeakers {
                count: active.len(),
                min_required: 3,
            });
        }

        for i in 0..active.len() {
            for j in (i + 1)..active.len() {
                let angle_deg = active[i].direction.angle_deg(active[j].direction);
                if angle_deg < config.coincident_angle_deg {
                    return Err(Vbap3dLayoutError::CoincidentSpeakerDirections {
                        first_id: active[i].id,
                        second_id: active[j].id,
                        angle_deg,
                    });
                }
            }
        }

        let (triplets, rejected_degenerate_count, rejected_ill_conditioned_count) =
            build_convex_hull_triplets(&active, config);

        if triplets.is_empty() {
            return Err(Vbap3dLayoutError::NoValidConvexTriplets {
                active_speaker_count: active.len(),
            });
        }

        Ok(Self {
            layout_name_zh: layout_name_zh.into(),
            speakers,
            triplets,
            config,
            rejected_degenerate_count,
            rejected_ill_conditioned_count,
        })
    }

    pub fn layout_name_zh(&self) -> &str {
        &self.layout_name_zh
    }

    pub fn speakers(&self) -> &BTreeMap<u16, SpeakerDescriptor> {
        &self.speakers
    }

    pub fn triplets(&self) -> &[VbapTriplet] {
        &self.triplets
    }

    pub fn config(&self) -> TriangulationConfig {
        self.config
    }

    pub fn validate_triplet_ids(&self, ids: [u16; 3]) -> Result<VbapTriplet, Vbap3dLayoutError> {
        let mut sorted = ids;
        sorted.sort_unstable();
        if sorted[0] == sorted[1] {
            return Err(Vbap3dLayoutError::DuplicateSpeakerId {
                speaker_id: sorted[0],
            });
        }
        if sorted[1] == sorted[2] {
            return Err(Vbap3dLayoutError::DuplicateSpeakerId {
                speaker_id: sorted[1],
            });
        }
        let s0 = match self.speakers.get(&sorted[0]) {
            Some(s) if !s.is_lfe => s,
            _ => {
                return Err(Vbap3dLayoutError::InsufficientActiveSpeakers {
                    count: 0,
                    min_required: 3,
                });
            }
        };
        let s1 = match self.speakers.get(&sorted[1]) {
            Some(s) if !s.is_lfe => s,
            _ => {
                return Err(Vbap3dLayoutError::InsufficientActiveSpeakers {
                    count: 1,
                    min_required: 3,
                });
            }
        };
        let s2 = match self.speakers.get(&sorted[2]) {
            Some(s) if !s.is_lfe => s,
            _ => {
                return Err(Vbap3dLayoutError::InsufficientActiveSpeakers {
                    count: 2,
                    min_required: 3,
                });
            }
        };

        let basis = Mat3::from_columns(s0.direction, s1.direction, s2.direction);
        let (inv, det, cond) = match basis.invert() {
            Some(res) => res,
            None => {
                return Err(Vbap3dLayoutError::IllConditionedTriplet {
                    speakers: sorted,
                    determinant: basis.determinant(),
                    condition_number: f64::INFINITY,
                });
            }
        };

        if det.abs() < self.config.min_determinant || cond > self.config.max_condition_number {
            return Err(Vbap3dLayoutError::IllConditionedTriplet {
                speakers: sorted,
                determinant: det,
                condition_number: cond,
            });
        }

        let normal = compute_outward_normal(s0.direction, s1.direction, s2.direction)?;
        Ok(VbapTriplet {
            speaker_ids: sorted,
            determinant: det,
            condition_number: cond,
            outward_normal: normal,
            inverse_basis: inv.rows,
            contains_virtual_anchor: s0.is_virtual_anchor
                || s1.is_virtual_anchor
                || s2.is_virtual_anchor,
        })
    }

    pub fn solve_direction_gains(
        &self,
        direction: UnitVec3,
        law: NormalizationLaw,
    ) -> (BTreeMap<u16, f64>, Option<[u16; 3]>, PanningFallbackKind) {
        let mut best_exact: Option<(&VbapTriplet, [f64; 3], f64)> = None;
        let mut best_fallback: Option<(&VbapTriplet, [f64; 3], f64)> = None;

        for triplet in &self.triplets {
            let raw = triplet.solve_raw_gains(direction);
            let min_g = raw[0].min(raw[1]).min(raw[2]);
            if min_g >= -self.config.non_negative_epsilon {
                let replace = match best_exact {
                    None => true,
                    Some((_, _, current_min)) => min_g > current_min,
                };
                if replace {
                    best_exact = Some((triplet, raw, min_g));
                }
            }
            let replace_fb = match best_fallback {
                None => true,
                Some((_, _, current_min)) => min_g > current_min,
            };
            if replace_fb {
                best_fallback = Some((triplet, raw, min_g));
            }
        }

        let mut raw_map = BTreeMap::new();
        for spk in self.speakers.values() {
            if !spk.is_lfe && !spk.is_virtual_anchor {
                raw_map.insert(spk.id, 0.0);
            }
        }

        let (chosen_ids, fallback_kind) = if let Some((triplet, raw, _)) = best_exact {
            self.apply_triplet_gains(triplet, raw, &mut raw_map);
            (Some(triplet.speaker_ids), PanningFallbackKind::ExactTriplet)
        } else if let Some((triplet, raw, _)) = best_fallback {
            let clamped = [raw[0].max(0.0), raw[1].max(0.0), raw[2].max(0.0)];
            if clamped[0] + clamped[1] + clamped[2] > 1.0e-12 {
                self.apply_triplet_gains(triplet, clamped, &mut raw_map);
                (
                    Some(triplet.speaker_ids),
                    PanningFallbackKind::NearestTripletFallback,
                )
            } else {
                self.apply_nearest_real_speaker(direction, &mut raw_map);
                (None, PanningFallbackKind::NearestSpeakerFallback)
            }
        } else {
            self.apply_nearest_real_speaker(direction, &mut raw_map);
            (None, PanningFallbackKind::NearestSpeakerFallback)
        };

        let total_sq: f64 = raw_map.values().map(|g| g * g).sum();
        if total_sq <= 1.0e-24 {
            self.apply_nearest_real_speaker(direction, &mut raw_map);
        }

        normalize_gain_map(&mut raw_map, law);
        (raw_map, chosen_ids, fallback_kind)
    }

    pub fn pan_virtual_source(
        &self,
        source: VirtualSourceSpec,
        law: NormalizationLaw,
        air_config: AirAbsorptionConfig,
    ) -> Result<VbapPanResult, Vbap3dLayoutError> {
        air_config.validate()?;
        let center_dir = source.coord.to_unit_vector();
        let (mut gains, active_triplet, fallback_kind) =
            self.solve_direction_gains(center_dir, law);

        if source.spread > 1.0e-6 {
            let ring_dirs = build_spread_ring_directions(center_dir, source.spread);
            let mut energy_accum: BTreeMap<u16, f64> = BTreeMap::new();
            for (&id, &g) in &gains {
                energy_accum.insert(id, g * g);
            }
            let sample_count = (ring_dirs.len() + 1) as f64;
            for dir in ring_dirs {
                let (ring_gains, _, _) = self.solve_direction_gains(dir, law);
                for (id, g) in ring_gains {
                    if let Some(slot) = energy_accum.get_mut(&id) {
                        *slot += g * g;
                    }
                }
            }
            for (id, energy) in energy_accum {
                if let Some(slot) = gains.get_mut(&id) {
                    *slot = flush_zero((energy / sample_count).max(0.0).sqrt());
                }
            }
            normalize_gain_map(&mut gains, law);
        }

        if source.divergence > 1.0e-6 && !gains.is_empty() {
            let n = gains.len() as f64;
            let uniform_energy = 1.0 / n;
            let div = source.divergence;
            for val in gains.values_mut() {
                let blended_energy = (1.0 - div) * (*val * *val) + div * uniform_energy;
                *val = flush_zero(blended_energy.max(0.0).sqrt());
            }
            normalize_gain_map(&mut gains, law);
        }

        let distance_attenuation = compute_distance_attenuation(
            source.coord.distance_m,
            source.reference_distance_m,
            source.rolloff_factor,
        )?;
        let air_absorption = compute_air_absorption(source.coord.distance_m, air_config)?;

        let master_scale = flush_zero(source.gain_linear * distance_attenuation.linear_gain);
        for val in gains.values_mut() {
            *val = flush_zero(*val * master_scale);
        }

        let total_power = flush_zero(gains.values().map(|g| g * g).sum::<f64>());
        let total_amplitude = flush_zero(gains.values().copied().sum::<f64>());

        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_update_f64(&mut hash, source.coord.azimuth_deg);
        fnv1a_update_f64(&mut hash, source.coord.elevation_deg);
        fnv1a_update_f64(&mut hash, source.coord.distance_m);
        fnv1a_update_f64(&mut hash, source.spread);
        fnv1a_update_f64(&mut hash, source.divergence);
        for (&id, &g) in &gains {
            fnv1a_update_u64(&mut hash, u64::from(id));
            fnv1a_update_f64(&mut hash, g);
        }

        Ok(VbapPanResult {
            speaker_gains: gains,
            active_triplet,
            fallback_kind,
            normalization_law: law,
            total_power,
            total_amplitude,
            distance_attenuation,
            air_absorption,
            state_fingerprint: hash,
        })
    }

    pub fn snapshot(&self, probe_samples: usize) -> VbapTopologySnapshot {
        let total_speaker_count = self.speakers.len();
        let lfe_channel_count = self.speakers.values().filter(|s| s.is_lfe).count();
        let virtual_anchor_count = self
            .speakers
            .values()
            .filter(|s| !s.is_lfe && s.is_virtual_anchor)
            .count();
        let active_real_speaker_count = total_speaker_count
            .saturating_sub(lfe_channel_count)
            .saturating_sub(virtual_anchor_count);

        let mut min_det = f64::INFINITY;
        let mut max_det = 0.0_f64;
        let mut max_cond = 0.0_f64;
        for triplet in &self.triplets {
            let abs_det = triplet.determinant.abs();
            if abs_det < min_det {
                min_det = abs_det;
            }
            if abs_det > max_det {
                max_det = abs_det;
            }
            if triplet.condition_number > max_cond {
                max_cond = triplet.condition_number;
            }
        }
        if !min_det.is_finite() {
            min_det = 0.0;
        }

        let probes = probe_samples.clamp(16, 2048);
        let mut exact_hits = 0_usize;
        for dir in fibonacci_sphere_directions(probes) {
            let (_, _, kind) = self.solve_direction_gains(dir, NormalizationLaw::EqualPowerL2);
            if kind == PanningFallbackKind::ExactTriplet {
                exact_hits += 1;
            }
        }
        let spherical_coverage_ratio = flush_zero((exact_hits as f64) / (probes as f64));

        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_update_bytes(&mut hash, self.layout_name_zh.as_bytes());
        fnv1a_update_u64(&mut hash, total_speaker_count as u64);
        fnv1a_update_u64(&mut hash, self.triplets.len() as u64);
        for spk in self.speakers.values() {
            fnv1a_update_u64(&mut hash, u64::from(spk.id));
            fnv1a_update_f64(&mut hash, spk.direction.x);
            fnv1a_update_f64(&mut hash, spk.direction.y);
            fnv1a_update_f64(&mut hash, spk.direction.z);
        }
        for triplet in &self.triplets {
            for id in triplet.speaker_ids {
                fnv1a_update_u64(&mut hash, u64::from(id));
            }
            fnv1a_update_f64(&mut hash, triplet.determinant);
        }

        VbapTopologySnapshot {
            layout_name_zh: self.layout_name_zh.clone(),
            total_speaker_count,
            active_real_speaker_count,
            virtual_anchor_count,
            lfe_channel_count,
            valid_triplet_count: self.triplets.len(),
            rejected_degenerate_count: self.rejected_degenerate_count,
            rejected_ill_conditioned_count: self.rejected_ill_conditioned_count,
            min_determinant: flush_zero(min_det),
            max_determinant: flush_zero(max_det),
            max_condition_number: flush_zero(max_cond),
            spherical_coverage_ratio,
            state_fingerprint: hash,
        }
    }

    pub fn diagnostic_report(&self, probe_samples: usize) -> VbapDiagnosticReport {
        let snapshot = self.snapshot(probe_samples);
        let mut entries = Vec::new();
        entries.push(VbapDiagnosticEntry {
            severity: DiagnosticSeverity::Info,
            code: "TOPOLOGY_SUMMARY",
            message_zh: format!(
                "阵列「{}」已构建：实体扬声器 {} 只，虚拟锚点 {} 只，LFE {} 路，有效三元组 {} 个",
                snapshot.layout_name_zh,
                snapshot.active_real_speaker_count,
                snapshot.virtual_anchor_count,
                snapshot.lfe_channel_count,
                snapshot.valid_triplet_count
            ),
        });

        let mut is_healthy = true;
        if snapshot.rejected_ill_conditioned_count > 0 {
            entries.push(VbapDiagnosticEntry {
                severity: DiagnosticSeverity::Warning,
                code: "ILL_CONDITIONED_FILTERED",
                message_zh: format!(
                    "已拦截 {} 个病态或接近奇异的三元组以防止逆矩阵增益放大",
                    snapshot.rejected_ill_conditioned_count
                ),
            });
        }
        if snapshot.virtual_anchor_count > 0 {
            entries.push(VbapDiagnosticEntry {
                severity: DiagnosticSeverity::Info,
                code: "VIRTUAL_ANCHORS_ACTIVE",
                message_zh: format!(
                    "当前阵列启用了 {} 个虚拟球面锚点以闭合三维凸包，求解后已按策略映射回实体扬声器",
                    snapshot.virtual_anchor_count
                ),
            });
        }
        if snapshot.spherical_coverage_ratio < 0.45 {
            is_healthy = false;
            entries.push(VbapDiagnosticEntry {
                severity: DiagnosticSeverity::Warning,
                code: "LOW_SPHERICAL_COVERAGE",
                message_zh: format!(
                    "球面有效覆盖率偏低（{:.1}%），建议补充顶层扬声器或开启虚拟锚点",
                    snapshot.spherical_coverage_ratio * 100.0
                ),
            });
        } else {
            entries.push(VbapDiagnosticEntry {
                severity: DiagnosticSeverity::Info,
                code: "COVERAGE_VERIFIED",
                message_zh: format!(
                    "球面斐波那契采样覆盖率为 {:.1}%，最大三元组条件数为 {:.2}",
                    snapshot.spherical_coverage_ratio * 100.0,
                    snapshot.max_condition_number
                ),
            });
        }

        VbapDiagnosticReport {
            snapshot,
            entries,
            is_healthy,
        }
    }

    fn apply_triplet_gains(
        &self,
        triplet: &VbapTriplet,
        raw: [f64; 3],
        out: &mut BTreeMap<u16, f64>,
    ) {
        let mut virtual_weight = 0.0_f64;
        let mut real_ids_in_triplet = Vec::new();

        for idx in 0..3 {
            let spk_id = triplet.speaker_ids[idx];
            let g = flush_zero(raw[idx].max(0.0));
            if let Some(spk) = self.speakers.get(&spk_id) {
                if spk.is_virtual_anchor {
                    virtual_weight += g;
                } else if !spk.is_lfe {
                    if let Some(slot) = out.get_mut(&spk_id) {
                        *slot += g;
                    }
                    real_ids_in_triplet.push(spk_id);
                }
            }
        }

        if virtual_weight > 0.0
            && self.config.virtual_anchor_policy == VirtualAnchorPolicy::RedistributeToRealNeighbors
        {
            if !real_ids_in_triplet.is_empty() {
                let share = virtual_weight / (real_ids_in_triplet.len() as f64);
                for spk_id in real_ids_in_triplet {
                    if let Some(slot) = out.get_mut(&spk_id) {
                        *slot += share;
                    }
                }
            } else if !out.is_empty() {
                let share = virtual_weight / (out.len() as f64);
                for slot in out.values_mut() {
                    *slot += share;
                }
            }
        }
    }

    fn apply_nearest_real_speaker(&self, direction: UnitVec3, out: &mut BTreeMap<u16, f64>) {
        let mut best_id: Option<u16> = None;
        let mut best_dot = -2.0_f64;
        for spk in self.speakers.values() {
            if spk.is_lfe || spk.is_virtual_anchor {
                continue;
            }
            let d = spk.direction.dot(direction);
            if d > best_dot {
                best_dot = d;
                best_id = Some(spk.id);
            }
        }
        if let Some(id) = best_id
            && let Some(slot) = out.get_mut(&id)
        {
            *slot = 1.0;
        }
    }
}

pub fn compute_distance_attenuation(
    distance_m: f64,
    reference_distance_m: f64,
    rolloff_factor: f64,
) -> Result<DistanceAttenuationResult, Vbap3dLayoutError> {
    let dist = ensure_range(
        distance_m,
        MIN_SPEAKER_DISTANCE_M,
        MAX_SPEAKER_DISTANCE_M,
        "声源距离",
    )?;
    let ref_dist = ensure_range(
        reference_distance_m,
        MIN_SPEAKER_DISTANCE_M,
        MAX_SPEAKER_DISTANCE_M,
        "参考衰减距离",
    )?;
    let rolloff = ensure_range(rolloff_factor, 0.0, 4.0, "距离滚降系数")?;

    let effective_dist = dist.max(ref_dist);
    let denom = ref_dist + rolloff * (effective_dist - ref_dist);
    let linear_gain = if denom <= 1.0e-12 {
        1.0
    } else {
        flush_zero((ref_dist / denom).clamp(0.0, 1.0))
    };
    let attenuation_db = if linear_gain <= 1.0e-12 {
        -120.0
    } else {
        flush_zero(20.0 * linear_gain.log10())
    };

    Ok(DistanceAttenuationResult {
        distance_m: dist,
        reference_distance_m: ref_dist,
        linear_gain,
        attenuation_db,
    })
}

pub fn compute_air_absorption(
    distance_m: f64,
    config: AirAbsorptionConfig,
) -> Result<AirAbsorptionEstimate, Vbap3dLayoutError> {
    config.validate()?;
    let dist = ensure_range(distance_m, 0.0, MAX_SPEAKER_DISTANCE_M, "空气传播距离")?;

    let t_kelvin = config.temperature_c + 273.15;
    let t_rel = t_kelvin / 293.15;
    let p_rel = config.pressure_kpa / 101.325;
    let c_sat = -6.8346 * (273.16 / t_kelvin).powf(1.261) + 4.6151;
    let p_sat_rel = 10.0_f64.powf(c_sat);
    let h_mol = config.relative_humidity_pct * p_sat_rel / p_rel;

    let fr_o = p_rel * (24.0 + 4.04e4 * h_mol * (0.02 + h_mol) / (0.391 + h_mol));
    let fr_n = p_rel
        * t_rel.powf(-0.5)
        * (9.0 + 280.0 * h_mol * (-4.170 * (t_rel.powf(-1.0 / 3.0) - 1.0)).exp());

    let alpha_db_per_m = |freq_hz: f64| -> f64 {
        let f2 = freq_hz * freq_hz;
        let term_classic = 1.84e-11 * p_rel.recip() * t_rel.sqrt();
        let term_o = 0.01275 * (-2239.1 / t_kelvin).exp() / (fr_o + f2 / fr_o);
        let term_n = 0.1068 * (-3352.0 / t_kelvin).exp() / (fr_n + f2 / fr_n);
        let alpha_np = f2 * (term_classic + t_rel.powf(-2.5) * (term_o + term_n));
        flush_zero(8.686 * alpha_np)
    };

    let atten_1k = flush_zero(alpha_db_per_m(1_000.0) * dist);
    let atten_4k = flush_zero(alpha_db_per_m(4_000.0) * dist);
    let atten_8k = flush_zero(alpha_db_per_m(8_000.0) * dist);
    let atten_16k = flush_zero(alpha_db_per_m(16_000.0) * dist);

    let cutoff_hz = if atten_8k <= 0.05 {
        20_000.0
    } else {
        let scaled = 8_000.0 * (3.0 / atten_8k).sqrt();
        flush_zero(scaled.clamp(800.0, 20_000.0))
    };

    Ok(AirAbsorptionEstimate {
        distance_m: dist,
        attenuation_db_1khz: atten_1k,
        attenuation_db_4khz: atten_4k,
        attenuation_db_8khz: atten_8k,
        attenuation_db_16khz: atten_16k,
        equivalent_lpf_cutoff_hz: cutoff_hz,
    })
}

fn normalize_gain_map(gains: &mut BTreeMap<u16, f64>, law: NormalizationLaw) {
    let denom = match law {
        NormalizationLaw::EqualPowerL2 => gains.values().map(|g| g * g).sum::<f64>().sqrt(),
        NormalizationLaw::EqualAmplitudeL1 => gains.values().map(|g| g.abs()).sum::<f64>(),
    };
    if denom <= 1.0e-15 {
        return;
    }
    let inv = denom.recip();
    for val in gains.values_mut() {
        *val = flush_zero(*val * inv);
    }
}

fn compute_outward_normal(
    a: UnitVec3,
    b: UnitVec3,
    c: UnitVec3,
) -> Result<UnitVec3, Vbap3dLayoutError> {
    let ab = [b.x - a.x, b.y - a.y, b.z - a.z];
    let ac = [c.x - a.x, c.y - a.y, c.z - a.z];
    let nx = ab[1] * ac[2] - ab[2] * ac[1];
    let ny = ab[2] * ac[0] - ab[0] * ac[2];
    let nz = ab[0] * ac[1] - ab[1] * ac[0];
    let mut normal = UnitVec3::from_raw(nx, ny, nz)?;
    if normal.dot(a) < 0.0 {
        normal = UnitVec3 {
            x: flush_zero(-normal.x),
            y: flush_zero(-normal.y),
            z: flush_zero(-normal.z),
        };
    }
    Ok(normal)
}

fn build_convex_hull_triplets(
    active: &[&SpeakerDescriptor],
    config: TriangulationConfig,
) -> (Vec<VbapTriplet>, usize, usize) {
    let n = active.len();
    let mut hull_faces: BTreeSet<Vec<usize>> = BTreeSet::new();
    let mut face_normals: BTreeMap<Vec<usize>, UnitVec3> = BTreeMap::new();
    let mut rejected_degenerate = 0_usize;
    let mut rejected_ill_conditioned = 0_usize;

    for i in 0..n {
        for j in (i + 1)..n {
            for k in (j + 1)..n {
                let normal = match compute_outward_normal(
                    active[i].direction,
                    active[j].direction,
                    active[k].direction,
                ) {
                    Ok(v) => v,
                    Err(_) => {
                        rejected_degenerate += 1;
                        continue;
                    }
                };
                let plane_d = normal.dot(active[i].direction);
                if plane_d <= config.hull_epsilon {
                    rejected_degenerate += 1;
                    continue;
                }

                let mut is_hull_face = true;
                let mut coplanar_indices = Vec::new();
                for (m, spk) in active.iter().enumerate() {
                    let signed_dist = normal.dot(spk.direction) - plane_d;
                    if signed_dist > config.hull_epsilon {
                        is_hull_face = false;
                        break;
                    }
                    if signed_dist.abs() <= config.hull_epsilon {
                        coplanar_indices.push(m);
                    }
                }

                if is_hull_face && coplanar_indices.len() >= 3 {
                    coplanar_indices.sort_unstable();
                    if hull_faces.insert(coplanar_indices.clone()) {
                        face_normals.insert(coplanar_indices, normal);
                    }
                }
            }
        }
    }

    let mut triplets = Vec::new();
    for face in hull_faces {
        let normal = match face_normals.get(&face) {
            Some(&n_vec) => n_vec,
            None => continue,
        };
        let ordered = order_polygon_ccw(&face, active, normal);
        if ordered.len() < 3 {
            continue;
        }
        let anchor = ordered[0];
        for edge in 1..(ordered.len() - 1) {
            let tri_indices = [anchor, ordered[edge], ordered[edge + 1]];
            let mut tri_spks = [
                active[tri_indices[0]],
                active[tri_indices[1]],
                active[tri_indices[2]],
            ];
            tri_spks.sort_by_key(|s| s.id);

            let basis = Mat3::from_columns(
                tri_spks[0].direction,
                tri_spks[1].direction,
                tri_spks[2].direction,
            );
            let (inv, det, cond) = match basis.invert() {
                Some(res) => res,
                None => {
                    rejected_degenerate += 1;
                    continue;
                }
            };
            if det.abs() < config.min_determinant || cond > config.max_condition_number {
                rejected_ill_conditioned += 1;
                continue;
            }
            triplets.push(VbapTriplet {
                speaker_ids: [tri_spks[0].id, tri_spks[1].id, tri_spks[2].id],
                determinant: det,
                condition_number: cond,
                outward_normal: normal,
                inverse_basis: inv.rows,
                contains_virtual_anchor: tri_spks[0].is_virtual_anchor
                    || tri_spks[1].is_virtual_anchor
                    || tri_spks[2].is_virtual_anchor,
            });
        }
    }

    triplets.sort_by_key(|t| t.speaker_ids);
    (triplets, rejected_degenerate, rejected_ill_conditioned)
}

fn order_polygon_ccw(
    indices: &[usize],
    active: &[&SpeakerDescriptor],
    normal: UnitVec3,
) -> Vec<usize> {
    if indices.len() <= 3 {
        return indices.to_vec();
    }
    let mut cx = 0.0;
    let mut cy = 0.0;
    let mut cz = 0.0;
    for &idx in indices {
        cx += active[idx].direction.x;
        cy += active[idx].direction.y;
        cz += active[idx].direction.z;
    }
    let inv_len = (indices.len() as f64).recip();
    cx *= inv_len;
    cy *= inv_len;
    cz *= inv_len;

    let (u, v) = build_tangent_basis(normal);
    let mut scored: Vec<(f64, u16, usize)> = indices
        .iter()
        .map(|&idx| {
            let d = active[idx].direction;
            let rx = d.x - cx;
            let ry = d.y - cy;
            let rz = d.z - cz;
            let px = rx * u.x + ry * u.y + rz * u.z;
            let py = rx * v.x + ry * v.y + rz * v.z;
            (py.atan2(px), active[idx].id, idx)
        })
        .collect();

    scored.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut ordered: Vec<usize> = scored.into_iter().map(|item| item.2).collect();

    if let Some((min_pos, _)) = ordered
        .iter()
        .enumerate()
        .min_by_key(|&(_, &idx)| active[idx].id)
    {
        ordered.rotate_left(min_pos);
    }
    ordered
}

fn build_tangent_basis(normal: UnitVec3) -> (UnitVec3, UnitVec3) {
    let ref_axis = if normal.z.abs() < 0.9 {
        UnitVec3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }
    } else {
        UnitVec3 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        }
    };
    let u_raw = ref_axis.cross(normal);
    let u = match UnitVec3::from_raw(u_raw[0], u_raw[1], u_raw[2]) {
        Ok(vec) => vec,
        Err(_) => UnitVec3 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        },
    };
    let v_raw = normal.cross(u);
    let v = match UnitVec3::from_raw(v_raw[0], v_raw[1], v_raw[2]) {
        Ok(vec) => vec,
        Err(_) => UnitVec3 {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        },
    };
    (u, v)
}

fn build_spread_ring_directions(center: UnitVec3, spread: f64) -> Vec<UnitVec3> {
    let (u, v) = build_tangent_basis(center);
    let theta = spread * (PI * 0.5);
    let cos_t = theta.cos();
    let sin_t = theta.sin();
    let ring_points = 8_usize;
    let mut dirs = Vec::with_capacity(ring_points);
    for idx in 0..ring_points {
        let phi = (2.0 * PI * (idx as f64)) / (ring_points as f64);
        let cp = phi.cos();
        let sp = phi.sin();
        let x = cos_t * center.x + sin_t * (cp * u.x + sp * v.x);
        let y = cos_t * center.y + sin_t * (cp * u.y + sp * v.y);
        let z = cos_t * center.z + sin_t * (cp * u.z + sp * v.z);
        if let Ok(dir) = UnitVec3::from_raw(x, y, z) {
            dirs.push(dir);
        }
    }
    dirs
}

fn fibonacci_sphere_directions(samples: usize) -> Vec<UnitVec3> {
    let golden_angle = PI * (3.0 - 5.0_f64.sqrt());
    let mut dirs = Vec::with_capacity(samples);
    for idx in 0..samples {
        let z = 1.0 - (2.0 * (idx as f64 + 0.5)) / (samples as f64);
        let radius = (1.0 - z * z).max(0.0).sqrt();
        let theta = golden_angle * (idx as f64);
        let x = radius * theta.cos();
        let y = radius * theta.sin();
        if let Ok(dir) = UnitVec3::from_raw(x, y, z) {
            dirs.push(dir);
        }
    }
    dirs
}

#[cfg(test)]
mod tests;
