use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DB_PER_DOUBLING_UNIT: f64 = 6.020_599_913_279_624;
const MIN_EPSILON: f64 = 1.0e-9;
const MAX_SPEAKERS: usize = 256;
const MAX_COORDINATE_ABS: f64 = 1.0e4;
const MAX_BLUR_RADIUS: f64 = 1.0e3;
const MAX_ROLLOFF_DB: f64 = 36.0;
const MIN_ROLLOFF_DB: f64 = 0.0;
const MAX_WEIGHT: f64 = 100.0;
const MIN_WEIGHT: f64 = 1.0e-4;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum DbapError {
    EmptySpeakerArray,
    TooManySpeakers { count: usize, limit: usize },
    DuplicateSpeakerId { id: u32 },
    SpeakerNotFound { id: u32 },
    NoActiveSpeakers,
    InvalidCoordinate { label: &'static str, value: f64 },
    InvalidWeight { id: u32, value: f64 },
    InvalidRolloffDb { value: f64 },
    InvalidBlurRadius { value: f64 },
    InvalidReferenceDistance { value: f64 },
    InvalidMaxDistance { ref_dist: f64, max_dist: f64 },
    InvalidDiffuseFloor { value: f64 },
    InvalidGainFloor { value: f64 },
    InvalidExteriorDecayDb { value: f64 },
    EmptyLabel { field: &'static str },
    EmptyTrajectory,
    DegenerateWeightSum,
    FingerprintMismatch { expected: u64, actual: u64 },
}

impl DbapError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptySpeakerArray => String::from("扬声器阵列为空，至少需要一个扬声器节点"),
            Self::TooManySpeakers { count, limit } => {
                format!("扬声器数量超出上限：当前 {count} 个，允许上限 {limit} 个")
            }
            Self::DuplicateSpeakerId { id } => format!("扬声器编号重复：{id}"),
            Self::SpeakerNotFound { id } => format!("未找到编号为 {id} 的扬声器节点"),
            Self::NoActiveSpeakers => String::from("阵列中没有可用的启用扬声器节点"),
            Self::InvalidCoordinate { label, value } => {
                format!("坐标参数 {label} 非法（当前值 {value}），必须为有限数值且在允许范围内")
            }
            Self::InvalidWeight { id, value } => {
                format!("扬声器 {id} 的标称权重非法（当前值 {value}），必须在有效正数区间内")
            }
            Self::InvalidRolloffDb { value } => {
                format!("距离滚降斜率非法（当前值 {value} dB/倍距），允许范围为 0.0 到 36.0")
            }
            Self::InvalidBlurRadius { value } => {
                format!("空间模糊半径非法（当前值 {value}），必须为有限非负数值且不超过上限")
            }
            Self::InvalidReferenceDistance { value } => {
                format!("参考距离非法（当前值 {value}），必须为有限正数")
            }
            Self::InvalidMaxDistance { ref_dist, max_dist } => {
                format!("最大衰减距离非法（最大距离 {max_dist} 必须大于参考距离 {ref_dist}）")
            }
            Self::InvalidDiffuseFloor { value } => {
                format!("扩散底噪权重占比非法（当前值 {value}），允许范围为 0.0 到 1.0")
            }
            Self::InvalidGainFloor { value } => {
                format!("最小增益阈值非法（当前值 {value}），允许范围为 0.0 到 1.0")
            }
            Self::InvalidExteriorDecayDb { value } => {
                format!("包络外部衰减斜率非法（当前值 {value} dB/倍距），允许范围为 0.0 到 36.0")
            }
            Self::EmptyLabel { field } => format!("字段 {field} 不能为空字符串"),
            Self::EmptyTrajectory => String::from("声源轨迹为空，无法执行批量评估"),
            Self::DegenerateWeightSum => String::from("所有启用扬声器的原始权重和为零，无法归一化"),
            Self::FingerprintMismatch { expected, actual } => {
                format!("审计快照指纹校验失败：期望 {expected:#018x}，实际 {actual:#018x}")
            }
        }
    }
}

