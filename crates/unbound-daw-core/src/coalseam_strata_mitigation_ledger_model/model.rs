use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const COALSEAM_LEDGER_EXTRA_KEY: &str = "coalseam_strata_mitigation_ledger_model_v1";
pub const COALSEAM_LEDGER_SCHEMA_VERSION: u32 = 1;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;
pub const MAX_MITIGATION_LEDGER_ENTRIES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MitigationMeasureKind {
    LargeDiameterBoreholeRelief,
    HighPressureWaterInfusion,
    DeepHoleRoofBlasting,
    AdvanceSpeedReduction,
    TemporaryEvacuation,
}

impl MitigationMeasureKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::LargeDiameterBoreholeRelief => "大直径钻孔卸压",
            Self::HighPressureWaterInfusion => "煤层高压注水软化",
            Self::DeepHoleRoofBlasting => "深孔顶板预裂爆破",
            Self::AdvanceSpeedReduction => "限速降产推进调控",
            Self::TemporaryEvacuation => "紧急停产撤人避险",
        }
    }

    pub const fn code_u8(self) -> u8 {
        match self {
            Self::LargeDiameterBoreholeRelief => 1,
            Self::HighPressureWaterInfusion => 2,
            Self::DeepHoleRoofBlasting => 3,
            Self::AdvanceSpeedReduction => 4,
            Self::TemporaryEvacuation => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MitigationDispatchStatus {
    PendingDispatch,
    ExecutingUnderground,
    EffectVerifiedClosed,
    DeferredWatch,
}

impl MitigationDispatchStatus {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PendingDispatch => "待下发调度",
            Self::ExecutingUnderground => "井下施工中",
            Self::EffectVerifiedClosed => "效果检验闭环",
            Self::DeferredWatch => "延后观测跟踪",
        }
    }

    pub const fn code_u8(self) -> u8 {
        match self {
            Self::PendingDispatch => 1,
            Self::ExecutingUnderground => 2,
            Self::EffectVerifiedClosed => 3,
            Self::DeferredWatch => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MitigationLedgerEntry {
    pub entry_id: u64,
    pub timestamp_ms: u64,
    pub sector_label_zh: String,
    pub trigger_energy_joules: f64,
    pub pre_measure_b_value: f64,
    pub post_measure_b_value: f64,
    pub measure_kind: MitigationMeasureKind,
    pub status: MitigationDispatchStatus,
    pub note_zh: String,
    pub prev_chain_hash: u64,
    pub entry_hash: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoalseamStrataMitigationLedgerModel {
    pub schema_version: u32,
    pub workface_code: String,
    pub entries: Vec<MitigationLedgerEntry>,
    pub status_counts: BTreeMap<MitigationDispatchStatus, u32>,
    pub checksum_fnv1a64: u64,
}

impl CoalseamStrataMitigationLedgerModel {
    pub fn new(workface_code: impl Into<String>) -> Self {
        Self {
            schema_version: COALSEAM_LEDGER_SCHEMA_VERSION,
            workface_code: workface_code.into(),
            entries: Vec::new(),
            status_counts: BTreeMap::new(),
            checksum_fnv1a64: FNV1A_64_OFFSET_BASIS,
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoalseamLedgerError {
    #[error("防冲台账记录为空")]
    EmptyLedger,
    #[error("防冲台账容量已达上限")]
    LedgerCapacityExceeded,
    #[error("重复的处置记录编号")]
    DuplicateEntryId,
    #[error("防冲台账链式校验和不匹配")]
    ChainChecksumMismatch,
    #[error("监测能量或斜率指标非法")]
    InvalidMetricValue,
}
