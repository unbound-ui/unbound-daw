use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SPEAKER_COUNT: usize = 2;
const MAX_SPEAKER_COUNT: usize = 64;
const MAX_BATCH_SOURCES: usize = 128;
const MIN_ROLLOFF_DB: f64 = 0.5;
const MAX_ROLLOFF_DB: f64 = 24.0;
const DEFAULT_ROLLOFF_DB: f64 = 6.0;
const MIN_BLUR_RADIUS: f64 = 0.0;
const MAX_BLUR_RADIUS: f64 = 100.0;
const MIN_RELATIVE_BLUR: f64 = 0.0;
const MAX_RELATIVE_BLUR: f64 = 10.0;
const DEFAULT_RELATIVE_BLUR: f64 = 0.1;
const MIN_SPEAKER_WEIGHT: f64 = 0.0;
const MAX_SPEAKER_WEIGHT: f64 = 10.0;
const MIN_NORM_EXPONENT: f64 = 1.0;
const MAX_NORM_EXPONENT: f64 = 4.0;
const MIN_DISTANCE_SCALE: f64 = 1e-4;
const MAX_DISTANCE_SCALE: f64 = 1e4;
const EPSILON: f64 = 1e-12;
const HULL_EPSILON: f64 = 1e-9;
const DENORMAL_THRESHOLD: f64 = 1e-20;
const DB_PER_DOUBLING_FACTOR: f64 = 6.020599913279624;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DbapError {
    TooFewSpeakers { found: usize, minimum: usize },
    TooManySpeakers { found: usize, maximum: usize },
    DuplicateSpeakerId { speaker_id: u32 },
    NonFiniteValue { field_zh: &'static str },
    InvalidRolloffDb { value_millidb: i64 },
    InvalidSpatialBlur { reason_zh: &'static str },
    InvalidSpeakerWeight { speaker_id: u32 },
    ZeroTotalSpeakerWeight,
    DegenerateSpeakerLayout { reason_zh: &'static str },
    InvalidNormExponent,
    InvalidConvexHullPolicy { reason_zh: &'static str },
    InvalidSourceCount { found: usize, maximum: usize },
    InvalidDistanceScale,
    SpeakerNotFound { speaker_id: u32 },
    InvalidGainClamp,
    InvalidSmoothingFactor,
    InvalidSpreadValue,
}

impl DbapError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::TooFewSpeakers { .. } => "DBAP-E001",
            Self::TooManySpeakers { .. } => "DBAP-E002",
            Self::DuplicateSpeakerId { .. } => "DBAP-E003",
            Self::NonFiniteValue { .. } => "DBAP-E004",
            Self::InvalidRolloffDb { .. } => "DBAP-E005",
            Self::InvalidSpatialBlur { .. } => "DBAP-E006",
            Self::InvalidSpeakerWeight { .. } => "DBAP-E007",
            Self::ZeroTotalSpeakerWeight => "DBAP-E008",
            Self::DegenerateSpeakerLayout { .. } => "DBAP-E009",
            Self::InvalidNormExponent => "DBAP-E010",
            Self::InvalidConvexHullPolicy { .. } => "DBAP-E011",
            Self::InvalidSourceCount { .. } => "DBAP-E012",
            Self::InvalidDistanceScale => "DBAP-E013",
            Self::SpeakerNotFound { .. } => "DBAP-E014",
            Self::InvalidGainClamp => "DBAP-E015",
            Self::InvalidSmoothingFactor => "DBAP-E016",
            Self::InvalidSpreadValue => "DBAP-E017",
        }
    }

    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::TooFewSpeakers { .. } => "可用扬声器数量不足，至少需要两个启用的扬声器节点",
            Self::TooManySpeakers { .. } => "扬声器数量超出声像规范支持的最大通道上限",
            Self::DuplicateSpeakerId { .. } => "扬声器布局中存在重复的通道编号",
            Self::NonFiniteValue { .. } => "输入坐标或声学参数包含非有限数值（空值或无穷大）",
            Self::InvalidRolloffDb { .. } => "距离滚降分贝超出允许范围（半个分贝至二十四分贝）",
            Self::InvalidSpatialBlur { .. } => "空间模糊半径参数无效或超出合理物理边界",
            Self::InvalidSpeakerWeight { .. } => "扬声器个体权重无效，必须为非负有限数值且不超上限",
            Self::ZeroTotalSpeakerWeight => "所有启用扬声器的总权重为零，无法归一化分配声像",
            Self::DegenerateSpeakerLayout { .. } => {
                "扬声器坐标集退化为重合点，无法建立有效空间基线"
            }
            Self::InvalidNormExponent => "广义归一化指数非法，必须位于一至四的闭区间内",
            Self::InvalidConvexHullPolicy { .. } => {
                "凸包外延保护策略参数非法，请检查过渡半径与衰减上限"
            }
            Self::InvalidSourceCount { .. } => "批处理声源数量为空或超出单帧最大并发声源上限",
            Self::InvalidDistanceScale => "距离缩放系数必须为正有限数值且处于合理范围",
            Self::SpeakerNotFound { .. } => "未在当前非规则扬声器布局中找到指定通道编号",
            Self::InvalidGainClamp => "最小增益下限或声源增益幅值非法",
            Self::InvalidSmoothingFactor => "增益平滑系数必须位于零到一的闭区间内",
            Self::InvalidSpreadValue => "声源空间扩散系数必须位于零到一的闭区间内",
        }
    }
}

impl fmt::Display for DbapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFewSpeakers { found, minimum } => {
                write!(
                    f,
                    "{}：当前仅发现 {} 个，至少需要 {} 个",
                    self.message_zh(),
                    found,
                    minimum
                )
            }
            Self::TooManySpeakers { found, maximum } => {
                write!(
                    f,
                    "{}：当前为 {} 个，允许上限为 {} 个",
                    self.message_zh(),
                    found,
                    maximum
                )
            }
            Self::DuplicateSpeakerId { speaker_id }
            | Self::InvalidSpeakerWeight { speaker_id }
            | Self::SpeakerNotFound { speaker_id } => {
                write!(f, "{}：通道编号 {}", self.message_zh(), speaker_id)
            }
            Self::NonFiniteValue { field_zh } => {
                write!(f, "{}：字段为「{}」", self.message_zh(), field_zh)
            }
            Self::InvalidRolloffDb { value_millidb } => {
                write!(
                    f,
                    "{}：千分之一分贝值为 {}",
                    self.message_zh(),
                    value_millidb
                )
            }
            Self::InvalidSpatialBlur { reason_zh }
            | Self::DegenerateSpeakerLayout { reason_zh }
            | Self::InvalidConvexHullPolicy { reason_zh } => {
                write!(f, "{}：{}", self.message_zh(), reason_zh)
            }
            Self::InvalidSourceCount { found, maximum } => {
                write!(
                    f,
                    "{}：当前为 {}，允许上限为 {}",
                    self.message_zh(),
                    found,
                    maximum
                )
            }
            _ => write!(f, "{}", self.message_zh()),
        }
    }
}

impl Error for DbapError {}

pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD || value == 0.0 {
        0.0
    } else {
        value
    }
}

pub fn check_finite(value: f64, field_zh: &'static str) -> Result<f64, DbapError> {
    if !value.is_finite() {
        return Err(DbapError::NonFiniteValue { field_zh });
    }
    Ok(sanitize_f64(value))
}

