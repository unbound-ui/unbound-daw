use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const SPEED_OF_SOUND_M_PER_S: f64 = 343.0;
const MIN_DETERMINANT_EPS: f64 = 1e-12;
const DEFAULT_WEIGHT_TOL: f64 = 1e-6;
const MIN_NORM_EPS: f64 = 1e-12;
const MAX_ELEVATION_DEG: f64 = 90.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SofaInterpError {
    NonFiniteInput { field: &'static str },
    ElevationOutOfRange { value: String },
    NonPositiveRadius { value: String },
    NonPositiveHeadRadius { value: String },
    EmptyGrid,
    InsufficientVertices { found: usize },
    DuplicateMeasurementId { id: u32 },
    DuplicateTriangleId { id: u32 },
    InvalidTriangleIndex { id: u32 },
    UnknownVertexId { id: u32 },
    FlatTriangle { triangle_id: u32 },
    HrirLengthMismatch { expected: usize, actual: usize },
    SampleRateInvalid { sample_rate_hz: u32 },
    EmptyHrir,
    NoContainingTriangle,
    NonUnitWeightSum { sum: String },
    NegativeWeight { weight: String },
    NonFiniteSample { index: usize },
    NonFiniteItd,
    EmptyBatch,
}

impl fmt::Display for SofaInterpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => write!(f, "输入字段 {field} 包含非有限数值"),
            Self::ElevationOutOfRange { value } => {
                write!(f, "仰角超出有效范围 [-90, 90] 度：{value}")
            }
            Self::NonPositiveRadius { value } => write!(f, "球面半径必须大于零：{value}"),
            Self::NonPositiveHeadRadius { value } => write!(f, "头模半径必须大于零：{value}"),
            Self::EmptyGrid => write!(f, "HRTF 采样网格为空"),
            Self::InsufficientVertices { found } => {
                write!(f, "球面三角形顶点数量不足，至少需要 3 个，实际为 {found}")
            }
            Self::DuplicateMeasurementId { id } => write!(f, "检测到重复的测量节点编号：{id}"),
            Self::DuplicateTriangleId { id } => write!(f, "检测到重复的三角形编号：{id}"),
            Self::InvalidTriangleIndex { id } => write!(f, "三角形 {id} 存在重复顶点索引"),
            Self::UnknownVertexId { id } => write!(f, "三角形引用了不存在的测量节点：{id}"),
            Self::FlatTriangle { triangle_id } => {
                write!(f, "球面三角形 {triangle_id} 退化，无法计算重心权重")
            }
            Self::HrirLengthMismatch { expected, actual } => {
                write!(f, "HRIR 采样长度不一致：期望 {expected}，实际为 {actual}")
            }
            Self::SampleRateInvalid { sample_rate_hz } => {
                write!(f, "采样率必须大于零：{sample_rate_hz}")
            }
            Self::EmptyHrir => write!(f, "HRIR 冲激响应不能为空"),
            Self::NoContainingTriangle => write!(f, "未找到覆盖目标方向的球面三角形"),
            Self::NonUnitWeightSum { sum } => write!(f, "插值权重之和未归一化：{sum}"),
            Self::NegativeWeight { weight } => write!(f, "插值权重不能为负数：{weight}"),
            Self::NonFiniteSample { index } => {
                write!(f, "HRIR 第 {index} 个采样点包含非有限数值")
            }
            Self::NonFiniteItd => write!(f, "ITD 延迟数值非有限"),
            Self::EmptyBatch => write!(f, "批量查询方向列表为空"),
        }
    }
}

