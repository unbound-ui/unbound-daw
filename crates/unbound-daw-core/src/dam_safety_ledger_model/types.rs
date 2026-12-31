use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const DAM_SAFETY_LEDGER_EXTRA_KEY: &str = "dam_safety_ledger_model_v1";
pub const DAM_SAFETY_LEDGER_SCHEMA_VERSION: u32 = 1;
pub const MAX_DAM_LEDGER_RECORDS: usize = 256;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DamAlertLevel {
    NormalInspection,
    SeepageWatch,
    StructuralAlert,
    EmergencyFloodAction,
}

impl DamAlertLevel {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::NormalInspection => "常态巡检",
            Self::SeepageWatch => "渗漏关注",
            Self::StructuralAlert => "结构警戒",
            Self::EmergencyFloodAction => "应急泄洪",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::NormalInspection => 0,
            Self::SeepageWatch => 1,
            Self::StructuralAlert => 2,
            Self::EmergencyFloodAction => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DamDisposalStatus {
    Monitoring,
    GroutingScheduled,
    DrawdownRequested,
    VerifiedClosed,
}

impl DamDisposalStatus {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Monitoring => "持续监测",
            Self::GroutingScheduled => "已排程灌浆",
            Self::DrawdownRequested => "已申请降库",
            Self::VerifiedClosed => "已核验闭环",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Monitoring => 0,
            Self::GroutingScheduled => 1,
            Self::DrawdownRequested => 2,
            Self::VerifiedClosed => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DamSafetyLedgerRecord {
    pub record_id: u64,
    pub timestamp_epoch_s: u64,
    pub zone_label_zh: String,
    pub reservoir_level_m: f64,
    pub seepage_flow_l_s: f64,
    pub min_b_value: f64,
    pub shear_crack_ratio: f64,
    pub alert_level: DamAlertLevel,
    pub disposal_status: DamDisposalStatus,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DamSafetyLedgerSummary {
    pub total_records: usize,
    pub unclosed_alerts: usize,
    pub peak_alert_level: DamAlertLevel,
    pub peak_seepage_flow_l_s: f64,
    pub min_b_value_observed: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DamSafetyLedgerModel {
    pub schema_version: u32,
    pub station_code_zh: String,
    pub records: BTreeMap<u64, DamSafetyLedgerRecord>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DamLedgerError {
    #[error("台账记录条数超出上限（最多 256 条）")]
    CapacityExceeded,
    #[error("台账记录编号重复")]
    DuplicateRecordId,
    #[error("台账物理指标包含非法数值")]
    InvalidMetric,
    #[error("大坝安全台账校验和不匹配")]
    ChecksumMismatch,
    #[error("未找到指定的大坝安全台账记录")]
    RecordNotFound,
}