pub fn rolloff_db_to_exponent(rolloff_db: f64) -> Result<f64, DbapError> {
    let cleaned = check_finite(rolloff_db, "滚降分贝")?;
    if !(MIN_ROLLOFF_DB..=MAX_ROLLOFF_DB).contains(&cleaned) {
        return Err(DbapError::InvalidRolloffDb {
            value_millidb: (cleaned * 1000.0).round() as i64,
        });
    }
    Ok(sanitize_f64(cleaned / DB_PER_DOUBLING_FACTOR))
}

pub fn exponent_to_rolloff_db(exponent: f64) -> Result<f64, DbapError> {
    let cleaned = check_finite(exponent, "滚降指数")?;
    let db = sanitize_f64(cleaned * DB_PER_DOUBLING_FACTOR);
    if !(MIN_ROLLOFF_DB..=MAX_ROLLOFF_DB).contains(&db) {
        return Err(DbapError::InvalidRolloffDb {
            value_millidb: (db * 1000.0).round() as i64,
        });
    }
    Ok(db)
}

pub fn linear_gain_to_db(gain: f64) -> f64 {
    let c = sanitize_f64(gain);
    if c <= 1e-10 {
        -200.0
    } else {
        sanitize_f64(20.0 * c.log10())
    }
}

pub fn db_to_linear_gain(db: f64) -> f64 {
    let c = sanitize_f64(db);
    if c <= -200.0 {
        0.0
    } else {
        sanitize_f64(10.0_f64.powf(c / 20.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DbapDimension {
    Planar2D,
    Spatial3D,
}

impl DbapDimension {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Planar2D => "二维平面非规则布局",
            Self::Spatial3D => "三维立体非规则布局",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ElevationLayer {
    Floor,
    EarLevel,
    Overhead,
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

    pub fn new_2d(x: f64, y: f64) -> Self {
        Self { x, y, z: 0.0 }
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    fn cleaned(x: f64, y: f64, z: f64) -> Self {
        Self {
            x: sanitize_f64(x),
            y: sanitize_f64(y),
            z: sanitize_f64(z),
        }
    }

    pub fn validate(&self, field_zh: &'static str) -> Result<Self, DbapError> {
        Ok(Self {
            x: check_finite(self.x, field_zh)?,
            y: check_finite(self.y, field_zh)?,
            z: check_finite(self.z, field_zh)?,
        })
    }

    pub fn project_dimension(self, dim: DbapDimension) -> Self {
        match dim {
            DbapDimension::Planar2D => Self::cleaned(self.x, self.y, 0.0),
            DbapDimension::Spatial3D => Self::cleaned(self.x, self.y, self.z),
        }
    }

    pub fn add(self, other: Self) -> Self {
        Self::cleaned(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    pub fn sub(self, other: Self) -> Self {
        Self::cleaned(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    pub fn scale(self, factor: f64) -> Self {
        Self::cleaned(self.x * factor, self.y * factor, self.z * factor)
    }

    pub fn dot(self, other: Self) -> f64 {
        sanitize_f64(self.x * other.x + self.y * other.y + self.z * other.z)
    }

    pub fn cross(self, other: Self) -> Self {
        Self::cleaned(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    pub fn norm(self) -> f64 {
        sanitize_f64(self.dot(self).sqrt())
    }

    pub fn distance_sq(self, other: Self, dim: DbapDimension) -> f64 {
        let (dx, dy) = (self.x - other.x, self.y - other.y);
        match dim {
            DbapDimension::Planar2D => sanitize_f64(dx * dx + dy * dy),
            DbapDimension::Spatial3D => {
                let dz = self.z - other.z;
                sanitize_f64(dx * dx + dy * dy + dz * dz)
            }
        }
    }

    pub fn distance(self, other: Self, dim: DbapDimension) -> f64 {
        sanitize_f64(self.distance_sq(other, dim).sqrt())
    }

    pub fn normalized(self) -> Option<Self> {
        let len = self.norm();
        if len <= EPSILON {
            None
        } else {
            Some(self.scale(1.0 / len))
        }
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        let u = t.clamp(0.0, 1.0);
        Self::cleaned(
            self.x + (other.x - self.x) * u,
            self.y + (other.y - self.y) * u,
            self.z + (other.z - self.z) * u,
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerNode {
    pub speaker_id: u32,
    pub position: Vec3,
    pub weight: f64,
    pub enabled: bool,
    pub elevation_layer: ElevationLayer,
    pub label_zh: String,
}

impl SpeakerNode {
    pub fn new(speaker_id: u32, position: Vec3, label_zh: &str) -> Self {
        let elevation_layer = if position.z < -0.25 {
            ElevationLayer::Floor
        } else if position.z > 0.25 {
            ElevationLayer::Overhead
        } else {
            ElevationLayer::EarLevel
        };
        Self {
            speaker_id,
            position,
            weight: 1.0,
            enabled: true,
            elevation_layer,
            label_zh: label_zh.to_string(),
        }
    }

    pub fn with_weight(mut self, weight: f64) -> Self {
        self.weight = weight;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutGeometryStats {
    pub active_speaker_count: usize,
    pub centroid: Vec3,
    pub weighted_centroid: Vec3,
    pub mean_radius: f64,
    pub min_spacing: f64,
    pub max_spacing: f64,
    pub asymmetry_index: f64,
    pub total_weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerLayout {
    pub dimension: DbapDimension,
    pub layout_name_zh: String,
    pub speakers: BTreeMap<u32, SpeakerNode>,
}

impl SpeakerLayout {
    pub fn new(dimension: DbapDimension, layout_name_zh: &str) -> Self {
        Self {
            dimension,
            layout_name_zh: layout_name_zh.to_string(),
            speakers: BTreeMap::new(),
        }
    }

    pub fn from_nodes(
        dimension: DbapDimension,
        layout_name_zh: &str,
        nodes: Vec<SpeakerNode>,
    ) -> Result<Self, DbapError> {
        let mut layout = Self::new(dimension, layout_name_zh);
        for node in nodes {
            if layout.speakers.contains_key(&node.speaker_id) {
                return Err(DbapError::DuplicateSpeakerId {
                    speaker_id: node.speaker_id,
                });
            }
            layout.speakers.insert(node.speaker_id, node);
        }
        layout.validate()?;
        Ok(layout)
    }

    fn build_preset(dimension: DbapDimension, name: &str, nodes: Vec<SpeakerNode>) -> Self {
        match Self::from_nodes(dimension, name, nodes) {
            Ok(layout) => layout,
            Err(_) => Self::new(dimension, name),
        }
    }

    pub fn set_speaker_enabled(&mut self, speaker_id: u32, enabled: bool) -> Result<(), DbapError> {
        match self.speakers.get_mut(&speaker_id) {
            Some(node) => {
                node.enabled = enabled;
                Ok(())
            }
            None => Err(DbapError::SpeakerNotFound { speaker_id }),
        }
    }

    pub fn set_speaker_weight(&mut self, speaker_id: u32, weight: f64) -> Result<(), DbapError> {
        let w = check_finite(weight, "扬声器权重")?;
        if !(MIN_SPEAKER_WEIGHT..=MAX_SPEAKER_WEIGHT).contains(&w) {
            return Err(DbapError::InvalidSpeakerWeight { speaker_id });
        }
        match self.speakers.get_mut(&speaker_id) {
            Some(node) => {
                node.weight = w;
                Ok(())
            }
            None => Err(DbapError::SpeakerNotFound { speaker_id }),
        }
    }

    pub fn active_speakers(&self) -> Vec<&SpeakerNode> {
        self.speakers.values().filter(|s| s.enabled).collect()
    }

    pub fn validate(&self) -> Result<(), DbapError> {
        if self.speakers.len() > MAX_SPEAKER_COUNT {
            return Err(DbapError::TooManySpeakers {
                found: self.speakers.len(),
                maximum: MAX_SPEAKER_COUNT,
            });
        }
        let mut active_positions = Vec::new();
        let mut total_weight = 0.0_f64;
        for node in self.speakers.values() {
            let pos = node.position.validate("扬声器坐标")?;
            let w = check_finite(node.weight, "扬声器权重")?;
            if !(MIN_SPEAKER_WEIGHT..=MAX_SPEAKER_WEIGHT).contains(&w) {
                return Err(DbapError::InvalidSpeakerWeight {
                    speaker_id: node.speaker_id,
                });
            }
            if node.enabled {
                total_weight += w;
                active_positions.push(pos.project_dimension(self.dimension));
            }
        }
        if active_positions.len() < MIN_SPEAKER_COUNT {
            return Err(DbapError::TooFewSpeakers {
                found: active_positions.len(),
                minimum: MIN_SPEAKER_COUNT,
            });
        }
        if total_weight <= EPSILON {
            return Err(DbapError::ZeroTotalSpeakerWeight);
        }
        let mut max_pair_dist = 0.0_f64;
        for i in 0..active_positions.len() {
            for j in (i + 1)..active_positions.len() {
                max_pair_dist = max_pair_dist
                    .max(active_positions[i].distance(active_positions[j], self.dimension));
            }
        }
        if max_pair_dist <= HULL_EPSILON {
            return Err(DbapError::DegenerateSpeakerLayout {
                reason_zh: "所有启用扬声器几乎位于同一坐标点",
            });
        }
        Ok(())
    }

    pub fn geometry_stats(&self) -> Result<LayoutGeometryStats, DbapError> {
        self.validate()?;
        let active = self.active_speakers();
        let count = active.len() as f64;
        let (mut sum_pos, mut weighted_pos, mut total_weight) =
            (Vec3::zero(), Vec3::zero(), 0.0_f64);
        for node in &active {
            let p = node.position.project_dimension(self.dimension);
            sum_pos = sum_pos.add(p);
            weighted_pos = weighted_pos.add(p.scale(node.weight));
            total_weight += node.weight;
        }
        let centroid = sum_pos.scale(1.0 / count);
        let weighted_centroid = weighted_pos.scale(1.0 / total_weight);
        let radii: Vec<f64> = active
            .iter()
            .map(|n| {
                n.position
                    .project_dimension(self.dimension)
                    .distance(centroid, self.dimension)
            })
            .collect();
        let mean_radius = sanitize_f64(radii.iter().sum::<f64>() / count);
        let variance = radii
            .iter()
            .map(|r| (*r - mean_radius).powi(2))
            .sum::<f64>()
            / count;
        let asymmetry_index = if mean_radius > EPSILON {
            sanitize_f64(variance.sqrt() / mean_radius)
        } else {
            0.0
        };
        let (mut min_spacing, mut max_spacing) = (f64::MAX, 0.0_f64);
        for i in 0..active.len() {
            let pi = active[i].position.project_dimension(self.dimension);
            for j in (i + 1)..active.len() {
                let d = pi.distance(
                    active[j].position.project_dimension(self.dimension),
                    self.dimension,
                );
                min_spacing = min_spacing.min(d);
                max_spacing = max_spacing.max(d);
            }
        }
        Ok(LayoutGeometryStats {
            active_speaker_count: active.len(),
            centroid,
            weighted_centroid,
            mean_radius,
            min_spacing: if min_spacing == f64::MAX {
                0.0
            } else {
                sanitize_f64(min_spacing)
            },
            max_spacing: sanitize_f64(max_spacing),
            asymmetry_index,
            total_weight: sanitize_f64(total_weight),
        })
    }

    pub fn preset_irregular_gallery_2d() -> Self {
        Self::build_preset(
            DbapDimension::Planar2D,
            "非规则展厅六声道平面布局",
            vec![
                SpeakerNode::new(1, Vec3::new_2d(-3.2, 2.8), "展厅前左柱"),
                SpeakerNode::new(2, Vec3::new_2d(0.6, 3.6), "展厅偏右顶墙"),
                SpeakerNode::new(3, Vec3::new_2d(4.4, 1.1), "展厅右侧壁"),
                SpeakerNode::new(4, Vec3::new_2d(2.5, -2.9), "展厅后右角"),
                SpeakerNode::new(5, Vec3::new_2d(-1.4, -2.1), "展厅后中区"),
                SpeakerNode::new(6, Vec3::new_2d(-4.1, -0.4), "展厅左走廊"),
            ],
        )
    }

    pub fn preset_l_shaped_room_2d() -> Self {
        Self::build_preset(
            DbapDimension::Planar2D,
            "拐角非凸房间五声道布局",
            vec![
                SpeakerNode::new(1, Vec3::new_2d(-3.0, 3.0), "主区西北角"),
                SpeakerNode::new(2, Vec3::new_2d(1.0, 3.0), "主区东北角"),
                SpeakerNode::new(3, Vec3::new_2d(1.0, 0.0), "内折拐角"),
                SpeakerNode::new(4, Vec3::new_2d(5.0, -2.5), "延伸翼东南角"),
                SpeakerNode::new(5, Vec3::new_2d(-3.0, -2.5), "主区西南角"),
            ],
        )
    }

    pub fn preset_regular_quad_2d() -> Self {
        Self::build_preset(
            DbapDimension::Planar2D,
            "标准四声道方形布局",
            vec![
                SpeakerNode::new(1, Vec3::new_2d(-2.0, 2.0), "前左"),
                SpeakerNode::new(2, Vec3::new_2d(2.0, 2.0), "前右"),
                SpeakerNode::new(3, Vec3::new_2d(2.0, -2.0), "后右"),
                SpeakerNode::new(4, Vec3::new_2d(-2.0, -2.0), "后左"),
            ],
        )
    }

    pub fn preset_irregular_dome_3d() -> Self {
        Self::build_preset(
            DbapDimension::Spatial3D,
            "非对称三维穹顶十声道布局",
            vec![
                SpeakerNode::new(1, Vec3::new(-3.4, 2.5, 0.0), "底层前左"),
                SpeakerNode::new(2, Vec3::new(0.4, 3.2, 0.1), "底层偏右中置"),
                SpeakerNode::new(3, Vec3::new(3.9, 1.4, -0.1), "底层前右"),
                SpeakerNode::new(4, Vec3::new(2.8, -2.6, 0.0), "底层后右"),
                SpeakerNode::new(5, Vec3::new(-2.1, -3.1, 0.0), "底层后左"),
                SpeakerNode::new(6, Vec3::new(-3.8, -0.3, 0.2), "底层左翼"),
                SpeakerNode::new(7, Vec3::new(-1.9, 1.6, 2.6), "顶层前左"),
                SpeakerNode::new(8, Vec3::new(2.2, 1.2, 2.9), "顶层前右"),
                SpeakerNode::new(9, Vec3::new(1.5, -1.8, 2.4), "顶层后右"),
                SpeakerNode::new(10, Vec3::new(-1.6, -1.4, 2.7), "顶层后左"),
            ],
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RolloffPreset {
    Diffuse3dB,
    FreeField6dB,
    Focused9dB,
    Spotlight12dB,
    CustomDb(f64),
}

impl RolloffPreset {
    pub fn rolloff_db(self) -> f64 {
        match self {
            Self::Diffuse3dB => 3.0,
            Self::FreeField6dB => 6.0,
            Self::Focused9dB => 9.0,
            Self::Spotlight12dB => 12.0,
            Self::CustomDb(v) => v,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BlurMode {
    AbsoluteMeters(f64),
    RelativeToMeanRadius(f64),
}

impl BlurMode {
    pub fn validate(self) -> Result<(), DbapError> {
        match self {
            Self::AbsoluteMeters(r) => {
                let c = check_finite(r, "绝对模糊半径")?;
                if !(MIN_BLUR_RADIUS..=MAX_BLUR_RADIUS).contains(&c) {
                    return Err(DbapError::InvalidSpatialBlur {
                        reason_zh: "绝对空间模糊半径必须位于零至一百米之间",
                    });
                }
                Ok(())
            }
            Self::RelativeToMeanRadius(ratio) => {
                let c = check_finite(ratio, "相对模糊比例")?;
                if !(MIN_RELATIVE_BLUR..=MAX_RELATIVE_BLUR).contains(&c) {
                    return Err(DbapError::InvalidSpatialBlur {
                        reason_zh: "相对空间模糊比例必须位于零至十倍平均半径之间",
                    });
                }
                Ok(())
            }
        }
    }

    pub fn resolve_radius(self, mean_radius: f64) -> f64 {
        match self {
            Self::AbsoluteMeters(r) => sanitize_f64(r.max(0.0)),
            Self::RelativeToMeanRadius(ratio) => sanitize_f64((ratio * mean_radius).max(0.0)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NormalizationLaw {
    EqualPower,
    EqualAmplitude,
    HybridExponent(f64),
}

impl NormalizationLaw {
    pub fn exponent_p(self) -> Result<f64, DbapError> {
        match self {
            Self::EqualPower => Ok(2.0),
            Self::EqualAmplitude => Ok(1.0),
            Self::HybridExponent(p) => {
                let c = check_finite(p, "归一化指数")?;
                if !(MIN_NORM_EXPONENT..=MAX_NORM_EXPONENT).contains(&c) {
                    return Err(DbapError::InvalidNormExponent);
                }
                Ok(c)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConvexHullGuardPolicy {
    Unclamped,
    ClampToHullBoundary,
    SoftRollOffProjection {
        transition_radius: f64,
        boundary_blend: f64,
    },
    AttenuatedExtrapolation {
        outer_rolloff_db: f64,
        max_attenuation_db: f64,
    },
}

impl ConvexHullGuardPolicy {
    pub fn validate(self) -> Result<(), DbapError> {
        match self {
            Self::Unclamped | Self::ClampToHullBoundary => Ok(()),
            Self::SoftRollOffProjection {
                transition_radius,
                boundary_blend,
            } => {
                let tr = check_finite(transition_radius, "外延过渡半径")?;
                let bb = check_finite(boundary_blend, "边界混合比例")?;
                if tr <= EPSILON {
                    return Err(DbapError::InvalidConvexHullPolicy {
                        reason_zh: "软过渡投影的过渡半径必须大于零",
                    });
                }
                if !(0.0..=1.0).contains(&bb) {
                    return Err(DbapError::InvalidConvexHullPolicy {
                        reason_zh: "边界混合比例必须位于零至一之间",
                    });
                }
                Ok(())
            }
            Self::AttenuatedExtrapolation {
                outer_rolloff_db,
                max_attenuation_db,
            } => {
                let or = check_finite(outer_rolloff_db, "外延衰减滚降分贝")?;
                let ma = check_finite(max_attenuation_db, "最大外延衰减分贝")?;
                if !(MIN_ROLLOFF_DB..=MAX_ROLLOFF_DB).contains(&or) {
                    return Err(DbapError::InvalidConvexHullPolicy {
                        reason_zh: "外延衰减滚降分贝超出允许范围",
                    });
                }
                if !(0.0..=96.0).contains(&ma) {
                    return Err(DbapError::InvalidConvexHullPolicy {
                        reason_zh: "最大外延衰减分贝必须位于零至九十六分贝之间",
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DbapConfig {
    pub rolloff_db: f64,
    pub blur_mode: BlurMode,
    pub spread_scale: f64,
    pub normalization_law: NormalizationLaw,
    pub hull_policy: ConvexHullGuardPolicy,
    pub distance_scale: f64,
    pub min_gain_floor: f64,
}

impl Default for DbapConfig {
    fn default() -> Self {
        Self {
            rolloff_db: DEFAULT_ROLLOFF_DB,
            blur_mode: BlurMode::RelativeToMeanRadius(DEFAULT_RELATIVE_BLUR),
            spread_scale: 1.0,
            normalization_law: NormalizationLaw::EqualPower,
            hull_policy: ConvexHullGuardPolicy::ClampToHullBoundary,
            distance_scale: 1.0,
            min_gain_floor: 0.0,
        }
    }
}

impl DbapConfig {
    pub fn validate(&self) -> Result<(), DbapError> {
        let _ = rolloff_db_to_exponent(self.rolloff_db)?;
        self.blur_mode.validate()?;
        let ss = check_finite(self.spread_scale, "扩散缩放系数")?;
        if !(0.0..=10.0).contains(&ss) {
            return Err(DbapError::InvalidSpatialBlur {
                reason_zh: "扩散缩放系数必须位于零至十之间",
            });
        }
        let _ = self.normalization_law.exponent_p()?;
        self.hull_policy.validate()?;
        let ds = check_finite(self.distance_scale, "距离缩放系数")?;
        if !(MIN_DISTANCE_SCALE..=MAX_DISTANCE_SCALE).contains(&ds) {
            return Err(DbapError::InvalidDistanceScale);
        }
        let mg = check_finite(self.min_gain_floor, "最小增益下限")?;
        if !(0.0..=0.5).contains(&mg) {
            return Err(DbapError::InvalidGainClamp);
        }
        Ok(())
    }

    pub fn with_rolloff_preset(mut self, preset: RolloffPreset) -> Self {
        self.rolloff_db = preset.rolloff_db();
        self
    }

    pub fn with_blur_mode(mut self, blur_mode: BlurMode) -> Self {
        self.blur_mode = blur_mode;
        self
    }

    pub fn with_normalization_law(mut self, law: NormalizationLaw) -> Self {
        self.normalization_law = law;
        self
    }

    pub fn with_hull_policy(mut self, policy: ConvexHullGuardPolicy) -> Self {
        self.hull_policy = policy;
        self
    }
}

fn cross_2d(o: Vec3, a: Vec3, b: Vec3) -> f64 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

fn closest_point_on_segment(point: Vec3, a: Vec3, b: Vec3, dim: DbapDimension) -> Vec3 {
    let (p, pa, pb) = (
        point.project_dimension(dim),
        a.project_dimension(dim),
        b.project_dimension(dim),
    );
    let ab = pb.sub(pa);
    let len_sq = ab.dot(ab);
    if len_sq <= EPSILON {
        pa
    } else {
        pa.add(ab.scale((p.sub(pa).dot(ab) / len_sq).clamp(0.0, 1.0)))
    }
}

fn closest_point_on_triangle_3d(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (ab, ac, ap) = (b.sub(a), c.sub(a), p.sub(a));
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p.sub(b);
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let denom = d1 - d3;
        return if denom.abs() <= EPSILON {
            a
        } else {
            a.add(ab.scale(d1 / denom))
        };
    }
    let cp = p.sub(c);
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let denom = d2 - d6;
        return if denom.abs() <= EPSILON {
            a
        } else {
            a.add(ac.scale(d2 / denom))
        };
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let denom = (d4 - d3) + (d5 - d6);
        return if denom.abs() <= EPSILON {
            b
        } else {
            b.add(c.sub(b).scale((d4 - d3) / denom))
        };
    }
    let sum = va + vb + vc;
    if sum.abs() <= EPSILON {
        return a;
    }
    let inv = 1.0 / sum;
    a.add(ab.scale(vb * inv)).add(ac.scale(vc * inv))
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConvexHull2D {
    pub vertices: Vec<Vec3>,
}

impl ConvexHull2D {
    pub fn build(points: &[Vec3]) -> Self {
        let mut pts: Vec<Vec3> = points
            .iter()
            .map(|p| Vec3::cleaned(p.x, p.y, 0.0))
            .collect();
        pts.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
        let mut unique: Vec<Vec3> = Vec::with_capacity(pts.len());
        for p in pts {
            let keep = match unique.last() {
                Some(prev) => prev.distance(p, DbapDimension::Planar2D) > HULL_EPSILON,
                None => true,
            };
            if keep {
                unique.push(p);
            }
        }
        if unique.len() <= 2 {
            return Self { vertices: unique };
        }
        let mut lower: Vec<Vec3> = Vec::new();
        for p in &unique {
            while lower.len() >= 2
                && cross_2d(lower[lower.len() - 2], lower[lower.len() - 1], *p) <= HULL_EPSILON
            {
                lower.pop();
            }
            lower.push(*p);
        }
        let mut upper: Vec<Vec3> = Vec::new();
        for p in unique.iter().rev() {
            while upper.len() >= 2
                && cross_2d(upper[upper.len() - 2], upper[upper.len() - 1], *p) <= HULL_EPSILON
            {
                upper.pop();
            }
            upper.push(*p);
        }
        lower.pop();
        upper.pop();
        lower.extend(upper);
        Self { vertices: lower }
    }

    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    pub fn area(&self) -> f64 {
        let n = self.vertices.len();
        if n < 3 {
            return 0.0;
        }
        let mut sum = 0.0_f64;
        for i in 0..n {
            let (a, b) = (self.vertices[i], self.vertices[(i + 1) % n]);
            sum += a.x * b.y - b.x * a.y;
        }
        sanitize_f64(0.5 * sum.abs())
    }

    pub fn perimeter(&self) -> f64 {
        let n = self.vertices.len();
        if n < 2 {
            return 0.0;
        }
        let mut total = 0.0_f64;
        for i in 0..n {
            total += self.vertices[i].distance(self.vertices[(i + 1) % n], DbapDimension::Planar2D);
        }
        sanitize_f64(total)
    }

    pub fn contains_point(&self, point: Vec3) -> bool {
        let p = point.project_dimension(DbapDimension::Planar2D);
        let n = self.vertices.len();
        if n < 2 {
            return n == 1 && self.vertices[0].distance(p, DbapDimension::Planar2D) <= HULL_EPSILON;
        }
        if n == 2 {
            let proj = closest_point_on_segment(
                p,
                self.vertices[0],
                self.vertices[1],
                DbapDimension::Planar2D,
            );
            return proj.distance(p, DbapDimension::Planar2D) <= HULL_EPSILON;
        }
        (0..n).all(|i| cross_2d(self.vertices[i], self.vertices[(i + 1) % n], p) >= -HULL_EPSILON)
    }

    pub fn project_point(&self, point: Vec3) -> (Vec3, bool, f64) {
        let p = point.project_dimension(DbapDimension::Planar2D);
        let n = self.vertices.len();
        if n == 0 {
            return (p, false, 0.0);
        }
        if self.contains_point(p) {
            return (p, true, 0.0);
        }
        let edge_count = if n <= 2 { 1.min(n - 1) } else { n };
        let mut best_point = self.vertices[0];
        let mut best_sq = p.distance_sq(best_point, DbapDimension::Planar2D);
        for i in 0..edge_count {
            let cand = closest_point_on_segment(
                p,
                self.vertices[i],
                self.vertices[(i + 1) % n],
                DbapDimension::Planar2D,
            );
            let d_sq = p.distance_sq(cand, DbapDimension::Planar2D);
            if d_sq < best_sq {
                best_sq = d_sq;
                best_point = cand;
            }
        }
        (best_point, false, sanitize_f64(best_sq.sqrt()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HullFace3D {
    pub a: usize,
    pub b: usize,
    pub c: usize,
    pub normal: Vec3,
    pub plane_offset: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConvexHull3D {
    pub vertices: Vec<Vec3>,
    pub faces: Vec<HullFace3D>,
    pub is_coplanar: bool,
}

impl ConvexHull3D {
    pub fn build(points: &[Vec3]) -> Self {
        let mut unique: Vec<Vec3> = Vec::new();
        for p in points {
            let cleaned = p.project_dimension(DbapDimension::Spatial3D);
            if !unique
                .iter()
                .any(|u| u.distance(cleaned, DbapDimension::Spatial3D) <= HULL_EPSILON)
            {
                unique.push(cleaned);
            }
        }
        if unique.len() < 4 {
            return Self {
                vertices: unique,
                faces: Vec::new(),
                is_coplanar: true,
            };
        }
        let mut centroid = Vec3::zero();
        for p in &unique {
            centroid = centroid.add(*p);
        }
        centroid = centroid.scale(1.0 / (unique.len() as f64));

        let mut faces: Vec<HullFace3D> = Vec::new();
        let n = unique.len();
        for i in 0..n {
            for j in (i + 1)..n {
                for k in (j + 1)..n {
                    let (a, b, c) = (unique[i], unique[j], unique[k]);
                    let Some(normal) = b.sub(a).cross(c.sub(a)).normalized() else {
                        continue;
                    };
                    let (mut has_pos, mut has_neg) = (false, false);
                    for (m, pt) in unique.iter().enumerate() {
                        if m == i || m == j || m == k {
                            continue;
                        }
                        let s = normal.dot(pt.sub(a));
                        if s > HULL_EPSILON {
                            has_pos = true;
                        } else if s < -HULL_EPSILON {
                            has_neg = true;
                        }
                        if has_pos && has_neg {
                            break;
                        }
                    }
                    if has_pos && has_neg {
                        continue;
                    }
                    let outward = if has_pos { normal.scale(-1.0) } else { normal };
                    let oriented = if outward.dot(centroid.sub(a)) > HULL_EPSILON {
                        outward.scale(-1.0)
                    } else {
                        outward
                    };
                    let (fb, fc) = if oriented.dot(b.sub(a).cross(c.sub(a))) >= 0.0 {
                        (j, k)
                    } else {
                        (k, j)
                    };
                    faces.push(HullFace3D {
                        a: i,
                        b: fb,
                        c: fc,
                        normal: oriented,
                        plane_offset: sanitize_f64(oriented.dot(a)),
                    });
                }
            }
        }
        let is_coplanar = faces.len() < 4;
        Self {
            vertices: unique,
            faces,
            is_coplanar,
        }
    }

    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    pub fn contains_point(&self, point: Vec3) -> bool {
        if self.is_coplanar {
            let (_, inside, _) = self.project_point(point);
            return inside;
        }
        self.faces
            .iter()
            .all(|f| f.normal.dot(point) - f.plane_offset <= HULL_EPSILON)
    }

    pub fn project_point(&self, point: Vec3) -> (Vec3, bool, f64) {
        let p = point.project_dimension(DbapDimension::Spatial3D);
        if self.vertices.is_empty() {
            return (p, false, 0.0);
        }
        if !self.is_coplanar && self.contains_point(p) {
            return (p, true, 0.0);
        }
        let mut best = self.vertices[0];
        let mut best_sq = p.distance_sq(best, DbapDimension::Spatial3D);
        if !self.faces.is_empty() {
            for f in &self.faces {
                let cand = closest_point_on_triangle_3d(
                    p,
                    self.vertices[f.a],
                    self.vertices[f.b],
                    self.vertices[f.c],
                );
                let d_sq = p.distance_sq(cand, DbapDimension::Spatial3D);
                if d_sq < best_sq {
                    best_sq = d_sq;
                    best = cand;
                }
            }
        } else if self.vertices.len() == 2 {
            best = closest_point_on_segment(
                p,
                self.vertices[0],
                self.vertices[1],
                DbapDimension::Spatial3D,
            );
            best_sq = p.distance_sq(best, DbapDimension::Spatial3D);
        } else if self.vertices.len() >= 3 {
            for i in 1..(self.vertices.len() - 1) {
                let cand = closest_point_on_triangle_3d(
                    p,
                    self.vertices[0],
                    self.vertices[i],
                    self.vertices[i + 1],
                );
                let d_sq = p.distance_sq(cand, DbapDimension::Spatial3D);
                if d_sq < best_sq {
                    best_sq = d_sq;
                    best = cand;
                }
            }
        }
        let dist = sanitize_f64(best_sq.sqrt());
        (
            best,
            dist <= HULL_EPSILON,
            if dist <= HULL_EPSILON { 0.0 } else { dist },
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HullEvaluationResult {
    pub inside_hull: bool,
    pub original_position: Vec3,
    pub effective_position: Vec3,
    pub projected_boundary: Vec3,
    pub outside_distance: f64,
    pub extrapolation_gain: f64,
    pub clamped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DbapSourceInput {
    pub source_id: u32,
    pub position: Vec3,
    pub spread: f64,
    pub gain_linear: f64,
    pub blur_override: Option<f64>,
    pub rolloff_override_db: Option<f64>,
}

impl DbapSourceInput {
    pub fn new(source_id: u32, position: Vec3) -> Self {
        Self {
            source_id,
            position,
            spread: 0.0,
            gain_linear: 1.0,
            blur_override: None,
            rolloff_override_db: None,
        }
    }

    pub fn with_spread(mut self, spread: f64) -> Self {
        self.spread = spread;
        self
    }

    pub fn with_gain(mut self, gain_linear: f64) -> Self {
        self.gain_linear = gain_linear;
        self
    }

    pub fn with_blur_override(mut self, blur_radius: f64) -> Self {
        self.blur_override = Some(blur_radius);
        self
    }

    pub fn with_rolloff_override_db(mut self, rolloff_db: f64) -> Self {
        self.rolloff_override_db = Some(rolloff_db);
        self
    }

    pub fn validate(&self) -> Result<(), DbapError> {
        let _ = self.position.validate("声源坐标")?;
        let sp = check_finite(self.spread, "声源扩散系数")?;
        if !(0.0..=1.0).contains(&sp) {
            return Err(DbapError::InvalidSpreadValue);
        }
        let g = check_finite(self.gain_linear, "声源线性增益")?;
        if !(0.0..=16.0).contains(&g) {
            return Err(DbapError::InvalidGainClamp);
        }
        if let Some(blur) = self.blur_override {
            let b = check_finite(blur, "声源覆盖模糊半径")?;
            if !(MIN_BLUR_RADIUS..=MAX_BLUR_RADIUS).contains(&b) {
                return Err(DbapError::InvalidSpatialBlur {
                    reason_zh: "声源自定义模糊半径超出零至一百米范围",
                });
            }
        }
        if let Some(rdb) = self.rolloff_override_db {
            let _ = rolloff_db_to_exponent(rdb)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerGainEntry {
    pub speaker_id: u32,
    pub raw_distance: f64,
    pub effective_distance: f64,
    pub unnormalized_weight: f64,
    pub gain_linear: f64,
    pub gain_db: f64,
    pub energy_share: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DbapPanningSolution {
    pub source_id: u32,
    pub gains: BTreeMap<u32, SpeakerGainEntry>,
    pub normalization_factor_k: f64,
    pub rolloff_exponent_a: f64,
    pub effective_blur_radius: f64,
    pub hull_evaluation: HullEvaluationResult,
    pub total_power: f64,
    pub total_amplitude: f64,
    pub dominant_speaker_id: u32,
    pub effective_speaker_count: f64,
    pub perceived_centroid: Vec3,
    pub localization_error_m: f64,
    pub energy_vector_magnitude: f64,
}

impl DbapPanningSolution {
    pub fn gain_for_speaker(&self, speaker_id: u32) -> f64 {
        match self.gains.get(&speaker_id) {
            Some(entry) => entry.gain_linear,
            None => 0.0,
        }
    }

    pub fn active_channel_ids(&self, threshold: f64) -> BTreeSet<u32> {
        self.gains
            .iter()
            .filter(|(_, e)| e.gain_linear >= threshold)
            .map(|(id, _)| *id)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DbapBatchResult {
    pub solutions: BTreeMap<u32, DbapPanningSolution>,
    pub speaker_power_sum: BTreeMap<u32, f64>,
    pub speaker_rms_gain: BTreeMap<u32, f64>,
    pub total_input_power: f64,
    pub total_output_power: f64,
    pub fingerprint_fnv1a: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DbapComplianceAudit {
    pub passed: bool,
    pub dimension: DbapDimension,
    pub active_speakers: usize,
    pub hull_vertex_count: usize,
    pub hull_face_count: usize,
    pub max_power_deviation: f64,
    pub singularity_safe: bool,
    pub exterior_guard_effective: bool,
    pub deterministic_fingerprint: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct DbapEngine {
    layout: SpeakerLayout,
    config: DbapConfig,
    stats: LayoutGeometryStats,
    hull_2d: ConvexHull2D,
    hull_3d: ConvexHull3D,
}

impl DbapEngine {
    pub fn new(layout: SpeakerLayout, config: DbapConfig) -> Result<Self, DbapError> {
        layout.validate()?;
        config.validate()?;
        let stats = layout.geometry_stats()?;
        let active_positions: Vec<Vec3> = layout
            .active_speakers()
            .into_iter()
            .map(|s| s.position.project_dimension(layout.dimension))
            .collect();
        let hull_2d = ConvexHull2D::build(&active_positions);
        let hull_3d = ConvexHull3D::build(&active_positions);
        Ok(Self {
            layout,
            config,
            stats,
            hull_2d,
            hull_3d,
        })
    }

    pub fn hull_2d(&self) -> &ConvexHull2D {
        &self.hull_2d
    }

    pub fn hull_3d(&self) -> &ConvexHull3D {
        &self.hull_3d
    }

    pub fn evaluate_hull(&self, position: Vec3) -> HullEvaluationResult {
        let proj_pos = position.project_dimension(self.layout.dimension);
        let (boundary, inside, outside_distance) = match self.layout.dimension {
            DbapDimension::Planar2D => self.hull_2d.project_point(proj_pos),
            DbapDimension::Spatial3D => self.hull_3d.project_point(proj_pos),
        };
        if inside {
            return HullEvaluationResult {
                inside_hull: true,
                original_position: proj_pos,
                effective_position: proj_pos,
                projected_boundary: proj_pos,
                outside_distance: 0.0,
                extrapolation_gain: 1.0,
                clamped: false,
            };
        }
        let (effective_position, extrapolation_gain, clamped) = match self.config.hull_policy {
            ConvexHullGuardPolicy::Unclamped => (proj_pos, 1.0, false),
            ConvexHullGuardPolicy::ClampToHullBoundary => (boundary, 1.0, true),
            ConvexHullGuardPolicy::SoftRollOffProjection {
                transition_radius,
                boundary_blend,
            } => {
                let ratio = outside_distance / transition_radius.max(EPSILON);
                let pull = (1.0 - (-ratio).exp()) * boundary_blend + (1.0 - boundary_blend);
                (proj_pos.lerp(boundary, pull.clamp(0.0, 1.0)), 1.0, true)
            }
            ConvexHullGuardPolicy::AttenuatedExtrapolation {
                outer_rolloff_db,
                max_attenuation_db,
            } => {
                let ref_radius = self.stats.mean_radius.max(0.5);
                let norm_dist = 1.0 + (outside_distance * self.config.distance_scale) / ref_radius;
                let atten_db = (outer_rolloff_db * norm_dist.log2()).clamp(0.0, max_attenuation_db);
                (boundary, db_to_linear_gain(-atten_db), true)
            }
        };
        HullEvaluationResult {
            inside_hull: false,
            original_position: proj_pos,
            effective_position,
            projected_boundary: boundary,
            outside_distance,
            extrapolation_gain,
            clamped,
        }
    }

    pub fn solve_source(&self, source: &DbapSourceInput) -> Result<DbapPanningSolution, DbapError> {
        source.validate()?;
        let rolloff_db = match source.rolloff_override_db {
            Some(v) => v,
            None => self.config.rolloff_db,
        };
        let exponent_a = rolloff_db_to_exponent(rolloff_db)?;
        let norm_p = self.config.normalization_law.exponent_p()?;
        let base_blur = match source.blur_override {
            Some(v) => sanitize_f64(v),
            None => self.config.blur_mode.resolve_radius(self.stats.mean_radius),
        };
        let spread_blur = source.spread * self.stats.mean_radius * self.config.spread_scale;
        let effective_blur =
            sanitize_f64((base_blur * base_blur + spread_blur * spread_blur).sqrt());

        let hull_eval = self.evaluate_hull(source.position);
        let eff_pos = hull_eval.effective_position;
        let dim = self.layout.dimension;

        let active = self.layout.active_speakers();
        let mut raw_entries: Vec<(u32, Vec3, f64, f64, f64)> = Vec::with_capacity(active.len());
        let mut exact_hits: Vec<usize> = Vec::new();
        for (idx, node) in active.iter().enumerate() {
            let sp_pos = node.position.project_dimension(dim);
            let raw_dist = sanitize_f64(eff_pos.distance(sp_pos, dim) * self.config.distance_scale);
            let eff_dist =
                sanitize_f64((raw_dist * raw_dist + effective_blur * effective_blur).sqrt());
            if eff_dist <= EPSILON && node.weight > EPSILON {
                exact_hits.push(idx);
            }
            raw_entries.push((node.speaker_id, sp_pos, raw_dist, eff_dist, node.weight));
        }

        let mut unnorm: Vec<f64> = vec![0.0; raw_entries.len()];
        if !exact_hits.is_empty() {
            for idx in exact_hits {
                unnorm[idx] = raw_entries[idx].4;
            }
        } else {
            for (idx, entry) in raw_entries.iter().enumerate() {
                if entry.4 > EPSILON {
                    unnorm[idx] = sanitize_f64(entry.4 / entry.3.max(EPSILON).powf(exponent_a));
                }
            }
        }

        let lp_sum: f64 = unnorm.iter().map(|w| w.powf(norm_p)).sum();
        let norm_k = if lp_sum <= EPSILON {
            let uniform = (1.0 / (raw_entries.len() as f64)).powf(1.0 / norm_p);
            for w in &mut unnorm {
                *w = uniform;
            }
            1.0
        } else {
            sanitize_f64(lp_sum.powf(-1.0 / norm_p))
        };

        let mut base_gains: Vec<f64> = unnorm
            .iter()
            .map(|w| sanitize_f64((w * norm_k).max(self.config.min_gain_floor)))
            .collect();
        if self.config.min_gain_floor > 0.0 {
            let post_lp: f64 = base_gains.iter().map(|g| g.powf(norm_p)).sum();
            if post_lp > EPSILON {
                let renorm = post_lp.powf(-1.0 / norm_p);
                for g in &mut base_gains {
                    *g = sanitize_f64(*g * renorm);
                }
            }
        }

        let overall_scale = sanitize_f64(source.gain_linear * hull_eval.extrapolation_gain);
        let final_gains: Vec<f64> = base_gains
            .iter()
            .map(|g| sanitize_f64(*g * overall_scale))
            .collect();
        let total_power = sanitize_f64(final_gains.iter().map(|g| (*g) * (*g)).sum());
        let total_amplitude = sanitize_f64(final_gains.iter().sum());

        let mut gains_map = BTreeMap::new();
        let (mut dominant_speaker_id, mut dominant_gain) = (raw_entries[0].0, -1.0_f64);
        let (mut share_sq_sum, mut perceived_centroid, mut energy_vec) =
            (0.0_f64, Vec3::zero(), Vec3::zero());

        for (idx, entry) in raw_entries.iter().enumerate() {
            let g = final_gains[idx];
            let power = g * g;
            let energy_share = if total_power > EPSILON {
                sanitize_f64(power / total_power)
            } else {
                0.0
            };
            share_sq_sum += energy_share * energy_share;
            if g > dominant_gain {
                dominant_gain = g;
                dominant_speaker_id = entry.0;
            }
            perceived_centroid = perceived_centroid.add(entry.1.scale(energy_share));
            if let Some(dir) = entry.1.sub(self.stats.centroid).normalized() {
                energy_vec = energy_vec.add(dir.scale(power));
            }
            gains_map.insert(
                entry.0,
                SpeakerGainEntry {
                    speaker_id: entry.0,
                    raw_distance: entry.2,
                    effective_distance: entry.3,
                    unnormalized_weight: unnorm[idx],
                    gain_linear: g,
                    gain_db: linear_gain_to_db(g),
                    energy_share,
                },
            );
        }

        for node in self.layout.speakers.values().filter(|n| !n.enabled) {
            gains_map.insert(
                node.speaker_id,
                SpeakerGainEntry {
                    speaker_id: node.speaker_id,
                    raw_distance: 0.0,
                    effective_distance: 0.0,
                    unnormalized_weight: 0.0,
                    gain_linear: 0.0,
                    gain_db: -200.0,
                    energy_share: 0.0,
                },
            );
        }

        Ok(DbapPanningSolution {
            source_id: source.source_id,
            gains: gains_map,
            normalization_factor_k: norm_k,
            rolloff_exponent_a: exponent_a,
            effective_blur_radius: effective_blur,
            hull_evaluation: hull_eval,
            total_power,
            total_amplitude,
            dominant_speaker_id,
            effective_speaker_count: if share_sq_sum > EPSILON {
                sanitize_f64(1.0 / share_sq_sum)
            } else {
                0.0
            },
            perceived_centroid,
            localization_error_m: sanitize_f64(perceived_centroid.distance(eff_pos, dim)),
            energy_vector_magnitude: if total_power > EPSILON {
                sanitize_f64(energy_vec.norm() / total_power)
            } else {
                0.0
            },
        })
    }

    pub fn solve_batch(&self, sources: &[DbapSourceInput]) -> Result<DbapBatchResult, DbapError> {
        if sources.is_empty() || sources.len() > MAX_BATCH_SOURCES {
            return Err(DbapError::InvalidSourceCount {
                found: sources.len(),
                maximum: MAX_BATCH_SOURCES,
            });
        }
        let mut solutions = BTreeMap::new();
        let mut speaker_power_sum: BTreeMap<u32, f64> =
            self.layout.speakers.keys().map(|id| (*id, 0.0)).collect();
        let (mut total_input_power, mut total_output_power) = (0.0_f64, 0.0_f64);

        for source in sources {
            let sol = self.solve_source(source)?;
            let scaled_in = source.gain_linear * sol.hull_evaluation.extrapolation_gain;
            total_input_power += scaled_in * scaled_in;
            total_output_power += sol.total_power;
            for (id, entry) in &sol.gains {
                if let Some(p_acc) = speaker_power_sum.get_mut(id) {
                    *p_acc = sanitize_f64(*p_acc + entry.gain_linear * entry.gain_linear);
                }
            }
            solutions.insert(source.source_id, sol);
        }

        let speaker_rms_gain: BTreeMap<u32, f64> = speaker_power_sum
            .iter()
            .map(|(id, p)| (*id, sanitize_f64(p.sqrt())))
            .collect();
        let mut hasher = Fnv1aHasher::new();
        for (sid, sol) in &solutions {
            hasher.write_u32(*sid);
            for (spk_id, entry) in &sol.gains {
                hasher.write_u32(*spk_id);
                hasher.write_quantized_f64(entry.gain_linear, 1e6);
            }
        }
        Ok(DbapBatchResult {
            solutions,
            speaker_power_sum,
            speaker_rms_gain,
            total_input_power: sanitize_f64(total_input_power),
            total_output_power: sanitize_f64(total_output_power),
            fingerprint_fnv1a: hasher.finish(),
        })
    }

    pub fn audit_layout_compliance(&self) -> Result<DbapComplianceAudit, DbapError> {
        let (mut max_power_dev, mut singularity_safe) = (0.0_f64, true);
        let mut hasher = Fnv1aHasher::new();
        let active = self.layout.active_speakers();

        for node in &active {
            let sol = self.solve_source(&DbapSourceInput::new(node.speaker_id, node.position))?;
            if !sol.total_power.is_finite() {
                singularity_safe = false;
            }
            if self.config.normalization_law == NormalizationLaw::EqualPower {
                max_power_dev = max_power_dev.max((sol.total_power - 1.0).abs());
            }
            hasher.write_u32(node.speaker_id);
            hasher.write_quantized_f64(sol.total_power, 1e6);
        }

        let centroid_sol = self.solve_source(&DbapSourceInput::new(9999, self.stats.centroid))?;
        if self.config.normalization_law == NormalizationLaw::EqualPower {
            max_power_dev = max_power_dev.max((centroid_sol.total_power - 1.0).abs());
        }
        hasher.write_quantized_f64(centroid_sol.total_power, 1e6);

        let far_offset = self.stats.mean_radius.max(1.0) * 5.0;
        let far_sol = self.solve_source(&DbapSourceInput::new(
            9998,
            self.stats
                .centroid
                .add(Vec3::new(far_offset, far_offset, 0.0)),
        ))?;
        let exterior_guard_effective = match self.config.hull_policy {
            ConvexHullGuardPolicy::Unclamped => !far_sol.hull_evaluation.clamped,
            ConvexHullGuardPolicy::ClampToHullBoundary
            | ConvexHullGuardPolicy::SoftRollOffProjection { .. } => {
                far_sol.hull_evaluation.clamped
            }
            ConvexHullGuardPolicy::AttenuatedExtrapolation { .. } => {
                far_sol.hull_evaluation.clamped && far_sol.hull_evaluation.extrapolation_gain < 1.0
            }
        };

        let power_ok =
            self.config.normalization_law != NormalizationLaw::EqualPower || max_power_dev <= 1e-6;
        let passed = singularity_safe && exterior_guard_effective && power_ok;
        let (hull_vertex_count, hull_face_count) = match self.layout.dimension {
            DbapDimension::Planar2D => (self.hull_2d.vertex_count(), self.hull_2d.vertex_count()),
            DbapDimension::Spatial3D => (self.hull_3d.vertices.len(), self.hull_3d.face_count()),
        };
        let summary_zh = if passed {
            format!(
                "合规检查通过：{}，启用扬声器 {} 只，等功率最大偏差 {:.2e}",
                self.layout.dimension.label_zh(),
                active.len(),
                max_power_dev
            )
        } else {
            format!(
                "合规检查发现异常：启用扬声器 {} 只，等功率最大偏差 {:.2e}",
                active.len(),
                max_power_dev
            )
        };

        Ok(DbapComplianceAudit {
            passed,
            dimension: self.layout.dimension,
            active_speakers: active.len(),
            hull_vertex_count,
            hull_face_count,
            max_power_deviation: sanitize_f64(max_power_dev),
            singularity_safe,
            exterior_guard_effective,
            deterministic_fingerprint: hasher.finish(),
            summary_zh,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DbapGainSmoother {
    alpha: f64,
    renormalize_equal_power: bool,
    current_gains: BTreeMap<u32, f64>,
}

impl DbapGainSmoother {
    pub fn new(alpha: f64, renormalize_equal_power: bool) -> Result<Self, DbapError> {
        let a = check_finite(alpha, "平滑系数")?;
        if !(0.0..=1.0).contains(&a) {
            return Err(DbapError::InvalidSmoothingFactor);
        }
        Ok(Self {
            alpha: a,
            renormalize_equal_power,
            current_gains: BTreeMap::new(),
        })
    }

    pub fn from_time_constant_ms(
        tau_ms: f64,
        block_duration_ms: f64,
        renormalize_equal_power: bool,
    ) -> Result<Self, DbapError> {
        let tau = check_finite(tau_ms, "平滑时间常数")?;
        let dt = check_finite(block_duration_ms, "帧块时长")?;
        if tau < 0.0 || dt <= 0.0 {
            return Err(DbapError::InvalidSmoothingFactor);
        }
        let alpha = if tau <= EPSILON {
            1.0
        } else {
            (1.0 - (-dt / tau).exp()).clamp(0.0, 1.0)
        };
        Self::new(alpha, renormalize_equal_power)
    }

    pub fn step(&mut self, target: &DbapPanningSolution) -> BTreeMap<u32, f64> {
        if self.current_gains.is_empty() {
            for (id, entry) in &target.gains {
                self.current_gains.insert(*id, entry.gain_linear);
            }
            return self.current_gains.clone();
        }
        let mut next_gains = BTreeMap::new();
        let (mut target_power, mut blended_power) = (0.0_f64, 0.0_f64);
        for (id, entry) in &target.gains {
            let prev = match self.current_gains.get(id) {
                Some(v) => *v,
                None => 0.0,
            };
            let blended = sanitize_f64(prev + self.alpha * (entry.gain_linear - prev));
            target_power += entry.gain_linear * entry.gain_linear;
            blended_power += blended * blended;
            next_gains.insert(*id, blended);
        }
        if self.renormalize_equal_power && target_power > EPSILON && blended_power > EPSILON {
            let scale = (target_power / blended_power).sqrt();
            for val in next_gains.values_mut() {
                *val = sanitize_f64(*val * scale);
            }
        }
        self.current_gains = next_gains.clone();
        next_gains
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Fnv1aHasher {
    state: u64,
}

impl Default for Fnv1aHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl Fnv1aHasher {
    pub fn new() -> Self {
        Self {
            state: FNV1A_OFFSET_BASIS,
        }
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.state ^= *b as u64;
            self.state = self.state.wrapping_mul(FNV1A_PRIME);
        }
    }

    pub fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub fn write_quantized_f64(&mut self, value: f64, scale: f64) {
        let quantized = (sanitize_f64(value) * scale).round() as i64;
        self.write_bytes(&quantized.to_le_bytes());
    }

    pub fn finish(self) -> u64 {
        self.state
    }
}

#[cfg(test)]
mod tests;
