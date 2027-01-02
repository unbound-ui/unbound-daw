use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;

const DEG_TO_RAD: f64 = PI / 180.0;
const RAD_TO_DEG: f64 = 180.0 / PI;
const MILLIDEG_SCALE: f64 = 1000.0;
const EXACT_MATCH_DEG: f64 = 1e-6;
const MIN_WEIGHT_EPS: f64 = 1e-12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HrtfInterpError {
    InvalidAngle,
    InvalidDistance,
    InvalidHeadRadius,
    InvalidSampleRate,
    InvalidSoundSpeed,
    InvalidBandCount,
    EmptyGrid,
    DuplicateNode,
    InvalidNodeData,
    InsufficientNodes,
    BandCountMismatch,
    InvalidPolicyConfig,
}

impl fmt::Display for HrtfInterpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidAngle => "方位角或俯仰角必须为有限数值",
            Self::InvalidDistance => "声源距离必须为大于零的有限数值",
            Self::InvalidHeadRadius => "头颅半径必须为大于零的有限数值",
            Self::InvalidSampleRate => "采样率必须为大于零的有限数值",
            Self::InvalidSoundSpeed => "声速必须为大于零的有限数值",
            Self::InvalidBandCount => "频带数量必须大于零",
            Self::EmptyGrid => "球面网格为空，无法执行插值",
            Self::DuplicateNode => "球面网格存在重复的方位角与俯仰角节点",
            Self::InvalidNodeData => "节点幅值或相位数据必须为有限数值且长度一致",
            Self::InsufficientNodes => "可用于球面插值的有效邻居节点数量不足",
            Self::BandCountMismatch => "节点频带数量与球面网格定义不一致",
            Self::InvalidPolicyConfig => "插值或近场衰减配置参数超出有效范围",
        };
        f.write_str(msg)
    }
}

impl Error for HrtfInterpError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SphericalCoord {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, HrtfInterpError> {
        if !azimuth_deg.is_finite() || !elevation_deg.is_finite() {
            return Err(HrtfInterpError::InvalidAngle);
        }
        let mut az = azimuth_deg % 360.0;
        if az >= 180.0 {
            az -= 360.0;
        }
        if az < -180.0 {
            az += 360.0;
        }
        if az == -0.0 {
            az = 0.0;
        }
        let el = elevation_deg.clamp(-90.0, 90.0);
        Ok(Self {
            azimuth_deg: az,
            elevation_deg: if el == -0.0 { 0.0 } else { el },
        })
    }

    pub fn to_unit_vec(self) -> [f64; 3] {
        let az = self.azimuth_deg * DEG_TO_RAD;
        let el = self.elevation_deg * DEG_TO_RAD;
        let cos_el = el.cos();
        [cos_el * az.sin(), cos_el * az.cos(), el.sin()]
    }

