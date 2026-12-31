use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const RAIL_WHEEL_FLAT_MODEL_EXTRA_KEY: &str = "rail_wheel_flat_corrugation_model_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;
pub const MAX_CORRUGATION_BANDS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RailWheelModelError {
    #[error("车轮直径必须大于零")]
    InvalidWheelDiameter,
    #[error("列车通过速度超出有效范围")]
    InvalidTrainSpeed,
    #[error("钢轨波磨频带数量超出上限")]
    TooManyCorrugationBands,
    #[error("序列化数据校验和不匹配")]
    ChecksumMismatch,
    #[error("输入参数包含非有限浮点数")]
    NonFiniteValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WheelFlatSeverity {
    Normal,
    Watch,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CorrugationClass {
    ShortPitch,
    LongPitch,
    RuttingWave,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WheelFlatImpactSample {
    pub axle_index: u16,
    pub side_left: bool,
    pub wheel_diameter_mm: f64,
    pub peak_impact_db_re_20upa: f64,
    pub repetition_interval_ms: f64,
    pub estimated_flat_length_mm: f64,
    pub crest_factor: f64,
    pub severity: WheelFlatSeverity,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RailCorrugationBand {
    pub wavelength_mm: f64,
    pub spatial_freq_cycles_per_m: f64,
    pub roughness_level_db_re_1um: f64,
    pub en15610_limit_db_re_1um: f64,
    pub classification: CorrugationClass,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RailWheelFlatCorrugationSnapshot {
    pub schema_version: u32,
    pub train_speed_kmh: f64,
    pub nominal_wheel_diameter_mm: f64,
    pub impacts: Vec<WheelFlatImpactSample>,
    pub corrugation_bands: Vec<RailCorrugationBand>,
    pub per_axle_max_db: BTreeMap<u16, f64>,
    pub checksum_fnv1a64: u64,
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn compute_wheel_rotation_interval_ms(
    wheel_diameter_mm: f64,
    train_speed_kmh: f64,
) -> Result<f64, RailWheelModelError> {
    if !wheel_diameter_mm.is_finite() || wheel_diameter_mm <= 0.0 {
        return Err(RailWheelModelError::InvalidWheelDiameter);
    }
    if !train_speed_kmh.is_finite() || train_speed_kmh <= 0.5 || train_speed_kmh > 450.0 {
        return Err(RailWheelModelError::InvalidTrainSpeed);
    }
    let circumference_m = std::f64::consts::PI * (wheel_diameter_mm * 0.001);
    let speed_mps = train_speed_kmh / 3.6;
    Ok((circumference_m / speed_mps) * 1000.0)
}

pub fn classify_flat_severity(
    estimated_flat_length_mm: f64,
    crest_factor: f64,
) -> Result<WheelFlatSeverity, RailWheelModelError> {
    if !estimated_flat_length_mm.is_finite() || !crest_factor.is_finite() {
        return Err(RailWheelModelError::NonFiniteValue);
    }
    if estimated_flat_length_mm >= 50.0 || crest_factor >= 12.0 {
        Ok(WheelFlatSeverity::Critical)
    } else if estimated_flat_length_mm >= 30.0 || crest_factor >= 8.5 {
        Ok(WheelFlatSeverity::Warning)
    } else if estimated_flat_length_mm >= 15.0 || crest_factor >= 6.0 {
        Ok(WheelFlatSeverity::Watch)
    } else {
        Ok(WheelFlatSeverity::Normal)
    }
}

fn snapshot_checksum(snapshot: &RailWheelFlatCorrugationSnapshot) -> u64 {
    let payload = format!(
        "{}|{:.3}|{:.3}|{}|{}",
        snapshot.schema_version,
        snapshot.train_speed_kmh,
        snapshot.nominal_wheel_diameter_mm,
        snapshot.impacts.len(),
        snapshot.corrugation_bands.len()
    );
    fnv1a_64(payload.as_bytes())
}

pub fn verify_snapshot_checksum(
    snapshot: &RailWheelFlatCorrugationSnapshot,
) -> Result<(), RailWheelModelError> {
    let expected = snapshot_checksum(snapshot);
    if snapshot.checksum_fnv1a64 == expected {
        Ok(())
    } else {
        Err(RailWheelModelError::ChecksumMismatch)
    }
}

pub fn build_snapshot_with_checksum(
    train_speed_kmh: f64,
    nominal_wheel_diameter_mm: f64,
    impacts: Vec<WheelFlatImpactSample>,
    corrugation_bands: Vec<RailCorrugationBand>,
) -> Result<RailWheelFlatCorrugationSnapshot, RailWheelModelError> {
    if corrugation_bands.len() > MAX_CORRUGATION_BANDS {
        return Err(RailWheelModelError::TooManyCorrugationBands);
    }
    let _ = compute_wheel_rotation_interval_ms(nominal_wheel_diameter_mm, train_speed_kmh)?;
    let mut per_axle_max_db = BTreeMap::new();
    for item in &impacts {
        let entry = per_axle_max_db
            .entry(item.axle_index)
            .or_insert(item.peak_impact_db_re_20upa);
        if item.peak_impact_db_re_20upa > *entry {
            *entry = item.peak_impact_db_re_20upa;
        }
    }
    let mut snapshot = RailWheelFlatCorrugationSnapshot {
        schema_version: 1,
        train_speed_kmh,
        nominal_wheel_diameter_mm,
        impacts,
        corrugation_bands,
        per_axle_max_db,
        checksum_fnv1a64: 0,
    };
    snapshot.checksum_fnv1a64 = snapshot_checksum(&snapshot);
    Ok(snapshot)
}
