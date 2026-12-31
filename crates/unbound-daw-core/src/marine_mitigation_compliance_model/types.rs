use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const MARINE_MITIGATION_EXTRA_KEY: &str = "marine_mitigation_compliance_model_v1";
pub const MARINE_MITIGATION_SCHEMA_VERSION: u32 = 1;
pub const MAX_MITIGATION_EVENTS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ComplianceFramework {
    Nmfs2024TechnicalGuidance,
    Jncc2020PilingGuidelines,
    BoemOffshoreStandard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MitigationAction {
    ContinueNormal,
    PreWatchActive,
    SoftStartRampUp,
    DelayStart,
    ImmediateShutdown,
    ResumeAfterClear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LedgerReviewState {
    PendingAudit,
    ConfirmedCompliant,
    ViolationReported,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExposureThresholdSpec {
    pub pts_sel_cum_db: f64,
    pub tts_sel_cum_db: f64,
    pub pts_spl_pk_db: f64,
    pub tts_spl_pk_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MitigationEventEntry {
    pub event_id: u64,
    pub timestamp_utc_secs: i64,
    pub species_label_zh: String,
    pub estimated_range_meters: f64,
    pub exclusion_radius_meters: f64,
    pub measured_sel_cum_db: f64,
    pub measured_spl_pk_db: f64,
    pub action: MitigationAction,
    pub review_state: LedgerReviewState,
    pub operator_note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExposureComplianceOutcome {
    pub event_id: u64,
    pub pts_exceeded: bool,
    pub tts_exceeded: bool,
    pub inside_exclusion_zone: bool,
    pub recommended_action: MitigationAction,
    pub conclusion_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarineMitigationComplianceModel {
    pub schema_version: u32,
    pub permit_code: String,
    pub framework: ComplianceFramework,
    pub threshold: ExposureThresholdSpec,
    pub events: BTreeMap<u64, MitigationEventEntry>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MitigationComplianceError {
    #[error("海洋施工许可编号不能为空")]
    EmptyPermitCode,
    #[error("暴露限值参数无效：必须为有限正数且暂态偏移限值小于等于永久偏移限值")]
    InvalidThreshold,
    #[error("缓减台账事件数量超出上限（最多 256 条）")]
    EventCapacityExceeded,
    #[error("事件测距或声级参数非法")]
    InvalidEventMeasurement,
    #[error("台账校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("台账编解码失败：{0}")]
    CodecFailed(String),
}