    pub fn great_circle_distance_deg(self, other: Self) -> f64 {
        let a = self.to_unit_vec();
        let b = other.to_unit_vec();
        let dot = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0);
        dot.acos() * RAD_TO_DEG
    }

    pub fn grid_key(self) -> (i64, i64) {
        let az_key = (self.azimuth_deg * MILLIDEG_SCALE).round() as i64;
        let el_key = (self.elevation_deg * MILLIDEG_SCALE).round() as i64;
        (el_key, az_key)
    }

    pub fn lateral_sin(self) -> f64 {
        let el = self.elevation_deg * DEG_TO_RAD;
        let az = self.azimuth_deg * DEG_TO_RAD;
        (el.cos() * az.sin()).clamp(-1.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HrtfEarResponse {
    pub magnitude_db: Vec<f64>,
    pub phase_rad: Vec<f64>,
}

impl HrtfEarResponse {
    pub fn new(magnitude_db: Vec<f64>, phase_rad: Vec<f64>) -> Result<Self, HrtfInterpError> {
        if magnitude_db.is_empty() || magnitude_db.len() != phase_rad.len() {
            return Err(HrtfInterpError::InvalidNodeData);
        }
        if magnitude_db.iter().any(|v| !v.is_finite()) || phase_rad.iter().any(|v| !v.is_finite()) {
            return Err(HrtfInterpError::InvalidNodeData);
        }
        Ok(Self {
            magnitude_db,
            phase_rad,
        })
    }

    pub fn band_count(&self) -> usize {
        self.magnitude_db.len()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HrtfNode {
    pub coord: SphericalCoord,
    pub left: HrtfEarResponse,
    pub right: HrtfEarResponse,
}

impl HrtfNode {
    pub fn new(
        coord: SphericalCoord,
        left: HrtfEarResponse,
        right: HrtfEarResponse,
    ) -> Result<Self, HrtfInterpError> {
        if left.band_count() != right.band_count() {
            return Err(HrtfInterpError::BandCountMismatch);
        }
        Ok(Self { coord, left, right })
    }
}

#[derive(Debug, Clone)]
pub struct HrtfGrid {
    band_count: usize,
    nodes: BTreeMap<(i64, i64), HrtfNode>,
    elevation_layers: BTreeSet<i64>,
    azimuth_angles: BTreeSet<i64>,
}

impl HrtfGrid {
    pub fn new(band_count: usize) -> Result<Self, HrtfInterpError> {
        if band_count == 0 {
            return Err(HrtfInterpError::InvalidBandCount);
        }
        Ok(Self {
            band_count,
            nodes: BTreeMap::new(),
            elevation_layers: BTreeSet::new(),
            azimuth_angles: BTreeSet::new(),
        })
    }

    pub fn insert(&mut self, node: HrtfNode) -> Result<(), HrtfInterpError> {
        if node.left.band_count() != self.band_count || node.right.band_count() != self.band_count {
            return Err(HrtfInterpError::BandCountMismatch);
        }
        let key = node.coord.grid_key();
        if self.nodes.contains_key(&key) {
            return Err(HrtfInterpError::DuplicateNode);
        }
        self.elevation_layers.insert(key.0);
        self.azimuth_angles.insert(key.1);
        self.nodes.insert(key, node);
        Ok(())
    }

    pub fn band_count(&self) -> usize {
        self.band_count
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn elevation_layers(&self) -> &BTreeSet<i64> {
        &self.elevation_layers
    }

    pub fn azimuth_angles(&self) -> &BTreeSet<i64> {
        &self.azimuth_angles
    }

    pub fn nearest_neighbors(
        &self,
        target: SphericalCoord,
        count: usize,
    ) -> Result<Vec<((i64, i64), &HrtfNode, f64)>, HrtfInterpError> {
        if self.nodes.is_empty() {
            return Err(HrtfInterpError::EmptyGrid);
        }
        if count == 0 {
            return Err(HrtfInterpError::InsufficientNodes);
        }
        let mut candidates: Vec<((i64, i64), &HrtfNode, f64)> = self
            .nodes
            .iter()
            .map(|(&key, node)| (key, node, target.great_circle_distance_deg(node.coord)))
            .collect();
        candidates.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
        candidates.truncate(count.min(candidates.len()));
        Ok(candidates)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SphericalInterpPolicy {
    InverseDistance { power: f64 },
    CosineExponent { exponent: f64 },
}

impl SphericalInterpPolicy {
    pub fn validate(self) -> Result<(), HrtfInterpError> {
        match self {
            Self::InverseDistance { power } => {
                if !power.is_finite() || power <= 0.0 {
                    return Err(HrtfInterpError::InvalidPolicyConfig);
                }
            }
            Self::CosineExponent { exponent } => {
                if !exponent.is_finite() || exponent <= 0.0 {
                    return Err(HrtfInterpError::InvalidPolicyConfig);
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterpolatedHrtf {
    pub coord: SphericalCoord,
    pub left: HrtfEarResponse,
    pub right: HrtfEarResponse,
    pub weights_used: BTreeMap<(i64, i64), f64>,
    pub exact_hit: bool,
}

fn blend_ear_responses(
    weighted_nodes: &[(&HrtfEarResponse, f64)],
    band_count: usize,
) -> HrtfEarResponse {
    let mut magnitude_db = vec![0.0; band_count];
    let mut cos_sum = vec![0.0; band_count];
    let mut sin_sum = vec![0.0; band_count];

    for &(resp, weight) in weighted_nodes {
        for idx in 0..band_count {
            magnitude_db[idx] += resp.magnitude_db[idx] * weight;
            cos_sum[idx] += resp.phase_rad[idx].cos() * weight;
            sin_sum[idx] += resp.phase_rad[idx].sin() * weight;
        }
    }

    let mut phase_rad = vec![0.0; band_count];
    for idx in 0..band_count {
        phase_rad[idx] = sin_sum[idx].atan2(cos_sum[idx]);
    }

    HrtfEarResponse {
        magnitude_db,
        phase_rad,
    }
}

pub fn interpolate_hrtf(
    grid: &HrtfGrid,
    target: SphericalCoord,
    policy: SphericalInterpPolicy,
    neighbor_count: usize,
) -> Result<InterpolatedHrtf, HrtfInterpError> {
    policy.validate()?;
    let neighbors = grid.nearest_neighbors(target, neighbor_count)?;
    let Some(&(first_key, first_node, first_dist)) = neighbors.first() else {
        return Err(HrtfInterpError::EmptyGrid);
    };

    if first_dist <= EXACT_MATCH_DEG {
        let mut weights_used = BTreeMap::new();
        weights_used.insert(first_key, 1.0);
        return Ok(InterpolatedHrtf {
            coord: target,
            left: first_node.left.clone(),
            right: first_node.right.clone(),
            weights_used,
            exact_hit: true,
        });
    }

    let mut raw_weights: Vec<((i64, i64), &HrtfNode, f64)> = Vec::with_capacity(neighbors.len());
    let mut weight_sum = 0.0;

    for (key, node, dist_deg) in neighbors {
        let w = match policy {
            SphericalInterpPolicy::InverseDistance { power } => {
                1.0 / dist_deg.max(EXACT_MATCH_DEG).powf(power)
            }
            SphericalInterpPolicy::CosineExponent { exponent } => {
                let cos_d = (dist_deg * DEG_TO_RAD).cos().max(0.0);
                cos_d.powf(exponent)
            }
        };
        if w > MIN_WEIGHT_EPS && w.is_finite() {
            raw_weights.push((key, node, w));
            weight_sum += w;
        }
    }

    if raw_weights.is_empty() || weight_sum <= MIN_WEIGHT_EPS {
        return Err(HrtfInterpError::InsufficientNodes);
    }

    let mut weights_used = BTreeMap::new();
    let mut left_list = Vec::with_capacity(raw_weights.len());
    let mut right_list = Vec::with_capacity(raw_weights.len());

    for (key, node, raw_w) in raw_weights {
        let norm_w = raw_w / weight_sum;
        weights_used.insert(key, norm_w);
        left_list.push((&node.left, norm_w));
        right_list.push((&node.right, norm_w));
    }

    let left = blend_ear_responses(&left_list, grid.band_count());
    let right = blend_ear_responses(&right_list, grid.band_count());

    Ok(InterpolatedHrtf {
        coord: target,
        left,
        right,
        weights_used,
        exact_hit: false,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarSide {
    Left,
    Right,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItdModelConfig {
    pub head_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: f64,
}

impl ItdModelConfig {
    pub fn default_adult() -> Self {
        Self {
            head_radius_m: 0.0875,
            speed_of_sound_mps: 343.0,
            sample_rate_hz: 48000.0,
        }
    }

    pub fn validate(&self) -> Result<(), HrtfInterpError> {
        if !self.head_radius_m.is_finite() || self.head_radius_m <= 0.0 {
            return Err(HrtfInterpError::InvalidHeadRadius);
        }
        if !self.speed_of_sound_mps.is_finite() || self.speed_of_sound_mps <= 0.0 {
            return Err(HrtfInterpError::InvalidSoundSpeed);
        }
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(HrtfInterpError::InvalidSampleRate);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItdDelayResult {
    pub itd_seconds: f64,
    pub itd_samples: f64,
    pub left_delay_samples: f64,
    pub right_delay_samples: f64,
    pub left_integer_delay: usize,
    pub left_frac_delay: f64,
    pub right_integer_delay: usize,
    pub right_frac_delay: f64,
    pub leading_ear: EarSide,
}

pub fn compute_woodworth_itd(
    coord: SphericalCoord,
    config: &ItdModelConfig,
) -> Result<ItdDelayResult, HrtfInterpError> {
    config.validate()?;
    let lateral = coord.lateral_sin();
    let theta = lateral.abs().asin();
    let itd_seconds = (config.head_radius_m / config.speed_of_sound_mps) * (theta + theta.sin());
    let itd_samples = itd_seconds * config.sample_rate_hz;

    let (left_delay_samples, right_delay_samples, leading_ear) = if lateral > EXACT_MATCH_DEG {
        (itd_samples, 0.0, EarSide::Right)
    } else if lateral < -EXACT_MATCH_DEG {
        (0.0, itd_samples, EarSide::Left)
    } else {
        (0.0, 0.0, EarSide::Center)
    };

    let left_integer_delay = left_delay_samples.floor() as usize;
    let left_frac_delay = left_delay_samples - left_integer_delay as f64;
    let right_integer_delay = right_delay_samples.floor() as usize;
    let right_frac_delay = right_delay_samples - right_integer_delay as f64;

    Ok(ItdDelayResult {
        itd_seconds,
        itd_samples,
        left_delay_samples,
        right_delay_samples,
        left_integer_delay,
        left_frac_delay,
        right_integer_delay,
        right_frac_delay,
        leading_ear,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearFieldConfig {
    pub reference_distance_m: f64,
    pub min_distance_m: f64,
    pub rolloff_exponent: f64,
    pub ild_boost_max_db: f64,
}

impl NearFieldConfig {
    pub fn default_standard() -> Self {
        Self {
            reference_distance_m: 1.0,
            min_distance_m: 0.12,
            rolloff_exponent: 1.0,
            ild_boost_max_db: 12.0,
        }
    }

    pub fn validate(&self) -> Result<(), HrtfInterpError> {
        if !self.reference_distance_m.is_finite() || self.reference_distance_m <= 0.0 {
            return Err(HrtfInterpError::InvalidDistance);
        }
        if !self.min_distance_m.is_finite()
            || self.min_distance_m <= 0.0
            || self.min_distance_m > self.reference_distance_m
        {
            return Err(HrtfInterpError::InvalidDistance);
        }
        if !self.rolloff_exponent.is_finite() || self.rolloff_exponent < 0.0 {
            return Err(HrtfInterpError::InvalidPolicyConfig);
        }
        if !self.ild_boost_max_db.is_finite() || self.ild_boost_max_db < 0.0 {
            return Err(HrtfInterpError::InvalidPolicyConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearFieldGainResult {
    pub distance_m: f64,
    pub clamped_distance_m: f64,
    pub distance_attenuation_db: f64,
    pub near_field_ild_boost_db: f64,
    pub left_gain_db: f64,
    pub right_gain_db: f64,
    pub left_gain_linear: f64,
    pub right_gain_linear: f64,
    pub is_near_field: bool,
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn compute_near_field_gain(
    coord: SphericalCoord,
    distance_m: f64,
    config: &NearFieldConfig,
) -> Result<NearFieldGainResult, HrtfInterpError> {
    if !distance_m.is_finite() || distance_m <= 0.0 {
        return Err(HrtfInterpError::InvalidDistance);
    }
    config.validate()?;

    let clamped = distance_m.max(config.min_distance_m);
    let ratio = clamped / config.reference_distance_m;
    let distance_attenuation_db = -20.0 * config.rolloff_exponent * ratio.log10();

    let is_near_field = clamped < config.reference_distance_m;
    let lateral = coord.lateral_sin();
    let near_factor = if is_near_field {
        let span = (config.reference_distance_m - config.min_distance_m).max(MIN_WEIGHT_EPS);
        ((config.reference_distance_m - clamped) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let near_field_ild_boost_db = near_factor * lateral.abs() * config.ild_boost_max_db;
    let half_ild = 0.5 * near_field_ild_boost_db;

    let (left_gain_db, right_gain_db) = if lateral > EXACT_MATCH_DEG {
        (
            distance_attenuation_db - half_ild,
            distance_attenuation_db + half_ild,
        )
    } else if lateral < -EXACT_MATCH_DEG {
        (
            distance_attenuation_db + half_ild,
            distance_attenuation_db - half_ild,
        )
    } else {
        (distance_attenuation_db, distance_attenuation_db)
    };

    Ok(NearFieldGainResult {
        distance_m,
        clamped_distance_m: clamped,
        distance_attenuation_db,
        near_field_ild_boost_db,
        left_gain_db,
        right_gain_db,
        left_gain_linear: db_to_linear(left_gain_db),
        right_gain_linear: db_to_linear(right_gain_db),
        is_near_field,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralEvalResult {
    pub hrtf: InterpolatedHrtf,
    pub itd: ItdDelayResult,
    pub near_field: NearFieldGainResult,
    pub combined_left_db: Vec<f64>,
    pub combined_right_db: Vec<f64>,
}

pub fn evaluate_binaural_source(
    grid: &HrtfGrid,
    coord: SphericalCoord,
    distance_m: f64,
    interp_policy: SphericalInterpPolicy,
    neighbor_count: usize,
    itd_config: &ItdModelConfig,
    near_field_config: &NearFieldConfig,
) -> Result<BinauralEvalResult, HrtfInterpError> {
    let hrtf = interpolate_hrtf(grid, coord, interp_policy, neighbor_count)?;
    let itd = compute_woodworth_itd(coord, itd_config)?;
    let near_field = compute_near_field_gain(coord, distance_m, near_field_config)?;

    let combined_left_db = hrtf
        .left
        .magnitude_db
        .iter()
        .map(|&m| m + near_field.left_gain_db)
        .collect();
    let combined_right_db = hrtf
        .right
        .magnitude_db
        .iter()
        .map(|&m| m + near_field.right_gain_db)
        .collect();

    Ok(BinauralEvalResult {
        hrtf,
        itd,
        near_field,
        combined_left_db,
        combined_right_db,
    })
}

#[cfg(test)]
mod tests;