impl Error for SofaInterpError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitVec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl UnitVec3 {
    pub fn from_raw(x: f64, y: f64, z: f64) -> Result<Self, SofaInterpError> {
        if !x.is_finite() {
            return Err(SofaInterpError::NonFiniteInput { field: "x" });
        }
        if !y.is_finite() {
            return Err(SofaInterpError::NonFiniteInput { field: "y" });
        }
        if !z.is_finite() {
            return Err(SofaInterpError::NonFiniteInput { field: "z" });
        }
        let norm = (x * x + y * y + z * z).sqrt();
        if norm < MIN_NORM_EPS {
            return Err(SofaInterpError::NonPositiveRadius {
                value: format!("{norm:.6}"),
            });
        }
        Ok(Self {
            x: x / norm,
            y: y / norm,
            z: z / norm,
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

    pub fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn great_circle_angle_rad(self, other: Self) -> f64 {
        let clamped = self.dot(other).clamp(-1.0, 1.0);
        clamped.acos()
    }
}

pub fn normalize_azimuth_deg(azimuth_deg: f64) -> Result<f64, SofaInterpError> {
    if !azimuth_deg.is_finite() {
        return Err(SofaInterpError::NonFiniteInput {
            field: "azimuth_deg",
        });
    }
    let rem = azimuth_deg.rem_euclid(360.0);
    if rem == 360.0 { Ok(0.0) } else { Ok(rem) }
}

pub fn canonical_azimuth_delta_deg(from_deg: f64, to_deg: f64) -> Result<f64, SofaInterpError> {
    let a = normalize_azimuth_deg(from_deg)?;
    let b = normalize_azimuth_deg(to_deg)?;
    let mut delta = b - a;
    if delta > 180.0 {
        delta -= 360.0;
    } else if delta <= -180.0 {
        delta += 360.0;
    }
    Ok(delta)
}

pub fn spherical_triangle_area_sr(v0: UnitVec3, v1: UnitVec3, v2: UnitVec3) -> f64 {
    let numerator = v0.dot(v1.cross(v2)).abs();
    let denominator = 1.0 + v0.dot(v1) + v1.dot(v2) + v2.dot(v0);
    2.0 * numerator.atan2(denominator)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub radius_m: f64,
}

impl SphericalCoord {
    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        radius_m: f64,
    ) -> Result<Self, SofaInterpError> {
        let az = normalize_azimuth_deg(azimuth_deg)?;
        if !elevation_deg.is_finite() {
            return Err(SofaInterpError::NonFiniteInput {
                field: "elevation_deg",
            });
        }
        if !(-MAX_ELEVATION_DEG..=MAX_ELEVATION_DEG).contains(&elevation_deg) {
            return Err(SofaInterpError::ElevationOutOfRange {
                value: format!("{elevation_deg:.3}"),
            });
        }
        if !radius_m.is_finite() {
            return Err(SofaInterpError::NonFiniteInput { field: "radius_m" });
        }
        if radius_m <= 0.0 {
            return Err(SofaInterpError::NonPositiveRadius {
                value: format!("{radius_m:.6}"),
            });
        }
        Ok(Self {
            azimuth_deg: az,
            elevation_deg,
            radius_m,
        })
    }

    pub fn to_unit_vec(self) -> UnitVec3 {
        let az_rad = self.azimuth_deg * (PI / 180.0);
        let el_rad = self.elevation_deg * (PI / 180.0);
        let cos_el = el_rad.cos();
        UnitVec3 {
            x: cos_el * az_rad.cos(),
            y: cos_el * az_rad.sin(),
            z: el_rad.sin(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HrirEarPair {
    pub left: Vec<f64>,
    pub right: Vec<f64>,
    pub itd_samples: f64,
}

impl HrirEarPair {
    pub fn new(left: Vec<f64>, right: Vec<f64>, itd_samples: f64) -> Result<Self, SofaInterpError> {
        if left.is_empty() || right.is_empty() {
            return Err(SofaInterpError::EmptyHrir);
        }
        if left.len() != right.len() {
            return Err(SofaInterpError::HrirLengthMismatch {
                expected: left.len(),
                actual: right.len(),
            });
        }
        if !itd_samples.is_finite() {
            return Err(SofaInterpError::NonFiniteItd);
        }
        for (index, sample) in left.iter().enumerate() {
            if !sample.is_finite() {
                return Err(SofaInterpError::NonFiniteSample { index });
            }
        }
        for (index, sample) in right.iter().enumerate() {
            if !sample.is_finite() {
                return Err(SofaInterpError::NonFiniteSample { index });
            }
        }
        Ok(Self {
            left,
            right,
            itd_samples,
        })
    }

    pub fn len(&self) -> usize {
        self.left.len()
    }

    pub fn is_empty(&self) -> bool {
        self.left.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SofaNode {
    pub id: u32,
    pub coord: SphericalCoord,
    pub unit: UnitVec3,
    pub hrir: HrirEarPair,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SofaTriangle {
    pub id: u32,
    pub a: u32,
    pub b: u32,
    pub c: u32,
}

impl SofaTriangle {
    pub fn new(id: u32, a: u32, b: u32, c: u32) -> Result<Self, SofaInterpError> {
        if a == b || b == c || a == c {
            return Err(SofaInterpError::InvalidTriangleIndex { id });
        }
        Ok(Self { id, a, b, c })
    }

    pub fn ids(self) -> [u32; 3] {
        [self.a, self.b, self.c]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarycentricWeights {
    pub w0: f64,
    pub w1: f64,
    pub w2: f64,
}

impl BarycentricWeights {
    pub fn sum(self) -> f64 {
        self.w0 + self.w1 + self.w2
    }

    pub fn is_inside(self, tol: f64) -> bool {
        self.w0 >= -tol && self.w1 >= -tol && self.w2 >= -tol
    }

    pub fn validate(self, tol: f64) -> Result<(), SofaInterpError> {
        for weight in [self.w0, self.w1, self.w2] {
            if !weight.is_finite() {
                return Err(SofaInterpError::NonFiniteInput { field: "weight" });
            }
            if weight < -tol {
                return Err(SofaInterpError::NegativeWeight {
                    weight: format!("{weight:.6}"),
                });
            }
        }
        let sum = self.sum();
        if (sum - 1.0).abs() > tol {
            return Err(SofaInterpError::NonUnitWeightSum {
                sum: format!("{sum:.6}"),
            });
        }
        Ok(())
    }

    pub fn dominant_vertex_index(self) -> usize {
        if self.w0 >= self.w1 && self.w0 >= self.w2 {
            0
        } else if self.w1 >= self.w2 {
            1
        } else {
            2
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationMode {
    LinearTimeDomain,
    MinimumPhaseWithItd,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterpolatedResult {
    pub query: SphericalCoord,
    pub triangle_id: u32,
    pub node_ids: [u32; 3],
    pub weights: BarycentricWeights,
    pub left: Vec<f64>,
    pub right: Vec<f64>,
    pub itd_samples: f64,
    pub fallback_nearest: bool,
}

pub fn apply_fractional_delay(signal: &[f64], delay_samples: f64) -> Vec<f64> {
    let len = signal.len();
    if len == 0 || !delay_samples.is_finite() || delay_samples <= 0.0 {
        return signal.to_vec();
    }
    let mut out = vec![0.0; len];
    for (idx, dst) in out.iter_mut().enumerate() {
        let src_pos = (idx as f64) - delay_samples;
        let base = src_pos.floor() as isize;
        let frac = src_pos - (base as f64);
        let s0 = if base >= 0 && (base as usize) < len {
            signal[base as usize]
        } else {
            0.0
        };
        let next = base + 1;
        let s1 = if next >= 0 && (next as usize) < len {
            signal[next as usize]
        } else {
            0.0
        };
        *dst = s0 + (s1 - s0) * frac;
    }
    out
}

pub fn compute_signal_energy(signal: &[f64]) -> Result<f64, SofaInterpError> {
    let mut sum = 0.0;
    for (index, &sample) in signal.iter().enumerate() {
        if !sample.is_finite() {
            return Err(SofaInterpError::NonFiniteSample { index });
        }
        sum += sample * sample;
    }
    Ok(sum)
}

#[derive(Debug, Clone)]
pub struct SofaGrid {
    sample_rate_hz: u32,
    hrir_len: usize,
    nodes: BTreeMap<u32, SofaNode>,
    triangles: BTreeMap<u32, SofaTriangle>,
    used_node_ids: BTreeSet<u32>,
}

impl SofaGrid {
    pub fn new(sample_rate_hz: u32, hrir_len: usize) -> Result<Self, SofaInterpError> {
        if sample_rate_hz == 0 {
            return Err(SofaInterpError::SampleRateInvalid { sample_rate_hz });
        }
        if hrir_len == 0 {
            return Err(SofaInterpError::EmptyHrir);
        }
        Ok(Self {
            sample_rate_hz,
            hrir_len,
            nodes: BTreeMap::new(),
            triangles: BTreeMap::new(),
            used_node_ids: BTreeSet::new(),
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn hrir_len(&self) -> usize {
        self.hrir_len
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    pub fn node(&self, id: u32) -> Option<&SofaNode> {
        self.nodes.get(&id)
    }

    pub fn insert_node(
        &mut self,
        id: u32,
        coord: SphericalCoord,
        hrir: HrirEarPair,
    ) -> Result<(), SofaInterpError> {
        if self.nodes.contains_key(&id) {
            return Err(SofaInterpError::DuplicateMeasurementId { id });
        }
        if hrir.len() != self.hrir_len {
            return Err(SofaInterpError::HrirLengthMismatch {
                expected: self.hrir_len,
                actual: hrir.len(),
            });
        }
        let unit = coord.to_unit_vec();
        self.nodes.insert(
            id,
            SofaNode {
                id,
                coord,
                unit,
                hrir,
            },
        );
        Ok(())
    }

    pub fn insert_triangle(&mut self, triangle: SofaTriangle) -> Result<(), SofaInterpError> {
        if self.triangles.contains_key(&triangle.id) {
            return Err(SofaInterpError::DuplicateTriangleId { id: triangle.id });
        }
        let [a, b, c] = triangle.ids();
        for vertex_id in [a, b, c] {
            if !self.nodes.contains_key(&vertex_id) {
                return Err(SofaInterpError::UnknownVertexId { id: vertex_id });
            }
        }
        let v0 = self.nodes.get(&a).map(|n| n.unit);
        let v1 = self.nodes.get(&b).map(|n| n.unit);
        let v2 = self.nodes.get(&c).map(|n| n.unit);
        if let (Some(u0), Some(u1), Some(u2)) = (v0, v1, v2) {
            let det = u0.dot(u1.cross(u2));
            if det.abs() < MIN_DETERMINANT_EPS {
                return Err(SofaInterpError::FlatTriangle {
                    triangle_id: triangle.id,
                });
            }
        }
        self.used_node_ids.insert(a);
        self.used_node_ids.insert(b);
        self.used_node_ids.insert(c);
        self.triangles.insert(triangle.id, triangle);
        Ok(())
    }

    pub fn compute_spherical_barycentric(
        &self,
        triangle: SofaTriangle,
        target: UnitVec3,
    ) -> Result<BarycentricWeights, SofaInterpError> {
        let n0 = self
            .nodes
            .get(&triangle.a)
            .ok_or(SofaInterpError::UnknownVertexId { id: triangle.a })?;
        let n1 = self
            .nodes
            .get(&triangle.b)
            .ok_or(SofaInterpError::UnknownVertexId { id: triangle.b })?;
        let n2 = self
            .nodes
            .get(&triangle.c)
            .ok_or(SofaInterpError::UnknownVertexId { id: triangle.c })?;
        let v0 = n0.unit;
        let v1 = n1.unit;
        let v2 = n2.unit;
        let det = v0.dot(v1.cross(v2));
        if det.abs() < MIN_DETERMINANT_EPS {
            return Err(SofaInterpError::FlatTriangle {
                triangle_id: triangle.id,
            });
        }
        let u0 = target.dot(v1.cross(v2)) / det;
        let u1 = v0.dot(target.cross(v2)) / det;
        let u2 = v0.dot(v1.cross(target)) / det;
        let raw_sum = u0 + u1 + u2;
        if raw_sum <= MIN_DETERMINANT_EPS {
            return Err(SofaInterpError::NoContainingTriangle);
        }
        Ok(BarycentricWeights {
            w0: u0 / raw_sum,
            w1: u1 / raw_sum,
            w2: u2 / raw_sum,
        })
    }

    pub fn find_containing_triangle(
        &self,
        target: UnitVec3,
        tol: f64,
    ) -> Result<(u32, BarycentricWeights), SofaInterpError> {
        if self.nodes.is_empty() {
            return Err(SofaInterpError::EmptyGrid);
        }
        if self.nodes.len() < 3 {
            return Err(SofaInterpError::InsufficientVertices {
                found: self.nodes.len(),
            });
        }
        for (&tri_id, &tri) in &self.triangles {
            if let Ok(weights) = self.compute_spherical_barycentric(tri, target)
                && weights.is_inside(tol)
            {
                let clamped0 = weights.w0.max(0.0);
                let clamped1 = weights.w1.max(0.0);
                let clamped2 = weights.w2.max(0.0);
                let sum = clamped0 + clamped1 + clamped2;
                if sum > MIN_DETERMINANT_EPS {
                    let normalized = BarycentricWeights {
                        w0: clamped0 / sum,
                        w1: clamped1 / sum,
                        w2: clamped2 / sum,
                    };
                    if normalized.validate(tol.max(DEFAULT_WEIGHT_TOL)).is_ok() {
                        return Ok((tri_id, normalized));
                    }
                }
            }
        }
        Err(SofaInterpError::NoContainingTriangle)
    }

    pub fn find_nearest_node(&self, target: UnitVec3) -> Result<u32, SofaInterpError> {
        let mut best_id = None;
        let mut best_angle = f64::INFINITY;
        for (&id, node) in &self.nodes {
            let angle = node.unit.great_circle_angle_rad(target);
            if angle < best_angle {
                best_angle = angle;
                best_id = Some(id);
            }
        }
        best_id.ok_or(SofaInterpError::EmptyGrid)
    }

    pub fn estimate_woodworth_itd_samples(
        &self,
        coord: SphericalCoord,
        head_radius_m: f64,
    ) -> Result<f64, SofaInterpError> {
        if !head_radius_m.is_finite() {
            return Err(SofaInterpError::NonFiniteInput {
                field: "head_radius_m",
            });
        }
        if head_radius_m <= 0.0 {
            return Err(SofaInterpError::NonPositiveHeadRadius {
                value: format!("{head_radius_m:.6}"),
            });
        }
        let unit = coord.to_unit_vec();
        let lateral = unit.y.clamp(-1.0, 1.0);
        let theta = lateral.abs().asin();
        let sign = if lateral >= 0.0 { 1.0 } else { -1.0 };
        let delay_sec = sign * (head_radius_m / SPEED_OF_SOUND_M_PER_S) * (theta + theta.sin());
        let samples = delay_sec * (self.sample_rate_hz as f64);
        if !samples.is_finite() {
            return Err(SofaInterpError::NonFiniteItd);
        }
        Ok(samples)
    }

    pub fn interpolate(
        &self,
        query: SphericalCoord,
        mode: InterpolationMode,
        tol: f64,
    ) -> Result<InterpolatedResult, SofaInterpError> {
        let target = query.to_unit_vec();
        let (tri_id, weights) = self.find_containing_triangle(target, tol)?;
        let tri = self
            .triangles
            .get(&tri_id)
            .ok_or(SofaInterpError::NoContainingTriangle)?;
        let n0 = self
            .nodes
            .get(&tri.a)
            .ok_or(SofaInterpError::UnknownVertexId { id: tri.a })?;
        let n1 = self
            .nodes
            .get(&tri.b)
            .ok_or(SofaInterpError::UnknownVertexId { id: tri.b })?;
        let n2 = self
            .nodes
            .get(&tri.c)
            .ok_or(SofaInterpError::UnknownVertexId { id: tri.c })?;

        let mut left = vec![0.0; self.hrir_len];
        let mut right = vec![0.0; self.hrir_len];
        for i in 0..self.hrir_len {
            left[i] = weights.w0 * n0.hrir.left[i]
                + weights.w1 * n1.hrir.left[i]
                + weights.w2 * n2.hrir.left[i];
            right[i] = weights.w0 * n0.hrir.right[i]
                + weights.w1 * n1.hrir.right[i]
                + weights.w2 * n2.hrir.right[i];
        }

        let itd_samples = weights.w0 * n0.hrir.itd_samples
            + weights.w1 * n1.hrir.itd_samples
            + weights.w2 * n2.hrir.itd_samples;

        let (final_left, final_right) = match mode {
            InterpolationMode::LinearTimeDomain => (left, right),
            InterpolationMode::MinimumPhaseWithItd => {
                if itd_samples >= 0.0 {
                    (left, apply_fractional_delay(&right, itd_samples))
                } else {
                    (apply_fractional_delay(&left, -itd_samples), right)
                }
            }
        };

        Ok(InterpolatedResult {
            query,
            triangle_id: tri_id,
            node_ids: tri.ids(),
            weights,
            left: final_left,
            right: final_right,
            itd_samples,
            fallback_nearest: false,
        })
    }

    pub fn interpolate_with_nearest_fallback(
        &self,
        query: SphericalCoord,
        mode: InterpolationMode,
        tol: f64,
    ) -> Result<InterpolatedResult, SofaInterpError> {
        match self.interpolate(query, mode, tol) {
            Ok(result) => Ok(result),
            Err(SofaInterpError::NoContainingTriangle) => {
                let nearest_id = self.find_nearest_node(query.to_unit_vec())?;
                let node = self
                    .nodes
                    .get(&nearest_id)
                    .ok_or(SofaInterpError::EmptyGrid)?;
                Ok(InterpolatedResult {
                    query,
                    triangle_id: 0,
                    node_ids: [nearest_id, nearest_id, nearest_id],
                    weights: BarycentricWeights {
                        w0: 1.0,
                        w1: 0.0,
                        w2: 0.0,
                    },
                    left: node.hrir.left.clone(),
                    right: node.hrir.right.clone(),
                    itd_samples: node.hrir.itd_samples,
                    fallback_nearest: true,
                })
            }
            Err(err) => Err(err),
        }
    }

    pub fn interpolate_batch(
        &self,
        queries: &[SphericalCoord],
        mode: InterpolationMode,
        tol: f64,
    ) -> Result<Vec<InterpolatedResult>, SofaInterpError> {
        if queries.is_empty() {
            return Err(SofaInterpError::EmptyBatch);
        }
        let mut results = Vec::with_capacity(queries.len());
        for &query in queries {
            results.push(self.interpolate_with_nearest_fallback(query, mode, tol)?);
        }
        Ok(results)
    }

    pub fn unreferenced_node_ids(&self) -> Vec<u32> {
        self.nodes
            .keys()
            .copied()
            .filter(|id| !self.used_node_ids.contains(id))
            .collect()
    }
}

#[cfg(test)]
mod tests;
