use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const KILN_DISPOSITION_LEDGER_EXTRA_KEY: &str = "kiln_combustion_disposition_ledger_model_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;
pub const MAX_DISPOSITION_RECORDS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum KilnAnomalyCategory {
    NormalOperation,
    BrickSpallImpact,
    BurnerFlameSurge,
    FlashbackRisk,
    FlameoutInstability,
    RingBuildUpChoke,
}

impl KilnAnomalyCategory {
    pub fn tag(self) -> u8 {
        match self {
            Self::NormalOperation => 0,
            Self::BrickSpallImpact => 1,
            Self::BurnerFlameSurge => 2,
            Self::FlashbackRisk => 3,
            Self::FlameoutInstability => 4,
            Self::RingBuildUpChoke => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NormalOperation => "正常运行",
            Self::BrickSpallImpact => "耐火砖剥落冲击",
            Self::BurnerFlameSurge => "燃烧器火焰喘振",
            Self::FlashbackRisk => "回火风险",
            Self::FlameoutInstability => "熄火失稳",
            Self::RingBuildUpChoke => "窑内结圈壅塞",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DispositionActionLevel {
    RoutinePatrol,
    FuelAirTrim,
    ScheduleRefractoryPatch,
    EmergencyKilnCooldown,
}

impl DispositionActionLevel {
    pub fn tag(self) -> u8 {
        match self {
            Self::RoutinePatrol => 0,
            Self::FuelAirTrim => 1,
            Self::ScheduleRefractoryPatch => 2,
            Self::EmergencyKilnCooldown => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RoutinePatrol => "常规巡检",
            Self::FuelAirTrim => "空燃比调优",
            Self::ScheduleRefractoryPatch => "计划停窑补砖",
            Self::EmergencyKilnCooldown => "紧急停窑降温",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DispositionSignoffStatus {
    PendingReview,
    ApprovedForExecution,
    InProgress,
    VerifiedClosed,
}

impl DispositionSignoffStatus {
    pub fn tag(self) -> u8 {
        match self {
            Self::PendingReview => 0,
            Self::ApprovedForExecution => 1,
            Self::InProgress => 2,
            Self::VerifiedClosed => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PendingReview => "待复核",
            Self::ApprovedForExecution => "已批准执行",
            Self::InProgress => "处置执行中",
            Self::VerifiedClosed => "已验收闭环",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KilnDispositionRecord {
    pub record_id: u64,
    pub timestamp_epoch_ms: u64,
    pub zone_label_zh: String,
    pub anomaly_category: KilnAnomalyCategory,
    pub action_level: DispositionActionLevel,
    pub signoff_status: DispositionSignoffStatus,
    pub spall_impact_rate: f64,
    pub combustion_rms_db: f64,
    pub shell_peak_temp_c: f64,
    pub note_zh: String,
    pub prev_chain_hash: u64,
    pub entry_hash: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KilnCombustionDispositionLedger {
    pub schema_version: u32,
    pub plant_unit_code: String,
    pub records: Vec<KilnDispositionRecord>,
    pub action_counts: BTreeMap<DispositionActionLevel, u32>,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum KilnLedgerError {
    #[error("窑线编号不能为空")]
    EmptyPlantUnitCode,
    #[error("台账记录数量超出上限（最多 256 条）")]
    RecordCapacityExceeded,
    #[error("发现重复的处置记录编号")]
    DuplicateRecordId,
    #[error("处置指标包含非有限数值")]
    InvalidMetricValue,
    #[error("台账哈希链或校验和不匹配")]
    ChecksumMismatch,
    #[error("处置台账编解码失败：{0}")]
    CodecFailed(String),
}
