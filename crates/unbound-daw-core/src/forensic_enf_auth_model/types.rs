use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const FORENSIC_ENF_SCHEMA_KEY: &str = "forensic_enf_auth_model_v1";
pub const FORENSIC_ENF_SCHEMA_VERSION: u32 = 1;
pub const MAX_ENF_FRAMES: usize = 7200;
pub const MAX_GRID_REF_FRAMES: usize = 86400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PowerGridNominalStandard {
    Grid50Hz,
    Grid60Hz,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TamperAnomalyKind {
    EnfFrequencyStep,
    EnfPhaseDiscontinuity,
    NoiseFloorJump,
    DcOffsetShift,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ForensicAuthVerdict {
    AuthenticGridMatched,
    InconclusiveWeakEnf,
    SuspectedTampering,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnfSamplePoint {
    pub frame_index: u32,
    pub time_sec: f64,
    pub freq_hz: f64,
    pub phase_rad: f64,
    pub snr_db: f64,
    pub noise_floor_dbfs: f64,
    pub dc_offset_linear: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnfDetectionThresholds {
    pub min_ncc_match: f64,
    pub min_mean_enf_snr_db: f64,
    pub max_freq_step_mhz: f64,
    pub max_phase_jump_rad: f64,
    pub max_noise_floor_jump_db: f64,
    pub max_dc_shift_linear: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TamperAnomalyFinding {
    pub frame_index: u32,
    pub time_sec: f64,
    pub kind: TamperAnomalyKind,
    pub measured_delta: f64,
    pub threshold: f64,
    pub severity_score_0_100: u8,
    pub description_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GridTimeMatchResult {
    pub matched_offset_frames: usize,
    pub estimated_start_epoch_s: u64,
    pub normalized_cross_corr: f64,
    pub mean_abs_error_mhz: f64,
    pub correlation_confident: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ForensicEnfAuthReport {
    pub exhibit_id: String,
    pub nominal_standard: PowerGridNominalStandard,
    pub evaluated_frames: usize,
    pub mean_enf_snr_db: f64,
    pub grid_match: Option<GridTimeMatchResult>,
    pub anomaly_counts: BTreeMap<TamperAnomalyKind, usize>,
    pub anomalies: Vec<TamperAnomalyFinding>,
    pub verdict: ForensicAuthVerdict,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ForensicEnfAuthPlan {
    pub schema_version: u32,
    pub exhibit_id: String,
    pub region_grid_label: String,
    pub nominal_standard: PowerGridNominalStandard,
    pub frame_hop_sec: f64,
    pub ref_start_epoch_s: u64,
    pub reference_grid_hz: Vec<f64>,
    pub extracted_enf: Vec<EnfSamplePoint>,
    pub thresholds: EnfDetectionThresholds,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum ForensicEnfAuthError {
    #[error("检材电网频率序列长度非法：至少需要 8 帧且不超过 7200 帧")]
    InvalidEnfLength,
    #[error("参考电网频率库长度不足或超出上限")]
    InvalidReferenceGridLength,
    #[error("帧步长或检测阈值包含非有限值或非正数")]
    InvalidThresholdOrHop,
    #[error("第 {frame_index} 帧电网频率或声学特征包含非有限数值")]
    NonFiniteSample { frame_index: u32 },
    #[error("电网频率鉴真模型版本号不受支持：期望 {expected}，实际 {actual}")]
    UnsupportedSchemaVersion { expected: u32, actual: u32 },
    #[error("电网频率鉴真模型校验和不匹配：期望 {expected}，实际 {actual}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("电网频率鉴真模型序列化或反序列化失败：{detail}")]
    CodecFailed { detail: String },
}
