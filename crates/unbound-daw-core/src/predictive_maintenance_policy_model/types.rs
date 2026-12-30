use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const PDM_POLICY_EXTRA_KEY: &str = "predictive_maintenance_policy_model_v1";
pub const PDM_POLICY_SCHEMA_VERSION: u32 = 1;
pub const MAX_TELEMETRY_RECORDS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Iso20816Zone {
    ZoneAGood,
    ZoneBAcceptable,
    ZoneCAlert,
    ZoneDDanger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SupportMountingKind {
    RigidFoundation,
    FlexibleFoundation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WorkOrderPriority {
    RoutineObservation,
    ScheduledInspection,
    UrgentMaintenance,
    ImmediateShutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Iso20816ThresholdBand {
    pub zone_a_max_mm_s: f64,
    pub zone_b_max_mm_s: f64,
    pub zone_c_max_mm_s: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssetDiagnosticSnapshot {
    pub asset_id: String,
    pub asset_name: String,
    pub velocity_rms_mm_s: f64,
    pub acoustic_rms_dbfs: f64,
    pub crest_factor: f64,
    pub spectral_kurtosis: f64,
    pub trend_slope_mm_s_per_day: f64,
    pub matched_fault_count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaintenanceEvaluationResult {
    pub asset_id: String,
    pub iso_zone: Iso20816Zone,
    pub priority: WorkOrderPriority,
    pub estimated_days_to_limit: Option<f64>,
    pub recommendation_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PredictiveMaintenancePolicyModel {
    pub schema_version: u32,
    pub policy_name: String,
    pub support_kind: SupportMountingKind,
    pub thresholds: Iso20816ThresholdBand,
    pub crest_factor_alert: f64,
    pub kurtosis_alert: f64,
    pub snapshots: BTreeMap<String, AssetDiagnosticSnapshot>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PdmPolicyError {
    #[error("ISO 20816 分区门限必须严格递增且为正有限值")]
    InvalidThresholdBand,
    #[error("遥测快照数量超出上限（最多 128 台）")]
    TelemetryCapacityExceeded,
    #[error("遥测指标包含非有限数值：{asset_id} - {metric}")]
    NonFiniteMetric { asset_id: String, metric: String },
    #[error("策略校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("策略编解码失败：{0}")]
    CodecFailed(String),
}
