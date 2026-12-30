use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const PAVA_ZONE_PRIORITY_SCHEMA_KEY: &str = "pava_zone_priority_model_v1";
pub const PAVA_ZONE_PRIORITY_SCHEMA_VERSION: u32 = 1;
pub const MAX_PAVA_ZONES: usize = 32;
pub const MAX_PAGING_SOURCES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EvacuationPhase {
    NormalStandby,
    AlertPhased,
    EmergencyEvacuate,
    AllClear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PagingPriorityClass {
    BackgroundMusic,
    ScheduledAnnouncement,
    LivePagingStation,
    AlertPhasedEvacuation,
    EmergencyEvacuation,
    FiremanMicrophone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ConflictPolicy {
    PreemptLowerPriority,
    QueueUntilFree,
    RejectIfBusy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LineSupervisionStatus {
    Nominal,
    OpenCircuitFault,
    ShortCircuitFault,
    EarthLeakageFault,
    SpareAmpActive,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PavaZoneSpec {
    pub zone_id: String,
    pub zone_name: String,
    pub line_voltage_v: f64,
    pub nominal_impedance_ohm: f64,
    pub measured_impedance_ohm: f64,
    pub line_a_status: LineSupervisionStatus,
    pub line_b_status: LineSupervisionStatus,
    pub spare_amp_available: bool,
    pub muted_non_emergency: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PagingSourceRequest {
    pub source_id: String,
    pub source_name: String,
    pub priority_class: PagingPriorityClass,
    pub priority_rank: u8,
    pub conflict_policy: ConflictPolicy,
    pub override_all_zones: bool,
    pub target_zones: BTreeSet<String>,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneArbitrationOutcome {
    pub zone_id: String,
    pub winning_source_id: Option<String>,
    pub winning_priority_class: Option<PagingPriorityClass>,
    pub ducked_bgm: bool,
    pub override_mute_bypassed: bool,
    pub queued_source_ids: Vec<String>,
    pub failover_engaged: bool,
    pub zone_healthy: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PavaSystemArbitrationReport {
    pub phase: EvacuationPhase,
    pub total_zones: usize,
    pub active_emergency_zones: usize,
    pub faulted_zones: usize,
    pub failover_zones: usize,
    pub en54_supervision_compliant: bool,
    pub zone_outcomes: BTreeMap<String, ZoneArbitrationOutcome>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PavaZonePriorityPlan {
    pub schema_version: u32,
    pub facility_name: String,
    pub phase: EvacuationPhase,
    pub impedance_tolerance_ratio: f64,
    pub zones: BTreeMap<String, PavaZoneSpec>,
    pub requests: BTreeMap<String, PagingSourceRequest>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum PavaZonePriorityError {
    #[error("广播分区数量非法：必须位于 1 至 32 个分区之间")]
    InvalidZoneCount,
    #[error("寻呼音源数量超出上限（最多 16 路）")]
    TooManyPagingSources,
    #[error("分区 {zone_id} 的线路电压或阻抗参数包含非有限值或非正数")]
    InvalidLineParameter { zone_id: String },
    #[error("阻抗监测容差比例非法：必须位于 0.05 至 0.50 之间")]
    InvalidImpedanceTolerance,
    #[error("寻呼请求 {source_id} 引用了不存在的广播分区：{zone_id}")]
    UnknownTargetZone { source_id: String, zone_id: String },
    #[error("公共广播模型版本号不受支持：期望 {expected}，实际 {actual}")]
    UnsupportedSchemaVersion { expected: u32, actual: u32 },
    #[error("公共广播模型校验和不匹配：期望 {expected}，实际 {actual}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("公共广播模型序列化或反序列化失败：{detail}")]
    CodecFailed { detail: String },
}
