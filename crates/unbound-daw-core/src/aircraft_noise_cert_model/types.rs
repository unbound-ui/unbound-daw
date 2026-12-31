use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const AIRCRAFT_NOISE_CERT_EXTRA_KEY: &str = "aircraft_noise_cert_model_v1";
pub const AIRCRAFT_NOISE_CERT_SCHEMA_VERSION: u32 = 1;
pub const THIRD_OCTAVE_BAND_COUNT: usize = 24;
pub const MAX_CERT_RUNS: usize = 128;

pub const THIRD_OCTAVE_CENTER_HZ: [u32; THIRD_OCTAVE_BAND_COUNT] = [
    50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630, 800, 1000, 1250, 1600, 2000, 2500,
    3150, 4000, 5000, 6300, 8000, 10000,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum IcaoNoiseChapter {
    Chapter3,
    Chapter4,
    Chapter14,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CertMeasurementPoint {
    LateralFullPower,
    FlyoverTakeoff,
    ApproachLanding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CertComplianceVerdict {
    PassWithMargin,
    PassMarginal,
    FailedLimitExceeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CertAuditStatus {
    PendingSignoff,
    Approved,
    RejectedRetest,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AircraftCertRunRecord {
    pub run_id: u64,
    pub aircraft_reg_code: String,
    pub point: CertMeasurementPoint,
    pub mtow_tonnes: f64,
    pub engine_count: u8,
    pub band_spl_db: [f64; THIRD_OCTAVE_BAND_COUNT],
    pub duration_10db_down_s: f64,
    pub measured_epnl_epndb: f64,
    pub limit_epnl_epndb: f64,
    pub audit_status: CertAuditStatus,
    pub auditor_note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PointComplianceSummary {
    pub point: CertMeasurementPoint,
    pub mean_epnl_epndb: f64,
    pub limit_epnl_epndb: f64,
    pub margin_epndb: f64,
    pub sample_count: usize,
    pub verdict: CertComplianceVerdict,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AircraftCertEvaluationReport {
    pub chapter: IcaoNoiseChapter,
    pub point_summaries: BTreeMap<CertMeasurementPoint, PointComplianceSummary>,
    pub cumulative_margin_epndb: f64,
    pub required_cumulative_margin_epndb: f64,
    pub overall_verdict: CertComplianceVerdict,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AircraftNoiseCertModel {
    pub schema_version: u32,
    pub project_code: String,
    pub chapter: IcaoNoiseChapter,
    pub runs: BTreeMap<u64, AircraftCertRunRecord>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AircraftCertError {
    #[error("适航项目编号不能为空")]
    EmptyProjectCode,
    #[error("频带声压级或持续时间包含非法数值")]
    InvalidAcousticMetric,
    #[error("适航试飞测点记录数超出上限（最多 128 条）")]
    RunCapacityExceeded,
    #[error("未找到指定编号的试飞测点记录：{0}")]
    RunNotFound(u64),
    #[error("缺少飞越、边线或进近测点数据，无法完成累计裕度审定")]
    IncompleteMeasurementPoints,
    #[error("适航台账校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("适航台账编解码失败：{0}")]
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

impl AircraftNoiseCertModel {
    pub fn new(project_code: String, chapter: IcaoNoiseChapter) -> Result<Self, AircraftCertError> {
        if project_code.trim().is_empty() {
            return Err(AircraftCertError::EmptyProjectCode);
        }
        let mut model = Self {
            schema_version: AIRCRAFT_NOISE_CERT_SCHEMA_VERSION,
            project_code,
            chapter,
            runs: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        };
        let _ = model.recompute_checksum()?;
        Ok(model)
    }

    pub fn validate(&self) -> Result<(), AircraftCertError> {
        if self.project_code.trim().is_empty() {
            return Err(AircraftCertError::EmptyProjectCode);
        }
        if self.runs.len() > MAX_CERT_RUNS {
            return Err(AircraftCertError::RunCapacityExceeded);
        }
        for run in self.runs.values() {
            validate_run_record(run)?;
        }
        Ok(())
    }

    pub fn insert_run(&mut self, record: AircraftCertRunRecord) -> Result<(), AircraftCertError> {
        validate_run_record(&record)?;
        if !self.runs.contains_key(&record.run_id) && self.runs.len() >= MAX_CERT_RUNS {
            return Err(AircraftCertError::RunCapacityExceeded);
        }
        self.runs.insert(record.run_id, record);
        Ok(())
    }

    pub fn update_audit_status(
        &mut self,
        run_id: u64,
        status: CertAuditStatus,
        note_zh: String,
    ) -> Result<(), AircraftCertError> {
        let Some(run) = self.runs.get_mut(&run_id) else {
            return Err(AircraftCertError::RunNotFound(run_id));
        };
        run.audit_status = status;
        run.auditor_note_zh = note_zh;
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, AircraftCertError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| AircraftCertError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), AircraftCertError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(AircraftCertError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, AircraftCertError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| AircraftCertError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, AircraftCertError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| AircraftCertError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}

pub(crate) fn validate_run_record(run: &AircraftCertRunRecord) -> Result<(), AircraftCertError> {
    if !run.mtow_tonnes.is_finite() || run.mtow_tonnes <= 0.0 {
        return Err(AircraftCertError::InvalidAcousticMetric);
    }
    if run.engine_count == 0 {
        return Err(AircraftCertError::InvalidAcousticMetric);
    }
    if !run.duration_10db_down_s.is_finite() || run.duration_10db_down_s <= 0.0 {
        return Err(AircraftCertError::InvalidAcousticMetric);
    }
    if !run.measured_epnl_epndb.is_finite() || !(0.0..=160.0).contains(&run.measured_epnl_epndb) {
        return Err(AircraftCertError::InvalidAcousticMetric);
    }
    if !run.limit_epnl_epndb.is_finite() || !(0.0..=160.0).contains(&run.limit_epnl_epndb) {
        return Err(AircraftCertError::InvalidAcousticMetric);
    }
    if run
        .band_spl_db
        .iter()
        .any(|v| !v.is_finite() || *v < 0.0 || *v > 160.0)
    {
        return Err(AircraftCertError::InvalidAcousticMetric);
    }
    Ok(())
}
