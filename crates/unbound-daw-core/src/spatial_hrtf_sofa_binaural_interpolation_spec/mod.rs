use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const EPSILON: f64 = 1e-9;
const MIN_VALID_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_VALID_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_HEAD_RADIUS_M: f64 = 0.25;
const MIN_HEAD_RADIUS_M: f64 = 0.04;
const REFERENCE_EQ_PROBE_FREQ_HZ: f64 = 1_000.0;

#[derive(Debug, Clone, PartialEq)]
pub enum SpatialHrtfError {
    InvalidDatasetMetadata {
        reason: String,
    },
    InvalidSphericalCoordinate {
        reason: String,
    },
    InvalidCartesianVector {
        reason: String,
    },
    InvalidHrirMeasurement {
        node_id: u32,
        reason: String,
    },
    DuplicateNodeId {
        node_id: u32,
    },
    InvalidTriangleTopology {
        triangle_id: u32,
        reason: String,
    },
    EmptySamplingGrid,
    InvalidItdConfiguration {
        reason: String,
    },
    InvalidReconstructionConfig {
        reason: String,
    },
    InvalidHeadPose {
        reason: String,
    },
    InvalidDistanceConfig {
        reason: String,
    },
    InvalidDiffuseFieldEq {
        reason: String,
    },
    AngularErrorBudgetExceeded {
        source_id: String,
        actual_deg: f64,
        max_allowed_deg: f64,
    },
    EmptySourceSet,
}

impl fmt::Display for SpatialHrtfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDatasetMetadata { reason } => {
                write!(f, "无效的 SOFA 数据集元数据：{reason}")
            }
            Self::InvalidSphericalCoordinate { reason } => {
                write!(f, "无效的球面坐标：{reason}")
            }
            Self::InvalidCartesianVector { reason } => {
                write!(f, "无效的笛卡尔向量：{reason}")
            }
            Self::InvalidHrirMeasurement { node_id, reason } => {
                write!(f, "节点 {node_id} 的 HRIR 测量数据无效：{reason}")
            }
            Self::DuplicateNodeId { node_id } => {
                write!(f, "采样网格中存在重复的测量节点编号：{node_id}")
            }
            Self::InvalidTriangleTopology {
                triangle_id,
                reason,
            } => {
                write!(f, "球面三角形 {triangle_id} 拓扑无效：{reason}")
            }
            Self::EmptySamplingGrid => {
                write!(f, "SOFA 采样网格为空，无法执行双耳插值")
            }
            Self::InvalidItdConfiguration { reason } => {
                write!(f, "无效的 ITD 建模配置：{reason}")
            }
            Self::InvalidReconstructionConfig { reason } => {
                write!(f, "无效的最小相位 HRIR 重构配置：{reason}")
            }
            Self::InvalidHeadPose { reason } => {
                write!(f, "无效的头部追踪姿态：{reason}")
            }
            Self::InvalidDistanceConfig { reason } => {
                write!(f, "无效的距离衰减与近场补偿配置：{reason}")
            }
            Self::InvalidDiffuseFieldEq { reason } => {
                write!(f, "无效的耳机弥散场均衡配置：{reason}")
            }
            Self::AngularErrorBudgetExceeded {
                source_id,
                actual_deg,
                max_allowed_deg,
            } => {
                write!(
                    f,
                    "声源 {source_id} 的插值角度误差 {actual_deg:.3} 度超出允许上限 {max_allowed_deg:.3} 度"
                )
            }
            Self::EmptySourceSet => {
                write!(f, "双耳渲染计划中至少需要包含一个有效声源")
            }
        }
    }
}

