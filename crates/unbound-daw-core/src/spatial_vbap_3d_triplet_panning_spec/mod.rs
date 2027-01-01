use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

#[cfg(test)]
mod tests;

const UNIT_NORM_EPSILON: f64 = 1e-12;
const COPLANAR_FACE_EPSILON: f64 = 1e-7;
const DEFAULT_POWER_AUDIT_TOLERANCE: f64 = 1e-6;
const DEFAULT_IDENTITY_AUDIT_TOLERANCE: f64 = 1e-9;

#[derive(Clone, Debug, PartialEq)]
pub enum VbapError {
    NonFiniteCoordinate {
        field: &'static str,
    },
    ElevationOutOfRange {
        elevation_deg: f64,
    },
    EmptySpeakerLabel {
        speaker_id: u32,
    },
    DuplicateSpeakerId {
        speaker_id: u32,
    },
    AngularSeparationViolation {
        new_speaker_id: u32,
        existing_speaker_id: u32,
        actual_deg: f64,
        min_required_deg: f64,
    },
    InvalidConfigParameter {
        field: &'static str,
        detail: String,
    },
    UnknownSpeakerId {
        speaker_id: u32,
    },
    DuplicateTripletId {
        triplet_id: u32,
    },
    DuplicateTripletSpeakers {
        speaker_ids: [u32; 3],
    },
    NonDistinctTripletSpeakers {
        speaker_ids: [u32; 3],
    },
    DegenerateTripletDeterminant {
        triplet_id: u32,
        speaker_ids: [u32; 3],
        abs_det: f64,
        min_det: f64,
    },
    IllConditionedTripletMatrix {
        triplet_id: u32,
        speaker_ids: [u32; 3],
        condition_number: f64,
        max_condition_number: f64,
    },
    ZeroDirectionVector,
    InsufficientSpeakersForHull {
        speaker_count: usize,
    },
    InvalidMdapParameter {
        field: &'static str,
        detail: String,
    },
    EmptyAuditProbes,
}

impl fmt::Display for VbapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteCoordinate { field } => {
                write!(f, "坐标字段「{field}」包含非有限浮点数")
            }
            Self::ElevationOutOfRange { elevation_deg } => {
                write!(
                    f,
                    "仰角超出有效范围 [-90.0, 90.0] 度，当前值：{elevation_deg:.4}"
                )
            }
            Self::EmptySpeakerLabel { speaker_id } => {
                write!(f, "扬声器 {speaker_id} 的名称标签不能为空")
            }
            Self::DuplicateSpeakerId { speaker_id } => {
                write!(f, "扬声器编号 {speaker_id} 重复注册")
            }
            Self::AngularSeparationViolation {
                new_speaker_id,
                existing_speaker_id,
                actual_deg,
                min_required_deg,
            } => {
                write!(
                    f,
                    "扬声器 {new_speaker_id} 与既有扬声器 {existing_speaker_id} 的球面角距为 {actual_deg:.4} 度，低于最小角距阈值 {min_required_deg:.4} 度"
                )
            }
            Self::InvalidConfigParameter { field, detail } => {
                write!(f, "配置参数「{field}」无效：{detail}")
            }
            Self::UnknownSpeakerId { speaker_id } => {
                write!(f, "三元组引用了未注册的扬声器编号 {speaker_id}")
            }
            Self::DuplicateTripletId { triplet_id } => {
                write!(f, "三元组编号 {triplet_id} 重复注册")
            }
            Self::DuplicateTripletSpeakers { speaker_ids } => {
                write!(f, "由扬声器 {:?} 构成的三元组拓扑已存在", speaker_ids)
            }
            Self::NonDistinctTripletSpeakers { speaker_ids } => {
                write!(
                    f,
                    "三元组必须由三个互不相同的扬声器组成，当前为 {:?}",
                    speaker_ids
                )
            }
            Self::DegenerateTripletDeterminant {
                triplet_id,
                speaker_ids,
                abs_det,
                min_det,
            } => {
                write!(
                    f,
                    "三元组 {triplet_id}（扬声器 {:?}）矩阵共面退化：行列式绝对值 {abs_det:.6e} 小于阈值 {min_det:.6e}",
                    speaker_ids
                )
            }
            Self::IllConditionedTripletMatrix {
                triplet_id,
                speaker_ids,
                condition_number,
                max_condition_number,
            } => {
                write!(
                    f,
                    "三元组 {triplet_id}（扬声器 {:?}）矩阵病态：条件数 {condition_number:.4} 超过上限 {max_condition_number:.4}",
                    speaker_ids
                )
            }
            Self::ZeroDirectionVector => {
                write!(f, "声源方向向量为零向量或包含非有限数值，无法归一化")
            }
            Self::InsufficientSpeakersForHull { speaker_count } => {
                write!(
                    f,
                    "构建三维凸包三元组至少需要 4 只非共面扬声器，当前仅有 {speaker_count} 只"
                )
            }
            Self::InvalidMdapParameter { field, detail } => {
                write!(f, "多方向扩散参数「{field}」无效：{detail}")
            }
            Self::EmptyAuditProbes => {
                write!(f, "误差审计探针方向列表不能为空")
            }
        }
    }
}

