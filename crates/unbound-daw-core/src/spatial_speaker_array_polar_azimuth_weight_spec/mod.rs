use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_EPS: f64 = 1.0e-12;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const LOG10_OF_TWO: f64 = std::f64::consts::LOG10_2;
const MIN_ROLLOFF_DB: f64 = 0.0;
const MAX_ROLLOFF_DB: f64 = 24.0;
const MAX_ANGLE_DEG: f64 = 180.0;
const FULL_CIRCLE_DEG: f64 = 360.0;

#[derive(Debug, Clone, PartialEq)]
pub enum SpeakerArraySpecError {
    InvalidConfig(String),
    EmptySpeakerArray,
    DuplicateSpeakerId(String),
    InvalidSpeakerId(String),
    InvalidCoordinates(String),
    ZeroRadiusVector(String),
    DimensionMismatch(String),
    AngularSeparationViolation {
        first_id: String,
        second_id: String,
        separation_deg: f64,
        min_required_deg: f64,
    },
    TooFewSpeakers {
        actual: usize,
        minimum: usize,
    },
    InvalidSourcePosition(String),
    InvalidRolloffDb {
        value: f64,
        min_db: f64,
        max_db: f64,
    },
    InvalidBlurRadius(f64),
    InvalidPowerTarget(f64),
    PowerConservationViolation {
        actual_power: f64,
        target_power: f64,
        tolerance: f64,
    },
    DegenerateWeightSum(f64),
    InvalidAzimuthRange(f64),
    InvalidElevationRange(f64),
    InvalidGainBias(String),
    UnknownSpeakerId(String),
    EmptyTrajectory,
}

impl fmt::Display for SpeakerArraySpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "音箱阵列配置无效：{}", msg),
            Self::EmptySpeakerArray => write!(f, "音箱阵列不能为空"),
            Self::DuplicateSpeakerId(id) => write!(f, "存在重复的音箱标识：{}", id),
            Self::InvalidSpeakerId(id) => write!(f, "音箱标识格式无效：{}", id),
            Self::InvalidCoordinates(msg) => write!(f, "坐标参数无效：{}", msg),
            Self::ZeroRadiusVector(id) => write!(f, "音箱 {} 的位置向量长度过小，无法计算极角", id),
            Self::DimensionMismatch(msg) => write!(f, "音箱阵列维度不匹配：{}", msg),
            Self::AngularSeparationViolation {
                first_id,
                second_id,
                separation_deg,
                min_required_deg,
            } => write!(
                f,
                "音箱 {} 与 {} 的角间距 {:.3} 度小于最小允许值 {:.3} 度",
                first_id, second_id, separation_deg, min_required_deg
            ),
            Self::TooFewSpeakers { actual, minimum } => {
                write!(
                    f,
                    "有效音箱数量不足：当前 {} 个，至少需要 {} 个",
                    actual, minimum
                )
            }
            Self::InvalidSourcePosition(msg) => write!(f, "声源位置无效：{}", msg),
            Self::InvalidRolloffDb {
                value,
                min_db,
                max_db,
            } => write!(
                f,
                "滚降系数 {:.3} dB 超出合法范围 [{:.3}, {:.3}] dB",
                value, min_db, max_db
            ),
            Self::InvalidBlurRadius(value) => {
                write!(
                    f,
                    "空间模糊正则化半径无效：{:.6} 米（必须为非负有限数）",
                    value
                )
            }
            Self::InvalidPowerTarget(value) => {
                write!(f, "目标总声功率无效：{:.6}（必须为正有限数）", value)
            }
            Self::PowerConservationViolation {
                actual_power,
                target_power,
                tolerance,
            } => write!(
                f,
                "总声功率守恒校验失败：实际 {:.9}，目标 {:.9}，容差 {:.9}",
                actual_power, target_power, tolerance
            ),
            Self::DegenerateWeightSum(value) => {
                write!(f, "权重能量和退化：{:.9}，无法执行归一化", value)
            }
            Self::InvalidAzimuthRange(value) => {
                write!(f, "方位角 {:.3} 度无效（必须为有限数值）", value)
            }
            Self::InvalidElevationRange(value) => {
                write!(f, "俯仰角 {:.3} 度超出合法范围 [-90, 90] 度", value)
            }
            Self::InvalidGainBias(msg) => write!(f, "音箱增益偏置无效：{}", msg),
            Self::UnknownSpeakerId(id) => write!(f, "未找到指定的音箱标识：{}", id),
            Self::EmptyTrajectory => write!(f, "声源轨迹点列表不能为空"),
        }
    }
}

impl std::error::Error for SpeakerArraySpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArrayDimension {
    Planar2D,
    Spatial3D,
}

