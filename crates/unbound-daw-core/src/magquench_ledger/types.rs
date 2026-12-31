use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const MAGQUENCH_LEDGER_EXTRA_KEY: &str = "magquench_disposition_ledger_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;
pub const MAX_DISPOSITION_ENTRIES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum QuenchDispositionAction {
    ContinueTrainingRamp,
    HoldCurrentAndLog,
    ControlledRampDown,
    FastEnergyDump,
}

impl QuenchDispositionAction {
    pub fn tag(self) -> u8 {
        match self {
            Self::ContinueTrainingRamp => 0,
            Self::HoldCurrentAndLog => 1,
            Self::ControlledRampDown => 2,
            Self::FastEnergyDump => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ContinueTrainingRamp => "继续锻炼励磁",
            Self::HoldCurrentAndLog => "保流观测记录",
            Self::ControlledRampDown => "受控缓降电流",
            Self::FastEnergyDump => "快速泄能保护",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LedgerSignoffState {
    PendingReview,
    ConfirmedByOperator,
    ExecutedInProgress,
    ClosedVerified,
}

impl LedgerSignoffState {
    pub fn tag(self) -> u8 {
        match self {
            Self::PendingReview => 0,
            Self::ConfirmedByOperator => 1,
            Self::ExecutedInProgress => 2,
            Self::ClosedVerified => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PendingReview => "待值班复核",
            Self::ConfirmedByOperator => "操作员已确认",
            Self::ExecutedInProgress => "处置执行中",
            Self::ClosedVerified => "已核验闭环",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MagquenchLedgerEntry {
    pub entry_id: u64,
    pub timestamp_epoch_ms: u64,
    pub sector_label_zh: String,
    pub current_a: f64,
    pub felicity_ratio: f64,
    pub peak_ae_db: f64,
    pub action: QuenchDispositionAction,
    pub signoff_state: LedgerSignoffState,
    pub note_zh: String,
    pub prev_chain_hash: u64,
    pub entry_hash: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MagquenchDispositionLedger {
    pub schema_version: u32,
    pub facility_code: String,
    pub entries: Vec<MagquenchLedgerEntry>,
    pub action_counts: BTreeMap<QuenchDispositionAction, u32>,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MagquenchLedgerError {
    #[error("试验装置编号不能为空")]
    EmptyFacilityCode,
    #[error("台账记录数量超出上限（最多 256 条）")]
    CapacityExceeded,
    #[error("发现重复的处置记录编号")]
    DuplicateEntryId,
    #[error("励磁电流或声发射指标包含非有限数值")]
    InvalidMetricValue,
    #[error("处置台账哈希链或校验和不匹配")]
    ChecksumMismatch,
    #[error("处置台账编解码失败：{0}")]
    CodecFailed(String),
}
