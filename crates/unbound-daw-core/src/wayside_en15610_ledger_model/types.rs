use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const WAYSIDE_EN15610_LEDGER_EXTRA_KEY: &str = "wayside_en15610_ledger_model_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WaysideLedgerError {
    #[error("通过事件标识为空")]
    EmptyPassbyId,
    #[error("列车总轴数必须大于零")]
    InvalidAxleCount,
    #[error("台账记录校验和不匹配")]
    ChecksumMismatch,
    #[error("重复的通过事件标识")]
    DuplicatePassbyId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MaintenanceAction {
    RoutineMonitor,
    ScheduleReprofiling,
    ScheduleRailGrinding,
    ImmediateSpeedRestriction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaysidePassbyRecord {
    pub passby_id: String,
    pub station_code: String,
    pub timestamp_epoch_ms: u64,
    pub axle_count: u16,
    pub speed_kmh: f64,
    pub tel_laeq_db: f64,
    pub peak_wheel_flat_db: f64,
    pub en15610_exceed_bands: u16,
    pub flagged_axles: BTreeSet<u16>,
    pub recommended_action: MaintenanceAction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaysideEn15610Ledger {
    pub schema_version: u32,
    pub site_id: String,
    pub records: Vec<WaysidePassbyRecord>,
    pub action_counts: BTreeMap<MaintenanceAction, u32>,
    pub checksum_fnv1a64: u64,
}

pub fn fnv1a_64_ledger(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}