impl fmt::Display for DbapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for DbapError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, DbapError> {
        validate_coord("x", x)?;
        validate_coord("y", y)?;
        validate_coord("z", z)?;
        Ok(Self { x, y, z })
    }

    pub fn origin() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn distance_sq(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        dx * dx + dy * dy + dz * dz
    }

    pub fn distance(self, other: Self) -> f64 {
        self.distance_sq(other).sqrt()
    }

    pub fn blurred_distance(self, other: Self, blur_radius: f64) -> f64 {
        (self.distance_sq(other) + blur_radius * blur_radius).sqrt()
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    pub fn norm(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RolloffLaw {
    InverseDistance,
    SoftClampedInverse,
    RaisedCosineHorizon,
    LogarithmicAttenuation,
    PowerLawBlended,
}

impl RolloffLaw {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InverseDistance => "经典反距离滚降",
            Self::SoftClampedInverse => "参考距离软钳位反距离",
            Self::RaisedCosineHorizon => "升余弦视界衰减",
            Self::LogarithmicAttenuation => "对数线性分贝衰减",
            Self::PowerLawBlended => "幂律扩散混合",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalizationMode {
    EqualPower,
    EqualAmplitude,
    PeakUnity,
    Unnormalized,
}

impl NormalizationMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等能量归一化",
            Self::EqualAmplitude => "等幅值归一化",
            Self::PeakUnity => "峰值归一",
            Self::Unnormalized => "无归一化原始权重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerArrayPreset {
    StereoPair,
    QuadHorizontal,
    Pentagon5_0,
    OctagonRing,
    Cube8_3D,
    Dome12_3D,
}

impl SpeakerArrayPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StereoPair => "标准立体声双箱",
            Self::QuadHorizontal => "四声道水平方阵",
            Self::Pentagon5_0 => "五声道环绕布局",
            Self::OctagonRing => "八声道水平环阵",
            Self::Cube8_3D => "八声道三维立方体",
            Self::Dome12_3D => "十二声道三维穹顶",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerNode {
    pub id: u32,
    pub label: String,
    pub position: Vec3,
    pub nominal_weight: f64,
    pub enabled: bool,
    pub muted: bool,
    pub solo: bool,
    pub group_tag: String,
}

impl SpeakerNode {
    pub fn new(
        id: u32,
        label: &str,
        position: Vec3,
        nominal_weight: f64,
    ) -> Result<Self, DbapError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(DbapError::EmptyLabel { field: "label" });
        }
        validate_weight(id, nominal_weight)?;
        Ok(Self {
            id,
            label: trimmed.to_string(),
            position,
            nominal_weight,
            enabled: true,
            muted: false,
            solo: false,
            group_tag: String::from("main"),
        })
    }

    pub fn with_group(mut self, group_tag: &str) -> Result<Self, DbapError> {
        let trimmed = group_tag.trim();
        if trimmed.is_empty() {
            return Err(DbapError::EmptyLabel { field: "group_tag" });
        }
        self.group_tag = trimmed.to_string();
        Ok(self)
    }

    pub fn is_auditionable(&self, any_solo: bool) -> bool {
        if !self.enabled {
            return false;
        }
        if any_solo {
            return self.solo;
        }
        !self.muted
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RolloffConfig {
    pub law: RolloffLaw,
    pub normalization: NormalizationMode,
    pub rolloff_db_per_doubling: f64,
    pub blur_radius: f64,
    pub reference_distance: f64,
    pub max_distance: f64,
    pub diffuse_floor: f64,
    pub gain_floor: f64,
    pub enable_exterior_decay: bool,
    pub exterior_decay_db_per_doubling: f64,
}

impl RolloffConfig {
    pub fn free_field_default() -> Self {
        Self {
            law: RolloffLaw::InverseDistance,
            normalization: NormalizationMode::EqualPower,
            rolloff_db_per_doubling: DB_PER_DOUBLING_UNIT,
            blur_radius: 0.25,
            reference_distance: 1.0,
            max_distance: 20.0,
            diffuse_floor: 0.0,
            gain_floor: 0.0,
            enable_exterior_decay: true,
            exterior_decay_db_per_doubling: DB_PER_DOUBLING_UNIT,
        }
    }

    pub fn diffuse_room_preset() -> Self {
        Self {
            law: RolloffLaw::PowerLawBlended,
            normalization: NormalizationMode::EqualPower,
            rolloff_db_per_doubling: 3.5,
            blur_radius: 0.6,
            reference_distance: 1.0,
            max_distance: 18.0,
            diffuse_floor: 0.15,
            gain_floor: 0.0,
            enable_exterior_decay: true,
            exterior_decay_db_per_doubling: 3.0,
        }
    }

    pub fn validate(&self) -> Result<(), DbapError> {
        if !self.rolloff_db_per_doubling.is_finite()
            || self.rolloff_db_per_doubling < MIN_ROLLOFF_DB
            || self.rolloff_db_per_doubling > MAX_ROLLOFF_DB
        {
            return Err(DbapError::InvalidRolloffDb {
                value: self.rolloff_db_per_doubling,
            });
        }
        if !self.blur_radius.is_finite()
            || self.blur_radius < 0.0
            || self.blur_radius > MAX_BLUR_RADIUS
        {
            return Err(DbapError::InvalidBlurRadius {
                value: self.blur_radius,
            });
        }
        if !self.reference_distance.is_finite() || self.reference_distance <= 0.0 {
            return Err(DbapError::InvalidReferenceDistance {
                value: self.reference_distance,
            });
        }
        if !self.max_distance.is_finite() || self.max_distance <= self.reference_distance {
            return Err(DbapError::InvalidMaxDistance {
                ref_dist: self.reference_distance,
                max_dist: self.max_distance,
            });
        }
        if !self.diffuse_floor.is_finite() || self.diffuse_floor < 0.0 || self.diffuse_floor > 1.0 {
            return Err(DbapError::InvalidDiffuseFloor {
                value: self.diffuse_floor,
            });
        }
        if !self.gain_floor.is_finite() || self.gain_floor < 0.0 || self.gain_floor > 1.0 {
            return Err(DbapError::InvalidGainFloor {
                value: self.gain_floor,
            });
        }
        if !self.exterior_decay_db_per_doubling.is_finite()
            || self.exterior_decay_db_per_doubling < MIN_ROLLOFF_DB
            || self.exterior_decay_db_per_doubling > MAX_ROLLOFF_DB
        {
            return Err(DbapError::InvalidExteriorDecayDb {
                value: self.exterior_decay_db_per_doubling,
            });
        }
        Ok(())
    }

    pub fn rolloff_exponent(&self) -> f64 {
        self.rolloff_db_per_doubling / DB_PER_DOUBLING_UNIT
    }

    pub fn exterior_exponent(&self) -> f64 {
        self.exterior_decay_db_per_doubling / DB_PER_DOUBLING_UNIT
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceState {
    pub id: u32,
    pub position: Vec3,
    pub blur_scale: f64,
    pub gain_trim: f64,
}

impl SourceState {
    pub fn new(id: u32, position: Vec3) -> Self {
        Self {
            id,
            position,
            blur_scale: 1.0,
            gain_trim: 1.0,
        }
    }

    pub fn with_blur_scale(mut self, blur_scale: f64) -> Result<Self, DbapError> {
        if !blur_scale.is_finite() || blur_scale < 0.0 || blur_scale > MAX_BLUR_RADIUS {
            return Err(DbapError::InvalidBlurRadius { value: blur_scale });
        }
        self.blur_scale = blur_scale;
        Ok(self)
    }

    pub fn with_gain_trim(mut self, gain_trim: f64) -> Result<Self, DbapError> {
        if !gain_trim.is_finite() || gain_trim < 0.0 || gain_trim > MAX_WEIGHT {
            return Err(DbapError::InvalidWeight {
                id: self.id,
                value: gain_trim,
            });
        }
        self.gain_trim = gain_trim;
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerGainResult {
    pub speaker_id: u32,
    pub effective_distance: f64,
    pub raw_weight: f64,
    pub normalized_gain: f64,
    pub final_gain: f64,
    pub energy_share: f64,
    pub culled_by_floor: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrayBounds {
    pub centroid: Vec3,
    pub min_corner: Vec3,
    pub max_corner: Vec3,
    pub mean_radius: f64,
    pub max_radius: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DbapFrameResult {
    pub source_id: u32,
    pub source_position: Vec3,
    pub effective_blur_radius: f64,
    pub rolloff_exponent: f64,
    pub active_speaker_count: usize,
    pub exterior_distance: f64,
    pub exterior_gain: f64,
    pub normalization_factor: f64,
    pub energy_sum: f64,
    pub amplitude_sum: f64,
    pub dominant_speaker_id: u32,
    pub dominant_gain: f64,
    pub spatial_spread_index: f64,
    pub energy_centroid: Vec3,
    pub centroid_error: f64,
    pub speaker_gains: BTreeMap<u32, SpeakerGainResult>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrajectoryMetrics {
    pub frame_count: usize,
    pub max_step_gain_delta: f64,
    pub max_delta_speaker_id: u32,
    pub max_delta_frame_index: usize,
    pub dominant_switch_count: usize,
    pub mean_spread_index: f64,
    pub mean_centroid_error: f64,
    pub visited_dominant_speakers: BTreeSet<u32>,
    pub frames: Vec<DbapFrameResult>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DbapAuditReport {
    pub schema_tag: String,
    pub active_speaker_count: usize,
    pub total_speaker_count: usize,
    pub law: RolloffLaw,
    pub normalization: NormalizationMode,
    pub rolloff_exponent: f64,
    pub bounds: ArrayBounds,
    pub fingerprint: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DbapArray {
    speakers: BTreeMap<u32, SpeakerNode>,
}

impl DbapArray {
    pub fn new() -> Self {
        Self {
            speakers: BTreeMap::new(),
        }
    }

    pub fn from_preset(preset: SpeakerArrayPreset, radius: f64) -> Result<Self, DbapError> {
        if !radius.is_finite() || radius <= 0.0 || radius > MAX_COORDINATE_ABS {
            return Err(DbapError::InvalidCoordinate {
                label: "radius",
                value: radius,
            });
        }
        let mut array = Self::new();
        match preset {
            SpeakerArrayPreset::StereoPair => {
                array.add_speaker(SpeakerNode::new(
                    1,
                    "L",
                    Vec3::new(-radius, radius, 0.0)?,
                    1.0,
                )?)?;
                array.add_speaker(SpeakerNode::new(
                    2,
                    "R",
                    Vec3::new(radius, radius, 0.0)?,
                    1.0,
                )?)?;
            }
            SpeakerArrayPreset::QuadHorizontal => {
                array.add_speaker(SpeakerNode::new(
                    1,
                    "FL",
                    Vec3::new(-radius, radius, 0.0)?,
                    1.0,
                )?)?;
                array.add_speaker(SpeakerNode::new(
                    2,
                    "FR",
                    Vec3::new(radius, radius, 0.0)?,
                    1.0,
                )?)?;
                array.add_speaker(SpeakerNode::new(
                    3,
                    "RL",
                    Vec3::new(-radius, -radius, 0.0)?,
                    1.0,
                )?)?;
                array.add_speaker(SpeakerNode::new(
                    4,
                    "RR",
                    Vec3::new(radius, -radius, 0.0)?,
                    1.0,
                )?)?;
            }
            SpeakerArrayPreset::Pentagon5_0 => {
                let angles_deg = [0.0_f64, -30.0, 30.0, -110.0, 110.0];
                let labels = ["C", "L", "R", "Ls", "Rs"];
                for (idx, (deg, label)) in angles_deg.iter().zip(labels.iter()).enumerate() {
                    let rad = deg.to_radians();
                    let pos = Vec3::new(radius * rad.sin(), radius * rad.cos(), 0.0)?;
                    array.add_speaker(SpeakerNode::new((idx + 1) as u32, label, pos, 1.0)?)?;
                }
            }
            SpeakerArrayPreset::OctagonRing => {
                for idx in 0..8_u32 {
                    let rad = (f64::from(idx) * 45.0).to_radians();
                    let pos = Vec3::new(radius * rad.sin(), radius * rad.cos(), 0.0)?;
                    let label = format!("Ring{}", idx + 1);
                    array.add_speaker(SpeakerNode::new(idx + 1, &label, pos, 1.0)?)?;
                }
            }
            SpeakerArrayPreset::Cube8_3D => {
                let mut id = 1_u32;
                for z_sign in [-1.0_f64, 1.0] {
                    for y_sign in [1.0_f64, -1.0] {
                        for x_sign in [-1.0_f64, 1.0] {
                            let pos = Vec3::new(x_sign * radius, y_sign * radius, z_sign * radius)?;
                            let label = format!("Cube{id}");
                            array.add_speaker(SpeakerNode::new(id, &label, pos, 1.0)?)?;
                            id += 1;
                        }
                    }
                }
            }
            SpeakerArrayPreset::Dome12_3D => {
                for idx in 0..8_u32 {
                    let rad = (f64::from(idx) * 45.0).to_radians();
                    let pos = Vec3::new(radius * rad.sin(), radius * rad.cos(), 0.0)?;
                    let label = format!("Base{}", idx + 1);
                    array.add_speaker(SpeakerNode::new(idx + 1, &label, pos, 1.0)?)?;
                }
                let elev = 45.0_f64.to_radians();
                let ring_r = radius * elev.cos();
                let z = radius * elev.sin();
                for idx in 0..4_u32 {
                    let rad = (f64::from(idx) * 90.0 + 45.0).to_radians();
                    let pos = Vec3::new(ring_r * rad.sin(), ring_r * rad.cos(), z)?;
                    let label = format!("Top{}", idx + 1);
                    array.add_speaker(SpeakerNode::new(idx + 9, &label, pos, 1.0)?)?;
                }
            }
        }
        Ok(array)
    }

    pub fn add_speaker(&mut self, node: SpeakerNode) -> Result<(), DbapError> {
        if self.speakers.len() >= MAX_SPEAKERS {
            return Err(DbapError::TooManySpeakers {
                count: self.speakers.len() + 1,
                limit: MAX_SPEAKERS,
            });
        }
        if self.speakers.contains_key(&node.id) {
            return Err(DbapError::DuplicateSpeakerId { id: node.id });
        }
        validate_coord("x", node.position.x)?;
        validate_coord("y", node.position.y)?;
        validate_coord("z", node.position.z)?;
        validate_weight(node.id, node.nominal_weight)?;
        self.speakers.insert(node.id, node);
        Ok(())
    }

    pub fn remove_speaker(&mut self, id: u32) -> Result<SpeakerNode, DbapError> {
        self.speakers
            .remove(&id)
            .ok_or(DbapError::SpeakerNotFound { id })
    }

    pub fn speaker(&self, id: u32) -> Option<&SpeakerNode> {
        self.speakers.get(&id)
    }

    pub fn speaker_count(&self) -> usize {
        self.speakers.len()
    }

    pub fn set_enabled(&mut self, id: u32, enabled: bool) -> Result<(), DbapError> {
        let node = self
            .speakers
            .get_mut(&id)
            .ok_or(DbapError::SpeakerNotFound { id })?;
        node.enabled = enabled;
        Ok(())
    }

    pub fn set_muted(&mut self, id: u32, muted: bool) -> Result<(), DbapError> {
        let node = self
            .speakers
            .get_mut(&id)
            .ok_or(DbapError::SpeakerNotFound { id })?;
        node.muted = muted;
        Ok(())
    }

    pub fn set_solo(&mut self, id: u32, solo: bool) -> Result<(), DbapError> {
        let node = self
            .speakers
            .get_mut(&id)
            .ok_or(DbapError::SpeakerNotFound { id })?;
        node.solo = solo;
        Ok(())
    }

    pub fn set_nominal_weight(&mut self, id: u32, weight: f64) -> Result<(), DbapError> {
        validate_weight(id, weight)?;
        let node = self
            .speakers
            .get_mut(&id)
            .ok_or(DbapError::SpeakerNotFound { id })?;
        node.nominal_weight = weight;
        Ok(())
    }

    pub fn active_speakers(&self) -> Result<Vec<&SpeakerNode>, DbapError> {
        if self.speakers.is_empty() {
            return Err(DbapError::EmptySpeakerArray);
        }
        let any_solo = self.speakers.values().any(|s| s.enabled && s.solo);
        let active: Vec<&SpeakerNode> = self
            .speakers
            .values()
            .filter(|s| s.is_auditionable(any_solo))
            .collect();
        if active.is_empty() {
            return Err(DbapError::NoActiveSpeakers);
        }
        Ok(active)
    }

    pub fn compute_bounds(&self) -> Result<ArrayBounds, DbapError> {
        let active = self.active_speakers()?;
        let mut sx = 0.0_f64;
        let mut sy = 0.0_f64;
        let mut sz = 0.0_f64;
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut min_z = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut max_z = f64::NEG_INFINITY;

        for sp in &active {
            sx += sp.position.x;
            sy += sp.position.y;
            sz += sp.position.z;
            min_x = min_x.min(sp.position.x);
            min_y = min_y.min(sp.position.y);
            min_z = min_z.min(sp.position.z);
            max_x = max_x.max(sp.position.x);
            max_y = max_y.max(sp.position.y);
            max_z = max_z.max(sp.position.z);
        }

        let inv_n = 1.0 / (active.len() as f64);
        let centroid = Vec3 {
            x: sx * inv_n,
            y: sy * inv_n,
            z: sz * inv_n,
        };
        let mut r_sum = 0.0_f64;
        let mut r_max = 0.0_f64;
        for sp in &active {
            let d = sp.position.distance(centroid);
            r_sum += d;
            if d > r_max {
                r_max = d;
            }
        }
        Ok(ArrayBounds {
            centroid,
            min_corner: Vec3 {
                x: min_x,
                y: min_y,
                z: min_z,
            },
            max_corner: Vec3 {
                x: max_x,
                y: max_y,
                z: max_z,
            },
            mean_radius: r_sum * inv_n,
            max_radius: r_max,
        })
    }

    pub fn evaluate_source(
        &self,
        source: &SourceState,
        config: &RolloffConfig,
    ) -> Result<DbapFrameResult, DbapError> {
        config.validate()?;
        validate_coord("source.x", source.position.x)?;
        validate_coord("source.y", source.position.y)?;
        validate_coord("source.z", source.position.z)?;

        let active = self.active_speakers()?;
        let bounds = self.compute_bounds()?;
        let exponent = config.rolloff_exponent();
        let effective_blur = (config.blur_radius * source.blur_scale).max(MIN_EPSILON);

        let mut raw_entries: Vec<(u32, f64, f64, Vec3)> = Vec::with_capacity(active.len());
        let mut raw_sum = 0.0_f64;
        let mut raw_sq_sum = 0.0_f64;
        let mut raw_max = 0.0_f64;

        for sp in &active {
            let d = source
                .position
                .blurred_distance(sp.position, effective_blur)
                .max(MIN_EPSILON);
            let attenuation = compute_attenuation(d, exponent, config);
            let raw = (sp.nominal_weight * attenuation).max(0.0);
            raw_sum += raw;
            raw_sq_sum += raw * raw;
            if raw > raw_max {
                raw_max = raw;
            }
            raw_entries.push((sp.id, d, raw, sp.position));
        }

        if raw_sum <= MIN_EPSILON || !raw_sum.is_finite() {
            return Err(DbapError::DegenerateWeightSum);
        }

        let norm_factor = match config.normalization {
            NormalizationMode::EqualPower => {
                if raw_sq_sum <= MIN_EPSILON {
                    return Err(DbapError::DegenerateWeightSum);
                }
                1.0 / raw_sq_sum.sqrt()
            }
            NormalizationMode::EqualAmplitude => 1.0 / raw_sum,
            NormalizationMode::PeakUnity => {
                if raw_max <= MIN_EPSILON {
                    return Err(DbapError::DegenerateWeightSum);
                }
                1.0 / raw_max
            }
            NormalizationMode::Unnormalized => 1.0,
        };

        let dist_from_centroid = source.position.distance(bounds.centroid);
        let exterior_distance = (dist_from_centroid - bounds.max_radius).max(0.0);
        let exterior_gain = if config.enable_exterior_decay && exterior_distance > 0.0 {
            let ref_r = bounds
                .max_radius
                .max(config.reference_distance)
                .max(MIN_EPSILON);
            let ratio = ref_r / (ref_r + exterior_distance);
            ratio.powf(config.exterior_exponent()).clamp(0.0, 1.0)
        } else {
            1.0
        };

        let mut speaker_gains: BTreeMap<u32, SpeakerGainResult> = BTreeMap::new();
        let mut energy_sum = 0.0_f64;
        let mut amplitude_sum = 0.0_f64;
        let mut dominant_speaker_id = active[0].id;
        let mut dominant_gain = -1.0_f64;

        let mut temp_results: Vec<(u32, f64, f64, f64, f64, bool, Vec3)> =
            Vec::with_capacity(raw_entries.len());

        for (id, d, raw, pos) in raw_entries {
            let normalized = raw * norm_factor;
            let culled = normalized < config.gain_floor;
            let final_gain = if culled {
                0.0
            } else {
                normalized * exterior_gain * source.gain_trim
            };
            let e = final_gain * final_gain;
            energy_sum += e;
            amplitude_sum += final_gain;
            if final_gain > dominant_gain {
                dominant_gain = final_gain;
                dominant_speaker_id = id;
            }
            temp_results.push((id, d, raw, normalized, final_gain, culled, pos));
        }

        let mut cx = 0.0_f64;
        let mut cy = 0.0_f64;
        let mut cz = 0.0_f64;
        let mut entropy = 0.0_f64;

        for (id, d, raw, normalized, final_gain, culled, pos) in temp_results {
            let energy_share = if energy_sum > MIN_EPSILON {
                (final_gain * final_gain) / energy_sum
            } else {
                0.0
            };
            cx += energy_share * pos.x;
            cy += energy_share * pos.y;
            cz += energy_share * pos.z;
            if energy_share > MIN_EPSILON {
                entropy -= energy_share * energy_share.ln();
            }
            speaker_gains.insert(
                id,
                SpeakerGainResult {
                    speaker_id: id,
                    effective_distance: d,
                    raw_weight: raw,
                    normalized_gain: normalized,
                    final_gain,
                    energy_share,
                    culled_by_floor: culled,
                },
            );
        }

        let n_active = active.len();
        let spatial_spread_index = if n_active > 1 {
            (entropy / (n_active as f64).ln()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let energy_centroid = Vec3 {
            x: cx,
            y: cy,
            z: cz,
        };
        let centroid_error = energy_centroid.distance(source.position);

        Ok(DbapFrameResult {
            source_id: source.id,
            source_position: source.position,
            effective_blur_radius: effective_blur,
            rolloff_exponent: exponent,
            active_speaker_count: n_active,
            exterior_distance,
            exterior_gain,
            normalization_factor: norm_factor,
            energy_sum,
            amplitude_sum,
            dominant_speaker_id,
            dominant_gain: dominant_gain.max(0.0),
            spatial_spread_index,
            energy_centroid,
            centroid_error,
            speaker_gains,
        })
    }

    pub fn evaluate_trajectory(
        &self,
        sources: &[SourceState],
        config: &RolloffConfig,
    ) -> Result<TrajectoryMetrics, DbapError> {
        if sources.is_empty() {
            return Err(DbapError::EmptyTrajectory);
        }
        let mut frames: Vec<DbapFrameResult> = Vec::with_capacity(sources.len());
        let mut max_step_gain_delta = 0.0_f64;
        let mut max_delta_speaker_id = 0_u32;
        let mut max_delta_frame_index = 0_usize;
        let mut dominant_switch_count = 0_usize;
        let mut spread_sum = 0.0_f64;
        let mut err_sum = 0.0_f64;
        let mut visited_dominant_speakers = BTreeSet::new();

        for (idx, src) in sources.iter().enumerate() {
            let frame = self.evaluate_source(src, config)?;
            spread_sum += frame.spatial_spread_index;
            err_sum += frame.centroid_error;
            visited_dominant_speakers.insert(frame.dominant_speaker_id);
            if idx > 0 {
                let prev = &frames[idx - 1];
                if prev.dominant_speaker_id != frame.dominant_speaker_id {
                    dominant_switch_count += 1;
                }
                for (id, cur_res) in &frame.speaker_gains {
                    if let Some(prev_res) = prev.speaker_gains.get(id) {
                        let delta = (cur_res.final_gain - prev_res.final_gain).abs();
                        if delta > max_step_gain_delta {
                            max_step_gain_delta = delta;
                            max_delta_speaker_id = *id;
                            max_delta_frame_index = idx;
                        }
                    }
                }
            }
            frames.push(frame);
        }

        let inv_count = 1.0 / (frames.len() as f64);
        Ok(TrajectoryMetrics {
            frame_count: frames.len(),
            max_step_gain_delta,
            max_delta_speaker_id,
            max_delta_frame_index,
            dominant_switch_count,
            mean_spread_index: spread_sum * inv_count,
            mean_centroid_error: err_sum * inv_count,
            visited_dominant_speakers,
            frames,
        })
    }

    pub fn fingerprint(&self, config: &RolloffConfig) -> Result<u64, DbapError> {
        config.validate()?;
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_mix_bytes(h, b"SPATIAL_DBAP_ROLLOFF_SPEC_V1");
        h = fnv_mix_u64(h, config.law as u64);
        h = fnv_mix_u64(h, config.normalization as u64);
        h = fnv_mix_f64(h, config.rolloff_db_per_doubling);
        h = fnv_mix_f64(h, config.blur_radius);
        h = fnv_mix_f64(h, config.reference_distance);
        h = fnv_mix_f64(h, config.max_distance);
        h = fnv_mix_f64(h, config.diffuse_floor);
        h = fnv_mix_f64(h, config.gain_floor);
        h = fnv_mix_u64(h, u64::from(config.enable_exterior_decay));
        h = fnv_mix_f64(h, config.exterior_decay_db_per_doubling);
        h = fnv_mix_u64(h, self.speakers.len() as u64);
        for sp in self.speakers.values() {
            h = fnv_mix_u64(h, u64::from(sp.id));
            h = fnv_mix_bytes(h, sp.label.as_bytes());
            h = fnv_mix_bytes(h, sp.group_tag.as_bytes());
            h = fnv_mix_f64(h, sp.position.x);
            h = fnv_mix_f64(h, sp.position.y);
            h = fnv_mix_f64(h, sp.position.z);
            h = fnv_mix_f64(h, sp.nominal_weight);
            h = fnv_mix_u64(h, u64::from(sp.enabled));
            h = fnv_mix_u64(h, u64::from(sp.muted));
            h = fnv_mix_u64(h, u64::from(sp.solo));
        }
        Ok(h)
    }

    pub fn build_audit_report(&self, config: &RolloffConfig) -> Result<DbapAuditReport, DbapError> {
        let active = self.active_speakers()?;
        let bounds = self.compute_bounds()?;
        let fingerprint = self.fingerprint(config)?;
        let exponent = config.rolloff_exponent();
        let summary_zh = format!(
            "DBAP 阵列审计：启用扬声器 {}/{} 个，滚降模型={}，归一化={}，滚降指数={:.4}，平均半径={:.3}m，最大半径={:.3}m，指纹={:#018x}",
            active.len(),
            self.speakers.len(),
            config.law.label_zh(),
            config.normalization.label_zh(),
            exponent,
            bounds.mean_radius,
            bounds.max_radius,
            fingerprint
        );
        Ok(DbapAuditReport {
            schema_tag: String::from("SPATIAL_DBAP_ROLLOFF_SPEC_V1"),
            active_speaker_count: active.len(),
            total_speaker_count: self.speakers.len(),
            law: config.law,
            normalization: config.normalization,
            rolloff_exponent: exponent,
            bounds,
            fingerprint,
            summary_zh,
        })
    }

    pub fn verify_audit_report(
        &self,
        config: &RolloffConfig,
        report: &DbapAuditReport,
    ) -> Result<(), DbapError> {
        let actual = self.fingerprint(config)?;
        if actual != report.fingerprint {
            return Err(DbapError::FingerprintMismatch {
                expected: report.fingerprint,
                actual,
            });
        }
        Ok(())
    }
}

impl Default for DbapArray {
    fn default() -> Self {
        Self::new()
    }
}

fn compute_attenuation(distance: f64, exponent: f64, config: &RolloffConfig) -> f64 {
    match config.law {
        RolloffLaw::InverseDistance => distance.powf(-exponent),
        RolloffLaw::SoftClampedInverse => {
            let eff = distance.max(config.reference_distance);
            (config.reference_distance / eff).powf(exponent)
        }
        RolloffLaw::RaisedCosineHorizon => {
            let base = (config.reference_distance / distance.max(config.reference_distance))
                .powf(exponent);
            if distance >= config.max_distance {
                0.0
            } else if distance <= config.reference_distance {
                1.0
            } else {
                let t = (distance - config.reference_distance)
                    / (config.max_distance - config.reference_distance);
                let window = 0.5 * (1.0 + (core::f64::consts::PI * t).cos());
                base * window
            }
        }
        RolloffLaw::LogarithmicAttenuation => {
            if distance <= config.reference_distance {
                1.0
            } else if distance >= config.max_distance {
                0.0
            } else {
                let octaves = (distance / config.reference_distance).log2();
                let db_loss = (octaves * config.rolloff_db_per_doubling).max(0.0);
                10.0_f64.powf(-db_loss / 20.0)
            }
        }
        RolloffLaw::PowerLawBlended => {
            let direct = distance.powf(-exponent);
            let floor = config.diffuse_floor;
            (1.0 - floor) * direct + floor
        }
    }
}

fn validate_coord(label: &'static str, value: f64) -> Result<(), DbapError> {
    if !value.is_finite() || value.abs() > MAX_COORDINATE_ABS {
        return Err(DbapError::InvalidCoordinate { label, value });
    }
    Ok(())
}

fn validate_weight(id: u32, value: f64) -> Result<(), DbapError> {
    if !value.is_finite() || value < MIN_WEIGHT || value > MAX_WEIGHT {
        return Err(DbapError::InvalidWeight { id, value });
    }
    Ok(())
}

fn fnv_mix_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_mix_u64(hash: u64, value: u64) -> u64 {
    fnv_mix_bytes(hash, &value.to_le_bytes())
}

fn fnv_mix_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv_mix_bytes(hash, &normalized.to_bits().to_le_bytes())
}

#[cfg(test)]
mod tests;
