use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const SPEED_OF_SOUND_MPS: f64 = 343.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const DEGENERATE_DET_EPS: f64 = 1.0e-12;
const WEIGHT_SUM_EPS: f64 = 1.0e-6;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum HrtfSofaInterpError {
    NonFiniteInput {
        field: &'static str,
    },
    EmptyGrid,
    InsufficientNeighbors {
        required: usize,
        found: usize,
    },
    DuplicateGridNode {
        node_id: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidHeadRadius {
        radius_m: f64,
    },
    InvalidElevationRange {
        elevation_deg: f64,
    },
    InvalidDistance {
        distance_m: f64,
    },
    InvalidIrLength {
        expected: usize,
        actual: usize,
    },
    DegenerateTriangle,
    PhaseAlignmentOutOfRange {
        delay_samples: f64,
        max_delay_samples: f64,
    },
    WeightsSumInvalid {
        sum: f64,
    },
    NodeNotFound {
        node_id: u32,
    },
    InvalidOnsetThreshold {
        ratio: f64,
    },
    ToleranceViolation {
        metric: &'static str,
    },
}

impl HrtfSofaInterpError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteInput { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::EmptyGrid => "SOFA 测量网格不能为空",
            Self::InsufficientNeighbors { .. } => "球面三角形插值所需的有效测量点不足",
            Self::DuplicateGridNode { .. } => "SOFA 测量网格存在重复节点标识",
            Self::InvalidSampleRate { .. } => "采样率必须为正且有限的数值",
            Self::InvalidHeadRadius { .. } => "头围半径必须为正且有限的数值",
            Self::InvalidElevationRange { .. } => "仰角超出有效球面范围（-90° 至 90°）",
            Self::InvalidDistance { .. } => "声源距离必须为正且有限的数值",
            Self::InvalidIrLength { .. } => "左右耳脉冲响应长度不一致或为空",
            Self::DegenerateTriangle => "候选球面三角形退化，无法计算有效重心权重",
            Self::PhaseAlignmentOutOfRange { .. } => "耳间延迟超出允许对齐范围",
            Self::WeightsSumInvalid { .. } => "插值重心权重之和偏离归一化约束",
            Self::NodeNotFound { .. } => "未在 SOFA 网格中找到指定测量节点",
            Self::InvalidOnsetThreshold { .. } => "起音检测阈值比例必须在 0.0 与 1.0 之间",
            Self::ToleranceViolation { .. } => "插值或相位对齐指标超出容差上限",
        }
    }
}

impl fmt::Display for HrtfSofaInterpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for HrtfSofaInterpError {}

fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else if value == 0.0 {
        0.0
    } else {
        value
    }
}

fn require_finite(value: f64, field: &'static str) -> Result<f64, HrtfSofaInterpError> {
    if !value.is_finite() {
        return Err(HrtfSofaInterpError::NonFiniteInput { field });
    }
    Ok(if value == 0.0 { 0.0 } else { value })
}

