use crate::model::Project;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const CLINICAL_REPORT_EXTRA_KEY: &str = "clinical_auscultation_report_model_v1";
pub const CLINICAL_REPORT_SCHEMA_VERSION: u32 = 1;
pub const MAX_REPORT_FINDINGS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ClinicalGuidelineProfile {
    ErsRespiratoryStandard,
    CardiologyMurmurScreening,
    CombinedCardiopulmTriage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AuscultationFindingClass {
    NormalVesicularAndHeart,
    SystolicMurmurSuspect,
    DiastolicMurmurSuspect,
    ContinuousWheezeSuspect,
    FineCrackleSuspect,
    CoarseCrackleSuspect,
    MixedAdventitiousSound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ClinicalAlertSeverity {
    NormalReference,
    BorderlineObservation,
    ClinicalReviewNeeded,
    PriorityEscalation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ClinicianSignoffStatus {
    PendingVerification,
    VerifiedArchived,
    RecaptureRequested,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ClinicalAcousticThresholds {
    pub murmur_energy_ratio_threshold: f64,
    pub wheeze_duty_cycle_threshold_pct: f64,
    pub wheeze_min_duration_ms: f64,
    pub crackle_rate_per_breath_threshold: f64,
    pub min_signal_quality_index: f64,
}

impl ClinicalAcousticThresholds {
    pub fn for_guideline(guideline: ClinicalGuidelineProfile) -> Self {
        match guideline {
            ClinicalGuidelineProfile::ErsRespiratoryStandard => Self {
                murmur_energy_ratio_threshold: 0.30,
                wheeze_duty_cycle_threshold_pct: 10.0,
                wheeze_min_duration_ms: 80.0,
                crackle_rate_per_breath_threshold: 2.0,
                min_signal_quality_index: 0.65,
            },
            ClinicalGuidelineProfile::CardiologyMurmurScreening => Self {
                murmur_energy_ratio_threshold: 0.20,
                wheeze_duty_cycle_threshold_pct: 15.0,
                wheeze_min_duration_ms: 100.0,
                crackle_rate_per_breath_threshold: 3.0,
                min_signal_quality_index: 0.70,
            },
            ClinicalGuidelineProfile::CombinedCardiopulmTriage => Self {
                murmur_energy_ratio_threshold: 0.25,
                wheeze_duty_cycle_threshold_pct: 12.0,
                wheeze_min_duration_ms: 80.0,
                crackle_rate_per_breath_threshold: 2.0,
                min_signal_quality_index: 0.65,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuscultationSiteObservation {
    pub observation_id: u64,
    pub site_label_zh: String,
    pub heart_rate_bpm: f64,
    pub systolic_murmur_ratio: f64,
    pub diastolic_murmur_ratio: f64,
    pub wheeze_duty_cycle_pct: f64,
    pub wheeze_duration_ms: f64,
    pub crackle_count_per_breath: f64,
    pub crackle_mean_freq_hz: f64,
    pub signal_quality_index: f64,
    pub signoff_status: ClinicianSignoffStatus,
    pub clinician_note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuscultationEvaluationOutcome {
    pub observation_id: u64,
    pub finding_class: AuscultationFindingClass,
    pub severity: ClinicalAlertSeverity,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClinicalAuscultationReportModel {
    pub schema_version: u32,
    pub archive_case_id: String,
    pub guideline: ClinicalGuidelineProfile,
    pub thresholds: ClinicalAcousticThresholds,
    pub observations: BTreeMap<u64, AuscultationSiteObservation>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ClinicalReportError {
    #[error("临床归档病例编号不能为空")]
    EmptyArchiveCaseId,
    #[error("声学判定阈值参数非法：必须为有限正数且处于合理区间")]
    InvalidThreshold,
    #[error("听诊观测指标包含非有限数值或越界百分比")]
    InvalidObservationMetric,
    #[error("单次临床报告听诊观测条目超出上限（最多 128 条）")]
    ObservationCapacityExceeded,
    #[error("未找到编号为 {0} 的临床听诊观测记录")]
    ObservationNotFound(u64),
    #[error("临床报告模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("临床报告编解码失败：{0}")]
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

pub(crate) fn validate_thresholds(
    thresholds: &ClinicalAcousticThresholds,
) -> Result<(), ClinicalReportError> {
    if !thresholds.murmur_energy_ratio_threshold.is_finite()
        || thresholds.murmur_energy_ratio_threshold <= 0.0
        || !thresholds.wheeze_duty_cycle_threshold_pct.is_finite()
        || !(0.0..=100.0).contains(&thresholds.wheeze_duty_cycle_threshold_pct)
        || !thresholds.wheeze_min_duration_ms.is_finite()
        || thresholds.wheeze_min_duration_ms <= 0.0
        || !thresholds.crackle_rate_per_breath_threshold.is_finite()
        || thresholds.crackle_rate_per_breath_threshold <= 0.0
        || !thresholds.min_signal_quality_index.is_finite()
        || !(0.0..=1.0).contains(&thresholds.min_signal_quality_index)
    {
        return Err(ClinicalReportError::InvalidThreshold);
    }
    Ok(())
}

pub(crate) fn validate_observation(
    obs: &AuscultationSiteObservation,
) -> Result<(), ClinicalReportError> {
    if !obs.heart_rate_bpm.is_finite()
        || obs.heart_rate_bpm < 0.0
        || !obs.systolic_murmur_ratio.is_finite()
        || obs.systolic_murmur_ratio < 0.0
        || !obs.diastolic_murmur_ratio.is_finite()
        || obs.diastolic_murmur_ratio < 0.0
        || !obs.wheeze_duty_cycle_pct.is_finite()
        || !(0.0..=100.0).contains(&obs.wheeze_duty_cycle_pct)
        || !obs.wheeze_duration_ms.is_finite()
        || obs.wheeze_duration_ms < 0.0
        || !obs.crackle_count_per_breath.is_finite()
        || obs.crackle_count_per_breath < 0.0
        || !obs.crackle_mean_freq_hz.is_finite()
        || obs.crackle_mean_freq_hz < 0.0
        || !obs.signal_quality_index.is_finite()
        || !(0.0..=1.0).contains(&obs.signal_quality_index)
    {
        return Err(ClinicalReportError::InvalidObservationMetric);
    }
    Ok(())
}

impl ClinicalAuscultationReportModel {
    pub fn new(
        archive_case_id: String,
        guideline: ClinicalGuidelineProfile,
        thresholds: ClinicalAcousticThresholds,
    ) -> Result<Self, ClinicalReportError> {
        let mut model = Self {
            schema_version: CLINICAL_REPORT_SCHEMA_VERSION,
            archive_case_id,
            guideline,
            thresholds,
            observations: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        };
        model.validate()?;
        let _ = model.recompute_checksum()?;
        Ok(model)
    }

    pub fn validate(&self) -> Result<(), ClinicalReportError> {
        if self.schema_version != CLINICAL_REPORT_SCHEMA_VERSION {
            return Err(ClinicalReportError::CodecFailed(String::from(
                "不支持的临床报告架构版本",
            )));
        }
        if self.archive_case_id.trim().is_empty() {
            return Err(ClinicalReportError::EmptyArchiveCaseId);
        }
        validate_thresholds(&self.thresholds)?;
        if self.observations.len() > MAX_REPORT_FINDINGS {
            return Err(ClinicalReportError::ObservationCapacityExceeded);
        }
        for obs in self.observations.values() {
            validate_observation(obs)?;
        }
        Ok(())
    }

    pub fn insert_observation(
        &mut self,
        observation: AuscultationSiteObservation,
    ) -> Result<(), ClinicalReportError> {
        validate_observation(&observation)?;
        if !self.observations.contains_key(&observation.observation_id)
            && self.observations.len() >= MAX_REPORT_FINDINGS
        {
            return Err(ClinicalReportError::ObservationCapacityExceeded);
        }
        self.observations
            .insert(observation.observation_id, observation);
        Ok(())
    }

    pub fn update_signoff_status(
        &mut self,
        observation_id: u64,
        status: ClinicianSignoffStatus,
        note_zh: String,
    ) -> Result<(), ClinicalReportError> {
        let Some(obs) = self.observations.get_mut(&observation_id) else {
            return Err(ClinicalReportError::ObservationNotFound(observation_id));
        };
        obs.signoff_status = status;
        obs.clinician_note_zh = note_zh;
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, ClinicalReportError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| ClinicalReportError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), ClinicalReportError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(ClinicalReportError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, ClinicalReportError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| ClinicalReportError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, ClinicalReportError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| ClinicalReportError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }

    pub fn save_to_extra_fields(
        &self,
        extra_fields: &mut BTreeMap<String, serde_json::Value>,
    ) -> Result<(), ClinicalReportError> {
        let payload = self.to_extra_field_json()?;
        extra_fields.insert(
            String::from(CLINICAL_REPORT_EXTRA_KEY),
            serde_json::Value::String(payload),
        );
        Ok(())
    }

    pub fn load_from_extra_fields(
        extra_fields: &BTreeMap<String, serde_json::Value>,
    ) -> Result<Option<Self>, ClinicalReportError> {
        let Some(value) = extra_fields.get(CLINICAL_REPORT_EXTRA_KEY) else {
            return Ok(None);
        };
        match value {
            serde_json::Value::String(payload) => Ok(Some(Self::from_extra_field_json(payload)?)),
            other => {
                let model: Self = serde_json::from_value(other.clone())
                    .map_err(|err| ClinicalReportError::CodecFailed(err.to_string()))?;
                model.validate()?;
                model.verify_checksum()?;
                Ok(Some(model))
            }
        }
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<(), ClinicalReportError> {
        self.save_to_extra_fields(&mut project.extra_fields)
    }

    pub fn load_from_project(project: &Project) -> Result<Option<Self>, ClinicalReportError> {
        Self::load_from_extra_fields(&project.extra_fields)
    }
}
