use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const EXTRA_FIELDS_KEY: &str = "bess_thermal_vent_ae_model_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325_u64;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3_u64;
pub const MAX_BESS_RACKS: usize = 32;
pub const MAX_AE_CHANNELS_PER_RACK: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CellChemistryKind {
    LfpPrismatic,
    NcmPouch,
    NcmCylindrical,
    SodiumIon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ThermalRunawayStage {
    NominalIdle,
    SwellingStrainPrecursor,
    ElectrolyteBoilingWarning,
    SafetyValveVentingAlarm,
    PropagatingRunawayCritical,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BessAeObservationFrame {
    pub timestamp_ms: u64,
    pub rack_id: u16,
    pub module_id: u16,
    pub cell_temp_c: f32,
    pub temp_rise_rate_c_per_min: f32,
    pub ae_rms_norm: f32,
    pub boiling_hf_band_ratio: f32,
    pub venting_crest_factor: f32,
    pub kurtosis: f32,
    pub valve_pop_burst_count: u16,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BessThermalAssessment {
    pub chemistry: CellChemistryKind,
    pub stage: ThermalRunawayStage,
    pub highest_risk_rack_id: u16,
    pub risk_score_pct: f32,
    pub boiling_confidence_pct: f32,
    pub valve_vent_detected: bool,
    pub estimated_lead_time_sec: u32,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum BessModelError {
    #[error("观测帧列表为空，无法执行热失控评估")]
    EmptyObservationFrames,
    #[error("电芯温度或声学特征包含非有限数值")]
    NonFiniteMetric,
    #[error("声发射能量或沸腾频带比超出有效范围")]
    OutOfRangeMetric,
    #[error("储能簇编号超出允许上限")]
    RackCapacityExceeded,
    #[error("模型校验和不匹配，数据可能已受损")]
    ChecksumMismatch,
    #[error("热失控模型编解码失败")]
    CodecFailed,
}
