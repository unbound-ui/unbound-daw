use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const BRIDGE_AE_CABLE_CRACK_MODEL_EXTRA_KEY: &str = "bridge_ae_cable_crack_model_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum BridgeAeModelError {
    #[error("输入声发射事件为空，无法执行评估")]
    EmptyEvents,
    #[error("幅值阈值必须大于零且为有限数值")]
    InvalidAmplitudeThreshold,
    #[error("波速参数超出合理物理区间")]
    InvalidWaveVelocity,
    #[error("斜拉索几何长度无效")]
    InvalidCableLength,
    #[error("通道位置坐标包含非有限数值")]
    InvalidSensorPosition,
    #[error("参数分界阈值配置无效")]
    InvalidBoundaryConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CrackFailureMode {
    Tensile,
    Mixed,
    Shear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CableDamageClass {
    CableWireBreak,
    ConcreteMicroCrack,
    ConcreteMacroCrack,
    BackgroundNoise,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AeHitRecord {
    pub event_id: u64,
    pub timestamp_ms: f64,
    pub member_id: String,
    pub peak_amplitude_db: f64,
    pub rise_time_us: f64,
    pub duration_us: f64,
    pub ring_counts: u32,
    pub abs_energy_aj: f64,
    pub localized_pos_m: f64,
    pub tdoa_residual_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RaAfBoundaryConfig {
    pub slope_khz_per_ms_per_v: f64,
    pub intercept_khz: f64,
    pub mixed_band_khz: f64,
    pub wire_break_energy_aj: f64,
    pub wire_break_amp_db: f64,
}

impl Default for RaAfBoundaryConfig {
    fn default() -> Self {
        Self {
            slope_khz_per_ms_per_v: 100.0,
            intercept_khz: 50.0,
            mixed_band_khz: 10.0,
            wire_break_energy_aj: 1.0e5,
            wire_break_amp_db: 72.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AeHitClassification {
    pub event_id: u64,
    pub ra_ms_per_v: f64,
    pub af_khz: f64,
    pub crack_mode: CrackFailureMode,
    pub damage_class: CableDamageClass,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BValueSummary {
    pub sample_count: usize,
    pub min_amp_db: f64,
    pub max_amp_db: f64,
    pub b_value_mle: f64,
    pub b_value_lsq: f64,
    pub r_squared: f64,
    pub risk_level_label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BridgeAeCableCrackReport {
    pub member_id: String,
    pub b_value: BValueSummary,
    pub classifications: Vec<AeHitClassification>,
    pub tensile_ratio: f64,
    pub shear_ratio: f64,
    pub wire_break_count: usize,
    pub mode_counts: BTreeMap<CrackFailureMode, usize>,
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