impl std::error::Error for SpatialHrtfError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartesianVec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl CartesianVec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, SpatialHrtfError> {
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(SpatialHrtfError::InvalidCartesianVector {
                reason: "向量分量必须为有限实数".to_string(),
            });
        }
        Ok(Self { x, y, z })
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn validate_finite(&self) -> Result<(), SpatialHrtfError> {
        if !self.x.is_finite() || !self.y.is_finite() || !self.z.is_finite() {
            return Err(SpatialHrtfError::InvalidCartesianVector {
                reason: "向量包含非有限数值".to_string(),
            });
        }
        Ok(())
    }

    pub fn norm(&self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn normalize(&self) -> Result<Self, SpatialHrtfError> {
        self.validate_finite()?;
        let length = self.norm();
        if length <= EPSILON {
            return Err(SpatialHrtfError::InvalidCartesianVector {
                reason: "零向量无法归一化为单位方向向量".to_string(),
            });
        }
        Ok(Self {
            x: self.x / length,
            y: self.y / length,
            z: self.z / length,
        })
    }

    pub fn dot(&self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(&self, other: Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    pub fn sub(&self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    pub fn add(&self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }

    pub fn scale(&self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
            z: self.z * factor,
        }
    }

    pub fn angular_distance_deg(&self, other: Self) -> Result<f64, SpatialHrtfError> {
        let a = self.normalize()?;
        let b = other.normalize()?;
        let cos_angle = a.dot(b).clamp(-1.0, 1.0);
        Ok(cos_angle.acos().to_degrees())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalCoordinate {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

impl SphericalCoordinate {
    pub fn normalize_azimuth_deg(azimuth_deg: f64) -> f64 {
        let wrapped = (azimuth_deg + 180.0).rem_euclid(360.0) - 180.0;
        if (wrapped - 180.0).abs() <= EPSILON || (wrapped + 180.0).abs() <= EPSILON {
            -180.0
        } else if wrapped.abs() <= EPSILON {
            0.0
        } else {
            wrapped
        }
    }

    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        distance_m: f64,
    ) -> Result<Self, SpatialHrtfError> {
        if !azimuth_deg.is_finite() || !elevation_deg.is_finite() || !distance_m.is_finite() {
            return Err(SpatialHrtfError::InvalidSphericalCoordinate {
                reason: "方位角、仰角与距离必须为有限实数".to_string(),
            });
        }
        if !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(SpatialHrtfError::InvalidSphericalCoordinate {
                reason: "仰角必须位于 -90 度至 90 度闭区间内".to_string(),
            });
        }
        if distance_m <= EPSILON {
            return Err(SpatialHrtfError::InvalidSphericalCoordinate {
                reason: "声源距离必须大于零".to_string(),
            });
        }
        Ok(Self {
            azimuth_deg: Self::normalize_azimuth_deg(azimuth_deg),
            elevation_deg,
            distance_m,
        })
    }

    pub fn validate(&self) -> Result<(), SpatialHrtfError> {
        let _ = Self::new(self.azimuth_deg, self.elevation_deg, self.distance_m)?;
        Ok(())
    }

    pub fn to_unit_cartesian(&self) -> Result<CartesianVec3, SpatialHrtfError> {
        self.validate()?;
        let az_rad = self.azimuth_deg.to_radians();
        let el_rad = self.elevation_deg.to_radians();
        let cos_el = el_rad.cos();
        CartesianVec3::new(cos_el * az_rad.sin(), cos_el * az_rad.cos(), el_rad.sin())
    }

    pub fn to_cartesian(&self) -> Result<CartesianVec3, SpatialHrtfError> {
        let unit = self.to_unit_cartesian()?;
        Ok(unit.scale(self.distance_m))
    }

    pub fn from_cartesian(vec: CartesianVec3) -> Result<Self, SpatialHrtfError> {
        vec.validate_finite()?;
        let distance_m = vec.norm();
        if distance_m <= EPSILON {
            return Err(SpatialHrtfError::InvalidSphericalCoordinate {
                reason: "声源与听者位置重合，无法计算球面方向".to_string(),
            });
        }
        let elevation_deg = (vec.z / distance_m).clamp(-1.0, 1.0).asin().to_degrees();
        let azimuth_deg = if vec.x.abs() <= EPSILON && vec.y.abs() <= EPSILON {
            0.0
        } else {
            vec.x.atan2(vec.y).to_degrees()
        };
        Self::new(azimuth_deg, elevation_deg, distance_m)
    }

    pub fn great_circle_distance_deg(&self, other: &Self) -> Result<f64, SpatialHrtfError> {
        let a = self.to_unit_cartesian()?;
        let b = other.to_unit_cartesian()?;
        a.angular_distance_deg(b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SofaConvention {
    SimpleFreeFieldHrir,
    GeneralFir,
    MultiSpeakerBrir,
    SimpleFreeFieldSos,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SofaDatasetMetadata {
    pub dataset_id: String,
    pub convention: SofaConvention,
    pub sample_rate_hz: u32,
    pub hrir_length_samples: usize,
    pub head_radius_m: f64,
    pub listener_ear_spacing_m: f64,
    pub is_minimum_phase: bool,
    pub diffuse_field_equalized: bool,
}

impl SofaDatasetMetadata {
    pub fn validate(&self) -> Result<(), SpatialHrtfError> {
        if self.dataset_id.trim().is_empty() {
            return Err(SpatialHrtfError::InvalidDatasetMetadata {
                reason: "数据集标识不能为空".to_string(),
            });
        }
        if !(MIN_VALID_SAMPLE_RATE_HZ..=MAX_VALID_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(SpatialHrtfError::InvalidDatasetMetadata {
                reason: format!(
                    "采样率 {} Hz 超出允许范围 [{}, {}]",
                    self.sample_rate_hz, MIN_VALID_SAMPLE_RATE_HZ, MAX_VALID_SAMPLE_RATE_HZ
                ),
            });
        }
        if self.hrir_length_samples < 8 || self.hrir_length_samples > 65_536 {
            return Err(SpatialHrtfError::InvalidDatasetMetadata {
                reason: "HRIR 脉冲响应长度必须位于 8 至 65536 采样点之间".to_string(),
            });
        }
        if !self.head_radius_m.is_finite()
            || !(MIN_HEAD_RADIUS_M..=MAX_HEAD_RADIUS_M).contains(&self.head_radius_m)
        {
            return Err(SpatialHrtfError::InvalidDatasetMetadata {
                reason: "头模半径必须位于 0.04 米至 0.25 米之间".to_string(),
            });
        }
        if !self.listener_ear_spacing_m.is_finite()
            || self.listener_ear_spacing_m < self.head_radius_m * 1.5
            || self.listener_ear_spacing_m > self.head_radius_m * 2.5
        {
            return Err(SpatialHrtfError::InvalidDatasetMetadata {
                reason: "双耳间距与头模半径比例失真".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HrirMeasurementNode {
    pub node_id: u32,
    pub position: SphericalCoordinate,
    pub left_hrir: Vec<f64>,
    pub right_hrir: Vec<f64>,
    pub measured_itd_us: f64,
    pub measured_ild_db: f64,
}

impl HrirMeasurementNode {
    pub fn validate(&self, expected_len: usize) -> Result<(), SpatialHrtfError> {
        self.position.validate()?;
        if self.left_hrir.len() != expected_len || self.right_hrir.len() != expected_len {
            return Err(SpatialHrtfError::InvalidHrirMeasurement {
                node_id: self.node_id,
                reason: format!("左右耳 HRIR 长度必须均为 {expected_len} 采样点"),
            });
        }
        if self.left_hrir.iter().any(|v| !v.is_finite())
            || self.right_hrir.iter().any(|v| !v.is_finite())
        {
            return Err(SpatialHrtfError::InvalidHrirMeasurement {
                node_id: self.node_id,
                reason: "HRIR 抽头系数包含非有限数值".to_string(),
            });
        }
        if !self.measured_itd_us.is_finite() || self.measured_itd_us.abs() > 2_500.0 {
            return Err(SpatialHrtfError::InvalidHrirMeasurement {
                node_id: self.node_id,
                reason: "实测 ITD 超出合理人耳物理范围（正负 2500 微秒）".to_string(),
            });
        }
        if !self.measured_ild_db.is_finite() || self.measured_ild_db.abs() > 60.0 {
            return Err(SpatialHrtfError::InvalidHrirMeasurement {
                node_id: self.node_id,
                reason: "实测 ILD 超出合理物理范围（正负 60 dB）".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SphericalTriangle {
    pub triangle_id: u32,
    pub vertex_node_ids: [u32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct SofaSamplingGrid {
    pub metadata: SofaDatasetMetadata,
    pub nodes: BTreeMap<u32, HrirMeasurementNode>,
    pub triangles: Vec<SphericalTriangle>,
}

impl SofaSamplingGrid {
    pub fn new(metadata: SofaDatasetMetadata) -> Result<Self, SpatialHrtfError> {
        metadata.validate()?;
        Ok(Self {
            metadata,
            nodes: BTreeMap::new(),
            triangles: Vec::new(),
        })
    }

    pub fn insert_node(&mut self, node: HrirMeasurementNode) -> Result<(), SpatialHrtfError> {
        node.validate(self.metadata.hrir_length_samples)?;
        if self.nodes.contains_key(&node.node_id) {
            return Err(SpatialHrtfError::DuplicateNodeId {
                node_id: node.node_id,
            });
        }
        self.nodes.insert(node.node_id, node);
        Ok(())
    }

    pub fn add_triangle(&mut self, triangle: SphericalTriangle) -> Result<(), SpatialHrtfError> {
        self.validate_triangle(&triangle)?;
        self.triangles.push(triangle);
        Ok(())
    }

    fn validate_triangle(&self, triangle: &SphericalTriangle) -> Result<(), SpatialHrtfError> {
        let [a, b, c] = triangle.vertex_node_ids;
        if a == b || b == c || a == c {
            return Err(SpatialHrtfError::InvalidTriangleTopology {
                triangle_id: triangle.triangle_id,
                reason: "球面三角形的三个顶点编号必须互不相同".to_string(),
            });
        }
        let na = self
            .nodes
            .get(&a)
            .ok_or_else(|| SpatialHrtfError::InvalidTriangleTopology {
                triangle_id: triangle.triangle_id,
                reason: format!("引用的顶点节点 {a} 不存在"),
            })?;
        let nb = self
            .nodes
            .get(&b)
            .ok_or_else(|| SpatialHrtfError::InvalidTriangleTopology {
                triangle_id: triangle.triangle_id,
                reason: format!("引用的顶点节点 {b} 不存在"),
            })?;
        let nc = self
            .nodes
            .get(&c)
            .ok_or_else(|| SpatialHrtfError::InvalidTriangleTopology {
                triangle_id: triangle.triangle_id,
                reason: format!("引用的顶点节点 {c} 不存在"),
            })?;
        let va = na.position.to_unit_cartesian()?;
        let vb = nb.position.to_unit_cartesian()?;
        let vc = nc.position.to_unit_cartesian()?;
        let det = va.dot(vb.cross(vc));
        if det.abs() <= 1e-7 {
            return Err(SpatialHrtfError::InvalidTriangleTopology {
                triangle_id: triangle.triangle_id,
                reason: "球面三角形顶点共面退化，无法构成有效重心基底".to_string(),
            });
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), SpatialHrtfError> {
        self.metadata.validate()?;
        if self.nodes.is_empty() {
            return Err(SpatialHrtfError::EmptySamplingGrid);
        }
        for node in self.nodes.values() {
            node.validate(self.metadata.hrir_length_samples)?;
        }
        let mut seen_triangle_ids = BTreeSet::new();
        for tri in &self.triangles {
            if !seen_triangle_ids.insert(tri.triangle_id) {
                return Err(SpatialHrtfError::InvalidTriangleTopology {
                    triangle_id: tri.triangle_id,
                    reason: "存在重复的球面三角形编号".to_string(),
                });
            }
            self.validate_triangle(tri)?;
        }
        Ok(())
    }

    pub fn interpolate_direction(
        &self,
        query: &SphericalCoordinate,
    ) -> Result<InterpolationResult, SpatialHrtfError> {
        if self.nodes.is_empty() {
            return Err(SpatialHrtfError::EmptySamplingGrid);
        }
        let query_unit = query.to_unit_cartesian()?;

        for tri in &self.triangles {
            if let Some(weights) = self.try_barycentric_in_triangle(tri, query_unit)? {
                let node_weights = vec![
                    (weights.node_ids[0], weights.weights[0]),
                    (weights.node_ids[1], weights.weights[1]),
                    (weights.node_ids[2], weights.weights[2]),
                ];
                return Ok(InterpolationResult {
                    strategy_used: InterpolationStrategy::SphericalBarycentric,
                    triangle_id: Some(weights.triangle_id),
                    node_weights,
                    angular_error_deg: 0.0,
                });
            }
        }

        let mut best_node_id = None;
        let mut best_angle_deg = f64::INFINITY;
        for (&node_id, node) in &self.nodes {
            let node_unit = node.position.to_unit_cartesian()?;
            let angle_deg = query_unit.angular_distance_deg(node_unit)?;
            if angle_deg < best_angle_deg {
                best_angle_deg = angle_deg;
                best_node_id = Some(node_id);
            }
        }

        let matched_id = best_node_id.ok_or(SpatialHrtfError::EmptySamplingGrid)?;
        Ok(InterpolationResult {
            strategy_used: InterpolationStrategy::NearestNeighborFallback,
            triangle_id: None,
            node_weights: vec![(matched_id, 1.0)],
            angular_error_deg: best_angle_deg,
        })
    }

    fn try_barycentric_in_triangle(
        &self,
        tri: &SphericalTriangle,
        query_unit: CartesianVec3,
    ) -> Result<Option<BarycentricWeights>, SpatialHrtfError> {
        let [a_id, b_id, c_id] = tri.vertex_node_ids;
        let va = self
            .nodes
            .get(&a_id)
            .ok_or_else(|| SpatialHrtfError::InvalidTriangleTopology {
                triangle_id: tri.triangle_id,
                reason: format!("缺少顶点节点 {a_id}"),
            })?
            .position
            .to_unit_cartesian()?;
        let vb = self
            .nodes
            .get(&b_id)
            .ok_or_else(|| SpatialHrtfError::InvalidTriangleTopology {
                triangle_id: tri.triangle_id,
                reason: format!("缺少顶点节点 {b_id}"),
            })?
            .position
            .to_unit_cartesian()?;
        let vc = self
            .nodes
            .get(&c_id)
            .ok_or_else(|| SpatialHrtfError::InvalidTriangleTopology {
                triangle_id: tri.triangle_id,
                reason: format!("缺少顶点节点 {c_id}"),
            })?
            .position
            .to_unit_cartesian()?;

        let det = va.dot(vb.cross(vc));
        if det.abs() <= 1e-7 {
            return Ok(None);
        }

        let c0 = query_unit.dot(vb.cross(vc)) / det;
        let c1 = va.dot(query_unit.cross(vc)) / det;
        let c2 = va.dot(vb.cross(query_unit)) / det;

        let tol = -1e-6;
        if c0 >= tol && c1 >= tol && c2 >= tol {
            let clamped0 = c0.max(0.0);
            let clamped1 = c1.max(0.0);
            let clamped2 = c2.max(0.0);
            let sum = clamped0 + clamped1 + clamped2;
            if sum > EPSILON {
                return Ok(Some(BarycentricWeights {
                    triangle_id: tri.triangle_id,
                    node_ids: tri.vertex_node_ids,
                    weights: [clamped0 / sum, clamped1 / sum, clamped2 / sum],
                }));
            }
        }
        Ok(None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationStrategy {
    SphericalBarycentric,
    NearestNeighborFallback,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarycentricWeights {
    pub triangle_id: u32,
    pub node_ids: [u32; 3],
    pub weights: [f64; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterpolationResult {
    pub strategy_used: InterpolationStrategy,
    pub triangle_id: Option<u32>,
    pub node_weights: Vec<(u32, f64)>,
    pub angular_error_deg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ItdModel {
    WoodworthSchlosberg,
    MeasuredInterpolated,
    HybridBlend { analytic_weight: f64 },
}

impl ItdModel {
    pub fn validate(&self) -> Result<(), SpatialHrtfError> {
        if let Self::HybridBlend { analytic_weight } = self
            && (!analytic_weight.is_finite() || !(0.0..=1.0).contains(analytic_weight))
        {
            return Err(SpatialHrtfError::InvalidItdConfiguration {
                reason: "混合 ITD 模型的解析权重必须位于 0.0 至 1.0 之间".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FractionalDelayDecomposition {
    pub total_delay_samples: f64,
    pub integer_samples: usize,
    pub fractional_part: f64,
    pub allpass_coeff: f64,
    pub lagrange_taps: [f64; 4],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralDelayPair {
    pub itd_us: f64,
    pub lateral_angle_deg: f64,
    pub left_delay: FractionalDelayDecomposition,
    pub right_delay: FractionalDelayDecomposition,
}

pub fn compute_woodworth_schlosberg_itd_us(
    position: &SphericalCoordinate,
    head_radius_m: f64,
    speed_of_sound_mps: f64,
) -> Result<(f64, f64), SpatialHrtfError> {
    if !head_radius_m.is_finite()
        || !(MIN_HEAD_RADIUS_M..=MAX_HEAD_RADIUS_M).contains(&head_radius_m)
    {
        return Err(SpatialHrtfError::InvalidItdConfiguration {
            reason: "头模半径超出物理合理区间".to_string(),
        });
    }
    if !speed_of_sound_mps.is_finite() || !(250.0..=450.0).contains(&speed_of_sound_mps) {
        return Err(SpatialHrtfError::InvalidItdConfiguration {
            reason: "声速参数必须位于 250 至 450 米每秒之间".to_string(),
        });
    }
    let unit = position.to_unit_cartesian()?;
    let lateral_rad = unit.x.clamp(-1.0, 1.0).asin();
    let itd_sec = (head_radius_m / speed_of_sound_mps) * (lateral_rad + lateral_rad.sin());
    Ok((itd_sec * 1_000_000.0, lateral_rad.to_degrees()))
}

pub fn decompose_fractional_delay(
    delay_samples: f64,
) -> Result<FractionalDelayDecomposition, SpatialHrtfError> {
    if !delay_samples.is_finite() || delay_samples < 0.0 {
        return Err(SpatialHrtfError::InvalidItdConfiguration {
            reason: "分数延迟采样点数必须为非负有限实数".to_string(),
        });
    }
    let integer_samples = delay_samples.floor() as usize;
    let fractional_part = (delay_samples - integer_samples as f64).clamp(0.0, 1.0 - EPSILON);
    let allpass_coeff = (1.0 - fractional_part) / (1.0 + fractional_part);
    let d = fractional_part;
    let lagrange_taps = [
        -d * (d - 1.0) * (d - 2.0) / 6.0,
        (d + 1.0) * (d - 1.0) * (d - 2.0) / 2.0,
        -(d + 1.0) * d * (d - 2.0) / 2.0,
        (d + 1.0) * d * (d - 1.0) / 6.0,
    ];
    Ok(FractionalDelayDecomposition {
        total_delay_samples: delay_samples,
        integer_samples,
        fractional_part,
        allpass_coeff,
        lagrange_taps,
    })
}

pub fn compute_binaural_delay_pair(
    grid: &SofaSamplingGrid,
    position: &SphericalCoordinate,
    interpolation: &InterpolationResult,
    itd_model: ItdModel,
    speed_of_sound_mps: f64,
) -> Result<BinauralDelayPair, SpatialHrtfError> {
    itd_model.validate()?;
    let (analytic_itd_us, lateral_angle_deg) = compute_woodworth_schlosberg_itd_us(
        position,
        grid.metadata.head_radius_m,
        speed_of_sound_mps,
    )?;

    let mut measured_itd_us = 0.0;
    for &(node_id, weight) in &interpolation.node_weights {
        let node =
            grid.nodes
                .get(&node_id)
                .ok_or_else(|| SpatialHrtfError::InvalidHrirMeasurement {
                    node_id,
                    reason: "插值权重引用了不存在的测量节点".to_string(),
                })?;
        measured_itd_us += node.measured_itd_us * weight;
    }

    let itd_us = match itd_model {
        ItdModel::WoodworthSchlosberg => analytic_itd_us,
        ItdModel::MeasuredInterpolated => measured_itd_us,
        ItdModel::HybridBlend { analytic_weight } => {
            analytic_weight * analytic_itd_us + (1.0 - analytic_weight) * measured_itd_us
        }
    };

    let delay_samples_mag = (itd_us.abs() * 1e-6) * f64::from(grid.metadata.sample_rate_hz);
    let (left_samples, right_samples) = if itd_us >= 0.0 {
        (delay_samples_mag, 0.0)
    } else {
        (0.0, delay_samples_mag)
    };

    Ok(BinauralDelayPair {
        itd_us,
        lateral_angle_deg,
        left_delay: decompose_fractional_delay(left_samples)?,
        right_delay: decompose_fractional_delay(right_samples)?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MinimumPhaseReconstructionConfig {
    pub enable_energy_normalization: bool,
    pub dc_block_enabled: bool,
    pub max_peak_linear: f64,
}

impl MinimumPhaseReconstructionConfig {
    pub fn validate(&self) -> Result<(), SpatialHrtfError> {
        if !self.max_peak_linear.is_finite() || self.max_peak_linear <= EPSILON {
            return Err(SpatialHrtfError::InvalidReconstructionConfig {
                reason: "最大线性峰值上限必须为正有限实数".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReconstructedHrirPair {
    pub left_ir: Vec<f64>,
    pub right_ir: Vec<f64>,
    pub left_rms: f64,
    pub right_rms: f64,
    pub normalization_gain_left: f64,
    pub normalization_gain_right: f64,
    pub effective_ild_db: f64,
    pub delay_pair: BinauralDelayPair,
}

fn compute_rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let energy: f64 = samples.iter().map(|s| s * s).sum();
    (energy / samples.len() as f64).sqrt()
}

fn apply_dc_block(samples: &mut [f64]) {
    if samples.is_empty() {
        return;
    }
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    for sample in samples.iter_mut() {
        *sample -= mean;
    }
}

fn apply_peak_limit(samples: &mut [f64], max_peak_linear: f64) -> f64 {
    let peak = samples.iter().map(|s| s.abs()).fold(0.0_f64, f64::max);
    if peak > max_peak_linear && peak > EPSILON {
        let scale = max_peak_linear / peak;
        for sample in samples.iter_mut() {
            *sample *= scale;
        }
        scale
    } else {
        1.0
    }
}

pub fn reconstruct_minimum_phase_hrir(
    grid: &SofaSamplingGrid,
    interpolation: &InterpolationResult,
    delay_pair: BinauralDelayPair,
    config: &MinimumPhaseReconstructionConfig,
) -> Result<ReconstructedHrirPair, SpatialHrtfError> {
    config.validate()?;
    if interpolation.node_weights.is_empty() {
        return Err(SpatialHrtfError::InvalidReconstructionConfig {
            reason: "插值节点权重列表不能为空".to_string(),
        });
    }

    let ir_len = grid.metadata.hrir_length_samples;
    let mut left_ir = vec![0.0_f64; ir_len];
    let mut right_ir = vec![0.0_f64; ir_len];
    let mut target_left_rms = 0.0_f64;
    let mut target_right_rms = 0.0_f64;

    for &(node_id, weight) in &interpolation.node_weights {
        if !weight.is_finite() || weight < -EPSILON {
            return Err(SpatialHrtfError::InvalidReconstructionConfig {
                reason: "插值节点权重必须为非负有限实数".to_string(),
            });
        }
        let node =
            grid.nodes
                .get(&node_id)
                .ok_or_else(|| SpatialHrtfError::InvalidHrirMeasurement {
                    node_id,
                    reason: "最小相位重构引用了不存在的测量节点".to_string(),
                })?;
        for idx in 0..ir_len {
            left_ir[idx] += node.left_hrir[idx] * weight;
            right_ir[idx] += node.right_hrir[idx] * weight;
        }
        target_left_rms += compute_rms(&node.left_hrir) * weight;
        target_right_rms += compute_rms(&node.right_hrir) * weight;
    }

    if config.dc_block_enabled {
        apply_dc_block(&mut left_ir);
        apply_dc_block(&mut right_ir);
    }

    let mut normalization_gain_left = 1.0_f64;
    let mut normalization_gain_right = 1.0_f64;

    if config.enable_energy_normalization {
        let actual_left_rms = compute_rms(&left_ir);
        if actual_left_rms > EPSILON && target_left_rms > EPSILON {
            normalization_gain_left = target_left_rms / actual_left_rms;
            for sample in &mut left_ir {
                *sample *= normalization_gain_left;
            }
        }
        let actual_right_rms = compute_rms(&right_ir);
        if actual_right_rms > EPSILON && target_right_rms > EPSILON {
            normalization_gain_right = target_right_rms / actual_right_rms;
            for sample in &mut right_ir {
                *sample *= normalization_gain_right;
            }
        }
    }

    normalization_gain_left *= apply_peak_limit(&mut left_ir, config.max_peak_linear);
    normalization_gain_right *= apply_peak_limit(&mut right_ir, config.max_peak_linear);

    let left_rms = compute_rms(&left_ir);
    let right_rms = compute_rms(&right_ir);
    let effective_ild_db = 20.0 * ((right_rms + EPSILON) / (left_rms + EPSILON)).log10();

    Ok(ReconstructedHrirPair {
        left_ir,
        right_ir,
        left_rms,
        right_rms,
        normalization_gain_left,
        normalization_gain_right,
        effective_ild_db,
        delay_pair,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesDeg {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
}

impl EulerAnglesDeg {
    pub fn validate(&self) -> Result<(), SpatialHrtfError> {
        if !self.yaw_deg.is_finite() || !self.pitch_deg.is_finite() || !self.roll_deg.is_finite() {
            return Err(SpatialHrtfError::InvalidHeadPose {
                reason: "欧拉角偏航、俯仰与横滚分量必须为有限实数".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quaternion {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Quaternion {
    pub fn identity() -> Self {
        Self {
            w: 1.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn new(w: f64, x: f64, y: f64, z: f64) -> Result<Self, SpatialHrtfError> {
        if !w.is_finite() || !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(SpatialHrtfError::InvalidHeadPose {
                reason: "四元数分量必须为有限实数".to_string(),
            });
        }
        let q = Self { w, x, y, z };
        if q.norm() <= EPSILON {
            return Err(SpatialHrtfError::InvalidHeadPose {
                reason: "四元数模长不能为零".to_string(),
            });
        }
        Ok(q)
    }

    pub fn norm(&self) -> f64 {
        (self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn normalize(&self) -> Result<Self, SpatialHrtfError> {
        let valid = Self::new(self.w, self.x, self.y, self.z)?;
        let n = valid.norm();
        Ok(Self {
            w: valid.w / n,
            x: valid.x / n,
            y: valid.y / n,
            z: valid.z / n,
        })
    }

    pub fn conjugate(&self) -> Self {
        Self {
            w: self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    pub fn multiply(&self, rhs: Self) -> Self {
        Self {
            w: self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z,
            x: self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y,
            y: self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x,
            z: self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w,
        }
    }

    pub fn rotate_vec3(&self, v: CartesianVec3) -> Result<CartesianVec3, SpatialHrtfError> {
        v.validate_finite()?;
        let q = self.normalize()?;
        let v_quat = Self {
            w: 0.0,
            x: v.x,
            y: v.y,
            z: v.z,
        };
        let rotated = q.multiply(v_quat).multiply(q.conjugate());
        CartesianVec3::new(rotated.x, rotated.y, rotated.z)
    }

    pub fn from_euler_deg(euler: EulerAnglesDeg) -> Result<Self, SpatialHrtfError> {
        euler.validate()?;
        let half_yaw = euler.yaw_deg.to_radians() * 0.5;
        let half_pitch = euler.pitch_deg.to_radians() * 0.5;
        let half_roll = euler.roll_deg.to_radians() * 0.5;

        let qz = Self {
            w: half_yaw.cos(),
            x: 0.0,
            y: 0.0,
            z: half_yaw.sin(),
        };
        let qx = Self {
            w: half_pitch.cos(),
            x: half_pitch.sin(),
            y: 0.0,
            z: 0.0,
        };
        let qy = Self {
            w: half_roll.cos(),
            x: 0.0,
            y: half_roll.sin(),
            z: 0.0,
        };
        qz.multiply(qx).multiply(qy).normalize()
    }

    pub fn to_euler_deg(&self) -> Result<EulerAnglesDeg, SpatialHrtfError> {
        let q = self.normalize()?;
        let r21 = 2.0 * (q.y * q.z + q.w * q.x);
        let sin_pitch = r21.clamp(-1.0, 1.0);
        let pitch_rad = sin_pitch.asin();

        let (yaw_rad, roll_rad) = if sin_pitch.abs() < 1.0 - 1e-6 {
            let r01 = 2.0 * (q.x * q.y - q.w * q.z);
            let r11 = 1.0 - 2.0 * (q.x * q.x + q.z * q.z);
            let r20 = 2.0 * (q.x * q.z - q.w * q.y);
            let r22 = 1.0 - 2.0 * (q.x * q.x + q.y * q.y);
            ((-r01).atan2(r11), (-r20).atan2(r22))
        } else {
            let r10 = 2.0 * (q.x * q.y + q.w * q.z);
            let r00 = 1.0 - 2.0 * (q.y * q.y + q.z * q.z);
            (r10.atan2(r00), 0.0)
        };

        Ok(EulerAnglesDeg {
            yaw_deg: yaw_rad.to_degrees(),
            pitch_deg: pitch_rad.to_degrees(),
            roll_deg: roll_rad.to_degrees(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadTrackingPose {
    pub orientation: Quaternion,
    pub position_m: CartesianVec3,
    pub timestamp_us: u64,
    pub tracking_confidence: f64,
}

impl HeadTrackingPose {
    pub fn validate(&self) -> Result<(), SpatialHrtfError> {
        self.position_m.validate_finite()?;
        let _ = self.orientation.normalize()?;
        if !self.tracking_confidence.is_finite() || !(0.0..=1.0).contains(&self.tracking_confidence)
        {
            return Err(SpatialHrtfError::InvalidHeadPose {
                reason: "头部追踪置信度必须位于 0.0 至 1.0 之间".to_string(),
            });
        }
        Ok(())
    }

    pub fn world_to_head_relative(
        &self,
        world_source: CartesianVec3,
    ) -> Result<SphericalCoordinate, SpatialHrtfError> {
        self.validate()?;
        world_source.validate_finite()?;
        let relative_world = world_source.sub(self.position_m);
        let inv_orientation = self.orientation.normalize()?.conjugate();
        let local_vec = inv_orientation.rotate_vec3(relative_world)?;
        SphericalCoordinate::from_cartesian(local_vec)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistanceAttenuationModel {
    InverseDistance,
    InverseDistanceClamped,
    LogarithmicRolloff,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearFieldCompensationConfig {
    pub model: DistanceAttenuationModel,
    pub reference_distance_m: f64,
    pub min_distance_m: f64,
    pub max_distance_m: f64,
    pub rolloff_factor: f64,
    pub near_field_threshold_m: f64,
    pub max_near_field_ild_boost_db: f64,
    pub proximity_low_shelf_boost_db: f64,
}

impl NearFieldCompensationConfig {
    pub fn validate(&self) -> Result<(), SpatialHrtfError> {
        if !self.reference_distance_m.is_finite() || self.reference_distance_m <= EPSILON {
            return Err(SpatialHrtfError::InvalidDistanceConfig {
                reason: "参考距离必须为正有限实数".to_string(),
            });
        }
        if !self.min_distance_m.is_finite()
            || !self.max_distance_m.is_finite()
            || self.min_distance_m <= EPSILON
            || self.max_distance_m <= self.min_distance_m
        {
            return Err(SpatialHrtfError::InvalidDistanceConfig {
                reason: "最小距离必须大于零且严格小于最大距离".to_string(),
            });
        }
        if !self.rolloff_factor.is_finite() || self.rolloff_factor < 0.0 {
            return Err(SpatialHrtfError::InvalidDistanceConfig {
                reason: "衰减滚降系数必须为非负有限实数".to_string(),
            });
        }
        if !self.near_field_threshold_m.is_finite() || self.near_field_threshold_m <= EPSILON {
            return Err(SpatialHrtfError::InvalidDistanceConfig {
                reason: "近场声学阈值距离必须大于零".to_string(),
            });
        }
        if !self.max_near_field_ild_boost_db.is_finite()
            || !(0.0..=24.0).contains(&self.max_near_field_ild_boost_db)
        {
            return Err(SpatialHrtfError::InvalidDistanceConfig {
                reason: "近场最大 ILD 提升量必须位于 0 至 24 dB 之间".to_string(),
            });
        }
        if !self.proximity_low_shelf_boost_db.is_finite()
            || !(0.0..=18.0).contains(&self.proximity_low_shelf_boost_db)
        {
            return Err(SpatialHrtfError::InvalidDistanceConfig {
                reason: "近讲低频搁架提升量必须位于 0 至 18 dB 之间".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceAcousticResult {
    pub effective_distance_m: f64,
    pub attenuation_linear: f64,
    pub attenuation_db: f64,
    pub near_field_ild_boost_db: f64,
    pub left_near_field_gain_linear: f64,
    pub right_near_field_gain_linear: f64,
    pub proximity_low_shelf_db: f64,
    pub is_near_field: bool,
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn evaluate_distance_acoustics(
    position: &SphericalCoordinate,
    config: &NearFieldCompensationConfig,
) -> Result<DistanceAcousticResult, SpatialHrtfError> {
    position.validate()?;
    config.validate()?;

    let effective_distance_m = match config.model {
        DistanceAttenuationModel::InverseDistance => position.distance_m.max(config.min_distance_m),
        DistanceAttenuationModel::InverseDistanceClamped => position
            .distance_m
            .clamp(config.min_distance_m, config.max_distance_m),
        DistanceAttenuationModel::LogarithmicRolloff => position
            .distance_m
            .clamp(config.min_distance_m, config.max_distance_m),
    };

    let attenuation_linear = match config.model {
        DistanceAttenuationModel::InverseDistance
        | DistanceAttenuationModel::InverseDistanceClamped => {
            let denom = config.reference_distance_m
                + config.rolloff_factor * (effective_distance_m - config.reference_distance_m);
            if denom <= EPSILON {
                1.0
            } else {
                (config.reference_distance_m / denom).clamp(1e-6, 10.0)
            }
        }
        DistanceAttenuationModel::LogarithmicRolloff => {
            let ratio = (effective_distance_m / config.reference_distance_m).max(1.0);
            let db_loss = -20.0 * config.rolloff_factor * ratio.log10();
            db_to_linear(db_loss).clamp(1e-6, 10.0)
        }
    };
    let attenuation_db = 20.0 * attenuation_linear.log10();

    let is_near_field = effective_distance_m < config.near_field_threshold_m;
    let unit = position.to_unit_cartesian()?;
    let lateral_sin = unit.x.clamp(-1.0, 1.0);

    let (near_field_ild_boost_db, proximity_low_shelf_db) = if is_near_field {
        let proximity_ratio =
            (1.0 - effective_distance_m / config.near_field_threshold_m).clamp(0.0, 1.0);
        let signed_boost = lateral_sin * proximity_ratio * config.max_near_field_ild_boost_db;
        let low_shelf = proximity_ratio * config.proximity_low_shelf_boost_db;
        (signed_boost, low_shelf)
    } else {
        (0.0, 0.0)
    };

    let half_boost_db = near_field_ild_boost_db * 0.5;
    let right_near_field_gain_linear = db_to_linear(half_boost_db);
    let left_near_field_gain_linear = db_to_linear(-half_boost_db);

    Ok(DistanceAcousticResult {
        effective_distance_m,
        attenuation_linear,
        attenuation_db,
        near_field_ild_boost_db,
        left_near_field_gain_linear,
        right_near_field_gain_linear,
        proximity_low_shelf_db,
        is_near_field,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadphoneEqTarget {
    DiffuseField,
    FreeField,
    HarmanOverEar,
    CustomBiquadChain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqBandSpec {
    pub band_id: u32,
    pub center_freq_hz: f64,
    pub gain_db: f64,
    pub q_factor: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiffuseFieldEqProfile {
    pub profile_id: String,
    pub headphone_model: String,
    pub target: HeadphoneEqTarget,
    pub preamp_db: f64,
    pub bypass: bool,
    pub bands: Vec<EqBandSpec>,
}

impl DiffuseFieldEqProfile {
    pub fn validate(&self, sample_rate_hz: u32) -> Result<(), SpatialHrtfError> {
        if self.profile_id.trim().is_empty() {
            return Err(SpatialHrtfError::InvalidDiffuseFieldEq {
                reason: "均衡配置文件标识不能为空".to_string(),
            });
        }
        if self.headphone_model.trim().is_empty() {
            return Err(SpatialHrtfError::InvalidDiffuseFieldEq {
                reason: "耳机型号名称不能为空".to_string(),
            });
        }
        if !self.preamp_db.is_finite() || !(-24.0..=12.0).contains(&self.preamp_db) {
            return Err(SpatialHrtfError::InvalidDiffuseFieldEq {
                reason: "前置增益必须位于 -24 dB 至 12 dB 之间".to_string(),
            });
        }
        let nyquist_hz = f64::from(sample_rate_hz) * 0.5;
        let mut seen_band_ids = BTreeSet::new();
        for band in &self.bands {
            if !seen_band_ids.insert(band.band_id) {
                return Err(SpatialHrtfError::InvalidDiffuseFieldEq {
                    reason: format!("均衡频段编号 {} 重复", band.band_id),
                });
            }
            if !band.center_freq_hz.is_finite()
                || band.center_freq_hz < 10.0
                || band.center_freq_hz >= nyquist_hz
            {
                return Err(SpatialHrtfError::InvalidDiffuseFieldEq {
                    reason: format!(
                        "频段 {} 的中心频率超出有效范围（10 Hz 至奈奎斯特频率 {:.1} Hz）",
                        band.band_id, nyquist_hz
                    ),
                });
            }
            if !band.gain_db.is_finite() || !(-24.0..=24.0).contains(&band.gain_db) {
                return Err(SpatialHrtfError::InvalidDiffuseFieldEq {
                    reason: format!("频段 {} 的增益超出 -24 dB 至 24 dB 范围", band.band_id),
                });
            }
            if !band.q_factor.is_finite() || !(0.1..=25.0).contains(&band.q_factor) {
                return Err(SpatialHrtfError::InvalidDiffuseFieldEq {
                    reason: format!(
                        "频段 {} 的品质因数 Q 必须位于 0.1 至 25.0 之间",
                        band.band_id
                    ),
                });
            }
        }
        Ok(())
    }

    pub fn evaluate_magnitude_db(
        &self,
        freq_hz: f64,
        sample_rate_hz: u32,
    ) -> Result<f64, SpatialHrtfError> {
        self.validate(sample_rate_hz)?;
        let nyquist_hz = f64::from(sample_rate_hz) * 0.5;
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= nyquist_hz {
            return Err(SpatialHrtfError::InvalidDiffuseFieldEq {
                reason: "频响评估频率必须大于零且严格低于奈奎斯特频率".to_string(),
            });
        }
        if self.bypass {
            return Ok(0.0);
        }

        let mut total_db = self.preamp_db;
        let omega_eval = 2.0 * std::f64::consts::PI * freq_hz / f64::from(sample_rate_hz);
        let cos_w = omega_eval.cos();
        let sin_w = omega_eval.sin();
        let cos_2w = (2.0 * omega_eval).cos();
        let sin_2w = (2.0 * omega_eval).sin();

        for band in &self.bands {
            let a_amp = 10.0_f64.powf(band.gain_db / 40.0);
            let w0 = 2.0 * std::f64::consts::PI * band.center_freq_hz / f64::from(sample_rate_hz);
            let alpha = w0.sin() / (2.0 * band.q_factor);
            let b0 = 1.0 + alpha * a_amp;
            let b1 = -2.0 * w0.cos();
            let b2 = 1.0 - alpha * a_amp;
            let a0 = 1.0 + alpha / a_amp;
            let a1 = -2.0 * w0.cos();
            let a2 = 1.0 - alpha / a_amp;

            let num_re = b0 + b1 * cos_w + b2 * cos_2w;
            let num_im = -b1 * sin_w - b2 * sin_2w;
            let den_re = a0 + a1 * cos_w + a2 * cos_2w;
            let den_im = -a1 * sin_w - a2 * sin_2w;

            let mag_sq = (num_re * num_re + num_im * num_im)
                / (den_re * den_re + den_im * den_im).max(EPSILON);
            total_db += 10.0 * mag_sq.max(EPSILON).log10();
        }
        Ok(total_db)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralRenderPlan {
    pub grid: SofaSamplingGrid,
    pub head_pose: HeadTrackingPose,
    pub sources: BTreeMap<String, CartesianVec3>,
    pub itd_model: ItdModel,
    pub reconstruction_config: MinimumPhaseReconstructionConfig,
    pub distance_config: NearFieldCompensationConfig,
    pub eq_profile: DiffuseFieldEqProfile,
    pub speed_of_sound_mps: f64,
    pub max_allowed_angular_error_deg: f64,
}

impl BinauralRenderPlan {
    pub fn default_speed_of_sound_mps() -> f64 {
        DEFAULT_SPEED_OF_SOUND_MPS
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralSourceRenderReport {
    pub source_id: String,
    pub head_relative_position: SphericalCoordinate,
    pub interpolation: InterpolationResult,
    pub reconstructed_hrir: ReconstructedHrirPair,
    pub distance_acoustics: DistanceAcousticResult,
    pub eq_gain_1khz_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralRenderPlanValidationReport {
    pub source_reports: BTreeMap<String, BinauralSourceRenderReport>,
    pub total_sources: usize,
    pub barycentric_hit_count: usize,
    pub fallback_count: usize,
    pub max_abs_itd_us: f64,
    pub max_angular_error_deg: f64,
    pub eq_active: bool,
}

pub struct BinauralRenderValidator;

impl BinauralRenderValidator {
    pub fn validate_and_evaluate(
        plan: &BinauralRenderPlan,
    ) -> Result<BinauralRenderPlanValidationReport, SpatialHrtfError> {
        plan.grid.validate()?;
        plan.head_pose.validate()?;
        plan.itd_model.validate()?;
        plan.reconstruction_config.validate()?;
        plan.distance_config.validate()?;
        plan.eq_profile
            .validate(plan.grid.metadata.sample_rate_hz)?;

        if !plan.max_allowed_angular_error_deg.is_finite()
            || !(0.0..=180.0).contains(&plan.max_allowed_angular_error_deg)
        {
            return Err(SpatialHrtfError::InvalidSphericalCoordinate {
                reason: "最大允许插值角度误差必须位于 0 至 180 度之间".to_string(),
            });
        }
        if plan.sources.is_empty() {
            return Err(SpatialHrtfError::EmptySourceSet);
        }

        let eq_gain_1khz_db = plan.eq_profile.evaluate_magnitude_db(
            REFERENCE_EQ_PROBE_FREQ_HZ,
            plan.grid.metadata.sample_rate_hz,
        )?;

        let mut source_reports = BTreeMap::new();
        let mut barycentric_hit_count = 0_usize;
        let mut fallback_count = 0_usize;
        let mut max_abs_itd_us = 0.0_f64;
        let mut max_angular_error_deg = 0.0_f64;

        for (source_id, &world_pos) in &plan.sources {
            if source_id.trim().is_empty() {
                return Err(SpatialHrtfError::InvalidCartesianVector {
                    reason: "声源标识不能为空字符串".to_string(),
                });
            }
            let head_relative_position = plan.head_pose.world_to_head_relative(world_pos)?;
            let interpolation = plan.grid.interpolate_direction(&head_relative_position)?;

            if interpolation.angular_error_deg > plan.max_allowed_angular_error_deg + EPSILON {
                return Err(SpatialHrtfError::AngularErrorBudgetExceeded {
                    source_id: source_id.clone(),
                    actual_deg: interpolation.angular_error_deg,
                    max_allowed_deg: plan.max_allowed_angular_error_deg,
                });
            }

            match interpolation.strategy_used {
                InterpolationStrategy::SphericalBarycentric => barycentric_hit_count += 1,
                InterpolationStrategy::NearestNeighborFallback => fallback_count += 1,
            }

            let delay_pair = compute_binaural_delay_pair(
                &plan.grid,
                &head_relative_position,
                &interpolation,
                plan.itd_model,
                plan.speed_of_sound_mps,
            )?;

            let reconstructed_hrir = reconstruct_minimum_phase_hrir(
                &plan.grid,
                &interpolation,
                delay_pair,
                &plan.reconstruction_config,
            )?;

            let distance_acoustics =
                evaluate_distance_acoustics(&head_relative_position, &plan.distance_config)?;

            max_abs_itd_us = max_abs_itd_us.max(delay_pair.itd_us.abs());
            max_angular_error_deg = max_angular_error_deg.max(interpolation.angular_error_deg);

            source_reports.insert(
                source_id.clone(),
                BinauralSourceRenderReport {
                    source_id: source_id.clone(),
                    head_relative_position,
                    interpolation,
                    reconstructed_hrir,
                    distance_acoustics,
                    eq_gain_1khz_db,
                },
            );
        }

        Ok(BinauralRenderPlanValidationReport {
            total_sources: source_reports.len(),
            source_reports,
            barycentric_hit_count,
            fallback_count,
            max_abs_itd_us,
            max_angular_error_deg,
            eq_active: !plan.eq_profile.bypass,
        })
    }
}

#[cfg(test)]
mod tests;
