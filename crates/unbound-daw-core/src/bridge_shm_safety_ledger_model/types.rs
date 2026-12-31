use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const BRIDGE_SHM_SAFETY_LEDGER_EXTRA_KEY: &str = "bridge_shm_safety_ledger_model_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum SafetyLedgerError {
    #[error("构件台账记录为空")]
    EmptyLedger,
    #[error("发现重复的构件编号")]
    DuplicateMemberId,
    #[error("断丝占比超出零到一区间")]
    InvalidWireBreakRatio,
    #[error("安全评估分值超出零到一百区间")]
    InvalidHealthScore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BridgeMemberKind {
    StayCable,
    MainGirder,
    Pylon,
    Anchorage,
    DeckSlab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StructuralConditionGrade {
    GradeOne,
    GradeTwo,
    GradeThree,
    GradeFour,
    GradeFive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MaintenanceActionStatus {
    Scheduled,
    InProgress,
    VerifiedClosed,
    Deferred,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemberSafetyRecord {
    pub member_id: String,
    pub member_kind: BridgeMemberKind,
    pub span_label: String,
    pub cumulative_wire_breaks: u32,
    pub total_wires: u32,
    pub latest_b_value: f64,
    pub shear_crack_ratio: f64,
    pub health_score: f64,
    pub condition_grade: StructuralConditionGrade,
    pub action_status: MaintenanceActionStatus,
    pub updated_epoch_s: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BridgeSafetyLedgerSnapshot {
    pub bridge_name: String,
    pub records: Vec<MemberSafetyRecord>,
    pub grade_counts: BTreeMap<StructuralConditionGrade, usize>,
    pub open_alert_count: usize,
    pub mean_health_score: f64,
    pub checksum_fnv1a64: u64,
}