fn wrap_azimuth_deg(azimuth_deg: f64) -> f64 {
    let mut wrapped = (azimuth_deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped == -0.0 {
        wrapped = 0.0;
    }
    wrapped
}

fn vec_cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn vec_dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn vec_norm(a: [f64; 3]) -> f64 {
    vec_dot(a, a).sqrt()
}

fn vec_det(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    vec_dot(a, vec_cross(b, c))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

impl SphericalCoord {
    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        distance_m: f64,
    ) -> Result<Self, HrtfSofaInterpError> {
        let az = require_finite(azimuth_deg, "azimuth_deg")?;
        let el = require_finite(elevation_deg, "elevation_deg")?;
        let dist = require_finite(distance_m, "distance_m")?;
        if !(-90.0..=90.0).contains(&el) {
            return Err(HrtfSofaInterpError::InvalidElevationRange { elevation_deg: el });
        }
        if dist <= 0.0 {
            return Err(HrtfSofaInterpError::InvalidDistance { distance_m: dist });
        }
        Ok(Self {
            azimuth_deg: wrap_azimuth_deg(az),
            elevation_deg: el,
            distance_m: dist,
        })
    }

    pub fn to_unit_vector(&self) -> [f64; 3] {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        [
            flush_denormal(cos_el * az.sin()),
            flush_denormal(cos_el * az.cos()),
            flush_denormal(el.sin()),
        ]
    }

    pub fn great_circle_angle_rad(&self, other: &Self) -> f64 {
        let a = self.to_unit_vector();
        let b = other.to_unit_vector();
        let cross_norm = vec_norm(vec_cross(a, b));
        let dot = vec_dot(a, b);
        flush_denormal(cross_norm.atan2(dot))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarPairIr {
    pub left: Vec<f64>,
    pub right: Vec<f64>,
    pub sample_rate_hz: f64,
}

impl EarPairIr {
    pub fn new(
        left: Vec<f64>,
        right: Vec<f64>,
        sample_rate_hz: f64,
    ) -> Result<Self, HrtfSofaInterpError> {
        let fs = require_finite(sample_rate_hz, "sample_rate_hz")?;
        if fs <= 0.0 {
            return Err(HrtfSofaInterpError::InvalidSampleRate { sample_rate_hz: fs });
        }
        if left.is_empty() || left.len() != right.len() {
            return Err(HrtfSofaInterpError::InvalidIrLength {
                expected: left.len(),
                actual: right.len(),
            });
        }
        let mut clean_left = Vec::with_capacity(left.len());
        let mut clean_right = Vec::with_capacity(right.len());
        for &s in &left {
            let v = require_finite(s, "left_ir_sample")?;
            clean_left.push(flush_denormal(v));
        }
        for &s in &right {
            let v = require_finite(s, "right_ir_sample")?;
            clean_right.push(flush_denormal(v));
        }
        Ok(Self {
            left: clean_left,
            right: clean_right,
            sample_rate_hz: fs,
        })
    }

    pub fn len(&self) -> usize {
        self.left.len()
    }

    pub fn is_empty(&self) -> bool {
        self.left.is_empty()
    }

    pub fn peak_index_pair(&self) -> (usize, usize) {
        let left_idx = peak_abs_index(&self.left);
        let right_idx = peak_abs_index(&self.right);
        (left_idx, right_idx)
    }

    pub fn energy_pair(&self) -> (f64, f64) {
        let left_e = self.left.iter().map(|s| s * s).sum::<f64>();
        let right_e = self.right.iter().map(|s| s * s).sum::<f64>();
        (flush_denormal(left_e), flush_denormal(right_e))
    }

    pub fn onset_delay_samples(
        &self,
        threshold_ratio: f64,
    ) -> Result<(f64, f64), HrtfSofaInterpError> {
        let ratio = require_finite(threshold_ratio, "threshold_ratio")?;
        if !(ratio > 0.0 && ratio < 1.0) {
            return Err(HrtfSofaInterpError::InvalidOnsetThreshold { ratio });
        }
        Ok((
            detect_onset(&self.left, ratio),
            detect_onset(&self.right, ratio),
        ))
    }
}

fn peak_abs_index(samples: &[f64]) -> usize {
    let mut best_idx = 0usize;
    let mut best_val = 0.0f64;
    for (idx, &sample) in samples.iter().enumerate() {
        let mag = sample.abs();
        if mag > best_val {
            best_val = mag;
            best_idx = idx;
        }
    }
    best_idx
}

fn detect_onset(samples: &[f64], threshold_ratio: f64) -> f64 {
    let peak = samples.iter().map(|s| s.abs()).fold(0.0f64, f64::max);
    if peak <= DENORMAL_THRESHOLD {
        return 0.0;
    }
    let threshold = peak * threshold_ratio;
    for (idx, &sample) in samples.iter().enumerate() {
        let mag = sample.abs();
        if mag >= threshold {
            if idx == 0 {
                return 0.0;
            }
            let prev = samples[idx - 1].abs();
            let denom = mag - prev;
            if denom.abs() > DENORMAL_THRESHOLD {
                let frac = ((threshold - prev) / denom).clamp(0.0, 1.0);
                return (idx - 1) as f64 + frac;
            }
            return idx as f64;
        }
    }
    0.0
}

#[derive(Debug, Clone, PartialEq)]
pub struct HrtfGridNode {
    pub id: u32,
    pub coord: SphericalCoord,
    pub ir: EarPairIr,
    pub itd_samples: f64,
}

impl HrtfGridNode {
    pub fn new(
        id: u32,
        coord: SphericalCoord,
        ir: EarPairIr,
        itd_samples: f64,
    ) -> Result<Self, HrtfSofaInterpError> {
        let itd = require_finite(itd_samples, "itd_samples")?;
        Ok(Self {
            id,
            coord,
            ir,
            itd_samples: flush_denormal(itd),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SofaHrtfGrid {
    nodes: BTreeMap<u32, HrtfGridNode>,
    sample_rate_hz: f64,
    ir_length: usize,
    head_radius_m: f64,
}

impl SofaHrtfGrid {
    pub fn new(
        sample_rate_hz: f64,
        ir_length: usize,
        head_radius_m: f64,
    ) -> Result<Self, HrtfSofaInterpError> {
        let fs = require_finite(sample_rate_hz, "sample_rate_hz")?;
        if fs <= 0.0 {
            return Err(HrtfSofaInterpError::InvalidSampleRate { sample_rate_hz: fs });
        }
        if ir_length == 0 {
            return Err(HrtfSofaInterpError::InvalidIrLength {
                expected: 1,
                actual: 0,
            });
        }
        let radius = require_finite(head_radius_m, "head_radius_m")?;
        if radius <= 0.0 {
            return Err(HrtfSofaInterpError::InvalidHeadRadius { radius_m: radius });
        }
        Ok(Self {
            nodes: BTreeMap::new(),
            sample_rate_hz: fs,
            ir_length,
            head_radius_m: radius,
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn ir_length(&self) -> usize {
        self.ir_length
    }

    pub fn head_radius_m(&self) -> f64 {
        self.head_radius_m
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn get_node(&self, node_id: u32) -> Result<&HrtfGridNode, HrtfSofaInterpError> {
        self.nodes
            .get(&node_id)
            .ok_or(HrtfSofaInterpError::NodeNotFound { node_id })
    }

    pub fn insert_node(&mut self, node: HrtfGridNode) -> Result<(), HrtfSofaInterpError> {
        if self.nodes.contains_key(&node.id) {
            return Err(HrtfSofaInterpError::DuplicateGridNode { node_id: node.id });
        }
        if (node.ir.sample_rate_hz - self.sample_rate_hz).abs() > 1.0e-9 {
            return Err(HrtfSofaInterpError::InvalidSampleRate {
                sample_rate_hz: node.ir.sample_rate_hz,
            });
        }
        if node.ir.len() != self.ir_length {
            return Err(HrtfSofaInterpError::InvalidIrLength {
                expected: self.ir_length,
                actual: node.ir.len(),
            });
        }
        self.nodes.insert(node.id, node);
        Ok(())
    }

    pub fn nearest_k(
        &self,
        target: &SphericalCoord,
        k: usize,
    ) -> Result<Vec<(u32, f64)>, HrtfSofaInterpError> {
        if self.nodes.is_empty() {
            return Err(HrtfSofaInterpError::EmptyGrid);
        }
        if self.nodes.len() < k {
            return Err(HrtfSofaInterpError::InsufficientNeighbors {
                required: k,
                found: self.nodes.len(),
            });
        }
        let mut ranked: Vec<(u32, f64)> = self
            .nodes
            .iter()
            .map(|(&id, node)| (id, target.great_circle_angle_rad(&node.coord)))
            .collect();
        ranked.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        ranked.truncate(k);
        Ok(ranked)
    }

    pub fn build_triangle_candidates(
        &self,
        target: &SphericalCoord,
        max_neighbors: usize,
    ) -> Result<Vec<[u32; 3]>, HrtfSofaInterpError> {
        if self.nodes.is_empty() {
            return Err(HrtfSofaInterpError::EmptyGrid);
        }
        if self.nodes.len() < 3 {
            return Err(HrtfSofaInterpError::InsufficientNeighbors {
                required: 3,
                found: self.nodes.len(),
            });
        }
        let neighbor_count = max_neighbors.max(3).min(self.nodes.len());
        let neighbors = self.nearest_k(target, neighbor_count)?;
        let mut unique_triples: BTreeSet<[u32; 3]> = BTreeSet::new();
        for i in 0..neighbors.len() {
            for j in (i + 1)..neighbors.len() {
                for m in (j + 1)..neighbors.len() {
                    let mut tri = [neighbors[i].0, neighbors[j].0, neighbors[m].0];
                    tri.sort_unstable();
                    unique_triples.insert(tri);
                }
            }
        }
        Ok(unique_triples.into_iter().collect())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarycentricWeights {
    pub node_ids: [u32; 3],
    pub weights: [f64; 3],
    pub residual_angle_rad: f64,
    pub is_inside: bool,
}

impl BarycentricWeights {
    pub fn sum(&self) -> f64 {
        self.weights[0] + self.weights[1] + self.weights[2]
    }

    pub fn validate(&self, tolerance: f64) -> Result<(), HrtfSofaInterpError> {
        let sum = self.sum();
        if !sum.is_finite() || (sum - 1.0).abs() > tolerance {
            return Err(HrtfSofaInterpError::WeightsSumInvalid { sum });
        }
        for &w in &self.weights {
            if !w.is_finite() {
                return Err(HrtfSofaInterpError::NonFiniteInput {
                    field: "barycentric_weight",
                });
            }
        }
        Ok(())
    }
}

pub fn compute_spherical_barycentric(
    target: &SphericalCoord,
    n0: &HrtfGridNode,
    n1: &HrtfGridNode,
    n2: &HrtfGridNode,
) -> Result<BarycentricWeights, HrtfSofaInterpError> {
    let p = target.to_unit_vector();
    let v0 = n0.coord.to_unit_vector();
    let v1 = n1.coord.to_unit_vector();
    let v2 = n2.coord.to_unit_vector();

    let det = vec_det(v0, v1, v2);
    if !det.is_finite() || det.abs() < DEGENERATE_DET_EPS {
        return Err(HrtfSofaInterpError::DegenerateTriangle);
    }

    let raw0 = vec_det(p, v1, v2) / det;
    let raw1 = vec_det(v0, p, v2) / det;
    let raw2 = vec_det(v0, v1, p) / det;

    if !raw0.is_finite() || !raw1.is_finite() || !raw2.is_finite() {
        return Err(HrtfSofaInterpError::DegenerateTriangle);
    }

    let inside_eps = -1.0e-7;
    let is_inside = raw0 >= inside_eps && raw1 >= inside_eps && raw2 >= inside_eps;

    let mut w0 = raw0.max(0.0);
    let mut w1 = raw1.max(0.0);
    let mut w2 = raw2.max(0.0);
    let total = w0 + w1 + w2;
    if total <= DENORMAL_THRESHOLD {
        return Err(HrtfSofaInterpError::DegenerateTriangle);
    }
    w0 = flush_denormal(w0 / total);
    w1 = flush_denormal(w1 / total);
    w2 = flush_denormal(w2 / total);

    let interp_vec = [
        w0 * v0[0] + w1 * v1[0] + w2 * v2[0],
        w0 * v0[1] + w1 * v1[1] + w2 * v2[1],
        w0 * v0[2] + w1 * v1[2] + w2 * v2[2],
    ];
    let norm = vec_norm(interp_vec);
    let residual_angle_rad = if norm > DENORMAL_THRESHOLD {
        let unit = [
            interp_vec[0] / norm,
            interp_vec[1] / norm,
            interp_vec[2] / norm,
        ];
        flush_denormal(vec_norm(vec_cross(p, unit)).atan2(vec_dot(p, unit)))
    } else {
        PI
    };

    Ok(BarycentricWeights {
        node_ids: [n0.id, n1.id, n2.id],
        weights: [w0, w1, w2],
        residual_angle_rad,
        is_inside,
    })
}

pub fn select_best_triangle(
    grid: &SofaHrtfGrid,
    target: &SphericalCoord,
    max_neighbors: usize,
) -> Result<BarycentricWeights, HrtfSofaInterpError> {
    let candidates = grid.build_triangle_candidates(target, max_neighbors)?;
    let mut best_inside: Option<(f64, BarycentricWeights)> = None;
    let mut best_fallback: Option<(f64, BarycentricWeights)> = None;

    for tri in candidates {
        let n0 = grid.get_node(tri[0])?;
        let n1 = grid.get_node(tri[1])?;
        let n2 = grid.get_node(tri[2])?;
        let weights = match compute_spherical_barycentric(target, n0, n1, n2) {
            Ok(w) => w,
            Err(HrtfSofaInterpError::DegenerateTriangle) => continue,
            Err(err) => return Err(err),
        };
        let perimeter = n0.coord.great_circle_angle_rad(&n1.coord)
            + n1.coord.great_circle_angle_rad(&n2.coord)
            + n2.coord.great_circle_angle_rad(&n0.coord);
        if weights.is_inside {
            let score = weights.residual_angle_rad * 4.0 + perimeter;
            match &best_inside {
                None => best_inside = Some((score, weights)),
                Some((prev_score, _)) if score < *prev_score => {
                    best_inside = Some((score, weights));
                }
                _ => {}
            }
        } else {
            let score = weights.residual_angle_rad * 8.0 + perimeter;
            match &best_fallback {
                None => best_fallback = Some((score, weights)),
                Some((prev_score, _)) if score < *prev_score => {
                    best_fallback = Some((score, weights));
                }
                _ => {}
            }
        }
    }

    let chosen = best_inside
        .or(best_fallback)
        .map(|(_, w)| w)
        .ok_or(HrtfSofaInterpError::DegenerateTriangle)?;
    chosen.validate(WEIGHT_SUM_EPS)?;
    Ok(chosen)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PhaseAlignmentMode {
    MinimumPhaseWithItd,
    CrossCorrelationPeak,
    OnsetThreshold { ratio: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseAlignmentConfig {
    pub mode: PhaseAlignmentMode,
    pub max_delay_samples: f64,
    pub crossfeed_auto_bypass: bool,
}

impl PhaseAlignmentConfig {
    pub fn default_for_sample_rate(
        sample_rate_hz: f64,
        head_radius_m: f64,
    ) -> Result<Self, HrtfSofaInterpError> {
        let fs = require_finite(sample_rate_hz, "sample_rate_hz")?;
        if fs <= 0.0 {
            return Err(HrtfSofaInterpError::InvalidSampleRate { sample_rate_hz: fs });
        }
        let radius = require_finite(head_radius_m, "head_radius_m")?;
        if radius <= 0.0 {
            return Err(HrtfSofaInterpError::InvalidHeadRadius { radius_m: radius });
        }
        let theoretical_max = radius * (PI * 0.5 + 1.0) / SPEED_OF_SOUND_MPS * fs;
        Ok(Self {
            mode: PhaseAlignmentMode::MinimumPhaseWithItd,
            max_delay_samples: (theoretical_max * 1.5).max(4.0),
            crossfeed_auto_bypass: true,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseAlignmentResult {
    pub aligned_left: Vec<f64>,
    pub aligned_right: Vec<f64>,
    pub applied_itd_samples: f64,
    pub left_shift_samples: f64,
    pub right_shift_samples: f64,
    pub residual_phase_error_rad: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterpSpecResult {
    pub target: SphericalCoord,
    pub weights: BarycentricWeights,
    pub interpolated_ir: EarPairIr,
    pub alignment: PhaseAlignmentResult,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterpSpecReport {
    pub total_queries: usize,
    pub inside_triangle_hits: usize,
    pub fallback_hits: usize,
    pub max_weight_sum_error: f64,
    pub max_itd_error_samples: f64,
    pub max_phase_error_rad: f64,
    pub passed: bool,
    pub summary_zh: String,
}

pub fn woodworth_itd_samples(
    azimuth_deg: f64,
    elevation_deg: f64,
    head_radius_m: f64,
    sample_rate_hz: f64,
) -> Result<f64, HrtfSofaInterpError> {
    let az = require_finite(azimuth_deg, "azimuth_deg")?;
    let el = require_finite(elevation_deg, "elevation_deg")?;
    let radius = require_finite(head_radius_m, "head_radius_m")?;
    let fs = require_finite(sample_rate_hz, "sample_rate_hz")?;
    if !(-90.0..=90.0).contains(&el) {
        return Err(HrtfSofaInterpError::InvalidElevationRange { elevation_deg: el });
    }
    if radius <= 0.0 {
        return Err(HrtfSofaInterpError::InvalidHeadRadius { radius_m: radius });
    }
    if fs <= 0.0 {
        return Err(HrtfSofaInterpError::InvalidSampleRate { sample_rate_hz: fs });
    }
    let az_rad = wrap_azimuth_deg(az).to_radians();
    let el_rad = el.to_radians();
    let lateral = (az_rad.sin() * el_rad.cos()).clamp(-1.0, 1.0);
    let theta = lateral.asin().abs();
    let delay_sec = radius / SPEED_OF_SOUND_MPS * (theta + theta.sin());
    let signed_sec = if lateral >= 0.0 {
        delay_sec
    } else {
        -delay_sec
    };
    Ok(flush_denormal(signed_sec * fs))
}

pub fn lagrange4_fractional_shift(
    samples: &[f64],
    delay_samples: f64,
) -> Result<Vec<f64>, HrtfSofaInterpError> {
    let delay = require_finite(delay_samples, "delay_samples")?;
    if samples.is_empty() {
        return Err(HrtfSofaInterpError::InvalidIrLength {
            expected: 1,
            actual: 0,
        });
    }
    let len = samples.len() as isize;
    let mut output = Vec::with_capacity(samples.len());
    for n in 0..samples.len() {
        let src = n as f64 - delay;
        let base = src.floor() as isize;
        let mu = src - base as f64;
        let x0 = base - 1;
        let x1 = base;
        let x2 = base + 1;
        let x3 = base + 2;

        let s0 = if x0 >= 0 && x0 < len {
            samples[x0 as usize]
        } else {
            0.0
        };
        let s1 = if x1 >= 0 && x1 < len {
            samples[x1 as usize]
        } else {
            0.0
        };
        let s2 = if x2 >= 0 && x2 < len {
            samples[x2 as usize]
        } else {
            0.0
        };
        let s3 = if x3 >= 0 && x3 < len {
            samples[x3 as usize]
        } else {
            0.0
        };

        let c0 = -(mu) * (mu - 1.0) * (mu - 2.0) / 6.0;
        let c1 = (mu + 1.0) * (mu - 1.0) * (mu - 2.0) / 2.0;
        let c2 = -(mu + 1.0) * mu * (mu - 2.0) / 2.0;
        let c3 = (mu + 1.0) * mu * (mu - 1.0) / 6.0;

        let val = c0 * s0 + c1 * s1 + c2 * s2 + c3 * s3;
        output.push(flush_denormal(val));
    }
    Ok(output)
}

pub fn estimate_cross_correlation_lag(left: &[f64], right: &[f64], max_lag: usize) -> f64 {
    let n = left.len().min(right.len());
    if n == 0 {
        return 0.0;
    }
    let bound = max_lag.min(n.saturating_sub(1)) as isize;
    let mut best_lag = 0isize;
    let mut best_corr = f64::NEG_INFINITY;
    for lag in -bound..=bound {
        let mut corr = 0.0f64;
        for i in 0..n {
            let j = i as isize - lag;
            if j >= 0 && (j as usize) < n {
                corr += left[i] * right[j as usize];
            }
        }
        if corr > best_corr {
            best_corr = corr;
            best_lag = lag;
        }
    }
    best_lag as f64
}

fn compute_residual_phase_error_rad(
    left: &[f64],
    right: &[f64],
    expected_itd_samples: f64,
    max_lag: usize,
) -> f64 {
    let observed_lag = estimate_cross_correlation_lag(left, right, max_lag);
    let diff_samples = (observed_lag - expected_itd_samples).abs();
    let denom = (max_lag.max(1) as f64).max(1.0);
    flush_denormal((diff_samples / denom * PI).min(PI))
}

fn fnv1a_update_u64(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= b as u64;
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn compute_fingerprint(
    weights: &BarycentricWeights,
    left: &[f64],
    right: &[f64],
    itd_samples: f64,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &id in &weights.node_ids {
        fnv1a_update_u64(&mut hash, &id.to_le_bytes());
    }
    for &w in &weights.weights {
        fnv1a_update_u64(&mut hash, &w.to_bits().to_le_bytes());
    }
    fnv1a_update_u64(&mut hash, &itd_samples.to_bits().to_le_bytes());
    for &s in left {
        fnv1a_update_u64(&mut hash, &s.to_bits().to_le_bytes());
    }
    for &s in right {
        fnv1a_update_u64(&mut hash, &s.to_bits().to_le_bytes());
    }
    hash
}

fn node_alignment_shifts(
    node: &HrtfGridNode,
    config: &PhaseAlignmentConfig,
) -> Result<(f64, f64), HrtfSofaInterpError> {
    let max_lag = config.max_delay_samples.ceil().max(1.0) as usize;
    let raw_itd = match config.mode {
        PhaseAlignmentMode::MinimumPhaseWithItd => node.itd_samples,
        PhaseAlignmentMode::CrossCorrelationPeak => {
            estimate_cross_correlation_lag(&node.ir.left, &node.ir.right, max_lag)
        }
        PhaseAlignmentMode::OnsetThreshold { ratio } => {
            let (ol, or) = node.ir.onset_delay_samples(ratio)?;
            ol - or
        }
    };
    if raw_itd.abs() > config.max_delay_samples {
        return Err(HrtfSofaInterpError::PhaseAlignmentOutOfRange {
            delay_samples: raw_itd,
            max_delay_samples: config.max_delay_samples,
        });
    }
    if raw_itd >= 0.0 {
        Ok((-raw_itd, 0.0))
    } else {
        Ok((0.0, raw_itd))
    }
}

pub fn interpolate_and_align(
    grid: &SofaHrtfGrid,
    target: &SphericalCoord,
    config: &PhaseAlignmentConfig,
) -> Result<InterpSpecResult, HrtfSofaInterpError> {
    let weights = select_best_triangle(grid, target, 8)?;
    let n0 = grid.get_node(weights.node_ids[0])?;
    let n1 = grid.get_node(weights.node_ids[1])?;
    let n2 = grid.get_node(weights.node_ids[2])?;
    let nodes = [n0, n1, n2];

    let ir_len = grid.ir_length();
    let mut blended_left = vec![0.0f64; ir_len];
    let mut blended_right = vec![0.0f64; ir_len];
    let mut blended_itd = 0.0f64;

    for (idx, node) in nodes.iter().enumerate() {
        let w = weights.weights[idx];
        let (left_shift, right_shift) = node_alignment_shifts(node, config)?;
        let aligned_l = lagrange4_fractional_shift(&node.ir.left, left_shift)?;
        let aligned_r = lagrange4_fractional_shift(&node.ir.right, right_shift)?;
        for s in 0..ir_len {
            blended_left[s] += w * aligned_l[s];
            blended_right[s] += w * aligned_r[s];
        }
        blended_itd += w * node.itd_samples;
    }

    blended_itd = flush_denormal(blended_itd);
    if blended_itd.abs() > config.max_delay_samples {
        return Err(HrtfSofaInterpError::PhaseAlignmentOutOfRange {
            delay_samples: blended_itd,
            max_delay_samples: config.max_delay_samples,
        });
    }

    let (apply_left, apply_right) = if blended_itd >= 0.0 {
        (blended_itd, 0.0)
    } else {
        (0.0, -blended_itd)
    };

    let final_left = lagrange4_fractional_shift(&blended_left, apply_left)?;
    let final_right = lagrange4_fractional_shift(&blended_right, apply_right)?;
    let interpolated_ir = EarPairIr::new(
        final_left.clone(),
        final_right.clone(),
        grid.sample_rate_hz(),
    )?;

    let max_lag = config.max_delay_samples.ceil().max(1.0) as usize;
    let residual_phase_error_rad =
        compute_residual_phase_error_rad(&final_left, &final_right, blended_itd, max_lag);

    let fingerprint_fnv1a64 = compute_fingerprint(
        &weights,
        &interpolated_ir.left,
        &interpolated_ir.right,
        blended_itd,
    );

    let alignment = PhaseAlignmentResult {
        aligned_left: final_left,
        aligned_right: final_right,
        applied_itd_samples: blended_itd,
        left_shift_samples: apply_left,
        right_shift_samples: apply_right,
        residual_phase_error_rad,
    };

    Ok(InterpSpecResult {
        target: *target,
        weights,
        interpolated_ir,
        alignment,
        fingerprint_fnv1a64,
    })
}

pub fn run_spec_audit(
    grid: &SofaHrtfGrid,
    targets: &[SphericalCoord],
    config: &PhaseAlignmentConfig,
    weight_sum_tol: f64,
    itd_tol_samples: f64,
) -> Result<InterpSpecReport, HrtfSofaInterpError> {
    if targets.is_empty() {
        return Err(HrtfSofaInterpError::ToleranceViolation {
            metric: "targets_empty",
        });
    }
    let mut inside_triangle_hits = 0usize;
    let mut fallback_hits = 0usize;
    let mut max_weight_sum_error = 0.0f64;
    let mut max_itd_error_samples = 0.0f64;
    let mut max_phase_error_rad = 0.0f64;

    for target in targets {
        let res = interpolate_and_align(grid, target, config)?;
        if res.weights.is_inside {
            inside_triangle_hits += 1;
        } else {
            fallback_hits += 1;
        }
        let w_err = (res.weights.sum() - 1.0).abs();
        if w_err > max_weight_sum_error {
            max_weight_sum_error = w_err;
        }
        let ref_itd = woodworth_itd_samples(
            target.azimuth_deg,
            target.elevation_deg,
            grid.head_radius_m(),
            grid.sample_rate_hz(),
        )?;
        let itd_err = (res.alignment.applied_itd_samples - ref_itd).abs();
        if itd_err > max_itd_error_samples {
            max_itd_error_samples = itd_err;
        }
        if res.alignment.residual_phase_error_rad > max_phase_error_rad {
            max_phase_error_rad = res.alignment.residual_phase_error_rad;
        }
    }

    let passed = max_weight_sum_error <= weight_sum_tol && max_itd_error_samples <= itd_tol_samples;
    let summary_zh = if passed {
        format!(
            "SOFA HRTF 球面插值规范校验通过：共 {} 组查询，内部三角命中 {}，回退 {}，最大权重误差 {:.2e}，最大 ITD 误差 {:.3} 采样点",
            targets.len(),
            inside_triangle_hits,
            fallback_hits,
            max_weight_sum_error,
            max_itd_error_samples
        )
    } else {
        format!(
            "SOFA HRTF 球面插值规范校验未通过：最大权重误差 {:.2e}（容差 {:.2e}），最大 ITD 误差 {:.3} 采样点（容差 {:.3}）",
            max_weight_sum_error, weight_sum_tol, max_itd_error_samples, itd_tol_samples
        )
    };

    Ok(InterpSpecReport {
        total_queries: targets.len(),
        inside_triangle_hits,
        fallback_hits,
        max_weight_sum_error,
        max_itd_error_samples,
        max_phase_error_rad,
        passed,
        summary_zh,
    })
}

#[cfg(test)]
mod tests;
