use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const EXTRA_FIELDS_KEY: &str = "cmp_yield_disposition_ledger_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325_u64;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3_u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SemiE10State {
    Productive,
    Standby,
    Engineering,
    ScheduledDown,
    UnscheduledDown,
    NonScheduled,
}

impl SemiE10State {
    pub const ALL: [Self; 6] = [
        Self::Productive,
        Self::Standby,
        Self::Engineering,
        Self::ScheduledDown,
        Self::UnscheduledDown,
        Self::NonScheduled,
    ];

    pub const fn tag(self) -> u8 {
        match self {
            Self::Productive => 0,
            Self::Standby => 1,
            Self::Engineering => 2,
            Self::ScheduledDown => 3,
            Self::UnscheduledDown => 4,
            Self::NonScheduled => 5,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Productive => "生产运行",
            Self::Standby => "待机空闲",
            Self::Engineering => "工程试验",
            Self::ScheduledDown => "计划停机",
            Self::UnscheduledDown => "非计划停机",
            Self::NonScheduled => "非排程时间",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WaferDisposition {
    Pass,
    ReworkPolish,
    OpticalInspectHold,
    Scrap,
}

impl WaferDisposition {
    pub const ALL: [Self; 4] = [
        Self::Pass,
        Self::ReworkPolish,
        Self::OpticalInspectHold,
        Self::Scrap,
    ];

    pub const fn tag(self) -> u8 {
        match self {
            Self::Pass => 0,
            Self::ReworkPolish => 1,
            Self::OpticalInspectHold => 2,
            Self::Scrap => 3,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => "合格放行",
            Self::ReworkPolish => "返工复抛",
            Self::OpticalInspectHold => "光学复检挂起",
            Self::Scrap => "报废处置",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmpDispositionEntry {
    pub wafer_id_code: u64,
    pub lot_index: u32,
    pub scratch_events: u16,
    pub endpoint_delta_ms: i32,
    pub semi_state: SemiE10State,
    pub disposition: WaferDisposition,
    pub record_hash_fnv1a64: u64,
}

impl CmpDispositionEntry {
    pub fn new(
        wafer_id_code: u64,
        lot_index: u32,
        scratch_events: u16,
        endpoint_delta_ms: i32,
        semi_state: SemiE10State,
        disposition: WaferDisposition,
    ) -> Self {
        let mut entry = Self {
            wafer_id_code,
            lot_index,
            scratch_events,
            endpoint_delta_ms,
            semi_state,
            disposition,
            record_hash_fnv1a64: 0,
        };
        entry.record_hash_fnv1a64 = compute_entry_hash(&entry);
        entry
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmpYieldLedger {
    pub entries: BTreeMap<u64, CmpDispositionEntry>,
    pub ledger_hash_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CmpYieldSummary {
    pub total_wafers: usize,
    pub pass_count: usize,
    pub rework_count: usize,
    pub hold_count: usize,
    pub scrap_count: usize,
    pub yield_pct: f32,
    pub total_scratch_events: u64,
    pub semi_state_counts: BTreeMap<SemiE10State, usize>,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CmpLedgerError {
    #[error("晶圆编号 {0} 已存在，禁止重复记录")]
    DuplicateWaferId(u64),
    #[error("晶圆编号 {0} 记录哈希校验失败")]
    TamperedRecordHash(u64),
    #[error("台账全局哈希校验失败")]
    TamperedLedgerHash,
    #[error("缺少晶圆良率处置台账扩展字段")]
    MissingExtraField,
    #[error("晶圆良率处置台账编解码失败：{0}")]
    CodecFailed(String),
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn compute_entry_hash(entry: &CmpDispositionEntry) -> u64 {
    let mut buf = [0_u8; 20];
    buf[0..8].copy_from_slice(&entry.wafer_id_code.to_le_bytes());
    buf[8..12].copy_from_slice(&entry.lot_index.to_le_bytes());
    buf[12..14].copy_from_slice(&entry.scratch_events.to_le_bytes());
    buf[14..18].copy_from_slice(&entry.endpoint_delta_ms.to_le_bytes());
    buf[18] = entry.semi_state.tag();
    buf[19] = entry.disposition.tag();
    fnv1a_64(&buf)
}
