use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const AUDIOMETRY_PTA_EXTRA_KEY: &str = "clinical_audiometry_pta_model_v1";
pub const AUDIOMETRY_PTA_SCHEMA_VERSION: u32 = 1;
pub const STANDARD_TEST_FREQS_HZ: [u32; 8] = [125, 250, 500, 1000, 2000, 4000, 6000, 8000];
pub const PTA4_FREQS_HZ: [u32; 4] = [500, 1000, 2000, 4000];
pub const MIN_HEARING_LEVEL_DB_HL: f64 = -10.0;
pub const MAX_HEARING_LEVEL_DB_HL: f64 = 120.0;
pub const ABG_CONDUCTIVE_THRESHOLD_DB: f64 = 15.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EarSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ConductionPath {
    AirUnmasked,
    AirMasked,
    BoneUnmasked,
    BoneMasked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TransducerKind {
    SupraAuralTdh39,
    InsertEr3a,
    CircumauralDd450,
    BoneVibratorB71,
    SoundFieldSpeaker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum HearingLossType {
    Normal,
    Sensorineural,
    Conductive,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ThresholdPoint {
    pub freq_hz: u32,
    pub path: ConductionPath,
    pub threshold_db_hl: f64,
    pub masking_db_hl: Option<f64>,
    pub no_response: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RetsplOffsetEntry {
    pub transducer: TransducerKind,
    pub freq_hz: u32,
    pub retspl_db_spl: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EarAudiogram {
    pub side: EarSide,
    pub air_thresholds: BTreeMap<u32, ThresholdPoint>,
    pub bone_thresholds: BTreeMap<u32, ThresholdPoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EarPtaSummary {
    pub side: EarSide,
    pub pta4_air_db_hl: f64,
    pub pta4_bone_db_hl: f64,
    pub mean_air_bone_gap_db: f64,
    pub loss_type: HearingLossType,
    pub masking_recommended: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClinicalAudiometryPtaModel {
    pub schema_version: u32,
    pub subject_case_code: String,
    pub calibration_cert_code: String,
    pub left_ear: EarAudiogram,
    pub right_ear: EarAudiogram,
    pub retspl_table: BTreeMap<u32, RetsplOffsetEntry>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AudiometryPtaError {
    #[error("受检档案编号不能为空")]
    EmptySubjectCaseCode,
    #[error("声场校准证书编号不能为空")]
    EmptyCalibrationCertCode,
    #[error("测试频率不在临床纯音测听标准频点范围内")]
    UnsupportedTestFrequency,
    #[error("听阈声压级超出标准范围（负十至一百二十分贝）")]
    ThresholdOutOfRange,
    #[error("缺少计算四频平均听阈所需的必备频点数据")]
    MissingPta4Frequencies,
    #[error("纯音测听模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("纯音测听模型编解码失败：{0}")]
    CodecFailed(String),
}
