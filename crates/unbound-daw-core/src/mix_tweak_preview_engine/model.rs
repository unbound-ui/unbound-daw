use std::collections::{BTreeMap, BTreeSet};

pub const MIX_TWEAK_ROLLBACK_SCHEMA_VERSION: u32 = 1;
pub const MIX_TWEAK_ROLLBACK_STORAGE_KEY: &str = "mix_tweak_rollback_v1";
pub const MAX_ROLLBACK_SNAPSHOTS: usize = 32;
pub const MAX_PATCH_ENTRIES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditionSlot {
    BaselineA,
    TweakedB,
}

impl AuditionSlot {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BaselineA => "基准槽位 A",
            Self::TweakedB => "微调槽位 B",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::BaselineA => "BaselineA",
            Self::TweakedB => "TweakedB",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "BaselineA" => Some(Self::BaselineA),
            "TweakedB" => Some(Self::TweakedB),
            _ => None,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::BaselineA => Self::TweakedB,
            Self::TweakedB => Self::BaselineA,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParamAddress {
    pub track_id: String,
    pub processor_slot: String,
    pub param_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamPatchEntry {
    pub address: ParamAddress,
    pub before_value: f32,
    pub after_value: f32,
    pub min_value: f32,
    pub max_value: f32,
    pub source_finding_id: Option<String>,
    pub dependency_group: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TweakPatchDraft {
    pub draft_id: String,
    pub label: String,
    pub entries: Vec<ParamPatchEntry>,
    pub selected_indices: BTreeSet<usize>,
    pub loudness_match_enabled: bool,
    pub loudness_trim_db: f32,
    pub active_slot: AuditionSlot,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixRollbackSnapshot {
    pub snapshot_id: String,
    pub sequence_no: u64,
    pub label: String,
    pub restored_from_id: Option<String>,
    pub captured_params: BTreeMap<String, f32>,
    pub applied_patch_entries: usize,
    pub created_epoch_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamDiffRow {
    pub canonical_key: String,
    pub before_value: f32,
    pub after_value: f32,
    pub delta_value: f32,
    pub source_finding_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RollbackHistoryState {
    pub schema_version: u32,
    pub next_sequence_no: u64,
    pub active_slot: AuditionSlot,
    pub loudness_match_enabled: bool,
    pub max_snapshots: usize,
    pub snapshots: Vec<MixRollbackSnapshot>,
    pub active_draft: Option<TweakPatchDraft>,
}

impl RollbackHistoryState {
    pub fn new(max_snapshots: usize) -> Self {
        let bounded = max_snapshots.clamp(1, MAX_ROLLBACK_SNAPSHOTS);
        Self {
            schema_version: MIX_TWEAK_ROLLBACK_SCHEMA_VERSION,
            next_sequence_no: 1,
            active_slot: AuditionSlot::BaselineA,
            loudness_match_enabled: true,
            max_snapshots: bounded,
            snapshots: Vec::new(),
            active_draft: None,
        }
    }
}
