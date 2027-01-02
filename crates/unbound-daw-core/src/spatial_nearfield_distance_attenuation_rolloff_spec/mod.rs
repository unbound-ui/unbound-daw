use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_ALLOWED_RADIUS_M: f64 = 0.01;
const MAX_ALLOWED_RADIUS_M: f64 = 1000.0;
const MAX_ALLOWED_DISTANCE_M: f64 = 100000.0;
const MAX_ROLLOFF_FACTOR: f64 = 16.0;
const MIN_CEILING_DB: f64 = -60.0;
const MAX_CEILING_DB: f64 = 24.0;
const MAX_SOFT_KNEE_DB: f64 = 24.0;
const SILENCE_FLOOR_DB: f64 = -144.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RolloffCurveModel {
    InverseDistance,
    InverseDistanceClamped,
    Exponential,
    Linear,
}

impl RolloffCurveModel {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::InverseDistance => "反比距离衰减",
            Self::InverseDistanceClamped => "钳制反比距离衰减",
            Self::Exponential => "指数滚降衰减",
            Self::Linear => "线性距离衰减",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NearfieldClampMode {
    HardCeiling,
    SoftKneeCeiling,
    UnityAtReference,
}

impl NearfieldClampMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::HardCeiling => "硬上限增益钳制",
            Self::SoftKneeCeiling => "软拐点渐近增益钳制",
            Self::UnityAtReference => "参考半径归一化零分贝钳制",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearfieldRolloffConfig {
    pub curve_model: RolloffCurveModel,
    pub clamp_mode: NearfieldClampMode,
    pub min_reference_radius_m: f64,
    pub max_distance_m: f64,
    pub rolloff_factor: f64,
    pub max_gain_db: f64,
    pub soft_knee_db: f64,
    pub nearfield_blend_radius_m: f64,
    pub floor_gain_linear: f64,
}

impl Default for NearfieldRolloffConfig {
    fn default() -> Self {
        Self {
            curve_model: RolloffCurveModel::InverseDistanceClamped,
            clamp_mode: NearfieldClampMode::SoftKneeCeiling,
            min_reference_radius_m: 1.0,
            max_distance_m: 100.0,
            rolloff_factor: 1.0,
            max_gain_db: 6.0,
            soft_knee_db: 3.0,
            nearfield_blend_radius_m: 0.5,
            floor_gain_linear: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum NearfieldRolloffError {
    NonFiniteParameter { field: &'static str },
    InvalidReferenceRadius { value: f64 },
    InvalidDistanceBounds { min_radius: f64, max_distance: f64 },
    InvalidRolloffFactor { value: f64 },
    InvalidMaxGainDb { value: f64 },
    InvalidSoftKneeDb { value: f64 },
    InvalidNearfieldBlendRadius { value: f64 },
    InvalidFloorGain { value: f64 },
    NegativeDistance { value: f64 },
    EmptySampleDistances,
    DuplicateSampleDistance { distance_mm: u64 },
    SourceNotFound { source_id: u32 },
}

impl NearfieldRolloffError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteParameter { .. } => "近场衰减参数包含非法数值（NaN 或无穷大）",
            Self::InvalidReferenceRadius { .. } => {
                "最小参考半径超出有效范围（0.01 米至 1000.0 米）"
            }
            Self::InvalidDistanceBounds { .. } => {
                "最大衰减距离必须大于最小参考半径且不超过 100000.0 米"
            }
            Self::InvalidRolloffFactor { .. } => "滚降系数必须在 0.0 至 16.0 之间",
            Self::InvalidMaxGainDb { .. } => "最大增益钳制上限必须在 -60.0 dB 至 24.0 dB 之间",
            Self::InvalidSoftKneeDb { .. } => "软拐点宽度必须在 0.0 dB 至 24.0 dB 之间",
            Self::InvalidNearfieldBlendRadius { .. } => {
                "近场过渡半径必须为非负数且不超过最小参考半径"
            }
            Self::InvalidFloorGain { .. } => "远场最小增益底限必须在 0.0 至 1.0 之间",
            Self::NegativeDistance { .. } => "声源到监听点的距离不能为负数",
            Self::EmptySampleDistances => "衰减曲线审计的采样距离列表不能为空",
            Self::DuplicateSampleDistance { .. } => "衰减曲线审计包含重复的量化采样距离",
            Self::SourceNotFound { .. } => "未找到指定编号的空间声源衰减配置",
        }
    }
}

impl fmt::Display for NearfieldRolloffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl std::error::Error for NearfieldRolloffError {}

impl NearfieldRolloffConfig {
    pub fn validate(&self) -> Result<(), NearfieldRolloffError> {
        check_finite("min_reference_radius_m", self.min_reference_radius_m)?;
        check_finite("max_distance_m", self.max_distance_m)?;
        check_finite("rolloff_factor", self.rolloff_factor)?;
        check_finite("max_gain_db", self.max_gain_db)?;
        check_finite("soft_knee_db", self.soft_knee_db)?;
        check_finite("nearfield_blend_radius_m", self.nearfield_blend_radius_m)?;
        check_finite("floor_gain_linear", self.floor_gain_linear)?;

        if self.min_reference_radius_m < MIN_ALLOWED_RADIUS_M
            || self.min_reference_radius_m > MAX_ALLOWED_RADIUS_M
        {
            return Err(NearfieldRolloffError::InvalidReferenceRadius {
                value: self.min_reference_radius_m,
            });
        }
        if self.max_distance_m <= self.min_reference_radius_m
            || self.max_distance_m > MAX_ALLOWED_DISTANCE_M
        {
            return Err(NearfieldRolloffError::InvalidDistanceBounds {
                min_radius: self.min_reference_radius_m,
                max_distance: self.max_distance_m,
            });
        }
        if self.rolloff_factor < 0.0 || self.rolloff_factor > MAX_ROLLOFF_FACTOR {
            return Err(NearfieldRolloffError::InvalidRolloffFactor {
                value: self.rolloff_factor,
            });
        }
        if self.max_gain_db < MIN_CEILING_DB || self.max_gain_db > MAX_CEILING_DB {
            return Err(NearfieldRolloffError::InvalidMaxGainDb {
                value: self.max_gain_db,
            });
        }
        if self.soft_knee_db < 0.0 || self.soft_knee_db > MAX_SOFT_KNEE_DB {
            return Err(NearfieldRolloffError::InvalidSoftKneeDb {
                value: self.soft_knee_db,
            });
        }
        if self.nearfield_blend_radius_m < 0.0
            || self.nearfield_blend_radius_m > self.min_reference_radius_m
        {
            return Err(NearfieldRolloffError::InvalidNearfieldBlendRadius {
                value: self.nearfield_blend_radius_m,
            });
        }
        if self.floor_gain_linear < 0.0 || self.floor_gain_linear > 1.0 {
            return Err(NearfieldRolloffError::InvalidFloorGain {
                value: self.floor_gain_linear,
            });
        }
        Ok(())
    }

