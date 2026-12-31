use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const AUDIOLOGY_OAE_REM_EXTRA_KEY: &str = "audiology_oae_rem_ledger_model_v1";
pub const AUDIOLOGY_OAE_REM_SCHEMA_VERSION: u32 = 1;
pub const MAX_OAE_POINTS: usize = 32;
pub const MAX_REM_ENTRIES: usize = 64;
pub const DPOAE_PASS_SNR_DB: f64 = 6.0;
pub const TEOAE_PASS_REPRODUCIBILITY: f64 = 0.7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Who2021LossGrade {
    Normal,
    Mild,
    Moderate,
    ModeratelySevere,
    Severe,
    Profound,
    Complete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum OaeModality {
    Dpoae2f1MinusF2,
    TeoaeClickEvoked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RemPrescriptionFormula {
    NalNl2,
    DslV5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum VerificationVerdict {
    Pass,
    BorderlineReview,
    ReferRetest,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OaeFrequencyPoint {
    pub freq_hz: u32,
    pub modality: OaeModality,
    pub response_db_spl: f64,
    pub noise_floor_db_spl: f64,
    pub reproducibility: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpeechAudiometryRecord {
    pub srt_db_hl: f64,
    pub wrs_percent: f64,
    pub presentation_level_db_hl: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RealEarFittingPoint {
    pub freq_hz: u32,
    pub reug_db: f64,
    pub reog_db: f64,
    pub rear_measured_db_spl: f64,
    pub rear_target_db_spl: f64,
    pub max_tolerance_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudiologyOaeRemLedgerModel {
    pub schema_version: u32,
    pub clinic_session_code: String,
    pub formula: RemPrescriptionFormula,
    pub better_ear_pta4_db_hl: f64,
    pub speech_record: SpeechAudiometryRecord,
    pub oae_points: BTreeMap<u32, OaeFrequencyPoint>,
    pub rem_points: BTreeMap<u32, RealEarFittingPoint>,
    pub reviewer_note_zh: String,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AudiologyLedgerError {
    #[error("临床听力学接诊编号不能为空")]
    EmptySessionCode,
    #[error("平均听阈或言语测听参数必须为有限合法数值")]
    InvalidClinicalMetric,
    #[error("耳声发射频点数量超出上限（最多 32 项）")]
    OaeCapacityExceeded,
    #[error("真耳验配频点数量超出上限（最多 64 项）")]
    RemCapacityExceeded,
    #[error("听力学台账校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("听力学台账编解码失败：{0}")]
    CodecFailed(String),
}
