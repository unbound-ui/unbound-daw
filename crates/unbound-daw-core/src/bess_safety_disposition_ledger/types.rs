use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const EXTRA_FIELDS_KEY: &str = "bess_safety_disposition_ledger_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325_u64;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3_u64;
pub const MAX_SAFETY_ENTRIES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BessSafetyAction {
    ContinueMonitoring,
    IncreaseLiquidCooling,
    IsolateRackContactor,
    TriggerFireSuppression,
}

impl BessSafetyAction {
    pub const ALL: [Self; 4] = [
        Self::ContinueMonitoring,
        Self::IncreaseLiquidCooling,
        Self::IsolateRackContactor,
        Self::TriggerFireSuppression,
    ];

    pub const fn tag(self) -> u8 {
        match self {
            Self::ContinueMonitoring => 0,
            Self::IncreaseLiquidCooling => 1,
            Self::IsolateRackContactor => 2,
            Self::TriggerFireSuppression => 3,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::ContinueMonitoring => "持续监测",
            Self::IncreaseLiquidCooling => "加强液冷",
            Self::IsolateRackContactor => "簇级断开隔离",
            Self::TriggerFireSuppression => "触发消防联动",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SafetySignoffState {
    PendingReview,
    OperatorConfirmed,
    SuppressionActive,
    ClosedVerified,
}

impl SafetySignoffState {
    pub const ALL: [Self; 4] = [
        Self::PendingReview,
        Self::OperatorConfirmed,
        Self::SuppressionActive,
        Self::ClosedVerified,
    ];

    pub const fn tag(self) -> u8 {
        match self {
            Self::PendingReview => 0,
            Self::OperatorConfirmed => 1,
            Self::SuppressionActive => 2,
            Self::ClosedVerified => 3,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PendingReview => "待复核",
            Self::OperatorConfirmed => "已确认处置",
            Self::SuppressionActive => "消防联动中",
            Self::ClosedVerified => "复核闭环",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BessSafetyEntry {
    pub event_id: u64,
    pub timestamp_ms: u64,
    pub rack_id: u16,
    pub module_id: u16,
    pub valve_pop_events: u16,
    pub peak_temp_deci_c: i32,
    pub action: BessSafetyAction,
    pub signoff_state: SafetySignoffState,
    pub prev_chain_hash_fnv1a64: u64,
    pub record_hash_fnv1a64: u64,
}

impl BessSafetyEntry {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        event_id: u64,
        timestamp_ms: u64,
        rack_id: u16,
        module_id: u16,
        valve_pop_events: u16,
        peak_temp_deci_c: i32,
        action: BessSafetyAction,
        signoff_state: SafetySignoffState,
        prev_chain_hash_fnv1a64: u64,
    ) -> Self {
        let mut entry = Self {
            event_id,
            timestamp_ms,
            rack_id,
            module_id,
            valve_pop_events,
            peak_temp_deci_c,
            action,
            signoff_state,
            prev_chain_hash_fnv1a64,
            record_hash_fnv1a64: 0,
        };
        entry.record_hash_fnv1a64 = compute_entry_hash(&entry);
        entry
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BessSafetySummary {
    pub total_events: u32,
    pub cooling_count: u32,
    pub isolate_count: u32,
    pub suppression_count: u32,
    pub closed_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BessSafetyLedger {
    pub entries: BTreeMap<u64, BessSafetyEntry>,
    pub ledger_hash_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum BessLedgerError {
    #[error("处置台账记录数量已达上限")]
    CapacityExceeded,
    #[error("发现重复的安全事件编号")]
    DuplicateEventId,
    #[error("处置台账哈希链或校验和不匹配")]
    ChecksumMismatch,
    #[error("处置台账编解码失败")]
    CodecFailed,
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn compute_entry_hash(entry: &BessSafetyEntry) -> u64 {
    let mut buf = [0_u8; 36];
    buf[0..8].copy_from_slice(&entry.event_id.to_le_bytes());
    buf[8..16].copy_from_slice(&entry.timestamp_ms.to_le_bytes());
    buf[16..18].copy_from_slice(&entry.rack_id.to_le_bytes());
    buf[18..20].copy_from_slice(&entry.module_id.to_le_bytes());
    buf[20..22].copy_from_slice(&entry.valve_pop_events.to_le_bytes());
    buf[22..26].copy_from_slice(&entry.peak_temp_deci_c.to_le_bytes());
    buf[26] = entry.action.tag();
    buf[27] = entry.signoff_state.tag();
    buf[28..36].copy_from_slice(&entry.prev_chain_hash_fnv1a64.to_le_bytes());
    fnv1a_64(&buf)
}
