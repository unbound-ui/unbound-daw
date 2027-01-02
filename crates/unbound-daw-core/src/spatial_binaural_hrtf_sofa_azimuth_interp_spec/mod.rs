use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const WEIGHT_SUM_TOL: f64 = 1.0e-6;
const DET_EPS: f64 = 1.0e-12;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;

#[derive(Debug, Clone, PartialEq)]
pub enum HrtfSofaError {
    InvalidCoordinate {
        azimuth_deg: f64,
        elevation_deg: f64,
    },
    EmptyDataset,
    InsufficientNodes {
        required: usize,
        actual: usize,
    },
    CollinearTriangle {
        vertex_ids: [u32; 3],
    },
    DuplicateVertex {
        vertex_id: u32,
    },
    InvalidWeightSum {
        sum: f64,
    },
    NegativeWeight {
        index: usize,
        value: f64,
    },
    InvalidSampleRate {
        rate_hz: u32,
    },
    SampleRateMismatch {
        source_hz: u32,
        target_hz: u32,
    },
    InvalidDelay {
        delay_samples: f64,
    },
    InvalidHrirLength {
        length: usize,
    },
    HrirLengthMismatch {
        base_len: usize,
        actual: usize,
    },
    NodeNotFound {
        node_id: u32,
    },
}

impl fmt::Display for HrtfSofaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCoordinate {
                azimuth_deg,
                elevation_deg,
            } => write!(
                f,
                "无效球面坐标：方位角={azimuth_deg}度，仰角={elevation_deg}度"
            ),
            Self::EmptyDataset => write!(f, "HRTF/SOFA 数据集为空"),
            Self::InsufficientNodes { required, actual } => write!(
                f,
                "HRTF/SOFA 节点数量不足：至少需要 {required} 个，实际为 {actual} 个"
            ),
            Self::CollinearTriangle { vertex_ids } => {
                write!(f, "球面三角形退化或共线：顶点={vertex_ids:?}")
            }
            Self::DuplicateVertex { vertex_id } => {
                write!(f, "球面三角形包含重复顶点：节点={vertex_id}")
            }
            Self::InvalidWeightSum { sum } => {
                write!(f, "插值权重总和异常：{sum}，期望为 1.0")
            }
            Self::NegativeWeight { index, value } => {
                write!(f, "插值权重存在负值或非有限值：索引={index}，数值={value}")
            }
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "不支持的采样率：{rate_hz} Hz")
            }
            Self::SampleRateMismatch {
                source_hz,
                target_hz,
            } => write!(
                f,
                "采样率不匹配：源采样率={source_hz} Hz，目标采样率={target_hz} Hz"
            ),
            Self::InvalidDelay { delay_samples } => {
                write!(f, "无效的延迟采样数：{delay_samples}")
            }
            Self::InvalidHrirLength { length } => {
                write!(f, "无效的 HRIR 长度：{length}")
            }
            Self::HrirLengthMismatch { base_len, actual } => {
                write!(f, "HRIR 长度不一致：期望={base_len}，实际={actual}")
            }
            Self::NodeNotFound { node_id } => {
                write!(f, "未找到指定的 HRTF 节点：{node_id}")
            }
        }
    }
}

impl Error for HrtfSofaError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SphericalDirection {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, HrtfSofaError> {
        if !azimuth_deg.is_finite()
            || !elevation_deg.is_finite()
            || elevation_deg < -90.0
            || elevation_deg > 90.0
        {
            return Err(HrtfSofaError::InvalidCoordinate {
                azimuth_deg,
                elevation_deg,
            });
        }
        let wrapped = azimuth_deg.rem_euclid(360.0);
        let normalized_az = if (wrapped - 360.0).abs() <= DET_EPS {
            0.0
        } else {
            wrapped
        };
        Ok(Self {
            azimuth_deg: normalized_az,
            elevation_deg,
        })
    }

    pub fn to_unit_vector(self) -> [f64; 3] {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        [cos_el * az.cos(), cos_el * az.sin(), el.sin()]
    }