impl Error for VbapError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SphericalCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SphericalCoord {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, VbapError> {
        if !azimuth_deg.is_finite() {
            return Err(VbapError::NonFiniteCoordinate {
                field: "azimuth_deg",
            });
        }
        if !elevation_deg.is_finite() {
            return Err(VbapError::NonFiniteCoordinate {
                field: "elevation_deg",
            });
        }
        if !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(VbapError::ElevationOutOfRange { elevation_deg });
        }
        Ok(Self {
            azimuth_deg: normalize_azimuth_deg(azimuth_deg),
            elevation_deg: normalize_zero(elevation_deg),
        })
    }

    pub fn to_unit_vector(self) -> Vec3 {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        Vec3 {
            x: normalize_zero(cos_el * az.cos()),
            y: normalize_zero(cos_el * az.sin()),
            z: normalize_zero(el.sin()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, VbapError> {
        if !x.is_finite() {
            return Err(VbapError::NonFiniteCoordinate { field: "x" });
        }
        if !y.is_finite() {
            return Err(VbapError::NonFiniteCoordinate { field: "y" });
        }
        if !z.is_finite() {
            return Err(VbapError::NonFiniteCoordinate { field: "z" });
        }
        Ok(Self {
            x: normalize_zero(x),
            y: normalize_zero(y),
            z: normalize_zero(z),
        })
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

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
            z: self.z * factor,
        }
    }

    pub fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn normalize(self) -> Result<Self, VbapError> {
        if !self.x.is_finite() || !self.y.is_finite() || !self.z.is_finite() {
            return Err(VbapError::ZeroDirectionVector);
        }
        let n = self.norm();
        if !n.is_finite() || n <= UNIT_NORM_EPSILON {
            return Err(VbapError::ZeroDirectionVector);
        }
        Ok(Self {
            x: normalize_zero(self.x / n),
            y: normalize_zero(self.y / n),
            z: normalize_zero(self.z / n),
        })
    }

    pub fn angular_distance_deg(self, other: Self) -> f64 {
        let denom = self.norm() * other.norm();
        if denom <= UNIT_NORM_EPSILON {
            return 0.0;
        }
        let sin_part = self.cross(other).norm();
        let cos_part = self.dot(other);
        sin_part.atan2(cos_part).to_degrees()
    }

    pub fn to_spherical(self) -> Result<SphericalCoord, VbapError> {
        let u = self.normalize()?;
        let el = u.z.clamp(-1.0, 1.0).asin().to_degrees();
        let az = u.y.atan2(u.x).to_degrees();
        SphericalCoord::new(az, el)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat3 {
    pub rows: [[f64; 3]; 3],
}

impl Mat3 {
    pub fn from_columns(c0: Vec3, c1: Vec3, c2: Vec3) -> Self {
        Self {
            rows: [[c0.x, c1.x, c2.x], [c0.y, c1.y, c2.y], [c0.z, c1.z, c2.z]],
        }
    }

    pub fn mul_vec(self, v: Vec3) -> [f64; 3] {
        [
            self.rows[0][0] * v.x + self.rows[0][1] * v.y + self.rows[0][2] * v.z,
            self.rows[1][0] * v.x + self.rows[1][1] * v.y + self.rows[1][2] * v.z,
            self.rows[2][0] * v.x + self.rows[2][1] * v.y + self.rows[2][2] * v.z,
        ]
    }

    pub fn mul_mat(self, other: Self) -> Self {
        let mut rows = [[0.0; 3]; 3];
        for r in 0..3 {
            for c in 0..3 {
                rows[r][c] = self.rows[r][0] * other.rows[0][c]
                    + self.rows[r][1] * other.rows[1][c]
                    + self.rows[r][2] * other.rows[2][c];
            }
        }
        Self { rows }
    }

    pub fn norm_inf(self) -> f64 {
        let mut max_sum = 0.0_f64;
        for row in self.rows {
            let sum = row[0].abs() + row[1].abs() + row[2].abs();
            if sum > max_sum {
                max_sum = sum;
            }
        }
        max_sum
    }

    pub fn identity_residual(self) -> f64 {
        let mut max_err = 0.0_f64;
        for r in 0..3 {
            for c in 0..3 {
                let target = if r == c { 1.0 } else { 0.0 };
                let err = (self.rows[r][c] - target).abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
        max_err
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerNormMode {
    ConstantPower,
    ConstantAmplitude,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallbackRoutingPolicy {
    NearestSpeaker,
    NearestTripletProjection,
    WeightedKNearest { k: usize },
    Mute,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VbapLayoutConfig {
    pub min_angular_separation_deg: f64,
    pub min_det_threshold: f64,
    pub max_condition_number: f64,
    pub negative_gain_epsilon: f64,
    pub power_norm_mode: PowerNormMode,
    pub fallback_policy: FallbackRoutingPolicy,
    pub max_audit_angular_error_deg: f64,
}

impl Default for VbapLayoutConfig {
    fn default() -> Self {
        Self {
            min_angular_separation_deg: 5.0,
            min_det_threshold: 1e-3,
            max_condition_number: 100.0,
            negative_gain_epsilon: 1e-9,
            power_norm_mode: PowerNormMode::ConstantPower,
            fallback_policy: FallbackRoutingPolicy::NearestTripletProjection,
            max_audit_angular_error_deg: 1.0,
        }
    }
}

impl VbapLayoutConfig {
    pub fn validate(&self) -> Result<(), VbapError> {
        if !self.min_angular_separation_deg.is_finite()
            || self.min_angular_separation_deg <= 0.0
            || self.min_angular_separation_deg >= 90.0
        {
            return Err(VbapError::InvalidConfigParameter {
                field: "min_angular_separation_deg",
                detail: String::from("最小角距阈值必须位于 (0.0, 90.0) 度区间内"),
            });
        }
        if !self.min_det_threshold.is_finite()
            || self.min_det_threshold <= 0.0
            || self.min_det_threshold >= 1.0
        {
            return Err(VbapError::InvalidConfigParameter {
                field: "min_det_threshold",
                detail: String::from("行列式绝对值阈值必须位于 (0.0, 1.0) 区间内"),
            });
        }
        if !self.max_condition_number.is_finite() || self.max_condition_number < 1.0 {
            return Err(VbapError::InvalidConfigParameter {
                field: "max_condition_number",
                detail: String::from("最大条件数上限必须为不小于 1.0 的有限实数"),
            });
        }
        if !self.negative_gain_epsilon.is_finite()
            || self.negative_gain_epsilon < 0.0
            || self.negative_gain_epsilon >= 1e-2
        {
            return Err(VbapError::InvalidConfigParameter {
                field: "negative_gain_epsilon",
                detail: String::from("负增益容差必须位于 [0.0, 0.01) 区间内"),
            });
        }
        if let FallbackRoutingPolicy::WeightedKNearest { k } = self.fallback_policy
            && k == 0
        {
            return Err(VbapError::InvalidConfigParameter {
                field: "fallback_policy",
                detail: String::from("加权近邻回退策略的近邻数量 k 必须大于 0"),
            });
        }
        if !self.max_audit_angular_error_deg.is_finite()
            || self.max_audit_angular_error_deg <= 0.0
            || self.max_audit_angular_error_deg > 180.0
        {
            return Err(VbapError::InvalidConfigParameter {
                field: "max_audit_angular_error_deg",
                detail: String::from("审计角度误差上限必须位于 (0.0, 180.0] 度区间内"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpeakerSpec {
    pub id: u32,
    pub label: String,
    pub position: SphericalCoord,
    pub unit_vector: Vec3,
    pub virtual_speaker: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TripletEntry {
    pub triplet_id: u32,
    pub speaker_ids: [u32; 3],
    pub determinant: f64,
    pub condition_number: f64,
    pub inverse_matrix: Mat3,
    pub identity_residual: f64,
    pub centroid: Vec3,
    pub solid_angle_sr: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MdapConfig {
    pub spread_radius_deg: f64,
    pub virtual_source_count: usize,
    pub include_center: bool,
}

impl MdapConfig {
    pub fn validate(&self) -> Result<(), VbapError> {
        if !self.spread_radius_deg.is_finite()
            || self.spread_radius_deg < 0.0
            || self.spread_radius_deg > 90.0
        {
            return Err(VbapError::InvalidMdapParameter {
                field: "spread_radius_deg",
                detail: String::from("扩散角半径必须位于 [0.0, 90.0] 度区间内"),
            });
        }
        if self.virtual_source_count == 0 || self.virtual_source_count > 64 {
            return Err(VbapError::InvalidMdapParameter {
                field: "virtual_source_count",
                detail: String::from("虚拟扩散声源数量必须位于 1 至 64 之间"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallbackApplied {
    NearestSpeaker { speaker_id: u32 },
    NearestTripletProjection { triplet_id: u32 },
    WeightedKNearest { active_speakers: usize },
    Muted,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RoutingMode {
    DirectTriplet {
        triplet_id: u32,
    },
    MdapSpread {
        spread_radius_deg: f64,
        virtual_source_count: usize,
    },
    Fallback(FallbackApplied),
}

#[derive(Clone, Debug, PartialEq)]
pub struct VbapGainResult {
    pub source_direction: Vec3,
    pub active_triplet_id: Option<u32>,
    pub gains: BTreeMap<u32, f64>,
    pub raw_gains: Option<[f64; 3]>,
    pub power_sum: f64,
    pub amplitude_sum: f64,
    pub velocity_vector: Option<Vec3>,
    pub energy_vector: Option<Vec3>,
    pub angular_error_deg: f64,
    pub routing_mode: RoutingMode,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuditProbeEntry {
    pub probe_index: usize,
    pub direction: Vec3,
    pub routing_mode: RoutingMode,
    pub angular_error_deg: f64,
    pub power_sum: f64,
    pub power_norm_error: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VbapAuditReport {
    pub total_probes: usize,
    pub direct_triplet_hits: usize,
    pub fallback_hits: usize,
    pub muted_hits: usize,
    pub direct_max_angular_error_deg: f64,
    pub overall_max_angular_error_deg: f64,
    pub overall_mean_angular_error_deg: f64,
    pub max_power_norm_error: f64,
    pub max_matrix_identity_residual: f64,
    pub max_condition_number: f64,
    pub min_determinant_abs: f64,
    pub total_solid_angle_sr: f64,
    pub triplet_usage_counts: BTreeMap<u32, usize>,
    pub fallback_probe_indices: Vec<usize>,
    pub passed: bool,
    pub entries: Vec<AuditProbeEntry>,
}

#[derive(Clone, Debug)]
pub struct Vbap3dEngine {
    config: VbapLayoutConfig,
    speakers: BTreeMap<u32, SpeakerSpec>,
    triplets: BTreeMap<u32, TripletEntry>,
    triplet_speaker_sets: BTreeSet<[u32; 3]>,
}

impl Vbap3dEngine {
    pub fn new(config: VbapLayoutConfig) -> Result<Self, VbapError> {
        config.validate()?;
        Ok(Self {
            config,
            speakers: BTreeMap::new(),
            triplets: BTreeMap::new(),
            triplet_speaker_sets: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> VbapLayoutConfig {
        self.config
    }

    pub fn speakers(&self) -> &BTreeMap<u32, SpeakerSpec> {
        &self.speakers
    }

    pub fn triplets(&self) -> &BTreeMap<u32, TripletEntry> {
        &self.triplets
    }

    pub fn register_speaker(
        &mut self,
        id: u32,
        label: impl Into<String>,
        position: SphericalCoord,
        virtual_speaker: bool,
    ) -> Result<&SpeakerSpec, VbapError> {
        let label_str = label.into();
        if label_str.trim().is_empty() {
            return Err(VbapError::EmptySpeakerLabel { speaker_id: id });
        }
        if self.speakers.contains_key(&id) {
            return Err(VbapError::DuplicateSpeakerId { speaker_id: id });
        }
        let validated_pos = SphericalCoord::new(position.azimuth_deg, position.elevation_deg)?;
        let unit_vector = validated_pos.to_unit_vector();

        for (existing_id, existing) in &self.speakers {
            let angle = unit_vector.angular_distance_deg(existing.unit_vector);
            if angle < self.config.min_angular_separation_deg {
                return Err(VbapError::AngularSeparationViolation {
                    new_speaker_id: id,
                    existing_speaker_id: *existing_id,
                    actual_deg: angle,
                    min_required_deg: self.config.min_angular_separation_deg,
                });
            }
        }

        let spec = SpeakerSpec {
            id,
            label: label_str,
            position: validated_pos,
            unit_vector,
            virtual_speaker,
        };
        self.speakers.insert(id, spec);
        self.speakers
            .get(&id)
            .ok_or(VbapError::UnknownSpeakerId { speaker_id: id })
    }

    pub fn register_triplet(
        &mut self,
        triplet_id: u32,
        speaker_ids: [u32; 3],
    ) -> Result<&TripletEntry, VbapError> {
        if speaker_ids[0] == speaker_ids[1]
            || speaker_ids[1] == speaker_ids[2]
            || speaker_ids[0] == speaker_ids[2]
        {
            return Err(VbapError::NonDistinctTripletSpeakers { speaker_ids });
        }
        if self.triplets.contains_key(&triplet_id) {
            return Err(VbapError::DuplicateTripletId { triplet_id });
        }
        let mut canonical = speaker_ids;
        canonical.sort_unstable();
        if self.triplet_speaker_sets.contains(&canonical) {
            return Err(VbapError::DuplicateTripletSpeakers {
                speaker_ids: canonical,
            });
        }

        let s0 = self
            .speakers
            .get(&speaker_ids[0])
            .ok_or(VbapError::UnknownSpeakerId {
                speaker_id: speaker_ids[0],
            })?
            .unit_vector;
        let s1 = self
            .speakers
            .get(&speaker_ids[1])
            .ok_or(VbapError::UnknownSpeakerId {
                speaker_id: speaker_ids[1],
            })?
            .unit_vector;
        let s2 = self
            .speakers
            .get(&speaker_ids[2])
            .ok_or(VbapError::UnknownSpeakerId {
                speaker_id: speaker_ids[2],
            })?
            .unit_vector;

        let basis = Mat3::from_columns(s0, s1, s2);
        let det = s0.dot(s1.cross(s2));
        let abs_det = det.abs();
        if !abs_det.is_finite() || abs_det < self.config.min_det_threshold {
            return Err(VbapError::DegenerateTripletDeterminant {
                triplet_id,
                speaker_ids,
                abs_det,
                min_det: self.config.min_det_threshold,
            });
        }

        let r0 = s1.cross(s2).scale(1.0 / det);
        let r1 = s2.cross(s0).scale(1.0 / det);
        let r2 = s0.cross(s1).scale(1.0 / det);
        let inverse_matrix = Mat3 {
            rows: [[r0.x, r0.y, r0.z], [r1.x, r1.y, r1.z], [r2.x, r2.y, r2.z]],
        };

        let condition_number = basis.norm_inf() * inverse_matrix.norm_inf();
        if !condition_number.is_finite() || condition_number > self.config.max_condition_number {
            return Err(VbapError::IllConditionedTripletMatrix {
                triplet_id,
                speaker_ids,
                condition_number,
                max_condition_number: self.config.max_condition_number,
            });
        }

        let identity_residual = inverse_matrix.mul_mat(basis).identity_residual();
        let centroid = s0.add(s1).add(s2).normalize()?;
        let denom = 1.0 + s0.dot(s1) + s1.dot(s2) + s2.dot(s0);
        let solid_angle_sr = 2.0 * abs_det.atan2(denom);

        let entry = TripletEntry {
            triplet_id,
            speaker_ids,
            determinant: det,
            condition_number,
            inverse_matrix,
            identity_residual,
            centroid,
            solid_angle_sr,
        };
        self.triplet_speaker_sets.insert(canonical);
        self.triplets.insert(triplet_id, entry);
        self.triplets
            .get(&triplet_id)
            .ok_or(VbapError::DuplicateTripletId { triplet_id })
    }

    pub fn build_convex_hull_triplets(&mut self) -> Result<usize, VbapError> {
        let speaker_list: Vec<(u32, Vec3)> = self
            .speakers
            .iter()
            .map(|(id, spec)| (*id, spec.unit_vector))
            .collect();
        let count = speaker_list.len();
        if count < 4 {
            return Err(VbapError::InsufficientSpeakersForHull {
                speaker_count: count,
            });
        }

        let mut seen_faces: BTreeSet<Vec<u32>> = BTreeSet::new();
        let mut candidate_triplets: Vec<[u32; 3]> = Vec::new();

        for i in 0..count {
            for j in (i + 1)..count {
                for k in (j + 1)..count {
                    let a = speaker_list[i].1;
                    let b = speaker_list[j].1;
                    let c = speaker_list[k].1;
                    let raw_normal = b.sub(a).cross(c.sub(a));
                    let normal_len = raw_normal.norm();
                    if normal_len <= UNIT_NORM_EPSILON {
                        continue;
                    }
                    let mut normal = raw_normal.scale(1.0 / normal_len);
                    let origin_proj = normal.dot(a);
                    if origin_proj.abs() <= COPLANAR_FACE_EPSILON {
                        continue;
                    }
                    if origin_proj < 0.0 {
                        normal = normal.scale(-1.0);
                    }

                    let mut all_behind = true;
                    let mut face_vertices: Vec<(u32, Vec3)> = Vec::new();
                    for &(sid, pt) in &speaker_list {
                        let signed_dist = normal.dot(pt.sub(a));
                        if signed_dist > COPLANAR_FACE_EPSILON {
                            all_behind = false;
                            break;
                        }
                        if signed_dist.abs() <= COPLANAR_FACE_EPSILON {
                            face_vertices.push((sid, pt));
                        }
                    }

                    if !all_behind || face_vertices.len() < 3 {
                        continue;
                    }

                    let mut face_key: Vec<u32> = face_vertices.iter().map(|(id, _)| *id).collect();
                    face_key.sort_unstable();
                    if !seen_faces.insert(face_key) {
                        continue;
                    }

                    let ordered = order_coplanar_polygon(&face_vertices, normal);
                    if ordered.len() < 3 {
                        continue;
                    }
                    let anchor = ordered[0];
                    for idx in 1..(ordered.len() - 1) {
                        candidate_triplets.push([anchor, ordered[idx], ordered[idx + 1]]);
                    }
                }
            }
        }

        let mut next_id = match self.triplets.keys().next_back() {
            Some(last) => last.saturating_add(1),
            None => 1,
        };
        let mut added = 0_usize;

        for tri in candidate_triplets {
            let mut canonical = tri;
            canonical.sort_unstable();
            if self.triplet_speaker_sets.contains(&canonical) {
                continue;
            }
            if self.register_triplet(next_id, tri).is_ok() {
                next_id = next_id.saturating_add(1);
                added += 1;
            }
        }

        Ok(added)
    }

    pub fn solve_direction(&self, direction: Vec3) -> Result<VbapGainResult, VbapError> {
        let unit_dir = direction.normalize()?;
        let neg_eps = self.config.negative_gain_epsilon;

        let mut best_match: Option<(u32, [u32; 3], [f64; 3], f64)> = None;

        for (triplet_id, entry) in &self.triplets {
            let raw = entry.inverse_matrix.mul_vec(unit_dir);
            if !raw[0].is_finite() || !raw[1].is_finite() || !raw[2].is_finite() {
                continue;
            }
            let min_raw = raw[0].min(raw[1]).min(raw[2]);
            if min_raw < -neg_eps {
                continue;
            }
            let clamped = [raw[0].max(0.0), raw[1].max(0.0), raw[2].max(0.0)];
            let min_clamped = clamped[0].min(clamped[1]).min(clamped[2]);

            let replace = match best_match {
                None => true,
                Some((_, _, _, prev_min)) => min_clamped > prev_min + UNIT_NORM_EPSILON,
            };
            if replace {
                best_match = Some((*triplet_id, entry.speaker_ids, clamped, min_clamped));
            }
        }

        if let Some((triplet_id, speaker_ids, raw_clamped, _)) = best_match {
            let mut physical_gains: BTreeMap<u32, f64> = BTreeMap::new();
            for (idx, sid) in speaker_ids.iter().enumerate() {
                let is_virtual = match self.speakers.get(sid) {
                    Some(s) => s.virtual_speaker,
                    None => false,
                };
                if !is_virtual && raw_clamped[idx] > 0.0 {
                    physical_gains.insert(*sid, raw_clamped[idx]);
                }
            }

            if !physical_gains.is_empty() {
                normalize_gains(&mut physical_gains, self.config.power_norm_mode);
                return Ok(self.finalize_gain_result(
                    unit_dir,
                    Some(triplet_id),
                    Some(raw_clamped),
                    physical_gains,
                    RoutingMode::DirectTriplet { triplet_id },
                ));
            }
        }

        Ok(self.solve_fallback(unit_dir))
    }

    pub fn solve_spherical(&self, coord: SphericalCoord) -> Result<VbapGainResult, VbapError> {
        let valid = SphericalCoord::new(coord.azimuth_deg, coord.elevation_deg)?;
        self.solve_direction(valid.to_unit_vector())
    }

    pub fn solve_mdap(
        &self,
        direction: Vec3,
        mdap: MdapConfig,
    ) -> Result<VbapGainResult, VbapError> {
        mdap.validate()?;
        let unit_dir = direction.normalize()?;

        if mdap.spread_radius_deg <= 1e-6 {
            return self.solve_direction(unit_dir);
        }

        let (tangent_u, tangent_v) = build_tangent_basis(unit_dir)?;
        let radius_rad = mdap.spread_radius_deg.to_radians();
        let cos_r = radius_rad.cos();
        let sin_r = radius_rad.sin();

        let mut virtual_dirs: Vec<Vec3> =
            Vec::with_capacity(mdap.virtual_source_count + usize::from(mdap.include_center));
        if mdap.include_center {
            virtual_dirs.push(unit_dir);
        }
        for idx in 0..mdap.virtual_source_count {
            let phi = 2.0 * PI * (idx as f64) / (mdap.virtual_source_count as f64);
            let ring_vec = tangent_u
                .scale(phi.cos())
                .add(tangent_v.scale(phi.sin()))
                .scale(sin_r);
            let dir = unit_dir.scale(cos_r).add(ring_vec).normalize()?;
            virtual_dirs.push(dir);
        }

        let mut accumulated: BTreeMap<u32, f64> = BTreeMap::new();
        for vdir in &virtual_dirs {
            let sub = self.solve_direction(*vdir)?;
            for (sid, gain) in sub.gains {
                if gain > 0.0 {
                    let slot = accumulated.entry(sid).or_insert(0.0);
                    *slot += gain;
                }
            }
        }

        if accumulated.is_empty() {
            return Ok(self.finalize_gain_result(
                unit_dir,
                None,
                None,
                accumulated,
                RoutingMode::Fallback(FallbackApplied::Muted),
            ));
        }

        normalize_gains(&mut accumulated, self.config.power_norm_mode);
        Ok(self.finalize_gain_result(
            unit_dir,
            None,
            None,
            accumulated,
            RoutingMode::MdapSpread {
                spread_radius_deg: mdap.spread_radius_deg,
                virtual_source_count: virtual_dirs.len(),
            },
        ))
    }

    pub fn audit_directions(&self, probes: &[Vec3]) -> Result<VbapAuditReport, VbapError> {
        if probes.is_empty() {
            return Err(VbapError::EmptyAuditProbes);
        }

        let mut entries: Vec<AuditProbeEntry> = Vec::with_capacity(probes.len());
        let mut direct_triplet_hits = 0_usize;
        let mut fallback_hits = 0_usize;
        let mut muted_hits = 0_usize;
        let mut direct_max_angular_error_deg = 0.0_f64;
        let mut overall_max_angular_error_deg = 0.0_f64;
        let mut overall_error_sum = 0.0_f64;
        let mut max_power_norm_error = 0.0_f64;
        let mut triplet_usage_counts: BTreeMap<u32, usize> = BTreeMap::new();
        let mut fallback_probe_indices: Vec<usize> = Vec::new();

        for (probe_index, raw_dir) in probes.iter().enumerate() {
            let result = self.solve_direction(*raw_dir)?;
            let is_muted = matches!(
                result.routing_mode,
                RoutingMode::Fallback(FallbackApplied::Muted)
            );
            let power_norm_error = if is_muted {
                0.0
            } else {
                match self.config.power_norm_mode {
                    PowerNormMode::ConstantPower => (result.power_sum - 1.0).abs(),
                    PowerNormMode::ConstantAmplitude => (result.amplitude_sum - 1.0).abs(),
                }
            };

            if power_norm_error > max_power_norm_error {
                max_power_norm_error = power_norm_error;
            }
            if result.angular_error_deg > overall_max_angular_error_deg {
                overall_max_angular_error_deg = result.angular_error_deg;
            }
            overall_error_sum += result.angular_error_deg;

            match result.routing_mode {
                RoutingMode::DirectTriplet { triplet_id } => {
                    direct_triplet_hits += 1;
                    *triplet_usage_counts.entry(triplet_id).or_insert(0) += 1;
                    if result.angular_error_deg > direct_max_angular_error_deg {
                        direct_max_angular_error_deg = result.angular_error_deg;
                    }
                }
                RoutingMode::Fallback(FallbackApplied::Muted) => {
                    muted_hits += 1;
                    fallback_hits += 1;
                    fallback_probe_indices.push(probe_index);
                }
                RoutingMode::Fallback(_) => {
                    fallback_hits += 1;
                    fallback_probe_indices.push(probe_index);
                }
                RoutingMode::MdapSpread { .. } => {}
            }

            entries.push(AuditProbeEntry {
                probe_index,
                direction: result.source_direction,
                routing_mode: result.routing_mode,
                angular_error_deg: result.angular_error_deg,
                power_sum: result.power_sum,
                power_norm_error,
            });
        }

        let mut max_matrix_identity_residual = 0.0_f64;
        let mut max_condition_number = 0.0_f64;
        let mut min_determinant_abs = f64::INFINITY;
        let mut total_solid_angle_sr = 0.0_f64;

        for entry in self.triplets.values() {
            if entry.identity_residual > max_matrix_identity_residual {
                max_matrix_identity_residual = entry.identity_residual;
            }
            if entry.condition_number > max_condition_number {
                max_condition_number = entry.condition_number;
            }
            let abs_det = entry.determinant.abs();
            if abs_det < min_determinant_abs {
                min_determinant_abs = abs_det;
            }
            total_solid_angle_sr += entry.solid_angle_sr;
        }
        if self.triplets.is_empty() {
            min_determinant_abs = 0.0;
        }

        let overall_mean_angular_error_deg = overall_error_sum / (probes.len() as f64);
        let passed = max_power_norm_error <= DEFAULT_POWER_AUDIT_TOLERANCE
            && max_matrix_identity_residual <= DEFAULT_IDENTITY_AUDIT_TOLERANCE
            && direct_max_angular_error_deg <= self.config.max_audit_angular_error_deg;

        Ok(VbapAuditReport {
            total_probes: probes.len(),
            direct_triplet_hits,
            fallback_hits,
            muted_hits,
            direct_max_angular_error_deg,
            overall_max_angular_error_deg,
            overall_mean_angular_error_deg,
            max_power_norm_error,
            max_matrix_identity_residual,
            max_condition_number,
            min_determinant_abs,
            total_solid_angle_sr,
            triplet_usage_counts,
            fallback_probe_indices,
            passed,
            entries,
        })
    }

    fn solve_fallback(&self, unit_dir: Vec3) -> VbapGainResult {
        match self.config.fallback_policy {
            FallbackRoutingPolicy::Mute => self.finalize_gain_result(
                unit_dir,
                None,
                None,
                BTreeMap::new(),
                RoutingMode::Fallback(FallbackApplied::Muted),
            ),
            FallbackRoutingPolicy::NearestSpeaker => self.solve_nearest_speaker(unit_dir),
            FallbackRoutingPolicy::NearestTripletProjection => {
                let mut best_triplet: Option<(u32, f64, [u32; 3], [f64; 3])> = None;
                for (triplet_id, entry) in &self.triplets {
                    let raw = entry.inverse_matrix.mul_vec(unit_dir);
                    let clamped = [raw[0].max(0.0), raw[1].max(0.0), raw[2].max(0.0)];
                    let has_physical = entry.speaker_ids.iter().enumerate().any(|(i, sid)| {
                        clamped[i] > 0.0
                            && match self.speakers.get(sid) {
                                Some(s) => !s.virtual_speaker,
                                None => false,
                            }
                    });
                    if !has_physical {
                        continue;
                    }
                    let dist = unit_dir.angular_distance_deg(entry.centroid);
                    let replace = match best_triplet {
                        None => true,
                        Some((_, prev_dist, _, _)) => dist + UNIT_NORM_EPSILON < prev_dist,
                    };
                    if replace {
                        best_triplet = Some((*triplet_id, dist, entry.speaker_ids, clamped));
                    }
                }

                if let Some((triplet_id, _, speaker_ids, clamped)) = best_triplet {
                    let mut gains: BTreeMap<u32, f64> = BTreeMap::new();
                    for (idx, sid) in speaker_ids.iter().enumerate() {
                        let is_virtual = match self.speakers.get(sid) {
                            Some(s) => s.virtual_speaker,
                            None => true,
                        };
                        if !is_virtual && clamped[idx] > 0.0 {
                            gains.insert(*sid, clamped[idx]);
                        }
                    }
                    if !gains.is_empty() {
                        normalize_gains(&mut gains, self.config.power_norm_mode);
                        return self.finalize_gain_result(
                            unit_dir,
                            Some(triplet_id),
                            Some(clamped),
                            gains,
                            RoutingMode::Fallback(FallbackApplied::NearestTripletProjection {
                                triplet_id,
                            }),
                        );
                    }
                }
                self.solve_nearest_speaker(unit_dir)
            }
            FallbackRoutingPolicy::WeightedKNearest { k } => {
                let mut candidates: Vec<(u32, f64)> = self
                    .speakers
                    .iter()
                    .filter(|(_, spec)| !spec.virtual_speaker)
                    .map(|(id, spec)| (*id, unit_dir.angular_distance_deg(spec.unit_vector)))
                    .collect();
                candidates.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
                candidates.truncate(k);

                let mut gains: BTreeMap<u32, f64> = BTreeMap::new();
                for (sid, angle_deg) in &candidates {
                    let weight = 1.0 / (angle_deg + 1.0);
                    gains.insert(*sid, weight);
                }

                if gains.is_empty() {
                    return self.finalize_gain_result(
                        unit_dir,
                        None,
                        None,
                        gains,
                        RoutingMode::Fallback(FallbackApplied::Muted),
                    );
                }
                let active_speakers = gains.len();
                normalize_gains(&mut gains, self.config.power_norm_mode);
                self.finalize_gain_result(
                    unit_dir,
                    None,
                    None,
                    gains,
                    RoutingMode::Fallback(FallbackApplied::WeightedKNearest { active_speakers }),
                )
            }
        }
    }

    fn solve_nearest_speaker(&self, unit_dir: Vec3) -> VbapGainResult {
        let mut nearest: Option<(u32, f64)> = None;
        for (id, spec) in &self.speakers {
            if spec.virtual_speaker {
                continue;
            }
            let dist = unit_dir.angular_distance_deg(spec.unit_vector);
            let replace = match nearest {
                None => true,
                Some((_, prev_dist)) => dist + UNIT_NORM_EPSILON < prev_dist,
            };
            if replace {
                nearest = Some((*id, dist));
            }
        }

        if let Some((speaker_id, _)) = nearest {
            let mut gains: BTreeMap<u32, f64> = BTreeMap::new();
            gains.insert(speaker_id, 1.0);
            self.finalize_gain_result(
                unit_dir,
                None,
                None,
                gains,
                RoutingMode::Fallback(FallbackApplied::NearestSpeaker { speaker_id }),
            )
        } else {
            self.finalize_gain_result(
                unit_dir,
                None,
                None,
                BTreeMap::new(),
                RoutingMode::Fallback(FallbackApplied::Muted),
            )
        }
    }

    fn finalize_gain_result(
        &self,
        source_direction: Vec3,
        active_triplet_id: Option<u32>,
        raw_gains: Option<[f64; 3]>,
        gains: BTreeMap<u32, f64>,
        routing_mode: RoutingMode,
    ) -> VbapGainResult {
        let mut power_sum = 0.0_f64;
        let mut amplitude_sum = 0.0_f64;
        let mut vel_accum = Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let mut eng_accum = Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };

        for (sid, gain) in &gains {
            power_sum += gain * gain;
            amplitude_sum += *gain;
            if let Some(spec) = self.speakers.get(sid) {
                vel_accum = vel_accum.add(spec.unit_vector.scale(*gain));
                eng_accum = eng_accum.add(spec.unit_vector.scale(gain * gain));
            }
        }

        let velocity_vector = vel_accum.normalize().ok();
        let energy_vector = eng_accum.normalize().ok();
        let angular_error_deg = match velocity_vector {
            Some(v) => source_direction.angular_distance_deg(v),
            None => 180.0,
        };

        VbapGainResult {
            source_direction,
            active_triplet_id,
            gains,
            raw_gains,
            power_sum,
            amplitude_sum,
            velocity_vector,
            energy_vector,
            angular_error_deg,
            routing_mode,
        }
    }
}

pub fn build_octahedron_layout(config: VbapLayoutConfig) -> Result<Vbap3dEngine, VbapError> {
    let mut engine = Vbap3dEngine::new(config)?;
    let preset = [
        (1_u32, "正前", 0.0, 0.0),
        (2_u32, "正左", 90.0, 0.0),
        (3_u32, "正后", 180.0, 0.0),
        (4_u32, "正右", -90.0, 0.0),
        (5_u32, "天顶", 0.0, 90.0),
        (6_u32, "天底", 0.0, -90.0),
    ];
    for (id, label, az, el) in preset {
        engine.register_speaker(id, label, SphericalCoord::new(az, el)?, false)?;
    }
    engine.build_convex_hull_triplets()?;
    Ok(engine)
}

pub fn build_cube_layout(config: VbapLayoutConfig) -> Result<Vbap3dEngine, VbapError> {
    let mut engine = Vbap3dEngine::new(config)?;
    let el = (1.0_f64 / 3.0_f64.sqrt()).asin().to_degrees();
    let preset = [
        (1_u32, "上前左", 45.0, el),
        (2_u32, "上前右", -45.0, el),
        (3_u32, "上后左", 135.0, el),
        (4_u32, "上后右", -135.0, el),
        (5_u32, "下前左", 45.0, -el),
        (6_u32, "下前右", -45.0, -el),
        (7_u32, "下后左", 135.0, -el),
        (8_u32, "下后右", -135.0, -el),
    ];
    for (id, label, az, elev) in preset {
        engine.register_speaker(id, label, SphericalCoord::new(az, elev)?, false)?;
    }
    engine.build_convex_hull_triplets()?;
    Ok(engine)
}

pub fn build_dome_7_1_4_layout(
    config: VbapLayoutConfig,
    include_virtual_nadir: bool,
) -> Result<Vbap3dEngine, VbapError> {
    let mut engine = Vbap3dEngine::new(config)?;
    let preset = [
        (1_u32, "前左", 30.0, 0.0, false),
        (2_u32, "中置", 0.0, 0.0, false),
        (3_u32, "前右", -30.0, 0.0, false),
        (4_u32, "侧左", 90.0, 0.0, false),
        (5_u32, "侧右", -90.0, 0.0, false),
        (6_u32, "后左", 140.0, 0.0, false),
        (7_u32, "后右", -140.0, 0.0, false),
        (8_u32, "顶部前左", 45.0, 45.0, false),
        (9_u32, "顶部前右", -45.0, 45.0, false),
        (10_u32, "顶部后左", 135.0, 45.0, false),
        (11_u32, "顶部后右", -135.0, 45.0, false),
    ];
    for (id, label, az, el, is_virtual) in preset {
        engine.register_speaker(id, label, SphericalCoord::new(az, el)?, is_virtual)?;
    }
    if include_virtual_nadir {
        engine.register_speaker(99, "虚拟天底", SphericalCoord::new(0.0, -90.0)?, true)?;
    }
    engine.build_convex_hull_triplets()?;
    Ok(engine)
}

pub fn build_fibonacci_sphere_probes(count: usize) -> Result<Vec<Vec3>, VbapError> {
    if count == 0 {
        return Err(VbapError::EmptyAuditProbes);
    }
    let golden_angle = PI * (3.0 - 5.0_f64.sqrt());
    let mut probes = Vec::with_capacity(count);
    for idx in 0..count {
        let z = 1.0 - (2.0 * (idx as f64) + 1.0) / (count as f64);
        let radius = (1.0 - z * z).max(0.0).sqrt();
        let theta = golden_angle * (idx as f64);
        let vec = Vec3 {
            x: normalize_zero(radius * theta.cos()),
            y: normalize_zero(radius * theta.sin()),
            z: normalize_zero(z),
        };
        probes.push(vec.normalize()?);
    }
    Ok(probes)
}

fn normalize_azimuth_deg(deg: f64) -> f64 {
    let mut a = deg % 360.0;
    if a > 180.0 {
        a -= 360.0;
    }
    if a <= -180.0 {
        a += 360.0;
    }
    normalize_zero(a)
}

fn normalize_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn normalize_gains(gains: &mut BTreeMap<u32, f64>, mode: PowerNormMode) {
    let denom = match mode {
        PowerNormMode::ConstantPower => gains.values().map(|g| g * g).sum::<f64>().sqrt(),
        PowerNormMode::ConstantAmplitude => gains.values().sum::<f64>(),
    };
    if denom <= UNIT_NORM_EPSILON {
        gains.clear();
        return;
    }
    for g in gains.values_mut() {
        *g /= denom;
    }
}

fn build_tangent_basis(unit_dir: Vec3) -> Result<(Vec3, Vec3), VbapError> {
    let reference = if unit_dir.z.abs() > 0.9 {
        Vec3 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        }
    } else {
        Vec3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }
    };
    let u = reference.cross(unit_dir).normalize()?;
    let v = unit_dir.cross(u).normalize()?;
    Ok((u, v))
}

fn order_coplanar_polygon(vertices: &[(u32, Vec3)], normal: Vec3) -> Vec<u32> {
    let mut centroid = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    for (_, pt) in vertices {
        centroid = centroid.add(*pt);
    }
    let inv_len = 1.0 / (vertices.len() as f64);
    centroid = centroid.scale(inv_len);

    let Ok((axis_u, axis_v)) = build_tangent_basis(normal) else {
        return Vec::new();
    };

    let mut with_angle: Vec<(u32, f64)> = vertices
        .iter()
        .map(|(id, pt)| {
            let rel = pt.sub(centroid);
            let angle = rel.dot(axis_v).atan2(rel.dot(axis_u));
            (*id, angle)
        })
        .collect();
    with_angle.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));

    let mut ids: Vec<u32> = with_angle.into_iter().map(|(id, _)| id).collect();
    if let Some((min_pos, _)) = ids.iter().enumerate().min_by_key(|(_, id)| **id) {
        ids.rotate_left(min_pos);
    }
    ids
}
