use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MAX_DIVISI_TARGETS: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DivisiError {
    #[error("声部目标列表不能为空")]
    EmptyTargets,
    #[error("声部标识不能为空")]
    EmptySectionId,
    #[error("存在重复的声部标识：{0}")]
    DuplicateSectionId(String),
    #[error("声部 {0} 的演奏人数必须大于 0")]
    ZeroPlayers(String),
    #[error(
        "声部 {section_id} 的音域边界无效（可演奏 {playable_min}..={playable_max}，安全 {safe_min}..={safe_max}）"
    )]
    InvalidRange {
        section_id: String,
        playable_min: u8,
        safe_min: u8,
        safe_max: u8,
        playable_max: u8,
    },
    #[error("声部数量 {count} 超出单次求解上限 {max}")]
    TooManyTargets { count: usize, max: usize },
    #[error("音符起止时间计算发生溢出")]
    TickOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DivisiStrategy {
    Unison,
    DivisiA2,
    DivisiA3,
    DivisiByDesk,
    SectionAutoVoicing,
}

impl DivisiStrategy {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Unison => "全员齐奏",
            Self::DivisiA2 => "二分声部",
            Self::DivisiA3 => "三分声部",
            Self::DivisiByDesk => "按谱台分摊",
            Self::SectionAutoVoicing => "跨声部自动配器",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DivisiVoiceTarget {
    pub section_id: String,
    pub display_name_zh: String,
    pub rank_order: u16,
    pub players: u8,
    pub desks: u8,
    pub playable_min: u8,
    pub safe_min: u8,
    pub safe_max: u8,
    pub playable_max: u8,
}

impl DivisiVoiceTarget {
    pub fn validate(&self) -> Result<(), DivisiError> {
        if self.section_id.trim().is_empty() {
            return Err(DivisiError::EmptySectionId);
        }
        if self.players == 0 {
            return Err(DivisiError::ZeroPlayers(self.section_id.clone()));
        }
        if self.playable_min > self.safe_min
            || self.safe_min > self.safe_max
            || self.safe_max > self.playable_max
            || self.playable_max > 127
        {
            return Err(DivisiError::InvalidRange {
                section_id: self.section_id.clone(),
                playable_min: self.playable_min,
                safe_min: self.safe_min,
                safe_max: self.safe_max,
                playable_max: self.playable_max,
            });
        }
        Ok(())
    }

    pub const fn safe_center(&self) -> u8 {
        ((self.safe_min as u16 + self.safe_max as u16) / 2) as u8
    }

    pub const fn effective_desks(&self) -> u8 {
        if self.desks > 0 {
            self.desks
        } else {
            self.players.div_ceil(2)
        }
    }
}

pub fn validate_targets(targets: &[DivisiVoiceTarget]) -> Result<(), DivisiError> {
    if targets.is_empty() {
        return Err(DivisiError::EmptyTargets);
    }
    if targets.len() > MAX_DIVISI_TARGETS {
        return Err(DivisiError::TooManyTargets {
            count: targets.len(),
            max: MAX_DIVISI_TARGETS,
        });
    }
    let mut seen = BTreeSet::new();
    for target in targets {
        target.validate()?;
        if !seen.insert(target.section_id.as_str()) {
            return Err(DivisiError::DuplicateSectionId(target.section_id.clone()));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DivisiVoiceLeadingWeights {
    pub step_weight: i64,
    pub center_weight: i64,
    pub extreme_range_penalty: i64,
    pub out_of_range_penalty: i64,
    pub crossing_penalty: i64,
    pub sub_split_penalty: i64,
}

impl Default for DivisiVoiceLeadingWeights {
    fn default() -> Self {
        Self {
            step_weight: 10,
            center_weight: 1,
            extreme_range_penalty: 100,
            out_of_range_penalty: 10_000,
            crossing_penalty: 500,
            sub_split_penalty: 25,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DivisiAssignedNote {
    pub section_id: String,
    pub sub_part_index: u8,
    pub allocated_players: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ConflictSeverity {
    Info,
    Warning,
    Error,
}

impl ConflictSeverity {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警示",
            Self::Error => "严重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum VoicingConflictKind {
    RangeOutOfBounds,
    RangeExtremeWarning,
    VoiceCrossing,
    LowIntervalMud,
    DenseRegisterCluster,
}

impl VoicingConflictKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::RangeOutOfBounds => "音域越界",
            Self::RangeExtremeWarning => "极端音区警示",
            Self::VoiceCrossing => "声部交叉",
            Self::LowIntervalMud => "低音音程浑浊",
            Self::DenseRegisterCluster => "同八度高密堆积",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoicingConflict {
    pub kind: VoicingConflictKind,
    pub severity: ConflictSeverity,
    pub tick: u64,
    pub primary_section_id: String,
    pub secondary_section_id: Option<String>,
    pub pitch_a: u8,
    pub pitch_b: Option<u8>,
    pub summary_zh: String,
    pub suggestion_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DivisiSplitResult {
    pub strategy: DivisiStrategy,
    pub assigned_notes: Vec<DivisiAssignedNote>,
    pub unassignable_count: usize,
}
