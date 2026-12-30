use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const STIPA_COMPLIANCE_SCHEMA_KEY: &str = "stipa_intelligibility_compliance_model_v1";
pub const STIPA_COMPLIANCE_SCHEMA_VERSION: u32 = 1;
pub const STIPA_OCTAVE_BAND_COUNT: usize = 7;
pub const STIPA_MTF_POINT_COUNT: usize = 14;
pub const STIPA_OCTAVE_CENTERS_HZ: [f64; STIPA_OCTAVE_BAND_COUNT] =
    [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0];
pub const STIPA_MODULATION_FREQS_HZ: [[f64; 2]; STIPA_OCTAVE_BAND_COUNT] = [
    [1.6, 8.0],
    [1.0, 5.0],
    [0.63, 3.15],
    [2.0, 10.0],
    [1.25, 6.25],
    [0.8, 4.0],
    [2.5, 12.5],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum StipaVoiceProfile {
    MaleIec60268,
    FemaleIec60268,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ComplianceStandardProfile {
    En54StandardMinimum,
    Nfpa72EmergencyVoice,
    HighReverbTransitHub,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum IntelligibilityGrade {
    Bad,
    Poor,
    Fair,
    Good,
    Excellent,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AnsEnvelopePolicy {
    pub noise_floor_threshold_dba: f64,
    pub target_speech_margin_db: f64,
    pub max_ans_boost_db: f64,
    pub freeze_during_paging: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneStipaMeasurement {
    pub zone_id: String,
    pub zone_name: String,
    pub ambient_noise_dba: f64,
    pub speech_spl_dba: f64,
    pub rt60_midband_s: f64,
    pub mtf_matrix: [[f64; 2]; STIPA_OCTAVE_BAND_COUNT],
    pub ans_policy: AnsEnvelopePolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OctaveBandTiBreakdown {
    pub octave_hz: f64,
    pub mtf_low: f64,
    pub mtf_high: f64,
    pub apparent_snr_db: f64,
    pub transmission_index: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneStipaEvaluation {
    pub zone_id: String,
    pub sti_score: f64,
    pub cis_score: f64,
    pub grade: IntelligibilityGrade,
    pub speech_to_noise_db: f64,
    pub recommended_ans_boost_db: f64,
    pub sti_compliant: bool,
    pub ans_policy_compliant: bool,
    pub overall_pass: bool,
    pub band_breakdown: [OctaveBandTiBreakdown; STIPA_OCTAVE_BAND_COUNT],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StipaFacilityComplianceReport {
    pub standard: ComplianceStandardProfile,
    pub min_required_sti: f64,
    pub evaluated_zones: usize,
    pub passed_zones: usize,
    pub worst_zone_sti: f64,
    pub mean_facility_sti: f64,
    pub facility_certified_pass: bool,
    pub zone_results: BTreeMap<String, ZoneStipaEvaluation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StipaCompliancePlan {
    pub schema_version: u32,
    pub venue_name: String,
    pub voice_profile: StipaVoiceProfile,
    pub standard: ComplianceStandardProfile,
    pub measurements: BTreeMap<String, ZoneStipaMeasurement>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum StipaComplianceError {
    #[error("清晰度评估至少需要包含一个有效广播分区测量记录")]
    EmptyMeasurements,
    #[error("分区 {zone_id} 的调制传递函数数值越界或非有限（必须在 0.0 至 1.0 之间）")]
    InvalidMtfValue { zone_id: String },
    #[error("分区 {zone_id} 的声压级、混响时间或噪声补偿参数非法")]
    InvalidAcousticParam { zone_id: String },
    #[error("清晰度合规模型版本号不受支持：期望 {expected}，实际 {actual}")]
    UnsupportedSchemaVersion { expected: u32, actual: u32 },
    #[error("清晰度合规模型校验和不匹配：期望 {expected}，实际 {actual}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("清晰度合规模型序列化或反序列化失败：{detail}")]
    CodecFailed { detail: String },
}
