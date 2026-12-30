use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const INTERP_COMPLIANCE_SCHEMA_KEY: &str = "interp_compliance_model_v1";
pub const INTERP_COMPLIANCE_SCHEMA_VERSION: u32 = 1;
pub const ISO_20109_EXPOSURE_LIMIT_DBA_8H: f64 = 85.0;
pub const ISO_20109_SHOCK_PEAK_LIMIT_DBSPL: f64 = 105.0;
pub const ISO_20108_MAX_RELAY_LATENCY_MS: f64 = 120.0;
pub const IEC_60914_MIN_CROSSTALK_ISOLATION_DB: f64 = 70.0;
pub const RECOMMENDED_SHIFT_DURATION_SECS: u32 = 1800;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ComplianceSeverity {
    Pass,
    Warning,
    Violation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StandardClause {
    Iso20109Exposure8h,
    Iso20109AcousticShockPeak,
    Iso20108RelayLatency,
    Iec60914CrosstalkIsolation,
    Iso2603ShiftHandover,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoothAcousticTelemetry {
    pub booth_id: u8,
    pub interpreter_name: String,
    pub leq_8h_dba: f64,
    pub max_peak_dbspl: f64,
    pub shock_events_suppressed: u32,
    pub active_shift_secs: u32,
    pub relay_hops: u8,
    pub end_to_end_latency_ms: f64,
    pub crosstalk_isolation_db: f64,
    pub snr_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComplianceFinding {
    pub booth_id: u8,
    pub clause: StandardClause,
    pub severity: ComplianceSeverity,
    pub measured_value: f64,
    pub limit_value: f64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HandoverScheduleEntry {
    pub booth_id: u8,
    pub current_interpreter: String,
    pub standby_interpreter: String,
    pub remaining_secs: u32,
    pub handover_alert: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InterpComplianceModel {
    pub schema_version: u32,
    pub audit_session_id: String,
    pub exposure_limit_dba_8h: f64,
    pub shock_peak_limit_dbspl: f64,
    pub max_relay_latency_ms: f64,
    pub min_crosstalk_db: f64,
    pub shift_limit_secs: u32,
    pub booth_telemetry: BTreeMap<u8, BoothAcousticTelemetry>,
    pub handover_plan: BTreeMap<u8, HandoverScheduleEntry>,
    pub checksum_fnv1a_64: u64,
}

impl InterpComplianceModel {
    pub fn new(audit_session_id: impl Into<String>) -> Self {
        Self {
            schema_version: INTERP_COMPLIANCE_SCHEMA_VERSION,
            audit_session_id: audit_session_id.into(),
            exposure_limit_dba_8h: ISO_20109_EXPOSURE_LIMIT_DBA_8H,
            shock_peak_limit_dbspl: ISO_20109_SHOCK_PEAK_LIMIT_DBSPL,
            max_relay_latency_ms: ISO_20108_MAX_RELAY_LATENCY_MS,
            min_crosstalk_db: IEC_60914_MIN_CROSSTALK_ISOLATION_DB,
            shift_limit_secs: RECOMMENDED_SHIFT_DURATION_SECS,
            booth_telemetry: BTreeMap::new(),
            handover_plan: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InterpComplianceError {
    NonFiniteMetric { booth_id: u8, metric_name: String },
    InvalidThreshold(String),
    BoothTelemetryMissing(u8),
    ChecksumMismatch { expected: u64, actual: u64 },
    CodecFailed(String),
}

impl std::fmt::Display for InterpComplianceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFiniteMetric {
                booth_id,
                metric_name,
            } => {
                write!(
                    f,
                    "译员间 {} 的指标 {} 包含非有限数值",
                    booth_id, metric_name
                )
            }
            Self::InvalidThreshold(msg) => write!(f, "合规门限配置无效：{}", msg),
            Self::BoothTelemetryMissing(id) => write!(f, "缺少译员间 {} 的声学遥测记录", id),
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "合规模型校验和不匹配：期望 {:#018x}，实际 {:#018x}",
                    expected, actual
                )
            }
            Self::CodecFailed(msg) => write!(f, "合规模型编解码失败：{}", msg),
        }
    }
}

impl std::error::Error for InterpComplianceError {}
