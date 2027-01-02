use std::collections::{BTreeMap, BTreeSet};

const MAX_GRID_POINTS: usize = 4096;
const MIN_ELEVATION_DEG: f64 = -90.0;
const MAX_ELEVATION_DEG: f64 = 90.0;
const FULL_CIRCLE_DEG: f64 = 360.0;
const HALF_CIRCLE_DEG: f64 = 180.0;
const BAND_QUANTIZATION_SCALE: f64 = 1000.0;
const MIN_TRIANGLE_DET: f64 = 1e-9;
const INSIDE_EPS: f64 = 1e-7;
const EXACT_MATCH_DEG: f64 = 1e-6;
const DENORMAL_THRESHOLD: f64 = 1e-20;
const DEFAULT_WEIGHT_TOLERANCE: f64 = 1e-6;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const MAX_BARYCENTRIC_CANDIDATES: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SofaInterpError {
    NonFiniteCoordinate {
        field: &'static str,
    },
    ElevationOutOfRange {
        value_millideg: i64,
    },
    InvalidRadius,
    InvalidSampleRate,
    InvalidIrLength,
    DuplicateMeasurementId {
        id: u32,
    },
    EmptyMeasurementGrid,
    GridCapacityExceeded {
        max_points: usize,
    },
    InsufficientNeighbors {
        required: usize,
        actual: usize,
    },
    CollapsedTriangle,
    PointOutsideTriangle,
    WeightSumMismatch,
    MeasurementNotFound {
        id: u32,
    },
    IrBankLengthMismatch {
        id: u32,
        expected: usize,
        actual: usize,
    },
}

impl SofaInterpError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteCoordinate { .. } => "球面坐标或权重包含非法数值（NaN 或无穷大）",
            Self::ElevationOutOfRange { .. } => "仰角超出合法范围（-90 度至 90 度）",
            Self::InvalidRadius => "测量半径必须为有限正数",
            Self::InvalidSampleRate => "采样率必须为有限正数",
            Self::InvalidIrLength => "脉冲响应长度必须大于零",
            Self::DuplicateMeasurementId { .. } => "SOFA 测量点编号重复",
            Self::EmptyMeasurementGrid => "SOFA 测量网格为空，无法执行插值",
            Self::GridCapacityExceeded { .. } => "SOFA 测量点数量超出允许上限",
            Self::InsufficientNeighbors { .. } => "可用近邻测量点数量不足以完成插值",
            Self::CollapsedTriangle => "球面三角形退化，无法求解重心插值权重",
            Self::PointOutsideTriangle => "目标方向位于候选球面三角形外部",
            Self::WeightSumMismatch => "插值权重归一化校验失败",
            Self::MeasurementNotFound { .. } => "未找到指定编号的 SOFA 测量点",
            Self::IrBankLengthMismatch { .. } => "脉冲响应长度与网格元数据不一致",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitVec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl UnitVec3 {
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

    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }
}

fn clean_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        clean_zero(value)
    }
}

pub fn normalize_azimuth_deg(azimuth_deg: f64) -> Result<f64, SofaInterpError> {
    if !azimuth_deg.is_finite() {
        return Err(SofaInterpError::NonFiniteCoordinate {
            field: "azimuth_deg",
        });
    }
    let wrapped = azimuth_deg.rem_euclid(FULL_CIRCLE_DEG);
    let clamped = if wrapped >= FULL_CIRCLE_DEG {
        0.0
    } else {
        wrapped
    };
    Ok(clean_zero(clamped))
}

pub fn shortest_azimuth_delta_deg(from_deg: f64, to_deg: f64) -> Result<f64, SofaInterpError> {
    let from = normalize_azimuth_deg(from_deg)?;
    let to = normalize_azimuth_deg(to_deg)?;
    let mut delta = to - from;
    if delta > HALF_CIRCLE_DEG {
        delta -= FULL_CIRCLE_DEG;
    } else if delta < -HALF_CIRCLE_DEG {
        delta += FULL_CIRCLE_DEG;
    }
    Ok(clean_zero(delta))
}