    pub fn max_gain_linear(&self) -> Result<f64, NearfieldRolloffError> {
        self.validate()?;
        let ceiling_db = match self.clamp_mode {
            NearfieldClampMode::UnityAtReference => self.max_gain_db.min(0.0),
            NearfieldClampMode::HardCeiling | NearfieldClampMode::SoftKneeCeiling => {
                self.max_gain_db
            }
        };
        db_to_linear(ceiling_db)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttenuationSample {
    pub distance_m: f64,
    pub effective_distance_m: f64,
    pub raw_gain_linear: f64,
    pub clamped_gain_linear: f64,
    pub gain_db: f64,
    pub was_nearfield_clamped: bool,
    pub was_ceiling_clamped: bool,
    pub was_floor_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RolloffCurveAudit {
    pub samples: BTreeMap<u64, AttenuationSample>,
    pub is_monotonically_non_increasing: bool,
    pub peak_gain_linear: f64,
    pub min_gain_linear: f64,
    pub ceiling_clamp_count: usize,
    pub nearfield_clamp_count: usize,
    pub floor_clamp_count: usize,
}

impl RolloffCurveAudit {
    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        for (distance_mm, sample) in &self.samples {
            hash = fnv1a_update(hash, &distance_mm.to_le_bytes());
            hash = fnv1a_update(hash, &sample.clamped_gain_linear.to_bits().to_le_bytes());
            hash = fnv1a_update(hash, &[u8::from(sample.was_nearfield_clamped)]);
            hash = fnv1a_update(hash, &[u8::from(sample.was_ceiling_clamped)]);
            hash = fnv1a_update(hash, &[u8::from(sample.was_floor_clamped)]);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialAttenuationRegistry {
    configs: BTreeMap<u32, NearfieldRolloffConfig>,
}

impl Default for SpatialAttenuationRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl SpatialAttenuationRegistry {
    pub fn new() -> Self {
        Self {
            configs: BTreeMap::new(),
        }
    }

    pub fn register(
        &mut self,
        source_id: u32,
        config: NearfieldRolloffConfig,
    ) -> Result<(), NearfieldRolloffError> {
        config.validate()?;
        self.configs.insert(source_id, config);
        Ok(())
    }

    pub fn get(&self, source_id: u32) -> Option<&NearfieldRolloffConfig> {
        self.configs.get(&source_id)
    }

    pub fn remove(&mut self, source_id: u32) -> Option<NearfieldRolloffConfig> {
        self.configs.remove(&source_id)
    }

    pub fn source_ids(&self) -> BTreeSet<u32> {
        self.configs.keys().copied().collect()
    }

    pub fn evaluate_source(
        &self,
        source_id: u32,
        distance_m: f64,
    ) -> Result<AttenuationSample, NearfieldRolloffError> {
        let Some(config) = self.configs.get(&source_id) else {
            return Err(NearfieldRolloffError::SourceNotFound { source_id });
        };
        evaluate_attenuation(config, distance_m)
    }

    pub fn evaluate_all(
        &self,
        distances_by_source: &BTreeMap<u32, f64>,
    ) -> Result<BTreeMap<u32, AttenuationSample>, NearfieldRolloffError> {
        let mut results = BTreeMap::new();
        for (source_id, distance_m) in distances_by_source {
            let sample = self.evaluate_source(*source_id, *distance_m)?;
            results.insert(*source_id, sample);
        }
        Ok(results)
    }
}

pub fn sanitize_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn db_to_linear(db: f64) -> Result<f64, NearfieldRolloffError> {
    check_finite("db", db)?;
    Ok(sanitize_f64(10.0_f64.powf(db / 20.0)))
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        return SILENCE_FLOOR_DB;
    }
    let db = 20.0 * linear.log10();
    sanitize_f64(db.max(SILENCE_FLOOR_DB))
}

pub fn evaluate_3d_distance(
    x: f64,
    y: f64,
    z: f64,
    listener_x: f64,
    listener_y: f64,
    listener_z: f64,
) -> Result<f64, NearfieldRolloffError> {
    check_finite("x", x)?;
    check_finite("y", y)?;
    check_finite("z", z)?;
    check_finite("listener_x", listener_x)?;
    check_finite("listener_y", listener_y)?;
    check_finite("listener_z", listener_z)?;
    let dx = x - listener_x;
    let dy = y - listener_y;
    let dz = z - listener_z;
    Ok(sanitize_f64((dx * dx + dy * dy + dz * dz).sqrt()))
}

pub fn recommended_nearfield_config(curve_model: RolloffCurveModel) -> NearfieldRolloffConfig {
    let clamp_mode = match curve_model {
        RolloffCurveModel::Linear => NearfieldClampMode::UnityAtReference,
        RolloffCurveModel::InverseDistance
        | RolloffCurveModel::InverseDistanceClamped
        | RolloffCurveModel::Exponential => NearfieldClampMode::SoftKneeCeiling,
    };
    NearfieldRolloffConfig {
        curve_model,
        clamp_mode,
        ..NearfieldRolloffConfig::default()
    }
}

pub fn evaluate_attenuation(
    config: &NearfieldRolloffConfig,
    distance_m: f64,
) -> Result<AttenuationSample, NearfieldRolloffError> {
    config.validate()?;
    check_finite("distance_m", distance_m)?;
    if distance_m < 0.0 {
        return Err(NearfieldRolloffError::NegativeDistance { value: distance_m });
    }

    let safe_distance = sanitize_f64(distance_m);
    let r_ref = config.min_reference_radius_m;
    let r_max = config.max_distance_m;
    let k = config.rolloff_factor;
    let blend_floor = (r_ref - config.nearfield_blend_radius_m).max(MIN_ALLOWED_RADIUS_M);

    let (effective_distance_m, was_nearfield_clamped) = match config.curve_model {
        RolloffCurveModel::InverseDistanceClamped | RolloffCurveModel::Linear => {
            if safe_distance < r_ref {
                (r_ref, true)
            } else if safe_distance > r_max {
                (r_max, false)
            } else {
                (safe_distance, false)
            }
        }
        RolloffCurveModel::InverseDistance | RolloffCurveModel::Exponential => {
            if safe_distance < blend_floor {
                (blend_floor, true)
            } else {
                (safe_distance, false)
            }
        }
    };

    let raw_gain_linear = match config.curve_model {
        RolloffCurveModel::InverseDistance | RolloffCurveModel::InverseDistanceClamped => {
            let denom = r_ref + k * (effective_distance_m - r_ref);
            if denom <= 0.0 || !denom.is_finite() {
                config.max_gain_linear()?
            } else {
                r_ref / denom
            }
        }
        RolloffCurveModel::Exponential => {
            let ratio = effective_distance_m / r_ref;
            if ratio <= 0.0 || !ratio.is_finite() {
                config.max_gain_linear()?
            } else {
                ratio.powf(-k)
            }
        }
        RolloffCurveModel::Linear => {
            let span = r_max - r_ref;
            let norm = (effective_distance_m - r_ref) / span;
            (1.0 - k * norm).clamp(0.0, 1.0)
        }
    };

    let safe_raw = sanitize_f64(raw_gain_linear);
    let max_linear = config.max_gain_linear()?;
    let (ceiling_gain, was_ceiling_clamped) =
        apply_ceiling_clamp(safe_raw, max_linear, config.clamp_mode, config.soft_knee_db)?;

    let (clamped_gain_linear, was_floor_clamped) = if ceiling_gain < config.floor_gain_linear {
        (sanitize_f64(config.floor_gain_linear), true)
    } else {
        (sanitize_f64(ceiling_gain), false)
    };

    Ok(AttenuationSample {
        distance_m: safe_distance,
        effective_distance_m: sanitize_f64(effective_distance_m),
        raw_gain_linear: safe_raw,
        clamped_gain_linear,
        gain_db: linear_to_db(clamped_gain_linear),
        was_nearfield_clamped,
        was_ceiling_clamped,
        was_floor_clamped,
    })
}

pub fn audit_rolloff_curve(
    config: &NearfieldRolloffConfig,
    distances_m: &[f64],
) -> Result<RolloffCurveAudit, NearfieldRolloffError> {
    config.validate()?;
    if distances_m.is_empty() {
        return Err(NearfieldRolloffError::EmptySampleDistances);
    }

    let mut samples = BTreeMap::new();
    for distance in distances_m {
        check_finite("distance_m", *distance)?;
        if *distance < 0.0 {
            return Err(NearfieldRolloffError::NegativeDistance { value: *distance });
        }
        let distance_mm = (*distance * 1000.0).round() as u64;
        if samples.contains_key(&distance_mm) {
            return Err(NearfieldRolloffError::DuplicateSampleDistance { distance_mm });
        }
        let sample = evaluate_attenuation(config, *distance)?;
        samples.insert(distance_mm, sample);
    }

    let mut is_monotonically_non_increasing = true;
    let mut prev_gain: Option<f64> = None;
    let mut peak_gain_linear = 0.0_f64;
    let mut min_gain_linear = f64::INFINITY;
    let mut ceiling_clamp_count = 0usize;
    let mut nearfield_clamp_count = 0usize;
    let mut floor_clamp_count = 0usize;

    for sample in samples.values() {
        if let Some(prev) = prev_gain {
            if sample.clamped_gain_linear > prev + 1e-12 {
                is_monotonically_non_increasing = false;
            }
        }
        prev_gain = Some(sample.clamped_gain_linear);
        peak_gain_linear = peak_gain_linear.max(sample.clamped_gain_linear);
        min_gain_linear = min_gain_linear.min(sample.clamped_gain_linear);
        if sample.was_ceiling_clamped {
            ceiling_clamp_count += 1;
        }
        if sample.was_nearfield_clamped {
            nearfield_clamp_count += 1;
        }
        if sample.was_floor_clamped {
            floor_clamp_count += 1;
        }
    }

    Ok(RolloffCurveAudit {
        samples,
        is_monotonically_non_increasing,
        peak_gain_linear: sanitize_f64(peak_gain_linear),
        min_gain_linear: sanitize_f64(min_gain_linear),
        ceiling_clamp_count,
        nearfield_clamp_count,
        floor_clamp_count,
    })
}

fn check_finite(field: &'static str, value: f64) -> Result<(), NearfieldRolloffError> {
    if !value.is_finite() {
        return Err(NearfieldRolloffError::NonFiniteParameter { field });
    }
    Ok(())
}

fn apply_ceiling_clamp(
    raw_linear: f64,
    max_linear: f64,
    clamp_mode: NearfieldClampMode,
    soft_knee_db: f64,
) -> Result<(f64, bool), NearfieldRolloffError> {
    match clamp_mode {
        NearfieldClampMode::HardCeiling | NearfieldClampMode::UnityAtReference => {
            if raw_linear > max_linear {
                Ok((max_linear, true))
            } else {
                Ok((raw_linear, false))
            }
        }
        NearfieldClampMode::SoftKneeCeiling => {
            if soft_knee_db == 0.0 || raw_linear <= 0.0 {
                if raw_linear > max_linear {
                    return Ok((max_linear, true));
                }
                return Ok((raw_linear, false));
            }
            let raw_db = linear_to_db(raw_linear);
            let max_db = linear_to_db(max_linear);
            let knee_start_db = max_db - soft_knee_db;
            if raw_db <= knee_start_db {
                return Ok((raw_linear, false));
            }
            let excess_db = raw_db - knee_start_db;
            let compressed_excess = soft_knee_db * (excess_db / (excess_db + soft_knee_db));
            let target_db = (knee_start_db + compressed_excess).min(max_db);
            let target_linear = db_to_linear(target_db)?;
            Ok((target_linear.min(max_linear), true))
        }
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
