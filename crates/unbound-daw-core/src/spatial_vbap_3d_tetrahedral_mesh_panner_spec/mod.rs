use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_EPS: f64 = 1.0e-9;
const DEFAULT_HALF_SPACE_TOL: f64 = 1.0e-6;
const DEFAULT_GAIN_EPS: f64 = 1.0e-6;
const DEFAULT_MATRIX_COND_LIMIT: f64 = 250.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const GOLDEN_RATIO: f64 = 1.618_033_988_749_895;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;

#[derive(Clone, Debug, PartialEq)]
pub enum VbapError {
    EmptySpeakerLayout,
    InsufficientSpeakers { actual: usize, required: usize },
    DuplicateSpeakerId { id: u32 },
    InvalidSpeakerId,
    InvalidCoordinate { speaker_id: u32 },
    ZeroLengthDirection { speaker_id: u32 },
    NonFiniteInput,
    InvalidAzimuthOrElevation,
    InvalidRadius,
    InvalidSpread,
    InvalidDivergence,
    InvalidNormalizationMode,
    DegenerateHull,
    CoplanarSpeakers,
    NoValidTriangleFound,
    NoValidTetrahedronFound,
    SingularBasisMatrix,
    MeshInvariantViolation { detail: String },
    SpeakerNotFound { id: u32 },
    GainLengthMismatch { expected: usize, actual: usize },
    NegativeGainDetected,
    ConfigOutOfRange { field: String },
}

impl VbapError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptySpeakerLayout => String::from("扬声器布局为空，无法构建三维网格。"),
            Self::InsufficientSpeakers { actual, required } => {
                format!("有效三维扬声器数量不足：当前 {actual} 个，至少需要 {required} 个。")
            }
            Self::DuplicateSpeakerId { id } => {
                format!("存在重复的扬声器编号：{id}。")
            }
            Self::InvalidSpeakerId => String::from("扬声器编号无效，必须大于 0。"),
            Self::InvalidCoordinate { speaker_id } => {
                format!("扬声器 {speaker_id} 的坐标包含非有限数值。")
            }
            Self::ZeroLengthDirection { speaker_id } => {
                format!("扬声器 {speaker_id} 的方向向量长度过小，无法归一化。")
            }
            Self::NonFiniteInput => String::from("输入参数包含非有限数值（NaN 或无穷大）。"),
            Self::InvalidAzimuthOrElevation => {
                String::from("方位角或俯仰角超出有效范围或不是有限数值。")
            }
            Self::InvalidRadius => String::from("声源距离半径必须为大于 0 的有限数值。"),
            Self::InvalidSpread => String::from("声像扩展角必须在 0 度至 180 度之间的有限数值。"),
            Self::InvalidDivergence => String::from("声像发散度必须在 0.0 至 1.0 之间的有限数值。"),
            Self::InvalidNormalizationMode => {
                String::from("归一化模式参数无效，权重幂指数必须为大于 0 的有限数值。")
            }
            Self::DegenerateHull => String::from("扬声器三维凸包退化，无法形成封闭的四面体网格。"),
            Self::CoplanarSpeakers => String::from("所有有效扬声器共面，无法张成三维空间体积。"),
            Self::NoValidTriangleFound => String::from("未找到覆盖目标方向的有效扬声器三角形面。"),
            Self::NoValidTetrahedronFound => String::from("未找到覆盖目标方向的有效四面体单元。"),
            Self::SingularBasisMatrix => String::from("扬声器基向量矩阵奇异或病态，无法求逆。"),
            Self::MeshInvariantViolation { detail } => {
                format!("四面体凸包网格不变量校验失败：{detail}")
            }
            Self::SpeakerNotFound { id } => {
                format!("未找到编号为 {id} 的扬声器。")
            }
            Self::GainLengthMismatch { expected, actual } => {
                format!("增益数组长度不匹配：期望 {expected}，实际 {actual}。")
            }
            Self::NegativeGainDetected => String::from("检测到非法的负向扬声器增益值。"),
            Self::ConfigOutOfRange { field } => {
                format!("配置参数超出允许范围：{field}。")
            }
        }
    }
}