fn quantize_elevation_millideg(elevation_deg: f64) -> i64 {
    (elevation_deg * BAND_QUANTIZATION_SCALE).round() as i64
}

fn fnv1a_feed_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_feed_f64(hash: &mut u64, value: f64) {
    let normalized = clean_zero(value);
    fnv1a_feed_bytes(hash, &normalized.to_le_bytes());
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalCoord {
    azimuth_deg: f64,
    elevation_deg: f64,
    radius_m: f64,
}

impl SphericalCoord {
    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        radius_m: f64,
    ) -> Result<Self, SofaInterpError> {
        let norm_az = normalize_azimuth_deg(azimuth_deg)?;
        if !elevation_deg.is_finite() {
            return Err(SofaInterpError::NonFiniteCoordinate {
                field: "elevation_deg",
            });
        }
        if !(MIN_ELEVATION_DEG..=MAX_ELEVATION_DEG).contains(&elevation_deg) {
            return Err(SofaInterpError::ElevationOutOfRange {
                value_millideg: quantize_elevation_millideg(elevation_deg),
            });
        }
        if !radius_m.is_finite() || radius_m <= 0.0 {
            return Err(SofaInterpError::InvalidRadius);
        }
        Ok(Self {
            azimuth_deg: norm_az,
            elevation_deg: clean_zero(elevation_deg),
            radius_m: clean_zero(radius_m),
        })
    }

    pub fn azimuth_deg(&self) -> f64 {
        self.azimuth_deg
    }

    pub fn elevation_deg(&self) -> f64 {
        self.elevation_deg
    }

    pub fn radius_m(&self) -> f64 {
        self.radius_m
    }

    pub fn to_unit_cartesian(&self) -> UnitVec3 {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        UnitVec3 {
            x: clean_zero(cos_el * az.cos()),
            y: clean_zero(cos_el * az.sin()),
            z: clean_zero(el.sin()),
        }
    }

    pub fn angular_distance_deg(&self, other: &Self) -> f64 {
        let a = self.to_unit_cartesian();
        let b = other.to_unit_cartesian();
        let cosine = a.dot(b).clamp(-1.0, 1.0);
        clean_zero(cosine.acos().to_degrees())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SofaGridMetadata {
    convention_name: String,
    sample_rate_hz: f64,
    ir_length: usize,
    radius_m: f64,
}

impl SofaGridMetadata {
    pub fn new(
        convention_name: String,
        sample_rate_hz: f64,
        ir_length: usize,
        radius_m: f64,
    ) -> Result<Self, SofaInterpError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(SofaInterpError::InvalidSampleRate);
        }
        if ir_length == 0 {
            return Err(SofaInterpError::InvalidIrLength);
        }
        if !radius_m.is_finite() || radius_m <= 0.0 {
            return Err(SofaInterpError::InvalidRadius);
        }
        Ok(Self {
            convention_name,
            sample_rate_hz: clean_zero(sample_rate_hz),
            ir_length,
            radius_m: clean_zero(radius_m),
        })
    }

    pub fn convention_name(&self) -> &str {
        &self.convention_name
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn ir_length(&self) -> usize {
        self.ir_length
    }

    pub fn radius_m(&self) -> f64 {
        self.radius_m
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SofaMeasurementPoint {
    pub id: u32,
    pub position: SphericalCoord,
    pub unit_vec: UnitVec3,
    pub itd_samples: f64,
}

impl SofaMeasurementPoint {
    pub fn new(
        id: u32,
        position: SphericalCoord,
        itd_samples: f64,
    ) -> Result<Self, SofaInterpError> {
        if !itd_samples.is_finite() {
            return Err(SofaInterpError::NonFiniteCoordinate {
                field: "itd_samples",
            });
        }
        Ok(Self {
            id,
            position,
            unit_vec: position.to_unit_cartesian(),
            itd_samples: clean_zero(itd_samples),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterpMode {
    NearestNeighbor,
    AzimuthRingLinear,
    BarycentricTriangle,
    InverseDistanceWeighted,
}

impl InterpMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NearestNeighbor => "最近邻测量点",
            Self::AzimuthRingLinear => "同仰角方位角线性插值",
            Self::BarycentricTriangle => "球面三角形重心插值",
            Self::InverseDistanceWeighted => "反距离加权插值",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::NearestNeighbor => 1,
            Self::AzimuthRingLinear => 2,
            Self::BarycentricTriangle => 3,
            Self::InverseDistanceWeighted => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InterpWeight {
    pub measurement_id: u32,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterpResult {
    pub query: SphericalCoord,
    pub mode: InterpMode,
    pub weights: Vec<InterpWeight>,
    pub estimated_itd_samples: f64,
    pub max_neighbor_angle_deg: f64,
}

impl InterpResult {
    pub fn validate_weights(&self, tolerance: f64) -> Result<(), SofaInterpError> {
        if self.weights.is_empty() {
            return Err(SofaInterpError::WeightSumMismatch);
        }
        if !tolerance.is_finite() || tolerance <= 0.0 {
            return Err(SofaInterpError::NonFiniteCoordinate { field: "tolerance" });
        }
        let mut sum = 0.0;
        for entry in &self.weights {
            if !entry.weight.is_finite() || entry.weight < -tolerance {
                return Err(SofaInterpError::WeightSumMismatch);
            }
            sum += entry.weight;
        }
        if (sum - 1.0).abs() > tolerance {
            return Err(SofaInterpError::WeightSumMismatch);
        }
        Ok(())
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_feed_bytes(&mut hash, &[self.mode.code()]);
        fnv1a_feed_f64(&mut hash, self.query.azimuth_deg());
        fnv1a_feed_f64(&mut hash, self.query.elevation_deg());
        fnv1a_feed_bytes(&mut hash, &(self.weights.len() as u64).to_le_bytes());
        for entry in &self.weights {
            fnv1a_feed_bytes(&mut hash, &entry.measurement_id.to_le_bytes());
            fnv1a_feed_f64(&mut hash, entry.weight);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SofaGridSummary {
    pub convention_name: String,
    pub point_count: usize,
    pub elevation_band_count: usize,
    pub min_elevation_deg: f64,
    pub max_elevation_deg: f64,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SofaHrtfGrid {
    metadata: SofaGridMetadata,
    points: BTreeMap<u32, SofaMeasurementPoint>,
    elevation_bands: BTreeMap<i64, BTreeSet<u32>>,
}

impl SofaHrtfGrid {
    pub fn new(metadata: SofaGridMetadata) -> Self {
        Self {
            metadata,
            points: BTreeMap::new(),
            elevation_bands: BTreeMap::new(),
        }
    }

    pub fn metadata(&self) -> &SofaGridMetadata {
        &self.metadata
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn elevation_band_count(&self) -> usize {
        self.elevation_bands.len()
    }

    pub fn insert_point(&mut self, point: SofaMeasurementPoint) -> Result<(), SofaInterpError> {
        if self.points.len() >= MAX_GRID_POINTS {
            return Err(SofaInterpError::GridCapacityExceeded {
                max_points: MAX_GRID_POINTS,
            });
        }
        if self.points.contains_key(&point.id) {
            return Err(SofaInterpError::DuplicateMeasurementId { id: point.id });
        }
        let band_key = quantize_elevation_millideg(point.position.elevation_deg());
        self.elevation_bands
            .entry(band_key)
            .or_default()
            .insert(point.id);
        self.points.insert(point.id, point);
        Ok(())
    }

    pub fn get_point(&self, id: u32) -> Option<&SofaMeasurementPoint> {
        self.points.get(&id)
    }

    pub fn points_in_band(&self, elevation_deg: f64) -> Option<&BTreeSet<u32>> {
        let key = quantize_elevation_millideg(elevation_deg);
        self.elevation_bands.get(&key)
    }

    pub fn nearest_k_neighbors(
        &self,
        query: SphericalCoord,
        k: usize,
    ) -> Result<Vec<(u32, f64)>, SofaInterpError> {
        if self.points.is_empty() {
            return Err(SofaInterpError::EmptyMeasurementGrid);
        }
        let mut ranked: Vec<(u32, f64)> = self
            .points
            .values()
            .map(|pt| (pt.id, query.angular_distance_deg(&pt.position)))
            .collect();
        ranked.sort_by(|left, right| {
            left.1
                .total_cmp(&right.1)
                .then_with(|| left.0.cmp(&right.0))
        });
        if k < ranked.len() {
            ranked.truncate(k);
        }
        Ok(ranked)
    }

    pub fn summary(&self) -> Result<SofaGridSummary, SofaInterpError> {
        if self.points.is_empty() {
            return Err(SofaInterpError::EmptyMeasurementGrid);
        }
        let mut min_el = MAX_ELEVATION_DEG;
        let mut max_el = MIN_ELEVATION_DEG;
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_feed_bytes(&mut hash, self.metadata.convention_name.as_bytes());
        fnv1a_feed_f64(&mut hash, self.metadata.sample_rate_hz);
        fnv1a_feed_bytes(&mut hash, &(self.metadata.ir_length as u64).to_le_bytes());
        for point in self.points.values() {
            let el = point.position.elevation_deg();
            if el < min_el {
                min_el = el;
            }
            if el > max_el {
                max_el = el;
            }
            fnv1a_feed_bytes(&mut hash, &point.id.to_le_bytes());
            fnv1a_feed_f64(&mut hash, point.position.azimuth_deg());
            fnv1a_feed_f64(&mut hash, el);
            fnv1a_feed_f64(&mut hash, point.itd_samples);
        }
        Ok(SofaGridSummary {
            convention_name: self.metadata.convention_name.clone(),
            point_count: self.points.len(),
            elevation_band_count: self.elevation_bands.len(),
            min_elevation_deg: clean_zero(min_el),
            max_elevation_deg: clean_zero(max_el),
            fingerprint_fnv1a64: hash,
        })
    }

    pub fn resolve_nearest(&self, query: SphericalCoord) -> Result<InterpResult, SofaInterpError> {
        let ranked = self.nearest_k_neighbors(query, 1)?;
        let (nearest_id, angle_deg) = ranked[0];
        let point = self
            .get_point(nearest_id)
            .ok_or(SofaInterpError::MeasurementNotFound { id: nearest_id })?;
        Ok(InterpResult {
            query,
            mode: InterpMode::NearestNeighbor,
            weights: vec![InterpWeight {
                measurement_id: nearest_id,
                weight: 1.0,
            }],
            estimated_itd_samples: clean_zero(point.itd_samples),
            max_neighbor_angle_deg: clean_zero(angle_deg),
        })
    }

    pub fn resolve_azimuth_ring(
        &self,
        query: SphericalCoord,
    ) -> Result<InterpResult, SofaInterpError> {
        if self.points.is_empty() {
            return Err(SofaInterpError::EmptyMeasurementGrid);
        }
        let target_band_key = self
            .elevation_bands
            .keys()
            .copied()
            .min_by(|left, right| {
                let target = quantize_elevation_millideg(query.elevation_deg());
                let dl = left.abs_diff(target);
                let dr = right.abs_diff(target);
                dl.cmp(&dr).then_with(|| left.cmp(right))
            })
            .ok_or(SofaInterpError::EmptyMeasurementGrid)?;
        let band_ids = self
            .elevation_bands
            .get(&target_band_key)
            .ok_or(SofaInterpError::EmptyMeasurementGrid)?;
        if band_ids.is_empty() {
            return Err(SofaInterpError::EmptyMeasurementGrid);
        }
        let mut ring: Vec<(f64, u32)> = Vec::with_capacity(band_ids.len());
        for id in band_ids {
            if let Some(point) = self.get_point(*id) {
                ring.push((point.position.azimuth_deg(), *id));
            }
        }
        ring.sort_by(|left, right| {
            left.0
                .total_cmp(&right.0)
                .then_with(|| left.1.cmp(&right.1))
        });
        if ring.len() == 1 {
            let single_id = ring[0].1;
            let point = self
                .get_point(single_id)
                .ok_or(SofaInterpError::MeasurementNotFound { id: single_id })?;
            return Ok(InterpResult {
                query,
                mode: InterpMode::NearestNeighbor,
                weights: vec![InterpWeight {
                    measurement_id: single_id,
                    weight: 1.0,
                }],
                estimated_itd_samples: clean_zero(point.itd_samples),
                max_neighbor_angle_deg: query.angular_distance_deg(&point.position),
            });
        }
        let q_az = query.azimuth_deg();
        let mut low_idx = ring.len() - 1;
        let mut high_idx = 0;
        for idx in 0..ring.len() {
            let next_idx = (idx + 1) % ring.len();
            let az_a = ring[idx].0;
            let az_b = if next_idx == 0 {
                ring[0].0 + FULL_CIRCLE_DEG
            } else {
                ring[next_idx].0
            };
            let q_shifted = if next_idx == 0 && q_az < ring[0].0 {
                q_az + FULL_CIRCLE_DEG
            } else {
                q_az
            };
            if q_shifted >= az_a && q_shifted <= az_b {
                low_idx = idx;
                high_idx = next_idx;
                break;
            }
        }
        let (az_low, id_low) = ring[low_idx];
        let (az_high, id_high) = ring[high_idx];
        let span = if high_idx == 0 && az_high <= az_low {
            (az_high + FULL_CIRCLE_DEG) - az_low
        } else {
            az_high - az_low
        };
        if span.abs() <= EXACT_MATCH_DEG {
            let point = self
                .get_point(id_low)
                .ok_or(SofaInterpError::MeasurementNotFound { id: id_low })?;
            return Ok(InterpResult {
                query,
                mode: InterpMode::NearestNeighbor,
                weights: vec![InterpWeight {
                    measurement_id: id_low,
                    weight: 1.0,
                }],
                estimated_itd_samples: clean_zero(point.itd_samples),
                max_neighbor_angle_deg: query.angular_distance_deg(&point.position),
            });
        }
        let offset = if high_idx == 0 && q_az < az_low {
            (q_az + FULL_CIRCLE_DEG) - az_low
        } else {
            q_az - az_low
        };
        let t = (offset / span).clamp(0.0, 1.0);
        let w_low = clean_zero(1.0 - t);
        let w_high = clean_zero(t);
        let p_low = self
            .get_point(id_low)
            .ok_or(SofaInterpError::MeasurementNotFound { id: id_low })?;
        let p_high = self
            .get_point(id_high)
            .ok_or(SofaInterpError::MeasurementNotFound { id: id_high })?;
        let mut weights = vec![
            InterpWeight {
                measurement_id: id_low,
                weight: w_low,
            },
            InterpWeight {
                measurement_id: id_high,
                weight: w_high,
            },
        ];
        weights.sort_by_key(|entry| entry.measurement_id);
        let max_angle = query
            .angular_distance_deg(&p_low.position)
            .max(query.angular_distance_deg(&p_high.position));
        let estimated_itd = clean_zero(w_low * p_low.itd_samples + w_high * p_high.itd_samples);
        Ok(InterpResult {
            query,
            mode: InterpMode::AzimuthRingLinear,
            weights,
            estimated_itd_samples: estimated_itd,
            max_neighbor_angle_deg: clean_zero(max_angle),
        })
    }

    pub fn resolve_barycentric(
        &self,
        query: SphericalCoord,
    ) -> Result<InterpResult, SofaInterpError> {
        if self.points.is_empty() {
            return Err(SofaInterpError::EmptyMeasurementGrid);
        }
        let candidates = self.nearest_k_neighbors(query, MAX_BARYCENTRIC_CANDIDATES)?;
        if candidates[0].1 <= EXACT_MATCH_DEG {
            return self.resolve_nearest(query);
        }
        if candidates.len() < 3 {
            return self.resolve_idw_from_ranked(query, &candidates);
        }
        let query_vec = query.to_unit_cartesian();
        let mut best_choice: Option<(f64, [u32; 3], [f64; 3])> = None;
        for i in 0..candidates.len() {
            for j in (i + 1)..candidates.len() {
                for k in (j + 1)..candidates.len() {
                    let id_a = candidates[i].0;
                    let id_b = candidates[j].0;
                    let id_c = candidates[k].0;
                    let p_a = match self.get_point(id_a) {
                        Some(p) => p,
                        None => continue,
                    };
                    let p_b = match self.get_point(id_b) {
                        Some(p) => p,
                        None => continue,
                    };
                    let p_c = match self.get_point(id_c) {
                        Some(p) => p,
                        None => continue,
                    };
                    let bary = match compute_spherical_barycentric(
                        query_vec,
                        p_a.unit_vec,
                        p_b.unit_vec,
                        p_c.unit_vec,
                    ) {
                        Ok(w) => w,
                        Err(_) => continue,
                    };
                    let max_angle = candidates[i].1.max(candidates[j].1).max(candidates[k].1);
                    let replace = match best_choice {
                        None => true,
                        Some((best_max_angle, _, _)) => max_angle < best_max_angle,
                    };
                    if replace {
                        best_choice = Some((max_angle, [id_a, id_b, id_c], bary));
                    }
                }
            }
        }
        if let Some((max_angle, ids, raw_weights)) = best_choice {
            let mut combined: BTreeMap<u32, f64> = BTreeMap::new();
            for idx in 0..3 {
                let w = if raw_weights[idx].abs() < INSIDE_EPS {
                    0.0
                } else {
                    raw_weights[idx].max(0.0)
                };
                *combined.entry(ids[idx]).or_insert(0.0) += w;
            }
            let sum: f64 = combined.values().sum();
            if sum > MIN_TRIANGLE_DET {
                let mut weights: Vec<InterpWeight> = Vec::with_capacity(combined.len());
                let mut estimated_itd = 0.0;
                for (id, raw_w) in combined {
                    let norm_w = clean_zero(raw_w / sum);
                    if let Some(pt) = self.get_point(id) {
                        estimated_itd += norm_w * pt.itd_samples;
                    }
                    weights.push(InterpWeight {
                        measurement_id: id,
                        weight: norm_w,
                    });
                }
                let result = InterpResult {
                    query,
                    mode: InterpMode::BarycentricTriangle,
                    weights,
                    estimated_itd_samples: clean_zero(estimated_itd),
                    max_neighbor_angle_deg: clean_zero(max_angle),
                };
                result.validate_weights(DEFAULT_WEIGHT_TOLERANCE)?;
                return Ok(result);
            }
        }
        let fallback_count = candidates.len().min(3);
        self.resolve_idw_from_ranked(query, &candidates[..fallback_count])
    }

    fn resolve_idw_from_ranked(
        &self,
        query: SphericalCoord,
        ranked: &[(u32, f64)],
    ) -> Result<InterpResult, SofaInterpError> {
        if ranked.is_empty() {
            return Err(SofaInterpError::InsufficientNeighbors {
                required: 1,
                actual: 0,
            });
        }
        if ranked[0].1 <= EXACT_MATCH_DEG || ranked.len() == 1 {
            return self.resolve_nearest(query);
        }
        let mut inv_weights: Vec<(u32, f64)> = Vec::with_capacity(ranked.len());
        let mut inv_sum = 0.0;
        let mut max_angle = 0.0_f64;
        for (id, angle) in ranked {
            let safe_angle = angle.max(EXACT_MATCH_DEG);
            let w = 1.0 / (safe_angle * safe_angle);
            inv_weights.push((*id, w));
            inv_sum += w;
            if *angle > max_angle {
                max_angle = *angle;
            }
        }
        if inv_sum <= 0.0 || !inv_sum.is_finite() {
            return Err(SofaInterpError::WeightSumMismatch);
        }
        let mut weights: Vec<InterpWeight> = Vec::with_capacity(inv_weights.len());
        let mut estimated_itd = 0.0;
        for (id, w) in inv_weights {
            let norm_w = clean_zero(w / inv_sum);
            let point = self
                .get_point(id)
                .ok_or(SofaInterpError::MeasurementNotFound { id })?;
            estimated_itd += norm_w * point.itd_samples;
            weights.push(InterpWeight {
                measurement_id: id,
                weight: norm_w,
            });
        }
        weights.sort_by_key(|entry| entry.measurement_id);
        Ok(InterpResult {
            query,
            mode: InterpMode::InverseDistanceWeighted,
            weights,
            estimated_itd_samples: clean_zero(estimated_itd),
            max_neighbor_angle_deg: clean_zero(max_angle),
        })
    }

    pub fn interpolate_ir(
        &self,
        result: &InterpResult,
        ir_bank: &BTreeMap<u32, Vec<f64>>,
    ) -> Result<Vec<f64>, SofaInterpError> {
        result.validate_weights(DEFAULT_WEIGHT_TOLERANCE)?;
        let expected_len = self.metadata.ir_length;
        let mut output = vec![0.0_f64; expected_len];
        for entry in &result.weights {
            let ir =
                ir_bank
                    .get(&entry.measurement_id)
                    .ok_or(SofaInterpError::MeasurementNotFound {
                        id: entry.measurement_id,
                    })?;
            if ir.len() != expected_len {
                return Err(SofaInterpError::IrBankLengthMismatch {
                    id: entry.measurement_id,
                    expected: expected_len,
                    actual: ir.len(),
                });
            }
            for (dst, src) in output.iter_mut().zip(ir.iter()) {
                *dst += entry.weight * flush_denormal(*src);
            }
        }
        for sample in &mut output {
            *sample = flush_denormal(*sample);
        }
        Ok(output)
    }
}

pub fn compute_spherical_barycentric(
    query: UnitVec3,
    a: UnitVec3,
    b: UnitVec3,
    c: UnitVec3,
) -> Result<[f64; 3], SofaInterpError> {
    let det_total = a.dot(b.cross(c));
    if !det_total.is_finite() || det_total.abs() < MIN_TRIANGLE_DET {
        return Err(SofaInterpError::CollapsedTriangle);
    }
    let w_a = query.dot(b.cross(c)) / det_total;
    let w_b = a.dot(query.cross(c)) / det_total;
    let w_c = a.dot(b.cross(query)) / det_total;
    if !w_a.is_finite() || !w_b.is_finite() || !w_c.is_finite() {
        return Err(SofaInterpError::NonFiniteCoordinate {
            field: "barycentric_weight",
        });
    }
    if w_a < -INSIDE_EPS || w_b < -INSIDE_EPS || w_c < -INSIDE_EPS {
        return Err(SofaInterpError::PointOutsideTriangle);
    }
    let clamped_a = w_a.max(0.0);
    let clamped_b = w_b.max(0.0);
    let clamped_c = w_c.max(0.0);
    let sum = clamped_a + clamped_b + clamped_c;
    if sum <= MIN_TRIANGLE_DET {
        return Err(SofaInterpError::CollapsedTriangle);
    }
    Ok([
        clean_zero(clamped_a / sum),
        clean_zero(clamped_b / sum),
        clean_zero(clamped_c / sum),
    ])
}

#[cfg(test)]
mod tests;