impl ArrayDimension {
    pub fn label(self) -> &'static str {
        match self {
            Self::Planar2D => "2D平面",
            Self::Spatial3D => "3D空间",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerRole {
    Center,
    FullRange,
    Wide,
    Surround,
    Rear,
    HeightLayer,
    Overhead,
}

impl SpeakerRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Center => "中置",
            Self::FullRange => "主全频",
            Self::Wide => "宽声道",
            Self::Surround => "环绕",
            Self::Rear => "后环绕",
            Self::HeightLayer => "天空层",
            Self::Overhead => "顶置",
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

    pub fn norm_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    pub fn project_xy(self) -> Self {
        Self {
            x: self.x,
            y: self.y,
            z: 0.0,
        }
    }

    pub fn azimuth_deg(self) -> f64 {
        normalize_azimuth_deg(self.x.atan2(self.y).to_degrees())
    }

    pub fn elevation_deg(self) -> f64 {
        let horiz = (self.x * self.x + self.y * self.y).sqrt();
        self.z.atan2(horiz).to_degrees()
    }

    pub fn normalized(self, label: &str) -> Result<Self, SpeakerArraySpecError> {
        if !self.is_finite() {
            return Err(SpeakerArraySpecError::InvalidCoordinates(format!(
                "{} 包含非有限数值",
                label
            )));
        }
        let n = self.norm();
        if n <= MIN_EPS {
            return Err(SpeakerArraySpecError::ZeroRadiusVector(label.to_string()));
        }
        Ok(Self {
            x: self.x / n,
            y: self.y / n,
            z: self.z / n,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolarCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub radius_m: f64,
}

impl PolarCoord {
    pub fn new(azimuth_deg: f64, elevation_deg: f64, radius_m: f64) -> Self {
        Self {
            azimuth_deg,
            elevation_deg,
            radius_m,
        }
    }

    pub fn validate(self) -> Result<(), SpeakerArraySpecError> {
        if !self.azimuth_deg.is_finite() {
            return Err(SpeakerArraySpecError::InvalidAzimuthRange(self.azimuth_deg));
        }
        if !self.elevation_deg.is_finite()
            || self.elevation_deg < -90.0
            || self.elevation_deg > 90.0
        {
            return Err(SpeakerArraySpecError::InvalidElevationRange(
                self.elevation_deg,
            ));
        }
        if !self.radius_m.is_finite() || self.radius_m <= 0.0 {
            return Err(SpeakerArraySpecError::InvalidCoordinates(format!(
                "半径 {:.6} 米必须为正有限数",
                self.radius_m
            )));
        }
        Ok(())
    }

    pub fn to_cartesian(self) -> Result<Vec3, SpeakerArraySpecError> {
        self.validate()?;
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        Ok(Vec3 {
            x: self.radius_m * cos_el * az.sin(),
            y: self.radius_m * cos_el * az.cos(),
            z: self.radius_m * el.sin(),
        })
    }

    pub fn from_cartesian(pos: Vec3) -> Result<Self, SpeakerArraySpecError> {
        if !pos.is_finite() {
            return Err(SpeakerArraySpecError::InvalidCoordinates(
                "笛卡尔坐标包含非有限数值".to_string(),
            ));
        }
        let r = pos.norm();
        if r <= MIN_EPS {
            return Err(SpeakerArraySpecError::ZeroRadiusVector("声源".to_string()));
        }
        Ok(Self {
            azimuth_deg: pos.azimuth_deg(),
            elevation_deg: pos.elevation_deg(),
            radius_m: r,
        })
    }
}

pub fn normalize_azimuth_deg(deg: f64) -> f64 {
    let mut angle = deg % FULL_CIRCLE_DEG;
    if angle > MAX_ANGLE_DEG {
        angle -= FULL_CIRCLE_DEG;
    } else if angle <= -MAX_ANGLE_DEG {
        angle += FULL_CIRCLE_DEG;
    }
    if angle == -0.0 { 0.0 } else { angle }
}

pub fn planar_azimuth_gap_deg(a_deg: f64, b_deg: f64) -> f64 {
    let diff = (normalize_azimuth_deg(a_deg) - normalize_azimuth_deg(b_deg)).abs();
    if diff > MAX_ANGLE_DEG {
        FULL_CIRCLE_DEG - diff
    } else {
        diff
    }
}

pub fn angular_distance_deg(
    a: Vec3,
    b: Vec3,
    dim: ArrayDimension,
    first_label: &str,
    second_label: &str,
) -> Result<f64, SpeakerArraySpecError> {
    let va = match dim {
        ArrayDimension::Planar2D => a.project_xy(),
        ArrayDimension::Spatial3D => a,
    };
    let vb = match dim {
        ArrayDimension::Planar2D => b.project_xy(),
        ArrayDimension::Spatial3D => b,
    };
    let ua = va.normalized(first_label)?;
    let ub = vb.normalized(second_label)?;
    let cosine = ua.dot(ub).clamp(-1.0, 1.0);
    Ok(cosine.acos().to_degrees())
}

pub fn rolloff_exponent_from_db(rolloff_db: f64) -> Result<f64, SpeakerArraySpecError> {
    if !rolloff_db.is_finite() || !(MIN_ROLLOFF_DB..=MAX_ROLLOFF_DB).contains(&rolloff_db) {
        return Err(SpeakerArraySpecError::InvalidRolloffDb {
            value: rolloff_db,
            min_db: MIN_ROLLOFF_DB,
            max_db: MAX_ROLLOFF_DB,
        });
    }
    Ok(rolloff_db / (20.0 * LOG10_OF_TWO))
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerNode {
    pub id: String,
    pub position: Vec3,
    pub role: SpeakerRole,
    pub enabled: bool,
    pub gain_bias: f64,
    pub max_spl_db: f64,
}

impl SpeakerNode {
    pub fn new(id: &str, position: Vec3, role: SpeakerRole) -> Self {
        Self {
            id: id.to_string(),
            position,
            role,
            enabled: true,
            gain_bias: 1.0,
            max_spl_db: 105.0,
        }
    }

    pub fn with_gain_bias(mut self, gain_bias: f64) -> Self {
        self.gain_bias = gain_bias;
        self
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerArrayConfig {
    pub dimension: ArrayDimension,
    pub min_angular_separation_deg: f64,
    pub warn_angular_separation_deg: f64,
    pub min_speakers: usize,
    pub min_radius_m: f64,
    pub max_radius_m: f64,
    pub default_rolloff_db: f64,
    pub default_blur_m: f64,
    pub target_power: f64,
    pub power_tolerance: f64,
    pub max_planar_z_offset_m: f64,
    pub allow_single_speaker_degraded: bool,
}

impl Default for SpeakerArrayConfig {
    fn default() -> Self {
        Self {
            dimension: ArrayDimension::Planar2D,
            min_angular_separation_deg: 15.0,
            warn_angular_separation_deg: 25.0,
            min_speakers: 2,
            min_radius_m: 0.25,
            max_radius_m: 50.0,
            default_rolloff_db: 6.0,
            default_blur_m: 0.15,
            target_power: 1.0,
            power_tolerance: 1.0e-6,
            max_planar_z_offset_m: 0.25,
            allow_single_speaker_degraded: false,
        }
    }
}

impl SpeakerArrayConfig {
    pub fn validate(&self) -> Result<(), SpeakerArraySpecError> {
        if !self.min_angular_separation_deg.is_finite()
            || self.min_angular_separation_deg < 0.0
            || self.min_angular_separation_deg >= MAX_ANGLE_DEG
        {
            return Err(SpeakerArraySpecError::InvalidConfig(format!(
                "最小角间距 {:.3} 度必须位于 [0, 180) 区间",
                self.min_angular_separation_deg
            )));
        }
        if !self.warn_angular_separation_deg.is_finite()
            || self.warn_angular_separation_deg < self.min_angular_separation_deg
            || self.warn_angular_separation_deg >= MAX_ANGLE_DEG
        {
            return Err(SpeakerArraySpecError::InvalidConfig(format!(
                "告警角间距 {:.3} 度必须大于等于最小角间距 {:.3} 度且小于 180 度",
                self.warn_angular_separation_deg, self.min_angular_separation_deg
            )));
        }
        if self.min_speakers == 0 {
            return Err(SpeakerArraySpecError::InvalidConfig(
                "最少音箱数量必须大于 0".to_string(),
            ));
        }
        if !self.min_radius_m.is_finite()
            || !self.max_radius_m.is_finite()
            || self.min_radius_m <= 0.0
            || self.max_radius_m <= self.min_radius_m
        {
            return Err(SpeakerArraySpecError::InvalidConfig(
                "音箱阵列半径范围无效，必须满足 0 < min_radius_m < max_radius_m".to_string(),
            ));
        }
        let _ = rolloff_exponent_from_db(self.default_rolloff_db)?;
        if !self.default_blur_m.is_finite() || self.default_blur_m < 0.0 {
            return Err(SpeakerArraySpecError::InvalidBlurRadius(
                self.default_blur_m,
            ));
        }
        if !self.target_power.is_finite() || self.target_power <= 0.0 {
            return Err(SpeakerArraySpecError::InvalidPowerTarget(self.target_power));
        }
        if !self.power_tolerance.is_finite() || self.power_tolerance <= 0.0 {
            return Err(SpeakerArraySpecError::InvalidConfig(
                "总声功率容差必须为正有限数".to_string(),
            ));
        }
        if !self.max_planar_z_offset_m.is_finite() || self.max_planar_z_offset_m < 0.0 {
            return Err(SpeakerArraySpecError::InvalidConfig(
                "2D 平面允许的垂直偏移必须为非负有限数".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DbapParams {
    pub rolloff_db: f64,
    pub spatial_blur_m: f64,
    pub target_power: f64,
    pub use_gain_bias: bool,
    pub mute_disabled: bool,
    pub enforce_power_conservation: bool,
}

impl Default for DbapParams {
    fn default() -> Self {
        Self {
            rolloff_db: 6.0,
            spatial_blur_m: 0.15,
            target_power: 1.0,
            use_gain_bias: true,
            mute_disabled: true,
            enforce_power_conservation: true,
        }
    }
}

impl DbapParams {
    pub fn from_config(config: &SpeakerArrayConfig) -> Self {
        Self {
            rolloff_db: config.default_rolloff_db,
            spatial_blur_m: config.default_blur_m,
            target_power: config.target_power,
            use_gain_bias: true,
            mute_disabled: true,
            enforce_power_conservation: true,
        }
    }

    pub fn validate(&self) -> Result<(), SpeakerArraySpecError> {
        let _ = rolloff_exponent_from_db(self.rolloff_db)?;
        if !self.spatial_blur_m.is_finite() || self.spatial_blur_m < 0.0 {
            return Err(SpeakerArraySpecError::InvalidBlurRadius(
                self.spatial_blur_m,
            ));
        }
        if !self.target_power.is_finite() || self.target_power <= 0.0 {
            return Err(SpeakerArraySpecError::InvalidPowerTarget(self.target_power));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerPairGap {
    pub first_id: String,
    pub second_id: String,
    pub separation_deg: f64,
    pub is_violation: bool,
    pub is_warning: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AzimuthSectorStats {
    pub sorted_azimuths_deg: Vec<f64>,
    pub largest_gap_deg: f64,
    pub smallest_gap_deg: f64,
    pub gap_ratio: f64,
    pub uniformity_score: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrayTopologyReport {
    pub dimension: ArrayDimension,
    pub active_count: usize,
    pub disabled_count: usize,
    pub min_observed_gap_deg: f64,
    pub max_observed_gap_deg: f64,
    pub centroid: Vec3,
    pub mean_radius_m: f64,
    pub pair_gaps: Vec<SpeakerPairGap>,
    pub azimuth_stats: Option<AzimuthSectorStats>,
    pub warnings: Vec<String>,
    pub violations: Vec<String>,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerWeightEntry {
    pub id: String,
    pub raw_distance_m: f64,
    pub regularized_distance_m: f64,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub relative_angle_deg: f64,
    pub raw_weight: f64,
    pub linear_gain: f64,
    pub gain_db: f64,
    pub power_share: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DbapEvaluation {
    pub source: Vec3,
    pub rolloff_exponent: f64,
    pub normalization_factor_k: f64,
    pub total_power: f64,
    pub power_error: f64,
    pub dominant_speaker_id: String,
    pub active_weight_entropy: f64,
    pub effective_speaker_count: f64,
    pub weights_by_id: BTreeMap<String, f64>,
    pub entries: Vec<SpeakerWeightEntry>,
    pub fingerprint: String,
}

#[derive(Debug, Clone)]
pub struct SpeakerArraySpec {
    config: SpeakerArrayConfig,
    speakers: BTreeMap<String, SpeakerNode>,
}

impl SpeakerArraySpec {
    pub fn new(config: SpeakerArrayConfig) -> Result<Self, SpeakerArraySpecError> {
        config.validate()?;
        Ok(Self {
            config,
            speakers: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &SpeakerArrayConfig {
        &self.config
    }

    pub fn speaker_count(&self) -> usize {
        self.speakers.len()
    }

    pub fn active_speaker_ids(&self) -> BTreeSet<String> {
        self.speakers
            .values()
            .filter(|node| node.enabled)
            .map(|node| node.id.clone())
            .collect()
    }

    pub fn register_speaker(&mut self, node: SpeakerNode) -> Result<(), SpeakerArraySpecError> {
        validate_speaker_id(&node.id)?;
        if self.speakers.contains_key(&node.id) {
            return Err(SpeakerArraySpecError::DuplicateSpeakerId(node.id));
        }
        self.validate_speaker_node(&node)?;
        self.speakers.insert(node.id.clone(), node);
        Ok(())
    }

    pub fn set_speaker_enabled(
        &mut self,
        id: &str,
        enabled: bool,
    ) -> Result<(), SpeakerArraySpecError> {
        let node = self
            .speakers
            .get_mut(id)
            .ok_or_else(|| SpeakerArraySpecError::UnknownSpeakerId(id.to_string()))?;
        node.enabled = enabled;
        Ok(())
    }

    pub fn preset_quad_planar() -> Result<Self, SpeakerArraySpecError> {
        let mut spec = Self::new(SpeakerArrayConfig::default())?;
        let r = 2.0;
        let nodes = [
            ("FL", PolarCoord::new(-45.0, 0.0, r), SpeakerRole::FullRange),
            ("FR", PolarCoord::new(45.0, 0.0, r), SpeakerRole::FullRange),
            ("RL", PolarCoord::new(-135.0, 0.0, r), SpeakerRole::Rear),
            ("RR", PolarCoord::new(135.0, 0.0, r), SpeakerRole::Rear),
        ];
        for (id, polar, role) in nodes {
            spec.register_speaker(SpeakerNode::new(id, polar.to_cartesian()?, role))?;
        }
        Ok(spec)
    }

    pub fn preset_surround_5_0() -> Result<Self, SpeakerArraySpecError> {
        let mut spec = Self::new(SpeakerArrayConfig::default())?;
        let r = 2.5;
        let nodes = [
            ("C", PolarCoord::new(0.0, 0.0, r), SpeakerRole::Center),
            ("FL", PolarCoord::new(-30.0, 0.0, r), SpeakerRole::FullRange),
            ("FR", PolarCoord::new(30.0, 0.0, r), SpeakerRole::FullRange),
            ("SL", PolarCoord::new(-110.0, 0.0, r), SpeakerRole::Surround),
            ("SR", PolarCoord::new(110.0, 0.0, r), SpeakerRole::Surround),
        ];
        for (id, polar, role) in nodes {
            spec.register_speaker(SpeakerNode::new(id, polar.to_cartesian()?, role))?;
        }
        Ok(spec)
    }

    pub fn preset_surround_7_0() -> Result<Self, SpeakerArraySpecError> {
        let mut spec = Self::new(SpeakerArrayConfig::default())?;
        let r = 3.0;
        let nodes = [
            ("C", PolarCoord::new(0.0, 0.0, r), SpeakerRole::Center),
            ("FL", PolarCoord::new(-30.0, 0.0, r), SpeakerRole::FullRange),
            ("FR", PolarCoord::new(30.0, 0.0, r), SpeakerRole::FullRange),
            ("SL", PolarCoord::new(-90.0, 0.0, r), SpeakerRole::Surround),
            ("SR", PolarCoord::new(90.0, 0.0, r), SpeakerRole::Surround),
            ("RL", PolarCoord::new(-145.0, 0.0, r), SpeakerRole::Rear),
            ("RR", PolarCoord::new(145.0, 0.0, r), SpeakerRole::Rear),
        ];
        for (id, polar, role) in nodes {
            spec.register_speaker(SpeakerNode::new(id, polar.to_cartesian()?, role))?;
        }
        Ok(spec)
    }

    pub fn preset_dome_3d_asymmetric() -> Result<Self, SpeakerArraySpecError> {
        let config = SpeakerArrayConfig {
            dimension: ArrayDimension::Spatial3D,
            min_angular_separation_deg: 20.0,
            warn_angular_separation_deg: 30.0,
            min_speakers: 4,
            ..SpeakerArrayConfig::default()
        };
        let mut spec = Self::new(config)?;
        let nodes = [
            ("C", PolarCoord::new(0.0, 0.0, 2.8), SpeakerRole::Center),
            (
                "FL",
                PolarCoord::new(-35.0, 0.0, 3.1),
                SpeakerRole::FullRange,
            ),
            (
                "FR",
                PolarCoord::new(40.0, 0.0, 2.9),
                SpeakerRole::FullRange,
            ),
            (
                "SL",
                PolarCoord::new(-105.0, 5.0, 2.7),
                SpeakerRole::Surround,
            ),
            (
                "SR",
                PolarCoord::new(112.0, -4.0, 3.2),
                SpeakerRole::Surround,
            ),
            (
                "TFL",
                PolarCoord::new(-48.0, 42.0, 2.6),
                SpeakerRole::HeightLayer,
            ),
            (
                "TFR",
                PolarCoord::new(52.0, 40.0, 2.6),
                SpeakerRole::HeightLayer,
            ),
            (
                "TOP",
                PolarCoord::new(180.0, 75.0, 2.4),
                SpeakerRole::Overhead,
            ),
        ];
        for (id, polar, role) in nodes {
            spec.register_speaker(SpeakerNode::new(id, polar.to_cartesian()?, role))?;
        }
        Ok(spec)
    }

    fn validate_speaker_node(&self, node: &SpeakerNode) -> Result<(), SpeakerArraySpecError> {
        if !node.position.is_finite() {
            return Err(SpeakerArraySpecError::InvalidCoordinates(format!(
                "音箱 {} 的坐标包含非有限数值",
                node.id
            )));
        }
        if !node.gain_bias.is_finite() || node.gain_bias <= 0.0 {
            return Err(SpeakerArraySpecError::InvalidGainBias(format!(
                "音箱 {} 的增益偏置 {:.6} 必须为正有限数",
                node.id, node.gain_bias
            )));
        }
        if !node.max_spl_db.is_finite() || node.max_spl_db <= 0.0 {
            return Err(SpeakerArraySpecError::InvalidConfig(format!(
                "音箱 {} 的最大声压级 {:.3} dB 无效",
                node.id, node.max_spl_db
            )));
        }
        if self.config.dimension == ArrayDimension::Planar2D
            && node.position.z.abs() > self.config.max_planar_z_offset_m
        {
            return Err(SpeakerArraySpecError::DimensionMismatch(format!(
                "2D 平面阵列下音箱 {} 的垂直坐标 {:.3} 米超出允许偏移 {:.3} 米",
                node.id, node.position.z, self.config.max_planar_z_offset_m
            )));
        }
        let radius = match self.config.dimension {
            ArrayDimension::Planar2D => node.position.project_xy().norm(),
            ArrayDimension::Spatial3D => node.position.norm(),
        };
        if radius <= MIN_EPS {
            return Err(SpeakerArraySpecError::ZeroRadiusVector(node.id.clone()));
        }
        if radius < self.config.min_radius_m || radius > self.config.max_radius_m {
            return Err(SpeakerArraySpecError::InvalidCoordinates(format!(
                "音箱 {} 的半径 {:.3} 米超出配置范围 [{:.3}, {:.3}] 米",
                node.id, radius, self.config.min_radius_m, self.config.max_radius_m
            )));
        }
        Ok(())
    }

    pub fn validate_topology(&self) -> Result<ArrayTopologyReport, SpeakerArraySpecError> {
        if self.speakers.is_empty() {
            return Err(SpeakerArraySpecError::EmptySpeakerArray);
        }
        let active: Vec<&SpeakerNode> = self.speakers.values().filter(|n| n.enabled).collect();
        let disabled_count = self.speakers.len() - active.len();
        let min_req = if self.config.allow_single_speaker_degraded {
            1
        } else {
            self.config.min_speakers
        };
        if active.len() < min_req {
            return Err(SpeakerArraySpecError::TooFewSpeakers {
                actual: active.len(),
                minimum: min_req,
            });
        }

        let mut centroid_acc = Vec3::new(0.0, 0.0, 0.0);
        let mut radius_acc = 0.0;
        for node in &active {
            self.validate_speaker_node(node)?;
            centroid_acc.x += node.position.x;
            centroid_acc.y += node.position.y;
            centroid_acc.z += node.position.z;
            radius_acc += match self.config.dimension {
                ArrayDimension::Planar2D => node.position.project_xy().norm(),
                ArrayDimension::Spatial3D => node.position.norm(),
            };
        }
        let inv_n = 1.0 / (active.len() as f64);
        let centroid = Vec3::new(
            centroid_acc.x * inv_n,
            centroid_acc.y * inv_n,
            centroid_acc.z * inv_n,
        );
        let mean_radius_m = radius_acc * inv_n;

        let mut pair_gaps = Vec::new();
        let mut warnings = Vec::new();
        let mut violations = Vec::new();
        let mut min_gap = f64::INFINITY;
        let mut max_gap = 0.0_f64;

        for i in 0..active.len() {
            for j in (i + 1)..active.len() {
                let first = active[i];
                let second = active[j];
                let gap = angular_distance_deg(
                    first.position,
                    second.position,
                    self.config.dimension,
                    &first.id,
                    &second.id,
                )?;
                if gap < min_gap {
                    min_gap = gap;
                }
                if gap > max_gap {
                    max_gap = gap;
                }
                let is_violation = gap < self.config.min_angular_separation_deg;
                let is_warning = !is_violation && gap < self.config.warn_angular_separation_deg;
                if is_violation {
                    violations.push(format!(
                        "音箱 {} 与 {} 的角间距 {:.3} 度小于最小允许值 {:.3} 度",
                        first.id, second.id, gap, self.config.min_angular_separation_deg
                    ));
                } else if is_warning {
                    warnings.push(format!(
                        "音箱 {} 与 {} 的角间距 {:.3} 度低于建议值 {:.3} 度",
                        first.id, second.id, gap, self.config.warn_angular_separation_deg
                    ));
                }
                pair_gaps.push(SpeakerPairGap {
                    first_id: first.id.clone(),
                    second_id: second.id.clone(),
                    separation_deg: gap,
                    is_violation,
                    is_warning,
                });
            }
        }

        if let Some(bad) = pair_gaps.iter().find(|p| p.is_violation) {
            return Err(SpeakerArraySpecError::AngularSeparationViolation {
                first_id: bad.first_id.clone(),
                second_id: bad.second_id.clone(),
                separation_deg: bad.separation_deg,
                min_required_deg: self.config.min_angular_separation_deg,
            });
        }

        if active.len() == 1 {
            min_gap = 0.0;
            max_gap = 0.0;
            warnings.push("当前处于单音箱退化模式，仅支持直通定位".to_string());
        }

        let azimuth_stats =
            if self.config.dimension == ArrayDimension::Planar2D && active.len() >= 2 {
                Some(compute_azimuth_sector_stats(&active))
            } else {
                None
            };

        let fingerprint = compute_topology_fingerprint(self.config.dimension, &active, min_gap);

        Ok(ArrayTopologyReport {
            dimension: self.config.dimension,
            active_count: active.len(),
            disabled_count,
            min_observed_gap_deg: min_gap,
            max_observed_gap_deg: max_gap,
            centroid,
            mean_radius_m,
            pair_gaps,
            azimuth_stats,
            warnings,
            violations,
            fingerprint,
        })
    }

    pub fn find_colliding_pairs(
        &self,
        threshold_deg: f64,
    ) -> Result<Vec<SpeakerPairGap>, SpeakerArraySpecError> {
        if !threshold_deg.is_finite() || threshold_deg < 0.0 || threshold_deg >= MAX_ANGLE_DEG {
            return Err(SpeakerArraySpecError::InvalidConfig(format!(
                "碰撞检测角阈值 {:.3} 度无效",
                threshold_deg
            )));
        }
        let active: Vec<&SpeakerNode> = self.speakers.values().filter(|n| n.enabled).collect();
        let mut found = Vec::new();
        for i in 0..active.len() {
            for j in (i + 1)..active.len() {
                let first = active[i];
                let second = active[j];
                let gap = angular_distance_deg(
                    first.position,
                    second.position,
                    self.config.dimension,
                    &first.id,
                    &second.id,
                )?;
                if gap < threshold_deg {
                    found.push(SpeakerPairGap {
                        first_id: first.id.clone(),
                        second_id: second.id.clone(),
                        separation_deg: gap,
                        is_violation: gap < self.config.min_angular_separation_deg,
                        is_warning: gap < self.config.warn_angular_separation_deg,
                    });
                }
            }
        }
        Ok(found)
    }

    pub fn evaluate_polar(
        &self,
        coord: PolarCoord,
        params: &DbapParams,
    ) -> Result<DbapEvaluation, SpeakerArraySpecError> {
        let cartesian = coord.to_cartesian()?;
        self.evaluate_dbap(cartesian, params)
    }

    pub fn evaluate_dbap(
        &self,
        source: Vec3,
        params: &DbapParams,
    ) -> Result<DbapEvaluation, SpeakerArraySpecError> {
        if !source.is_finite() {
            return Err(SpeakerArraySpecError::InvalidSourcePosition(
                "声源坐标包含非有限数值".to_string(),
            ));
        }
        params.validate()?;
        let _topology = self.validate_topology()?;
        let exponent = rolloff_exponent_from_db(params.rolloff_db)?;

        let eval_source = match self.config.dimension {
            ArrayDimension::Planar2D => source.project_xy(),
            ArrayDimension::Spatial3D => source,
        };
        let blur_sq = params.spatial_blur_m * params.spatial_blur_m;

        let mut raw_records: Vec<(&SpeakerNode, f64, f64, f64, f64)> = Vec::new();
        let mut raw_energy_sum = 0.0_f64;

        for node in self.speakers.values() {
            if !node.enabled && params.mute_disabled {
                continue;
            }
            let speaker_pos = match self.config.dimension {
                ArrayDimension::Planar2D => node.position.project_xy(),
                ArrayDimension::Spatial3D => node.position,
            };
            let raw_dist = eval_source.distance_to(speaker_pos);
            let reg_dist = (raw_dist * raw_dist + blur_sq).sqrt();
            let base_weight = if exponent == 0.0 {
                1.0
            } else if reg_dist <= MIN_EPS {
                1.0 / MIN_EPS.powf(exponent)
            } else {
                1.0 / reg_dist.powf(exponent)
            };
            let biased = if params.use_gain_bias {
                base_weight * node.gain_bias
            } else {
                base_weight
            };
            let rel_angle = if eval_source.norm() <= MIN_EPS {
                0.0
            } else {
                angular_distance_deg(
                    eval_source,
                    speaker_pos,
                    self.config.dimension,
                    "声源",
                    &node.id,
                )?
            };
            raw_energy_sum += biased * biased;
            raw_records.push((node, raw_dist, reg_dist, rel_angle, biased));
        }

        if raw_records.is_empty() {
            return Err(SpeakerArraySpecError::EmptySpeakerArray);
        }
        if !raw_energy_sum.is_finite() || raw_energy_sum <= MIN_EPS {
            return Err(SpeakerArraySpecError::DegenerateWeightSum(raw_energy_sum));
        }

        let norm_k = (params.target_power / raw_energy_sum).sqrt();
        let mut entries = Vec::with_capacity(raw_records.len());
        let mut weights_by_id = BTreeMap::new();
        let mut total_power = 0.0_f64;
        let mut dominant_id = String::new();
        let mut dominant_gain = -1.0_f64;

        for (node, raw_dist, reg_dist, rel_angle, raw_weight) in raw_records {
            let linear_gain = raw_weight * norm_k;
            let power = linear_gain * linear_gain;
            total_power += power;
            let gain_db = if linear_gain <= MIN_EPS {
                -240.0
            } else {
                20.0 * linear_gain.log10()
            };
            let power_share = if params.target_power > MIN_EPS {
                power / params.target_power
            } else {
                0.0
            };
            if linear_gain > dominant_gain {
                dominant_gain = linear_gain;
                dominant_id = node.id.clone();
            }
            weights_by_id.insert(node.id.clone(), linear_gain);
            entries.push(SpeakerWeightEntry {
                id: node.id.clone(),
                raw_distance_m: raw_dist,
                regularized_distance_m: reg_dist,
                azimuth_deg: node.position.azimuth_deg(),
                elevation_deg: node.position.elevation_deg(),
                relative_angle_deg: rel_angle,
                raw_weight,
                linear_gain,
                gain_db,
                power_share,
            });
        }

        let mut entropy = 0.0_f64;
        for entry in &entries {
            if entry.power_share > MIN_EPS {
                entropy -= entry.power_share * entry.power_share.ln();
            }
        }
        let effective_speaker_count = entropy.exp();
        let power_error = (total_power - params.target_power).abs();

        let fingerprint = compute_dbap_fingerprint(source, params.rolloff_db, &entries);
        let eval = DbapEvaluation {
            source,
            rolloff_exponent: exponent,
            normalization_factor_k: norm_k,
            total_power,
            power_error,
            dominant_speaker_id: dominant_id,
            active_weight_entropy: entropy,
            effective_speaker_count,
            weights_by_id,
            entries,
            fingerprint,
        };

        if params.enforce_power_conservation {
            self.verify_power_conservation(&eval, self.config.power_tolerance)?;
        }

        Ok(eval)
    }

    pub fn verify_power_conservation(
        &self,
        eval: &DbapEvaluation,
        tolerance: f64,
    ) -> Result<(), SpeakerArraySpecError> {
        if !tolerance.is_finite() || tolerance <= 0.0 {
            return Err(SpeakerArraySpecError::InvalidConfig(
                "功率守恒校验容差必须为正有限数".to_string(),
            ));
        }
        let expected = if eval.power_error > 0.0 {
            eval.total_power - eval.power_error
        } else {
            eval.total_power
        };
        let target = if (expected - self.config.target_power).abs() <= tolerance {
            self.config.target_power
        } else {
            expected
        };
        let diff = (eval.total_power - target).abs();
        if diff > tolerance {
            return Err(SpeakerArraySpecError::PowerConservationViolation {
                actual_power: eval.total_power,
                target_power: target,
                tolerance,
            });
        }
        Ok(())
    }

    pub fn evaluate_trajectory(
        &self,
        points: &[Vec3],
        params: &DbapParams,
    ) -> Result<Vec<DbapEvaluation>, SpeakerArraySpecError> {
        if points.is_empty() {
            return Err(SpeakerArraySpecError::EmptyTrajectory);
        }
        let mut results = Vec::with_capacity(points.len());
        for pt in points {
            results.push(self.evaluate_dbap(*pt, params)?);
        }
        Ok(results)
    }

    pub fn max_gain_step_along_trajectory(evals: &[DbapEvaluation]) -> f64 {
        let mut max_step = 0.0_f64;
        if evals.len() < 2 {
            return max_step;
        }
        for pair in evals.windows(2) {
            let prev = &pair[0];
            let next = &pair[1];
            for (id, prev_gain) in &prev.weights_by_id {
                let next_gain = next.weights_by_id.get(id).copied().unwrap_or(0.0);
                let step = (next_gain - prev_gain).abs();
                if step > max_step {
                    max_step = step;
                }
            }
        }
        max_step
    }

    pub fn compute_nearest_speaker_angle(
        &self,
        source: Vec3,
    ) -> Result<(String, f64), SpeakerArraySpecError> {
        if !source.is_finite() {
            return Err(SpeakerArraySpecError::InvalidSourcePosition(
                "声源坐标包含非有限数值".to_string(),
            ));
        }
        let mut best_id = String::new();
        let mut best_angle = f64::INFINITY;
        for node in self.speakers.values() {
            if !node.enabled {
                continue;
            }
            let gap = angular_distance_deg(
                source,
                node.position,
                self.config.dimension,
                "声源",
                &node.id,
            )?;
            if gap < best_angle {
                best_angle = gap;
                best_id = node.id.clone();
            }
        }
        if best_id.is_empty() {
            return Err(SpeakerArraySpecError::EmptySpeakerArray);
        }
        Ok((best_id, best_angle))
    }

    pub fn has_full_azimuth_coverage(
        &self,
        max_gap_deg: f64,
    ) -> Result<bool, SpeakerArraySpecError> {
        if !max_gap_deg.is_finite() || max_gap_deg <= 0.0 || max_gap_deg > FULL_CIRCLE_DEG {
            return Err(SpeakerArraySpecError::InvalidConfig(format!(
                "最大允许方位空隙 {:.3} 度无效",
                max_gap_deg
            )));
        }
        let active: Vec<&SpeakerNode> = self.speakers.values().filter(|n| n.enabled).collect();
        if active.len() < 3 {
            return Ok(false);
        }
        let stats = compute_azimuth_sector_stats(&active);
        Ok(stats.largest_gap_deg <= max_gap_deg)
    }

    pub fn estimate_convex_coverage_3d(&self) -> Result<bool, SpeakerArraySpecError> {
        let active: Vec<&SpeakerNode> = self.speakers.values().filter(|n| n.enabled).collect();
        if active.len() < 4 {
            return Ok(false);
        }
        let mut has_pos_x = false;
        let mut has_neg_x = false;
        let mut has_pos_y = false;
        let mut has_neg_y = false;
        let mut has_pos_z = false;
        let mut has_neg_z = false;
        for node in &active {
            let u = node.position.normalized(&node.id)?;
            if u.x > MIN_EPS {
                has_pos_x = true;
            } else if u.x < -MIN_EPS {
                has_neg_x = true;
            }
            if u.y > MIN_EPS {
                has_pos_y = true;
            } else if u.y < -MIN_EPS {
                has_neg_y = true;
            }
            if u.z > MIN_EPS {
                has_pos_z = true;
            } else if u.z < -MIN_EPS {
                has_neg_z = true;
            }
        }
        let _ = active[0].position.cross(active[1].position);
        Ok(has_pos_x && has_neg_x && has_pos_y && has_neg_y && has_pos_z && has_neg_z)
    }
}

fn validate_speaker_id(id: &str) -> Result<(), SpeakerArraySpecError> {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed != id || trimmed.len() > 64 {
        return Err(SpeakerArraySpecError::InvalidSpeakerId(id.to_string()));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(SpeakerArraySpecError::InvalidSpeakerId(id.to_string()));
    }
    Ok(())
}

fn compute_azimuth_sector_stats(active: &[&SpeakerNode]) -> AzimuthSectorStats {
    let mut azimuths: Vec<f64> = active.iter().map(|n| n.position.azimuth_deg()).collect();
    azimuths.sort_by(|a, b| a.total_cmp(b));
    let mut smallest = f64::INFINITY;
    let mut largest = 0.0_f64;
    for i in 0..azimuths.len() {
        let a = azimuths[i];
        let b = azimuths[(i + 1) % azimuths.len()];
        let mut gap = b - a;
        if i + 1 == azimuths.len() {
            gap += FULL_CIRCLE_DEG;
        }
        if gap < 0.0 {
            gap = 0.0;
        }
        if gap < smallest {
            smallest = gap;
        }
        if gap > largest {
            largest = gap;
        }
    }
    let ratio = if smallest > MIN_EPS {
        largest / smallest
    } else {
        f64::INFINITY
    };
    let ideal = FULL_CIRCLE_DEG / (azimuths.len() as f64);
    let score = if largest > MIN_EPS {
        (ideal / largest).clamp(0.0, 1.0)
    } else {
        0.0
    };
    AzimuthSectorStats {
        sorted_azimuths_deg: azimuths,
        largest_gap_deg: largest,
        smallest_gap_deg: smallest,
        gap_ratio: ratio,
        uniformity_score: score,
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= byte as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_topology_fingerprint(
    dim: ArrayDimension,
    active: &[&SpeakerNode],
    min_gap: f64,
) -> String {
    let mut h = FNV_OFFSET_BASIS;
    fnv1a_update(&mut h, dim.label().as_bytes());
    for node in active {
        fnv1a_update(&mut h, node.id.as_bytes());
        fnv1a_update(&mut h, &node.position.x.to_bits().to_le_bytes());
        fnv1a_update(&mut h, &node.position.y.to_bits().to_le_bytes());
        fnv1a_update(&mut h, &node.position.z.to_bits().to_le_bytes());
    }
    fnv1a_update(&mut h, &min_gap.to_bits().to_le_bytes());
    format!("spkr-topo-v1:{:016x}", h)
}

fn compute_dbap_fingerprint(
    source: Vec3,
    rolloff_db: f64,
    entries: &[SpeakerWeightEntry],
) -> String {
    let mut h = FNV_OFFSET_BASIS;
    fnv1a_update(&mut h, &source.x.to_bits().to_le_bytes());
    fnv1a_update(&mut h, &source.y.to_bits().to_le_bytes());
    fnv1a_update(&mut h, &source.z.to_bits().to_le_bytes());
    fnv1a_update(&mut h, &rolloff_db.to_bits().to_le_bytes());
    for e in entries {
        fnv1a_update(&mut h, e.id.as_bytes());
        fnv1a_update(&mut h, &e.linear_gain.to_bits().to_le_bytes());
    }
    format!("dbap-v1:{:016x}", h)
}

#[cfg(test)]
mod tests;
