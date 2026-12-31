use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const SILO_PEST_MODEL_EXTRA_KEY: &str = "silo_grain_pest_acoustic_model_v1";
pub const SILO_PEST_MODEL_SCHEMA_VERSION: u32 = 1;
pub const MAX_SILO_PEST_PROBES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StoredGrainKind {
    Wheat,
    PaddyRice,
    CornMaize,
    Soybean,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DominantPestSpecies {
    NoneDetected,
    RiceWeevil,
    LesserGrainBorer,
    RustRedFlourBeetle,
    MixedInfestation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum InfestationDensityGrade {
    VirtuallyPestFree,
    LightInfestation,
    ModerateInfestation,
    SevereInfestation,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GrainBulkPhysicalState {
    pub grain_kind: StoredGrainKind,
    pub moisture_pct: f64,
    pub bulk_temp_c: f64,
    pub porosity_fraction: f64,
    pub silo_diameter_m: f64,
    pub grain_depth_m: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiloPestAcousticProbe {
    pub probe_id: u16,
    pub zone_label_zh: String,
    pub depth_m: f64,
    pub radius_m: f64,
    pub sample_rate_hz: u32,
    pub sensitivity_mv_per_pa: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AcousticAttenuationEstimate {
    pub center_freq_hz: f64,
    pub attenuation_db_per_m: f64,
    pub effective_listen_radius_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PestDensityAssessment {
    pub probe_id: u16,
    pub chew_pulses_per_min: f64,
    pub estimated_insects_per_kg: f64,
    pub species_hint: DominantPestSpecies,
    pub grade: InfestationDensityGrade,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiloGrainPestAcousticModel {
    pub schema_version: u32,
    pub silo_code: String,
    pub silo_name_zh: String,
    pub bulk_state: GrainBulkPhysicalState,
    pub probes: BTreeMap<u16, SiloPestAcousticProbe>,
    pub active_probe_ids: BTreeSet<u16>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SiloPestModelError {
    #[error("粮仓编号不能为空")]
    EmptySiloCode,
    #[error("谷物散料物理状态或仓体尺寸参数非法")]
    InvalidGrainBulkState,
    #[error("探头数量超出上限（最多 32 路）")]
    ProbeCapacityExceeded,
    #[error("探头位置、采样率或灵敏度参数非法")]
    InvalidProbeSpec,
    #[error("害虫咀嚼脉冲或频带观测指标非法")]
    InvalidAcousticObservation,
    #[error("害虫声学模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("害虫声学模型编解码失败：{0}")]
    CodecFailed(String),
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}