    pub fn angular_distance_rad(self, other: Self) -> f64 {
        let a = self.to_unit_vector();
        let b = other.to_unit_vector();
        let dot = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0);
        dot.acos()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HrtfGridNode {
    pub id: u32,
    pub direction: SphericalDirection,
    pub itd_samples: f64,
    pub hrir_length: usize,
    pub sample_rate_hz: u32,
}

impl HrtfGridNode {
    pub fn new(
        id: u32,
        direction: SphericalDirection,
        itd_samples: f64,
        hrir_length: usize,
        sample_rate_hz: u32,
    ) -> Result<Self, HrtfSofaError> {
        if !itd_samples.is_finite() || itd_samples < 0.0 {
            return Err(HrtfSofaError::InvalidDelay {
                delay_samples: itd_samples,
            });
        }
        if hrir_length == 0 {
            return Err(HrtfSofaError::InvalidHrirLength {
                length: hrir_length,
            });
        }
        validate_sample_rate(sample_rate_hz)?;
        Ok(Self {
            id,
            direction,
            itd_samples,
            hrir_length,
            sample_rate_hz,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InterpWeights {
    pub vertex_ids: [u32; 3],
    pub weights: [f64; 3],
}

impl InterpWeights {
    pub fn new(vertex_ids: [u32; 3], weights: [f64; 3]) -> Result<Self, HrtfSofaError> {
        let mut seen = BTreeSet::new();
        for id in vertex_ids {
            if !seen.insert(id) {
                return Err(HrtfSofaError::DuplicateVertex { vertex_id: id });
            }
        }
        let mut sum = 0.0;
        for (idx, w) in weights.iter().copied().enumerate() {
            if !w.is_finite() || w < 0.0 {
                return Err(HrtfSofaError::NegativeWeight {
                    index: idx,
                    value: w,
                });
            }
            sum += w;
        }
        if (sum - 1.0).abs() > WEIGHT_SUM_TOL {
            return Err(HrtfSofaError::InvalidWeightSum { sum });
        }
        Ok(Self {
            vertex_ids,
            weights,
        })
    }

    pub fn interpolate_scalar(self, values: [f64; 3]) -> f64 {
        values[0] * self.weights[0] + values[1] * self.weights[1] + values[2] * self.weights[2]
    }

    pub fn interpolate_hrir(self, hrirs: [&[f64]; 3]) -> Result<Vec<f64>, HrtfSofaError> {
        let base_len = hrirs[0].len();
        if base_len == 0 {
            return Err(HrtfSofaError::InvalidHrirLength { length: 0 });
        }
        for hrir in hrirs.iter().skip(1) {
            if hrir.len() != base_len {
                return Err(HrtfSofaError::HrirLengthMismatch {
                    base_len,
                    actual: hrir.len(),
                });
            }
        }
        let mut out = Vec::with_capacity(base_len);
        for idx in 0..base_len {
            let sample = hrirs[0][idx] * self.weights[0]
                + hrirs[1][idx] * self.weights[1]
                + hrirs[2][idx] * self.weights[2];
            out.push(sample);
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleRatePolicy {
    StrictMatch,
    LinearResample,
    WindowedSincResample,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleRatePlan {
    pub source_hz: u32,
    pub target_hz: u32,
    pub ratio: f64,
    pub policy: SampleRatePolicy,
    pub requires_resample: bool,
    pub output_hrir_length: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DelayAlignmentSpec {
    pub raw_itd_samples: [f64; 3],
    pub interpolated_itd_samples: f64,
    pub min_phase_offset_samples: f64,
    pub common_delay_samples: f64,
    pub residual_delay_samples: f64,
    pub integer_shift: usize,
    pub fractional_shift: f64,
    pub sample_rate_hz: u32,
}

impl DelayAlignmentSpec {
    pub fn itd_microseconds(self) -> f64 {
        self.interpolated_itd_samples * 1_000_000.0 / f64::from(self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SphericalTriangle {
    pub vertex_ids: [u32; 3],
    pub vertices: [SphericalDirection; 3],
}

impl SphericalTriangle {
    pub fn new(
        vertex_ids: [u32; 3],
        vertices: [SphericalDirection; 3],
    ) -> Result<Self, HrtfSofaError> {
        let mut seen = BTreeSet::new();
        for id in vertex_ids {
            if !seen.insert(id) {
                return Err(HrtfSofaError::DuplicateVertex { vertex_id: id });
            }
        }
        let a = vertices[0].to_unit_vector();
        let b = vertices[1].to_unit_vector();
        let c = vertices[2].to_unit_vector();
        let det = det3(a, b, c);
        if det.abs() <= DET_EPS {
            return Err(HrtfSofaError::CollinearTriangle { vertex_ids });
        }
        Ok(Self {
            vertex_ids,
            vertices,
        })
    }

    pub fn solve_weights(
        &self,
        target: SphericalDirection,
    ) -> Result<InterpWeights, HrtfSofaError> {
        let p = target.to_unit_vector();
        let a = self.vertices[0].to_unit_vector();
        let b = self.vertices[1].to_unit_vector();
        let c = self.vertices[2].to_unit_vector();
        let det = det3(a, b, c);
        if det.abs() <= DET_EPS {
            return Err(HrtfSofaError::CollinearTriangle {
                vertex_ids: self.vertex_ids,
            });
        }
        let w0 = det3(p, b, c) / det;
        let w1 = det3(a, p, c) / det;
        let w2 = det3(a, b, p) / det;
        let raw = [w0.max(0.0), w1.max(0.0), w2.max(0.0)];
        let sum = raw[0] + raw[1] + raw[2];
        if !sum.is_finite() || sum <= DET_EPS {
            return Err(HrtfSofaError::CollinearTriangle {
                vertex_ids: self.vertex_ids,
            });
        }
        let normalized = [raw[0] / sum, raw[1] / sum, raw[2] / sum];
        InterpWeights::new(self.vertex_ids, normalized)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HrtfSofaDataset {
    pub sample_rate_hz: u32,
    nodes: BTreeMap<u32, HrtfGridNode>,
}

impl HrtfSofaDataset {
    pub fn new(sample_rate_hz: u32) -> Result<Self, HrtfSofaError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(Self {
            sample_rate_hz,
            nodes: BTreeMap::new(),
        })
    }

    pub fn insert_node(&mut self, node: HrtfGridNode) -> Result<(), HrtfSofaError> {
        if node.sample_rate_hz != self.sample_rate_hz {
            return Err(HrtfSofaError::SampleRateMismatch {
                source_hz: node.sample_rate_hz,
                target_hz: self.sample_rate_hz,
            });
        }
        self.nodes.insert(node.id, node);
        Ok(())
    }

    pub fn node(&self, id: u32) -> Option<&HrtfGridNode> {
        self.nodes.get(&id)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn nearest_three_ids(&self, target: SphericalDirection) -> Result<[u32; 3], HrtfSofaError> {
        if self.nodes.is_empty() {
            return Err(HrtfSofaError::EmptyDataset);
        }
        if self.nodes.len() < 3 {
            return Err(HrtfSofaError::InsufficientNodes {
                required: 3,
                actual: self.nodes.len(),
            });
        }
        let mut ranked: Vec<(f64, u32)> = self
            .nodes
            .values()
            .map(|n| (n.direction.angular_distance_rad(target), n.id))
            .collect();
        ranked.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        Ok([ranked[0].1, ranked[1].1, ranked[2].1])
    }

    pub fn evaluate_triangle_interp(
        &self,
        vertex_ids: [u32; 3],
        target: SphericalDirection,
        min_phase_offsets: [f64; 3],
    ) -> Result<(InterpWeights, DelayAlignmentSpec), HrtfSofaError> {
        let mut vertices = [target; 3];
        let mut itds = [0.0; 3];
        for (idx, id) in vertex_ids.iter().copied().enumerate() {
            let node = self
                .nodes
                .get(&id)
                .ok_or(HrtfSofaError::NodeNotFound { node_id: id })?;
            vertices[idx] = node.direction;
            itds[idx] = node.itd_samples;
        }
        let triangle = SphericalTriangle::new(vertex_ids, vertices)?;
        let weights = triangle.solve_weights(target)?;
        let delay = compute_delay_alignment(weights, itds, min_phase_offsets, self.sample_rate_hz)?;
        Ok((weights, delay))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralInterpReport {
    pub target: SphericalDirection,
    pub weights: InterpWeights,
    pub delay_alignment: DelayAlignmentSpec,
    pub sample_rate_plan: SampleRatePlan,
}

pub fn validate_sample_rate(rate_hz: u32) -> Result<(), HrtfSofaError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate_hz) {
        return Err(HrtfSofaError::InvalidSampleRate { rate_hz });
    }
    Ok(())
}

pub fn plan_sample_rate_match(
    source_hz: u32,
    target_hz: u32,
    source_hrir_length: usize,
    policy: SampleRatePolicy,
) -> Result<SampleRatePlan, HrtfSofaError> {
    validate_sample_rate(source_hz)?;
    validate_sample_rate(target_hz)?;
    if source_hrir_length == 0 {
        return Err(HrtfSofaError::InvalidHrirLength {
            length: source_hrir_length,
        });
    }
    if source_hz != target_hz && policy == SampleRatePolicy::StrictMatch {
        return Err(HrtfSofaError::SampleRateMismatch {
            source_hz,
            target_hz,
        });
    }
    let ratio = f64::from(target_hz) / f64::from(source_hz);
    let requires_resample = source_hz != target_hz;
    let output_hrir_length = if requires_resample {
        ((source_hrir_length as f64) * ratio).round().max(1.0) as usize
    } else {
        source_hrir_length
    };
    Ok(SampleRatePlan {
        source_hz,
        target_hz,
        ratio,
        policy,
        requires_resample,
        output_hrir_length,
    })
}

pub fn compute_delay_alignment(
    weights: InterpWeights,
    raw_itd_samples: [f64; 3],
    min_phase_offsets: [f64; 3],
    sample_rate_hz: u32,
) -> Result<DelayAlignmentSpec, HrtfSofaError> {
    validate_sample_rate(sample_rate_hz)?;
    for value in raw_itd_samples.iter().copied() {
        if !value.is_finite() || value < 0.0 {
            return Err(HrtfSofaError::InvalidDelay {
                delay_samples: value,
            });
        }
    }
    for value in min_phase_offsets.iter().copied() {
        if !value.is_finite() || value < 0.0 {
            return Err(HrtfSofaError::InvalidDelay {
                delay_samples: value,
            });
        }
    }
    let interpolated_itd_samples = weights.interpolate_scalar(raw_itd_samples);
    let min_phase_offset_samples = weights.interpolate_scalar(min_phase_offsets);
    let common_delay_samples = min_phase_offsets
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min);
    let residual_delay_samples = (min_phase_offset_samples - common_delay_samples).max(0.0);
    let total_delay = interpolated_itd_samples + residual_delay_samples;
    let integer_shift = total_delay.floor() as usize;
    let fractional_shift = total_delay - (integer_shift as f64);
    Ok(DelayAlignmentSpec {
        raw_itd_samples,
        interpolated_itd_samples,
        min_phase_offset_samples,
        common_delay_samples,
        residual_delay_samples,
        integer_shift,
        fractional_shift,
        sample_rate_hz,
    })
}

pub fn build_binaural_interp_report(
    dataset: &HrtfSofaDataset,
    vertex_ids: [u32; 3],
    target: SphericalDirection,
    min_phase_offsets: [f64; 3],
    target_sample_rate_hz: u32,
    policy: SampleRatePolicy,
) -> Result<BinauralInterpReport, HrtfSofaError> {
    let first_node = dataset
        .node(vertex_ids[0])
        .ok_or(HrtfSofaError::NodeNotFound {
            node_id: vertex_ids[0],
        })?;
    let sample_rate_plan = plan_sample_rate_match(
        dataset.sample_rate_hz,
        target_sample_rate_hz,
        first_node.hrir_length,
        policy,
    )?;
    let (weights, delay_alignment) =
        dataset.evaluate_triangle_interp(vertex_ids, target, min_phase_offsets)?;
    Ok(BinauralInterpReport {
        target,
        weights,
        delay_alignment,
        sample_rate_plan,
    })
}

fn det3(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let cross_x = b[1] * c[2] - b[2] * c[1];
    let cross_y = b[2] * c[0] - b[0] * c[2];
    let cross_z = b[0] * c[1] - b[1] * c[0];
    a[0] * cross_x + a[1] * cross_y + a[2] * cross_z
}

#[cfg(test)]
mod tests;
