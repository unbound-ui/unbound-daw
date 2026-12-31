use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const PIPE_INTEGRITY_EXTRA_KEY: &str = "pipe_leak_integrity_model_v1";
pub const PIPE_INTEGRITY_SCHEMA_VERSION: u32 = 1;
pub const MAX_LEAK_DISPATCH_RECORDS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum IntegrityStandardProfile {
    AstmE1002AcousticLeak,
    Iso18211BuriedPipeCorrelation,
    Iso24516WaterNetworkAsset,
    Api1130LongHaulLiquid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LeakSeverityGrade {
    NormalMonitor,
    ScheduledInspect,
    PriorityExcavation,
    EmergencyIsolation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DispatchReviewStatus {
    PendingVerification,
    CrewDispatched,
    ValveIsolated,
    ConfirmedFalseAlarm,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PipeIntegrityThresholds {
    pub min_coherence_score: f64,
    pub min_psr_db: f64,
    pub inspect_leak_rate_lpm: f64,
    pub excavation_leak_rate_lpm: f64,
    pub emergency_leak_rate_lpm: f64,
    pub high_pressure_mpa_guard: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeakEventObservation {
    pub event_id: u64,
    pub corridor_segment_zh: String,
    pub estimated_chainage_m: f64,
    pub uncertainty_m: f64,
    pub peak_coherence: f64,
    pub peak_to_sidelobe_db: f64,
    pub acoustic_rms_dbfs: f64,
    pub operating_pressure_mpa: f64,
    pub estimated_leak_rate_lpm: f64,
    pub review_status: DispatchReviewStatus,
    pub dispatcher_note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeakIntegrityAssessment {
    pub event_id: u64,
    pub severity: LeakSeverityGrade,
    pub response_sla_hours: u16,
    pub annual_loss_m3: f64,
    pub verdict_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PipeLeakIntegrityModel {
    pub schema_version: u32,
    pub patrol_batch_code: String,
    pub standard: IntegrityStandardProfile,
    pub thresholds: PipeIntegrityThresholds,
    pub events: BTreeMap<u64, LeakEventObservation>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PipeIntegrityError {
    #[error("管网巡检批次编号不能为空")]
    EmptyPatrolBatchCode,
    #[error("管网完整性合规阈值非法或分级顺序倒置")]
    InvalidThresholdOrder,
    #[error("泄漏观测指标包含非有限数值或越界参数")]
    InvalidObservationMetric,
    #[error("泄漏派单记录数量超出上限（最多 128 条）")]
    EventCapacityExceeded,
    #[error("管网完整性台账校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("管网完整性台账编解码失败：{0}")]
    CodecFailed(String),
}
