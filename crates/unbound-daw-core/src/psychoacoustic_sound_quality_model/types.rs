use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const SOUND_QUALITY_EXTRA_KEY: &str = "psychoacoustic_sound_quality_model_v1";
pub const SOUND_QUALITY_SCHEMA_VERSION: u32 = 1;
pub const BARK_BAND_COUNT: usize = 24;
pub const MAX_SQ_RUNS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SoundQualityStandard {
    Iso532Zwicker,
    Din45692Sharpness,
    Ecma418Tonality,
    OemInternalWhineSpec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SoundQualityGrade {
    Excellent,
    Acceptable,
    MarginalWarning,
    FailedReject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SqReviewStatus {
    PendingReview,
    Approved,
    RetestRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SoundQualityThreshold {
    pub max_loudness_sone: f64,
    pub max_sharpness_acum: f64,
    pub max_tonal_prominence_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SoundQualityRunEntry {
    pub run_id: u64,
    pub test_condition_zh: String,
    pub sweep_rpm_peak: f64,
    pub specific_loudness_sone_per_bark: [f64; BARK_BAND_COUNT],
    pub tonal_prominence_db: f64,
    pub review_status: SqReviewStatus,
    pub reviewer_note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SoundQualityEvaluation {
    pub run_id: u64,
    pub total_loudness_sone: f64,
    pub sharpness_acum: f64,
    pub tonal_prominence_db: f64,
    pub grade: SoundQualityGrade,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PsychoacousticSoundQualityModel {
    pub schema_version: u32,
    pub campaign_code: String,
    pub standard: SoundQualityStandard,
    pub thresholds: SoundQualityThreshold,
    pub runs: BTreeMap<u64, SoundQualityRunEntry>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SoundQualityError {
    #[error("声品质评估项目编号不能为空")]
    EmptyCampaignCode,
    #[error("声品质限值参数必须为正有限数值")]
    InvalidThreshold,
    #[error("临界频带比响度数组包含非法或负数值")]
    InvalidSpecificLoudness,
    #[error("声品质试车记录数量超出上限（最多 128 条）")]
    RunCapacityExceeded,
    #[error("声品质台账校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("声品质台账编解码失败：{0}")]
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

pub(crate) fn validate_threshold(
    threshold: &SoundQualityThreshold,
) -> Result<(), SoundQualityError> {
    if !threshold.max_loudness_sone.is_finite()
        || threshold.max_loudness_sone <= 0.0
        || !threshold.max_sharpness_acum.is_finite()
        || threshold.max_sharpness_acum <= 0.0
        || !threshold.max_tonal_prominence_db.is_finite()
        || threshold.max_tonal_prominence_db <= 0.0
    {
        return Err(SoundQualityError::InvalidThreshold);
    }
    Ok(())
}

impl PsychoacousticSoundQualityModel {
    pub fn validate(&self) -> Result<(), SoundQualityError> {
        if self.campaign_code.trim().is_empty() {
            return Err(SoundQualityError::EmptyCampaignCode);
        }
        validate_threshold(&self.thresholds)?;
        if self.runs.len() > MAX_SQ_RUNS {
            return Err(SoundQualityError::RunCapacityExceeded);
        }
        for entry in self.runs.values() {
            for &val in &entry.specific_loudness_sone_per_bark {
                if !val.is_finite() || val < 0.0 {
                    return Err(SoundQualityError::InvalidSpecificLoudness);
                }
            }
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, SoundQualityError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| SoundQualityError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), SoundQualityError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(SoundQualityError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, SoundQualityError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| SoundQualityError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, SoundQualityError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| SoundQualityError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