impl fmt::Display for VbapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for VbapError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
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

    pub fn scale(self, s: f64) -> Self {
        Self {
            x: self.x * s,
            y: self.y * s,
            z: self.z * s,
        }
    }

    pub fn norm_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn distance(self, other: Self) -> f64 {
        self.sub(other).norm()
    }

    pub fn normalize(self) -> Result<Self, VbapError> {
        if !self.is_finite() {
            return Err(VbapError::NonFiniteInput);
        }
        let n = self.norm();
        if n <= DEFAULT_EPS || !n.is_finite() {
            return Err(VbapError::ZeroLengthDirection { speaker_id: 0 });
        }
        Ok(self.scale(1.0 / n))
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
            z: self.z + (other.z - self.z) * t,
        }
    }

    pub fn angle_between_rad(self, other: Self) -> Result<f64, VbapError> {
        let a = self.normalize()?;
        let b = other.normalize()?;
        let c = a.dot(b).clamp(-1.0, 1.0);
        Ok(c.acos())
    }

    pub fn from_spherical(coord: SphericalCoord) -> Result<Self, VbapError> {
        coord.validate()?;
        let az = coord.azimuth_deg.to_radians();
        let el = coord.elevation_deg.to_radians();
        let cos_el = el.cos();
        let x = coord.radius * cos_el * az.sin();
        let y = coord.radius * cos_el * az.cos();
        let z = coord.radius * el.sin();
        Ok(Self { x, y, z })
    }

    pub fn to_spherical(self) -> Result<SphericalCoord, VbapError> {
        if !self.is_finite() {
            return Err(VbapError::NonFiniteInput);
        }
        let r = self.norm();
        if r <= DEFAULT_EPS {
            return Err(VbapError::InvalidRadius);
        }
        let az = self.x.atan2(self.y).to_degrees();
        let el = (self.z / r).clamp(-1.0, 1.0).asin().to_degrees();
        Ok(SphericalCoord {
            azimuth_deg: az,
            elevation_deg: el,
            radius: r,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SphericalCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub radius: f64,
}

impl SphericalCoord {
    pub fn new(azimuth_deg: f64, elevation_deg: f64, radius: f64) -> Self {
        Self {
            azimuth_deg,
            elevation_deg,
            radius,
        }
    }

    pub fn validate(self) -> Result<(), VbapError> {
        if !self.azimuth_deg.is_finite()
            || !self.elevation_deg.is_finite()
            || !self.radius.is_finite()
        {
            return Err(VbapError::NonFiniteInput);
        }
        if self.elevation_deg < -90.0 || self.elevation_deg > 90.0 {
            return Err(VbapError::InvalidAzimuthOrElevation);
        }
        if self.radius <= 0.0 {
            return Err(VbapError::InvalidRadius);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat3 {
    pub cols: [Vec3; 3],
}

impl Mat3 {
    pub fn from_columns(c0: Vec3, c1: Vec3, c2: Vec3) -> Self {
        Self { cols: [c0, c1, c2] }
    }

    pub fn determinant(self) -> f64 {
        self.cols[0].dot(self.cols[1].cross(self.cols[2]))
    }

    pub fn mul_vec(self, v: Vec3) -> Vec3 {
        let r0 = Vec3::new(self.cols[0].x, self.cols[1].x, self.cols[2].x);
        let r1 = Vec3::new(self.cols[0].y, self.cols[1].y, self.cols[2].y);
        let r2 = Vec3::new(self.cols[0].z, self.cols[1].z, self.cols[2].z);
        Vec3::new(r0.dot(v), r1.dot(v), r2.dot(v))
    }

    pub fn frobenius_norm(self) -> f64 {
        (self.cols[0].norm_sq() + self.cols[1].norm_sq() + self.cols[2].norm_sq()).sqrt()
    }

    pub fn inverse(self) -> Result<Self, VbapError> {
        let c0 = self.cols[0];
        let c1 = self.cols[1];
        let c2 = self.cols[2];
        let det = self.determinant();
        if !det.is_finite() || det.abs() <= DEFAULT_EPS {
            return Err(VbapError::SingularBasisMatrix);
        }
        let inv_det = 1.0 / det;
        let row0 = c1.cross(c2).scale(inv_det);
        let row1 = c2.cross(c0).scale(inv_det);
        let row2 = c0.cross(c1).scale(inv_det);
        Ok(Self::from_columns(
            Vec3::new(row0.x, row1.x, row2.x),
            Vec3::new(row0.y, row1.y, row2.y),
            Vec3::new(row0.z, row1.z, row2.z),
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerRole {
    Standard,
    Height,
    Top,
    Bottom,
    VirtualPhantom,
    SubwooferExcluded,
}

impl SpeakerRole {
    pub fn participates_in_hull(self) -> bool {
        !matches!(self, Self::SubwooferExcluded)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Standard => "平面主声道",
            Self::Height => "高度环绕声道",
            Self::Top => "顶部声道",
            Self::Bottom => "底部声道",
            Self::VirtualPhantom => "虚拟辅助锚点",
            Self::SubwooferExcluded => "低频效果声道（不参与凸包）",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpeakerNode {
    pub id: u32,
    pub label: String,
    pub position: Vec3,
    pub unit_dir: Vec3,
    pub role: SpeakerRole,
    pub gain_trim_db: f64,
    pub delay_ms: f64,
    pub active: bool,
}

impl SpeakerNode {
    pub fn from_position(
        id: u32,
        label: &str,
        position: Vec3,
        role: SpeakerRole,
    ) -> Result<Self, VbapError> {
        if id == 0 {
            return Err(VbapError::InvalidSpeakerId);
        }
        if !position.is_finite() {
            return Err(VbapError::InvalidCoordinate { speaker_id: id });
        }
        let n = position.norm();
        if n <= DEFAULT_EPS || !n.is_finite() {
            return Err(VbapError::ZeroLengthDirection { speaker_id: id });
        }
        Ok(Self {
            id,
            label: String::from(label),
            position,
            unit_dir: position.scale(1.0 / n),
            role,
            gain_trim_db: 0.0,
            delay_ms: 0.0,
            active: true,
        })
    }

    pub fn from_spherical(
        id: u32,
        label: &str,
        azimuth_deg: f64,
        elevation_deg: f64,
        radius: f64,
        role: SpeakerRole,
    ) -> Result<Self, VbapError> {
        let pos = Vec3::from_spherical(SphericalCoord::new(azimuth_deg, elevation_deg, radius))?;
        Self::from_position(id, label, pos, role)
    }

    pub fn with_trim_and_delay(
        mut self,
        gain_trim_db: f64,
        delay_ms: f64,
    ) -> Result<Self, VbapError> {
        if !gain_trim_db.is_finite() || !delay_ms.is_finite() || delay_ms < 0.0 {
            return Err(VbapError::ConfigOutOfRange {
                field: String::from("gain_trim_db / delay_ms"),
            });
        }
        self.gain_trim_db = gain_trim_db;
        self.delay_ms = delay_ms;
        Ok(self)
    }

    pub fn trim_linear(&self) -> f64 {
        10.0_f64.powf(self.gain_trim_db / 20.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpeakerLayout {
    pub name: String,
    speakers: BTreeMap<u32, SpeakerNode>,
}

impl SpeakerLayout {
    pub fn new(name: &str) -> Self {
        Self {
            name: String::from(name),
            speakers: BTreeMap::new(),
        }
    }

    pub fn add_speaker(&mut self, node: SpeakerNode) -> Result<(), VbapError> {
        if node.id == 0 {
            return Err(VbapError::InvalidSpeakerId);
        }
        if self.speakers.contains_key(&node.id) {
            return Err(VbapError::DuplicateSpeakerId { id: node.id });
        }
        if !node.position.is_finite() {
            return Err(VbapError::InvalidCoordinate {
                speaker_id: node.id,
            });
        }
        if node.position.norm() <= DEFAULT_EPS {
            return Err(VbapError::ZeroLengthDirection {
                speaker_id: node.id,
            });
        }
        self.speakers.insert(node.id, node);
        Ok(())
    }

    pub fn get(&self, id: u32) -> Option<&SpeakerNode> {
        self.speakers.get(&id)
    }

    pub fn speakers(&self) -> &BTreeMap<u32, SpeakerNode> {
        &self.speakers
    }

    pub fn active_directional_speakers(&self) -> Vec<&SpeakerNode> {
        self.speakers
            .values()
            .filter(|s| s.active && s.role.participates_in_hull())
            .collect()
    }

    pub fn set_active(&mut self, id: u32, active: bool) -> Result<(), VbapError> {
        let node = self
            .speakers
            .get_mut(&id)
            .ok_or(VbapError::SpeakerNotFound { id })?;
        node.active = active;
        Ok(())
    }

    pub fn validate_for_3d(&self) -> Result<(), VbapError> {
        if self.speakers.is_empty() {
            return Err(VbapError::EmptySpeakerLayout);
        }
        let active = self.active_directional_speakers();
        if active.len() < 4 {
            return Err(VbapError::InsufficientSpeakers {
                actual: active.len(),
                required: 4,
            });
        }
        Ok(())
    }

    pub fn preset_octahedron_6() -> Result<Self, VbapError> {
        let mut layout = Self::new("正八面体六声道测试布局");
        let entries = [
            (1, "右", Vec3::new(1.0, 0.0, 0.0), SpeakerRole::Standard),
            (2, "左", Vec3::new(-1.0, 0.0, 0.0), SpeakerRole::Standard),
            (3, "前", Vec3::new(0.0, 1.0, 0.0), SpeakerRole::Standard),
            (4, "后", Vec3::new(0.0, -1.0, 0.0), SpeakerRole::Standard),
            (5, "顶", Vec3::new(0.0, 0.0, 1.0), SpeakerRole::Top),
            (6, "底", Vec3::new(0.0, 0.0, -1.0), SpeakerRole::Bottom),
        ];
        for (id, label, pos, role) in entries {
            layout.add_speaker(SpeakerNode::from_position(id, label, pos, role)?)?;
        }
        Ok(layout)
    }

    pub fn preset_cube_8() -> Result<Self, VbapError> {
        let mut layout = Self::new("立方体八声道布局");
        let entries = [
            (1, "前左上", Vec3::new(-1.0, 1.0, 1.0), SpeakerRole::Height),
            (2, "前右上", Vec3::new(1.0, 1.0, 1.0), SpeakerRole::Height),
            (3, "后左上", Vec3::new(-1.0, -1.0, 1.0), SpeakerRole::Height),
            (4, "后右上", Vec3::new(1.0, -1.0, 1.0), SpeakerRole::Height),
            (5, "前左下", Vec3::new(-1.0, 1.0, -1.0), SpeakerRole::Bottom),
            (6, "前右下", Vec3::new(1.0, 1.0, -1.0), SpeakerRole::Bottom),
            (
                7,
                "后左下",
                Vec3::new(-1.0, -1.0, -1.0),
                SpeakerRole::Bottom,
            ),
            (8, "后右下", Vec3::new(1.0, -1.0, -1.0), SpeakerRole::Bottom),
        ];
        for (id, label, pos, role) in entries {
            layout.add_speaker(SpeakerNode::from_position(id, label, pos, role)?)?;
        }
        Ok(layout)
    }

    pub fn preset_icosahedron_12() -> Result<Self, VbapError> {
        let mut layout = Self::new("正二十面体十二声道布局");
        let g = GOLDEN_RATIO;
        let pts = [
            Vec3::new(-1.0, g, 0.0),
            Vec3::new(1.0, g, 0.0),
            Vec3::new(-1.0, -g, 0.0),
            Vec3::new(1.0, -g, 0.0),
            Vec3::new(0.0, -1.0, g),
            Vec3::new(0.0, 1.0, g),
            Vec3::new(0.0, -1.0, -g),
            Vec3::new(0.0, 1.0, -g),
            Vec3::new(g, 0.0, -1.0),
            Vec3::new(g, 0.0, 1.0),
            Vec3::new(-g, 0.0, -1.0),
            Vec3::new(-g, 0.0, 1.0),
        ];
        for (idx, p) in pts.iter().enumerate() {
            let id = (idx as u32) + 1;
            let role = if p.z > 0.5 {
                SpeakerRole::Height
            } else if p.z < -0.5 {
                SpeakerRole::Bottom
            } else {
                SpeakerRole::Standard
            };
            layout.add_speaker(SpeakerNode::from_position(
                id,
                &format!("ICO-{id}"),
                *p,
                role,
            )?)?;
        }
        Ok(layout)
    }

    pub fn preset_5_1_4() -> Result<Self, VbapError> {
        let mut layout = Self::new("5.1.4 杜比全景声布局");
        let entries = [
            (1, "L", -30.0, 0.0, 2.0, SpeakerRole::Standard),
            (2, "C", 0.0, 0.0, 2.0, SpeakerRole::Standard),
            (3, "R", 30.0, 0.0, 2.0, SpeakerRole::Standard),
            (4, "LS", -110.0, 0.0, 2.0, SpeakerRole::Standard),
            (5, "RS", 110.0, 0.0, 2.0, SpeakerRole::Standard),
            (6, "LFE", 0.0, -15.0, 2.0, SpeakerRole::SubwooferExcluded),
            (7, "LTF", -45.0, 45.0, 2.0, SpeakerRole::Height),
            (8, "RTF", 45.0, 45.0, 2.0, SpeakerRole::Height),
            (9, "LTR", -135.0, 45.0, 2.0, SpeakerRole::Height),
            (10, "RTR", 135.0, 45.0, 2.0, SpeakerRole::Height),
        ];
        for (id, label, az, el, r, role) in entries {
            layout.add_speaker(SpeakerNode::from_spherical(id, label, az, el, r, role)?)?;
        }
        Ok(layout)
    }

    pub fn preset_7_1_4() -> Result<Self, VbapError> {
        let mut layout = Self::new("7.1.4 杜比全景声布局");
        let entries = [
            (1, "L", -30.0, 0.0, 2.5, SpeakerRole::Standard),
            (2, "C", 0.0, 0.0, 2.5, SpeakerRole::Standard),
            (3, "R", 30.0, 0.0, 2.5, SpeakerRole::Standard),
            (4, "LS", -90.0, 0.0, 2.5, SpeakerRole::Standard),
            (5, "RS", 90.0, 0.0, 2.5, SpeakerRole::Standard),
            (6, "LRS", -135.0, 0.0, 2.5, SpeakerRole::Standard),
            (7, "RRS", 135.0, 0.0, 2.5, SpeakerRole::Standard),
            (8, "LFE", 0.0, -15.0, 2.5, SpeakerRole::SubwooferExcluded),
            (9, "LTF", -45.0, 45.0, 2.5, SpeakerRole::Height),
            (10, "RTF", 45.0, 45.0, 2.5, SpeakerRole::Height),
            (11, "LTR", -135.0, 45.0, 2.5, SpeakerRole::Height),
            (12, "RTR", 135.0, 45.0, 2.5, SpeakerRole::Height),
        ];
        for (id, label, az, el, r, role) in entries {
            layout.add_speaker(SpeakerNode::from_spherical(id, label, az, el, r, role)?)?;
        }
        Ok(layout)
    }

    pub fn preset_7_1_4_closed_dome() -> Result<Self, VbapError> {
        let mut layout = Self::preset_7_1_4()?;
        layout.name = String::from("7.1.4 全向闭合穹顶布局");
        layout.add_speaker(SpeakerNode::from_spherical(
            99,
            "VIRTUAL_BOTTOM",
            0.0,
            -90.0,
            2.5,
            SpeakerRole::VirtualPhantom,
        )?)?;
        Ok(layout)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeshBuildConfig {
    pub half_space_tol: f64,
    pub area_eps: f64,
    pub matrix_cond_limit: f64,
    pub require_closed_manifold: bool,
    pub require_origin_inside: bool,
}

impl Default for MeshBuildConfig {
    fn default() -> Self {
        Self {
            half_space_tol: DEFAULT_HALF_SPACE_TOL,
            area_eps: 1.0e-8,
            matrix_cond_limit: DEFAULT_MATRIX_COND_LIMIT,
            require_closed_manifold: true,
            require_origin_inside: true,
        }
    }
}

impl MeshBuildConfig {
    pub fn validate(&self) -> Result<(), VbapError> {
        if !self.half_space_tol.is_finite() || self.half_space_tol <= 0.0 {
            return Err(VbapError::ConfigOutOfRange {
                field: String::from("half_space_tol"),
            });
        }
        if !self.area_eps.is_finite() || self.area_eps <= 0.0 {
            return Err(VbapError::ConfigOutOfRange {
                field: String::from("area_eps"),
            });
        }
        if !self.matrix_cond_limit.is_finite() || self.matrix_cond_limit < 1.0 {
            return Err(VbapError::ConfigOutOfRange {
                field: String::from("matrix_cond_limit"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tetrahedron {
    pub index: usize,
    pub speaker_ids: [u32; 3],
    pub unit_dirs: [Vec3; 3],
    pub outward_normal: Vec3,
    pub inv_basis: Mat3,
    pub signed_volume: f64,
    pub solid_angle_sr: f64,
    pub centroid_dir: Vec3,
    pub cond_proxy: f64,
    pub min_edge_len: f64,
}

impl Tetrahedron {
    pub fn solve_gains(&self, target_dir: Vec3) -> Vec3 {
        self.inv_basis.mul_vec(target_dir)
    }

    pub fn contains_direction(&self, target_dir: Vec3, tol: f64) -> Option<[f64; 3]> {
        let g = self.solve_gains(target_dir);
        if g.is_finite() && g.x >= -tol && g.y >= -tol && g.z >= -tol {
            Some([g.x.max(0.0), g.y.max(0.0), g.z.max(0.0)])
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeshAuditReport {
    pub vertex_count: usize,
    pub edge_count: usize,
    pub face_count: usize,
    pub euler_characteristic: i64,
    pub is_watertight: bool,
    pub origin_inside: bool,
    pub total_solid_angle_sr: f64,
    pub total_signed_volume: f64,
    pub min_solid_angle_sr: f64,
    pub max_cond_proxy: f64,
    pub boundary_edge_count: usize,
    pub non_manifold_edge_count: usize,
    pub diagnostics_zh: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TetrahedralMesh {
    pub layout: SpeakerLayout,
    pub tetrahedra: Vec<Tetrahedron>,
    pub edge_adjacency: BTreeMap<(u32, u32), Vec<usize>>,
    pub vertex_to_tets: BTreeMap<u32, Vec<usize>>,
    pub checksum_fnv1a: u64,
}

impl TetrahedralMesh {
    pub fn build(layout: &SpeakerLayout, config: &MeshBuildConfig) -> Result<Self, VbapError> {
        config.validate()?;
        layout.validate_for_3d()?;

        let active = layout.active_directional_speakers();
        let n = active.len();
        let pts: Vec<Vec3> = active.iter().map(|s| s.unit_dir).collect();
        let ids: Vec<u32> = active.iter().map(|s| s.id).collect();

        let center = {
            let mut sum = Vec3::zero();
            for p in &pts {
                sum = sum.add(*p);
            }
            sum.scale(1.0 / (n as f64))
        };

        let mut coplanar_check_ok = false;
        let p0 = pts[0];
        let mut ref_plane_n: Option<Vec3> = None;
        for i in 1..n {
            for j in (i + 1)..n {
                let cr = pts[i].sub(p0).cross(pts[j].sub(p0));
                if cr.norm() > config.area_eps {
                    ref_plane_n = Some(cr.scale(1.0 / cr.norm()));
                    break;
                }
            }
            if ref_plane_n.is_some() {
                break;
            }
        }
        if let Some(rn) = ref_plane_n {
            for p in &pts {
                if rn.dot(p.sub(p0)).abs() > config.half_space_tol {
                    coplanar_check_ok = true;
                    break;
                }
            }
        }
        if !coplanar_check_ok {
            return Err(VbapError::CoplanarSpeakers);
        }

        let mut plane_groups: BTreeMap<(i64, i64, i64, i64), (Vec3, BTreeSet<usize>)> =
            BTreeMap::new();

        for i in 0..n {
            for j in (i + 1)..n {
                for k in (j + 1)..n {
                    let e1 = pts[j].sub(pts[i]);
                    let e2 = pts[k].sub(pts[i]);
                    let raw_n = e1.cross(e2);
                    let norm_len = raw_n.norm();
                    if norm_len <= config.area_eps {
                        continue;
                    }
                    let mut normal = raw_n.scale(1.0 / norm_len);
                    let d_ref = normal.dot(pts[i]);

                    let mut pos_count = 0usize;
                    let mut neg_count = 0usize;
                    for (m, pm) in pts.iter().enumerate() {
                        if m == i || m == j || m == k {
                            continue;
                        }
                        let dist = normal.dot(*pm) - d_ref;
                        if dist > config.half_space_tol {
                            pos_count += 1;
                        } else if dist < -config.half_space_tol {
                            neg_count += 1;
                        }
                    }

                    if pos_count > 0 && neg_count > 0 {
                        continue;
                    }

                    if pos_count > 0 {
                        normal = normal.scale(-1.0);
                    }
                    if normal.dot(center.sub(pts[i])) > 0.0 {
                        normal = normal.scale(-1.0);
                    }

                    let d_val = normal.dot(pts[i]);
                    let key = (
                        (normal.x * 10_000.0).round() as i64,
                        (normal.y * 10_000.0).round() as i64,
                        (normal.z * 10_000.0).round() as i64,
                        (d_val * 10_000.0).round() as i64,
                    );

                    let entry = plane_groups
                        .entry(key)
                        .or_insert_with(|| (normal, BTreeSet::new()));
                    for (m, pm) in pts.iter().enumerate() {
                        let dist = (entry.0.dot(*pm) - entry.0.dot(pts[i])).abs();
                        if dist <= config.half_space_tol {
                            entry.1.insert(m);
                        }
                    }
                }
            }
        }

        if plane_groups.is_empty() {
            return Err(VbapError::DegenerateHull);
        }

        let mut raw_triangles: Vec<[usize; 3]> = Vec::new();
        let mut seen_tris: BTreeSet<[usize; 3]> = BTreeSet::new();

        for (normal, vert_set) in plane_groups.values() {
            let verts: Vec<usize> = vert_set.iter().copied().collect();
            if verts.len() < 3 {
                continue;
            }
            let mut face_center = Vec3::zero();
            for &vi in &verts {
                face_center = face_center.add(pts[vi]);
            }
            face_center = face_center.scale(1.0 / (verts.len() as f64));

            let (u_axis, v_axis) = build_tangent_basis(*normal)?;
            let mut ordered: Vec<(f64, usize)> = verts
                .iter()
                .map(|&vi| {
                    let rel = pts[vi].sub(face_center);
                    let ang = rel.dot(v_axis).atan2(rel.dot(u_axis));
                    (ang, vi)
                })
                .collect();
            ordered.sort_by(|a, b| a.0.total_cmp(&b.0));

            let anchor = ordered[0].1;
            for idx in 1..(ordered.len() - 1) {
                let mut b = ordered[idx].1;
                let mut c = ordered[idx + 1].1;
                let tri_n = pts[b].sub(pts[anchor]).cross(pts[c].sub(pts[anchor]));
                if tri_n.norm() <= config.area_eps {
                    continue;
                }
                if tri_n.dot(*normal) < 0.0 {
                    core::mem::swap(&mut b, &mut c);
                }
                let mut canonical = [anchor, b, c];
                canonical.sort();
                if seen_tris.insert(canonical) {
                    raw_triangles.push([anchor, b, c]);
                }
            }
        }

        if raw_triangles.is_empty() {
            return Err(VbapError::DegenerateHull);
        }

        let mut tetrahedra = Vec::with_capacity(raw_triangles.len());
        let mut edge_adjacency: BTreeMap<(u32, u32), Vec<usize>> = BTreeMap::new();
        let mut vertex_to_tets: BTreeMap<u32, Vec<usize>> = BTreeMap::new();

        for (tri_idx, &[a, b, c]) in raw_triangles.iter().enumerate() {
            let pa = pts[a];
            let pb = pts[b];
            let pc = pts[c];
            let ia = ids[a];
            let ib = ids[b];
            let ic = ids[c];

            let basis = Mat3::from_columns(pa, pb, pc);
            let det = basis.determinant();
            let signed_volume = det / 6.0;
            if config.require_origin_inside && signed_volume <= config.area_eps {
                return Err(VbapError::MeshInvariantViolation {
                    detail: format!(
                        "原点不在扬声器凸包内部，面 ({ia}, {ib}, {ic}) 的有向体积为 {signed_volume:.6}。"
                    ),
                });
            }
            let inv_basis = basis.inverse()?;
            let cond_proxy = basis.frobenius_norm() * inv_basis.frobenius_norm();
            if cond_proxy > config.matrix_cond_limit {
                return Err(VbapError::MeshInvariantViolation {
                    detail: format!(
                        "面 ({ia}, {ib}, {ic}) 条件数代理值 {cond_proxy:.2} 超过上限 {:.2}。",
                        config.matrix_cond_limit
                    ),
                });
            }

            let outward_normal = pb.sub(pa).cross(pc.sub(pa)).normalize()?;
            let solid_angle_sr = triangle_solid_angle(pa, pb, pc);
            let centroid_dir = pa.add(pb).add(pc).normalize()?;
            let min_edge_len = pa.distance(pb).min(pb.distance(pc)).min(pc.distance(pa));

            tetrahedra.push(Tetrahedron {
                index: tri_idx,
                speaker_ids: [ia, ib, ic],
                unit_dirs: [pa, pb, pc],
                outward_normal,
                inv_basis,
                signed_volume,
                solid_angle_sr,
                centroid_dir,
                cond_proxy,
                min_edge_len,
            });

            let pairs = [(ia, ib), (ib, ic), (ic, ia)];
            for (u, v) in pairs {
                let edge_key = if u < v { (u, v) } else { (v, u) };
                edge_adjacency.entry(edge_key).or_default().push(tri_idx);
            }
            for vid in [ia, ib, ic] {
                vertex_to_tets.entry(vid).or_default().push(tri_idx);
            }
        }

        let mesh = Self {
            layout: layout.clone(),
            tetrahedra,
            edge_adjacency,
            vertex_to_tets,
            checksum_fnv1a: 0,
        };
        let audit = mesh.audit_invariants();
        if config.require_closed_manifold && !audit.is_watertight {
            return Err(VbapError::MeshInvariantViolation {
                detail: format!(
                    "凸包网格不封闭：边界边 {} 条，非流形边 {} 条。",
                    audit.boundary_edge_count, audit.non_manifold_edge_count
                ),
            });
        }
        if config.require_origin_inside && !audit.origin_inside {
            return Err(VbapError::MeshInvariantViolation {
                detail: String::from("原点未完全处于四面体凸包内部。"),
            });
        }

        let checksum = compute_mesh_checksum(&mesh);
        let mut finalized = mesh;
        finalized.checksum_fnv1a = checksum;
        Ok(finalized)
    }

    pub fn audit_invariants(&self) -> MeshAuditReport {
        let vertex_count = self.vertex_to_tets.len();
        let edge_count = self.edge_adjacency.len();
        let face_count = self.tetrahedra.len();
        let euler_characteristic =
            (vertex_count as i64) - (edge_count as i64) + (face_count as i64);

        let mut boundary_edge_count = 0usize;
        let mut non_manifold_edge_count = 0usize;
        for adj in self.edge_adjacency.values() {
            if adj.len() == 1 {
                boundary_edge_count += 1;
            } else if adj.len() > 2 {
                non_manifold_edge_count += 1;
            }
        }
        let is_watertight = boundary_edge_count == 0 && non_manifold_edge_count == 0;

        let mut total_solid_angle_sr = 0.0;
        let mut total_signed_volume = 0.0;
        let mut min_solid_angle_sr = f64::MAX;
        let mut max_cond_proxy = 0.0_f64;
        let mut origin_inside = true;
        for tet in &self.tetrahedra {
            total_solid_angle_sr += tet.solid_angle_sr;
            total_signed_volume += tet.signed_volume;
            if tet.solid_angle_sr < min_solid_angle_sr {
                min_solid_angle_sr = tet.solid_angle_sr;
            }
            if tet.cond_proxy > max_cond_proxy {
                max_cond_proxy = tet.cond_proxy;
            }
            if tet.signed_volume <= 0.0 {
                origin_inside = false;
            }
        }
        if self.tetrahedra.is_empty() {
            min_solid_angle_sr = 0.0;
        }

        let mut diagnostics_zh = Vec::new();
        if !is_watertight {
            diagnostics_zh.push(format!(
                "网格存在开口或非流形边：边界边 {boundary_edge_count}，非流形边 {non_manifold_edge_count}。"
            ));
        }
        if euler_characteristic != 2 {
            diagnostics_zh.push(format!(
                "欧拉示性数异常：当前为 {euler_characteristic}，封闭球面凸包期望为 2。"
            ));
        }
        let solid_err = (total_solid_angle_sr - 2.0 * TAU).abs();
        if solid_err > 0.05 {
            diagnostics_zh.push(format!(
                "总立体角偏离 4pi：当前 {total_solid_angle_sr:.4} sr，偏差 {solid_err:.4} sr。"
            ));
        }
        if diagnostics_zh.is_empty() {
            diagnostics_zh.push(String::from("四面体凸包网格所有拓扑与几何不变量校验通过。"));
        }

        MeshAuditReport {
            vertex_count,
            edge_count,
            face_count,
            euler_characteristic,
            is_watertight,
            origin_inside,
            total_solid_angle_sr,
            total_signed_volume,
            min_solid_angle_sr,
            max_cond_proxy,
            boundary_edge_count,
            non_manifold_edge_count,
            diagnostics_zh,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NormalizationMode {
    ConstantPower,
    ConstantAmplitude,
    WeightedPower { exponent: f64 },
}

impl NormalizationMode {
    pub fn validate(self) -> Result<(), VbapError> {
        if let Self::WeightedPower { exponent } = self {
            if !exponent.is_finite() || exponent <= 0.0 {
                return Err(VbapError::InvalidNormalizationMode);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PannerConfig {
    pub normalization: NormalizationMode,
    pub min_gain_threshold: f64,
    pub direction_tol: f64,
    pub reference_radius: f64,
    pub enable_distance_attenuation: bool,
    pub spread_ring_points: usize,
    pub allow_nearest_face_fallback: bool,
    pub apply_speaker_trim: bool,
}

impl Default for PannerConfig {
    fn default() -> Self {
        Self {
            normalization: NormalizationMode::ConstantPower,
            min_gain_threshold: DEFAULT_GAIN_EPS,
            direction_tol: 1.0e-7,
            reference_radius: 1.0,
            enable_distance_attenuation: false,
            spread_ring_points: 8,
            allow_nearest_face_fallback: true,
            apply_speaker_trim: false,
        }
    }
}

impl PannerConfig {
    pub fn validate(&self) -> Result<(), VbapError> {
        self.normalization.validate()?;
        if !self.min_gain_threshold.is_finite() || self.min_gain_threshold < 0.0 {
            return Err(VbapError::ConfigOutOfRange {
                field: String::from("min_gain_threshold"),
            });
        }
        if !self.direction_tol.is_finite() || self.direction_tol < 0.0 {
            return Err(VbapError::ConfigOutOfRange {
                field: String::from("direction_tol"),
            });
        }
        if !self.reference_radius.is_finite() || self.reference_radius <= 0.0 {
            return Err(VbapError::ConfigOutOfRange {
                field: String::from("reference_radius"),
            });
        }
        if self.spread_ring_points < 4 || self.spread_ring_points > 64 {
            return Err(VbapError::ConfigOutOfRange {
                field: String::from("spread_ring_points"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanRequest {
    pub target_dir: Vec3,
    pub radius: f64,
    pub spread_deg: f64,
    pub divergence: f64,
}

impl PanRequest {
    pub fn from_spherical(
        azimuth_deg: f64,
        elevation_deg: f64,
        radius: f64,
        spread_deg: f64,
        divergence: f64,
    ) -> Result<Self, VbapError> {
        let pos = Vec3::from_spherical(SphericalCoord::new(azimuth_deg, elevation_deg, radius))?;
        let dir = pos.normalize()?;
        let req = Self {
            target_dir: dir,
            radius,
            spread_deg,
            divergence,
        };
        req.validate()?;
        Ok(req)
    }

    pub fn from_direction(dir: Vec3) -> Result<Self, VbapError> {
        let unit = dir.normalize()?;
        Ok(Self {
            target_dir: unit,
            radius: 1.0,
            spread_deg: 0.0,
            divergence: 0.0,
        })
    }

    pub fn validate(&self) -> Result<Vec3, VbapError> {
        if !self.radius.is_finite() || self.radius <= 0.0 {
            return Err(VbapError::InvalidRadius);
        }
        if !self.spread_deg.is_finite() || self.spread_deg < 0.0 || self.spread_deg > 180.0 {
            return Err(VbapError::InvalidSpread);
        }
        if !self.divergence.is_finite() || self.divergence < 0.0 || self.divergence > 1.0 {
            return Err(VbapError::InvalidDivergence);
        }
        self.target_dir.normalize()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LocalizationMetrics {
    pub l1_sum: f64,
    pub l2_power_sum: f64,
    pub energy_error_db: f64,
    pub velocity_vec: Vec3,
    pub velocity_norm: f64,
    pub velocity_angle_error_deg: f64,
    pub energy_vec: Vec3,
    pub energy_norm: f64,
    pub energy_angle_error_deg: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanResult {
    pub target_dir: Vec3,
    pub primary_tet_index: usize,
    pub primary_speakers: [u32; 3],
    pub gains: BTreeMap<u32, f64>,
    pub active_speaker_count: usize,
    pub used_fallback: bool,
    pub used_mdap_spread: bool,
    pub distance_attenuation: f64,
    pub metrics: LocalizationMetrics,
    pub checksum_fnv1a: u64,
}

#[derive(Clone, Debug)]
pub struct GainSmoother {
    smoothing_coeff: f64,
    state: BTreeMap<u32, f64>,
}

impl GainSmoother {
    pub fn new(smoothing_coeff: f64) -> Result<Self, VbapError> {
        if !smoothing_coeff.is_finite() || !(0.0..=1.0).contains(&smoothing_coeff) {
            return Err(VbapError::ConfigOutOfRange {
                field: String::from("smoothing_coeff"),
            });
        }
        Ok(Self {
            smoothing_coeff,
            state: BTreeMap::new(),
        })
    }

    pub fn update(&mut self, target: &BTreeMap<u32, f64>) -> Result<BTreeMap<u32, f64>, VbapError> {
        let mut all_ids = BTreeSet::new();
        for &id in self.state.keys() {
            all_ids.insert(id);
        }
        for &id in target.keys() {
            all_ids.insert(id);
        }
        let alpha = self.smoothing_coeff;
        let mut out = BTreeMap::new();
        for id in all_ids {
            let prev = self.state.get(&id).copied().unwrap_or(0.0);
            let next = target.get(&id).copied().unwrap_or(0.0);
            if !next.is_finite() || next < 0.0 {
                return Err(VbapError::NegativeGainDetected);
            }
            let smoothed = prev + (next - prev) * alpha;
            if smoothed > 0.0 {
                self.state.insert(id, smoothed);
                out.insert(id, smoothed);
            } else {
                self.state.remove(&id);
            }
        }
        Ok(out)
    }

    pub fn reset(&mut self) {
        self.state.clear();
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrajectoryAuditReport {
    pub sample_count: usize,
    pub fallback_count: usize,
    pub max_energy_error_db: f64,
    pub max_velocity_angle_error_deg: f64,
    pub max_energy_angle_error_deg: f64,
    pub max_gain_jump: f64,
    pub summary_zh: String,
}

#[derive(Clone, Debug)]
pub struct Vbap3dPanner {
    pub mesh: TetrahedralMesh,
    pub config: PannerConfig,
}

impl Vbap3dPanner {
    pub fn new(mesh: TetrahedralMesh, config: PannerConfig) -> Result<Self, VbapError> {
        config.validate()?;
        Ok(Self { mesh, config })
    }

    pub fn from_layout(
        layout: &SpeakerLayout,
        mesh_cfg: &MeshBuildConfig,
        pan_cfg: PannerConfig,
    ) -> Result<Self, VbapError> {
        let mesh = TetrahedralMesh::build(layout, mesh_cfg)?;
        Self::new(mesh, pan_cfg)
    }

    fn solve_single_direction(
        &self,
        unit_dir: Vec3,
    ) -> Result<(usize, [u32; 3], [f64; 3], bool), VbapError> {
        let mut best: Option<(usize, [u32; 3], [f64; 3], f64, f64)> = None;
        for tet in &self.mesh.tetrahedra {
            if let Some(raw_gains) = tet.contains_direction(unit_dir, self.config.direction_tol) {
                let min_g = raw_gains[0].min(raw_gains[1]).min(raw_gains[2]);
                let score_cond = tet.cond_proxy;
                let replace = match best {
                    None => true,
                    Some((_, _, _, prev_min_g, prev_cond)) => {
                        min_g > prev_min_g + 1.0e-12
                            || ((min_g - prev_min_g).abs() <= 1.0e-12 && score_cond < prev_cond)
                    }
                };
                if replace {
                    best = Some((tet.index, tet.speaker_ids, raw_gains, min_g, score_cond));
                }
            }
        }

        if let Some((idx, spks, raw_g, _, _)) = best {
            return Ok((idx, spks, raw_g, false));
        }

        if !self.config.allow_nearest_face_fallback {
            return Err(VbapError::NoValidTetrahedronFound);
        }

        let mut nearest: Option<(usize, [u32; 3], [f64; 3], f64)> = None;
        for tet in &self.mesh.tetrahedra {
            let align = tet.centroid_dir.dot(unit_dir);
            let solved = tet.solve_gains(unit_dir);
            let clamped = [solved.x.max(0.0), solved.y.max(0.0), solved.z.max(0.0)];
            let sum = clamped[0] + clamped[1] + clamped[2];
            let candidate_g = if sum > DEFAULT_EPS {
                clamped
            } else {
                [1.0, 1.0, 1.0]
            };
            let replace = match nearest {
                None => true,
                Some((_, _, _, prev_align)) => align > prev_align,
            };
            if replace {
                nearest = Some((tet.index, tet.speaker_ids, candidate_g, align));
            }
        }

        match nearest {
            Some((idx, spks, g, _)) => Ok((idx, spks, g, true)),
            None => Err(VbapError::NoValidTetrahedronFound),
        }
    }

    fn normalize_gain_map(&self, gains: &mut BTreeMap<u32, f64>) -> Result<(), VbapError> {
        let mut to_remove = Vec::new();
        for (&id, &v) in gains.iter() {
            if !v.is_finite() || v < 0.0 {
                return Err(VbapError::NegativeGainDetected);
            }
            if v <= self.config.min_gain_threshold {
                to_remove.push(id);
            }
        }
        for id in to_remove {
            gains.remove(&id);
        }
        if gains.is_empty() {
            return Err(VbapError::NoValidTriangleFound);
        }

        let scale = match self.config.normalization {
            NormalizationMode::ConstantPower => {
                let p: f64 = gains.values().map(|g| g * g).sum();
                if p <= DEFAULT_EPS {
                    return Err(VbapError::NoValidTriangleFound);
                }
                1.0 / p.sqrt()
            }
            NormalizationMode::ConstantAmplitude => {
                let s: f64 = gains.values().sum();
                if s <= DEFAULT_EPS {
                    return Err(VbapError::NoValidTriangleFound);
                }
                1.0 / s
            }
            NormalizationMode::WeightedPower { exponent } => {
                let w: f64 = gains.values().map(|g| g.powf(exponent)).sum();
                if w <= DEFAULT_EPS {
                    return Err(VbapError::NoValidTriangleFound);
                }
                1.0 / w.powf(1.0 / exponent)
            }
        };

        for v in gains.values_mut() {
            *v *= scale;
        }
        Ok(())
    }

    pub fn pan(&self, req: &PanRequest) -> Result<PanResult, VbapError> {
        let target_dir = req.validate()?;
        let (primary_tet_index, primary_speakers, primary_raw, used_fallback) =
            self.solve_single_direction(target_dir)?;

        let mut accum_gains: BTreeMap<u32, f64> = BTreeMap::new();
        let used_mdap_spread = req.spread_deg > 1.0e-6;

        if !used_mdap_spread {
            for i in 0..3 {
                if primary_raw[i] > 0.0 {
                    *accum_gains.entry(primary_speakers[i]).or_insert(0.0) += primary_raw[i];
                }
            }
        } else {
            let mut center_map: BTreeMap<u32, f64> = BTreeMap::new();
            for i in 0..3 {
                if primary_raw[i] > 0.0 {
                    center_map.insert(primary_speakers[i], primary_raw[i]);
                }
            }
            self.normalize_gain_map(&mut center_map)?;
            for (id, g) in center_map {
                *accum_gains.entry(id).or_insert(0.0) += g * g;
            }

            let (u_axis, v_axis) = build_tangent_basis(target_dir)?;
            let spread_rad = (req.spread_deg * 0.5).to_radians();
            let sin_s = spread_rad.sin();
            let cos_s = spread_rad.cos();
            let count = self.config.spread_ring_points;

            for k in 0..count {
                let phi = TAU * (k as f64) / (count as f64);
                let virt_dir = target_dir
                    .scale(cos_s)
                    .add(u_axis.scale(sin_s * phi.cos()))
                    .add(v_axis.scale(sin_s * phi.sin()))
                    .normalize()?;
                let (_, spks, raw_g, _) = self.solve_single_direction(virt_dir)?;
                let mut vmap: BTreeMap<u32, f64> = BTreeMap::new();
                for i in 0..3 {
                    if raw_g[i] > 0.0 {
                        *vmap.entry(spks[i]).or_insert(0.0) += raw_g[i];
                    }
                }
                self.normalize_gain_map(&mut vmap)?;
                for (id, g) in vmap {
                    *accum_gains.entry(id).or_insert(0.0) += g * g;
                }
            }

            for v in accum_gains.values_mut() {
                *v = v.sqrt();
            }
        }

        if req.divergence > 0.0 {
            let active_list = self.mesh.layout.active_directional_speakers();
            let omni_val = 1.0 / (active_list.len() as f64).sqrt();
            let mut blended = BTreeMap::new();
            let div = req.divergence;
            for spk in active_list {
                let g_dir = accum_gains.get(&spk.id).copied().unwrap_or(0.0);
                let g_mix = (1.0 - div) * g_dir * g_dir + div * omni_val * omni_val;
                if g_mix > 0.0 {
                    blended.insert(spk.id, g_mix.sqrt());
                }
            }
            accum_gains = blended;
        }

        if self.config.apply_speaker_trim {
            for (&id, v) in accum_gains.iter_mut() {
                if let Some(node) = self.mesh.layout.get(id) {
                    *v *= node.trim_linear();
                }
            }
        }

        self.normalize_gain_map(&mut accum_gains)?;

        let distance_attenuation = if self.config.enable_distance_attenuation {
            let ratio = self.config.reference_radius / req.radius;
            ratio.clamp(0.0, 2.0)
        } else {
            1.0
        };

        let metrics = self.compute_localization_metrics(target_dir, &accum_gains)?;

        if (distance_attenuation - 1.0).abs() > DEFAULT_EPS {
            for v in accum_gains.values_mut() {
                *v *= distance_attenuation;
            }
        }

        let active_speaker_count = accum_gains.len();
        let checksum_fnv1a = compute_pan_checksum(target_dir, primary_tet_index, &accum_gains);

        Ok(PanResult {
            target_dir,
            primary_tet_index,
            primary_speakers,
            gains: accum_gains,
            active_speaker_count,
            used_fallback,
            used_mdap_spread,
            distance_attenuation,
            metrics,
            checksum_fnv1a,
        })
    }

    pub fn compute_localization_metrics(
        &self,
        target_dir: Vec3,
        gains: &BTreeMap<u32, f64>,
    ) -> Result<LocalizationMetrics, VbapError> {
        let mut l1_sum = 0.0;
        let mut l2_power_sum = 0.0;
        let mut vel_num = Vec3::zero();
        let mut eng_num = Vec3::zero();

        for (&id, &g) in gains {
            if !g.is_finite() || g < 0.0 {
                return Err(VbapError::NegativeGainDetected);
            }
            let spk = self
                .mesh
                .layout
                .get(id)
                .ok_or(VbapError::SpeakerNotFound { id })?;
            let g2 = g * g;
            l1_sum += g;
            l2_power_sum += g2;
            vel_num = vel_num.add(spk.unit_dir.scale(g));
            eng_num = eng_num.add(spk.unit_dir.scale(g2));
        }

        let velocity_vec = if l1_sum > DEFAULT_EPS {
            vel_num.scale(1.0 / l1_sum)
        } else {
            Vec3::zero()
        };
        let energy_vec = if l2_power_sum > DEFAULT_EPS {
            eng_num.scale(1.0 / l2_power_sum)
        } else {
            Vec3::zero()
        };

        let velocity_norm = velocity_vec.norm();
        let energy_norm = energy_vec.norm();
        let velocity_angle_error_deg = if velocity_norm > DEFAULT_EPS {
            velocity_vec.angle_between_rad(target_dir)?.to_degrees()
        } else {
            0.0
        };
        let energy_angle_error_deg = if energy_norm > DEFAULT_EPS {
            energy_vec.angle_between_rad(target_dir)?.to_degrees()
        } else {
            0.0
        };
        let energy_error_db = if l2_power_sum > DEFAULT_EPS {
            10.0 * l2_power_sum.log10()
        } else {
            -120.0
        };

        Ok(LocalizationMetrics {
            l1_sum,
            l2_power_sum,
            energy_error_db,
            velocity_vec,
            velocity_norm,
            velocity_angle_error_deg,
            energy_vec,
            energy_norm,
            energy_angle_error_deg,
        })
    }

    pub fn audit_trajectory(
        &self,
        requests: &[PanRequest],
    ) -> Result<TrajectoryAuditReport, VbapError> {
        let mut fallback_count = 0usize;
        let mut max_energy_error_db = 0.0_f64;
        let mut max_velocity_angle_error_deg = 0.0_f64;
        let mut max_energy_angle_error_deg = 0.0_f64;
        let mut max_gain_jump = 0.0_f64;
        let mut prev_gains: Option<BTreeMap<u32, f64>> = None;

        for req in requests {
            let res = self.pan(req)?;
            if res.used_fallback {
                fallback_count += 1;
            }
            let e_err = res.metrics.energy_error_db.abs();
            if e_err > max_energy_error_db {
                max_energy_error_db = e_err;
            }
            if res.metrics.velocity_angle_error_deg > max_velocity_angle_error_deg {
                max_velocity_angle_error_deg = res.metrics.velocity_angle_error_deg;
            }
            if res.metrics.energy_angle_error_deg > max_energy_angle_error_deg {
                max_energy_angle_error_deg = res.metrics.energy_angle_error_deg;
            }
            if let Some(prev) = &prev_gains {
                let mut ids = BTreeSet::new();
                for &id in prev.keys() {
                    ids.insert(id);
                }
                for &id in res.gains.keys() {
                    ids.insert(id);
                }
                for id in ids {
                    let g0 = prev.get(&id).copied().unwrap_or(0.0);
                    let g1 = res.gains.get(&id).copied().unwrap_or(0.0);
                    let diff = (g1 - g0).abs();
                    if diff > max_gain_jump {
                        max_gain_jump = diff;
                    }
                }
            }
            prev_gains = Some(res.gains);
        }

        let sample_count = requests.len();
        let summary_zh = format!(
            "轨迹审计完成：采样 {sample_count} 点，回退 {fallback_count} 次，最大能量偏差 {max_energy_error_db:.4} dB，最大速度矢量角误差 {max_velocity_angle_error_deg:.2}°，最大能量矢量角误差 {max_energy_angle_error_deg:.2}°，最大单步增益跳变 {max_gain_jump:.4}。"
        );

        Ok(TrajectoryAuditReport {
            sample_count,
            fallback_count,
            max_energy_error_db,
            max_velocity_angle_error_deg,
            max_energy_angle_error_deg,
            max_gain_jump,
            summary_zh,
        })
    }

    pub fn format_summary_zh(&self, res: &PanResult) -> String {
        let [s0, s1, s2] = res.primary_speakers;
        let mode = if res.used_mdap_spread {
            "MDAP 扩展"
        } else if res.used_fallback {
            "最近面回退"
        } else {
            "精确四面体"
        };
        format!(
            "声像解算完成：模式={mode}，主单元=#{} [{s0},{s1},{s2}]，激活扬声器={}，L2功率={:.4}，能量偏差={:.4} dB，校验和={:#018x}。",
            res.primary_tet_index,
            res.active_speaker_count,
            res.metrics.l2_power_sum,
            res.metrics.energy_error_db,
            res.checksum_fnv1a
        )
    }
}

pub fn build_tangent_basis(normal: Vec3) -> Result<(Vec3, Vec3), VbapError> {
    let n = normal.normalize()?;
    let seed = if n.z.abs() < 0.9 {
        Vec3::new(0.0, 0.0, 1.0)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let u = seed.cross(n).normalize()?;
    let v = n.cross(u).normalize()?;
    Ok((u, v))
}

pub fn triangle_solid_angle(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let na = a.norm();
    let nb = b.norm();
    let nc = c.norm();
    if na <= DEFAULT_EPS || nb <= DEFAULT_EPS || nc <= DEFAULT_EPS {
        return 0.0;
    }
    let num = a.dot(b.cross(c)).abs();
    let den = na * nb * nc + a.dot(b) * nc + b.dot(c) * na + c.dot(a) * nb;
    2.0 * num.atan2(den).max(0.0).min(PI)
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_mesh_checksum(mesh: &TetrahedralMesh) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv1a_update(h, mesh.layout.name.as_bytes());
    h = fnv1a_update(h, &(mesh.tetrahedra.len() as u64).to_le_bytes());
    for tet in &mesh.tetrahedra {
        for &id in &tet.speaker_ids {
            h = fnv1a_update(h, &id.to_le_bytes());
        }
        h = fnv1a_update(h, &tet.signed_volume.to_bits().to_le_bytes());
    }
    h
}

fn compute_pan_checksum(target_dir: Vec3, tet_index: usize, gains: &BTreeMap<u32, f64>) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv1a_update(h, &target_dir.x.to_bits().to_le_bytes());
    h = fnv1a_update(h, &target_dir.y.to_bits().to_le_bytes());
    h = fnv1a_update(h, &target_dir.z.to_bits().to_le_bytes());
    h = fnv1a_update(h, &(tet_index as u64).to_le_bytes());
    for (&id, &g) in gains {
        h = fnv1a_update(h, &id.to_le_bytes());
        h = fnv1a_update(h, &g.to_bits().to_le_bytes());
    }
    h
}

#[cfg(test)]
mod tests;
